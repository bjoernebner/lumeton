use super::super::{ObjectKind, Show, ShowError, find, remove, upsert};
use super::new_id_free;
use crate::model::NewId;
use crate::model::fixture::Fixture;
use crate::model::fixture_type::FixtureType;
use crate::model::group::GroupHolds;
use crate::model::stage::Stage;
use crate::model::zone::{StageBox, StagePoint, Zone, ZoneBox};
use serde::Deserialize;
use ts_rs::TS;
use uuid::Uuid;

/// One thing a zone box goes around. A pixel is given as its capabilities.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub(crate) enum ZoneBoxItem {
    /// With all its parts. Its own place counts too, so a fixture without capabilities works.
    Fixture { fixture_id: Uuid },
    /// At the place of its part.
    Capability { instance_id: Uuid },
}

impl Show {
    pub(super) fn put_zone(mut self, zone: Zone) -> Result<Self, ShowError> {
        upsert(&mut self.zones, zone);
        Ok(self)
    }

    /// A new zone with a box around these items. Without any it gets no box and is the whole stage.
    /// The zone that `group_id` held before stays in the show.
    pub(super) fn add_zone(
        mut self,
        zone: Zone,
        group_id: Option<Uuid>,
        stage_id: Uuid,
        around: &[ZoneBoxItem],
        new_id: NewId,
    ) -> Result<Self, ShowError> {
        let zone_id = zone.id;
        new_id_free(self.zone(zone_id).is_ok(), ObjectKind::Zone, zone_id)?;
        let around = if around.is_empty() {
            self.stage(stage_id)?;
            None
        } else {
            Some(self.box_around(stage_id, around)?)
        };
        self.zones.push_back(zone);
        if let Some(around) = around {
            self.stage_mut(stage_id)?.put_zone_box(ZoneBox {
                zone_id,
                from: around.from,
                to: around.to,
            });
        }
        let Some(group_id) = group_id else {
            return Ok(self);
        };
        let mut group = self.group(group_id)?.clone();
        let GroupHolds::Zone { zone_id: held, .. } = &mut group.holds else {
            return Err(ShowError::NewZoneForGridGroup { group_id });
        };
        *held = Some(zone_id);
        self.put_group(group, new_id)
    }

    /// A zone without a box here already is the whole stage, so nothing changes.
    pub(super) fn grow_zone(
        mut self,
        zone_id: Uuid,
        stage_id: Uuid,
        around: &[ZoneBoxItem],
    ) -> Result<Self, ShowError> {
        self.zone(zone_id)?;
        let around = self.box_around(stage_id, around)?;
        let stage = self.stage_mut(stage_id)?;
        let drawn = stage.zone_box(zone_id);
        let before = drawn.unwrap_or_else(|| stage.cuboid());
        let grown =
            StageBox::around([before.from, before.to, around.from, around.to]).unwrap_or(around);
        // Items inside the box change nothing.
        if grown == before {
            return Ok(self);
        }
        stage.put_zone_box(ZoneBox {
            zone_id,
            from: grown.from,
            to: grown.to,
        });
        Ok(self)
    }

    /// Refused while a group holds the zone.
    pub(super) fn remove_zone(mut self, zone_id: Uuid) -> Result<Self, ShowError> {
        let held = self.zone_removal_blocker(zone_id).is_some();
        remove(&mut self.zones, zone_id, held)?;
        for stage in self.stages.iter_mut() {
            stage.drop_zone_box(zone_id);
        }
        Ok(self)
    }

    fn box_around(&self, stage_id: Uuid, items: &[ZoneBoxItem]) -> Result<StageBox, ShowError> {
        let stage = self.stage(stage_id)?;
        let capabilities = stage.places().capabilities;
        let mut points = Vec::new();
        for item in items {
            match *item {
                ZoneBoxItem::Fixture { fixture_id } => {
                    points.extend(places_in(stage, find(&stage.fixtures, fixture_id)?));
                }
                ZoneBoxItem::Capability { instance_id } => {
                    let held = capabilities.iter().find(|held| held.id == instance_id);
                    let held = held.ok_or(ShowError::NotFound {
                        kind: ObjectKind::Capability,
                        id: instance_id,
                    })?;
                    points.push(held.place);
                }
            }
        }
        StageBox::around(points).ok_or(ShowError::NoFixtures)
    }

    /// The smallest box that holds these fixtures and their parts.
    pub(super) fn box_around_fixtures(
        &self,
        stage_id: Uuid,
        fixture_ids: &[Uuid],
    ) -> Result<StageBox, ShowError> {
        let stage = self.stage(stage_id)?;
        super::stage::check_fixture_ids(fixture_ids)?;
        let mut points = Vec::new();
        for fixture_id in fixture_ids {
            points.extend(places_in(stage, find(&stage.fixtures, *fixture_id)?));
        }
        StageBox::around(points).ok_or(ShowError::NoFixtures)
    }
}

/// Its own place and those of its parts with a capability.
fn places_in(stage: &Stage, fixture: &Fixture) -> Vec<StagePoint> {
    let poses = stage
        .type_of(fixture)
        .map(FixtureType::capability_poses)
        .unwrap_or_default();
    let parts = poses.values().map(|pose| fixture.part_place(pose.offset));
    std::iter::once(fixture.place()).chain(parts).collect()
}

#[cfg(test)]
mod tests {
    use super::super::super::test_shows::*;
    use crate::model::fixture_type::{AxisLengths, FixturePart};
    use crate::model::rotation::AxisDegrees;

    fn whole_fixture(fixture_id: u128) -> ZoneBoxItem {
        ZoneBoxItem::Fixture {
            fixture_id: Uuid::from_u128(fixture_id),
        }
    }

    #[test]
    fn a_new_zone_gets_its_box_around_the_chosen_fixtures_or_none_for_the_whole_stage() {
        let show = show_with_dimmers();
        let lone = Uuid::from_u128(71);
        let around = show
            .clone()
            .edited(ShowEdit::AddZone {
                zone: zone(lone),
                group_id: None,
                stage_id: STAGE,
                around: vec![whole_fixture(3), whole_fixture(2)],
            })
            .unwrap();
        assert_eq!(
            around.stage(STAGE).unwrap().zone_box(lone),
            Some(StageBox {
                from: StagePoint::new(0.0, 0.0, 0.0),
                to: StagePoint::new(3.0, 0.0, 0.0),
            })
        );
        let whole = show
            .clone()
            .edited(ShowEdit::AddZone {
                zone: zone(lone),
                group_id: None,
                stage_id: STAGE,
                around: vec![],
            })
            .unwrap();
        let stage = whole.stage(STAGE).unwrap();
        assert_eq!(stage.zone_box(lone), None);
        assert_eq!(stage.places().zone_box(Some(lone)), stage.cuboid());
        assert!(matches!(
            show.edited(ShowEdit::AddZone {
                zone: zone(lone),
                group_id: None,
                stage_id: STAGE,
                around: vec![whole_fixture(99)]
            }),
            Err(ShowError::NotFound {
                kind: ObjectKind::Fixture,
                ..
            })
        ));
    }

    #[test]
    fn a_zone_box_grows_around_fixtures_dropped_on_it() {
        let show = show_with_dimmers();
        let first = show
            .clone()
            .edited(ShowEdit::GrowZone {
                zone_id: FLOOR,
                stage_id: STAGE,
                around: vec![whole_fixture(1)],
            })
            .unwrap();
        assert_eq!(first, show);
        assert_eq!(first.stage(STAGE).unwrap().zone_box(FLOOR), None);
        let drawn = show
            .clone()
            .on_stage(|stage| stage.put_zone_box(floor_box(-2.0, 1.0)))
            .unwrap();
        assert_eq!(
            drawn
                .clone()
                .edited(ShowEdit::GrowZone {
                    zone_id: FLOOR,
                    stage_id: STAGE,
                    around: vec![whole_fixture(1)]
                })
                .unwrap(),
            drawn
        );
        let grown = show
            .clone()
            .on_stage(|stage| stage.put_zone_box(floor_box(0.0, 1.0)))
            .unwrap()
            .edited(ShowEdit::GrowZone {
                zone_id: FLOOR,
                stage_id: STAGE,
                around: vec![whole_fixture(3)],
            })
            .unwrap();
        assert_eq!(
            grown.stage(STAGE).unwrap().zone_box(FLOOR),
            Some(StageBox {
                from: StagePoint::new(0.0, -1.0, 0.0),
                to: StagePoint::new(3.0, 1.0, 0.0),
            })
        );
        assert_eq!(
            show.edited(ShowEdit::GrowZone {
                zone_id: FLOOR,
                stage_id: STAGE,
                around: vec![]
            }),
            Err(ShowError::NoFixtures)
        );
    }

    #[test]
    fn a_zone_box_goes_around_one_pixel_alone_and_around_a_whole_bar_with_its_own_place() {
        let bar_id = 7;
        let cells = [Uuid::from_u128(21), Uuid::from_u128(22)];
        let mut bar = test_types::blank_type(Uuid::from_u128(20), "Bar");
        for (cell, x) in cells.into_iter().zip([0.5, 1.0]) {
            bar.parts.push_back(FixturePart {
                id: cell,
                name: "Cell".into(),
                offset: AxisLengths::new(x, 0.0, 0.0),
                rotation: AxisDegrees::new(0.0, 0.0, 0.0),
                parts: Vector::new(),
            });
            test_types::add_mixer_in(&mut bar, Some(cell), &[MixerColor::Red]);
        }
        let first_color = Uuid::from_u128(200);
        let hung = Fixture {
            capability_instances: instances_of(&bar, first_color, color_of(cells[0])),
            ..fixture(
                Uuid::from_u128(bar_id),
                bar.id,
                first_color,
                color_of(cells[0]),
            )
        };
        let show = show().with_type(STAGE, bar).with_fixture(STAGE, hung);
        let pixel = ZoneBoxItem::Capability {
            instance_id: first_color,
        };
        let box_of = |around: Vec<ZoneBoxItem>| {
            let zone = zone(FLOOR);
            let added = show.clone().edited(ShowEdit::AddZone {
                zone,
                group_id: None,
                stage_id: STAGE,
                around,
            });
            let drawn = added?.stage(STAGE)?.zone_box(FLOOR);
            Ok(drawn.map(|drawn| (drawn.from.x, drawn.to.x)))
        };
        assert_eq!(box_of(vec![pixel]), Ok(Some((0.5, 0.5))));
        assert_eq!(box_of(vec![whole_fixture(bar_id)]), Ok(Some((0.0, 1.0))));
        let unknown = Uuid::from_u128(99);
        assert_eq!(
            box_of(vec![ZoneBoxItem::Capability {
                instance_id: unknown
            }]),
            Err(ShowError::NotFound {
                kind: ObjectKind::Capability,
                id: unknown,
            })
        );
    }

    #[test]
    fn a_zone_is_renamed_by_a_put() {
        let show = show_with_dimmers();
        let renamed = show
            .clone()
            .edited(ShowEdit::PutZone(Zone {
                id: FLOOR,
                name: "Dance floor".into(),
            }))
            .unwrap();
        assert_eq!(renamed.zones().len(), 1);
        assert_eq!(renamed.zone(FLOOR).unwrap().name, "Dance floor");
        // The id tells them apart.
        let twin = renamed
            .edited(ShowEdit::PutGroup(group_of_all(Uuid::from_u128(3))))
            .unwrap()
            .edited(ShowEdit::AddZone {
                zone: Zone {
                    id: Uuid::from_u128(71),
                    name: "Dance floor".into(),
                },
                group_id: Some(Uuid::from_u128(3)),
                stage_id: STAGE,
                around: vec![],
            })
            .unwrap();
        assert_eq!(twin.zones().len(), 2);
        assert_eq!(
            show.edited(ShowEdit::PutZone(Zone {
                id: FLOOR,
                name: " ".into()
            })),
            Err(ShowError::EmptyName {
                kind: ObjectKind::Zone,
                id: FLOOR
            })
        );
    }

    #[test]
    fn a_zone_stays_until_it_is_removed_and_goes_with_its_boxes_only_while_no_group_holds_it() {
        let second = Uuid::from_u128(3);
        let show = show_with_dimmers()
            .on_stage(|stage| stage.put_zone_box(floor_box(0.0, 1.0)))
            .unwrap()
            .edited(ShowEdit::PutGroup(zone_group(second, FLOOR)))
            .unwrap();
        let stays = |show: &Show| {
            show.zone(FLOOR).is_ok() && show.stage(STAGE).unwrap().zone_box(FLOOR).is_some()
        };
        // A zone that no group holds stays with its box.
        let one_left = show
            .clone()
            .edited(ShowEdit::RemoveGroup { id: second })
            .unwrap();
        let free = [
            one_left
                .clone()
                .edited(ShowEdit::RemoveGroup { id: FLOOR_DIM })
                .unwrap(),
            one_left
                .clone()
                .edited(ShowEdit::PutGroup(group_of_all(FLOOR_DIM)))
                .unwrap(),
            one_left
                .clone()
                .edited(ShowEdit::PutGroup(group(FLOOR_DIM)))
                .unwrap(),
            one_left
                .clone()
                .edited(ShowEdit::AddZone {
                    zone: zone(Uuid::from_u128(71)),
                    group_id: Some(FLOOR_DIM),
                    stage_id: STAGE,
                    around: vec![],
                })
                .unwrap(),
        ];
        assert!(free.iter().all(stays));
        let in_use = Err(ShowError::InUse {
            kind: ObjectKind::Zone,
            id: FLOOR,
        });
        assert_eq!(show.edited(ShowEdit::RemoveZone { id: FLOOR }), in_use);
        assert_eq!(one_left.edited(ShowEdit::RemoveZone { id: FLOOR }), in_use);
        for show in free {
            let removed = show.edited(ShowEdit::RemoveZone { id: FLOOR }).unwrap();
            assert!(removed.zone(FLOOR).is_err());
            assert!(removed.stage(STAGE).unwrap().zone_box(FLOOR).is_none());
        }
    }

    #[test]
    fn a_new_zone_comes_by_a_put_or_by_an_add_with_the_group_that_holds_it_from_now_on() {
        let show = show_with_dimmers();
        let lone = Uuid::from_u128(71);
        let added = show.clone().edited(ShowEdit::PutZone(zone(lone))).unwrap();
        let ids: Vec<Uuid> = added.zones().iter().map(|zone| zone.id).collect();
        assert_eq!(ids, [FLOOR, lone]);
        assert_eq!(
            show.clone().edited(ShowEdit::AddZone {
                zone: zone(FLOOR),
                group_id: Some(FLOOR_DIM),
                stage_id: STAGE,
                around: vec![]
            }),
            Err(ShowError::IdTaken {
                kind: ObjectKind::Zone,
                id: FLOOR,
            })
        );
        let with_group = show.clone().edited(ShowEdit::AddZone {
            zone: zone(lone),
            group_id: Some(FLOOR_DIM),
            stage_id: STAGE,
            around: vec![],
        });
        let holds = with_group.unwrap().group(FLOOR_DIM).unwrap().holds;
        assert!(holds.holds_zone(lone));
        let grid_group = Uuid::from_u128(3);
        assert_eq!(
            show.edited(ShowEdit::PutGroup(group(grid_group)))
                .unwrap()
                .edited(ShowEdit::AddZone {
                    zone: zone(lone),
                    group_id: Some(grid_group),
                    stage_id: STAGE,
                    around: vec![]
                }),
            Err(ShowError::NewZoneForGridGroup {
                group_id: grid_group
            })
        );
    }
}
