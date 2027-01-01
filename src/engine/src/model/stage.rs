use super::fixture::{Fixture, copied_instances};
use super::fixture_type::FixtureType;
use super::group_assignment::{GroupAssignment, GroupGrid, ZoneGroupAssignment};
use super::zone::{StageBox, StagePoint, ZoneBox};
use crate::dmx::StageUniverses;
use crate::model::NewId;
use imbl::Vector;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use ts_rs::TS;
use uuid::Uuid;

/// The width, depth or height in meters.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(try_from = "f64", into = "f64")]
#[ts(as = "f64")]
pub struct StageSize {
    meters: f64,
}

impl StageSize {
    pub const WIDTH: Self = Self { meters: 6.0 };
    pub const DEPTH: Self = Self { meters: 4.0 };
    pub const HEIGHT: Self = Self { meters: 4.0 };

    pub const MIN_METERS: f64 = 1.0;

    pub fn new(meters: f64) -> Option<Self> {
        if meters.is_finite() && meters >= Self::MIN_METERS {
            Some(Self { meters })
        } else {
            None
        }
    }

    pub fn value(self) -> f64 {
        self.meters
    }
}

impl TryFrom<f64> for StageSize {
    type Error = &'static str;

    fn try_from(meters: f64) -> Result<Self, &'static str> {
        Self::new(meters).ok_or("stage size is below 1 meter")
    }
}

impl From<StageSize> for f64 {
    fn from(size: StageSize) -> Self {
        size.value()
    }
}

/// A venue with everything that hangs there. The show setup is how this show uses it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Stage {
    pub id: Uuid,
    pub name: String,
    pub width: StageSize,
    pub depth: StageSize,
    pub height: StageSize,
    pub universes: StageUniverses,
    /// Used by the fixtures of this stage only.
    #[ts(as = "Vec<FixtureType>")]
    pub fixture_types: Vector<FixtureType>,
    #[ts(as = "Vec<Fixture>")]
    pub fixtures: Vector<Fixture>,
    pub(crate) show_setup: ShowSetup,
}

/// What the show sets for a stage: where its zones lie and what each group holds there.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct ShowSetup {
    /// A zone without a box is the whole stage.
    #[ts(as = "Vec<ZoneBox>")]
    pub zone_boxes: Vector<ZoneBox>,
    /// Only for groups this stage sets something for.
    #[ts(as = "Vec<GroupAssignment>")]
    pub group_assignments: Vector<GroupAssignment>,
    /// Groups the user does not need on this stage. They give no warning while they are not set up.
    #[ts(as = "Vec<Uuid>")]
    pub groups_left_out: Vector<Uuid>,
}

impl ShowSetup {
    pub(crate) fn blank() -> Self {
        Self {
            zone_boxes: Vector::new(),
            group_assignments: Vector::new(),
            groups_left_out: Vector::new(),
        }
    }
}

impl Stage {
    pub(crate) fn fixture(&self, fixture_id: Uuid) -> Option<&Fixture> {
        self.fixtures
            .iter()
            .find(|fixture| fixture.id == fixture_id)
    }

    pub(crate) fn blank(id: Uuid) -> Self {
        Self {
            id,
            name: "Stage".into(),
            width: StageSize::WIDTH,
            depth: StageSize::DEPTH,
            height: StageSize::HEIGHT,
            universes: StageUniverses::first_only(),
            fixture_types: Vector::new(),
            fixtures: Vector::new(),
            show_setup: ShowSetup::blank(),
        }
    }

    /// A copy with new ids for its fixture types, fixtures and capabilities. The show setup comes
    /// along and points to the copies.
    pub(crate) fn copy(&self, id: Uuid, new_id: NewId) -> Self {
        let mut type_ids = HashMap::new();
        let fixture_types = self
            .fixture_types
            .iter()
            .map(|fixture_type| {
                let (copy, ids) = fixture_type.clone().copy_with_fresh_ids(new_id(), new_id);
                type_ids.extend(ids);
                copy
            })
            .collect();
        let copied_type_id = |id: Uuid| type_ids.get(&id).copied().unwrap_or(id);
        let mut copies = HashMap::new();
        let fixtures = self
            .fixtures
            .iter()
            .map(|fixture| Fixture {
                id: new_id(),
                fixture_type_id: fixture.fixture_type_id.map(copied_type_id),
                capability_instances: copied_instances(
                    &fixture.capability_instances,
                    copied_type_id,
                    &mut copies,
                    new_id,
                ),
                ..fixture.clone()
            })
            .collect();
        let group_assignments = self
            .show_setup
            .group_assignments
            .iter()
            .map(|assignment| assignment.with_copies(&copies))
            .collect();
        Self {
            id,
            fixture_types,
            fixtures,
            show_setup: ShowSetup {
                group_assignments,
                ..self.show_setup.clone()
            },
            ..self.clone()
        }
    }

    /// `None` for a fixture without a type, or if the stage lacks it.
    pub(crate) fn type_of(&self, fixture: &Fixture) -> Option<&FixtureType> {
        self.fixture_type(fixture.fixture_type_id?)
    }

    pub(crate) fn fixture_type(&self, type_id: Uuid) -> Option<&FixtureType> {
        self.fixture_types
            .iter()
            .find(|fixture_type| fixture_type.id == type_id)
    }

    /// x and y count from the stage center, z from the floor. The edges are included.
    pub(crate) fn holds(&self, fixture: &Fixture) -> bool {
        self.cuboid().holds(fixture.place())
    }

    /// The whole stage as a box, which is also the zone `All`.
    pub(crate) fn cuboid(&self) -> StageBox {
        let half_width = self.width.value() / 2.0;
        let half_depth = self.depth.value() / 2.0;
        StageBox {
            from: StagePoint::new(-half_width, -half_depth, 0.0),
            to: StagePoint::new(half_width, half_depth, self.height.value()),
        }
    }

    pub(crate) fn zone_box(&self, zone_id: Uuid) -> Option<StageBox> {
        self.show_setup
            .zone_boxes
            .iter()
            .find(|zone_box| zone_box.zone_id == zone_id)
            .map(ZoneBox::stage_box)
    }

    /// Replaces the box of its zone, or adds it at the end.
    pub(crate) fn put_zone_box(&mut self, zone_box: ZoneBox) {
        let boxes = &mut self.show_setup.zone_boxes;
        match boxes
            .iter()
            .position(|stored| stored.zone_id == zone_box.zone_id)
        {
            Some(index) => {
                boxes.set(index, zone_box);
            }
            None => boxes.push_back(zone_box),
        }
    }

    pub(crate) fn group_assignment(&self, group_id: Uuid) -> Option<&GroupAssignment> {
        self.show_setup
            .group_assignments
            .iter()
            .find(|assignment| assignment.group_id() == group_id)
    }

    /// `None` for an empty group and for one with a zone.
    pub(crate) fn group_grid(&self, group_id: Uuid) -> Option<&GroupGrid> {
        self.group_assignment(group_id)
            .and_then(GroupAssignment::grid)
    }

    /// `None` for a group with a grid, and when nothing is set.
    pub(crate) fn zone_group_assignment(&self, group_id: Uuid) -> Option<&ZoneGroupAssignment> {
        self.group_assignment(group_id)
            .and_then(GroupAssignment::zone)
    }

    pub(crate) fn group_grids_mut(&mut self) -> impl Iterator<Item = &mut GroupGrid> {
        self.show_setup
            .group_assignments
            .iter_mut()
            .filter_map(GroupAssignment::grid_mut)
    }

    /// A zone assignment that sets nothing else goes too.
    pub(crate) fn drop_group_invert(&mut self, group_id: Uuid) {
        for assignment in self.show_setup.group_assignments.iter_mut() {
            if assignment.group_id() == group_id {
                *assignment.invert_mut() = None;
            }
        }
        self.show_setup.group_assignments.retain(|assignment| {
            assignment
                .zone()
                .is_none_or(ZoneGroupAssignment::says_something)
        });
    }

    pub(crate) fn drop_group_assignment(&mut self, group_id: Uuid) {
        self.show_setup
            .group_assignments
            .retain(|assignment| assignment.group_id() != group_id);
    }

    /// For a removed group.
    pub(crate) fn drop_group(&mut self, group_id: Uuid) {
        self.drop_group_assignment(group_id);
        self.show_setup.groups_left_out.retain(|id| *id != group_id);
    }

    pub(crate) fn drop_zone_box(&mut self, zone_id: Uuid) {
        self.show_setup
            .zone_boxes
            .retain(|zone_box| zone_box.zone_id != zone_id);
    }

    /// Replaces the assignment of its group, or adds it at the end.
    pub(crate) fn put_group_assignment(&mut self, assignment: GroupAssignment) {
        let group_id = assignment.group_id();
        match self
            .show_setup
            .group_assignments
            .iter()
            .position(|stored| stored.group_id() == group_id)
        {
            Some(index) => {
                self.show_setup.group_assignments.set(index, assignment);
            }
            None => self.show_setup.group_assignments.push_back(assignment),
        }
    }

    /// Empties the cells of removed instances and forgets their exclusions. The grids keep their
    /// size, but one without any capability goes.
    pub(crate) fn without_instances(mut self, removed: &HashSet<Uuid>) -> Self {
        if removed.is_empty() {
            return self;
        }
        self.show_setup.group_assignments = self
            .show_setup
            .group_assignments
            .into_iter()
            .filter_map(|assignment| assignment.without_instances(removed))
            .collect();
        self
    }
}
