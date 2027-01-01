//! The bank: the block of tracks and perform rows that the connected controllers play. It is live
//! state and never saved.

use super::controller_profile::BankSize;
use serde::Serialize;
use ts_rs::TS;

/// Where the bank stands: the first track and the first perform row it grabs, from 0.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct BankOffset {
    pub column: usize,
    pub row: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BankStep {
    Left,
    Right,
    Up,
    Down,
}

/// How many tracks and perform rows the active program has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ShowSize {
    pub tracks: usize,
    pub rows: usize,
}

impl BankOffset {
    /// Keeps the bank inside the show. A show smaller than the bank puts it at the start.
    pub(crate) fn held(self, size: BankSize, show: ShowSize) -> Self {
        Self {
            column: self.column.min(show.tracks.saturating_sub(size.columns)),
            row: self.row.min(show.rows.saturating_sub(size.rows)),
        }
    }

    pub(crate) fn stepped(self, step: BankStep, size: BankSize, show: ShowSize) -> Self {
        let held = self.held(size, show);
        let moved = match step {
            BankStep::Left => Self {
                column: held.column.saturating_sub(1),
                ..held
            },
            BankStep::Right => Self {
                column: held.column + 1,
                ..held
            },
            BankStep::Up => Self {
                row: held.row.saturating_sub(1),
                ..held
            },
            BankStep::Down => Self {
                row: held.row + 1,
                ..held
            },
        };
        moved.held(size, show)
    }
}

/// The bank as the clients draw it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct BankFrame {
    /// The first track, from 0.
    pub column: usize,
    /// The first perform row, from 0.
    pub row: usize,
    pub columns: usize,
    pub rows: usize,
}

#[cfg(test)]
mod tests {
    use super::*;

    const EIGHT_BY_FIVE: BankSize = BankSize {
        columns: 8,
        rows: 5,
    };

    #[test]
    fn bank_keys_move_one_place_until_the_frame_reaches_the_edge_of_the_show() {
        let show = ShowSize {
            tracks: 10,
            rows: 6,
        };
        let step = |offset: BankOffset, step| offset.stepped(step, EIGHT_BY_FIVE, show);
        let start = BankOffset::default();
        let once = step(start, BankStep::Right);
        assert_eq!(once, BankOffset { column: 1, row: 0 });
        let twice = step(once, BankStep::Right);
        assert_eq!(twice, BankOffset { column: 2, row: 0 });
        assert_eq!(
            step(twice, BankStep::Right),
            twice,
            "the frame stays in the show"
        );
        assert_eq!(step(start, BankStep::Left), start);
        let down = step(start, BankStep::Down);
        assert_eq!(down, BankOffset { column: 0, row: 1 });
        assert_eq!(step(down, BankStep::Down), down);
        assert_eq!(step(down, BankStep::Up), start);
        let small = ShowSize { tracks: 6, rows: 3 };
        assert_eq!(start.stepped(BankStep::Right, EIGHT_BY_FIVE, small), start);
        assert_eq!(
            twice
                .held(EIGHT_BY_FIVE, ShowSize { tracks: 9, rows: 6 })
                .column,
            1
        );
    }
}
