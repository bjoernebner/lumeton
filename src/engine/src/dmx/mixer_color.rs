use serde::{Deserialize, Serialize};
use strum::{EnumCount, IntoStaticStr, VariantArray};
use ts_rs::TS;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum ColorSpace {
    Rgb,
    Cmy,
}

#[derive(
    Clone,
    Copy,
    Debug,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    Serialize,
    Deserialize,
    IntoStaticStr,
    EnumCount,
    VariantArray,
    TS,
)]
#[serde(rename_all = "camelCase")]
#[strum(serialize_all = "camelCase")]
pub enum MixerColor {
    Red,
    Green,
    Blue,
    Cyan,
    Magenta,
    Yellow,
    Amber,
    Lime,
    Indigo,
    /// GDTF `ColorAdd_GC`, between green and cyan.
    BlueGreen,
    /// GDTF `ColorAdd_RM`, between magenta and red.
    Pink,
    White,
    /// A white LED that shines a pale orange.
    WarmWhite,
    /// A white LED that shines a pale blue.
    ColdWhite,
}

impl MixerColor {
    /// The emitters beside red, green, blue and the whites, each with its hue as a fraction of the
    /// color circle. The output and the stage preview both read this table.
    pub(crate) const EXTRA_HUES: [(MixerColor, f32); 8] = [
        (MixerColor::Amber, 1.0 / 12.0),
        (MixerColor::Yellow, 1.0 / 6.0),
        (MixerColor::Lime, 0.25),
        (MixerColor::BlueGreen, 5.0 / 12.0),
        (MixerColor::Cyan, 0.5),
        (MixerColor::Indigo, 0.75),
        (MixerColor::Magenta, 5.0 / 6.0),
        (MixerColor::Pink, 11.0 / 12.0),
    ];

    pub const fn index(self) -> usize {
        self as usize
    }
}
