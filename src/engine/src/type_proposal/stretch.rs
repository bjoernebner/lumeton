//! Joins neighbouring DMX values of a channel into functions, for formats that list what single
//! values do (`ofl_import`, `qlc_import`, `lightkey_import`).
//!
//! Neighbours that belong together become one function ([`Stretch::goes_on`]): the positions of a
//! wheel, or a level that goes on in one direction. If a channel has a level several times, the
//! widest one counts.

use super::attribute::{
    BeamAttribute, DIMMER, PAN, TILT, ULTRAVIOLET, beam_attribute, mixer_color,
};
use super::functions::{ReadChannel, ReadFunction, ReadSet, SlotColor};
use crate::model::CapabilityColor;
use crate::value::Color;
use std::collections::HashMap;
use uuid::Uuid;

pub(crate) const SHUTTER: &str = "Shutter1";
pub(crate) const STROBE: &str = "Shutter1Strobe";
/// A strobe on a channel that only sets its speed.
pub(crate) const STROBE_RATE: &str = "StrobeRate";
pub(crate) const EFFECT_STROBE: &str = "Shutter1StrobeEffect";
pub(crate) const RANDOM_STROBE: &str = "Shutter1StrobeRandom";
pub(crate) const PULSE_STROBE: &str = "Shutter1StrobePulse";
pub(crate) const GOBO: &str = "Gobo1";
pub(crate) const GOBO_SHAKE: &str = "Gobo1SelectShake";
pub(crate) const GOBO_WHEEL_INDEX: &str = "Gobo1WheelIndex";
pub(crate) const GOBO_WHEEL_SPIN: &str = "Gobo1WheelSpin";
pub(crate) const GOBO_ROTATION: &str = "Gobo1PosRotate";
pub(crate) const COLOR_WHEEL: &str = "Color1";
pub(crate) const COLOR_WHEEL_INDEX: &str = "Color1WheelIndex";
pub(crate) const COLOR_WHEEL_SPIN: &str = "Color1WheelSpin";
/// Colors to pick beside a mixer, which mixes them itself.
pub(crate) const COLOR_MACRO: &str = "ColorMacro1";
pub(crate) const PRISM: &str = "Prism1";
pub(crate) const PRISM_ROTATION: &str = "Prism1PosRotate";
pub(crate) const FROST: &str = "Frost1";
pub(crate) const FOG: &str = "Fog1";
pub(crate) const HAZE: &str = "Haze1";
/// A function Lumeton has no kind for.
pub(crate) const LEFT_OVER: &str = "Function";

/// A value with its unit. A word counts in `%`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Measure<'a> {
    pub value: f64,
    pub unit: &'a str,
}

impl Measure<'_> {
    /// Whether both have the same unit; zero fits every unit.
    pub(crate) fn compares_with(self, other: Self) -> bool {
        self.unit == other.unit || self.value == 0.0 || other.value == 0.0
    }
}

/// The values at the first and the last DMX value.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Ends<'a> {
    pub from: Measure<'a>,
    pub to: Measure<'a>,
}

impl Ends<'_> {
    pub(crate) const OFF: Self = Self::percent(0.0, 0.0);
    pub(crate) const ON: Self = Self::percent(100.0, 100.0);
    /// For a level without a value.
    pub(crate) const WHOLE: Self = Self::percent(0.0, 100.0);

    pub(crate) const fn percent(from: f64, to: f64) -> Self {
        Self::between(from, to, "%")
    }

    pub(crate) const fn between(from: f64, to: f64, unit: &'static str) -> Self {
        Self {
            from: Measure { value: from, unit },
            to: Measure { value: to, unit },
        }
    }

    pub(crate) fn moves(self) -> bool {
        self.from.value != self.to.value
    }

    /// Whether `next` goes on in the same direction.
    fn lead_to(self, next: Self) -> bool {
        let ends = [self.from, self.to, next.from, next.to];
        let one_unit = ends
            .iter()
            .all(|one| ends.iter().all(|end| one.compares_with(*end)));
        let values = ends.map(|end| end.value);
        one_unit && (values.is_sorted() || values.is_sorted_by(|one, next| one >= next))
    }

    /// Whether the level starts above zero, so it needs a stretch for off.
    fn start_above_nothing(self) -> bool {
        let from = self.from.value;
        from > 1.0 && from <= self.to.value || from > 0.0 && !self.moves()
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Meaning<'a> {
    /// A level or a travel, or one value of it.
    Level {
        attribute: &'static str,
        ends: Ends<'a>,
    },
    Slot(&'static str),
    Shutter {
        open: bool,
    },
    /// Offered under its own name.
    Named(&'static str),
    LeftOver,
    Nothing,
}

/// What a range of DMX values does, in the resolution of the mode.
#[derive(Clone, Debug)]
pub(crate) struct Stretch<'a, T> {
    /// What the file says about it.
    pub said: &'a T,
    pub from: u32,
    pub to: u32,
    pub meaning: Meaning<'a>,
    /// It does nothing and stands for the off of the level above.
    is_joined: bool,
}

impl<'a, T> Stretch<'a, T> {
    pub(crate) fn new(said: &'a T, from: u32, to: u32, meaning: Meaning<'a>) -> Self {
        Self {
            said,
            from,
            to,
            meaning,
            is_joined: false,
        }
    }

    /// Whether `next` belongs to the same function.
    pub(crate) fn goes_on(&self, next: &Self) -> bool {
        match (self.meaning, next.meaning) {
            (Meaning::Slot(wheel), Meaning::Slot(next)) => wheel == next,
            (
                Meaning::Level { attribute, ends },
                Meaning::Level {
                    attribute: next_attribute,
                    ends: next,
                },
            ) => attribute == next_attribute && ends.lead_to(next),
            _ => false,
        }
    }

    /// Whether it is one value of a level.
    pub(crate) fn stands_still(&self) -> bool {
        matches!(self.meaning, Meaning::Level { ends, .. } if !ends.moves())
    }

    pub(crate) fn set(&self, name: Option<String>, ends: (f64, f64)) -> ReadSet {
        ReadSet {
            name,
            dmx_from: self.from,
            dmx_to: self.to,
            physical_from: ends.0,
            physical_to: ends.1,
            color: None,
            image: None,
        }
    }
}

/// The level these stretches run over, and its ends.
fn level_of<'a, T>(run: &[Stretch<'a, T>]) -> Option<(&'static str, Ends<'a>)> {
    let (first, last) = (run.first()?.meaning, run.last()?.meaning);
    let (Meaning::Level { attribute, ends }, Meaning::Level { ends: last, .. }) = (first, last)
    else {
        return None;
    };
    let (from, to) = (ends.from, last.to);
    Some((attribute, Ends { from, to }))
}

pub(crate) fn span_of<T>(run: &[Stretch<'_, T>]) -> (u32, u32) {
    let from = run.first().map_or(0, |first| first.from);
    (from, run.last().map_or(from, |last| last.to))
}

/// A function over the DMX values of `run`, still without names and sets.
pub(crate) fn function_over<T>(
    run: &[Stretch<'_, T>],
    attribute: &str,
    physical: Option<(f64, f64)>,
    new_id: fn() -> Uuid,
) -> ReadFunction {
    let (dmx_from, dmx_to) = span_of(run);
    ReadFunction {
        id: new_id(),
        name: None,
        attribute: attribute.to_owned(),
        label: None,
        dmx_from,
        dmx_to,
        physical,
        sets: Vec::new(),
    }
}

/// The function of a level, with a set for each of its stretches, called by `names`. `None` for any
/// other meaning.
pub(crate) fn level_function<T>(
    run: &[Stretch<'_, T>],
    names: impl IntoIterator<Item = Option<String>>,
    new_id: fn() -> Uuid,
) -> Option<ReadFunction> {
    let (attribute, ends) = level_of(run)?;
    let physical = if [PAN, TILT].contains(&attribute) {
        travel_around_home(ends)
    } else {
        Some((ends.from.value, ends.to.value))
    };
    let sets = run.iter().zip(names).filter_map(|(stretch, name)| {
        let (_, ends) = level_of(std::slice::from_ref(stretch))?;
        Some(stretch.set(name, (ends.from.value, ends.to.value)))
    });
    Some(ReadFunction {
        sets: sets.collect(),
        ..function_over(run, attribute, physical, new_id)
    })
}

/// The physical ends of a shutter that is open or closed all the way.
pub(crate) fn shutter_ends(open: bool) -> (f64, f64) {
    if open { (1.0, 1.0) } else { (0.0, 0.0) }
}

/// Prepares the stretches of a channel, in DMX order, to be cut into functions by
/// [`Stretch::goes_on`].
pub(crate) fn settle<T>(stretches: &mut [Stretch<'_, T>]) {
    join_off(stretches);
    keep_widest_levels(stretches);
}

/// If a light, frost, fog or prism starts above zero, the stretch without a function below it is
/// its off and joins it.
fn join_off<T>(stretches: &mut [Stretch<'_, T>]) {
    for at in 1..stretches.len() {
        let Some([below, stretch]) = stretches.get_mut(at - 1..=at) else {
            continue;
        };
        if below.meaning != Meaning::Nothing {
            continue;
        }
        match stretch.meaning {
            Meaning::Slot(PRISM) => below.meaning = stretch.meaning,
            Meaning::Level { attribute, ends }
                if is_off_at_nothing(attribute) && ends.start_above_nothing() =>
            {
                below.meaning = Meaning::Level {
                    attribute,
                    ends: Ends::OFF,
                };
                below.is_joined = true;
            }
            _ => {}
        }
    }
}

/// Whether 0 % of the level means off.
fn is_off_at_nothing(attribute: &str) -> bool {
    [DIMMER, ULTRAVIOLET, FROST, FOG, HAZE].contains(&attribute) || mixer_color(attribute).is_some()
}

/// Keeps the widest run of each level. Other values of it, and levels that never change, become
/// values to pick.
fn keep_widest_levels<T>(stretches: &mut [Stretch<'_, T>]) {
    let mut widest: HashMap<&str, (bool, u32, u32)> = HashMap::new();
    for run in stretches.chunk_by(Stretch::goes_on) {
        let Some((attribute, ends)) = level_of(run) else {
            continue;
        };
        let has_one_value = [STROBE, STROBE_RATE, GOBO_ROTATION, FOG, HAZE].contains(&attribute);
        if !ends.moves() && !has_one_value {
            continue;
        }
        let (from, to) = span_of(run);
        let best = widest.entry(attribute).or_insert((false, 0, from));
        if (ends.moves(), to - from) > (best.0, best.1) {
            *best = (ends.moves(), to - from, from);
        }
    }
    for stretch in stretches {
        let Meaning::Level { attribute, .. } = stretch.meaning else {
            continue;
        };
        let is_kept = widest
            .get(attribute)
            .is_some_and(|(_, width, from)| (*from..=from + width).contains(&stretch.from));
        if !is_kept {
            stretch.meaning = match attribute {
                _ if stretch.is_joined => Meaning::Nothing,
                STROBE | STROBE_RATE => Meaning::Named(EFFECT_STROBE),
                _ => Meaning::LeftOver,
            };
        }
    }
}

/// Files that count a travel from the stop do not say where home is. Without a known 0 degrees, home
/// is the middle.
fn travel_around_home(Ends { from, to }: Ends<'_>) -> Option<(f64, f64)> {
    if from.unit != "deg" && to.unit != "deg" || (from.value - to.value).abs() < 1.0 {
        return None;
    }
    let (from, to) = (from.value, to.value);
    let middle = if from * to < 0.0 {
        0.0
    } else {
        (from + to) / 2.0
    };
    Some((from - middle, to - middle))
}

/// Reads `#rrggbb`.
pub(crate) fn color_of_hex(text: &str) -> Option<SlotColor> {
    if text == "#000000" {
        return Some(SlotColor::Black);
    }
    let share = |at: usize| {
        let pair = text.get(at..at + 2)?;
        let value = u8::from_str_radix(pair, 16).ok()?;
        Some(f32::from(value) / 255.0)
    };
    let color = Color::from_rgb(share(1)?, share(3)?, share(5)?);
    Some(SlotColor::Light(CapabilityColor::new(color)))
}

impl ReadChannel {
    /// Whether the channel dims or mixes a light.
    pub(super) fn is_lamp(&self) -> bool {
        self.functions.iter().any(|function| {
            function.attribute == DIMMER || mixer_color(&function.attribute).is_some()
        })
    }

    /// Whether the shutter rests closed and no dimmer on the same channel opens it.
    pub(super) fn rests_closed(&self) -> bool {
        let dims = self
            .functions
            .iter()
            .any(|function| function.attribute == DIMMER);
        let closed = self.functions.iter().any(|function| {
            beam_attribute(&function.attribute) == Some(BeamAttribute::Shutter)
                && self.pieces(function).into_iter().any(|piece| {
                    piece.high().0 == 0.0 && (piece.dmx_from..=piece.dmx_to).contains(&self.default)
                })
        });
        closed && !dims
    }

    /// Lets the channel rest where the light plays: an axis whose rest the file does not say
    /// (`said`) at home, a shutter that would rest closed in its first open position.
    pub(crate) fn rest_open_at_home(&mut self, said: Option<u32>) {
        if said.is_none()
            && let Some(home) = self.home()
        {
            self.default = home;
        }
        if self.rests_closed()
            && let Some(open) = self.open_position()
        {
            self.default = open;
        }
    }

    /// The middle of the first open position.
    fn open_position(&self) -> Option<u32> {
        let open = self.functions.iter().find(|function| {
            function.attribute == SHUTTER && function.physical.is_some_and(|(from, _)| from == 1.0)
        })?;
        let (from, to) = open.dmx_span();
        Some(u32::midpoint(from, to))
    }

    /// The value for 0 degrees, or the middle if the travel does not hold it.
    fn home(&self) -> Option<u32> {
        let axis = self
            .functions
            .iter()
            .find(|function| [PAN, TILT].contains(&function.attribute.as_str()))?;
        let (from, to) = axis.dmx_span();
        let share = match axis.physical {
            Some((from_deg, to_deg)) if from_deg != to_deg => from_deg / (from_deg - to_deg),
            _ => 0.5,
        };
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a share from 0 to 1 of at most 24 bit"
        )]
        let steps = (share.clamp(0.0, 1.0) * f64::from(to - from)).round() as u32;
        Some(from + steps)
    }
}
