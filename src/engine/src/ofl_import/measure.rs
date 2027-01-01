//! The values of OFL capabilities: numbers with a unit (`540deg`, `50%`) and words that stand for a
//! share (`slow`, `bright`), as in `lib/model/Entity.js` of the OFL.

use super::definition::Capability;
use crate::type_proposal::stretch::{Ends, Measure};
use serde_json::Value;

impl<'a> Measure<'a> {
    pub(super) fn of(value: &'a Value) -> Option<Self> {
        let text = match value {
            Value::Number(number) => {
                return number.as_f64().map(|value| Self { value, unit: "" });
            }
            Value::String(text) => text.as_str(),
            _ => return None,
        };
        if let Some(value) = percent_of_word(text) {
            return Some(Self { value, unit: "%" });
        }
        let number_ends = text
            .find(|letter: char| !(letter.is_ascii_digit() || letter == '.' || letter == '-'))
            .unwrap_or(text.len());
        let (number, unit) = text.split_at(number_ends);
        // Enough digits are infinite.
        let value = number
            .parse()
            .ok()
            .filter(|value: &f64| value.is_finite())?;
        Some(match unit {
            "ms" => Self {
                value: value / 1000.0,
                unit: "s",
            },
            "bpm" | "rpm" => Self {
                value: value / 60.0,
                unit: "Hz",
            },
            _ => Self { value, unit },
        })
    }
}

/// The lowest level that is not off is 1 %, so it differs from zero.
fn percent_of_word(word: &str) -> Option<f64> {
    Some(match word {
        "fast reverse" | "fast CCW" | "warm" | "CTO" | "left" | "top" => -100.0,
        "slow reverse" | "slow CCW" => -1.0,
        "stop" | "instant" | "off" | "default" | "center" | "closed" | "out" => 0.0,
        "slow" | "slow CW" | "short" | "near" | "dark" | "weak" | "narrow" | "low" | "small" => 1.0,
        "fast" | "fast CW" | "long" | "far" | "bright" | "cold" | "CTB" | "strong" | "right"
        | "bottom" | "wide" | "high" | "in" | "open" | "big" => 100.0,
        _ => return None,
    })
}

impl<'a> Ends<'a> {
    /// The field `name` (`speed`), which the file gives as `speedStart` and `speedEnd` or as one
    /// value.
    pub(super) fn of(capability: &'a Capability, name: &str) -> Option<Self> {
        let field = |name: &str| capability.field(name).and_then(Measure::of);
        let from = field(&format!("{name}Start"));
        let to = field(&format!("{name}End"));
        let (from, to) = match (from, to) {
            (Some(from), Some(to)) => (from, to),
            _ => {
                let whole = field(name)?;
                (whole, whole)
            }
        };
        from.compares_with(to).then_some(Self { from, to })
    }
}
