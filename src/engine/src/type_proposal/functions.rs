//! The channels of a DMX mode with their functions, as a reader found them. Only imports use this
//! form; a fixture type stores capabilities.

use super::attribute::{NO_FEATURE, label_of};
use super::remark::{Reason, Remark};
use crate::model::{AxisTravel, CapabilityColor, ChannelRange, Channels, Setting};
use uuid::Uuid;

/// What a position of a color wheel does to the light.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum SlotColor {
    Light(CapabilityColor),
    /// No light comes through.
    Black,
}

/// A named or unnamed stretch of a function: a position of a wheel, an entry of a list, or a label
/// on a continuous run. The sets of a function fill it without a gap.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ReadSet {
    pub name: Option<String>,
    pub dmx_from: u32,
    pub dmx_to: u32,
    /// The physical ends of the set, or its share of those of the function.
    pub physical_from: f64,
    pub physical_to: f64,
    /// For a position of a color wheel.
    pub color: Option<SlotColor>,
    /// The name of its picture in the file.
    pub image: Option<String>,
}

/// One DMX range of a channel, like GDTF's `ChannelFunction`.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ReadFunction {
    /// Used while the capabilities are proposed.
    pub id: Uuid,
    /// From the file.
    pub name: Option<String>,
    /// `Zoom` or `ColorAdd_R`, for example. Unknown ones are kept as they are.
    pub attribute: String,
    /// The name of the channel, for a function whose attribute says nothing.
    pub label: Option<String>,
    /// In the resolution of the channel.
    pub dmx_from: u32,
    pub dmx_to: u32,
    /// The physical values at the DMX start and end, e.g. a zoom from 10 to 45 degrees. 0 % belongs
    /// to the smaller one.
    pub physical: Option<(f64, f64)>,
    /// In DMX order.
    pub sets: Vec<ReadSet>,
}

/// A set of a function, or a whole function without sets.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Piece {
    pub dmx_from: u32,
    pub dmx_to: u32,
    /// 0 to 1 when the file names none.
    pub physical_from: f64,
    pub physical_to: f64,
}

impl Piece {
    /// The smaller physical value and its DMX value.
    pub(crate) fn low(self) -> (f64, u32) {
        if self.physical_from <= self.physical_to {
            (self.physical_from, self.dmx_from)
        } else {
            (self.physical_to, self.dmx_to)
        }
    }

    /// The greater physical value and its DMX value.
    pub(crate) fn high(self) -> (f64, u32) {
        if self.physical_from <= self.physical_to {
            (self.physical_to, self.dmx_to)
        } else {
            (self.physical_from, self.dmx_from)
        }
    }

    /// A shutter is closed where this lies under 0.5.
    pub(crate) fn middle(self) -> f64 {
        (self.physical_from + self.physical_to) / 2.0
    }
}

impl ReadFunction {
    /// The name from the file, unless it only repeats the attribute (`Dimmer 1`) or says
    /// `NoFeature`.
    pub(crate) fn own_name(&self) -> Option<&str> {
        let plain = |text: &str| {
            let letters: String = text
                .chars()
                .filter(|letter| letter.is_alphanumeric())
                .flat_map(char::to_lowercase)
                .collect();
            letters
                .trim_end_matches(|letter: char| letter.is_ascii_digit())
                .to_owned()
        };
        let name = self.name.as_deref()?;
        let written = plain(name);
        let repeats = [&self.attribute, &self.label(), NO_FEATURE]
            .into_iter()
            .any(|said| plain(said) == written);
        (!repeats).then_some(name)
    }

    /// Its own name, or that of its attribute (`Red` for `ColorAdd_R`).
    pub(crate) fn shown_name(&self) -> String {
        self.own_name().map_or_else(|| self.label(), str::to_owned)
    }

    /// The label of its attribute, or the one that replaces it.
    pub(crate) fn label(&self) -> String {
        let label = self.label.clone();
        label.unwrap_or_else(|| label_of(&self.attribute))
    }

    pub(crate) fn dmx_span(&self) -> (u32, u32) {
        (self.dmx_from, self.dmx_to)
    }

    /// 0 to 1 when the file names none.
    fn physical_ends(&self) -> (f64, f64) {
        self.physical.unwrap_or((0.0, 1.0))
    }

    /// Whether 0 % belongs to the DMX end.
    pub(crate) fn runs_downward(&self) -> bool {
        self.physical.is_some_and(|(from, to)| from > to)
    }

    /// For a pan or a tilt, whose physical values are degrees.
    pub(crate) fn travel(&self) -> Option<AxisTravel> {
        self.physical.map(|(from, to)| AxisTravel::new(from, to))
    }
}

/// A DMX channel of a mode. DMX values without a function are in none of its functions.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ReadChannel {
    pub id: Uuid,
    /// `None` for the fixture itself.
    pub part_id: Option<Uuid>,
    pub ch: Channels,
    /// The bytes of the address, coarse first.
    pub offsets: Vec<u16>,
    pub default: u32,
    pub functions: Vec<ReadFunction>,
    /// Why none of the functions in the file could be read.
    pub problem: Option<Reason>,
}

impl ReadChannel {
    pub(super) fn remark(&self, reason: Reason) -> Remark {
        let channel = self.ch.coarse;
        Remark { reason, channel }
    }

    /// The function with the longest physical way among those with this attribute, because a fixed
    /// step in front of the continuous range would leave a knob without effect. Of equal ways the
    /// one with more DMX values counts, then the first.
    pub(crate) fn widest(&self, attribute: &str) -> Option<&ReadFunction> {
        let way = |function: &ReadFunction| {
            let (from, to) = function.physical_ends();
            (to - from).abs()
        };
        let steps = |function: &ReadFunction| function.dmx_to - function.dmx_from;
        self.functions
            .iter()
            .filter(|function| function.attribute == attribute)
            // `max_by` keeps the last of several equal ones.
            .rev()
            .max_by(|one, other| {
                way(one)
                    .total_cmp(&way(other))
                    .then_with(|| steps(one).cmp(&steps(other)))
            })
    }

    /// 0 % lies at the smaller physical value, whichever DMX end that is.
    pub(crate) fn level_range(&self, function: &ReadFunction) -> ChannelRange {
        let (from, to) = function.dmx_span();
        if function.runs_downward() {
            ChannelRange::new(self.ch, to, from)
        } else {
            ChannelRange::new(self.ch, from, to)
        }
    }

    /// The sets of the function, or all of it if it has none.
    pub(crate) fn pieces(&self, function: &ReadFunction) -> Vec<Piece> {
        if function.sets.is_empty() {
            let (dmx_from, dmx_to) = function.dmx_span();
            let (physical_from, physical_to) = function.physical_ends();
            return vec![Piece {
                dmx_from,
                dmx_to,
                physical_from,
                physical_to,
            }];
        }
        let pieces = function.sets.iter().map(|set| Piece {
            dmx_from: set.dmx_from,
            dmx_to: set.dmx_to,
            physical_from: set.physical_from,
            physical_to: set.physical_to,
        });
        pieces.collect()
    }

    /// One setting per set, with its color and picture. A set without a name is called like the
    /// function.
    pub(crate) fn wheel_settings(&self, function: &ReadFunction) -> Vec<Setting> {
        if function.sets.is_empty() {
            let (dmx_from, dmx_to) = function.dmx_span();
            let name = function.shown_name();
            return vec![Setting::new(&name, dmx_from, dmx_to)];
        }
        let settings = function
            .sets
            .iter()
            .map(|set| self.setting_of(function, set));
        settings.collect()
    }

    /// The channel sets with a name, as settings.
    pub(crate) fn named_settings(&self, function: &ReadFunction) -> Vec<Setting> {
        let named = function.sets.iter().filter(|set| set.name.is_some());
        named.map(|set| self.setting_of(function, set)).collect()
    }

    /// The named channel sets, or one entry for the whole function.
    pub(crate) fn list_settings(&self, function: &ReadFunction) -> Vec<Setting> {
        let named = self.named_settings(function);
        if !named.is_empty() {
            return named;
        }
        let (dmx_from, dmx_to) = function.dmx_span();
        let name = function.shown_name();
        vec![Setting::new(&name, dmx_from, dmx_to)]
    }

    /// List entries for a shutter, dark where it is closed.
    pub(crate) fn shutter_settings(&self, function: &ReadFunction) -> Vec<Setting> {
        let closed_at = |setting: &Setting| {
            let pieces = self.pieces(function);
            let piece = pieces
                .iter()
                .find(|piece| piece.dmx_from == setting.dmx_from);
            piece.is_some_and(|piece| piece.middle() < 0.5)
        };
        let settings = self.list_settings(function).into_iter().map(|setting| {
            if closed_at(&setting) {
                setting.dark()
            } else {
                setting
            }
        });
        settings.collect()
    }

    fn setting_of(&self, function: &ReadFunction, set: &ReadSet) -> Setting {
        Setting {
            name: set.name.clone().unwrap_or_else(|| function.shown_name()),
            dmx_from: set.dmx_from,
            dmx_to: set.dmx_to,
            color: match set.color {
                Some(SlotColor::Light(color)) => Some(color),
                Some(SlotColor::Black) | None => None,
            },
            image: set.image.clone(),
            dark: set.color == Some(SlotColor::Black),
        }
    }

    /// From the DMX start to the DMX end, as the travel of an axis counts.
    pub(crate) fn travel_range(&self, function: &ReadFunction) -> ChannelRange {
        let (from, to) = function.dmx_span();
        ChannelRange::new(self.ch, from, to)
    }
}
