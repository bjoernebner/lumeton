use super::{AxisTravel, FixtureType};
use uuid::Uuid;

#[derive(Clone, Debug, PartialEq, thiserror::Error)]
pub enum FixtureTypeError {
    #[error("Part id {0} is used more than once.")]
    PartIdTaken(Uuid),
    #[error("Part {0} needs a finite offset.")]
    PartOffset(Uuid),
    #[error("Part {0} needs a finite rotation.")]
    PartRotation(Uuid),
    #[error("Parts nest more than {} deep.", FixtureType::MAX_PART_DEPTH)]
    PartsTooDeep,
    #[error("Part {0} was not found.")]
    PartNotFound(Uuid),
    #[error("Capability {0} was not found.")]
    CapabilityNotFound(Uuid),
    #[error("Capability id {0} is used more than once.")]
    CapabilityIdTaken(Uuid),
    #[error("Capability {capability_id} sits in part {part_id}, which was not found.")]
    CapabilityPartNotFound { capability_id: Uuid, part_id: Uuid },
    #[error("The fixture type has {channels} channels; a universe holds {max}.", max = FixtureType::MAX_CHANNELS)]
    TooManyChannels { channels: usize },
    #[error(
        "Capability {0} names a channel 0 or a micro byte without a fine byte; channels count from 1, and an address is coarse, coarse and fine, or coarse, fine and micro."
    )]
    NoAddress(Uuid),
    #[error("Capability {capability_id} names a DMX value beyond the {full} its address holds.")]
    ValueBeyondResolution { capability_id: Uuid, full: u32 },
    #[error("Capability {0} is a Custom capability and needs a name.")]
    CustomWithoutName(Uuid),
    #[error("A setting of capability {0} has an empty name.")]
    SettingNameEmpty(Uuid),
    #[error(
        "Motion {0} names one end of a travel in degrees; an axis names both ends of its travel, or none while it is unknown."
    )]
    TravelEndAlone(Uuid),
    #[error("Color {0} is a mixer and needs at least one color to mix.")]
    MixerWithoutColor(Uuid),
    #[error(
        "Setting \"{setting}\" of Color Wheel {capability_id} is dark and has a color; it is one or the other."
    )]
    DarkSettingWithColor {
        capability_id: Uuid,
        setting: String,
    },
    #[error("Capability {0} is no Color Mixer.")]
    NoColorMixer(Uuid),
    #[error("Color Mixer {capability_id} mixes {mixer_color} already.")]
    MixerColorTaken {
        capability_id: Uuid,
        mixer_color: &'static str,
    },
    #[error("Motion {0} needs a pan or a tilt.")]
    MotionWithoutAxis(Uuid),
    #[error("Motion {0} has a pan or tilt whose travel does not hold 0° or is shorter than {min}°; an axis names both ends of its travel, or none while it is unknown.", min = AxisTravel::MIN_LENGTH_DEG)]
    AxisTravel(Uuid),
}
