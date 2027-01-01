use super::definition::{Break, Device, Geometry, Matrix, Written};
use super::own_name;
use super::rejection::GdtfModeRejection;
use crate::model::{AxisDegrees, AxisLengths, FixturePart};
use imbl::Vector;
use std::collections::HashMap;
use uuid::Uuid;

/// The parts of one mode. The largest real mode has 833, but geometry references multiply what the
/// file holds.
const MAX_PARTS: usize = 10_000;

/// The part made from a geometry, where its channels land.
pub(super) struct GeometryPlace<'a> {
    /// `None` for the root geometry, which is the fixture itself.
    pub part_id: Option<Uuid>,
    pub part_name: &'a str,
    /// Set inside a geometry reference, which says where the channels start.
    pub breaks: Option<&'a [Break]>,
}

/// The parts of a mode, and where channels find theirs.
pub(super) struct PartTree<'a> {
    pub parts: Vector<FixturePart>,
    /// By the name channels refer to. A shared geometry has one place per geometry reference.
    places: HashMap<&'a str, Vec<GeometryPlace<'a>>>,
    count: usize,
}

impl<'a> PartTree<'a> {
    /// Every geometry becomes a part, also one without channels. A geometry reference becomes a
    /// part with the parts of the geometry it points to.
    pub(super) fn of_mode(
        device: &'a Device,
        root_name: &'a str,
        new_id: fn() -> Uuid,
    ) -> Result<Self, GdtfModeRejection> {
        let root = device
            .geometry(root_name)
            .ok_or_else(|| GdtfModeRejection::GeometryNotFound(root_name.to_owned()))?;
        let place = GeometryPlace {
            part_id: None,
            part_name: root_name,
            breaks: None,
        };
        let mut tree = Self {
            parts: Vector::new(),
            places: HashMap::from([(root_name, vec![place])]),
            count: 0,
        };
        tree.parts = tree.parts_of(device, &root.children, (root_name, None), new_id)?;
        Ok(tree)
    }

    /// Empty when the mode does not hold the geometry.
    pub(super) fn places_of(&self, geometry: &str) -> &[GeometryPlace<'a>] {
        self.places.get(geometry).map_or(&[], Vec::as_slice)
    }

    fn parts_of(
        &mut self,
        device: &'a Device,
        geometries: &'a [Geometry],
        (above, breaks): (&'a str, Option<&'a [Break]>),
        new_id: fn() -> Uuid,
    ) -> Result<Vector<FixturePart>, GdtfModeRejection> {
        let mut parts = Vector::new();
        for geometry in geometries {
            self.count += 1;
            if self.count > MAX_PARTS {
                return Err(GdtfModeRejection::TooManyParts { most: MAX_PARTS });
            }
            let id = new_id();
            let name = own_name(&geometry.name)
                .ok_or_else(|| GdtfModeRejection::GeometryWithoutName(above.to_owned()))?;
            let (offset, rotation) = pose_of(&geometry.position)
                .ok_or_else(|| GdtfModeRejection::Position(name.to_owned()))?;
            // The geometry channels name, its children, and the breaks around it.
            let (channels_at, children, breaks) = match &geometry.reference {
                Some(_) if breaks.is_some() => {
                    return Err(GdtfModeRejection::NestedReference(name.to_owned()));
                }
                Some(reference) => {
                    let shared = device.geometry(&reference.geometry).ok_or_else(|| {
                        GdtfModeRejection::ReferenceNotFound {
                            reference: name.to_owned(),
                            geometry: reference.geometry.clone(),
                        }
                    })?;
                    let breaks = Some(reference.breaks.as_slice());
                    (shared.name.as_str(), &shared.children, breaks)
                }
                None => (name, &geometry.children, breaks),
            };
            self.places
                .entry(channels_at)
                .or_default()
                .push(GeometryPlace {
                    part_id: Some(id),
                    part_name: name,
                    breaks,
                });
            parts.push_back(FixturePart {
                id,
                name: name.to_owned(),
                offset,
                rotation,
                parts: self.parts_of(device, children, (name, breaks), new_id)?,
            });
        }
        Ok(parts)
    }
}

/// How far a rotation matrix may be off; GDTF files write six decimals.
const ROTATION_TOLERANCE: f64 = 1e-3;

/// The last column of the matrix is the offset in meters, the rest the rotation. `None` for a broken
/// matrix and for one that does more than move and turn.
fn pose_of(matrix: &Written<Matrix>) -> Option<(AxisLengths, AxisDegrees)> {
    let rows = matrix.as_ref().ok()?;
    let [first, second, third, _] = *rows;
    let turn = [first, second, third].map(|[x, y, z, _]| [x, y, z]);
    let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let unit_rows = turn
        .iter()
        .all(|row| (dot(*row, *row) - 1.0).abs() <= ROTATION_TOLERANCE);
    let right_angles = [(turn[0], turn[1]), (turn[0], turn[2]), (turn[1], turn[2])]
        .iter()
        .all(|(a, b)| dot(*a, *b).abs() <= ROTATION_TOLERANCE);
    let cross = [
        turn[0][1] * turn[1][2] - turn[0][2] * turn[1][1],
        turn[0][2] * turn[1][0] - turn[0][0] * turn[1][2],
        turn[0][0] * turn[1][1] - turn[0][1] * turn[1][0],
    ];
    let right_handed = dot(cross, turn[2]) > 0.0;
    if !(unit_rows && right_angles && right_handed) {
        return None;
    }
    let offset = AxisLengths::new(rows[0][3], rows[1][3], rows[2][3]);
    Some((offset, degrees_of(turn)))
}

/// In the order of [`AxisDegrees`]: X, then Y, then Z.
fn degrees_of(turn: [[f64; 3]; 3]) -> AxisDegrees {
    let sin_y = (-turn[2][0]).clamp(-1.0, 1.0);
    // Looking straight along X, the turns about X and Z are the same; it goes to X.
    let (x, z) = if sin_y.abs() > 1.0 - 1e-9 {
        ((-turn[1][2]).atan2(turn[1][1]), 0.0)
    } else {
        (turn[2][1].atan2(turn[2][2]), turn[1][0].atan2(turn[0][0]))
    };
    // Rounded, so files hold readable numbers.
    let read = |radians: f64| (radians.to_degrees() * 1e4).round() / 1e4 + 0.0;
    AxisDegrees::new(read(x), read(sin_y.asin()), read(z))
}

#[cfg(test)]
mod tests {
    use super::super::definition::matrix;
    use super::*;
    use crate::model::Rotation;

    fn pose(text: &str) -> Option<(AxisLengths, AxisDegrees)> {
        pose_of(&Ok(matrix(text).expect("matrix")))
    }

    #[test]
    fn a_matrix_gives_the_offset_of_its_last_column() {
        let (offset, rotation) = pose(
            "{1.000000,0.000000,0.000000,0.100000}{0.000000,1.000000,0.000000,-0.200000}{0.000000,0.000000,1.000000,-0.087000}{0,0,0,1}",
        )
        .expect("pose");
        assert_eq!(offset, AxisLengths::new(0.1, -0.2, -0.087));
        assert_eq!(rotation, AxisDegrees::ZERO);
    }

    #[test]
    fn the_degrees_of_a_matrix_turn_a_part_as_the_matrix_does() {
        for degrees in [
            AxisDegrees::new(90.0, 0.0, 0.0),
            AxisDegrees::new(0.0, 0.0, -90.0),
            AxisDegrees::new(30.0, -45.0, 120.0),
            AxisDegrees::new(20.0, 90.0, 0.0),
            AxisDegrees::new(-10.0, -90.0, 0.0),
        ] {
            let rotation = Rotation::from_degrees(degrees);
            let columns = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]
                .map(|axis| rotation.to_outer(axis));
            let text: String = (0..3)
                .map(|row| {
                    format!(
                        "{{{},{},{},0}}",
                        columns[0][row], columns[1][row], columns[2][row]
                    )
                })
                .chain(["{0,0,0,1}".to_owned()])
                .collect();
            let (_, read) = pose(&text).expect("pose");
            assert_eq!(read, degrees);
        }
    }

    #[test]
    fn a_matrix_that_scales_or_mirrors_gives_no_pose() {
        assert_eq!(pose("{2,0,0,0}{0,2,0,0}{0,0,2,0}{0,0,0,1}"), None);
        assert_eq!(pose("{1,0,0,0}{0,1,0,0}{0,0,-1,0}{0,0,0,1}"), None);
    }
}
