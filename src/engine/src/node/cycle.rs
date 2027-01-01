//! The cycle controls. They turn the clock of the effect into repeating cycles of a note value,
//! which follows the tempo, or of milliseconds. `phase` runs from 0 to 1 once per cycle, `step`
//! counts the cycles.

use crate::node::{NodeContext, NodeInputs, NodeResults};
use crate::value::{Milliseconds, NoteValue, Percent, Step};

pub(crate) fn beat_cycle(inputs: &NodeInputs, context: &NodeContext) -> Option<NodeResults> {
    let duration: NoteValue = inputs.get(0)?;
    Some(cycle_results(context.clock.beat / duration.beats()))
}

pub(crate) fn time_cycle(inputs: &NodeInputs, context: &NodeContext) -> Option<NodeResults> {
    let duration: Milliseconds = inputs.get(0)?;
    Some(cycle_results(
        context.clock.seconds * 1000.0 / f64::from(duration.value()),
    ))
}

fn cycle_results(cycles: f64) -> NodeResults {
    NodeResults::two(
        Percent::from_fraction(cycles.rem_euclid(1.0) as f32),
        Step::of_whole(cycles),
    )
}

#[cfg(test)]
mod tests {
    use super::{beat_cycle, time_cycle};
    use crate::node::{ClockPosition, NodeContext, NodeInputs, ValueSource};
    use crate::value::{Milliseconds, NoteValue, Percent, Step, Value};

    fn at(beat: f64, seconds: f64) -> NodeContext<'static> {
        NodeContext {
            clock: ClockPosition { beat, seconds },
            ..NodeContext::default()
        }
    }

    #[test]
    fn a_beat_cycle_of_a_quarter_note_runs_once_per_beat() {
        let sources = [ValueSource::Fixed(Value::NoteValue(NoteValue::new(1, 4)))];
        let results = beat_cycle(&NodeInputs::new(&sources, &[], &[]), &at(5.5, 0.0)).unwrap();
        let phase: Percent = results.get(0).and_then(Value::to).unwrap();
        assert!((phase.fraction() - 0.5).abs() < 1e-5);
        assert_eq!(results.get(1), Some(Step::new(5).into()));
    }

    #[test]
    fn before_the_content_of_a_clip_the_cycles_count_on_below_zero() {
        let sources = [ValueSource::Fixed(Value::NoteValue(NoteValue::new(1, 4)))];
        let results = beat_cycle(&NodeInputs::new(&sources, &[], &[]), &at(-1.25, 0.0)).unwrap();
        assert_eq!(results.get(0), Some(Percent::from_fraction(0.75).into()));
        assert_eq!(results.get(1), Some(Step::new(-2).into()));
    }

    #[test]
    fn a_time_cycle_of_1_ms_counts_3_6_million_steps_in_an_hour() {
        let sources = [ValueSource::Fixed(Value::Milliseconds(Milliseconds::new(
            1,
        )))];
        let results = time_cycle(&NodeInputs::new(&sources, &[], &[]), &at(0.0, 3600.0)).unwrap();
        assert_eq!(results.get(1), Some(Step::new(3_600_000).into()));
    }
}
