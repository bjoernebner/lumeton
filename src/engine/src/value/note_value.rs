use super::{Interpolate, OutOfRange, Percent};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// A length as a reduced fraction of a whole note, e.g. 1/4 is one beat.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(try_from = "Fraction", into = "Fraction")]
#[ts(as = "Fraction")]
pub struct NoteValue {
    numerator: u8,
    denominator: u8,
}

/// The stored form, checked when it is read.
#[derive(Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(rename = "NoteValue")]
struct Fraction {
    numerator: i32,
    denominator: i32,
}

impl TryFrom<Fraction> for NoteValue {
    type Error = OutOfRange;

    fn try_from(fraction: Fraction) -> Result<Self, OutOfRange> {
        let term =
            |value| OutOfRange::check("Note value term", value, Self::MIN_TERM, Self::MAX_TERM);
        Ok(Self::new(
            term(fraction.numerator)?,
            term(fraction.denominator)?,
        ))
    }
}

impl From<NoteValue> for Fraction {
    fn from(value: NoteValue) -> Self {
        Self {
            numerator: value.numerator(),
            denominator: value.denominator(),
        }
    }
}

impl NoteValue {
    /// The range of numerator and denominator.
    pub const MIN_TERM: i32 = 1;
    pub const MAX_TERM: i32 = 64;

    pub fn new(numerator: i32, denominator: i32) -> Self {
        let numerator = numerator.clamp(Self::MIN_TERM, Self::MAX_TERM);
        let denominator = denominator.clamp(Self::MIN_TERM, Self::MAX_TERM);
        let divisor = greatest_common_divisor(numerator, denominator);
        Self {
            numerator: (numerator / divisor) as u8,
            denominator: (denominator / divisor) as u8,
        }
    }

    pub fn numerator(self) -> i32 {
        i32::from(self.numerator)
    }

    pub fn denominator(self) -> i32 {
        i32::from(self.denominator)
    }

    pub fn beats(self) -> f64 {
        4.0 * f64::from(self.numerator) / f64::from(self.denominator)
    }
}

/// A note value does not glide: it holds until the next key.
impl Interpolate for NoteValue {
    fn interpolate_toward(self, toward: Self, weight: Percent) -> Self {
        if weight >= Percent::ONE { toward } else { self }
    }
}

fn greatest_common_divisor(mut a: i32, mut b: i32) -> i32 {
    while b != 0 {
        let next = a % b;
        a = b;
        b = next;
    }
    a
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_third_of_a_bar_is_four_thirds_of_a_beat() {
        let note_value = NoteValue::new(1, 3);
        assert!((note_value.beats() - 4.0 / 3.0).abs() < 1e-9);
    }

    #[test]
    fn note_value_fractions_reduce() {
        let note_value = NoteValue::new(2, 6);
        assert_eq!(note_value.numerator(), 1);
        assert_eq!(note_value.denominator(), 3);
    }
}
