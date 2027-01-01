//! Form and mode. The form of an effect says how many numbers it reads per light: none (`point`),
//! one (`line`) or two (`area`), each 0 to 1. The mode of a clip says which axis gives each number:
//! the column or row in the grid of the group, or the place in the box of its zone.

use super::zone::ZoneAxis;
use crate::node::ResultDefinition;
use crate::value::{LightIndex, ValueKind};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// How many numbers an effect reads per light.
#[derive(strum::VariantArray, Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum Form {
    /// One level for all lights, e.g. a strobe.
    Point,
    /// One number, `x`, e.g. a chase or a wave.
    Line,
    /// Two numbers, `x` and `y`, e.g. flames or rings.
    Area,
}

impl Form {
    /// The results of the Place node: per number the place along the axis and the index. Those of a
    /// line are the first of an area.
    pub(crate) const fn results(self) -> &'static [ResultDefinition] {
        const RESULTS: [ResultDefinition; 4] = [
            ResultDefinition::new("x", "X", ValueKind::Percent),
            ResultDefinition::new("xIndex", "X index", ValueKind::LightIndex),
            ResultDefinition::new("y", "Y", ValueKind::Percent),
            ResultDefinition::new("yIndex", "Y index", ValueKind::LightIndex),
        ];
        let (results, _) = RESULTS.split_at(match self {
            Self::Point => 0,
            Self::Line => 2,
            Self::Area => 4,
        });
        results
    }

    /// The name in the UI and in files.
    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::Point => "point",
            Self::Line => "line",
            Self::Area => "area",
        }
    }
}

/// Where a number comes from. `column` and `row` split 0 to 1 into equal fields, with the light in
/// the middle of its field. `width`, `depth` and `height` run through the box of the zone from the
/// left, front and bottom.
#[derive(strum::VariantArray, Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum Axis {
    Column,
    Row,
    Width,
    Depth,
    Height,
}

impl Axis {
    pub(crate) const fn source(self) -> HoldsKind {
        match self {
            Self::Column | Self::Row => HoldsKind::Grid,
            Self::Width | Self::Depth | Self::Height => HoldsKind::Zone,
        }
    }

    /// `None` for an axis of the grid.
    pub(crate) const fn zone_axis(self) -> Option<ZoneAxis> {
        match self {
            Self::Column | Self::Row => None,
            Self::Width => Some(ZoneAxis::Width),
            Self::Depth => Some(ZoneAxis::Depth),
            Self::Height => Some(ZoneAxis::Height),
        }
    }

    /// The matching axis when the group switches between grid and zone: column and width, row and
    /// depth. The height becomes a row.
    pub(crate) const fn on(self, source: HoldsKind) -> Self {
        match (source, self) {
            (HoldsKind::Zone, Self::Column) => Self::Width,
            (HoldsKind::Zone, Self::Row) => Self::Depth,
            (HoldsKind::Grid, Self::Width) => Self::Column,
            (HoldsKind::Grid, Self::Depth | Self::Height) => Self::Row,
            (_, axis) => axis,
        }
    }

    /// For the tooltip.
    pub(crate) const fn description(self) -> &'static str {
        match self {
            Self::Column => "along the group's grid, first column to last",
            Self::Row => "along the group's grid, first row to last",
            Self::Width => "across the group's zone, left to right",
            Self::Depth => "into the group's zone, front to back",
            Self::Height => "up the group's zone, bottom to top",
        }
    }
}

/// What the axes of a group's clips refer to: its grid or the box of its zone.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum HoldsKind {
    Grid,
    Zone,
}

impl HoldsKind {
    /// The name in messages.
    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::Grid => "grid",
            Self::Zone => "zone",
        }
    }
}

/// Which way a number runs over its axis. `centerOut` reads 0 in the middle and 1 at both ends, so
/// the effect runs outward to both sides; `edgesIn` is the reverse. The index folds the same way:
/// with an even count both middle lights share the first index.
#[derive(strum::VariantArray, Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum Direction {
    Forward,
    Reverse,
    CenterOut,
    EdgesIn,
}

impl Direction {
    /// The number a light reads at `place`, 0 to 1 along the axis.
    pub(crate) fn number_at(self, place: f32) -> f32 {
        let from_middle = (2.0 * place - 1.0).abs();
        match self {
            Self::Forward => place,
            Self::Reverse => 1.0 - place,
            Self::CenterOut => from_middle,
            Self::EdgesIn => 1.0 - from_middle,
        }
    }

    /// A place that reads `number`; for a folded axis the one in the second half.
    pub(crate) fn place_of(self, number: f32) -> f32 {
        match self {
            Self::Forward => number,
            Self::Reverse => 1.0 - number,
            Self::CenterOut => 0.5 + number / 2.0,
            Self::EdgesIn => 1.0 - number / 2.0,
        }
    }

    /// Whether both halves of the axis run alike.
    pub(crate) const fn folds(self) -> bool {
        matches!(self, Self::CenterOut | Self::EdgesIn)
    }

    /// The index of field `index` of `count`, e.g. a column of a grid. Folded, it counts from the
    /// middle and there are half as many.
    pub(crate) fn field_index(self, index: u32, count: u32) -> LightIndex {
        let count = count.max(1);
        if !self.folds() {
            return self.counted(index, count);
        }
        // Integer halving makes both middle fields of an even count share 0.
        let from_middle = index.abs_diff((count - 1).saturating_sub(index)) / 2;
        self.counted(from_middle, count.div_ceil(2))
    }

    pub(crate) fn counted(self, index: u32, count: u32) -> LightIndex {
        let count = count.max(1);
        let index = match self {
            Self::Forward | Self::CenterOut => index,
            Self::Reverse | Self::EdgesIn => (count - 1).saturating_sub(index),
        };
        LightIndex::new(index, count)
    }

    /// The name in the UI.
    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::Forward => "forward",
            Self::Reverse => "reverse",
            Self::CenterOut => "center out",
            Self::EdgesIn => "edges in",
        }
    }

    /// For the tooltip.
    pub(crate) const fn description(self) -> &'static str {
        match self {
            Self::Forward => "from the start of the axis to its end",
            Self::Reverse => "from the end of the axis to its start",
            Self::CenterOut => "from the middle out to both ends",
            Self::EdgesIn => "from both ends in to the middle",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct ModeAxis {
    pub axis: Axis,
    pub direction: Direction,
}

impl ModeAxis {
    const fn of(axis: Axis) -> Self {
        Self {
            axis,
            direction: Direction::Forward,
        }
    }
}

/// The axes of a clip, stored with the `form` they are for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "form", rename_all = "camelCase", deny_unknown_fields)]
pub enum Mode {
    // With braces serde refuses an axis here; without them it would ignore the field.
    Point {},
    Line {
        x: ModeAxis,
    },
    Area {
        x: ModeAxis,
        y: ModeAxis,
        /// Whether `x` and `y` share one scale, so a ring stays round. The longer side then runs 0
        /// to 1 and the shorter one is centered.
        linked: bool,
    },
}

impl Mode {
    /// The mode a clip starts with, also when its effect changes its form.
    pub(crate) const fn start_of(form: Form, source: HoldsKind) -> Self {
        match form {
            Form::Point => Self::Point {},
            Form::Line => Self::Line {
                x: ModeAxis::of(Axis::Column.on(source)),
            },
            Form::Area => Self::Area {
                x: ModeAxis::of(Axis::Column.on(source)),
                y: ModeAxis::of(Axis::Row.on(source)),
                linked: true,
            },
        }
    }

    /// The mode after the group switches between grid and zone. The directions stay.
    pub(crate) const fn on(self, source: HoldsKind) -> Self {
        const fn turned(axis: ModeAxis, source: HoldsKind) -> ModeAxis {
            ModeAxis {
                axis: axis.axis.on(source),
                direction: axis.direction,
            }
        }
        match self {
            Self::Point {} => Self::Point {},
            Self::Line { x } => Self::Line {
                x: turned(x, source),
            },
            Self::Area { x, y, linked } => Self::Area {
                x: turned(x, source),
                y: turned(y, source),
                linked,
            },
        }
    }

    pub(crate) fn runs_on(self, source: HoldsKind) -> bool {
        [self.x(), self.y()]
            .into_iter()
            .flatten()
            .all(|axis| axis.axis.source() == source)
    }

    pub(crate) const fn form(self) -> Form {
        match self {
            Self::Point {} => Form::Point,
            Self::Line { .. } => Form::Line,
            Self::Area { .. } => Form::Area,
        }
    }

    pub(crate) const fn x(self) -> Option<ModeAxis> {
        match self {
            Self::Point {} => None,
            Self::Line { x } | Self::Area { x, .. } => Some(x),
        }
    }

    pub(crate) const fn y(self) -> Option<ModeAxis> {
        match self {
            Self::Point {} | Self::Line { .. } => None,
            Self::Area { y, .. } => Some(y),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Axis, Direction, Form, HoldsKind, Mode, ModeAxis};
    use crate::persistence::from_json;
    use serde_json::json;

    #[test]
    fn a_mode_is_written_with_its_form_and_reads_only_the_axes_of_it() {
        let x = json!({ "axis": "row", "direction": "centerOut" });
        let line = Mode::Line {
            x: ModeAxis {
                axis: Axis::Row,
                direction: Direction::CenterOut,
            },
        };
        let stored = json!({ "form": "line", "x": x });
        assert_eq!(serde_json::to_value(line).unwrap(), stored);
        assert_eq!(from_json::<Mode>(stored).unwrap(), line);
        assert_eq!(
            from_json::<Mode>(json!({ "form": "point" })).unwrap(),
            Mode::Point {}
        );
        for broken in [
            json!({ "form": "point", "x": x }),
            json!({ "form": "line", "x": x, "linked": true }),
            json!({ "form": "line", "x": x, "y": x }),
            json!({ "form": "line" }),
            json!({ "form": "area", "x": x, "y": x }),
            json!({ "form": "area", "y": x, "linked": true }),
            json!({ "form": "line", "x": { "axis": "across", "direction": "forward" } }),
            json!({ "x": x }),
        ] {
            assert!(from_json::<Mode>(broken.clone()).is_err(), "{broken}");
        }
    }

    #[test]
    fn a_mode_starts_and_turns_along_the_axes_of_what_its_group_holds() {
        let zone = Mode::start_of(Form::Area, HoldsKind::Zone);
        assert_eq!(
            (zone.x().unwrap().axis, zone.y().unwrap().axis),
            (Axis::Width, Axis::Depth)
        );
        assert!(zone.runs_on(HoldsKind::Zone) && !zone.runs_on(HoldsKind::Grid));
        assert!(Mode::Point {}.runs_on(HoldsKind::Zone) && Mode::Point {}.runs_on(HoldsKind::Grid));
        let axis = |axis, direction| ModeAxis { axis, direction };
        let on_grid = Mode::Area {
            x: axis(Axis::Row, Direction::EdgesIn),
            y: axis(Axis::Column, Direction::Reverse),
            linked: false,
        };
        let in_zone = Mode::Area {
            x: axis(Axis::Depth, Direction::EdgesIn),
            y: axis(Axis::Width, Direction::Reverse),
            linked: false,
        };
        assert_eq!(on_grid.on(HoldsKind::Zone), in_zone);
        assert_eq!(in_zone.on(HoldsKind::Grid), on_grid);
        assert_eq!(on_grid.on(HoldsKind::Grid), on_grid);
        // A grid has no height, so it becomes a row.
        let up = Mode::Line {
            x: axis(Axis::Height, Direction::Forward),
        };
        assert_eq!(up.on(HoldsKind::Grid).x().unwrap().axis, Axis::Row);
    }

    #[test]
    fn a_folding_direction_reads_the_middle_as_0_or_1() {
        let numbers = |direction: Direction| [0.0, 0.25, 0.5, 1.0].map(|x| direction.number_at(x));
        assert_eq!(numbers(Direction::Forward), [0.0, 0.25, 0.5, 1.0]);
        assert_eq!(numbers(Direction::Reverse), [1.0, 0.75, 0.5, 0.0]);
        assert_eq!(numbers(Direction::CenterOut), [1.0, 0.5, 0.0, 1.0]);
        assert_eq!(numbers(Direction::EdgesIn), [0.0, 0.5, 1.0, 0.0]);
    }
}
