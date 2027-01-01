//! The head aim points one real head with its light open. The engine turns the angles into bytes,
//! so the client needs no travel, resolution or mixer colors.

use crate::dmx::UniverseNumber;
use crate::dmx::{ChannelAddress, DmxAddress, DmxUniverse, PatchAddress, UNIVERSE_SIZE};
use crate::runtime::target::{ColorOutput, DimOutput, Target, nearest_setting};
use crate::value::Percent;
use serde::Deserialize;
use ts_rs::TS;

/// In degrees from home, as the head counts them, before any mounting.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HeadAngles {
    pub pan_deg: f64,
    pub tilt_deg: f64,
}

/// The bytes a live tool wrote for one fixture, as the frame thread copies them over the show.
pub(crate) fn fixture_bytes_at(
    universe: UniverseNumber,
    bytes: [Option<u8>; UNIVERSE_SIZE],
) -> impl Iterator<Item = (PatchAddress, u8)> {
    DmxAddress::all()
        .zip(bytes)
        .filter_map(move |(address, byte)| Some((PatchAddress { universe, address }, byte?)))
}

/// Copies the bytes of `channel` from `dmx`.
fn take_bytes(dmx: &DmxUniverse, channel: ChannelAddress, bytes: &mut [Option<u8>; UNIVERSE_SIZE]) {
    for address in channel.bytes() {
        bytes[address.index()] = Some(dmx.channel(address));
    }
}

/// Writes what the fixture sends while it is aimed: every Dim full, every Color open and every head
/// at `angles`. Generic capabilities keep what the show sends.
pub(crate) fn aimed_bytes(
    targets: &[Target],
    angles: HeadAngles,
    bytes: &mut [Option<u8>; UNIVERSE_SIZE],
) {
    let mut dmx = DmxUniverse::new();
    let mut take = |dmx: &DmxUniverse, channel| take_bytes(dmx, channel, bytes);
    for target in targets {
        match target {
            Target::Dim(target) => match target.output {
                DimOutput::Channel(range) => {
                    range.write(&mut dmx, Percent::ONE);
                    take(&dmx, range.address);
                }
                DimOutput::OnOff { light, .. } => {
                    light.write(&mut dmx);
                    take(&dmx, light.address);
                }
                DimOutput::OnColor => {}
            },
            Target::Color(target) => {
                target.pack_open(&mut dmx);
                match &target.output {
                    ColorOutput::Mixer { mixer_colors, .. } => {
                        for mixer_color in mixer_colors.iter().flatten() {
                            take(&dmx, mixer_color.address);
                        }
                    }
                    // Only the channel of the chosen setting was written.
                    ColorOutput::Wheel { settings, .. } => {
                        if let Some(open) = nearest_setting(settings, (1.0, 1.0, 1.0)) {
                            take(&dmx, open.setting.address);
                        }
                    }
                    ColorOutput::Temperature(range) => take(&dmx, range.address),
                }
            }
            Target::Motion(target) => {
                let Some(travel) = target.travel else {
                    continue;
                };
                target.write(
                    &mut dmx,
                    travel.levels_for_degrees(angles.pan_deg, angles.tilt_deg),
                );
                for axis in [target.pan, target.tilt].into_iter().flatten() {
                    take(&dmx, axis.address);
                }
            }
            Target::Generic(_) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dmx::{ColorSpace, DmxAddress, MixerColor};
    use crate::model::{AxisTravel, DmxRange};
    use crate::runtime::motion::MotionTravel;
    use crate::runtime::mounting::Mounting;
    use crate::runtime::patched::PatchedRange;
    use crate::runtime::target::{ColorTarget, DimTarget, GenericTarget, MotionTarget};
    use strum::EnumCount;
    use uuid::Uuid;

    fn address(value: u16) -> DmxAddress {
        DmxAddress::try_from(i32::from(value)).unwrap()
    }

    fn coarse(value: u16) -> PatchedRange {
        PatchedRange {
            address: ChannelAddress {
                coarse: Some(address(value)),
                ..ChannelAddress::default()
            },
            dmx: DmxRange::new(0, 255),
        }
    }

    fn mixer(color_space: ColorSpace, mixer_colors: &[(MixerColor, u16)]) -> ColorTarget {
        let mut ranges = [None; MixerColor::COUNT];
        for (mixer_color, byte) in mixer_colors {
            ranges[mixer_color.index()] = Some(coarse(*byte));
        }
        ColorTarget::new(
            Uuid::from_u128(2),
            ColorOutput::Mixer {
                color_space,
                mixer_colors: ranges,
            },
        )
    }

    #[test]
    fn an_aimed_head_opens_its_light_and_points_at_the_angles_in_its_own_travel() {
        let dimmer = DimTarget::new(Uuid::from_u128(1), DimOutput::Channel(coarse(1)));
        let color = mixer(
            ColorSpace::Rgb,
            &[(MixerColor::Red, 2), (MixerColor::Cyan, 3)],
        );
        // 16 bit pan, 8 bit tilt.
        let pan = PatchedRange {
            address: ChannelAddress {
                coarse: Some(address(4)),
                fine: Some(address(5)),
                micro: None,
            },
            dmx: DmxRange::new(0, 0xffff),
        };
        let motion = MotionTarget::new(
            Uuid::from_u128(3),
            Some(pan),
            Some(coarse(6)),
            Some(MotionTravel {
                pan: Some(AxisTravel::new(-270.0, 270.0)),
                tilt: Some(AxisTravel::new(-135.0, 135.0)),
            }),
            Mounting::UNROTATED,
        );
        let zoom = GenericTarget::new(Uuid::from_u128(4), coarse(7), Percent::ZERO, Vec::new());
        let targets = [
            Target::Dim(dimmer),
            Target::Color(Box::new(color)),
            Target::Motion(motion),
            Target::Generic(zoom),
        ];
        let mut bytes = [None; UNIVERSE_SIZE];
        let angles = HeadAngles {
            pan_deg: 90.0,
            tilt_deg: -135.0,
        };
        aimed_bytes(&targets, angles, &mut bytes);
        // Pan +90 of -270 to +270 is level 2/3: 43690 of 65535.
        let byte = |value: u16| bytes[address(value).index()];
        assert_eq!(byte(1), Some(255), "the dimmer is full");
        assert_eq!(byte(2), Some(255), "red is full");
        assert_eq!(
            byte(3),
            Some(255),
            "a cyan LED adds light, so it is full too"
        );
        assert_eq!((byte(4), byte(5)), (Some(0xaa), Some(0xaa)));
        assert_eq!(byte(6), Some(0), "tilt at the start of its travel");
        assert_eq!(byte(7), None, "the zoom keeps what the show sends");
    }

    #[test]
    fn the_filters_of_a_cmy_mixer_open_at_zero() {
        let color = mixer(
            ColorSpace::Cmy,
            &[(MixerColor::Cyan, 1), (MixerColor::Magenta, 2)],
        );
        let mut bytes = [None; UNIVERSE_SIZE];
        let angles = HeadAngles {
            pan_deg: 0.0,
            tilt_deg: 0.0,
        };
        aimed_bytes(&[Target::Color(Box::new(color))], angles, &mut bytes);
        assert_eq!(bytes[0], Some(0));
        assert_eq!(bytes[1], Some(0));
    }

    #[test]
    fn a_head_without_a_travel_keeps_what_the_show_sends() {
        let motion = MotionTarget::new(
            Uuid::from_u128(3),
            Some(coarse(1)),
            Some(coarse(2)),
            None,
            Mounting::UNROTATED,
        );
        let mut bytes = [None; UNIVERSE_SIZE];
        let angles = HeadAngles {
            pan_deg: 10.0,
            tilt_deg: 10.0,
        };
        aimed_bytes(&[Target::Motion(motion)], angles, &mut bytes);
        assert_eq!((bytes[0], bytes[1]), (None, None));
    }
}
