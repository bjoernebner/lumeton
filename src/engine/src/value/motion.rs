use super::Percent;
use serde::Serialize;
use ts_rs::TS;

/// Pan and tilt, each 0 to 1 for -180 to +180 degrees, so 0.5/0.5 is home. In `realDegrees` they
/// point in the room as an unrotated, hanging head would; in `fullTravel` they span the travel of
/// each head.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, TS)]
pub struct Motion {
    pan: Percent,
    tilt: Percent,
}

impl Motion {
    pub(crate) const HOME: Self = Self {
        pan: Percent::HALF,
        tilt: Percent::HALF,
    };

    pub(crate) fn new(pan: Percent, tilt: Percent) -> Self {
        Self { pan, tilt }
    }

    pub(crate) fn pan(self) -> Percent {
        self.pan
    }

    pub(crate) fn tilt(self) -> Percent {
        self.tilt
    }
}
