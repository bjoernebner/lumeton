//! Turns the capabilities of an OFL channel into functions with a GDTF attribute, which
//! `type_proposal` reads. The attribute follows from the type of the capability, never from a name.
//!
//! How neighbouring capabilities become one function says `type_proposal::stretch`; what is left over
//! goes to the Custom capability of the channel.

use super::OflModeRejection;
use super::definition::{Capability, SlotKind, Wheel, WheelSlot};
use super::layout::{PlacedChannel, filled};
use super::values::{default_in, stretch_of};
use crate::model::{CapabilityColor, Channels};
#[cfg(test)]
use crate::type_proposal::SourceChannel;
use crate::type_proposal::attribute::{
    CTC, DIMMER, PAN, TILT, ULTRAVIOLET, added_color, are_filters, filter_color,
};
use crate::type_proposal::stretch::{
    COLOR_MACRO, COLOR_WHEEL, COLOR_WHEEL_INDEX, COLOR_WHEEL_SPIN, EFFECT_STROBE, Ends, FOG, FROST,
    GOBO, GOBO_ROTATION, GOBO_SHAKE, GOBO_WHEEL_INDEX, GOBO_WHEEL_SPIN, HAZE, LEFT_OVER, Meaning,
    Measure, PRISM, PRISM_ROTATION, PULSE_STROBE, RANDOM_STROBE, SHUTTER, STROBE, STROBE_RATE,
    Stretch, color_of_hex, function_over, level_function, settle, shutter_ends,
};
use crate::type_proposal::{ReadChannel, ReadFunction, ReadSet, SlotColor};
use crate::value::{Color, Percent, WARM_WHITE_HUE, WHITE_SATURATION};
use std::collections::{HashMap, HashSet};
use uuid::Uuid;

/// The OFL's name for a capability that does nothing.
const NO_FUNCTION: &str = "NoFunction";

/// What only all channels of a mode together tell.
#[derive(Debug, Default)]
pub(super) struct ModeFacts<'a> {
    /// The mode mixes its color.
    mixes: bool,
    /// The places that only have filters: cyan, magenta and yellow.
    filtered: HashSet<Option<&'a str>>,
    /// The places with a channel for the strobe speed. Another strobe channel there picks an
    /// effect.
    with_strobe_rate: HashSet<Option<&'a str>>,
}

impl<'a> ModeFacts<'a> {
    pub(super) fn of(channels: &'a [PlacedChannel<'_>]) -> Self {
        let mut facts = Self::default();
        let mut colors: HashMap<Option<&str>, HashSet<&str>> = HashMap::new();
        for channel in channels {
            let place = channel.pixel.as_deref();
            for capability in channel.spec.capabilities() {
                match capability.kind() {
                    "StrobeSpeed" => {
                        facts.with_strobe_rate.insert(place);
                    }
                    "ColorIntensity" => {
                        let color = capability.text("color").unwrap_or_default();
                        colors.entry(place).or_default().insert(color);
                    }
                    _ => {}
                }
            }
        }
        let mixed =
            |colors: &HashSet<&str>| colors.iter().any(|color| added_color(color).is_some());
        facts.mixes = colors.values().any(mixed);
        let filtered = colors.iter().filter(|(_, colors)| are_filters(colors));
        facts.filtered = filtered.map(|(place, _)| *place).collect();
        facts
    }
}

pub(super) struct ChannelReader<'a> {
    pub wheels: &'a HashMap<String, Wheel>,
    /// For fog capabilities that do not say whether they mean haze.
    pub is_hazer: bool,
    pub facts: &'a ModeFacts<'a>,
    pub new_id: fn() -> Uuid,
}

impl ChannelReader<'_> {
    pub(super) fn read(
        &self,
        placed: &PlacedChannel<'_>,
        part_id: Option<Uuid>,
    ) -> Result<ReadChannel, OflModeRejection> {
        let bytes = placed.offsets.len();
        let mut stretches: Vec<Stretch<'_, Capability>> = Vec::new();
        for capability in placed.spec.capabilities() {
            let (from, to) = stretch_of(placed.spec, capability, bytes);
            let after_last = stretches.last().map_or(from == 0, |last| last.to < from);
            if from > to || to > Channels::full_of(bytes) {
                return Err(OflModeRejection::ValuesOutOfPlace(placed.name.clone()));
            }
            // Without the fine byte a channel cannot reach all of its capabilities.
            if after_last {
                let meaning = self.meaning_of(placed, capability);
                stretches.push(Stretch::new(capability, from, to, meaning));
            }
        }
        settle(&mut stretches);
        let runs = stretches.chunk_by(Stretch::goes_on);
        let functions = runs.filter_map(|run| self.function_of(placed, &stretches, run));
        let functions = functions.collect();
        let default = default_in(placed.spec, bytes);
        let ch = Channels::of_channels(&placed.offsets)
            .ok_or_else(|| OflModeRejection::TooManyBytes(placed.name.clone()))?;
        let mut channel = ReadChannel {
            id: (self.new_id)(),
            part_id,
            ch,
            offsets: placed.offsets.clone(),
            default: default.unwrap_or(0),
            functions,
            problem: None,
        };
        channel.rest_open_at_home(default);
        Ok(channel)
    }

    fn meaning_of<'a>(
        &self,
        channel: &PlacedChannel<'_>,
        capability: &'a Capability,
    ) -> Meaning<'a> {
        let level = |attribute, entity| Meaning::Level {
            attribute,
            ends: Ends::of(capability, entity).unwrap_or(Ends::WHOLE),
        };
        let place = channel.pixel.as_deref();
        match capability.kind() {
            NO_FUNCTION => Meaning::Nothing,
            "Intensity" => level(DIMMER, "brightness"),
            "ColorIntensity" => {
                let color = capability.text("color").unwrap_or_default();
                let filter = filter_color(color).filter(|_| self.facts.filtered.contains(&place));
                match filter.or_else(|| added_color(color)) {
                    Some(attribute) => level(attribute, "brightness"),
                    None if color == "UV" => level(ULTRAVIOLET, "brightness"),
                    None => Meaning::LeftOver,
                }
            }
            "ColorTemperature" => level(CTC, "colorTemperature"),
            "Pan" => level(PAN, "angle"),
            "Tilt" => level(TILT, "angle"),
            "Zoom" => level("Zoom", "angle"),
            "Focus" => level("Focus1", "distance"),
            "Iris" => level("Iris", "openPercent"),
            "Frost" => level(FROST, "frostIntensity"),
            "Fog" | "FogOutput" => {
                let hazes = match capability.text("fogType") {
                    Some(kind) => kind == "Haze",
                    None => self.is_hazer,
                };
                Meaning::Level {
                    attribute: if hazes { HAZE } else { FOG },
                    // Fog without an output is on.
                    ends: Ends::of(capability, "fogOutput").unwrap_or(Ends::ON),
                }
            }
            "StrobeSpeed" => level(STROBE_RATE, "speed"),
            "ShutterStrobe" => self.strobe_of(place, capability),
            "WheelSlot" => match self.kind_of_wheel(channel, capability) {
                Some(attribute) if capability.field("slotNumber").is_some() => {
                    Meaning::Slot(attribute)
                }
                // Between two slots the wheel is turned by hand.
                Some(COLOR_WHEEL) => Meaning::Named(COLOR_WHEEL_INDEX),
                Some(GOBO) => Meaning::Named(GOBO_WHEEL_INDEX),
                _ => Meaning::LeftOver,
            },
            "ColorPreset" if self.facts.mixes => Meaning::Named(COLOR_MACRO),
            "ColorPreset" => Meaning::Slot(COLOR_WHEEL),
            "Prism" => Meaning::Slot(PRISM),
            "WheelShake" if self.kind_of_wheel(channel, capability) == Some(GOBO) => {
                Meaning::Named(GOBO_SHAKE)
            }
            "WheelRotation" => match self.kind_of_wheel(channel, capability) {
                Some(COLOR_WHEEL) => Meaning::Named(COLOR_WHEEL_SPIN),
                Some(GOBO) => Meaning::Named(GOBO_WHEEL_SPIN),
                _ => Meaning::LeftOver,
            },
            "WheelSlotRotation"
                if self.kind_of_wheel(channel, capability) == Some(GOBO)
                    && capability.field("slotNumber").is_none() =>
            {
                let turns = Ends::of(capability, "speed").is_some();
                level(GOBO_ROTATION, if turns { "speed" } else { "angle" })
            }
            "PrismRotation" => Meaning::Named(PRISM_ROTATION),
            _ => Meaning::LeftOver,
        }
    }

    fn strobe_of<'a>(&self, place: Option<&str>, capability: &'a Capability) -> Meaning<'a> {
        let effect = capability.text("shutterEffect").unwrap_or_default();
        let is_random = capability.is("randomTiming");
        match effect {
            "Open" => Meaning::Shutter { open: true },
            "Closed" => Meaning::Shutter { open: false },
            "Strobe" if is_random => Meaning::Named(RANDOM_STROBE),
            "Strobe" if !capability.is("soundControlled") => {
                let speed = Ends::of(capability, "speed");
                if speed.is_none() && self.facts.with_strobe_rate.contains(&place) {
                    return Meaning::Named(EFFECT_STROBE);
                }
                Meaning::Level {
                    attribute: STROBE,
                    ends: speed.unwrap_or(Ends::WHOLE),
                }
            }
            "Pulse" if is_random => Meaning::Named("Shutter1StrobeRandomPulse"),
            "Pulse" => Meaning::Named(PULSE_STROBE),
            _ => Meaning::Named(EFFECT_STROBE),
        }
    }

    /// The wheel the capability names, else the one with the name of the channel.
    fn wheel_of(&self, channel: &PlacedChannel<'_>, capability: &Capability) -> Option<&Wheel> {
        let named = capability
            .field("wheel")
            .and_then(|wheel| match wheel.as_array() {
                Some(several) => several.first()?.as_str(),
                None => wheel.as_str(),
            });
        let pixel = channel.pixel.as_deref();
        self.wheels
            .get(&named.map_or_else(|| channel.name.clone(), |named| filled(named, pixel)))
    }

    /// Decided by what most of its slots are.
    fn kind_of_wheel(
        &self,
        channel: &PlacedChannel<'_>,
        capability: &Capability,
    ) -> Option<&'static str> {
        let slots = &self.wheel_of(channel, capability)?.slots;
        let count = |kinds: &[SlotKind]| {
            let of_kind = slots.iter().filter(|slot| kinds.contains(&slot.kind));
            of_kind.count()
        };
        let kinds = [
            (count(&[SlotKind::Color]), COLOR_WHEEL),
            (count(&GOBO_SLOTS), GOBO),
            (count(&[SlotKind::Prism]), PRISM),
        ];
        let others = count(&[SlotKind::Iris, SlotKind::Frost]);
        kinds
            .into_iter()
            .filter(|(count, _)| *count > 0 && *count >= others)
            .max_by_key(|(count, _)| *count)
            .map(|(_, attribute)| attribute)
    }

    /// `None` if the stretches do nothing.
    fn function_of(
        &self,
        channel: &PlacedChannel<'_>,
        stretches: &[Stretch<'_, Capability>],
        run: &[Stretch<'_, Capability>],
    ) -> Option<ReadFunction> {
        let function = |attribute: &str, ends| function_over(run, attribute, ends, self.new_id);
        let pixel = channel.pixel.as_deref();
        let names = run.iter().map(|stretch| {
            let value = || value_of(stretch.said).filter(|_| stretch.stands_still());
            let number = || value().filter(|value| value.starts_with(char::is_numeric));
            own_name(stretch.said, pixel).or_else(number)
        });
        if let Some(level) = level_function(run, names, self.new_id) {
            return Some(level);
        }
        let stretch = run.first()?;
        let ends = any_ends(stretch.said);
        let mut function = match stretch.meaning {
            Meaning::Slot(attribute) => {
                let sets = run
                    .iter()
                    .map(|slot| self.position(channel, slot, attribute));
                return Some(ReadFunction {
                    sets: sets.collect(),
                    ..function(attribute, None)
                });
            }
            Meaning::Nothing => return None,
            Meaning::Shutter { open } => function(SHUTTER, Some(shutter_ends(open))),
            Meaning::Named(attribute) => function(attribute, ends),
            Meaning::LeftOver | Meaning::Level { .. } => ReadFunction {
                label: Some(channel.name.clone()),
                ..function(LEFT_OVER, ends)
            },
        };
        // A single one is named after its channel, several are told apart.
        let alike = stretches
            .iter()
            .filter(|other| other.meaning == stretch.meaning);
        function.name = if alike.count() == 1 {
            own_name(stretch.said, pixel)
        } else {
            Some(self.name_of(channel, stretch.said))
        };
        Some(function)
    }

    fn position(
        &self,
        channel: &PlacedChannel<'_>,
        stretch: &Stretch<'_, Capability>,
        attribute: &str,
    ) -> ReadSet {
        let capability = stretch.said;
        let name = self.name_of(channel, capability);
        let slots = self.slots_of(channel, capability);
        let color = match slots.as_slice() {
            _ if attribute != COLOR_WHEEL => None,
            [] => color_of_preset(capability),
            [(_, only)] => color_of_slot(only),
            _ => None,
        };
        let image = match slots.as_slice() {
            [(_, only)] if attribute == GOBO && GOBO_SLOTS.contains(&only.kind) => {
                Some(only.resource.clone().unwrap_or_else(|| name.clone()))
            }
            _ => None,
        };
        ReadSet {
            color,
            image,
            ..stretch.set(Some(name), (0.0, 1.0))
        }
    }

    /// The slots with their numbers, two when the wheel stands between them. The numbers go on
    /// around the wheel.
    fn slots_of(
        &self,
        channel: &PlacedChannel<'_>,
        capability: &Capability,
    ) -> Vec<(u32, &WheelSlot)> {
        let number = ["slotNumber", "slotNumberStart"]
            .into_iter()
            .find_map(|field| capability.field(field).and_then(Measure::of));
        let Some((wheel, number)) = self.wheel_of(channel, capability).zip(number) else {
            return Vec::new();
        };
        let count = u32::try_from(wheel.slots.len()).map_or(1.0, f64::from);
        let mut places = vec![number.value.floor(), number.value.ceil()];
        places.dedup();
        let slot_at = |place: f64| {
            let mut slots = (1_u32..).zip(&wheel.slots);
            slots.find(|(number, _)| (f64::from(*number) - place) % count == 0.0)
        };
        places.into_iter().filter_map(slot_at).collect()
    }

    /// What tells a capability from the others of its channel: its own name, its wheel slots, or
    /// its kind and value (`Strobe Speed 3Hz`).
    fn name_of(&self, channel: &PlacedChannel<'_>, capability: &Capability) -> String {
        if let Some(name) = own_name(capability, channel.pixel.as_deref()) {
            return name;
        }
        let slots = self.slots_of(channel, capability);
        if !slots.is_empty() {
            let names: Vec<String> = slots.into_iter().map(name_of_slot).collect();
            return names.join(" / ");
        }
        match (capability.kind(), value_of(capability)) {
            (NO_FUNCTION, _) => "Open".to_owned(),
            (kind, Some(value)) => format!("{} {value}", words_of(kind)),
            (kind, None) => words_of(kind),
        }
    }
}

const GOBO_SLOTS: [SlotKind; 3] = [
    SlotKind::Gobo,
    SlotKind::AnimationGoboStart,
    SlotKind::AnimationGoboEnd,
];

/// The types of capabilities that set up a device or run its programs.
#[cfg(test)]
const NOT_PLAYED: &[&str] = &[
    NO_FUNCTION,
    "StrobeDuration",
    "PanTiltSpeed",
    "Effect",
    "EffectSpeed",
    "EffectDuration",
    "EffectParameter",
    "SoundSensitivity",
    "Speed",
    "Time",
    "Maintenance",
    "Generic",
];

/// Its group is the first type of its capabilities a show may play, else the first that does
/// something.
#[cfg(test)]
pub(super) fn source_channel(channel: &PlacedChannel<'_>) -> SourceChannel {
    let kinds = || channel.spec.capabilities().map(Capability::kind);
    let played = kinds().find(|kind| !NOT_PLAYED.contains(kind));
    let ranges = channel.spec.capabilities().map(|capability| {
        let range = capability.dmx_range();
        let range = range.map_or_else(|| "all".to_owned(), |(from, to)| format!("{from}-{to}"));
        let mut words = vec![range, capability.kind().to_owned()];
        words.extend(capability.text("comment").map(str::to_owned));
        words.extend(capability.entities().map(|(name, value)| {
            let text = value
                .as_str()
                .map_or_else(|| value.to_string(), str::to_owned);
            format!("{name}={text}")
        }));
        words.join(" ")
    });
    SourceChannel {
        address: channel.offsets.first().copied().unwrap_or_default(),
        name: channel.name.clone(),
        group: played
            .or_else(|| kinds().find(|kind| *kind != NO_FUNCTION))
            .unwrap_or_default()
            .to_owned(),
        may_play: played.is_some(),
        ranges: ranges.collect(),
    }
}

/// The name the file gives the capability.
fn own_name(capability: &Capability, pixel: Option<&str>) -> Option<String> {
    let said = ["comment", "effectName"]
        .into_iter()
        .find_map(|field| capability.text(field));
    let said = said.map(str::trim).filter(|said| !said.is_empty());
    let said = said.map(|said| filled(said, pixel));
    let effect = ["effectPreset", "shutterEffect"]
        .into_iter()
        .find_map(|field| capability.text(field))
        .map(words_of);
    match (said, effect) {
        // A remark about a shutter does not say what it does.
        (Some(said), Some(effect)) if capability.kind() == "ShutterStrobe" => {
            Some(format!("{effect} ({said})"))
        }
        (said, effect) => said.or(effect),
    }
}

/// As the file writes it: `3200K`, `slow to fast`.
fn value_of(capability: &Capability) -> Option<String> {
    capability.entities().find_map(|(name, value)| {
        let text = match value {
            serde_json::Value::String(text) => text.clone(),
            serde_json::Value::Number(number) => number.to_string(),
            _ => return None,
        };
        let start = name.strip_suffix("End").map(|name| format!("{name}Start"));
        let from = start.and_then(|start| capability.text(&start));
        Some(match from {
            Some(from) => format!("{from} to {text}"),
            None => text,
        })
    })
}

/// From the first field with a start and an end.
fn any_ends(capability: &Capability) -> Option<(f64, f64)> {
    capability
        .entities()
        .filter_map(|(name, _)| name.strip_suffix("Start"))
        .find_map(|name| Ends::of(capability, name))
        .map(|ends| (ends.from.value, ends.to.value))
}

/// `Color Fade` for `ColorFade`.
fn words_of(name: &str) -> String {
    let mut words = String::new();
    for letter in name.chars() {
        if letter.is_ascii_uppercase() && !words.is_empty() {
            words.push(' ');
        }
        words.push(letter);
    }
    words
}

fn name_of_slot((number, slot): (u32, &WheelSlot)) -> String {
    match (&slot.name, slot.kind) {
        (Some(name), _) => name.clone(),
        (None, SlotKind::Open) => "Open".to_owned(),
        (None, SlotKind::Closed) => "Closed".to_owned(),
        (None, kind) => format!("{} {number}", words_of(&format!("{kind:?}"))),
    }
}

fn color_of_slot(slot: &WheelSlot) -> Option<SlotColor> {
    if slot.kind == SlotKind::Open {
        return Some(SlotColor::Light(CapabilityColor::new(Color::WHITE)));
    }
    match slot.colors.as_slice() {
        [only] => color_of_hex(only),
        [] => color_of_temperature(slot.color_temperature.as_ref()?),
        _ => None,
    }
}

fn color_of_preset(capability: &Capability) -> Option<SlotColor> {
    match capability
        .field("colors")
        .and_then(|colors| colors.as_array())
    {
        Some(colors) => match colors.as_slice() {
            [only] => color_of_hex(only.as_str()?),
            _ => None,
        },
        None => color_of_temperature(capability.field("colorTemperature")?),
    }
}

/// The color of a daylight lamp behind a filter of this temperature: white at 5600 K, fully warm or
/// cold 2400 K away from it.
fn color_of_temperature(value: &serde_json::Value) -> Option<SlotColor> {
    let Measure { value, unit } = Measure::of(value)?;
    let coldness = match unit {
        "K" => (value - 5600.0) / 2400.0,
        _ => value / 100.0,
    };
    #[expect(clippy::cast_possible_truncation, reason = "a share from -1 to 1")]
    let coldness = coldness.clamp(-1.0, 1.0) as f32;
    let hue = if coldness < 0.0 {
        WARM_WHITE_HUE
    } else {
        WARM_WHITE_HUE + 0.5
    };
    let saturation = Percent::from_fraction(WHITE_SATURATION).fraction() * coldness.abs();
    let color = Color::new(
        Percent::from_fraction(hue),
        Percent::from_fraction(saturation),
    );
    Some(SlotColor::Light(CapabilityColor::new(color)))
}
