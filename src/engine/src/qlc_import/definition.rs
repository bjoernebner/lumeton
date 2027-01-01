//! A fixture file of QLC+ (`.qxf`), as far as Lumeton reads it.

use serde::Deserialize;
use std::iter;

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub(super) struct Fixture {
    pub manufacturer: String,
    pub model: String,
    /// `Moving Head` or `Smoke`, for example.
    #[serde(rename = "Type")]
    pub category: String,
    #[serde(default, rename = "Channel")]
    pub channels: Vec<ChannelSpec>,
    #[serde(default, rename = "Mode")]
    pub modes: Vec<ModeSpec>,
    /// For the modes without their own.
    pub physical: Option<Physical>,
}

impl Fixture {
    /// What a type repeats for every channel of a mode.
    pub(super) fn shown_texts(&self) -> impl Iterator<Item = &String> {
        self.channels.iter().flat_map(|channel| {
            let ranges = channel.capabilities.iter();
            let ranges = ranges.flat_map(|range| [Some(&range.text), range.first.as_ref()]);
            iter::once(&channel.name).chain(ranges.flatten())
        })
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub(super) struct ChannelSpec {
    #[serde(rename = "@Name")]
    pub name: String,
    /// Says what the whole channel does; without it the capabilities do.
    #[serde(rename = "@Preset")]
    pub preset: Option<String>,
    /// The value at rest.
    #[serde(rename = "@Default")]
    pub default: Option<u8>,
    #[serde(rename = "Group")]
    pub group: Option<Group>,
    #[serde(default, rename = "Capability")]
    pub capabilities: Vec<Capability>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub(super) struct Group {
    /// 1 for a fine channel.
    #[serde(default, rename = "@Byte")]
    pub byte: u8,
    /// `Intensity` or `Maintenance`, for example.
    #[serde(default, rename = "$text")]
    pub name: String,
}

/// What a range of values of an 8 bit channel does.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub(super) struct Capability {
    #[serde(rename = "@Min")]
    pub from: u32,
    #[serde(rename = "@Max")]
    pub to: u32,
    #[serde(rename = "@Preset")]
    pub preset: Option<String>,
    /// A color, a picture or a frequency, depending on the preset. Older files call it `Res`.
    #[serde(rename = "@Res1", alias = "@Res")]
    pub first: Option<String>,
    #[serde(rename = "@Res2")]
    pub second: Option<String>,
    #[serde(default, rename = "$text")]
    pub text: String,
    #[serde(default, rename = "Alias")]
    pub aliases: Vec<Alias>,
}

/// In the mode `mode`, the channel `channel` is `with` instead while its capability is chosen.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub(super) struct Alias {
    #[serde(rename = "@Mode")]
    pub mode: String,
    #[serde(rename = "@Channel")]
    pub channel: String,
    #[serde(rename = "@With")]
    pub with: String,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub(super) struct ModeSpec {
    #[serde(rename = "@Name")]
    pub name: String,
    #[serde(default, rename = "Channel")]
    pub channels: Vec<ModeChannel>,
    #[serde(default, rename = "Head")]
    pub heads: Vec<Head>,
    #[serde(rename = "Physical")]
    pub physical: Option<Physical>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub(super) struct ModeChannel {
    /// Counts from 0.
    #[serde(rename = "@Number")]
    pub number: usize,
    #[serde(default, rename = "$text")]
    pub name: String,
}

/// A lamp of its own within the device, with the numbers of its channels.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub(super) struct Head {
    #[serde(default, rename = "Channel")]
    pub channels: Vec<usize>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(rename_all = "PascalCase", default)]
pub(super) struct Physical {
    pub dimensions: Dimensions,
    pub focus: Focus,
    pub layout: Option<Layout>,
}

/// In millimeters, 0 when unknown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub(super) struct Dimensions {
    #[serde(rename = "@Width")]
    pub width: f64,
    #[serde(rename = "@Height")]
    pub height: f64,
}

/// The travel in degrees, 0 when unknown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub(super) struct Focus {
    #[serde(rename = "@PanMax")]
    pub pan: f64,
    #[serde(rename = "@TiltMax")]
    pub tilt: f64,
}

/// How the heads are arranged.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
pub(super) struct Layout {
    #[serde(rename = "@Width")]
    pub columns: usize,
    #[serde(rename = "@Height")]
    pub rows: usize,
}
