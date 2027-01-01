use super::{Interpolate, Percent};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Segment {
    Linear,
    Hold,
    Curve,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct AutomationKey<T> {
    pub beat: f64,
    pub value: T,
    pub out_segment: Segment,
}

/// The keys sorted by beat; `None` for a beat that is no finite number and for a third key on one
/// beat. Two keys on one beat keep their order and make the curve jump there.
pub(crate) fn sorted_keys<T: Copy>(
    mut keys: Vec<AutomationKey<T>>,
) -> Option<Vec<AutomationKey<T>>> {
    if keys.iter().any(|key| !key.beat.is_finite()) {
        return None;
    }
    keys.sort_by(|left, right| left.beat.total_cmp(&right.beat));
    if keys.windows(3).any(|three| three[0].beat == three[2].beat) {
        return None;
    }
    Some(keys)
}

/// The value of a curve at `beat`. The first and last values hold beyond the ends, and on a jump
/// the second key counts. `later` holds the keys after `first`, sorted by beat.
pub(crate) fn sample_keys<T: Interpolate>(
    first: AutomationKey<T>,
    later: impl IntoIterator<Item = AutomationKey<T>>,
    beat: f64,
) -> T {
    let mut left = first;
    if beat < left.beat {
        return left.value;
    }
    for right in later {
        if beat < right.beat {
            let progress = (beat - left.beat) / (right.beat - left.beat);
            return left
                .value
                .interpolate_toward(right.value, eased(left.out_segment, progress));
        }
        left = right;
    }
    left.value
}

fn eased(segment: Segment, progress: f64) -> Percent {
    let progress = progress as f32;
    match segment {
        Segment::Hold => Percent::ZERO,
        Segment::Curve => Percent::from_fraction(progress * progress * (3.0 - 2.0 * progress)),
        Segment::Linear => Percent::from_fraction(progress),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_keys_on_a_beat_make_the_curve_jump() {
        let key = |beat, fraction| AutomationKey {
            beat,
            value: Percent::from_fraction(fraction),
            out_segment: Segment::Linear,
        };
        let sawtooth = vec![
            key(0.0, 0.5),
            key(0.0, 0.0),
            key(4.0, 1.0),
            key(4.0, 0.0),
            key(8.0, 1.0),
        ];
        let keys = sorted_keys(sawtooth.clone()).unwrap();
        let at = |beat| sample_keys(keys[0], keys[1..].iter().copied(), beat).fraction();
        assert_eq!([0.0, 2.0, 4.0, 6.0].map(at), [0.0, 0.5, 0.0, 0.5]);
        assert!(at(3.999) > 0.99);
        assert_eq!(sorted_keys([sawtooth, vec![key(4.0, 0.5)]].concat()), None);
    }
}
