//! Every edit of a show (`ShowEdit`), one file per kind of object. The engine works out the
//! consequences, so every client gets the same show.

use super::{ObjectKind, Show, ShowError};
use crate::model::NewId;
use crate::model::clip::ArrangedClip;
use crate::model::effect::{Effect, EffectEdit};
use crate::model::fixture::Fixture;
use crate::model::fixture_type::{FixtureType, FixtureTypeEdit};
use crate::model::group::Group;
use crate::model::program::Program;
use crate::model::stage::Stage;
use crate::model::zone::Zone;
use serde::Deserialize;
use ts_rs::TS;
use uuid::Uuid;

mod clip;
pub(crate) use clip::AddedClip;
mod effect;
mod group;
mod program;
mod stage;
pub(crate) use stage::FixtureCopy;
mod zone;
pub(crate) use zone::ZoneBoxItem;

/// One change of the show: a whole object, or an edit whose consequences the engine works out. `op`
/// names it on the wire, `body` carries its fields.
#[derive(Clone, Debug, PartialEq, Deserialize, TS)]
#[serde(
    tag = "op",
    content = "body",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub(crate) enum ShowEdit {
    #[serde(rename = "effect.put")]
    PutEffect(Effect),
    /// Must not take an id the show already has.
    #[serde(skip)]
    #[ts(skip)]
    AddEffect(Effect),
    #[serde(rename = "effect.edit")]
    EditEffect { effect_id: Uuid, edit: EffectEdit },
    #[serde(rename = "effect.remove")]
    RemoveEffect { id: Uuid },
    #[serde(rename = "program.put")]
    PutProgram(Program),
    /// A new clip with start values. In the arrangement it only takes free beats, so it never cuts
    /// a neighbour. A Scene group without scenes gets a first one.
    #[serde(rename = "clip.add")]
    AddClip { track_id: Uuid, clip: AddedClip },
    /// Adds a scene to the group of the clip and lets the clip hold it.
    #[serde(rename = "clip.addScene")]
    AddSceneForClip {
        track_id: Uuid,
        clip_id: Uuid,
        scene_id: Uuid,
    },
    /// The content gets its start values; name, place, length, fades, blend and blend mode stay.
    #[serde(rename = "clip.setContent")]
    SetClipContent {
        track_id: Uuid,
        clip_id: Uuid,
        content: NewClipContent,
    },
    /// Cuts away the clips beneath it.
    #[serde(rename = "clip.place")]
    PlaceClip {
        track_id: Uuid,
        placed: ArrangedClip,
    },
    #[serde(rename = "program.move")]
    MoveProgram { id: Uuid, index: usize },
    #[serde(rename = "program.remove")]
    RemoveProgram { id: Uuid },
    /// The fixtures of the type follow it.
    #[serde(rename = "fixtureType.put")]
    PutFixtureType {
        stage_id: Uuid,
        fixture_type: FixtureType,
    },
    /// Must not take an id the show already has.
    #[serde(skip)]
    #[ts(skip)]
    AddFixtureType {
        stage_id: Uuid,
        fixture_type: FixtureType,
    },
    #[serde(rename = "fixtureType.edit")]
    EditFixtureType {
        fixture_type_id: Uuid,
        edit: FixtureTypeEdit,
    },
    /// A copy right after the original, with the same name.
    #[serde(rename = "fixtureType.duplicate")]
    DuplicateFixtureType { id: Uuid, copy_id: Uuid },
    #[serde(rename = "fixtureType.remove")]
    RemoveFixtureType { id: Uuid },
    #[serde(rename = "stage.put")]
    PutStage(Stage),
    /// A copy right after the original, with the same name.
    #[serde(rename = "stage.duplicate")]
    DuplicateStage { id: Uuid, copy_id: Uuid },
    #[serde(rename = "stage.remove")]
    RemoveStage { id: Uuid },
    #[serde(rename = "stage.add")]
    AddStage(Stage),
    /// `fixture_type` comes along when it is from the library.
    #[serde(skip)]
    #[ts(skip)]
    PatchFixture {
        stage_id: Uuid,
        imported_type: Option<FixtureType>,
        fixture: Fixture,
    },
    #[serde(rename = "fixture.setType")]
    SetFixtureType {
        fixture_id: Uuid,
        fixture_type_id: Uuid,
    },
    /// Copies fixtures of one stage, all beside the originals, each on the next free address.
    #[serde(rename = "fixture.duplicate")]
    DuplicateFixtures { copies: Vec<FixtureCopy> },
    #[serde(rename = "fixture.remove")]
    RemoveFixtures { ids: Vec<Uuid> },
    /// A new group comes last in its list. The clips follow when it switches between grid and zone.
    #[serde(rename = "group.put")]
    PutGroup(Group),
    /// A new group with its first clip in program `program_id`.
    #[serde(rename = "group.addWithClip")]
    AddGroupWithClip {
        group: Group,
        program_id: Uuid,
        clip: AddedClip,
    },
    /// `index` counts within the group's list. Its track moves with it in every program.
    #[serde(rename = "group.move")]
    MoveGroup { id: Uuid, index: usize },
    /// Fills the empty cells from `cell` on.
    #[serde(rename = "group.place")]
    PlaceInGroup {
        stage_id: Uuid,
        group_id: Uuid,
        cell: usize,
        instance_ids: Vec<Uuid>,
    },
    /// Every cell keeps its column and row.
    #[serde(rename = "group.resize")]
    ResizeGroup {
        stage_id: Uuid,
        group_id: Uuid,
        columns: u32,
        rows: u32,
    },
    /// Its tracks and clips go too.
    #[serde(rename = "group.remove")]
    RemoveGroup { id: Uuid },
    /// A new zone, or a new name for one.
    #[serde(rename = "zone.put")]
    PutZone(Zone),
    /// A new zone with a box around these items, or the whole stage without any. With a group, that
    /// group holds it from now on.
    #[serde(rename = "zone.add")]
    AddZone {
        zone: Zone,
        group_id: Option<Uuid>,
        stage_id: Uuid,
        around: Vec<ZoneBoxItem>,
    },
    /// Grows the box to hold these items too.
    #[serde(rename = "zone.grow")]
    GrowZone {
        zone_id: Uuid,
        stage_id: Uuid,
        around: Vec<ZoneBoxItem>,
    },
    /// Refused while a group holds the zone.
    #[serde(rename = "zone.remove")]
    RemoveZone { id: Uuid },
}

impl ShowEdit {
    /// Whether a drag may send this edit.
    pub(crate) fn fits_a_gesture(&self) -> bool {
        matches!(
            self,
            ShowEdit::PutEffect(_)
                | ShowEdit::EditEffect { .. }
                | ShowEdit::PutProgram(_)
                | ShowEdit::PlaceClip { .. }
                | ShowEdit::PutStage(_)
                | ShowEdit::PutGroup(_)
        )
    }

    /// The path of a file on this computer that the edit names. No wildcard, so a new edit with a
    /// path has to say so here.
    pub(crate) fn named_path(&self) -> Option<&str> {
        match self {
            ShowEdit::PutProgram(program) => program.audio_path.as_deref(),
            ShowEdit::PutEffect(_)
            | ShowEdit::AddEffect(_)
            | ShowEdit::EditEffect { .. }
            | ShowEdit::RemoveEffect { .. }
            | ShowEdit::AddClip { .. }
            | ShowEdit::AddSceneForClip { .. }
            | ShowEdit::SetClipContent { .. }
            | ShowEdit::PlaceClip { .. }
            | ShowEdit::MoveProgram { .. }
            | ShowEdit::RemoveProgram { .. }
            | ShowEdit::PutFixtureType { .. }
            | ShowEdit::AddFixtureType { .. }
            | ShowEdit::EditFixtureType { .. }
            | ShowEdit::DuplicateFixtureType { .. }
            | ShowEdit::RemoveFixtureType { .. }
            | ShowEdit::PutStage(_)
            | ShowEdit::DuplicateStage { .. }
            | ShowEdit::RemoveStage { .. }
            | ShowEdit::AddStage(_)
            | ShowEdit::PatchFixture { .. }
            | ShowEdit::SetFixtureType { .. }
            | ShowEdit::DuplicateFixtures { .. }
            | ShowEdit::RemoveFixtures { .. }
            | ShowEdit::PutGroup(_)
            | ShowEdit::AddGroupWithClip { .. }
            | ShowEdit::MoveGroup { .. }
            | ShowEdit::PlaceInGroup { .. }
            | ShowEdit::ResizeGroup { .. }
            | ShowEdit::RemoveGroup { .. }
            | ShowEdit::PutZone(_)
            | ShowEdit::AddZone { .. }
            | ShowEdit::GrowZone { .. }
            | ShowEdit::RemoveZone { .. } => None,
        }
    }
}

/// Unlike a put, which replaces what has the id.
fn new_id_free(taken: bool, kind: ObjectKind, id: Uuid) -> Result<(), ShowError> {
    if taken {
        Err(ShowError::IdTaken { kind, id })
    } else {
        Ok(())
    }
}

/// `{"effect": id}`, or on the track of a Scene group `{"scene": {}}`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) enum NewClipContent {
    Effect(Uuid),
    Scene {},
}

/// A beat in the arrangement, or a perform row counted from the top.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub(crate) enum ClipPlace {
    Start(f64),
    Row(usize),
}

impl Show {
    /// The show with `edit` applied. The edits only build; the result is checked here and nowhere
    /// else. New ids come from `new_id`.
    pub(crate) fn apply(self, edit: ShowEdit, new_id: NewId) -> Result<Self, ShowError> {
        let show = match edit {
            ShowEdit::PutEffect(effect) => self.put_effect(effect),
            ShowEdit::AddEffect(effect) => {
                new_id_free(
                    self.effect(effect.id).is_ok(),
                    ObjectKind::Effect,
                    effect.id,
                )?;
                self.put_effect(effect)
            }
            ShowEdit::EditEffect { effect_id, edit } => self.edit_effect(effect_id, edit),
            ShowEdit::RemoveEffect { id } => self.remove_effect(id),
            ShowEdit::PutProgram(program) => self.put_program(program),
            ShowEdit::AddClip { track_id, clip } => self.add_clip(track_id, clip, new_id),
            ShowEdit::AddSceneForClip {
                track_id,
                clip_id,
                scene_id,
            } => self.add_scene_for_clip(track_id, clip_id, scene_id, new_id),
            ShowEdit::SetClipContent {
                track_id,
                clip_id,
                content,
            } => self.set_clip_content(track_id, clip_id, content),
            ShowEdit::PlaceClip { track_id, placed } => self.place_clip(track_id, placed, new_id),
            ShowEdit::MoveProgram { id, index } => self.move_program(id, index),
            ShowEdit::RemoveProgram { id } => self.remove_program(id),
            ShowEdit::PutFixtureType {
                stage_id,
                fixture_type,
            } => self.put_fixture_type(stage_id, fixture_type, new_id),
            ShowEdit::AddFixtureType {
                stage_id,
                fixture_type,
            } => {
                let taken = self.fixture_type(fixture_type.id).is_ok();
                new_id_free(taken, ObjectKind::FixtureType, fixture_type.id)?;
                self.put_fixture_type(stage_id, fixture_type, new_id)
            }
            ShowEdit::EditFixtureType {
                fixture_type_id,
                edit,
            } => self.edit_fixture_type(fixture_type_id, edit, new_id),
            ShowEdit::DuplicateFixtureType { id, copy_id } => {
                self.duplicate_fixture_type(id, copy_id, new_id)
            }
            ShowEdit::RemoveFixtureType { id } => self.remove_fixture_type(id),
            ShowEdit::PutStage(stage) => self.put_stage(stage, new_id),
            ShowEdit::DuplicateStage { id, copy_id } => self.duplicate_stage(id, copy_id, new_id),
            ShowEdit::RemoveStage { id } => self.remove_stage(id),
            ShowEdit::AddStage(stage) => self.add_stage(stage, new_id),
            ShowEdit::PatchFixture {
                stage_id,
                imported_type,
                fixture,
            } => self.patch_fixture(stage_id, imported_type, fixture, new_id),
            ShowEdit::SetFixtureType {
                fixture_id,
                fixture_type_id,
            } => self.set_fixture_type(fixture_id, fixture_type_id, new_id),
            ShowEdit::DuplicateFixtures { copies } => self.duplicate_fixtures(&copies, new_id),
            ShowEdit::RemoveFixtures { ids } => self.remove_fixtures(&ids),
            ShowEdit::PutGroup(group) => self.put_group(group, new_id),
            ShowEdit::AddGroupWithClip {
                group,
                program_id,
                clip,
            } => self.add_group_with_clip(group, program_id, clip, new_id),
            ShowEdit::MoveGroup { id, index } => self.move_group(id, index),
            ShowEdit::PlaceInGroup {
                stage_id,
                group_id,
                cell,
                instance_ids,
            } => self.place_in_group(stage_id, group_id, cell, instance_ids),
            ShowEdit::ResizeGroup {
                stage_id,
                group_id,
                columns,
                rows,
            } => self.resize_group(stage_id, group_id, columns, rows),
            ShowEdit::RemoveGroup { id } => self.remove_group(id),
            ShowEdit::PutZone(zone) => self.put_zone(zone),
            ShowEdit::AddZone {
                zone,
                group_id,
                stage_id,
                around,
            } => self.add_zone(zone, group_id, stage_id, &around, new_id),
            ShowEdit::GrowZone {
                zone_id,
                stage_id,
                around,
            } => self.grow_zone(zone_id, stage_id, &around),
            ShowEdit::RemoveZone { id } => self.remove_zone(id),
        }?;
        show.checked()
    }

    /// `apply` with random ids.
    #[cfg(test)]
    pub(crate) fn edited(self, edit: ShowEdit) -> Result<Self, ShowError> {
        self.apply(edit, &mut Uuid::new_v4)
    }

    #[cfg(test)]
    pub(crate) fn with_type(self, stage_id: Uuid, fixture_type: FixtureType) -> Self {
        let put = ShowEdit::PutFixtureType {
            stage_id,
            fixture_type,
        };
        self.edited(put).unwrap()
    }

    #[cfg(test)]
    pub(crate) fn with_fixture(self, stage_id: Uuid, fixture: Fixture) -> Self {
        let patch = ShowEdit::PatchFixture {
            stage_id,
            imported_type: None,
            fixture,
        };
        self.edited(patch).unwrap()
    }

    /// The text for the status bar. Removing a group also takes its clips in every program, so it
    /// says how many.
    pub(crate) fn result_message(&self, edit: &ShowEdit) -> Option<String> {
        let ShowEdit::RemoveGroup { id } = edit else {
            return None;
        };
        let group = self.group(*id).ok()?;
        let (clips, programs) = self.clips_on_group(*id);
        let counted = |count: usize, one: &str| {
            if count == 1 {
                format!("1 {one}")
            } else {
                format!("{count} {one}s")
            }
        };
        Some(if clips == 0 {
            format!("Deleted \"{}\"", group.name)
        } else {
            format!(
                "Deleted \"{}\" with {} in {}",
                group.name,
                counted(clips, "clip"),
                counted(programs, "program")
            )
        })
    }

    /// The number of clips, and in how many programs.
    pub(crate) fn clips_on_group(&self, group_id: Uuid) -> (usize, usize) {
        let per_program = self.programs.iter().map(|program| {
            program
                .tracks
                .iter()
                .filter(|track| track.group_id == group_id)
                .map(|track| track.clips().count())
                .sum::<usize>()
        });
        let with_clips: Vec<usize> = per_program.filter(|count| *count > 0).collect();
        (with_clips.iter().sum(), with_clips.len())
    }
}

#[cfg(test)]
mod tests {
    use super::super::test_shows::*;

    #[test]
    fn the_same_edits_with_the_same_id_source_give_the_same_show() {
        let start = show();
        let track_id = dim_track(&start);
        let type_id = Uuid::from_u128(20);
        let fixture_id = Uuid::from_u128(21);
        let without_instances = Fixture {
            capability_instances: Vector::new(),
            ..fixture(fixture_id, type_id, Uuid::nil(), dim_of(type_id))
        };
        let scene_clip = ShowEdit::AddGroupWithClip {
            group: scene_group(GOBO, &[]),
            program_id: PROGRAM,
            clip: AddedClip {
                clip_id: Uuid::from_u128(31),
                place: ClipPlace::Start(0.0),
                length: 4.0,
                content: NewClipContent::Scene {},
            },
        };
        // Every edit that makes the engine give an id.
        let edits = || {
            vec![
                ShowEdit::PutFixtureType {
                    stage_id: STAGE,
                    fixture_type: dimmer_type(type_id),
                },
                ShowEdit::PatchFixture {
                    stage_id: STAGE,
                    imported_type: None,
                    fixture: without_instances.clone(),
                },
                ShowEdit::DuplicateFixtures {
                    copies: vec![FixtureCopy {
                        id: fixture_id,
                        copy_id: Uuid::from_u128(22),
                    }],
                },
                ShowEdit::DuplicateFixtureType {
                    id: type_id,
                    copy_id: Uuid::from_u128(23),
                },
                ShowEdit::DuplicateStage {
                    id: STAGE,
                    copy_id: Uuid::from_u128(901),
                },
                scene_clip.clone(),
                ShowEdit::PlaceClip {
                    track_id,
                    placed: arranged(CLIP, 0.0, 16.0),
                },
                ShowEdit::PlaceClip {
                    track_id,
                    placed: arranged(Uuid::from_u128(7), 4.0, 4.0),
                },
            ]
        };
        let run = || {
            let mut counter = 0u128;
            let mut counted = || {
                counter += 1;
                Uuid::from_u128(0xC000 + counter)
            };
            edits().into_iter().fold(start.clone(), |show, edit| {
                show.apply(edit, &mut counted).expect("edit")
            })
        };
        let show = run();
        assert_eq!(show, run());
        assert_eq!(track_of(&show, track_id).arrangement_clips.len(), 3);
    }
}
