//! Linux gives USB devices only to members of certain groups. A udev rule with `uaccess` gives the
//! DMX interfaces to the user logged in at this computer instead, as the system does for game
//! controllers.

use lumeton_engine::flatpak;
use std::io;
use std::process::{Command, Stdio};

/// Must sort before `73-seat-late.rules`, where the system acts on the tag.
const UDEV_RULE_PATH: &str = "/etc/udev/rules.d/70-lumeton-usb-dmx.rules";

/// Enttec's interfaces carry FTDI's vendor id. The DMX-1USB has Microchip's vendor id with IMG's
/// product id. The first Eurolite and the ultraDMX MAX are serial ports with ids of their own.
/// ModemManager must leave these alone, because it probes unknown USB devices.
const UDEV_RULE: &str = "# Lumeton: the person logged in at this computer may use USB DMX interfaces (Enttec, FTDI, DMXking, Eurolite, IMG Stageline DMX-1USB).\n\
SUBSYSTEM==\"tty\", ATTRS{idVendor}==\"0403\", TAG+=\"uaccess\"\n\
SUBSYSTEM==\"tty\", ATTRS{idVendor}==\"1fc9\", ATTRS{idProduct}==\"0094\", TAG+=\"uaccess\", ENV{ID_MM_DEVICE_IGNORE}=\"1\"\n\
SUBSYSTEM==\"tty\", ATTRS{idVendor}==\"04d8\", ATTRS{idProduct}==\"fa63\", TAG+=\"uaccess\", ENV{ID_MM_DEVICE_IGNORE}=\"1\"\n\
SUBSYSTEM==\"usb\", ATTRS{idVendor}==\"04d8\", ATTRS{idProduct}==\"ff86\", TAG+=\"uaccess\", ENV{ID_MM_DEVICE_IGNORE}=\"1\"\n";

/// Writes the rule (`$1`) to its path (`$2`) and lets udev read the devices again, so it holds at
/// once.
const INSTALL_SCRIPT: &str = "printf '%s' \"$1\" > \"$2\" && udevadm control --reload-rules && udevadm trigger --action=change --subsystem-match=tty --subsystem-match=usb";

/// The user closed the password prompt of `pkexec`.
const PKEXEC_DISMISSED: i32 = 126;

#[derive(Debug, thiserror::Error)]
pub(super) enum UsbAccessError {
    #[error(
        "USB access could not be allowed: pkexec could not be started ({0}). Save these lines as {UDEV_RULE_PATH} and plug the device in again:\n{rule_lines}",
        rule_lines = UDEV_RULE.lines().filter(|line| !line.starts_with('#')).collect::<Vec<_>>().join("\n")
    )]
    NoPkexec(io::Error),
    #[error("USB access could not be allowed: {0}")]
    Failed(String),
}

/// Only the command runs as root, never Lumeton. The sandbox of the Flatpak has no `pkexec`, so
/// `flatpak-spawn` runs it outside.
fn install_command() -> Command {
    let mut command = if flatpak::is_inside() {
        let mut outside = Command::new("flatpak-spawn");
        outside.args(["--host", "pkexec"]);
        outside
    } else {
        Command::new("pkexec")
    };
    command
        .args([
            "/bin/sh",
            "-c",
            INSTALL_SCRIPT,
            "sh",
            UDEV_RULE,
            UDEV_RULE_PATH,
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::null());
    command
}

/// Waits for the prompt, so it needs a thread of its own. Closing the prompt is no error.
pub(super) fn allow() -> Result<(), UsbAccessError> {
    let output = install_command()
        .output()
        .map_err(UsbAccessError::NoPkexec)?;
    if output.status.success() || output.status.code() == Some(PKEXEC_DISMISSED) {
        return Ok(());
    }
    let said = String::from_utf8_lossy(&output.stderr);
    Err(UsbAccessError::Failed(match said.trim() {
        "" => output.status.to_string(),
        said => said.to_string(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn without_pkexec_the_error_names_the_rule_to_add_by_hand() {
        let error = UsbAccessError::NoPkexec(io::ErrorKind::NotFound.into()).to_string();
        assert!(
            error.contains("/etc/udev/rules.d/70-lumeton-usb-dmx.rules"),
            "{error}"
        );
        assert!(error.contains(r#"SUBSYSTEM=="tty""#), "{error}");
        assert!(error.contains(r#"ATTRS{idProduct}=="ff86""#), "{error}");
        assert!(!error.contains("# Lumeton"), "{error}");
    }
}
