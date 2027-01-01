//! `host.log`: lines for finding faults, with the time and the area. The desktop shell writes
//! stderr into it. Users do not read this file, so what they can fix must also go to the Log of the
//! UI or the status of its device.

use std::fmt::{self, Display};
use std::io::{self, Write};
use std::thread;

/// Where a line comes from, so all lines of one device or thread can be found.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Area {
    Start,
    Light,
    RealTime,
    Dmx,
    Midi,
    Link,
    Audio,
    Library,
    Server,
}

impl Display for Area {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Start => "start",
            Self::Light => "light",
            Self::RealTime => "real-time",
            Self::Dmx => "dmx",
            Self::Midi => "midi",
            Self::Link => "link",
            Self::Audio => "audio",
            Self::Library => "library",
            Self::Server => "server",
        })
    }
}

pub(crate) fn host_log(area: Area, message: impl Display) {
    let time = jiff::ZonedDateTime::now();
    // One write per line, so the lines of two threads never mix.
    let line = format!("{} {area}: {message}\n", time.strftime("%H:%M:%S%.3f"));
    // Without stderr the shell is gone.
    let _ = io::stderr().write_all(line.as_bytes());
}

/// Starts the thread `name`. If the system gives none, host.log gets `cannot` with the reason.
pub(crate) fn spawn_or_log(
    area: Area,
    name: impl Into<String>,
    cannot: &str,
    work: impl FnOnce() + Send + 'static,
) -> Option<thread::JoinHandle<()>> {
    match thread::Builder::new().name(name.into()).spawn(work) {
        Ok(handle) => Some(handle),
        Err(error) => {
            host_log(area, format_args!("{cannot}: {error}"));
            None
        }
    }
}

/// Writes a line only when it differs from the last one, so a lasting fault does not fill the log.
#[derive(Debug, Default)]
pub(crate) struct ChangedLine {
    last: Option<String>,
}

impl ChangedLine {
    pub(crate) fn write(&mut self, area: Area, message: impl Display) {
        let text = message.to_string();
        if self.last.as_deref() != Some(text.as_str()) {
            host_log(area, &text);
            self.last = Some(text);
        }
    }

    /// The fault is over; if it comes back, its line is written again.
    pub(crate) fn clear(&mut self) {
        self.last = None;
    }
}
