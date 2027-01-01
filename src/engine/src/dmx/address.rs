use super::{UNIVERSE_SIZE, UniverseNumber};
use crate::value::OutOfRange;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// A DMX channel of a universe, 1 to 512.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[serde(try_from = "i32", into = "u16")]
#[ts(as = "u16")]
pub struct DmxAddress(u16);

impl DmxAddress {
    pub const FIRST: Self = Self(1);
    pub const LAST: Self = Self(UNIVERSE_SIZE as u16);

    pub fn value(self) -> u16 {
        self.0
    }

    /// `None` past the end of the universe.
    pub fn offset(self, offset: usize) -> Option<Self> {
        let value = usize::from(self.0).checked_add(offset)?;
        if value > UNIVERSE_SIZE {
            return None;
        }
        Some(Self(u16::try_from(value).ok()?))
    }

    pub fn all() -> impl Iterator<Item = Self> {
        (1..=UNIVERSE_SIZE as u16).map(Self)
    }

    pub(crate) fn index(self) -> usize {
        usize::from(self.0) - 1
    }
}

impl TryFrom<i32> for DmxAddress {
    type Error = OutOfRange;

    fn try_from(value: i32) -> Result<Self, OutOfRange> {
        let value = OutOfRange::check("Address", value, 1, UNIVERSE_SIZE as i32)?;
        Ok(Self(value as u16))
    }
}

impl From<DmxAddress> for u16 {
    fn from(address: DmxAddress) -> Self {
        address.0
    }
}

/// The universe and first address of a fixture, written `2.101`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PatchAddress {
    pub universe: UniverseNumber,
    pub address: DmxAddress,
}

impl PatchAddress {
    #[cfg(test)]
    pub(crate) const FIRST: Self = Self {
        universe: UniverseNumber::FIRST,
        address: DmxAddress::FIRST,
    };
}

/// The addresses of one logical channel: coarse, plus fine and micro for 16 and 24 bit.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct ChannelAddress {
    pub coarse: Option<DmxAddress>,
    pub fine: Option<DmxAddress>,
    pub micro: Option<DmxAddress>,
}

impl ChannelAddress {
    /// Coarse first.
    pub(crate) fn bytes(self) -> impl Iterator<Item = DmxAddress> {
        [self.coarse, self.fine, self.micro]
            .into_iter()
            .map_while(|byte| byte)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_1_to_512_is_an_address() {
        assert!(DmxAddress::try_from(0).is_err());
        assert!(DmxAddress::try_from(-1).is_err());
        assert!(DmxAddress::try_from(513).is_err());
        assert_eq!(DmxAddress::try_from(512).map(DmxAddress::value), Ok(512));
    }

    #[test]
    fn an_offset_stops_at_the_end_of_the_universe() {
        let start = DmxAddress::try_from(510).unwrap();
        assert_eq!(start.offset(2).map(DmxAddress::value), Some(512));
        assert_eq!(start.offset(3), None);
        assert_eq!(DmxAddress::all().count(), UNIVERSE_SIZE);
    }
}
