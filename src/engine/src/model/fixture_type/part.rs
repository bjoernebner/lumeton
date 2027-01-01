use super::{FixtureType, FixtureTypeError};
use crate::model::rotation::{AxisDegrees, Rotation};
use imbl::Vector;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use ts_rs::TS;
use uuid::Uuid;

/// Lengths in meters along the fixture's own axes: +X to the right, +Y upstage, +Z up while it
/// hangs unrotated.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub struct AxisLengths {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl AxisLengths {
    pub(crate) const ZERO: Self = Self::new(0.0, 0.0, 0.0);

    pub(crate) const fn new(x: f64, y: f64, z: f64) -> Self {
        Self { x, y, z }
    }

    fn is_offset(self) -> bool {
        [self.x, self.y, self.z]
            .iter()
            .all(|length| length.is_finite())
    }
}

/// A part of a fixture, e.g. a cell of an LED bar. `offset` runs from the center of the parent to
/// the center of the part, `rotation` is against the parent. A part has no size: the UI derives it
/// from the distance to its neighbours.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FixturePart {
    pub id: Uuid,
    pub name: String,
    pub offset: AxisLengths,
    pub rotation: AxisDegrees,
    #[ts(as = "Vec<FixturePart>")]
    pub parts: Vector<FixturePart>,
}

/// Where a part sits at rest, against the fixture's center and in its axes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct PartPose {
    pub offset: AxisLengths,
    pub rotation: Rotation,
}

impl PartPose {
    pub(crate) const CENTER: Self = Self {
        offset: AxisLengths::ZERO,
        rotation: Rotation::NONE,
    };

    /// The pose of a part that sits in a part of this pose.
    fn of_child(self, offset: AxisLengths, rotation: AxisDegrees) -> Self {
        let [x, y, z] = self.rotation.to_outer([offset.x, offset.y, offset.z]);
        Self {
            offset: AxisLengths::new(self.offset.x + x, self.offset.y + y, self.offset.z + z),
            rotation: self.rotation.with_inner(Rotation::from_degrees(rotation)),
        }
    }
}

pub(crate) fn find_part(parts: &Vector<FixturePart>, id: Uuid) -> Option<&FixturePart> {
    parts.iter().find_map(|part| {
        if part.id == id {
            Some(part)
        } else {
            find_part(&part.parts, id)
        }
    })
}

/// The list that holds the part with this id.
pub(super) fn siblings_of_mut(
    parts: &mut Vector<FixturePart>,
    id: Uuid,
) -> Option<&mut Vector<FixturePart>> {
    if parts.iter().any(|part| part.id == id) {
        return Some(parts);
    }
    parts
        .iter_mut()
        .find_map(|part| siblings_of_mut(&mut part.parts, id))
}

pub(super) fn remove_part_from(parts: &mut Vector<FixturePart>, id: Uuid) -> Option<FixturePart> {
    if let Some(index) = parts.iter().position(|part| part.id == id) {
        return Some(parts.remove(index));
    }
    parts
        .iter_mut()
        .find_map(|part| remove_part_from(&mut part.parts, id))
}

/// Parents come before their children.
pub(super) fn for_each_part<'a>(
    parts: impl IntoIterator<Item = &'a FixturePart>,
    visit: &mut impl FnMut(&'a FixturePart),
) {
    for part in parts {
        visit(part);
        for_each_part(&part.parts, visit);
    }
}

pub(super) fn for_each_part_mut<'a>(
    parts: impl IntoIterator<Item = &'a mut FixturePart>,
    visit: &mut impl FnMut(&mut FixturePart),
) {
    for part in parts {
        visit(part);
        for_each_part_mut(part.parts.iter_mut(), visit);
    }
}

pub(super) fn check_parts(
    parts: &Vector<FixturePart>,
    depth: usize,
    part_ids: &mut HashSet<Uuid>,
) -> Result<(), FixtureTypeError> {
    if depth > FixtureType::MAX_PART_DEPTH && !parts.is_empty() {
        return Err(FixtureTypeError::PartsTooDeep);
    }
    for part in parts {
        if !part_ids.insert(part.id) {
            return Err(FixtureTypeError::PartIdTaken(part.id));
        }
        if !part.offset.is_offset() {
            return Err(FixtureTypeError::PartOffset(part.id));
        }
        if !part.rotation.is_finite() {
            return Err(FixtureTypeError::PartRotation(part.id));
        }
        check_parts(&part.parts, depth + 1, part_ids)?;
    }
    Ok(())
}

pub(super) fn collect_poses(
    parts: &Vector<FixturePart>,
    parent: PartPose,
    poses: &mut HashMap<Option<Uuid>, PartPose>,
) {
    for part in parts {
        let pose = parent.of_child(part.offset, part.rotation);
        poses.insert(Some(part.id), pose);
        collect_poses(&part.parts, pose, poses);
    }
}
