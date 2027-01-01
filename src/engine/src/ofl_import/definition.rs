//! The JSON of an OFL fixture file (`schemas/fixture.json` of the OFL), as far as Lumeton reads it.
//! Unknown fields are ignored, because the OFL adds new ones.

use serde::de::{MapAccess, Visitor};
use serde::{Deserialize, Deserializer};
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::fmt;
use std::marker::PhantomData;

/// A device. A file that only names its new place (`redirect_to`) has no modes.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Fixture {
    #[serde(default)]
    pub name: String,
    /// A file from the website of the OFL names its manufacturer by this key, one from the repository
    /// not at all.
    #[serde(default)]
    pub manufacturer_key: String,
    #[serde(default)]
    pub redirect_to: Option<String>,
    #[serde(default)]
    pub categories: Vec<String>,
    #[serde(default)]
    pub physical: Physical,
    #[serde(default)]
    pub matrix: Option<MatrixSpec>,
    #[serde(default)]
    pub wheels: HashMap<String, Wheel>,
    #[serde(default)]
    pub available_channels: HashMap<String, ChannelSpec>,
    /// Channels that repeat per pixel or group. `$pixelKey` in their texts stands for its name.
    #[serde(default)]
    pub template_channels: HashMap<String, ChannelSpec>,
    #[serde(default)]
    pub modes: Vec<ModeSpec>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Physical {
    /// Width, height and depth in millimeters.
    pub dimensions: Option<[f64; 3]>,
    pub matrix_pixels: Option<MatrixPixels>,
}

/// In millimeters.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub(super) struct MatrixPixels {
    #[serde(default)]
    pub dimensions: [f64; 3],
    #[serde(default)]
    pub spacing: [f64; 3],
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct MatrixSpec {
    pub pixel_count: Option<[usize; 3]>,
    /// By z, y and x; null where the grid has no pixel.
    pub pixel_keys: Option<Vec<Vec<Vec<Option<String>>>>>,
    /// In the order of the file, which `eachPixelGroup` follows.
    #[serde(default, deserialize_with = "in_order")]
    pub pixel_groups: Vec<(String, GroupSpec)>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(untagged)]
pub(super) enum GroupSpec {
    /// `all`: every pixel.
    All(String),
    Keys(Vec<String>),
    /// The pixels that match every condition: `<=6`, `even` or `3n+1` for a place on an axis, or a
    /// pattern for the name.
    Where {
        #[serde(default)]
        x: Vec<String>,
        #[serde(default)]
        y: Vec<String>,
        #[serde(default)]
        z: Vec<String>,
        #[serde(default)]
        name: Vec<String>,
    },
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub(super) struct Wheel {
    pub slots: Vec<WheelSlot>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct WheelSlot {
    #[serde(rename = "type")]
    pub kind: SlotKind,
    pub name: Option<String>,
    /// `#rrggbb`; several for a split slot.
    #[serde(default)]
    pub colors: Vec<String>,
    pub color_temperature: Option<Value>,
    /// The picture of a gobo, e.g. `gobos/bubbles`.
    pub resource: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub(super) enum SlotKind {
    Open,
    Closed,
    Color,
    Gobo,
    AnimationGoboStart,
    AnimationGoboEnd,
    Prism,
    Iris,
    Frost,
    #[serde(other)]
    Other,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ChannelSpec {
    /// Without one the key of the channel is the name.
    pub name: Option<String>,
    /// The channels for the fine and the micro byte.
    #[serde(default)]
    pub fine_channel_aliases: Vec<String>,
    /// The resolution of its DMX values. Without one that of all its bytes.
    pub dmx_value_resolution: Option<Resolution>,
    /// A DMX value or a share such as `50%`.
    pub default_value: Option<Value>,
    #[serde(default)]
    capabilities: Vec<Capability>,
    /// For a channel with only one capability.
    capability: Option<Capability>,
}

impl ChannelSpec {
    pub(super) fn capabilities(&self) -> impl Iterator<Item = &Capability> {
        self.capabilities.iter().chain(&self.capability)
    }

    pub(super) fn value_bytes(&self) -> usize {
        match self.dmx_value_resolution {
            Some(Resolution::Bits8) => 1,
            Some(Resolution::Bits16) => 2,
            Some(Resolution::Bits24) => 3,
            None => 1 + self.fine_channel_aliases.len(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub(super) enum Resolution {
    #[serde(rename = "8bit")]
    Bits8,
    #[serde(rename = "16bit")]
    Bits16,
    #[serde(rename = "24bit")]
    Bits24,
}

/// What a stretch of a channel does: its `type` and the matching fields.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(transparent)]
pub(super) struct Capability(Map<String, Value>);

impl Capability {
    pub(super) fn field(&self, name: &str) -> Option<&Value> {
        self.0.get(name)
    }

    pub(super) fn text(&self, name: &str) -> Option<&str> {
        self.field(name)?.as_str()
    }

    pub(super) fn is(&self, name: &str) -> bool {
        self.field(name).and_then(Value::as_bool) == Some(true)
    }

    pub(super) fn kind(&self) -> &str {
        self.text("type").unwrap_or_default()
    }

    /// `None` means the whole channel.
    pub(super) fn dmx_range(&self) -> Option<(u32, u32)> {
        let ends = self.field("dmxRange")?.as_array()?;
        let end = |at: usize| {
            let value = ends.get(at)?.as_u64()?;
            u32::try_from(value).ok()
        };
        Some((end(0)?, end(1)?))
    }

    /// The channel that a switching channel becomes while its trigger has this capability.
    pub(super) fn switched_to(&self, alias: &str) -> Option<&str> {
        self.field("switchChannels")?.get(alias)?.as_str()
    }

    pub(super) fn switches(&self) -> impl Iterator<Item = &String> {
        self.field("switchChannels")
            .and_then(Value::as_object)
            .into_iter()
            .flat_map(Map::keys)
    }

    /// The fields that hold a value: all but type, place and remarks.
    pub(super) fn entities(&self) -> impl Iterator<Item = (&String, &Value)> {
        const ABOUT: [&str; 6] = [
            "type",
            "dmxRange",
            "comment",
            "helpWanted",
            "menuClick",
            "switchChannels",
        ];
        self.0
            .iter()
            .filter(|(name, _)| !ABOUT.contains(&name.as_str()))
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub(super) struct ModeSpec {
    pub name: String,
    /// Overrides those of the device.
    #[serde(default)]
    pub physical: Physical,
    pub channels: Vec<ModeChannel>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(untagged)]
pub(super) enum ModeChannel {
    /// A channel without a function.
    Unused(()),
    Key(String),
    #[serde(rename_all = "camelCase")]
    PerPixel {
        repeat_for: RepeatFor,
        channel_order: ChannelOrder,
        template_channels: Vec<Option<String>>,
    },
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(untagged)]
pub(super) enum RepeatFor {
    Keys(Vec<String>),
    /// `eachPixelGroup`, `eachPixelABC`, or the axes with the fastest first (`eachPixelXYZ`).
    Each(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) enum ChannelOrder {
    PerPixel,
    PerChannel,
}

/// Keeps the order of the file.
fn in_order<'de, D, T>(deserializer: D) -> Result<Vec<(String, T)>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    struct Pairs<T>(PhantomData<T>);

    impl<'de, T: Deserialize<'de>> Visitor<'de> for Pairs<T> {
        type Value = Vec<(String, T)>;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
            formatter.write_str("an object")
        }

        fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
            let mut pairs = Vec::new();
            while let Some(pair) = map.next_entry()? {
                pairs.push(pair);
            }
            Ok(pairs)
        }
    }

    deserializer.deserialize_map(Pairs(PhantomData))
}
