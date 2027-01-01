//! What keeps an object from being removed. The remove edits refuse for the same reasons, so the UI
//! offers Delete exactly where it works.

use super::{ClipContent, Show};
use serde::Serialize;
use ts_rs::TS;
use uuid::Uuid;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct RemovalBlock {
    /// A program, stage, effect, fixture type, scene or zone. A fixture can always go.
    pub id: Uuid,
    pub reason: RemovalReason,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum RemovalReason {
    /// A show keeps at least one program.
    LastProgram,
    /// A show keeps at least one stage.
    LastStage,
    /// For effects and scenes.
    PlayedInClips {
        clip_ids: Vec<Uuid>,
    },
    UsedInFixtures {
        fixture_ids: Vec<Uuid>,
    },
    /// In group order.
    HeldByGroups {
        group_ids: Vec<Uuid>,
    },
}

impl Show {
    /// In show order.
    pub(crate) fn removal_blocks(&self) -> Vec<RemovalBlock> {
        let programs = self
            .programs()
            .iter()
            .map(|program| (program.id, self.program_removal_blocker()));
        let stages = self
            .stages()
            .iter()
            .map(|stage| (stage.id, self.stage_removal_blocker()));
        let effects = self
            .effects()
            .iter()
            .map(|effect| (effect.id, self.effect_removal_blocker(effect.id)));
        let fixture_types = self.all_fixture_types().map(|fixture_type| {
            (
                fixture_type.id,
                self.fixture_type_removal_blocker(fixture_type.id),
            )
        });
        let scenes = self
            .scene_groups()
            .iter()
            .flat_map(|group| group.scenes())
            .map(|scene| (scene.id, self.scene_removal_blocker(scene.id)));
        let zones = self
            .zones()
            .iter()
            .map(|zone| (zone.id, self.zone_removal_blocker(zone.id)));
        programs
            .chain(stages)
            .chain(effects)
            .chain(fixture_types)
            .chain(scenes)
            .chain(zones)
            .filter_map(|(id, blocker)| blocker.map(|reason| RemovalBlock { id, reason }))
            .collect()
    }

    pub(super) fn program_removal_blocker(&self) -> Option<RemovalReason> {
        (self.programs().len() <= 1).then_some(RemovalReason::LastProgram)
    }

    pub(super) fn stage_removal_blocker(&self) -> Option<RemovalReason> {
        (self.stages().len() <= 1).then_some(RemovalReason::LastStage)
    }

    pub(super) fn effect_removal_blocker(&self, effect_id: Uuid) -> Option<RemovalReason> {
        let clip_ids: Vec<Uuid> = self
            .clips()
            .filter(|clip| clip.effect_id() == Some(effect_id))
            .map(|clip| clip.id)
            .collect();
        (!clip_ids.is_empty()).then_some(RemovalReason::PlayedInClips { clip_ids })
    }

    pub(super) fn fixture_type_removal_blocker(&self, type_id: Uuid) -> Option<RemovalReason> {
        let fixture_ids: Vec<Uuid> = self
            .all_fixtures()
            .filter(|fixture| fixture.fixture_type_id == Some(type_id))
            .map(|fixture| fixture.id)
            .collect();
        (!fixture_ids.is_empty()).then_some(RemovalReason::UsedInFixtures { fixture_ids })
    }

    /// The clips that pick the scene, fixed or on a key of their curve.
    pub(super) fn clips_picking(&self, scene_id: Uuid) -> Vec<Uuid> {
        self.clips()
            .filter(|clip| match &clip.content {
                ClipContent::Scene(clip_scene) => clip_scene.scene_ids().contains(&scene_id),
                ClipContent::Effect(_) => false,
            })
            .map(|clip| clip.id)
            .collect()
    }

    fn scene_removal_blocker(&self, scene_id: Uuid) -> Option<RemovalReason> {
        let clip_ids = self.clips_picking(scene_id);
        (!clip_ids.is_empty()).then_some(RemovalReason::PlayedInClips { clip_ids })
    }

    pub(super) fn zone_removal_blocker(&self, zone_id: Uuid) -> Option<RemovalReason> {
        let group_ids: Vec<Uuid> = self
            .all_groups()
            .filter(|group| group.holds.holds_zone(zone_id))
            .map(|group| group.id)
            .collect();
        (!group_ids.is_empty()).then_some(RemovalReason::HeldByGroups { group_ids })
    }
}

#[cfg(test)]
mod tests {
    use super::{RemovalBlock, RemovalReason};
    use crate::model::show::test_shows::*;
    use uuid::Uuid;

    #[test]
    fn the_show_reports_each_object_that_stays_and_why() {
        let type_id = Uuid::from_u128(6);
        let capability_id = dim_of(type_id);
        let cap = Uuid::from_u128(8);
        let fixture_id = Uuid::from_u128(9);
        let group_id = Uuid::from_u128(3);
        let clip_id = Uuid::from_u128(5);
        let show = show()
            .with_type(STAGE, dimmer_type(type_id))
            .with_fixture(STAGE, fixture(fixture_id, type_id, cap, capability_id))
            .edited(ShowEdit::PutGroup(group(group_id)))
            .unwrap()
            .put_grid(group_id, vec![cap])
            .unwrap();
        // `holder` holds the zone `Floor`, nobody the zone `Free`.
        let (floor, free, holder) = (Uuid::from_u128(70), Uuid::from_u128(71), Uuid::from_u128(4));
        let show = show
            .edited(ShowEdit::PutZone(zone(floor)))
            .unwrap()
            .edited(ShowEdit::PutZone(zone(free)))
            .unwrap()
            .edited(ShowEdit::PutGroup(zone_group(holder, floor)))
            .unwrap();
        let track_id = track_of_group(&show, group_id).id;
        let show = show
            .edited(ShowEdit::PlaceClip {
                track_id,
                placed: arranged(clip_id, 0.0, 16.0),
            })
            .unwrap();
        let block = |id, reason| RemovalBlock { id, reason };
        assert_eq!(
            show.removal_blocks(),
            [
                block(PROGRAM, RemovalReason::LastProgram),
                block(STAGE, RemovalReason::LastStage),
                block(
                    EFFECT,
                    RemovalReason::PlayedInClips {
                        clip_ids: vec![clip_id],
                    },
                ),
                block(
                    type_id,
                    RemovalReason::UsedInFixtures {
                        fixture_ids: vec![fixture_id],
                    },
                ),
                block(
                    floor,
                    RemovalReason::HeldByGroups {
                        group_ids: vec![holder],
                    },
                ),
            ]
        );
    }
}
