//! The Windows calls that find the driver of a USB device and assign WinUSB. Every function here is
//! safe to call.

use super::winusb::{RESTART_REQUIRED, WindowsError};
use std::env;
use std::ffi::{OsStr, OsString};
use std::mem::offset_of;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::PathBuf;
use std::ptr;
use windows_sys::Win32::Devices::DeviceAndDriverInstallation::{
    CM_GETIDLIST_FILTER_ENUMERATOR, CM_GETIDLIST_FILTER_PRESENT, CM_Get_DevNode_PropertyW,
    CM_Get_Device_ID_List_SizeW, CM_Get_Device_ID_ListW, CM_LOCATE_DEVNODE_NORMAL,
    CM_Locate_DevNodeW, CM_MapCrToWin32Err, CONFIGRET, CR_NO_SUCH_VALUE, CR_SUCCESS,
    DI_ENUMSINGLEINF, DI_FLAGSEX_ALLOWEXCLUDEDDRVS, DiInstallDevice, HDEVINFO, SP_DEVINFO_DATA,
    SP_DEVINSTALL_PARAMS_W, SP_DRVINFO_DATA_V2_W, SP_DRVINFO_DETAIL_DATA_W, SPDIT_CLASSDRIVER,
    SetupDiBuildDriverInfoList, SetupDiCreateDeviceInfoList, SetupDiDestroyDeviceInfoList,
    SetupDiEnumDriverInfoW, SetupDiGetDeviceInstallParamsW, SetupDiGetDriverInfoDetailW,
    SetupDiOpenDeviceInfoW, SetupDiSetDeviceInstallParamsW, SetupDiSetSelectedDriverW,
};
use windows_sys::Win32::Devices::Properties::DEVPKEY_Device_Service;
use windows_sys::Win32::Foundation::{
    ERROR_FILENAME_EXCED_RANGE, ERROR_GEN_FAILURE, ERROR_NO_MORE_ITEMS, ERROR_NOT_FOUND,
    GetLastError, INVALID_HANDLE_VALUE, WAIT_OBJECT_0,
};
use windows_sys::Win32::System::Com::{
    COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx, CoUninitialize,
};
use windows_sys::Win32::System::SystemInformation::GetSystemWindowsDirectoryW;
use windows_sys::Win32::System::Threading::{GetExitCodeProcess, INFINITE, WaitForSingleObject};
use windows_sys::Win32::UI::Shell::{
    SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW,
    ShellExecuteExW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, SW_HIDE};
use windows_sys::core::BOOL;
use windows_sys::w;

/// The entry of `winusb.inf` that is the whole driver. The file has others, some with the same
/// name, and Windows translates the names.
const WINUSB_HARDWARE_ID: &str = r"USB\MS_COMP_WINUSB";

/// The ids of all USB devices plugged in.
pub(super) fn plugged_usb_devices() -> Result<Vec<String>, WindowsError> {
    const FILTER: u32 = CM_GETIDLIST_FILTER_ENUMERATOR | CM_GETIDLIST_FILTER_PRESENT;
    /// For devices plugged in between the two calls.
    const SPARE: u32 = 1024;
    let mut length = 0;
    // SAFETY: `length` can be written, and `w!` ends the text with a zero.
    let sized = unsafe { CM_Get_Device_ID_List_SizeW(&raw mut length, w!("USB"), FILTER) };
    check_config(sized)?;
    let length = length + SPARE;
    let mut ids = vec![0; length as usize];
    // SAFETY: `ids` has room for `length` characters, and `w!` ends the text with a zero.
    let listed = unsafe { CM_Get_Device_ID_ListW(w!("USB"), ids.as_mut_ptr(), length, FILTER) };
    check_config(listed)?;
    // Each id ends with a zero.
    Ok(ids
        .split(|&unit| unit == 0)
        .filter(|id| !id.is_empty())
        .map(String::from_utf16_lossy)
        .collect())
}

/// The name of its driver, or `None` if Windows has assigned none.
pub(super) fn driver_of(instance_id: &str) -> Result<Option<String>, WindowsError> {
    let id = wide(instance_id);
    let mut device = 0;
    // SAFETY: `device` can be written, and `id` ends with a zero.
    let located =
        unsafe { CM_Locate_DevNodeW(&raw mut device, id.as_ptr(), CM_LOCATE_DEVNODE_NORMAL) };
    check_config(located)?;
    // Windows allows 256 characters.
    let mut name = [0_u16; 257];
    let mut size = size_of_val(&name) as u32;
    let mut kind = 0;
    // SAFETY: `size` is the size of `name` in bytes, and all pointers can be written.
    let read = unsafe {
        CM_Get_DevNode_PropertyW(
            device,
            &DEVPKEY_Device_Service,
            &raw mut kind,
            name.as_mut_ptr().cast(),
            &raw mut size,
            0,
        )
    };
    if read == CR_NO_SUCH_VALUE {
        return Ok(None);
    }
    check_config(read)?;
    Ok(Some(text_until_zero(&name)))
}

/// Assigns WinUSB to a device, whatever driver it has. Needs admin rights.
///
/// The device does not say that it wants WinUSB, so Windows finds no matching driver. This lists
/// every entry of `winusb.inf` instead and chooses the right one.
pub(super) fn assign_winusb(instance_id: &str) -> Result<(), WindowsError> {
    let devices = DeviceInfoSet::new()?;
    let set = devices.0;
    let id = wide(instance_id);
    let mut device = SP_DEVINFO_DATA {
        cbSize: size_of::<SP_DEVINFO_DATA>() as u32,
        ..Default::default()
    };
    // SAFETY: `set` is open, `id` ends with a zero, and `device` has its size set.
    check(unsafe {
        SetupDiOpenDeviceInfoW(set, id.as_ptr(), ptr::null_mut(), 0, &raw mut device)
    })?;

    let mut params = SP_DEVINSTALL_PARAMS_W {
        cbSize: size_of::<SP_DEVINSTALL_PARAMS_W>() as u32,
        ..Default::default()
    };
    // SAFETY: `device` belongs to `set`, and `params` has its size set.
    check(unsafe { SetupDiGetDeviceInstallParamsW(set, &raw const device, &raw mut params) })?;
    params.Flags |= DI_ENUMSINGLEINF;
    params.FlagsEx |= DI_FLAGSEX_ALLOWEXCLUDEDDRVS;
    params.DriverPath = winusb_inf()?;
    // SAFETY: `device` belongs to `set`, and `params` was filled by Windows. Its path ends with a
    // zero.
    check(unsafe { SetupDiSetDeviceInstallParamsW(set, &raw const device, &raw const params) })?;
    // SAFETY: `device` belongs to `set`.
    check(unsafe { SetupDiBuildDriverInfoList(set, &raw mut device, SPDIT_CLASSDRIVER) })?;

    let mut driver = devices.winusb_driver(&device)?;
    // SAFETY: `device` belongs to `set`, and `driver` comes from its list of drivers.
    check(unsafe { SetupDiSetSelectedDriverW(set, &raw mut device, &raw mut driver) })?;
    let mut restart_required = 0;
    // SAFETY: as above, and `restart_required` can be written.
    check(unsafe {
        DiInstallDevice(
            ptr::null_mut(),
            set,
            &raw const device,
            &raw const driver,
            0,
            &raw mut restart_required,
        )
    })?;
    if restart_required != 0 {
        return Err(RESTART_REQUIRED);
    }
    Ok(())
}

/// Runs this program with admin rights and `argument`, after the prompt of Windows. Waits for it
/// and returns its exit code.
pub(super) fn run_self_as_admin(argument: &str) -> Result<u32, WindowsError> {
    let program = env::current_exe().map_err(|error| {
        WindowsError(
            error
                .raw_os_error()
                .map_or(ERROR_GEN_FAILURE, i32::cast_unsigned),
        )
    })?;
    let program = wide(program);
    let argument = wide(argument);
    let mut start = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOASYNC | SEE_MASK_NOCLOSEPROCESS | SEE_MASK_FLAG_NO_UI,
        // The window of the app, where the click was. Without it Windows may put the prompt into
        // the taskbar instead of in front.
        // SAFETY: has no preconditions.
        hwnd: unsafe { GetForegroundWindow() },
        lpVerb: w!("runas"),
        lpFile: program.as_ptr(),
        lpParameters: argument.as_ptr(),
        // The host is a console program, and this hides its console.
        nShow: SW_HIDE,
        ..Default::default()
    };
    // `ShellExecuteExW` may start parts of the shell that need COM.
    // SAFETY: has no preconditions, and `CoUninitialize` below balances it on the same thread.
    let com = unsafe {
        CoInitializeEx(
            ptr::null(),
            (COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE).cast_unsigned(),
        )
    };
    // SAFETY: `start` has its size set, and its texts end with a zero and live until the end.
    let started = check(unsafe { ShellExecuteExW(&raw mut start) });
    if com >= 0 {
        // SAFETY: balances the successful `CoInitializeEx`.
        unsafe { CoUninitialize() };
    }
    started?;
    if start.hProcess.is_null() {
        return Err(WindowsError(ERROR_GEN_FAILURE));
    }
    // SAFETY: `SEE_MASK_NOCLOSEPROCESS` hands over the open handle, and nothing else closes it.
    let process = unsafe { OwnedHandle::from_raw_handle(start.hProcess) };
    // SAFETY: the handle is open.
    if unsafe { WaitForSingleObject(process.as_raw_handle(), INFINITE) } != WAIT_OBJECT_0 {
        return Err(last_error());
    }
    let mut exit_code = 0;
    // SAFETY: the handle is open, and `exit_code` can be written.
    check(unsafe { GetExitCodeProcess(process.as_raw_handle(), &raw mut exit_code) })?;
    Ok(exit_code)
}

struct DeviceInfoSet(HDEVINFO);

impl DeviceInfoSet {
    fn new() -> Result<Self, WindowsError> {
        // SAFETY: both arguments may be null.
        let set = unsafe { SetupDiCreateDeviceInfoList(ptr::null(), ptr::null_mut()) };
        if set == INVALID_HANDLE_VALUE as HDEVINFO {
            return Err(last_error());
        }
        Ok(Self(set))
    }

    /// Looks through the list of drivers built for `device`.
    fn winusb_driver(
        &self,
        device: &SP_DEVINFO_DATA,
    ) -> Result<SP_DRVINFO_DATA_V2_W, WindowsError> {
        let mut index = 0;
        loop {
            let mut driver = SP_DRVINFO_DATA_V2_W {
                cbSize: size_of::<SP_DRVINFO_DATA_V2_W>() as u32,
                ..Default::default()
            };
            // SAFETY: the set is open, and `driver` has its size set.
            let listed = check(unsafe {
                SetupDiEnumDriverInfoW(self.0, device, SPDIT_CLASSDRIVER, index, &raw mut driver)
            });
            match listed {
                Err(WindowsError(ERROR_NO_MORE_ITEMS)) => {
                    return Err(WindowsError(ERROR_NOT_FOUND));
                }
                listed => listed?,
            }
            if self
                .hardware_id(device, &driver)?
                .eq_ignore_ascii_case(WINUSB_HARDWARE_ID)
            {
                return Ok(driver);
            }
            index += 1;
        }
    }

    fn hardware_id(
        &self,
        device: &SP_DEVINFO_DATA,
        driver: &SP_DRVINFO_DATA_V2_W,
    ) -> Result<String, WindowsError> {
        const UNITS: usize = 8192;
        /// Windows writes the ids past the end of its own structure.
        #[repr(C)]
        union Details {
            head: SP_DRVINFO_DETAIL_DATA_W,
            units: [u16; UNITS],
        }
        const HARDWARE_ID: usize =
            offset_of!(SP_DRVINFO_DETAIL_DATA_W, HardwareID) / size_of::<u16>();

        let mut details = Details { units: [0; UNITS] };
        details.head.cbSize = size_of::<SP_DRVINFO_DETAIL_DATA_W>() as u32;
        // SAFETY: the set is open, `driver` comes from its list for `device`, and Windows writes at
        // most the size of `details`.
        check(unsafe {
            SetupDiGetDriverInfoDetailW(
                self.0,
                device,
                driver,
                (&raw mut details).cast(),
                size_of::<Details>() as u32,
                ptr::null_mut(),
            )
        })?;
        // SAFETY: every byte was set to zero or written by Windows, and any bytes make a `u16`.
        let units = unsafe { &details.units };
        Ok(text_until_zero(&units[HARDWARE_ID..]))
    }
}

impl Drop for DeviceInfoSet {
    fn drop(&mut self) {
        // SAFETY: the set is open and not used again.
        unsafe { SetupDiDestroyDeviceInfoList(self.0) };
    }
}

/// The path of `winusb.inf`. Not from an environment variable, because any program of the user can
/// change those, and this runs with admin rights.
fn winusb_inf() -> Result<[u16; 260], WindowsError> {
    const TOO_LONG: WindowsError = WindowsError(ERROR_FILENAME_EXCED_RANGE);
    let mut folder = [0; 260];
    // SAFETY: `folder` has the given length.
    let length = unsafe { GetSystemWindowsDirectoryW(folder.as_mut_ptr(), folder.len() as u32) };
    if length == 0 {
        return Err(last_error());
    }
    // If `folder` is too short, `length` is what it would take.
    let folder = folder.get(..length as usize).ok_or(TOO_LONG)?;
    let inf = wide(PathBuf::from(OsString::from_wide(folder)).join(r"INF\winusb.inf"));
    let mut path = [0; 260];
    path.get_mut(..inf.len())
        .ok_or(TOO_LONG)?
        .copy_from_slice(&inf);
    Ok(path)
}

/// The text as Windows takes it, with a zero at the end.
fn wide(text: impl AsRef<OsStr>) -> Vec<u16> {
    text.as_ref().encode_wide().chain([0]).collect()
}

fn text_until_zero(units: &[u16]) -> String {
    let end = units.iter().position(|&unit| unit == 0);
    String::from_utf16_lossy(&units[..end.unwrap_or(units.len())])
}

/// Most Windows calls return 0 when they fail.
fn check(succeeded: BOOL) -> Result<(), WindowsError> {
    if succeeded == 0 {
        return Err(last_error());
    }
    Ok(())
}

fn check_config(result: CONFIGRET) -> Result<(), WindowsError> {
    if result != CR_SUCCESS {
        // SAFETY: has no preconditions.
        return Err(WindowsError(unsafe {
            CM_MapCrToWin32Err(result, ERROR_GEN_FAILURE)
        }));
    }
    Ok(())
}

fn last_error() -> WindowsError {
    // SAFETY: has no preconditions.
    WindowsError(match unsafe { GetLastError() } {
        // 0 would pass for success.
        0 => ERROR_GEN_FAILURE,
        code => code,
    })
}
