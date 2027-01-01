//! Zones: named regions of the show ("Dance floor"), and the box each stage draws for them. A group
//! with a zone plays every capability of its kind inside that box.

use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

/// A named region. Each stage has its own box for it ([`ZoneBox`]). The zone `All`, the whole
/// stage, always exists and is not stored.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Zone {
    pub id: Uuid,
    pub name: String,
}

/// In meters, in the stage coordinates of MVR: `x` to the right as the audience sees it, `y`
/// upstage, both from the stage center, `z` up from the floor.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct StagePoint {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl StagePoint {
    pub(crate) const fn new(x: f64, y: f64, z: f64) -> Self {
        Self { x, y, z }
    }

    pub(crate) fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite() && self.z.is_finite()
    }

    pub(crate) fn along(self, axis: ZoneAxis) -> f64 {
        match axis {
            ZoneAxis::Width => self.x,
            ZoneAxis::Depth => self.y,
            ZoneAxis::Height => self.z,
        }
    }
}

/// `width` from the audience's left to right, `depth` from front to back, `height` from the bottom
/// up.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub(crate) enum ZoneAxis {
    Width,
    Depth,
    Height,
}

/// From the left, front, bottom corner to the right, back, top one. It may be flat along an axis.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct ZoneBox {
    pub zone_id: Uuid,
    pub from: StagePoint,
    pub to: StagePoint,
}

impl ZoneBox {
    pub(crate) fn stage_box(&self) -> StageBox {
        StageBox {
            from: self.from,
            to: self.to,
        }
    }
}

/// In meters, parallel to the stage axes.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, TS)]
pub struct StageBox {
    pub from: StagePoint,
    pub to: StagePoint,
}

impl StageBox {
    /// The smallest box that holds every point.
    pub(crate) fn around(points: impl IntoIterator<Item = StagePoint>) -> Option<Self> {
        points.into_iter().fold(None, |around, point| {
            let Some(Self { from, to }) = around else {
                return Some(Self {
                    from: point,
                    to: point,
                });
            };
            Some(Self {
                from: StagePoint::new(
                    from.x.min(point.x),
                    from.y.min(point.y),
                    from.z.min(point.z),
                ),
                to: StagePoint::new(to.x.max(point.x), to.y.max(point.y), to.z.max(point.z)),
            })
        })
    }

    /// Whether no edge runs backward. A length of zero is allowed.
    pub(crate) fn is_valid(&self) -> bool {
        self.from.is_finite()
            && self.to.is_finite()
            && self.from.x <= self.to.x
            && self.from.y <= self.to.y
            && self.from.z <= self.to.z
    }

    /// The faces are included.
    pub(crate) fn holds(&self, point: StagePoint) -> bool {
        (self.from.x..=self.to.x).contains(&point.x)
            && (self.from.y..=self.to.y).contains(&point.y)
            && (self.from.z..=self.to.z).contains(&point.z)
    }

    pub(crate) fn length(&self, axis: ZoneAxis) -> f64 {
        self.to.along(axis) - self.from.along(axis)
    }

    /// Where the point lies along `axis`, 0 at the start of the box and 1 at its end. On an axis
    /// where the box is flat everything is in the middle.
    pub(crate) fn share(&self, point: StagePoint, axis: ZoneAxis) -> f64 {
        let length = self.length(axis);
        if length <= 0.0 {
            return 0.5;
        }
        (point.along(axis) - self.from.along(axis)) / length
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BOX: StageBox = StageBox {
        from: StagePoint::new(-2.0, 0.0, 1.0),
        to: StagePoint::new(2.0, 4.0, 1.0),
    };

    #[test]
    fn a_point_lies_at_its_share_of_the_box_and_on_a_flat_axis_in_the_middle() {
        let point = StagePoint::new(-1.0, 4.0, 1.0);
        assert_eq!(BOX.share(point, ZoneAxis::Width), 0.25);
        assert_eq!(BOX.share(point, ZoneAxis::Depth), 1.0);
        assert_eq!(BOX.share(point, ZoneAxis::Height), 0.5);
    }

    #[test]
    fn a_box_holds_its_faces_and_nothing_beyond() {
        assert!(BOX.holds(StagePoint::new(-2.0, 4.0, 1.0)));
        assert!(!BOX.holds(StagePoint::new(-2.01, 4.0, 1.0)));
        assert!(!BOX.holds(StagePoint::new(0.0, 2.0, 1.5)));
    }

    #[test]
    fn the_box_around_points_ends_at_the_outermost_of_them() {
        let around = StageBox::around([
            StagePoint::new(1.0, -3.0, 2.0),
            StagePoint::new(-4.0, 0.0, 5.0),
            StagePoint::new(0.0, 1.0, 0.5),
        ]);
        assert_eq!(
            around,
            Some(StageBox {
                from: StagePoint::new(-4.0, -3.0, 0.5),
                to: StagePoint::new(1.0, 1.0, 5.0),
            })
        );
        assert_eq!(StageBox::around([]), None);
    }
}
