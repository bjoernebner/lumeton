use super::{Color, Percent};
use serde::{Deserialize, Serialize, Serializer};
use ts_rs::TS;

/// One stop of a gradient. Position, hue and saturation are fractions of 1.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub(crate) struct GradientStop {
    position: Percent,
    hue: Percent,
    saturation: Percent,
}

impl GradientStop {
    pub(crate) fn new(position: Percent, color: Color) -> Self {
        Self {
            position,
            hue: color.hue(),
            saturation: color.saturation(),
        }
    }

    pub(crate) fn position(self) -> Percent {
        self.position
    }

    pub(crate) fn color(self) -> Color {
        Color::new(self.hue, self.saturation)
    }
}

/// The stops of a Gradient node, sorted by position. Two stops on the same position make a hard
/// edge. Fixed storage, so a copy never allocates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct GradientStops {
    stops: [GradientStop; Self::MAX],
    count: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, thiserror::Error)]
pub enum GradientError {
    #[error("A gradient needs at least {min} stops, not {count}.", min = GradientStops::MIN)]
    TooFewStops { count: usize },
    #[error("A gradient has at most {max} stops, not {count}.", max = GradientStops::MAX)]
    TooManyStops { count: usize },
    #[error(
        "Stop {later} sits before stop {earlier}; stops go in the order of their position.",
        earlier = later - 1
    )]
    StopsOutOfOrder { later: usize },
}

impl GradientStops {
    pub(crate) const MIN: usize = 2;
    pub(crate) const MAX: usize = 8;

    /// Stop numbers in errors count from 1.
    pub(crate) fn new(stops: &[GradientStop]) -> Result<Self, GradientError> {
        let count = stops.len();
        if count < Self::MIN {
            return Err(GradientError::TooFewStops { count });
        }
        if count > Self::MAX {
            return Err(GradientError::TooManyStops { count });
        }
        if let Some(index) = stops
            .windows(2)
            .position(|pair| pair[1].position < pair[0].position)
        {
            return Err(GradientError::StopsOutOfOrder { later: index + 2 });
        }
        let mut stored = [stops[0]; Self::MAX];
        stored[..count].copy_from_slice(stops);
        Ok(Self {
            stops: stored,
            count,
        })
    }

    /// The full hue circle, red at both ends: the start value of a new Gradient node.
    pub(crate) fn hue_circle() -> Self {
        let stop = |position: f32, degrees: f32| {
            GradientStop::new(
                Percent::from_fraction(position),
                Color::new(Percent::from_fraction(degrees / 360.0), Percent::ONE),
            )
        };
        let circle = [
            stop(0.0, 0.0),
            stop(1.0 / 3.0, 120.0),
            stop(2.0 / 3.0, 240.0),
            stop(1.0, 360.0),
        ];
        let mut stops = [circle[0]; Self::MAX];
        stops[..circle.len()].copy_from_slice(&circle);
        Self {
            stops,
            count: circle.len(),
        }
    }

    pub(crate) fn as_slice(&self) -> &[GradientStop] {
        self.stops.get(..self.count).unwrap_or(&self.stops)
    }
}

impl Serialize for GradientStops {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_seq(self.as_slice())
    }
}

/// The color at `position`, given the stops sorted by position. The first and last colors hold
/// beyond the ends, and on a hard edge the later stop wins. `None` when a stop has no value.
pub(crate) fn gradient_color(
    position: Percent,
    count: usize,
    stop: impl Fn(usize) -> Option<(Percent, Color)>,
) -> Option<Color> {
    let (mut before, mut before_color) = stop(0)?;
    if position < before {
        return Some(before_color);
    }
    for index in 1..count {
        let (after, after_color) = stop(index)?;
        if position < after {
            let span = after.fraction() - before.fraction();
            let amount = Percent::from_fraction((position.fraction() - before.fraction()) / span);
            return Some(before_color.mix_toward(after_color, amount));
        }
        (before, before_color) = (after, after_color);
    }
    Some(before_color)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stop(position: f32, degrees: f32) -> GradientStop {
        GradientStop::new(
            Percent::from_fraction(position),
            Color::new(Percent::from_fraction(degrees / 360.0), Percent::ONE),
        )
    }

    fn color_at(stops: &GradientStops, position: f32) -> Color {
        let slice = stops.as_slice();
        gradient_color(Percent::from_fraction(position), slice.len(), |index| {
            slice.get(index).map(|stop| (stop.position(), stop.color()))
        })
        .unwrap()
    }

    fn assert_hue(color: Color, degrees: f32) {
        let found = color.hue().fraction() * 360.0;
        let off = (found - degrees).rem_euclid(360.0);
        assert!(
            off.min(360.0 - off) < 0.01,
            "hue {found}, expected {degrees}"
        );
    }

    #[test]
    fn a_gradient_takes_two_to_eight_stops_in_order() {
        assert_eq!(
            GradientStops::new(&[stop(0.0, 0.0)]),
            Err(GradientError::TooFewStops { count: 1 })
        );
        let nine: Vec<_> = (0..9).map(|index| stop(index as f32 / 8.0, 0.0)).collect();
        assert_eq!(
            GradientStops::new(&nine),
            Err(GradientError::TooManyStops { count: 9 })
        );
        assert_eq!(
            GradientStops::new(&[stop(0.0, 0.0), stop(0.6, 0.0), stop(0.5, 0.0)]),
            Err(GradientError::StopsOutOfOrder { later: 3 })
        );
        assert_eq!(
            GradientError::StopsOutOfOrder { later: 3 }.to_string(),
            "Stop 3 sits before stop 2; stops go in the order of their position."
        );
        assert_eq!(GradientStops::new(&nine[..8]).unwrap().as_slice().len(), 8);
    }

    #[test]
    fn a_new_gradient_runs_once_around_the_hue_circle() {
        let circle = GradientStops::hue_circle();
        assert_eq!(circle.as_slice().len(), 4);
        for (position, degrees) in [(0.0, 0.0), (1.0 / 6.0, 60.0), (0.5, 180.0), (1.0, 0.0)] {
            assert_hue(color_at(&circle, position), degrees);
        }
    }

    #[test]
    fn between_two_stops_the_color_blends_the_shorter_way() {
        let stops = GradientStops::new(&[stop(0.2, 340.0), stop(0.6, 20.0)]).unwrap();
        assert_hue(color_at(&stops, 0.0), 340.0);
        assert_hue(color_at(&stops, 0.4), 0.0);
        assert_hue(color_at(&stops, 1.0), 20.0);
    }

    #[test]
    fn two_stops_on_one_spot_make_a_hard_edge() {
        let stops = GradientStops::new(&[
            stop(0.0, 0.0),
            stop(0.5, 0.0),
            stop(0.5, 230.0),
            stop(1.0, 230.0),
        ])
        .unwrap();
        assert_hue(color_at(&stops, 0.499), 0.0);
        assert_hue(color_at(&stops, 0.5), 230.0);
        assert_hue(color_at(&stops, 0.75), 230.0);
    }

    #[test]
    fn stops_are_written_as_fractions() {
        let stops = GradientStops::new(&[stop(0.0, 0.0), stop(0.5, 180.0)]).unwrap();
        assert_eq!(
            serde_json::to_value(stops).unwrap(),
            serde_json::json!([
                {"position": 0.0, "hue": 0.0, "saturation": 1.0},
                {"position": 0.5, "hue": 0.5, "saturation": 1.0},
            ])
        );
        let read: GradientStop =
            serde_json::from_str(r#"{"position": 0.5, "hue": 0.5, "saturation": 1}"#).unwrap();
        assert_eq!(read, stop(0.5, 180.0));
        assert!(
            serde_json::from_str::<GradientStop>(r#"{"position": 1.2, "hue": 0, "saturation": 0}"#)
                .is_err()
        );
    }
}
