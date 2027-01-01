//! Turns the settings on a Lightkey channel into functions with a GDTF attribute, which
//! `type_proposal` reads. The attribute follows from the class of the capability and the numbers of
//! the setting, never from a name.
//!
//! How neighbouring settings become one function says `type_proposal::stretch`; what is left over
//! goes to the Custom capability of the channel.

use super::archive::Written;
use super::beams::Beams;
use super::channels::{AtRest, Held, PlacedChannel};
use super::definition::{Device, Setting, WheelColor};
use crate::type_proposal::attribute::{
    CTC, DIMMER, PAN, TILT, ULTRAVIOLET, added_color, are_filters, filter_color,
};
use crate::type_proposal::stretch::{
    COLOR_WHEEL, COLOR_WHEEL_SPIN, EFFECT_STROBE, Ends, FOG, FROST, GOBO, GOBO_ROTATION,
    GOBO_SHAKE, GOBO_WHEEL_SPIN, LEFT_OVER, Meaning, PRISM, PRISM_ROTATION, PULSE_STROBE,
    RANDOM_STROBE, SHUTTER, STROBE, Stretch, color_of_hex, function_over, level_function, settle,
    shutter_ends,
};
use crate::type_proposal::{ReadChannel, ReadFunction, ReadSet, Reason};
use std::collections::{HashMap, HashSet};
use std::iter;
use uuid::Uuid;

const GOBO_ANGLE: &str = "Gobo1Pos";
const PRISM_ANGLE: &str = "Prism1Pos";
const OPENING_PULSE_STROBE: &str = "Shutter1StrobePulseOpen";
const CLOSING_PULSE_STROBE: &str = "Shutter1StrobePulseClose";
const PAN_TILT_SPEED: &str = "PositionMSpeed";
/// Resets and other settings of the fixture itself.
const COMMAND: &str = "Command";

/// How many values the fine byte of a channel has.
const FINE_STEPS: u32 = 256;

pub(super) struct ChannelReader<'a> {
    pub device: &'a Device,
    /// The colors that mix in each part, `None` for the whole fixture.
    pub lights: HashMap<Option<&'a Beams>, HashSet<&'a str>>,
    pub new_id: fn() -> Uuid,
}

/// What the file says about a stretch of DMX values.
struct Said<'a> {
    held: Held<'a>,
    setting: &'a Setting,
    /// Its DMX values.
    values: (u8, u8),
    /// The place among the settings of its capability, from 1.
    place: usize,
}

struct Functions {
    functions: Vec<ReadFunction>,
    default: Option<u32>,
    /// Some settings lie on the DMX values of others and are left out.
    has_overlap: bool,
}

impl<'a> ChannelReader<'a> {
    pub(super) fn of(
        device: &'a Device,
        channels: &'a [PlacedChannel<'_>],
        new_id: fn() -> Uuid,
    ) -> Self {
        let mut lights: HashMap<_, HashSet<_>> = HashMap::new();
        for at_rest in channels.iter().filter_map(|one| one.at_rest.as_ref().ok()) {
            let mixed = lights.entry(at_rest.beams.as_ref()).or_default();
            mixed.extend(at_rest.held.iter().filter_map(Held::component));
        }
        Self {
            device,
            lights,
            new_id,
        }
    }

    /// The channel, and whether settings were left out because they lie on the values of others. A
    /// channel that cannot be read keeps its address and is offered as a whole.
    pub(super) fn read(
        &self,
        channel: &PlacedChannel<'_>,
        part_id: Option<Uuid>,
    ) -> (ReadChannel, bool) {
        let ch = channel.ch;
        let at_rest = channel.at_rest.as_ref().map_err(|reason| *reason);
        let steps = if ch.fine.is_some() { FINE_STEPS } else { 1 };
        let read = at_rest.and_then(|at_rest| self.functions_of(at_rest, steps));
        let problem = read.as_ref().err().copied();
        let read = read.unwrap_or_else(|_| Functions {
            functions: vec![ReadFunction {
                id: (self.new_id)(),
                name: None,
                attribute: LEFT_OVER.to_owned(),
                label: Some(channel.label.clone()),
                dmx_from: 0,
                dmx_to: ch.full(),
                physical: None,
                sets: Vec::new(),
            }],
            default: None,
            has_overlap: false,
        });
        let mut channel = ReadChannel {
            id: (self.new_id)(),
            part_id,
            ch,
            offsets: ch.channels().collect(),
            default: read.default.unwrap_or(0),
            functions: read.functions,
            problem,
        };
        channel.rest_open_at_home(read.default);
        (channel, read.has_overlap)
    }

    fn functions_of(&self, at_rest: &AtRest<'_>, steps: u32) -> Result<Functions, Reason> {
        let settings = at_rest.held.iter().flat_map(|held| &held.content.settings);
        let is_only_one = settings.count() == 1;
        let said = at_rest.held.iter().flat_map(|held| {
            let settings = (1..).zip(&held.content.settings);
            settings.map(|(place, setting)| Said {
                held: *held,
                setting,
                values: values_of(setting, is_only_one),
                place,
            })
        });
        let mut said: Vec<Said<'_>> = said.collect();
        // Of two that start alike the first by kind counts: the angle of a gobo before its rotation,
        // which only holds while the wheel stands on a gobo that rotates.
        said.sort_by_key(|said| said.values.0);
        let mut stretches: Vec<Stretch<'_, Said<'_>>> = Vec::new();
        let mut has_overlap = false;
        for said in &said {
            let meaning = self.meaning_of(said, at_rest.beams.as_ref())?;
            let (from, to) = said.values;
            let from = u32::from(from) * steps;
            let to = u32::from(to) * steps + (steps - 1);
            if stretches.last().is_some_and(|last| last.to >= from) {
                has_overlap = true;
            } else {
                stretches.push(Stretch::new(said, from, to, meaning));
            }
        }
        settle(&mut stretches);
        let runs = stretches.chunk_by(|one, next| one.goes_on(next) && one.to + 1 == next.from);
        let functions = runs.filter_map(|run| self.function_of(run).transpose());
        let default = said.iter().find(|said| said.setting.is_default());
        Ok(Functions {
            functions: functions.collect::<Written<_>>()?,
            default: default.map(|said| u32::from(said.values.0) * steps),
            has_overlap,
        })
    }

    fn meaning_of(&self, said: &Said<'_>, beams: Option<&Beams>) -> Written<Meaning<'static>> {
        let setting = said.setting;
        let mode = || setting.code("mode");
        let level = |attribute, ends| {
            let ends = directed(setting, ends)?;
            Ok(Meaning::Level { attribute, ends })
        };
        let degrees = || {
            let ends = ends(setting, "minAngle", "maxAngle", "deg")?;
            Ok(ends.unwrap_or(Ends::WHOLE))
        };
        let axis = |attribute, travel: Option<f64>| {
            let ends = travel.map_or(Ends::WHOLE, |travel| Ends::between(0.0, travel, "deg"));
            Ok(Meaning::Level { attribute, ends })
        };
        match said.held.kind {
            "Pan" => axis(PAN, self.device.pan_deg),
            "Tilt" => axis(TILT, self.device.tilt_deg),
            "Intensity" => level(DIMMER, Ends::WHOLE),
            "ColorComponent" => match self.light(said, beams) {
                Some(light) => level(light, Ends::WHOLE),
                None => Ok(Meaning::LeftOver),
            },
            "ColorFilter" => match mode()? {
                0 => {
                    let kelvin = ends(setting, "minTemperature", "maxTemperature", "K")?;
                    level(CTC, kelvin.unwrap_or(Ends::WHOLE))
                }
                1 => Ok(Meaning::Nothing),
                _ => Ok(Meaning::LeftOver),
            },
            "ColorWheel" => Ok(match (mode()?, setting.color()?) {
                (0, Some(WheelColor::Program(_))) => Meaning::LeftOver,
                (0, _) => Meaning::Slot(COLOR_WHEEL),
                (1, _) => Meaning::Named(COLOR_WHEEL_SPIN),
                _ => Meaning::LeftOver,
            }),
            "Gobo" => Ok(match mode()? {
                0 if is_program(setting)? => Meaning::LeftOver,
                0 => Meaning::Slot(GOBO),
                1 => Meaning::Named(GOBO_SHAKE),
                3 => Meaning::Named(GOBO_WHEEL_SPIN),
                _ => Meaning::LeftOver,
            }),
            "GoboAngle" => level(GOBO_ANGLE, degrees()?),
            "GoboRotation" => Ok(match (mode()?, setting.code("direction")?) {
                (0, _) => Meaning::Level {
                    attribute: GOBO_ROTATION,
                    ends: Ends::OFF,
                },
                (5, 0) => level(GOBO_ROTATION, Ends::percent(1.0, 100.0))?,
                (5, 1) => level(GOBO_ROTATION, Ends::percent(-1.0, -100.0))?,
                _ => Meaning::LeftOver,
            }),
            "Prism" if setting.flag("rotates")? => Ok(Meaning::Named(PRISM_ROTATION)),
            "Prism" => Ok(Meaning::Slot(PRISM)),
            "PrismAngle" => level(PRISM_ANGLE, Ends::WHOLE),
            "PrismRotation" => Ok(Meaning::Named(PRISM_ROTATION)),
            "Zoom" => level("Zoom", degrees()?),
            // Lightkey counts from far to near.
            "Focus" => level("Focus1", Ends::percent(100.0, 0.0)),
            "Iris" if mode()? == 0 => level("Iris", Ends::WHOLE),
            "Frost" if mode()? == 0 => level(FROST, Ends::WHOLE),
            "Fog" => level(FOG, Ends::WHOLE),
            "ShutterStrobe" => Ok(match (mode()?, setting.code("style")?) {
                (0, _) => Meaning::Shutter { open: false },
                (1, _) => Meaning::Shutter { open: true },
                (2, 0) => {
                    let hertz = ends(setting, "minSpeed", "maxSpeed", "Hz")?;
                    level(STROBE, hertz.unwrap_or(Ends::percent(1.0, 100.0)))?
                }
                (3, _) => Meaning::Named(OPENING_PULSE_STROBE),
                (4, _) => Meaning::Named(CLOSING_PULSE_STROBE),
                (5, _) => Meaning::Named(PULSE_STROBE),
                (10, _) => Meaning::Named(RANDOM_STROBE),
                _ => Meaning::Named(EFFECT_STROBE),
            }),
            "PanTiltSpeed" => Ok(Meaning::Named(PAN_TILT_SPEED)),
            COMMAND => Ok(Meaning::Named(COMMAND)),
            _ => Ok(Meaning::LeftOver),
        }
    }

    /// The attribute of a color channel, `None` for a color Lumeton does not know.
    fn light(&self, said: &Said<'_>, beams: Option<&Beams>) -> Option<&'static str> {
        let component = said.held.component()?;
        let beside = self.lights.get(&beams)?;
        match component {
            "Ultraviolet" => Some(ULTRAVIOLET),
            "WarmWhite" => added_color("Warm White"),
            // Lightkey also calls the only white of a lamp cool.
            "CoolWhite" if beside.contains("WarmWhite") => added_color("Cold White"),
            "CoolWhite" => added_color("White"),
            color if are_filters(beside) => filter_color(color),
            color => added_color(color),
        }
    }

    /// `None` if the stretches do nothing.
    fn function_of(&self, run: &[Stretch<'_, Said<'_>>]) -> Written<Option<ReadFunction>> {
        let function = |attribute: &str, ends| function_over(run, attribute, ends, self.new_id);
        let names = run.iter().map(|stretch| {
            if stretch.stands_still() {
                stretch.said.name()
            } else {
                Ok(None)
            }
        });
        let names = names.collect::<Written<Vec<_>>>()?;
        if let Some(level) = level_function(run, names, self.new_id) {
            return Ok(Some(level));
        }
        let Some(stretch) = run.first() else {
            return Ok(None);
        };
        let named = |name: Option<String>, function| ReadFunction { name, ..function };
        let name = stretch.said.name()?;
        Ok(Some(match stretch.meaning {
            Meaning::Nothing => return Ok(None),
            Meaning::Slot(attribute) => {
                let sets = run.iter().map(|slot| position(slot));
                ReadFunction {
                    sets: sets.collect::<Written<_>>()?,
                    ..function(attribute, None)
                }
            }
            Meaning::Shutter { open } => {
                let name = if open { "Open" } else { "Closed" };
                let shutter = function(SHUTTER, Some(shutter_ends(open)));
                named(Some(name.to_owned()), shutter)
            }
            // The attribute says it all.
            Meaning::Named(attribute) if stretch.said.held.kind == "ShutterStrobe" => {
                function(attribute, None)
            }
            Meaning::Named(attribute) => named(name, function(attribute, None)),
            Meaning::LeftOver | Meaning::Level { .. } => ReadFunction {
                label: Some(stretch.said.held.label()),
                ..named(name, function(LEFT_OVER, None))
            },
        }))
    }
}

/// The DMX values of a setting. Some files say 0 to 0 for the only thing a channel does, even for a
/// pan, and mean the whole channel.
fn values_of(setting: &Setting, is_only_one: bool) -> (u8, u8) {
    match (setting.from, setting.to) {
        (0, 0) if is_only_one => (0, u8::MAX),
        values => values,
    }
}

/// Some levels run against the DMX values.
fn directed(setting: &Setting, Ends { from, to }: Ends<'static>) -> Written<Ends<'static>> {
    Ok(if setting.code("transformation")? == 1 {
        Ends { from: to, to: from }
    } else {
        Ends { from, to }
    })
}

/// The ends of a level in its unit, `None` where the file does not know them. It then says 0 for both.
fn ends(
    setting: &Setting,
    least: &str,
    most: &str,
    unit: &'static str,
) -> Written<Option<Ends<'static>>> {
    let ends = setting.real(least)?.zip(setting.real(most)?);
    let ends = ends.filter(|(least, most)| least < most);
    Ok(ends.map(|(least, most)| Ends::between(least, most, unit)))
}

/// Whether the gobo wheel does something by itself here, like picking gobos at random.
fn is_program(setting: &Setting) -> Written<bool> {
    let gobo = setting.text("goboIdentifier")?;
    Ok(gobo.is_some_and(|gobo| gobo.starts_with("special.")))
}

/// Without its picture, the stage draws a pattern for a gobo that names one.
fn position(stretch: &Stretch<'_, Said<'_>>) -> Written<ReadSet> {
    let name = stretch.said.name()?;
    let gobo = stretch.said.setting.text("goboIdentifier")?;
    let has_pattern = stretch.meaning == Meaning::Slot(GOBO) && gobo != Some("builtin.open");
    let color = match stretch.said.setting.color()? {
        Some(WheelColor::Rgb([red, green, blue]))
            if stretch.meaning == Meaning::Slot(COLOR_WHEEL) =>
        {
            color_of_hex(&format!("#{red:02x}{green:02x}{blue:02x}"))
        }
        _ => None,
    };
    Ok(ReadSet {
        color,
        image: name.clone().filter(|_| has_pattern),
        ..stretch.set(name, (0.0, 1.0))
    })
}

impl Said<'_> {
    /// What tells the setting from the others of its channel. `None` if its channel says enough.
    fn name(&self) -> Written<Option<String>> {
        let Self { held, setting, .. } = self;
        let is_only = held.content.settings.len() == 1;
        if is_only && held.content.name.is_some() {
            return Ok(None);
        }
        let said = match setting.text("name")? {
            Some(name) => Some(name),
            None => setting.text("goboName")?,
        };
        let said = said.map(str::to_owned);
        let told = match said {
            Some(said) => Some(said),
            None => self.told_by_numbers()?,
        };
        let told = told.or_else(|| (!is_only).then(|| self.numbered()));
        let rotates = held.kind == "Gobo" && setting.flag("rotating")?;
        Ok(told.map(|name| {
            if rotates {
                format!("{name} rotating")
            } else {
                name
            }
        }))
    }

    fn told_by_numbers(&self) -> Written<Option<String>> {
        let Self { held, setting, .. } = self;
        let mode = setting.code("mode")?;
        let direction = match setting.code("direction")? {
            0 => Some("Clockwise"),
            1 => Some("Counterclockwise"),
            _ => None,
        };
        let direction = direction.map(str::to_owned);
        Ok(match held.kind {
            "GoboRotation" | "PrismRotation" if mode == 0 => Some("Stop".to_owned()),
            "GoboRotation" | "PrismRotation" => direction,
            "ColorWheel" if mode == 1 => direction,
            "ColorWheel" => match setting.color()? {
                Some(WheelColor::Named(name) | WheelColor::Program(name)) => Some(name.clone()),
                _ => None,
            },
            "Gobo" if mode == 3 => direction,
            "Gobo" => setting.text("goboIdentifier")?.and_then(name_of_gobo),
            "Prism" => {
                let prism = match setting.code("type")? {
                    0 => Some("Open".to_owned()),
                    facets @ 2..100 => Some(format!("{facets}-facet")),
                    _ => None,
                };
                let turns = direction.filter(|_| setting.flag("rotates") == Ok(true));
                let turns = turns.map(|turns| turns.to_lowercase());
                let words: Vec<String> = [prism, turns].into_iter().flatten().collect();
                Some(words.join(" ")).filter(|words| !words.is_empty())
            }
            _ => None,
        })
    }

    /// `Color 3` for the third setting of a wheel without names.
    fn numbered(&self) -> String {
        let word = match self.held.kind {
            "ColorWheel" => "Color".to_owned(),
            _ => self.held.label(),
        };
        format!("{word} {}", self.place)
    }
}

/// `Spiral 20` for `builtin.spiral_20`, `Gobo 3` for `numeric.3`.
fn name_of_gobo(identifier: &str) -> Option<String> {
    let (from, name) = identifier.split_once('.').unwrap_or(("", identifier));
    if from == "numeric" {
        return Some(format!("Gobo {name}"));
    }
    let words = name.replace('_', " ");
    let mut letters = words.trim().chars();
    let first = letters.next()?.to_ascii_uppercase();
    Some(iter::once(first).chain(letters).collect())
}
