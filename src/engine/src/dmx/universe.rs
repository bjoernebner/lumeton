use super::DmxAddress;
use crate::value::OutOfRange;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

pub const UNIVERSE_SIZE: usize = 512;

/// One universe of a stage, counted from 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
// Read from `i64`, so a number past `i32` is refused with the same sentence as 0.
#[serde(try_from = "i64", into = "u16")]
#[ts(as = "u16")]
pub struct UniverseNumber(u16);

impl UniverseNumber {
    pub const FIRST: Self = Self(1);

    pub fn value(self) -> u16 {
        self.0
    }
}

impl std::fmt::Display for UniverseNumber {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

impl TryFrom<i64> for UniverseNumber {
    type Error = OutOfRange;

    fn try_from(value: i64) -> Result<Self, OutOfRange> {
        // Past 2^53 the number in the sentence is rounded.
        OutOfRange::check("Universe", value as f64, 1.0, f64::from(u16::MAX))?;
        Ok(Self(value as u16))
    }
}

impl TryFrom<i32> for UniverseNumber {
    type Error = OutOfRange;

    fn try_from(value: i32) -> Result<Self, OutOfRange> {
        Self::try_from(i64::from(value))
    }
}

impl From<UniverseNumber> for u16 {
    fn from(universe: UniverseNumber) -> Self {
        universe.0
    }
}

/// The universes of a stage: ascending, each once, at least one. Venues leave gaps (1 and 7), so
/// this is a list and not a count.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
// Read from plain numbers, so every refusal is a sentence of its own.
#[serde(try_from = "Vec<i64>", into = "Vec<UniverseNumber>")]
#[ts(as = "Vec<UniverseNumber>")]
pub struct StageUniverses(Vec<UniverseNumber>);

#[derive(Clone, Debug, PartialEq, thiserror::Error)]
pub enum StageUniversesError {
    #[error("A stage has at least one universe, but the list of universes is empty.")]
    Empty,
    #[error("{0}")]
    OutOfRange(#[from] OutOfRange),
    #[error("Universe {universe} is listed twice.")]
    Duplicate { universe: UniverseNumber },
    #[error("Universes are listed in ascending order, but {universe} follows {before}.")]
    NotAscending {
        before: UniverseNumber,
        universe: UniverseNumber,
    },
}

impl StageUniverses {
    pub fn first_only() -> Self {
        Self(vec![UniverseNumber::FIRST])
    }

    pub fn holds(&self, universe: UniverseNumber) -> bool {
        self.position(universe).is_some()
    }

    fn position(&self, universe: UniverseNumber) -> Option<usize> {
        self.0.binary_search(&universe).ok()
    }

    pub fn iter(&self) -> impl Iterator<Item = UniverseNumber> {
        self.0.iter().copied()
    }
}

impl TryFrom<Vec<UniverseNumber>> for StageUniverses {
    type Error = StageUniversesError;

    fn try_from(universes: Vec<UniverseNumber>) -> Result<Self, StageUniversesError> {
        if universes.is_empty() {
            return Err(StageUniversesError::Empty);
        }
        for pair in universes.windows(2) {
            let (before, universe) = (pair[0], pair[1]);
            if universe == before {
                return Err(StageUniversesError::Duplicate { universe });
            }
            if universe < before {
                return Err(StageUniversesError::NotAscending { before, universe });
            }
        }
        Ok(Self(universes))
    }
}

impl TryFrom<Vec<i64>> for StageUniverses {
    type Error = StageUniversesError;

    fn try_from(universes: Vec<i64>) -> Result<Self, StageUniversesError> {
        let numbers = universes
            .into_iter()
            .map(UniverseNumber::try_from)
            .collect::<Result<Vec<_>, _>>()?;
        Self::try_from(numbers)
    }
}

impl From<StageUniverses> for Vec<UniverseNumber> {
    fn from(universes: StageUniverses) -> Self {
        universes.0
    }
}

/// `universe 1` or `universes 1, 5 and 7`, for error messages.
impl std::fmt::Display for StageUniverses {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let Some((last, others)) = self.0.split_last() else {
            return Ok(());
        };
        let Some((first, between)) = others.split_first() else {
            return write!(f, "universe {last}");
        };
        write!(f, "universes {first}")?;
        for universe in between {
            write!(f, ", {universe}")?;
        }
        write!(f, " and {last}")
    }
}

#[derive(Clone, Debug)]
pub struct DmxUniverse {
    channels: [u8; UNIVERSE_SIZE],
}

impl DmxUniverse {
    pub fn new() -> Self {
        Self {
            channels: [0; UNIVERSE_SIZE],
        }
    }

    pub fn channel(&self, address: DmxAddress) -> u8 {
        self.channels[address.index()]
    }

    pub(crate) fn clear(&mut self) {
        self.channels.fill(0);
    }

    /// Address 1 first.
    pub fn bytes(&self) -> &[u8; UNIVERSE_SIZE] {
        &self.channels
    }

    pub fn write_u8(&mut self, address: DmxAddress, byte: u8) {
        self.channels[address.index()] = byte;
    }
}

impl Default for DmxUniverse {
    fn default() -> Self {
        Self::new()
    }
}

/// The bytes of every universe of one stage. All of them exist from the start, so writing never
/// allocates.
#[derive(Clone, Debug)]
pub struct DmxUniverses {
    numbers: StageUniverses,
    /// At the same position as its number.
    universes: Box<[DmxUniverse]>,
}

impl DmxUniverses {
    pub fn new(numbers: &StageUniverses) -> Self {
        Self {
            numbers: numbers.clone(),
            universes: numbers.iter().map(|_| DmxUniverse::new()).collect(),
        }
    }

    pub(crate) fn numbers(&self) -> &StageUniverses {
        &self.numbers
    }

    /// `None` for a universe the stage lacks. Looked up on each call, so a number stays right when
    /// frames of one stage meet a buffer of another.
    pub fn universe(&self, number: UniverseNumber) -> Option<&DmxUniverse> {
        self.universes.get(self.numbers.position(number)?)
    }

    pub fn universe_mut(&mut self, number: UniverseNumber) -> Option<&mut DmxUniverse> {
        self.universes.get_mut(self.numbers.position(number)?)
    }

    fn iter(&self) -> impl Iterator<Item = (UniverseNumber, &DmxUniverse)> {
        self.numbers.iter().zip(&self.universes)
    }

    pub(crate) fn clear(&mut self) {
        for universe in &mut self.universes {
            universe.clear();
        }
    }

    /// Copies every universe both have. Both lists ascend, so one walk finds the pairs without
    /// allocating.
    pub fn copy_from(&mut self, other: &Self) {
        let mut others = other.iter().peekable();
        for (number, universe) in self.numbers.iter().zip(&mut self.universes) {
            while others
                .next_if(|(other_number, _)| *other_number < number)
                .is_some()
            {}
            if let Some((_, other)) = others.next_if(|(other_number, _)| *other_number == number) {
                universe.clone_from(other);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dmx::DmxAddress;

    fn numbers(universes: &[i32]) -> Vec<UniverseNumber> {
        universes
            .iter()
            .map(|universe| UniverseNumber::try_from(*universe).unwrap())
            .collect()
    }

    fn stage_universes(universes: &[i32]) -> StageUniverses {
        StageUniverses::try_from(numbers(universes)).unwrap()
    }

    #[test]
    fn the_universes_of_a_stage_ascend_without_duplicates_and_are_at_least_one() {
        let rejected = [
            (
                "[]",
                "A stage has at least one universe, but the list of universes is empty.",
            ),
            (
                "[7, 1]",
                "Universes are listed in ascending order, but 1 follows 7.",
            ),
            ("[1, 7, 7]", "Universe 7 is listed twice."),
            ("[0, 7]", "Universe 0 is outside 1 to 65535."),
            ("[1, 70000]", "Universe 70000 is outside 1 to 65535."),
            (
                "[1, 3000000000]",
                "Universe 3000000000 is outside 1 to 65535.",
            ),
        ];
        for (json, message) in rejected {
            let error = serde_json::from_str::<StageUniverses>(json).unwrap_err();
            assert_eq!(error.to_string(), message, "{json}");
        }
        let universes: StageUniverses = serde_json::from_str("[1, 7]").unwrap();
        assert_eq!(serde_json::to_string(&universes).unwrap(), "[1,7]");
        assert!(universes.holds(UniverseNumber::try_from(7).unwrap()));
        assert!(!universes.holds(UniverseNumber::try_from(2).unwrap()));
    }

    #[test]
    fn error_messages_name_the_universes_of_a_stage() {
        let named = [
            (&[3][..], "universe 3"),
            (&[1, 7], "universes 1 and 7"),
            (&[1, 5, 7], "universes 1, 5 and 7"),
        ];
        for (universes, name) in named {
            assert_eq!(stage_universes(universes).to_string(), name);
        }
    }

    #[test]
    fn bytes_are_copied_by_universe_number_not_by_position() {
        let first_bytes = |dmx: &DmxUniverses| -> Vec<(u16, u8)> {
            dmx.iter()
                .map(|(number, universe)| (number.value(), universe.channel(DmxAddress::FIRST)))
                .collect()
        };
        let mut from = DmxUniverses::new(&stage_universes(&[1, 2, 7]));
        for (byte, number) in numbers(&[1, 2, 7]).into_iter().enumerate() {
            let universe = from.universe_mut(number).unwrap();
            universe.write_u8(DmxAddress::FIRST, 10 * (byte as u8 + 1));
        }
        assert_eq!(first_bytes(&from), [(1, 10), (2, 20), (7, 30)]);

        let mut to = DmxUniverses::new(&stage_universes(&[2, 5, 7, 9]));
        to.copy_from(&from);
        assert_eq!(first_bytes(&to), [(2, 20), (5, 0), (7, 30), (9, 0)]);
        assert!(to.universe(UniverseNumber::FIRST).is_none());
    }
}
