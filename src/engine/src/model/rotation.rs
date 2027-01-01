use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// A rotation in degrees, as in MVR and GDTF: about the axes of the parent, first X, then Y, then
/// Z, each counterclockwise seen from the positive axis.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct AxisDegrees {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl AxisDegrees {
    #[cfg(test)]
    pub(crate) const ZERO: Self = Self::new(0.0, 0.0, 0.0);

    pub(crate) const fn new(x: f64, y: f64, z: f64) -> Self {
        Self { x, y, z }
    }

    pub(super) fn is_finite(self) -> bool {
        [self.x, self.y, self.z]
            .iter()
            .all(|degrees| degrees.is_finite())
    }
}

/// A rotation as a matrix, between the coordinates of a body and those of what it sits in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Rotation {
    /// The columns are the body's X, Y and Z axes in the outer coordinates.
    body_to_outer: [[f64; 3]; 3],
}

impl Rotation {
    pub(crate) const NONE: Self = Self {
        body_to_outer: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
    };

    pub(crate) fn from_degrees(degrees: AxisDegrees) -> Self {
        let turn = |v: [f64; 3]| turned(v, degrees);
        let [x, y, z] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]].map(turn);
        Self {
            body_to_outer: [[x[0], y[0], z[0]], [x[1], y[1], z[1]], [x[2], y[2], z[2]]],
        }
    }

    pub(crate) fn to_outer(self, v: [f64; 3]) -> [f64; 3] {
        self.body_to_outer
            .map(|row| row[0] * v[0] + row[1] * v[1] + row[2] * v[2])
    }

    /// The inverse of a rotation is its transpose.
    pub(crate) fn to_body(self, v: [f64; 3]) -> [f64; 3] {
        let m = self.body_to_outer;
        [0, 1, 2].map(|column| m[0][column] * v[0] + m[1][column] * v[1] + m[2][column] * v[2])
    }

    /// The rotation of a body turned by `inner` inside a body turned by `self`.
    pub(crate) fn with_inner(self, inner: Self) -> Self {
        let m = inner.body_to_outer;
        let columns =
            [0, 1, 2].map(|column| self.to_outer([m[0][column], m[1][column], m[2][column]]));
        let [x, y, z] = columns;
        Self {
            body_to_outer: [[x[0], y[0], z[0]], [x[1], y[1], z[1]], [x[2], y[2], z[2]]],
        }
    }
}

/// `v` turned about X, then Y, then Z.
fn turned([x, y, z]: [f64; 3], degrees: AxisDegrees) -> [f64; 3] {
    let (sin_x, cos_x) = degrees.x.to_radians().sin_cos();
    let (sin_y, cos_y) = degrees.y.to_radians().sin_cos();
    let (sin_z, cos_z) = degrees.z.to_radians().sin_cos();
    let (y, z) = (cos_x * y - sin_x * z, sin_x * y + cos_x * z);
    let (x, z) = (cos_y * x + sin_y * z, -sin_y * x + cos_y * z);
    let (x, y) = (cos_z * x - sin_z * y, sin_z * x + cos_z * y);
    [x, y, z]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rounded(v: [f64; 3]) -> [f64; 3] {
        v.map(|value| (value * 1e9).round() / 1e9 + 0.0)
    }

    #[test]
    fn to_body_undoes_to_outer() {
        let rotation = Rotation::from_degrees(AxisDegrees::new(35.0, -80.0, 15.0));
        let v = [0.3, -0.5, 0.8];
        assert_eq!(rounded(rotation.to_body(rotation.to_outer(v))), rounded(v));
    }

    #[test]
    fn a_part_turned_inside_a_turned_body_turns_by_both() {
        let quarter_about_z = Rotation::from_degrees(AxisDegrees::new(0.0, 0.0, 90.0));
        let half = quarter_about_z.with_inner(quarter_about_z);
        assert_eq!(rounded(half.to_outer([1.0, 0.0, 0.0])), [-1.0, 0.0, 0.0]);
        // A part tipped about its parent's X axis, in a parent turned a quarter about Z, tips about
        // the stage's Y axis.
        let tipped = Rotation::from_degrees(AxisDegrees::new(90.0, 0.0, 0.0));
        let both = quarter_about_z.with_inner(tipped);
        assert_eq!(rounded(both.to_outer([0.0, 1.0, 0.0])), [0.0, 0.0, 1.0]);
        assert_eq!(rounded(both.to_outer([0.0, 0.0, 1.0])), [1.0, 0.0, 0.0]);
    }
}
