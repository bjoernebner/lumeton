//! The preview of one effect, independent of groups and stage and never on DMX. The cells act like
//! the lights in the grid of a group: an area is 10 x 10 cells, a line 10, a point one. Motion uses
//! 4 x 4 and 4, because an aim needs room to show. A Generic effect shows its value, because nobody
//! knows what the capability looks like.
//!
//! The preview of a clip uses the clip's mode. An axis that runs up (`row`, `depth`, `height`) also
//! runs up the preview.

use crate::model::{Axis, EffectType, Form, Mode, ModeAxis};
use crate::node::{ClockPosition, LightPlace, NodeContext};
use crate::runtime::effect::{CompiledEffect, PlayedValue};
use crate::runtime::preview::LightColor;
use crate::value::{Bpm, Color, LightIndex, Motion, Percent, Value};
use serde::{Deserialize, Serialize};
use std::time::Instant;
use ts_rs::TS;
use uuid::Uuid;

/// The cells of a line and the side of an area, for Dim, Color and Generic.
pub(crate) const EFFECT_PREVIEW_COLUMNS: usize = 10;
/// The same for Motion.
pub(crate) const MOTION_PREVIEW_COLUMNS: usize = 4;
const MAX_CELLS: usize = EFFECT_PREVIEW_COLUMNS * EFFECT_PREVIEW_COLUMNS;

/// An effect of the show, an effect of the library, or the effect of a clip in the clip's mode. The
/// preview follows edits of the show.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum EffectPreviewSource {
    Show(Uuid),
    Library(Uuid),
    Clip(Uuid),
}

/// The cells for an effect type and a mode. A line is one row, or one column if its axis runs up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Template {
    mode: Mode,
    columns: usize,
    rows: usize,
}

impl Template {
    fn of(effect_type: EffectType, mode: Mode) -> Self {
        let line = match effect_type {
            EffectType::Dim | EffectType::Color | EffectType::Generic => EFFECT_PREVIEW_COLUMNS,
            EffectType::Motion => MOTION_PREVIEW_COLUMNS,
        };
        let (columns, rows) = match mode {
            Mode::Area { .. } => (line, line),
            Mode::Line { x } if runs_up(x) => (1, line),
            Mode::Line { .. } => (line, 1),
            Mode::Point {} => (1, 1),
        };
        Self {
            mode,
            columns,
            rows,
        }
    }

    fn cells(self) -> usize {
        self.columns * self.rows
    }

    /// What the Place node gives the cell at `index` (reading order from the top). Columns count
    /// from the left and rows from the bottom.
    fn cell_place(self, index: usize) -> LightPlace {
        let column = index % self.columns;
        let row = index / self.columns;
        let middle = |field: usize, fields: usize| (field as f32 + 0.5) / fields as f32;
        let across = (middle(column, self.columns), column, self.columns);
        let up = (1.0 - middle(row, self.rows), self.rows - 1 - row, self.rows);
        let number = |axis: ModeAxis, (place, field, fields): (f32, usize, usize)| {
            let index = axis.direction.field_index(field as u32, fields as u32);
            (
                Percent::from_fraction(axis.direction.number_at(place)),
                index,
            )
        };
        let none = (Percent::ZERO, LightIndex::ONLY);
        let ((x, x_index), (y, y_index)) = match self.mode {
            Mode::Point {} => (none, none),
            Mode::Line { x } => (number(x, if runs_up(x) { up } else { across }), none),
            Mode::Area { x, y, .. } if runs_up(x) => (number(x, up), number(y, across)),
            Mode::Area { x, y, .. } => (number(x, across), number(y, up)),
        };
        LightPlace {
            x,
            y,
            x_index,
            y_index,
        }
    }
}

fn runs_up(axis: ModeAxis) -> bool {
    matches!(axis.axis, Axis::Row | Axis::Depth | Axis::Height)
}

/// An effect compiled with the start values of its parameters, so it renders without allocating.
pub(crate) struct CompiledEffectPreview {
    source: EffectPreviewSource,
    effect_type: EffectType,
    form: Form,
    template: Template,
    effect: CompiledEffect,
    parameter_values: Vec<Value>,
}

impl CompiledEffectPreview {
    /// `parameter_values` in the order of the effect's parameters. `mode` must have the effect's
    /// form.
    pub(crate) fn new(
        source: EffectPreviewSource,
        effect_type: EffectType,
        mode: Mode,
        effect: CompiledEffect,
        parameter_values: Vec<Value>,
    ) -> Self {
        Self {
            source,
            effect_type,
            form: mode.form(),
            template: Template::of(effect_type, mode),
            effect,
            parameter_values,
        }
    }

    pub(crate) fn render(&mut self, position: ClockPosition) -> EffectPreviewFrame {
        let template = self.template;
        let mut values = [None; MAX_CELLS];
        for (index, value) in values.iter_mut().enumerate().take(template.cells()) {
            let context = NodeContext {
                clock: position,
                place: template.cell_place(index),
                parameter_values: &self.parameter_values,
            };
            *value = self.effect.light(&context);
        }
        EffectPreviewFrame {
            source: self.source,
            effect_type: self.effect_type,
            form: self.form,
            columns: template.columns,
            values,
            count: template.cells(),
        }
    }
}

/// One frame of cells, which the engine thread turns into the wire view.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct EffectPreviewFrame {
    source: EffectPreviewSource,
    effect_type: EffectType,
    form: Form,
    columns: usize,
    values: [Option<PlayedValue>; MAX_CELLS],
    count: usize,
}

impl EffectPreviewFrame {
    fn cells(&self) -> &[Option<PlayedValue>] {
        self.values.get(..self.count).unwrap_or(&[])
    }

    pub(crate) fn view(&self) -> EffectPreviewView {
        let cells = self.cells().iter().copied();
        EffectPreviewView {
            effect: self.source,
            form: self.form,
            columns: self.columns,
            cells: match self.effect_type {
                EffectType::Dim => EffectPreviewCells::Dim(
                    cells
                        .map(|light| match light {
                            Some(PlayedValue::Dim(level)) => Some(level),
                            _ => None,
                        })
                        .collect(),
                ),
                EffectType::Color => EffectPreviewCells::Color(
                    cells
                        .map(|light| match light {
                            Some(PlayedValue::Color(color)) => Some(color_light(color)),
                            _ => None,
                        })
                        .collect(),
                ),
                EffectType::Motion => EffectPreviewCells::Motion(
                    cells
                        .map(|light| match light {
                            Some(PlayedValue::Motion(motion)) => Some(motion),
                            _ => None,
                        })
                        .collect(),
                ),
                EffectType::Generic => EffectPreviewCells::Generic(
                    cells
                        .map(|light| match light {
                            Some(PlayedValue::Level(level)) => Some(level),
                            _ => None,
                        })
                        .collect(),
                ),
            },
        }
    }
}

fn color_light(color: Color) -> LightColor {
    let (r, g, b) = color.rgb();
    LightColor { r, g, b }
}

/// The cells in reading order, top row first, `columns` to a row.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct EffectPreviewView {
    pub effect: EffectPreviewSource,
    pub form: Form,
    pub columns: usize,
    pub cells: EffectPreviewCells,
}

/// What each cell shows: brightness, color, the aim of a head, or a plain value. Null while no wire
/// reaches the Output.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum EffectPreviewCells {
    Dim(Vec<Option<Percent>>),
    Color(Vec<Option<LightColor>>),
    Motion(Vec<Option<Motion>>),
    Generic(Vec<Option<Percent>>),
}

/// The clock of the preview. It follows the program while the transport plays, and runs on by
/// itself at the program's tempo while it stands.
#[derive(Clone, Copy, Default)]
pub(crate) struct EffectPreviewClock {
    position: ClockPosition,
    last: Option<Instant>,
}

impl EffectPreviewClock {
    pub(crate) fn advance(
        &mut self,
        at: Instant,
        playing: bool,
        program_position: ClockPosition,
        bpm: Bpm,
    ) -> ClockPosition {
        let elapsed = self
            .last
            .map_or(0.0, |last| at.saturating_duration_since(last).as_secs_f64());
        self.last = Some(at);
        self.position = if playing {
            program_position
        } else {
            ClockPosition {
                beat: self.position.beat + bpm.beats(elapsed),
                seconds: self.position.seconds + elapsed,
            }
        };
        self.position
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Direction;

    #[test]
    fn an_area_puts_each_cell_in_the_middle_of_its_field_with_the_top_row_highest() {
        let area = Template::of(
            EffectType::Dim,
            Mode::start_of(Form::Area, crate::model::HoldsKind::Grid),
        );
        let first = area.cell_place(0);
        let last = area.cell_place(area.cells() - 1);
        let near = |place: LightPlace, x: f32, y: f32| {
            (place.x.fraction() - x).abs() < 1e-6 && (place.y.fraction() - y).abs() < 1e-6
        };
        assert!(near(first, 0.05, 0.95));
        assert!(near(last, 0.95, 0.05));
        assert_eq!(
            (first.x_index, first.y_index),
            (LightIndex::new(0, 10), LightIndex::new(9, 10))
        );
        assert_eq!(
            (last.x_index, last.y_index),
            (LightIndex::new(9, 10), LightIndex::new(0, 10))
        );
    }

    #[test]
    fn a_line_counts_its_cells_along_x_and_a_point_is_one_light() {
        let line = Template::of(
            EffectType::Color,
            Mode::start_of(Form::Line, crate::model::HoldsKind::Grid),
        );
        let cell = line.cell_place(7);
        assert_eq!(cell.x.fraction(), 0.75);
        assert_eq!(
            (cell.x_index, cell.y_index),
            (LightIndex::new(7, 10), LightIndex::ONLY)
        );
        let point = Template::of(EffectType::Dim, Mode::Point {});
        assert_eq!(point.cells(), 1);
        let place = point.cell_place(0);
        assert_eq!((place.x.fraction(), place.y.fraction()), (0.0, 0.0));
        assert_eq!(
            (place.x_index, place.y_index),
            (LightIndex::ONLY, LightIndex::ONLY)
        );
    }

    #[test]
    fn a_clips_mode_folds_or_turns_the_template_and_stands_a_line_up_along_an_upward_axis() {
        let line = |axis, direction| {
            Template::of(
                EffectType::Dim,
                Mode::Line {
                    x: ModeAxis { axis, direction },
                },
            )
        };
        let from_middle = line(Axis::Width, Direction::CenterOut);
        assert_eq!((from_middle.columns, from_middle.rows), (10, 1));
        let numbers: Vec<f32> = (0..10)
            .map(|index| from_middle.cell_place(index).x.fraction())
            .collect();
        assert!((numbers[0] - 0.9).abs() < 1e-6 && numbers[4] < 0.2 && numbers[5] < 0.2);
        assert_eq!(from_middle.cell_place(4).x_index, LightIndex::new(0, 5));
        assert_eq!(from_middle.cell_place(5).x_index, LightIndex::new(0, 5));

        let upright = line(Axis::Height, Direction::Reverse);
        assert_eq!((upright.columns, upright.rows), (1, 10));
        // In reverse the top cell reads 0 and is the first light.
        assert!(upright.cell_place(0).x.fraction() < 0.1);
        assert_eq!(upright.cell_place(0).x_index, LightIndex::new(0, 10));

        let turned = Template::of(
            EffectType::Dim,
            Mode::Area {
                x: ModeAxis {
                    axis: Axis::Row,
                    direction: Direction::Forward,
                },
                y: ModeAxis {
                    axis: Axis::Column,
                    direction: Direction::Forward,
                },
                linked: true,
            },
        );
        // The top left cell: x runs up and reads near 1, y runs across and reads near 0.
        let top_left = turned.cell_place(0);
        assert!((top_left.x.fraction() - 0.95).abs() < 1e-6);
        assert!((top_left.y.fraction() - 0.05).abs() < 1e-6);
    }

    #[test]
    fn the_clock_runs_on_at_the_tempo_while_stopped_and_follows_the_program_while_playing() {
        let mut clock = EffectPreviewClock::default();
        let start = Instant::now();
        let bpm = Bpm::try_from(120.0).unwrap();
        let program_position = ClockPosition {
            beat: 8.0,
            seconds: 4.0,
        };
        assert_eq!(clock.advance(start, false, program_position, bpm).beat, 0.0);
        let later = start + std::time::Duration::from_secs(1);
        let stopped = clock.advance(later, false, program_position, bpm);
        assert!((stopped.beat - 2.0).abs() < 1e-9);
        assert!((stopped.seconds - 1.0).abs() < 1e-9);
        let playing = clock.advance(later, true, program_position, bpm);
        assert_eq!(playing.beat, 8.0);
    }
}
