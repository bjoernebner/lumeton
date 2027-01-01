//! Turns the presets of a QLC+ channel into functions with a GDTF attribute, which `type_proposal`
//! reads. Only a preset says what a channel or a range of its values does. Names, groups and texts
//! are free words of whoever wrote the file, so what has no preset stays unread, with its text.
//!
//! How neighbouring ranges become one function says `type_proposal::stretch`; what is left over
//! goes to the Custom capability of the channel.

use super::QlcModeRejection;
use super::definition::{Capability, Fixture, Physical};
use super::layout::PlacedChannel;
use crate::model::Channels;
#[cfg(test)]
use crate::type_proposal::SourceChannel;
use crate::type_proposal::attribute::{
    CTC, DIMMER, PAN, TILT, ULTRAVIOLET, added_color, are_filters, filter_color,
};
use crate::type_proposal::stretch::{
    COLOR_MACRO, COLOR_WHEEL, COLOR_WHEEL_INDEX, EFFECT_STROBE, Ends, FOG, GOBO, GOBO_ROTATION,
    GOBO_SHAKE, GOBO_WHEEL_INDEX, GOBO_WHEEL_SPIN, HAZE, LEFT_OVER, Meaning, PRISM, PRISM_ROTATION,
    PULSE_STROBE, RANDOM_STROBE, SHUTTER, STROBE, Stretch, color_of_hex, function_over,
    level_function, settle, shutter_ends,
};
use crate::type_proposal::{ReadChannel, ReadFunction, ReadSet};
use std::collections::{HashMap, HashSet};
use uuid::Uuid;

/// The last value of a QLC+ capability, which always counts in 8 bit.
const FULL: u32 = 255;

const RISING: Ends<'static> = Ends::percent(1.0, 100.0);
const FALLING: Ends<'static> = Ends::percent(100.0, 1.0);

/// The picture that stands for no gobo.
const OPEN_PICTURE: &str = "Others/open.svg";
/// An old way to draw a gobo wheel that spins.
const RAINBOW_PICTURE: &str = "Others/rainbow.png";

/// The groups that set up a device or run its programs.
#[cfg(test)]
const NOT_PLAYED: [&str; 4] = ["Effect", "Speed", "Maintenance", "Nothing"];

fn is_dimmer(preset: &str) -> bool {
    [
        "IntensityMasterDimmer",
        "IntensityDimmer",
        "IntensityValue",
        "IntensityLightness",
    ]
    .contains(&preset)
}

/// The color of a light, in the words of [`added_color`] or `UV`.
fn color_of_light(preset: &str) -> Option<&str> {
    let color = preset.strip_prefix("Intensity")?;
    (color == "UV" || added_color(color).is_some()).then_some(color)
}

/// What only the whole device and all channels of a mode together tell.
#[derive(Debug)]
pub(super) struct ModeFacts<'a> {
    physical: &'a Physical,
    /// What a dimmer sets: a light, or the output of a fog machine without one.
    dimmer: &'static str,
    /// The mode mixes its color.
    mixes: bool,
    /// The heads that only have filters: cyan, magenta and yellow.
    filtered: HashSet<Option<usize>>,
}

impl<'a> ModeFacts<'a> {
    pub(super) fn of(
        channels: &[PlacedChannel<'_>],
        fixture: &Fixture,
        physical: &'a Physical,
    ) -> Self {
        let mut colors: HashMap<Option<usize>, HashSet<&str>> = HashMap::new();
        for channel in channels {
            if let Some(color) = channel.spec.preset.as_deref().and_then(color_of_light) {
                colors.entry(channel.head).or_default().insert(color);
            }
        }
        let mut mixed = colors.values().flatten();
        let mixes = mixed.any(|color| added_color(color).is_some());
        let filtered = colors.iter().filter(|(_, colors)| are_filters(colors));
        let filtered = filtered.map(|(head, _)| *head).collect();
        Self {
            physical,
            dimmer: match fixture.category.as_str() {
                "Smoke" if colors.is_empty() => FOG,
                "Hazer" if colors.is_empty() => HAZE,
                _ => DIMMER,
            },
            mixes,
            filtered,
        }
    }

    fn axis(&self, attribute: &'static str) -> Meaning<'static> {
        let degrees = if attribute == PAN {
            self.physical.focus.pan
        } else {
            self.physical.focus.tilt
        };
        let ends = if degrees > 0.0 {
            Ends::between(0.0, degrees, "deg")
        } else {
            Ends::WHOLE
        };
        Meaning::Level { attribute, ends }
    }

    /// The meaning of a channel with a preset.
    fn of_channel(&self, preset: &str, head: Option<usize>) -> Meaning<'static> {
        let level = |attribute, ends| Meaning::Level { attribute, ends };
        if let Some(color) = color_of_light(preset) {
            let filter = filter_color(color).filter(|_| self.filtered.contains(&head));
            let light = filter.or_else(|| added_color(color));
            return level(light.unwrap_or(ULTRAVIOLET), Ends::WHOLE);
        }
        match preset {
            _ if is_dimmer(preset) => level(self.dimmer, Ends::WHOLE),
            "NoFunction" => Meaning::Nothing,
            "PositionPan" => self.axis(PAN),
            "PositionTilt" => self.axis(TILT),
            // `ColorCTCMixer` does not say which end is the warm one.
            "ColorCTOMixer" => level(CTC, Ends::percent(0.0, -100.0)),
            "ColorCTBMixer" => level(CTC, Ends::WHOLE),
            "ColorWheel" => Meaning::Named(COLOR_WHEEL_INDEX),
            "GoboWheel" => Meaning::Named(GOBO_WHEEL_INDEX),
            "GoboIndex" => level(GOBO_ROTATION, Ends::between(0.0, 360.0, "deg")),
            "ShutterStrobeSlowFast" => level(STROBE, RISING),
            "ShutterStrobeFastSlow" => level(STROBE, FALLING),
            "ShutterIrisMinToMax" => level("Iris", Ends::WHOLE),
            "ShutterIrisMaxToMin" => level("Iris", Ends::percent(100.0, 0.0)),
            "BeamFocusNearFar" => level("Focus1", RISING),
            "BeamFocusFarNear" => level("Focus1", FALLING),
            "BeamZoomSmallBig" => level("Zoom", RISING),
            "BeamZoomBigSmall" => level("Zoom", FALLING),
            "PrismRotationSlowFast" | "PrismRotationFastSlow" => Meaning::Named(PRISM_ROTATION),
            _ => Meaning::LeftOver,
        }
    }

    /// The meaning of a range of values with a preset. Of `RotationClockwise` or `SlowToFast` the
    /// file does not say what turns or gets faster.
    fn of_range(&self, preset: &str, range: &Capability) -> Meaning<'static> {
        let strobe = |ends| Meaning::Level {
            attribute: STROBE,
            ends,
        };
        match preset {
            "PrismEffectOff" => Meaning::Nothing,
            "PrismEffectOn" => Meaning::Slot(PRISM),
            "ShutterOpen" => Meaning::Shutter { open: true },
            "ShutterClose" => Meaning::Shutter { open: false },
            "StrobeSlowToFast" => strobe(RISING),
            "StrobeFastToSlow" => strobe(FALLING),
            "StrobeFrequency" | "StrobeFreqRange" => {
                hertz(range).map_or(Meaning::Named(EFFECT_STROBE), strobe)
            }
            _ if preset.starts_with("StrobeRandom") => Meaning::Named(RANDOM_STROBE),
            _ if preset.starts_with("Pulse") => Meaning::Named(PULSE_STROBE),
            _ if preset.starts_with("Ramp") => Meaning::Named(EFFECT_STROBE),
            "ColorMacro" | "ColorDoubleMacro" if self.mixes => Meaning::Named(COLOR_MACRO),
            "ColorMacro" | "ColorDoubleMacro" => Meaning::Slot(COLOR_WHEEL),
            "ColorWheelIndex" => Meaning::Named(COLOR_WHEEL_INDEX),
            "GoboMacro" if range.first.as_deref() == Some(RAINBOW_PICTURE) => {
                Meaning::Named(GOBO_WHEEL_SPIN)
            }
            "GoboMacro" => Meaning::Slot(GOBO),
            "GoboShakeMacro" => Meaning::Named(GOBO_SHAKE),
            _ => Meaning::LeftOver,
        }
    }
}

pub(super) struct ChannelReader<'a> {
    pub facts: &'a ModeFacts<'a>,
    pub new_id: fn() -> Uuid,
}

impl ChannelReader<'_> {
    pub(super) fn read(
        &self,
        channel: &PlacedChannel<'_>,
        part_id: Option<Uuid>,
    ) -> Result<ReadChannel, QlcModeRejection> {
        let name = &channel.spec.name;
        let bytes = channel.offsets.len();
        let ch = Channels::of_channels(&channel.offsets)
            .ok_or_else(|| QlcModeRejection::TooManyBytes(name.clone()))?;
        let whole = Capability::whole();
        let mut stretches: Vec<Stretch<'_, Capability>> = Vec::new();
        if let Some(preset) = &channel.spec.preset {
            let meaning = self.facts.of_channel(preset, channel.head);
            stretches.push(Stretch::new(&whole, 0, ch.full(), meaning));
        } else {
            // Only a channel with a preset has a fine byte.
            let mut sorted: Vec<&Capability> = channel.spec.capabilities.iter().collect();
            sorted.sort_by_key(|range| range.from);
            for range in sorted {
                let (from, to) = (range.from, range.to);
                let after = stretches.last().map_or(0, |last| last.to + 1);
                if from > to || to > FULL || from < after {
                    return Err(QlcModeRejection::ValuesOutOfPlace(name.clone()));
                }
                let meaning = match &range.preset {
                    Some(preset) => self.facts.of_range(preset, range),
                    None => Meaning::LeftOver,
                };
                stretches.push(Stretch::new(range, from, to, meaning));
            }
        }
        drop_wheels_without_a_choice(&mut stretches);
        settle(&mut stretches);
        let functions = stretches
            .chunk_by(Stretch::goes_on)
            .filter_map(|run| self.function_of(channel, run))
            .collect();
        let default = channel.spec.default.map(|value| {
            // Full stays full: 128 of 255 is 32896 of 65535.
            u32::from(value) * (Channels::full_of(bytes) / FULL)
        });
        let mut read = ReadChannel {
            id: (self.new_id)(),
            part_id,
            ch,
            offsets: channel.offsets.clone(),
            default: default.unwrap_or(0),
            functions,
            problem: None,
        };
        read.rest_open_at_home(default);
        Ok(read)
    }

    /// `None` if the stretches do nothing.
    fn function_of(
        &self,
        channel: &PlacedChannel<'_>,
        run: &[Stretch<'_, Capability>],
    ) -> Option<ReadFunction> {
        let function = |attribute: &str, ends| function_over(run, attribute, ends, self.new_id);
        let names = run.iter().map(|stretch| {
            let name = stretch.said.name();
            name.filter(|_| stretch.stands_still())
        });
        if let Some(level) = level_function(run, names, self.new_id) {
            return Some(level);
        }
        let stretch = run.first()?;
        let function = match stretch.meaning {
            Meaning::Slot(attribute) => {
                let sets = run.iter().map(|slot| position(slot, attribute));
                return Some(ReadFunction {
                    sets: sets.collect(),
                    ..function(attribute, None)
                });
            }
            Meaning::Nothing => return None,
            Meaning::Shutter { open } => function(SHUTTER, Some(shutter_ends(open))),
            Meaning::Named(attribute) => function(attribute, None),
            Meaning::LeftOver | Meaning::Level { .. } => ReadFunction {
                label: Some(channel.spec.name.trim().to_owned()),
                ..function(LEFT_OVER, None)
            },
        };
        Some(ReadFunction {
            name: stretch.said.name(),
            ..function
        })
    }
}

impl Capability {
    /// Stands for all values of a channel with a preset.
    fn whole() -> Self {
        Self {
            from: 0,
            to: FULL,
            preset: None,
            first: None,
            second: None,
            text: String::new(),
            aliases: Vec::new(),
        }
    }

    fn name(&self) -> Option<String> {
        let text = self.text.trim();
        (!text.is_empty()).then(|| text.to_owned())
    }

    /// `None` for two colors side by side.
    fn color(&self) -> Option<&str> {
        let only = self.second.is_none();
        self.first.as_deref().filter(|_| only)
    }
}

/// A wheel nobody knows the colors of cannot play a color, and one position leaves nothing to pick.
/// A prism has its off besides.
fn drop_wheels_without_a_choice(stretches: &mut [Stretch<'_, Capability>]) {
    let slots = |wheel| {
        let stretches = stretches.iter();
        stretches.filter(move |one| one.meaning == Meaning::Slot(wheel))
    };
    let has_colors = slots(COLOR_WHEEL).any(|slot| slot.said.color().is_some());
    let has_choice = [
        (COLOR_WHEEL, slots(COLOR_WHEEL).count() > 1 && has_colors),
        (GOBO, slots(GOBO).count() > 1),
        (PRISM, stretches.len() > 1),
    ];
    for stretch in stretches {
        if has_choice
            .iter()
            .any(|(wheel, has_choice)| stretch.meaning == Meaning::Slot(wheel) && !has_choice)
        {
            stretch.meaning = Meaning::LeftOver;
        }
    }
}

fn hertz(range: &Capability) -> Option<Ends<'static>> {
    let number = |text: &Option<String>| text.as_ref()?.trim().parse::<f64>().ok();
    let from = number(&range.first)?;
    let to = number(&range.second).unwrap_or(from);
    (from.is_finite() && to.is_finite()).then(|| Ends::between(from, to, "Hz"))
}

fn position(stretch: &Stretch<'_, Capability>, attribute: &str) -> ReadSet {
    let said = stretch.said;
    let name = said.name();
    let picture = said.first.as_deref().filter(|_| attribute == GOBO);
    // A gobo without a picture is still one, and its name tells it apart.
    let image = match picture {
        Some(OPEN_PICTURE) => None,
        Some(picture) => Some(picture.to_owned()),
        None => name.clone().filter(|_| attribute == GOBO),
    };
    let color = said.color().filter(|_| attribute == COLOR_WHEEL);
    ReadSet {
        color: color.and_then(color_of_hex),
        image,
        ..stretch.set(name, (0.0, 1.0))
    }
}

/// A channel with a preset has no group, but its preset starts with one.
#[cfg(test)]
pub(super) fn source_channel(channel: &PlacedChannel<'_>) -> SourceChannel {
    let spec = channel.spec;
    let (group, ranges) = if let Some(preset) = &spec.preset {
        (preset.clone(), vec![format!("0-255 [{preset}]")])
    } else {
        let ranges = spec.capabilities.iter().map(|range| {
            let mut words = vec![format!("{}-{}", range.from, range.to)];
            words.extend(range.name());
            if let Some(preset) = &range.preset {
                let said = [Some(preset), range.first.as_ref(), range.second.as_ref()];
                let said = said.into_iter().flatten().map(String::as_str);
                let said: Vec<&str> = said.filter(|said| !said.is_empty()).collect();
                words.push(format!("[{}]", said.join(" ")));
            }
            words.join(" ")
        });
        let group = spec.group.as_ref().map(|group| group.name.clone());
        (group.unwrap_or_default(), ranges.collect())
    };
    SourceChannel {
        address: channel.offsets.first().copied().unwrap_or_default(),
        name: spec.name.trim().to_owned(),
        may_play: !NOT_PLAYED.iter().any(|other| group.starts_with(other)),
        group,
        ranges,
    }
}
