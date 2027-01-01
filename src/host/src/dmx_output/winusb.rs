//! Windows has a driver for the DMX-1USB, WinUSB, but the interface does not ask for it, so Windows
//! assigns none and no program can use the interface. Lumeton assigns it, as a person could in the
//! Device Manager.
//!
//! Assigning takes admin rights, which Lumeton itself never has. It starts its own program a second
//! time with them, and that process only assigns the driver and ends.

#[cfg(windows)]
use super::windows_calls;
#[cfg(windows)]
use crate::host_log::{Area, host_log};
#[cfg(windows)]
use std::sync::Once;

/// Makes the program assign the driver and end. It must be the only argument, so the process with
/// admin rights takes nothing from outside.
#[cfg(windows)]
pub(crate) const ASSIGN_WINUSB_ARGUMENT: &str = "--assign-winusb-to-dmx1usb";

/// How Windows names every DMX-1USB. A part that tells the sockets apart follows.
const DMX1USB_ID_START: &str = r"USB\VID_04D8&PID_FF86\";

/// The user closed the prompt for admin rights (`ERROR_CANCELLED`).
const PROMPT_CLOSED: WindowsError = WindowsError(1223);

/// `ERROR_SUCCESS_REBOOT_REQUIRED`
pub(super) const RESTART_REQUIRED: WindowsError = WindowsError(3010);

/// The code of a Windows call that failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct WindowsError(pub u32);

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub(super) enum AssignError {
    #[error(
        "USB access could not be allowed: Windows did not start Lumeton with admin rights (error {code:#X}).",
        code = .0.0
    )]
    NotStarted(WindowsError),
    #[error(
        "USB access could not be allowed: Windows did not assign its driver WinUSB to the DMX-1USB (error {code:#X}). You can choose the driver by hand in the Device Manager.",
        code = .0.0
    )]
    NotAssigned(WindowsError),
    #[error("Restart the computer to use the DMX-1USB. Its driver only starts then.")]
    RestartRequired,
}

/// Waits for the prompt, so it needs a thread of its own. Closing the prompt is no error.
#[cfg(windows)]
pub(super) fn allow() -> Result<(), AssignError> {
    outcome(windows_calls::run_self_as_admin(ASSIGN_WINUSB_ARGUMENT))
}

/// `run` is the exit code of [`assign_winusb`], or why its process did not start.
fn outcome(run: Result<u32, WindowsError>) -> Result<(), AssignError> {
    match run {
        Ok(0) | Err(PROMPT_CLOSED) => Ok(()),
        Err(error) => Err(AssignError::NotStarted(error)),
        Ok(code) => Err(match WindowsError(code) {
            RESTART_REQUIRED => AssignError::RestartRequired,
            error => AssignError::NotAssigned(error),
        }),
    }
}

/// The work of the process with admin rights. Returns its exit code: 0, or the first error.
#[cfg(windows)]
pub(crate) fn assign_winusb() -> u32 {
    let assigned = find_without_driver().and_then(|instance_ids| {
        instance_ids
            .iter()
            .map(|instance_id| windows_calls::assign_winusb(instance_id))
            // Goes on after an error, so one interface does not keep the others from their driver.
            .fold(Ok(()), Result::and)
    });
    match assigned {
        Ok(()) => 0,
        Err(WindowsError(code)) => code,
    }
}

/// Every DMX-1USB plugged in that has no driver, by the id Windows gives it in its socket. If
/// Windows cannot tell, there is none, so those with a driver keep working.
#[cfg(windows)]
pub(super) fn locations_without_driver() -> Vec<String> {
    static REPORTED: Once = Once::new();
    find_without_driver().unwrap_or_else(|WindowsError(code)| {
        // Asked every second.
        REPORTED.call_once(|| {
            host_log(
                Area::Dmx,
                format_args!("Windows does not list the USB devices (error {code:#X})."),
            );
        });
        Vec::new()
    })
}

#[cfg(windows)]
fn find_without_driver() -> Result<Vec<String>, WindowsError> {
    let plugged = windows_calls::plugged_usb_devices()?;
    Ok(without_driver(plugged, windows_calls::driver_of))
}

/// Any driver counts, because the maker's software needs its own. `driver_of` gives the name of a
/// device's driver and is only asked for a DMX-1USB.
fn without_driver(
    instance_ids: Vec<String>,
    driver_of: impl Fn(&str) -> Result<Option<String>, WindowsError>,
) -> Vec<String> {
    instance_ids
        .into_iter()
        .filter(|instance_id| {
            is_dmx1usb(instance_id)
                // An error means it was unplugged meanwhile.
                && driver_of(instance_id)
                    .is_ok_and(|driver| driver.is_none_or(|name| name.is_empty()))
        })
        .collect()
}

/// Windows does not promise upper or lower case.
fn is_dmx1usb(instance_id: &str) -> bool {
    instance_id
        .get(..DMX1USB_ID_START.len())
        .is_some_and(|start| start.eq_ignore_ascii_case(DMX1USB_ID_START))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_dmx1usb_without_any_driver_gets_winusb() {
        const NO_SUCH_DEVICE: WindowsError = WindowsError(0xE000_020B);
        let devices = [
            (r"USB\VID_04D8&PID_FF86\5&2A7F1B3C&0&2", Ok(None)),
            (r"usb\vid_04d8&pid_ff86\5&2a7f1b3c&0&3", Ok(Some(""))),
            // The maker's software, and one that Lumeton has given its driver.
            (r"USB\VID_04D8&PID_FF86\5&2A7F1B3C&0&4", Ok(Some("mchpusb"))),
            (r"USB\VID_04D8&PID_FF86\5&2A7F1B3C&0&5", Ok(Some("WINUSB"))),
            (r"USB\VID_04D8&PID_FF86\5&2A7F1B3C&0&6", Err(NO_SUCH_DEVICE)),
            // Other devices without a driver, the first with the same maker of its chip.
            (r"USB\VID_04D8&PID_000A\5&2A7F1B3C&0&7", Ok(None)),
            (r"USB\VID_0403&PID_6001\A60303S5", Ok(None)),
        ];
        let plugged = devices.iter().map(|(id, _)| id.to_string()).collect();
        let found = without_driver(plugged, |instance_id| {
            let (_, driver) = devices.iter().find(|(id, _)| *id == instance_id).unwrap();
            driver.map(|name| name.map(str::to_string))
        });
        assert_eq!(
            found,
            [
                r"USB\VID_04D8&PID_FF86\5&2A7F1B3C&0&2",
                r"usb\vid_04d8&pid_ff86\5&2a7f1b3c&0&3",
            ]
        );
    }

    #[test]
    fn closing_the_prompt_is_no_error_and_any_other_failure_says_what_to_do() {
        assert_eq!(outcome(Ok(0)), Ok(()));
        assert_eq!(outcome(Err(PROMPT_CLOSED)), Ok(()));
        assert_eq!(outcome(Ok(3010)), Err(AssignError::RestartRequired));
        let access_denied = WindowsError(5);
        assert_eq!(
            outcome(Err(access_denied)),
            Err(AssignError::NotStarted(access_denied))
        );
        assert_eq!(
            outcome(Ok(0xE000_0203)).unwrap_err().to_string(),
            "USB access could not be allowed: Windows did not assign its driver WinUSB to the DMX-1USB (error 0xE0000203). You can choose the driver by hand in the Device Manager."
        );
    }
}
