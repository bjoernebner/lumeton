use crate::dmx::{ChannelAddress, DmxUniverse};
use crate::model::{Channels, DmxRange};
use crate::value::Percent;

/// The range of a capability on a patched fixture. `from` goes out at 0 % and `to` at 100 %, in the
/// resolution of the address.
#[derive(Clone, Copy, Debug)]
pub(crate) struct PatchedRange {
    pub address: ChannelAddress,
    pub dmx: DmxRange,
}

impl PatchedRange {
    fn value_at(self, level: Percent) -> u32 {
        let (from, to) = (f64::from(self.dmx.from), f64::from(self.dmx.to));
        (from + f64::from(level.fraction()) * (to - from)).round() as u32
    }

    pub(crate) fn write(self, dmx: &mut DmxUniverse, level: Percent) {
        write_value(dmx, self.address, self.value_at(level));
    }

    /// Where `value` lies in the range. Beyond an end it counts as that end, and a range of one
    /// value is always 0.
    pub(crate) fn level_of(self, value: u32) -> Percent {
        let (from, to) = (f64::from(self.dmx.from), f64::from(self.dmx.to));
        if from == to {
            return Percent::ZERO;
        }
        Percent::from_fraction(((f64::from(value) - from) / (to - from)) as f32)
    }

    /// `None` while the fixture has no address.
    pub(crate) fn read(self, dmx: &DmxUniverse) -> Option<f32> {
        read_value(dmx, self.address).map(|value| self.level_of(value).fraction())
    }
}

/// A setting on a patched fixture: the DMX values that pick it, and the one that goes out for it
/// (`Setting::sent`).
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct PatchedSetting {
    pub address: ChannelAddress,
    pub dmx_from: u32,
    pub dmx_to: u32,
    pub sent: u32,
}

impl PatchedSetting {
    pub(crate) fn write(self, dmx: &mut DmxUniverse) {
        write_value(dmx, self.address, self.sent);
    }

    /// `None` while the fixture has no address.
    pub(crate) fn read(self, dmx: &DmxUniverse) -> Option<bool> {
        read_value(dmx, self.address).map(|value| (self.dmx_from..=self.dmx_to).contains(&value))
    }

    /// [`Self::read`], but false without an address.
    pub(crate) fn holds(self, dmx: &DmxUniverse) -> bool {
        self.read(dmx) == Some(true)
    }
}

/// `value` counts in the resolution of the channel.
pub(super) fn write_value(dmx: &mut DmxUniverse, address: ChannelAddress, value: u32) {
    let count = address.bytes().count();
    let value = value.min(Channels::full_of(count));
    for (index, byte) in address.bytes().enumerate() {
        let shift = 8 * (count - 1 - index);
        dmx.write_u8(byte, ((value >> shift) & 0xff) as u8);
    }
}

/// `None` without an address.
pub(super) fn read_value(dmx: &DmxUniverse, address: ChannelAddress) -> Option<u32> {
    address.coarse?;
    Some(
        address
            .bytes()
            .fold(0, |value, byte| (value << 8) | u32::from(dmx.channel(byte))),
    )
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::dmx::DmxAddress;

    pub(in crate::runtime) fn address(bytes: &[i32]) -> ChannelAddress {
        let at = |index: usize| {
            bytes
                .get(index)
                .map(|byte| DmxAddress::try_from(*byte).unwrap())
        };
        ChannelAddress {
            coarse: at(0),
            fine: at(1),
            micro: at(2),
        }
    }

    pub(in crate::runtime) fn range(bytes: &[i32], from: u32, to: u32) -> PatchedRange {
        PatchedRange {
            address: address(bytes),
            dmx: DmxRange::new(from, to),
        }
    }

    pub(in crate::runtime) fn bytes(dmx: &DmxUniverse, count: i32) -> Vec<u8> {
        (1..=count)
            .map(|byte| dmx.channel(DmxAddress::try_from(byte).unwrap()))
            .collect()
    }

    #[test]
    fn a_level_runs_over_the_dmx_range_of_its_capability() {
        let mut dmx = DmxUniverse::new();
        let strobe = range(&[1], 128, 255);
        strobe.write(&mut dmx, Percent::ZERO);
        assert_eq!(bytes(&dmx, 1), [128]);
        strobe.write(&mut dmx, Percent::ONE);
        assert_eq!(bytes(&dmx, 1), [255]);
        assert_eq!(strobe.read(&dmx), Some(1.0));
        // A range that runs backward sends its greater value at 0 %.
        let reversed = range(&[1], 255, 128);
        reversed.write(&mut dmx, Percent::ZERO);
        assert_eq!(bytes(&dmx, 1), [255]);
        assert_eq!(reversed.read(&dmx), Some(0.0));
    }

    #[test]
    fn a_channel_of_16_or_24_bit_sends_its_value_coarse_byte_first() {
        let mut dmx = DmxUniverse::new();
        range(&[1, 2], 0, 0xffff).write(&mut dmx, Percent::HALF);
        assert_eq!(bytes(&dmx, 2), [0x80, 0x00]);
        // The bytes need not sit side by side.
        range(&[4, 1, 3], 0, 0xff_ffff).write(&mut dmx, Percent::ONE);
        assert_eq!(bytes(&dmx, 4), [0xff, 0x00, 0xff, 0xff]);
        write_value(&mut dmx, address(&[1, 2]), 0x1234);
        assert_eq!(bytes(&dmx, 2), [0x12, 0x34]);
        assert_eq!(read_value(&dmx, address(&[1, 2])), Some(0x1234));
        assert_eq!(read_value(&dmx, ChannelAddress::default()), None);
    }
}
