use crate::dmx::{ChannelAddress, ColorSpace, DmxAddress, MixerColor};
use crate::value::{Color, Percent};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use ts_rs::TS;
use uuid::Uuid;

/// Which kind of group holds a capability. Dim, Color and Motion have a group each; a Generic group
/// holds everything else.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum HeldBy {
    Dim,
    Color,
    Motion,
    Generic,
}

impl std::fmt::Display for HeldBy {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Dim => "Dim",
            Self::Color => "Color",
            Self::Motion => "Motion",
            Self::Generic => "Generic",
        })
    }
}

/// The DMX values for 0 % and 100 %, in the resolution of the address (0 to 255, 65535 or
/// 16777215).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct DmxRange {
    pub from: u32,
    pub to: u32,
}

impl DmxRange {
    pub(crate) const fn new(from: u32, to: u32) -> Self {
        Self { from, to }
    }
}

/// The color a setting shows. Hue and saturation are fractions of 1.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct CapabilityColor {
    hue: Percent,
    saturation: Percent,
}

impl CapabilityColor {
    pub(crate) fn new(color: Color) -> Self {
        Self {
            hue: color.hue(),
            saturation: color.saturation(),
        }
    }

    pub(crate) fn color(self) -> Color {
        Color::new(self.hue, self.saturation)
    }
}

/// The channels one address of a capability uses, counted from 1 as in a manual: coarse, plus fine
/// and micro for 16 and 24 bit, wherever the fixture has them (`3`, `3+4`, `3+4+5`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Channels {
    pub coarse: u16,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub fine: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub micro: Option<u16>,
}

impl Channels {
    pub(crate) const MAX_BYTES: usize = 3;

    pub(crate) const fn of_8_bit(coarse: u16) -> Self {
        Self {
            coarse,
            fine: None,
            micro: None,
        }
    }

    /// Coarse first. `None` without a channel or with more than three.
    pub(crate) fn of_channels(channels: &[u16]) -> Option<Self> {
        match *channels {
            [coarse] => Some(Self::of_8_bit(coarse)),
            [coarse, fine] => Some(Self {
                coarse,
                fine: Some(fine),
                micro: None,
            }),
            [coarse, fine, micro] => Some(Self {
                coarse,
                fine: Some(fine),
                micro: Some(micro),
            }),
            _ => None,
        }
    }

    /// Coarse first.
    pub(crate) fn channels(self) -> impl Iterator<Item = u16> {
        [Some(self.coarse), self.fine, self.micro]
            .into_iter()
            .flatten()
    }

    /// 1 (8 bit), 2 (16 bit) or 3 (24 bit).
    pub(crate) fn bytes(self) -> usize {
        self.channels().count()
    }

    /// The greatest DMX value with this many bytes.
    pub(crate) fn full_of(bytes: usize) -> u32 {
        match bytes {
            0 => 0,
            1 => 0xff,
            2 => 0xffff,
            _ => 0xff_ffff,
        }
    }

    /// The greatest DMX value of the address.
    pub(crate) fn full(self) -> u32 {
        Self::full_of(self.bytes())
    }

    /// The lowest channel that two bytes share, e.g. `3` of `3+3`.
    pub(crate) fn repeated_channel(self) -> Option<u16> {
        let channels: Vec<u16> = self.channels().collect();
        let repeated = channels
            .iter()
            .enumerate()
            .filter(|(place, channel)| channels[..*place].contains(channel));
        repeated.map(|(_, channel)| *channel).min()
    }

    /// A channel both addresses write.
    pub(crate) fn shares_channel(self, other: Self) -> Option<u16> {
        self.channels()
            .filter(|channel| other.channels().any(|theirs| theirs == *channel))
            .min()
    }

    /// The absolute addresses of a fixture at `start`; `None` past the end of the universe.
    pub(crate) fn address(self, start: DmxAddress) -> Option<ChannelAddress> {
        let at = |channel: Option<u16>| -> Option<Option<DmxAddress>> {
            match channel {
                Some(channel) => Some(Some(start.offset(usize::from(channel.checked_sub(1)?))?)),
                None => Some(None),
            }
        };
        Some(ChannelAddress {
            coarse: Some(at(Some(self.coarse))??),
            fine: at(self.fine)?,
            micro: at(self.micro)?,
        })
    }

    /// Channels count from 1, and a micro byte needs a fine byte.
    pub(super) fn is_address(self) -> bool {
        self.channels().all(|channel| channel >= 1) && (self.micro.is_none() || self.fine.is_some())
    }

    fn moved(self, moved: &impl Fn(u16) -> u16) -> Self {
        Self {
            coarse: moved(self.coarse),
            fine: self.fine.map(moved),
            micro: self.micro.map(moved),
        }
    }
}

/// The DMX values a level runs over: `dmx_from` at 0 %, `dmx_to` at 100 %. For a channel that runs
/// backward `dmx_from` is the greater one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChannelRange {
    pub ch: Channels,
    pub dmx_from: u32,
    pub dmx_to: u32,
}

impl ChannelRange {
    pub(crate) const fn new(ch: Channels, dmx_from: u32, dmx_to: u32) -> Self {
        Self {
            ch,
            dmx_from,
            dmx_to,
        }
    }

    pub(crate) fn level_range(self) -> DmxRange {
        DmxRange::new(self.dmx_from, self.dmx_to)
    }

    /// The smallest and the greatest DMX value.
    pub(crate) fn span(self) -> (u32, u32) {
        (
            self.dmx_from.min(self.dmx_to),
            self.dmx_from.max(self.dmx_to),
        )
    }
}

/// One named stretch of DMX values, as the manual of a fixture lists them, e.g. a position of a
/// color wheel. It lies on the address of its capability and may say what the fixture shows there.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Setting {
    pub name: String,
    /// Inclusive, in the resolution of the address.
    pub dmx_from: u32,
    pub dmx_to: u32,
    /// The color the setting puts into the beam.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub color: Option<CapabilityColor>,
    /// The picture the setting puts into the beam, by its name in the source file (GDTF
    /// `MediaFileName`), or in the factory library for a type without such a file. Without a picture
    /// of this name the stage draws a built-in pattern.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub image: Option<String>,
    /// The light is dark here, e.g. a closed shutter. A setting of a color wheel is dark or has a
    /// color.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(optional, as = "Option<bool>")]
    pub dark: bool,
}

impl Setting {
    pub(crate) fn new(name: &str, dmx_from: u32, dmx_to: u32) -> Self {
        Self {
            name: name.to_owned(),
            dmx_from,
            dmx_to,
            color: None,
            image: None,
            dark: false,
        }
    }

    #[cfg(test)]
    pub(crate) fn with_color(mut self, color: Color) -> Self {
        self.color = Some(CapabilityColor::new(color));
        self
    }

    #[cfg(test)]
    pub(crate) fn with_image(mut self, image: &str) -> Self {
        self.image = Some(image.to_owned());
        self
    }

    pub(crate) fn dark(mut self) -> Self {
        self.dark = true;
        self
    }

    /// The DMX value that picks the setting: the middle of its range, because a wheel wobbles at
    /// the edge of a position.
    pub(crate) fn sent(&self) -> u32 {
        self.dmx_from + self.dmx_to.saturating_sub(self.dmx_from) / 2
    }

    pub(crate) fn overlaps(&self, other: &Self) -> bool {
        self.dmx_from <= other.dmx_to && other.dmx_from <= self.dmx_to
    }
}

/// One axis of a Motion: where it writes, and the angles at the start and the end of its range, 0
/// degrees being home. Both angles or none; without them the head stays in home.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MotionAxis {
    pub range: ChannelRange,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub from_deg: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub to_deg: Option<f64>,
}

impl MotionAxis {
    /// `None` when the angles are unknown.
    pub(crate) fn travel(&self) -> Option<AxisTravel> {
        self.from_deg
            .zip(self.to_deg)
            .map(|(from, to)| AxisTravel::new(from, to))
    }
}

/// What a capability is and where it writes. Lumeton mixes the Dim kinds (`Dim`, `OnOff`,
/// `VirtualDimmer`), the Color kinds (`ColorMixer`, `ColorWheel`, `ColorTemperature`) and Motion;
/// every other kind plays a level over its range, and its settings name values for a scene. Two
/// channels of their own, such as strobe rate and duration, are two capabilities.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum CapabilityBody {
    Dim(LevelPlay),
    /// A light that is only on or off, e.g. through a shutter: 0 % picks the first dark setting,
    /// anything above the first other one.
    OnOff {
        ch: Channels,
        settings: Vec<Setting>,
    },
    /// A dimmer the fixture does not have: it dims a color of its part. It scales a mixer, and it
    /// turns a color wheel to its first dark setting at 0 %.
    VirtualDimmer {},
    ColorMixer {
        color_space: ColorSpace,
        #[ts(as = "HashMap<MixerColor, ChannelRange>")]
        ranges: BTreeMap<MixerColor, ChannelRange>,
    },
    /// The wheel jumps to the setting with the nearest color. Only a virtual dimmer turns it to a
    /// dark one.
    ColorWheel {
        ch: Channels,
        settings: Vec<Setting>,
    },
    /// A Kelvin channel. The start of the range is its warm end.
    ColorTemperature(LevelPlay),
    /// Pan about the part's Z axis, tilt about its X axis. Either may be missing.
    Motion {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        pan: Option<MotionAxis>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        tilt: Option<MotionAxis>,
    },
    /// The level is the rate.
    Strobe(LevelPlay),
    /// A setting without an image is open.
    Gobo(LevelPlay),
    GoboRotation(LevelPlay),
    Prism(LevelPlay),
    Focus(LevelPlay),
    Zoom(LevelPlay),
    Iris(LevelPlay),
    Frost(LevelPlay),
    Fog(LevelPlay),
    Haze(LevelPlay),
    /// Anything else, e.g. a reset or a macro. Only this kind has a name of its own.
    Custom {
        name: String,
        range: ChannelRange,
        #[serde(default)]
        settings: Vec<Setting>,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct LevelPlay {
    pub range: ChannelRange,
    #[serde(default)]
    pub settings: Vec<Setting>,
}

/// The DMX values a capability uses on an address, the smaller first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct UsedSpan {
    pub ch: Channels,
    pub dmx_from: u32,
    pub dmx_to: u32,
}

impl UsedSpan {
    fn of_range(range: ChannelRange) -> Self {
        let (dmx_from, dmx_to) = range.span();
        Self {
            ch: range.ch,
            dmx_from,
            dmx_to,
        }
    }

    /// The channel on which a value could mean both, if any.
    pub(crate) fn collides(self, other: Self) -> Option<u16> {
        if self.ch == other.ch {
            let overlap = self.dmx_from <= other.dmx_to && other.dmx_from <= self.dmx_to;
            return overlap.then_some(self.ch.coarse);
        }
        self.ch.shares_channel(other.ch)
    }
}

impl CapabilityBody {
    pub(crate) fn held_by(&self) -> HeldBy {
        match self {
            Self::Dim(_) | Self::OnOff { .. } | Self::VirtualDimmer {} => HeldBy::Dim,
            Self::ColorMixer { .. } | Self::ColorWheel { .. } | Self::ColorTemperature(_) => {
                HeldBy::Color
            }
            Self::Motion { .. } => HeldBy::Motion,
            // No wildcard: a new kind has to say which group holds it.
            Self::Strobe(_)
            | Self::Gobo(_)
            | Self::GoboRotation(_)
            | Self::Prism(_)
            | Self::Focus(_)
            | Self::Zoom(_)
            | Self::Iris(_)
            | Self::Frost(_)
            | Self::Fog(_)
            | Self::Haze(_)
            | Self::Custom { .. } => HeldBy::Generic,
        }
    }

    #[cfg(test)]
    pub(crate) fn kind_name(&self) -> &'static str {
        match self {
            Self::Dim(_) => "Dim",
            Self::OnOff { .. } => "On/Off",
            Self::VirtualDimmer {} => "Virtual Dimmer",
            Self::ColorMixer { .. } => "Color Mixer",
            Self::ColorWheel { .. } => "Color Wheel",
            Self::ColorTemperature(_) => "Color Temperature",
            Self::Motion { .. } => "Motion",
            Self::Strobe(_) => "Strobe",
            Self::Gobo(_) => "Gobo",
            Self::GoboRotation(_) => "Gobo Rotation",
            Self::Prism(_) => "Prism",
            Self::Focus(_) => "Focus",
            Self::Zoom(_) => "Zoom",
            Self::Iris(_) => "Iris",
            Self::Frost(_) => "Frost",
            Self::Fog(_) => "Fog",
            Self::Haze(_) => "Haze",
            Self::Custom { .. } => "Custom",
        }
    }

    /// Whether the capability is a dimmer with its own bytes, which dims its part and the parts
    /// below. A virtual dimmer is in the bytes of its color.
    pub(crate) fn dims_lights(&self) -> bool {
        matches!(self, Self::Dim(_) | Self::OnOff { .. })
    }

    /// `None` for a kind that plays no level.
    fn level(&self) -> Option<(ChannelRange, &[Setting])> {
        match self {
            Self::OnOff { .. }
            | Self::VirtualDimmer {}
            | Self::ColorMixer { .. }
            | Self::ColorWheel { .. }
            | Self::Motion { .. } => None,
            Self::Dim(level)
            | Self::ColorTemperature(level)
            | Self::Strobe(level)
            | Self::Gobo(level)
            | Self::GoboRotation(level)
            | Self::Prism(level)
            | Self::Focus(level)
            | Self::Zoom(level)
            | Self::Iris(level)
            | Self::Frost(level)
            | Self::Fog(level)
            | Self::Haze(level) => Some((level.range, &level.settings)),
            Self::Custom {
                range, settings, ..
            } => Some((*range, settings)),
        }
    }

    pub(crate) fn ranges(&self) -> Vec<ChannelRange> {
        match self {
            Self::ColorMixer { ranges, .. } => ranges.values().copied().collect(),
            Self::Motion { pan, tilt } => [pan, tilt]
                .into_iter()
                .flatten()
                .map(|axis| axis.range)
                .collect(),
            _ => self.level().map(|(range, _)| range).into_iter().collect(),
        }
    }

    /// In the order the user keeps them.
    pub(crate) fn settings(&self) -> &[Setting] {
        match self {
            Self::OnOff { settings, .. } | Self::ColorWheel { settings, .. } => settings,
            _ => self.level().map_or(&[], |(_, settings)| settings),
        }
    }

    pub(crate) fn has_dark_setting(&self) -> bool {
        self.settings().iter().any(|setting| setting.dark)
    }

    /// The one address on which all settings lie. `None` for a mixer, a Motion and a virtual
    /// dimmer.
    pub(crate) fn ch(&self) -> Option<Channels> {
        match self {
            Self::OnOff { ch, .. } | Self::ColorWheel { ch, .. } => Some(*ch),
            _ => self.level().map(|(range, _)| range.ch),
        }
    }

    /// The range a Generic group plays. `None` for the Dim, Color and Motion kinds.
    pub(crate) fn played_range(&self) -> Option<ChannelRange> {
        if self.held_by() != HeldBy::Generic {
            return None;
        }
        self.ranges().first().copied()
    }

    /// The ranges, then the settings.
    pub(crate) fn used_spans(&self) -> Vec<UsedSpan> {
        let ranges = self.ranges().into_iter().map(UsedSpan::of_range);
        let settings = self.ch().into_iter().flat_map(|ch| {
            self.settings().iter().map(move |setting| UsedSpan {
                ch,
                dmx_from: setting.dmx_from.min(setting.dmx_to),
                dmx_to: setting.dmx_from.max(setting.dmx_to),
            })
        });
        ranges.chain(settings).collect()
    }

    /// Each once, in the order the capability names them.
    pub(crate) fn addresses(&self) -> Vec<Channels> {
        let mut addresses: Vec<Channels> = self.ch().into_iter().collect();
        for range in self.ranges() {
            if !addresses.contains(&range.ch) {
                addresses.push(range.ch);
            }
        }
        addresses
    }

    /// Each once, from the lowest.
    pub(crate) fn channels(&self) -> Vec<u16> {
        let mut channels: Vec<u16> = self
            .addresses()
            .into_iter()
            .flat_map(Channels::channels)
            .collect();
        channels.sort_unstable();
        channels.dedup();
        channels
    }

    pub(super) fn move_channels(&mut self, moved: &impl Fn(u16) -> u16) {
        let follow = |range: &mut ChannelRange| range.ch = range.ch.moved(moved);
        match self {
            Self::VirtualDimmer {} => {}
            Self::ColorMixer { ranges, .. } => ranges.values_mut().for_each(follow),
            Self::Motion { pan, tilt } => {
                for axis in [pan, tilt].into_iter().flatten() {
                    follow(&mut axis.range);
                }
            }
            Self::OnOff { ch, .. } | Self::ColorWheel { ch, .. } => *ch = ch.moved(moved),
            Self::Dim(level)
            | Self::ColorTemperature(level)
            | Self::Strobe(level)
            | Self::Gobo(level)
            | Self::GoboRotation(level)
            | Self::Prism(level)
            | Self::Focus(level)
            | Self::Zoom(level)
            | Self::Iris(level)
            | Self::Frost(level)
            | Self::Fog(level)
            | Self::Haze(level) => follow(&mut level.range),
            Self::Custom { range, .. } => follow(range),
        }
    }
}

/// One thing a fixture can do: the part it sits in, and the channels and DMX values it writes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Capability {
    pub id: Uuid,
    /// `None` for the fixture itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub part_id: Option<Uuid>,
    #[serde(flatten)]
    pub body: CapabilityBody,
}

impl Capability {
    pub(crate) fn new(id: Uuid, body: CapabilityBody) -> Self {
        Self {
            id,
            part_id: None,
            body,
        }
    }

    pub(crate) fn in_part(mut self, part_id: Option<Uuid>) -> Self {
        self.part_id = part_id;
        self
    }

    pub(crate) fn held_by(&self) -> HeldBy {
        self.body.held_by()
    }

    /// A Custom one by its name, any other by its kind.
    #[cfg(test)]
    pub(crate) fn shown_name(&self) -> &str {
        match &self.body {
            CapabilityBody::Custom { name, .. } => name,
            body => body.kind_name(),
        }
    }
}

/// The angles of an axis at the DMX start and end of its range. Home, at 0 degrees, lies between
/// them; the end may be the smaller one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct AxisTravel {
    pub from_deg: f64,
    pub to_deg: f64,
}

impl AxisTravel {
    pub(crate) const MIN_LENGTH_DEG: f64 = 1.0;

    pub(crate) const fn new(from_deg: f64, to_deg: f64) -> Self {
        Self { from_deg, to_deg }
    }

    /// Finite, at least `MIN_LENGTH_DEG` long and holding 0 degrees.
    pub(crate) fn is_travel(self) -> bool {
        self.from_deg.is_finite()
            && self.to_deg.is_finite()
            && (self.to_deg - self.from_deg).abs() >= Self::MIN_LENGTH_DEG
            && self.from_deg.min(self.to_deg) <= 0.0
            && self.from_deg.max(self.to_deg) >= 0.0
    }

    /// The level that points the axis at `degrees` from home. Beyond the travel it leaves 0 to 1.
    pub(crate) fn level_for_degrees(self, degrees: f64) -> f64 {
        (degrees - self.from_deg) / (self.to_deg - self.from_deg)
    }

    pub(crate) fn degrees_for_level(self, level: f64) -> f64 {
        self.from_deg + level * (self.to_deg - self.from_deg)
    }
}
