//! DMX: what a fixture channel means and how bytes land in the universe.

mod address;
mod mixer_color;
mod universe;

pub(crate) use address::ChannelAddress;
pub use address::{DmxAddress, PatchAddress};
pub use mixer_color::ColorSpace;
pub(crate) use mixer_color::MixerColor;
pub use universe::{DmxUniverse, DmxUniverses, StageUniverses, UNIVERSE_SIZE, UniverseNumber};
