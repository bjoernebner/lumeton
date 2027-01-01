use super::OutOfRange;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Tempo in beats per minute. Fractional, because recorded songs rarely sit on a whole number.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(try_from = "f64", into = "f64")]
#[ts(as = "f64")]
pub struct Bpm {
    value: f64,
}

impl Bpm {
    pub const MIN: f64 = 40.0;
    pub const MAX: f64 = 240.0;
    pub const DEFAULT: Self = Self { value: 120.0 };

    pub fn value(self) -> f64 {
        self.value
    }

    pub fn seconds(self, beats: f64) -> f64 {
        beats * 60.0 / self.value
    }

    pub fn beats(self, seconds: f64) -> f64 {
        seconds * self.value / 60.0
    }
}

impl TryFrom<f64> for Bpm {
    type Error = OutOfRange;

    fn try_from(value: f64) -> Result<Self, OutOfRange> {
        let value = OutOfRange::check("Tempo", value, Self::MIN, Self::MAX)?;
        Ok(Self { value })
    }
}

impl From<Bpm> for f64 {
    fn from(bpm: Bpm) -> Self {
        bpm.value()
    }
}

impl Default for Bpm {
    fn default() -> Self {
        Self::DEFAULT
    }
}

#[cfg(test)]
mod tests {
    use super::Bpm;

    #[test]
    fn a_fractional_tempo_survives_the_file_format() {
        let bpm: Bpm = serde_json::from_str("127.65").unwrap();
        assert_eq!(serde_json::to_string(&bpm).unwrap(), "127.65");
    }

    #[test]
    fn a_tempo_outside_the_range_is_rejected() {
        assert!(serde_json::from_str::<Bpm>("39.99").is_err());
        assert!(serde_json::from_str::<Bpm>("240.01").is_err());
    }
}
