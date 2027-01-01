use crate::midi::{MidiChannel, MidiNumber};

/// Where a message comes from: a client or a MIDI controller, each with its number, or a note of
/// the DAW. Every source has its own gesture, head aims and flashes, and only it ends them. Only a
/// client on this computer may reach its files and its password prompt.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum InputSource {
    LocalClient(u64),
    RemoteClient(u64),
    Controller(u64),
    /// Each note is a source of its own, so its end finds what it holds even after the tracks moved
    /// and leaves the other notes alone.
    DawNote {
        channel: MidiChannel,
        number: MidiNumber,
    },
}

impl InputSource {
    /// Whether a command of this source may read or write a file by its path or ask for the system
    /// password.
    pub(crate) fn may_reach_host(self) -> bool {
        match self {
            Self::LocalClient(_) | Self::Controller(_) | Self::DawNote { .. } => true,
            Self::RemoteClient(_) => false,
        }
    }
}
