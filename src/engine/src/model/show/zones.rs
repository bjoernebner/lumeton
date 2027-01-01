//! Zones on a stage: where each capability sits, and which of them a zone group holds.

use super::Show;
use crate::model::fixture_type::{HeldBy, PartPose};
use crate::model::group::{Group, GroupHolds};
use crate::model::stage::Stage;
use crate::model::zone::{StageBox, StagePoint};
use serde::Serialize;
use std::collections::HashMap;
use ts_rs::TS;
use uuid::Uuid;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct CapabilityPlace {
    pub id: Uuid,
    pub kind: HeldBy,
    pub place: StagePoint,
}

/// Each capability sits at the place of its own part, so of a bar that reaches out of a zone only
/// the cells inside play in it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct StagePlaces<'a> {
    stage: &'a Stage,
    /// In the order of the fixtures and their instances.
    pub capabilities: Vec<CapabilityPlace>,
    /// The whole stage.
    pub all_box: StageBox,
}

impl StagePlaces<'_> {
    /// A zone without a box on this stage is the whole stage, like `All` (`None`).
    pub(crate) fn zone_box(&self, zone_id: Option<Uuid>) -> StageBox {
        zone_id
            .and_then(|zone_id| self.stage.zone_box(zone_id))
            .unwrap_or(self.all_box)
    }

    /// The box and the capabilities of the group's kind in it, including those the stage excludes.
    /// `None` for a group with a grid.
    pub(crate) fn in_zone_of(&self, group: &Group) -> Option<(StageBox, Vec<CapabilityPlace>)> {
        let GroupHolds::Zone { zone_id, .. } = group.holds else {
            return None;
        };
        let zone_box = self.zone_box(zone_id);
        let kind = group.group_type().holds_kind();
        let inside = self
            .capabilities
            .iter()
            .filter(|capability| capability.kind == kind && zone_box.holds(capability.place))
            .copied()
            .collect();
        Some((zone_box, inside))
    }

    /// From left to right.
    pub(crate) fn in_zone(&self, zone_id: Option<Uuid>) -> ZoneCapabilities {
        let zone_box = self.zone_box(zone_id);
        let mut inside: Vec<&CapabilityPlace> = self
            .capabilities
            .iter()
            .filter(|capability| zone_box.holds(capability.place))
            .collect();
        inside.sort_by(|a, b| a.place.x.total_cmp(&b.place.x));
        ZoneCapabilities {
            zone_id,
            instance_ids: inside.iter().map(|capability| capability.id).collect(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct GroupsOnStage {
    pub stage_id: Uuid,
    /// The whole stage.
    pub all_box: StageBox,
    /// The groups with an empty grid, in group order, including those the stage leaves out.
    pub not_set_up: Vec<Uuid>,
    /// In group order.
    pub zone_groups: Vec<ZoneGroupCapabilities>,
    /// The zone `All` first, then the zones in their order.
    pub zones: Vec<ZoneCapabilities>,
}

/// The capabilities of every kind in the box of a zone, from left to right as the audience sees
/// them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ZoneCapabilities {
    /// `None` for the zone `All`.
    pub zone_id: Option<Uuid>,
    pub instance_ids: Vec<Uuid>,
}

/// The capabilities of the group's kind in its zone, in stage order, including those the stage
/// excludes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ZoneGroupCapabilities {
    pub group_id: Uuid,
    pub instance_ids: Vec<Uuid>,
}

impl Stage {
    pub(crate) fn places(&self) -> StagePlaces<'_> {
        let mut poses: HashMap<Uuid, HashMap<Uuid, PartPose>> = HashMap::new();
        let mut capabilities = Vec::new();
        for fixture in &self.fixtures {
            let Some(fixture_type) = self.type_of(fixture) else {
                continue;
            };
            let poses = poses
                .entry(fixture_type.id)
                .or_insert_with(|| fixture_type.capability_poses());
            for instance in &fixture.capability_instances {
                let Some(capability) = fixture_type.capability(instance.capability_id) else {
                    continue;
                };
                let kind = capability.held_by();
                let pose = poses
                    .get(&instance.capability_id)
                    .copied()
                    .unwrap_or(PartPose::CENTER);
                capabilities.push(CapabilityPlace {
                    id: instance.id,
                    kind,
                    place: fixture.part_place(pose.offset),
                });
            }
        }
        StagePlaces {
            stage: self,
            capabilities,
            all_box: self.cuboid(),
        }
    }

    /// Whether the grid holds a capability. A zone group is always set up, because a zone without a
    /// box is the whole stage.
    fn is_set_up(&self, group: &Group) -> bool {
        match group.holds {
            GroupHolds::Grid {} => self.group_grid(group.id).is_some(),
            GroupHolds::Zone { .. } => true,
        }
    }
}

impl Show {
    /// In stage order.
    pub(crate) fn groups_on_stages(&self) -> Vec<GroupsOnStage> {
        self.stages
            .iter()
            .map(|stage| {
                let places = stage.places();
                let not_set_up = self
                    .all_groups()
                    .filter(|group| !stage.is_set_up(group))
                    .map(|group| group.id)
                    .collect();
                let zone_groups = self
                    .all_groups()
                    .filter_map(|group| {
                        let (_, inside) = places.in_zone_of(group)?;
                        Some(ZoneGroupCapabilities {
                            group_id: group.id,
                            instance_ids: inside.iter().map(|capability| capability.id).collect(),
                        })
                    })
                    .collect();
                let zones = std::iter::once(None)
                    .chain(self.zones.iter().map(|zone| Some(zone.id)))
                    .map(|zone_id| places.in_zone(zone_id))
                    .collect();
                GroupsOnStage {
                    stage_id: stage.id,
                    all_box: places.all_box,
                    not_set_up,
                    zone_groups,
                    zones,
                }
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::super::test_shows::*;
    use super::{GroupsOnStage, ZoneCapabilities, ZoneGroupCapabilities};

    #[test]
    fn a_new_show_has_three_groups_in_the_zone_all_and_no_zone_of_its_own() {
        let show = show();
        assert!(show.zones().is_empty());
        assert!(
            show.groups()
                .iter()
                .all(|group| group.holds == GroupHolds::ALL)
        );
        let stage = show.stage(STAGE).unwrap();
        assert!(stage.show_setup.group_assignments.is_empty());
        // No fixtures, and still no zone group warns.
        let all_dim_color_motion = show
            .groups()
            .iter()
            .map(|group| ZoneGroupCapabilities {
                group_id: group.id,
                instance_ids: vec![],
            })
            .collect();
        assert_eq!(
            on_stage(&show),
            GroupsOnStage {
                stage_id: STAGE,
                all_box: StageBox {
                    from: StagePoint::new(-3.0, -2.0, 0.0),
                    to: StagePoint::new(3.0, 2.0, 4.0),
                },
                not_set_up: vec![],
                zone_groups: all_dim_color_motion,
                zones: vec![ZoneCapabilities {
                    zone_id: None,
                    instance_ids: vec![],
                }],
            }
        );
    }

    #[test]
    fn the_box_of_the_zone_all_is_the_whole_stage_wherever_the_fixtures_hang() {
        let show = show_with_dimmers();
        let mut stage = show.stage(STAGE).unwrap().clone();
        stage.width = crate::model::stage::StageSize::new(10.0).unwrap();
        let wider = show.edited(ShowEdit::PutStage(stage)).unwrap();
        assert_eq!(
            on_stage(&wider).all_box,
            StageBox {
                from: StagePoint::new(-5.0, -2.0, 0.0),
                to: StagePoint::new(5.0, 2.0, 4.0),
            }
        );
    }

    #[test]
    fn a_zone_group_holds_what_lies_in_the_box_of_its_zone_faces_included() {
        let group_id = FLOOR_DIM;
        let ids_of = |numbers: &[u128]| {
            Some(
                numbers
                    .iter()
                    .map(|id| Uuid::from_u128(*id))
                    .collect::<Vec<_>>(),
            )
        };
        let show = show_with_dimmers();
        let held = |show: &Show| -> Option<Vec<Uuid>> {
            on_stage(show)
                .zone_groups
                .into_iter()
                .find(|group| group.group_id == group_id)
                .map(|group| group.instance_ids)
        };
        assert_eq!(
            held(&show),
            ids_of(&[101, 102, 103]),
            "a zone without a box is the whole stage here"
        );
        let ids = |numbers: &[u128]| {
            Some(
                numbers
                    .iter()
                    .map(|id| Uuid::from_u128(*id))
                    .collect::<Vec<_>>(),
            )
        };
        let drawn = show
            .clone()
            .on_stage(|stage| stage.put_zone_box(floor_box(-2.0, 1.0)))
            .unwrap();
        assert_eq!(held(&drawn), ids(&[101, 102]));
        // The list still names an excluded capability.
        let excluded = drawn
            .on_stage(|stage| {
                stage.put_group_assignment(GroupAssignment::Zone(ZoneGroupAssignment {
                    group_id,
                    excluded: Vector::unit(Uuid::from_u128(101)),
                    invert: None,
                }));
            })
            .unwrap();
        assert_eq!(held(&excluded), ids(&[101, 102]));
        let empty = show
            .on_stage(|stage| stage.put_zone_box(floor_box(5.0, 6.0)))
            .unwrap();
        assert_eq!(held(&empty), ids(&[]));
        let all_dim = all_group(&empty, GroupType::Dim).id;
        assert_eq!(
            on_stage(&empty).zone_groups[0],
            ZoneGroupCapabilities {
                group_id: all_dim,
                instance_ids: ids(&[101, 102, 103]).unwrap(),
            }
        );
    }

    #[test]
    fn a_group_is_not_set_up_while_its_grid_is_empty_and_a_zone_group_always_is() {
        let grid_group = Uuid::from_u128(3);
        let floor_group = FLOOR_DIM;
        let show = show_with_dimmers()
            .edited(ShowEdit::PutGroup(group(grid_group)))
            .unwrap();
        assert_eq!(on_stage(&show).not_set_up, [grid_group]);
        let left_out = show
            .clone()
            .on_stage(|stage| stage.show_setup.groups_left_out.push_back(grid_group))
            .unwrap();
        assert_eq!(on_stage(&left_out).not_set_up, [grid_group]);
        assert!(
            left_out
                .stage(STAGE)
                .unwrap()
                .show_setup
                .groups_left_out
                .contains(&grid_group)
        );
        // A box without a light counts as set up.
        let set_up = show
            .on_stage(|stage| stage.put_zone_box(floor_box(8.0, 9.0)))
            .unwrap()
            .put_grid(grid_group, vec![Uuid::from_u128(101)])
            .unwrap();
        assert!(
            on_stage(&set_up)
                .zone_groups
                .iter()
                .any(|zone| zone.group_id == floor_group)
        );
        assert!(on_stage(&set_up).not_set_up.is_empty());
    }

    #[test]
    fn a_zone_lists_every_capability_in_its_box_from_left_to_right() {
        let show = show_with_dimmers()
            .with_fixture(STAGE, dimmer_at(4, 104, -1.0))
            .on_stage(|stage| stage.put_zone_box(floor_box(-1.5, 3.0)))
            .unwrap();
        let ids = |numbers: &[u128]| numbers.iter().map(|id| Uuid::from_u128(*id)).collect();
        assert_eq!(
            on_stage(&show).zones,
            [
                ZoneCapabilities {
                    zone_id: None,
                    instance_ids: ids(&[101, 104, 102, 103]),
                },
                ZoneCapabilities {
                    zone_id: Some(FLOOR),
                    instance_ids: ids(&[104, 102, 103]),
                },
            ]
        );
    }
}
