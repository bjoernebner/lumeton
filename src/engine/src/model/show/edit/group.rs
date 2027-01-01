use super::super::{ObjectKind, Show, ShowError, position, remove, upsert};
use super::clip::AddedClip;
use super::new_id_free;
use crate::model::NewId;
use crate::model::clip::ClipContent;
use crate::model::fixture::Fixture;
use crate::model::group::Group;
use crate::model::group_assignment::{GroupAssignment, GroupGrid};
use crate::model::mode::HoldsKind;
use crate::model::stage::Stage;
use crate::model::track::Track;
use std::collections::HashSet;
use uuid::Uuid;

impl Show {
    /// A new group comes last in its list and gets a track in every program. The type of a group
    /// never changes. Scenes that go take their DMX values along, and a motion group that changes
    /// its motion mapping loses its invert on every stage.
    ///
    /// When a group switches between grid and zone, its clips turn to the matching axes, and what
    /// the stages set for it goes.
    pub(super) fn put_group(mut self, group: Group, new_id: NewId) -> Result<Self, ShowError> {
        let group_type = group.group_type();
        match self.group(group.id).cloned() {
            Ok(before) if before.group_type() != group.group_type() => {
                return Err(ShowError::GroupTypeChanged(group.id));
            }
            Ok(before) => {
                self.drop_scenes(&before, &group)?;
                let held = group.holds.source();
                if before.holds.source() != held {
                    self.turn_clips(group.id, held);
                    for stage in self.stages.iter_mut() {
                        stage.drop_group_assignment(group.id);
                    }
                }
                if before.content.motion_mapping() != group.content.motion_mapping() {
                    for stage in self.stages.iter_mut() {
                        stage.drop_group_invert(group.id);
                    }
                }
            }
            Err(_) => {
                let (groups, first_track) = self.groups_of_type(group_type);
                let track_index = first_track + groups.len();
                for program in self.programs.iter_mut() {
                    // A checked show has one track per group; `insert` would panic past the end.
                    let index = track_index.min(program.tracks.len());
                    program
                        .tracks
                        .insert(index, Track::empty(new_id(), group.id));
                }
            }
        }
        upsert(self.groups_of_type_mut(group_type), group);
        Ok(self)
    }

    fn turn_clips(&mut self, group_id: Uuid, held: HoldsKind) {
        for track in self.tracks_mut() {
            if track.group_id != group_id {
                continue;
            }
            for clip in track.clips_mut() {
                if let ClipContent::Effect(played) = &mut clip.content {
                    played.mode = played.mode.on(held);
                }
            }
        }
    }

    /// One edit, so one undo takes back the group with its clip. The group must be new.
    pub(super) fn add_group_with_clip(
        self,
        group: Group,
        program_id: Uuid,
        new_clip: AddedClip,
        new_id: NewId,
    ) -> Result<Self, ShowError> {
        let group_id = group.id;
        new_id_free(self.group(group_id).is_ok(), ObjectKind::Group, group_id)?;
        let show = self.put_group(group, new_id)?;
        let track_id = show
            .program(program_id)?
            .tracks
            .iter()
            .find(|track| track.group_id == group_id)
            .map(|track| track.id)
            .ok_or(ShowError::NotFound {
                kind: ObjectKind::Group,
                id: group_id,
            })?;
        show.add_clip(track_id, new_clip, new_id)
    }

    /// Removes the scenes that `group` lacks, with their DMX values. Fails if a clip still picks
    /// one.
    fn drop_scenes(&mut self, before: &Group, group: &Group) -> Result<(), ShowError> {
        let kept = group.scenes();
        let dropped: Vec<Uuid> = before
            .scenes()
            .iter()
            .map(|scene| scene.id)
            .filter(|id| !kept.iter().any(|scene| scene.id == *id))
            .collect();
        if dropped.is_empty() {
            return Ok(());
        }
        for scene_id in &dropped {
            let clips = self.clips_picking(*scene_id).len();
            if clips > 0 {
                return Err(ShowError::ScenePlayed {
                    group_id: group.id,
                    scene_id: *scene_id,
                    clips,
                });
            }
        }
        for stage in self.stages.iter_mut() {
            for grid in stage.group_grids_mut() {
                if grid.group_id == group.id {
                    grid.drop_scenes(&dropped);
                }
            }
        }
        Ok(())
    }

    /// `index` counts within the group's own list, so a Scene group never lands among the other
    /// types. Its track moves with it in every program.
    pub(super) fn move_group(mut self, group_id: Uuid, index: usize) -> Result<Self, ShowError> {
        let group_type = self.group(group_id)?.group_type();
        let (groups, first_track) = self.groups_of_type(group_type);
        let count = groups.len();
        if index >= count {
            return Err(ShowError::NoGroupPlace { index, count });
        }
        let groups = self.groups_of_type_mut(group_type);
        let from = position(groups, group_id)?;
        let group = groups.remove(from);
        groups.insert(index, group);
        for program in self.programs.iter_mut() {
            if let Some(track_index) = program
                .tracks
                .iter()
                .position(|track| track.group_id == group_id)
            {
                let track = program.tracks.remove(track_index);
                // A checked show has one track per group; `insert` would panic past the end.
                let to = (first_track + index).min(program.tracks.len());
                program.tracks.insert(to, track);
            }
        }
        Ok(self)
    }

    /// Instances the group already has keep their cell. An empty group takes the shape of what
    /// comes: the grid of a single fixture, otherwise one row.
    pub(super) fn place_in_group(
        mut self,
        stage_id: Uuid,
        group_id: Uuid,
        cell: usize,
        instance_ids: Vec<Uuid>,
    ) -> Result<Self, ShowError> {
        let stage = self.stage(stage_id)?;
        let grid_error = |error| ShowError::Grid { group_id, error };
        let grid = match stage.group_grid(group_id) {
            Some(grid) => {
                let mut grid = grid.clone();
                grid.place(cell, &instance_ids).map_err(grid_error)?;
                grid
            }
            None => {
                let (columns, rows, ordered) =
                    fixture_grid(stage, &instance_ids).unwrap_or_else(|| {
                        let count = u32::try_from(instance_ids.len()).unwrap_or(u32::MAX);
                        (count, 1, instance_ids)
                    });
                GroupGrid::new(group_id, columns, rows, ordered.into_iter().map(Some))
                    .map_err(grid_error)?
            }
        };
        self.stage_mut(stage_id)?
            .put_group_assignment(GroupAssignment::Grid(grid));
        Ok(self)
    }

    /// Refused when it would cut off a held cell.
    pub(super) fn resize_group(
        mut self,
        stage_id: Uuid,
        group_id: Uuid,
        columns: u32,
        rows: u32,
    ) -> Result<Self, ShowError> {
        self.group(group_id)?;
        let grid = self
            .stage(stage_id)?
            .group_grid(group_id)
            .ok_or(ShowError::NoGridToResize { stage_id, group_id })?
            .resized(columns, rows)
            .map_err(|error| ShowError::Grid { group_id, error })?;
        self.stage_mut(stage_id)?
            .put_group_assignment(GroupAssignment::Grid(grid));
        Ok(self)
    }

    /// Its tracks, its clips and what the stages set for it go too. The zone stays.
    pub(super) fn remove_group(mut self, group_id: Uuid) -> Result<Self, ShowError> {
        let group_type = self.group(group_id)?.group_type();
        remove(self.groups_of_type_mut(group_type), group_id, false)?;
        for stage in self.stages.iter_mut() {
            stage.drop_group(group_id);
        }
        for program in self.programs.iter_mut() {
            program.tracks.retain(|track| track.group_id != group_id);
        }
        Ok(self)
    }
}

/// The capabilities of one fixture as columns, rows and instances in reading order, seen from the
/// lens side. `None` when they belong to several fixtures or fill no grid, e.g. a ring.
fn fixture_grid(stage: &Stage, instance_ids: &[Uuid]) -> Option<(u32, u32, Vec<Uuid>)> {
    let holds_first = |fixture: &&Fixture| {
        let mut instances = fixture.capability_instances.iter();
        instances.any(|instance| instance_ids.first() == Some(&instance.id))
    };
    let fixture = stage.fixtures.iter().find(holds_first)?;
    let fixture_type = stage.type_of(fixture)?;
    let poses = fixture_type.capability_poses();
    let capability_of = |id: Uuid| {
        fixture
            .capability_instances
            .iter()
            .find(|instance| instance.id == id)
            .map(|instance| instance.capability_id)
    };
    // Whole millimeters, so offsets that differ by rounding still line up.
    let millimeters = |meters: f64| (meters * 1000.0).round() as i64;
    let mut placed = Vec::new();
    for instance_id in instance_ids {
        let offset = poses.get(&capability_of(*instance_id)?)?.offset;
        placed.push((millimeters(offset.y), millimeters(offset.x), *instance_id));
    }
    let rows = placed
        .iter()
        .map(|(y, _, _)| y)
        .collect::<HashSet<_>>()
        .len();
    let columns = placed
        .iter()
        .map(|(_, x, _)| x)
        .collect::<HashSet<_>>()
        .len();
    let spots = placed
        .iter()
        .map(|(y, x, _)| (y, x))
        .collect::<HashSet<_>>()
        .len();
    if columns * rows != placed.len() || spots != placed.len() {
        return None;
    }
    placed.sort_by_key(|(y, x, _)| (*y, *x));
    let size = |count: usize| u32::try_from(count).unwrap_or(u32::MAX);
    Some((
        size(columns),
        size(rows),
        placed
            .into_iter()
            .map(|(_, _, instance_id)| instance_id)
            .collect(),
    ))
}

#[cfg(test)]
mod tests {
    use super::super::super::test_shows::*;

    #[test]
    fn a_new_show_has_a_group_and_a_track_for_all_dimmers_colors_and_heads() {
        let show = show();
        let names: Vec<&str> = show
            .groups()
            .iter()
            .map(|group| group.name.as_str())
            .collect();
        assert_eq!(names, ["All Dim", "All Color", "All Motion"]);
        let tracks: Vec<Uuid> = program_of(&show)
            .tracks
            .iter()
            .map(|track| track.group_id)
            .collect();
        let groups: Vec<Uuid> = show.groups().iter().map(|group| group.id).collect();
        assert_eq!(tracks, groups);
    }

    fn ids(groups: &Vector<Group>) -> Vec<Uuid> {
        groups.iter().map(|group| group.id).collect()
    }

    #[test]
    fn a_new_group_comes_after_the_others_of_its_list_and_its_track_in_every_program() {
        let second = Uuid::from_u128(13);
        let (first_scene, group_id, second_scene) =
            (Uuid::from_u128(30), Uuid::from_u128(3), Uuid::from_u128(31));
        let show = show();
        let all_three = ids(show.groups());
        let show = show
            .edited(ShowEdit::PutProgram(Program::blank(
                second,
                all_three.clone(),
                &mut Uuid::new_v4,
            )))
            .and_then(|show| show.edited(ShowEdit::PutGroup(scene_group(first_scene, &[]))))
            .and_then(|show| show.edited(ShowEdit::PutGroup(group(group_id))))
            .and_then(|show| show.edited(ShowEdit::PutGroup(scene_group(second_scene, &[]))))
            .expect("groups");
        // Scene groups always come last.
        let groups = [all_three, vec![group_id]].concat();
        assert_eq!(ids(show.groups()), groups);
        assert_eq!(ids(show.scene_groups()), [first_scene, second_scene]);
        let order = [groups, vec![first_scene, second_scene]].concat();
        for program in show.programs() {
            let tracks: Vec<Uuid> = program.tracks.iter().map(|track| track.group_id).collect();
            assert_eq!(tracks, order);
        }
        let mut renamed = group(group_id);
        renamed.name = "Pars".into();
        let show = show.edited(ShowEdit::PutGroup(renamed)).expect("renamed");
        assert_eq!(program_of(&show).tracks.len(), 6);
    }

    #[test]
    fn moving_a_group_moves_its_track_in_every_program() {
        let group_id = Uuid::from_u128(3);
        let show = show();
        let groups: Vec<Uuid> = show.groups().iter().map(|group| group.id).collect();
        let show = show
            .edited(ShowEdit::PutProgram(Program::blank(
                Uuid::from_u128(13),
                groups,
                &mut Uuid::new_v4,
            )))
            .and_then(|show| show.edited(ShowEdit::PutGroup(group(group_id))))
            .expect("group");
        let track_id = track_of_group(&show, group_id).id;
        let moved = show
            .clone()
            .edited(ShowEdit::MoveGroup {
                id: group_id,
                index: 0,
            })
            .expect("moved");
        assert_eq!(moved.groups()[0].id, group_id);
        assert_eq!(program_of(&moved).tracks[0].id, track_id);
        assert_eq!(program_of(&moved).tracks[1].group_id, show.groups()[0].id);
        let order: Vec<Uuid> = moved.groups().iter().map(|group| group.id).collect();
        for program in moved.programs() {
            let tracks: Vec<Uuid> = program.tracks.iter().map(|track| track.group_id).collect();
            assert_eq!(tracks, order);
        }
        assert_eq!(
            show.clone().edited(ShowEdit::MoveGroup {
                id: group_id,
                index: 4
            }),
            Err(ShowError::NoGroupPlace { index: 4, count: 4 })
        );
        let (first_scene, second_scene) = (Uuid::from_u128(30), Uuid::from_u128(31));
        let with_scenes = show
            .edited(ShowEdit::PutGroup(scene_group(first_scene, &[])))
            .and_then(|show| show.edited(ShowEdit::PutGroup(scene_group(second_scene, &[]))))
            .expect("Scene groups");
        let scenes_moved = with_scenes
            .clone()
            .edited(ShowEdit::MoveGroup {
                id: second_scene,
                index: 0,
            })
            .expect("moved");
        assert_eq!(
            ids(scenes_moved.scene_groups()),
            [second_scene, first_scene]
        );
        let tracks: Vec<Uuid> = program_of(&scenes_moved)
            .tracks
            .iter()
            .map(|track| track.group_id)
            .collect();
        assert_eq!(tracks[4..], [second_scene, first_scene]);
        assert_eq!(
            with_scenes.clone().edited(ShowEdit::MoveGroup {
                id: group_id,
                index: 4
            }),
            Err(ShowError::NoGroupPlace { index: 4, count: 4 })
        );
        assert_eq!(
            with_scenes.edited(ShowEdit::MoveGroup {
                id: first_scene,
                index: 2
            }),
            Err(ShowError::NoGroupPlace { index: 2, count: 2 })
        );
    }

    #[test]
    fn removing_a_group_takes_its_tracks_and_clips_also_one_that_holds_the_zone_all() {
        let group_id = Uuid::from_u128(3);
        let show = show()
            .edited(ShowEdit::PutGroup(group(group_id)))
            .expect("group");
        let track_id = track_of_group(&show, group_id).id;
        let show = show
            .edited(ShowEdit::PlaceClip {
                track_id,
                placed: arranged(CLIP, 0.0, 16.0),
            })
            .and_then(|show| {
                show.edited(ShowEdit::PlaceClip {
                    track_id,
                    placed: arranged(Uuid::from_u128(7), 16.0, 4.0),
                })
            })
            .expect("clips");
        assert_eq!(show.clips_on_group(group_id), (2, 1));
        let removed = show
            .clone()
            .edited(ShowEdit::RemoveGroup { id: group_id })
            .expect("removed");
        assert_eq!(removed.groups().len(), 3);
        assert_eq!(program_of(&removed).tracks.len(), 3);
        assert_eq!(removed.clips().count(), 0);
        let all_dim = all_group(&show, GroupType::Dim).id;
        let without_all = show
            .edited(ShowEdit::RemoveGroup { id: all_dim })
            .expect("All Dim goes");
        assert!(without_all.groups().iter().all(|group| group.id != all_dim));
        assert_eq!(program_of(&without_all).tracks.len(), 3);
    }

    #[test]
    fn nothing_is_placed_into_a_group_that_holds_a_zone() {
        let show = show();
        let all_dim = all_group(&show, GroupType::Dim).id;
        assert_eq!(
            show.edited(ShowEdit::PlaceInGroup {
                stage_id: STAGE,
                group_id: all_dim,
                cell: 0,
                instance_ids: vec![Uuid::nil()]
            }),
            Err(ShowError::AssignmentUnlikeGroup {
                stage_id: STAGE,
                group_id: all_dim,
                assigned: HoldsKind::Grid,
                held: HoldsKind::Zone,
            })
        );
    }

    #[test]
    fn a_group_that_holds_a_zone_instead_of_its_grid_turns_its_clips_and_back() {
        let (show, second_stage, dims) = show_with_dimmers_on_two_stages();
        let spots = Uuid::from_u128(3);
        let show = show
            .edited(ShowEdit::EditEffect {
                effect_id: EFFECT,
                edit: EffectEdit::SetForm { form: Form::Area },
            })
            .and_then(|show| show.edited(ShowEdit::PutGroup(group(spots))))
            .and_then(|show| show.put_grid(spots, dims[0].clone()))
            .expect("grid group");
        let mut other = show.stage(second_stage).expect("second stage").clone();
        other.put_group_assignment(GroupAssignment::Grid(grid(spots, dims[1].clone())));
        let show = show
            .edited(ShowEdit::PutStage(other))
            .expect("grid on the second stage");
        let track_id = track_of_group(&show, spots).id;
        let content = NewClipContent::Effect(EFFECT);
        let show = show
            .edited(ShowEdit::AddClip {
                track_id,
                clip: AddedClip {
                    clip_id: CLIP,
                    place: ClipPlace::Start(0.0),
                    length: 4.0,
                    content,
                },
            })
            .expect("clip");
        assert_eq!(
            mode_of(&show, CLIP),
            Mode::start_of(Form::Area, HoldsKind::Grid)
        );
        let axis = |axis, direction| ModeAxis { axis, direction };
        let on_grid = Mode::Area {
            x: axis(Axis::Row, Direction::CenterOut),
            y: axis(Axis::Column, Direction::Reverse),
            linked: false,
        };
        let show = put_track(show, track_id, |track| {
            let ClipContent::Effect(played) = &mut track.arrangement_clips[0].clip.content else {
                panic!("effect");
            };
            played.mode = on_grid;
        })
        .expect("own mode");

        // A row becomes the depth and a column the width. The grids go on every stage.
        let zoned = show
            .edited(ShowEdit::PutGroup(group_of_all(spots)))
            .expect("holds the zone All");
        assert_eq!(
            mode_of(&zoned, CLIP),
            Mode::Area {
                x: axis(Axis::Depth, Direction::CenterOut),
                y: axis(Axis::Width, Direction::Reverse),
                linked: false,
            }
        );
        for stage in zoned.stages() {
            assert_eq!(stage.group_assignment(spots), None);
        }

        let excluded = zoned
            .on_stage(|stage| {
                stage.put_group_assignment(GroupAssignment::Zone(ZoneGroupAssignment {
                    group_id: spots,
                    excluded: dims[0].iter().copied().collect(),
                    invert: None,
                }));
            })
            .expect("excluded");
        let back = excluded
            .edited(ShowEdit::PutGroup(group(spots)))
            .expect("holds a grid");
        assert_eq!(mode_of(&back, CLIP), on_grid);
        assert_eq!(
            back.stage(STAGE).expect("stage").group_assignment(spots),
            None
        );
        let renamed = Group {
            name: "Front".into(),
            ..group(spots)
        };
        let renamed = back
            .clone()
            .edited(ShowEdit::PutGroup(renamed))
            .expect("renamed");
        assert_eq!(mode_of(&renamed, CLIP), on_grid);
        assert_eq!(renamed.stages(), back.stages());
    }

    #[test]
    fn a_scene_goes_only_once_no_clip_picks_it_and_takes_its_dmx_values_along() {
        let type_id = Uuid::from_u128(6);
        let capability_id = dim_of(type_id);
        let dim = Uuid::from_u128(8);
        let (show, track_id) = show_with_scene_group();
        let fixture = fixture(Uuid::from_u128(9), type_id, dim, capability_id);
        let show = show
            .edited(ShowEdit::PutFixtureType {
                stage_id: STAGE,
                fixture_type: dimmer_and_gobo_type(type_id),
            })
            .and_then(|show| {
                show.edited(ShowEdit::PatchFixture {
                    stage_id: STAGE,
                    imported_type: None,
                    fixture,
                })
            })
            .expect("fixture");
        let channel = capability_instance_of(&show, GOBO_WHEEL);
        let mut gobos = grid(GOBO, vec![channel]);
        let values = |entries: &[(Uuid, i32)]| {
            entries
                .iter()
                .map(|(name, dmx)| (*name, DmxValue::new(*dmx)))
                .collect::<std::collections::BTreeMap<_, _>>()
        };
        gobos
            .scene_assignments
            .insert(channel, values(&[(STARS, 40), (CALM, 80)]));
        let mut stage = show.stage(STAGE).expect("stage").clone();
        stage.put_group_assignment(GroupAssignment::Grid(gobos));
        let show = show
            .edited(ShowEdit::PutStage(stage))
            .and_then(|show| add_scene(show, track_id, CLIP))
            .expect("assigned");
        let only = |scenes: &[(Uuid, &str)]| scene_group(GOBO, scenes);
        assert_eq!(
            show.clone()
                .edited(ShowEdit::PutGroup(only(&[(CALM, "calm")]))),
            Err(ShowError::ScenePlayed {
                group_id: GOBO,
                scene_id: STARS,
                clips: 1,
            })
        );
        let blocks = show.removal_blocks();
        assert!(blocks.iter().any(|block| block.id == STARS));
        assert!(blocks.iter().all(|block| block.id != CALM));
        let renamed = only(&[(CALM, "quiet"), (STARS, "stars")]);
        assert!(show.clone().edited(ShowEdit::PutGroup(renamed)).is_ok());
        let show = show
            .edited(ShowEdit::PutGroup(only(&[(STARS, "stars")])))
            .expect("calm goes");
        assert_eq!(
            grids_of(&show)[0].scene_assignments[&channel],
            values(&[(STARS, 40)])
        );
        assert_eq!(
            grids_of(&show)[0].scene_dmx(channel, STARS),
            Some(DmxValue::new(40))
        );
        assert_eq!(grids_of(&show)[0].scene_dmx(channel, CALM), None);
    }

    #[test]
    fn dmx_values_are_assigned_only_to_the_scenes_and_capabilities_of_a_scene_group() {
        let type_id = Uuid::from_u128(6);
        let capability_id = dim_of(type_id);
        let dim = Uuid::from_u128(8);
        let dims = Uuid::from_u128(5);
        let (show, _) = show_with_scene_group();
        let fixture = fixture(Uuid::from_u128(9), type_id, dim, capability_id);
        let show = show
            .edited(ShowEdit::PutFixtureType {
                stage_id: STAGE,
                fixture_type: dimmer_and_gobo_type(type_id),
            })
            .and_then(|show| {
                show.edited(ShowEdit::PatchFixture {
                    stage_id: STAGE,
                    imported_type: None,
                    fixture,
                })
            })
            .and_then(|show| show.edited(ShowEdit::PutGroup(group(dims))))
            .expect("fixture");
        let channel = capability_instance_of(&show, GOBO_WHEEL);
        let assigned = |group_id, held_id, instance_id, scene_ids: &[Uuid]| {
            let mut assigned = grid(group_id, vec![held_id]);
            let by_scene = scene_ids
                .iter()
                .map(|scene_id| (*scene_id, DmxValue::new(40)))
                .collect();
            assigned.scene_assignments.insert(instance_id, by_scene);
            let mut stage = show.stage(STAGE).expect("stage").clone();
            stage.put_group_assignment(GroupAssignment::Grid(assigned));
            show.clone().edited(ShowEdit::PutStage(stage))
        };
        assert!(assigned(GOBO, channel, channel, &[STARS]).is_ok());
        assert!(serde_json::from_str::<DmxValue>("255").is_ok());
        assert!(serde_json::from_str::<DmxValue>("256").is_err());
        assert_eq!(
            assigned(dims, dim, dim, &[STARS]),
            Err(ShowError::AssignmentOutsideSceneGroup {
                stage_id: STAGE,
                group_id: dims,
            })
        );
        assert_eq!(
            assigned(GOBO, channel, dim, &[STARS]),
            Err(ShowError::AssignmentOutsideGrid {
                stage_id: STAGE,
                group_id: GOBO,
                instance_id: dim,
            })
        );
        assert_eq!(
            assigned(GOBO, channel, channel, &[EFFECT]),
            Err(ShowError::AssignmentOfUnknownScene {
                stage_id: STAGE,
                group_id: GOBO,
                scene_id: EFFECT,
            })
        );
        assert_eq!(
            assigned(GOBO, channel, channel, &[]),
            Err(ShowError::AssignmentWithoutScene {
                stage_id: STAGE,
                group_id: GOBO,
                instance_id: channel,
            })
        );
    }

    #[test]
    fn the_scenes_of_a_scene_group_have_a_name_and_an_id_of_their_own() {
        let show = show();
        assert_eq!(
            show.clone().edited(ShowEdit::PutGroup(scene_group(
                GOBO,
                &[(STARS, "stars"), (STARS, "calm")]
            ))),
            Err(ShowError::Duplicate {
                kind: ObjectKind::Scene,
                id: STARS,
            })
        );
        assert_eq!(
            show.clone()
                .edited(ShowEdit::PutGroup(scene_group(GOBO, &[(STARS, " ")]))),
            Err(ShowError::EmptyName {
                kind: ObjectKind::Scene,
                id: STARS,
            })
        );
        // The id tells them apart.
        assert!(
            show.edited(ShowEdit::PutGroup(scene_group(
                GOBO,
                &[(STARS, "stars"), (CALM, "stars")]
            )))
            .is_ok()
        );
    }

    #[test]
    fn a_group_cannot_hold_a_capability_twice_and_a_used_object_stays() {
        let cap = Uuid::from_u128(8);
        let type_id = Uuid::from_u128(6);
        let capability_id = dim_of(type_id);
        let fixture_id = Uuid::from_u128(9);
        let group_id = Uuid::from_u128(3);
        let show = show()
            .with_type(STAGE, dimmer_type(type_id))
            .with_fixture(STAGE, fixture(fixture_id, type_id, cap, capability_id))
            .edited(ShowEdit::PutGroup(group(group_id)))
            .expect("group")
            .put_grid(group_id, vec![cap])
            .expect("grid");
        assert_eq!(
            show.clone().put_grid(group_id, vec![cap, cap]),
            Err(ShowError::TwiceInGroup {
                group_id,
                instance_id: cap,
            })
        );
        let track_id = track_of_group(&show, group_id).id;
        let show = show
            .edited(ShowEdit::PlaceClip {
                track_id,
                placed: arranged(CLIP, 0.0, 16.0),
            })
            .expect("clip");
        assert_eq!(
            show.clone().edited(ShowEdit::RemoveEffect { id: EFFECT }),
            Err(ShowError::InUse {
                kind: ObjectKind::Effect,
                id: EFFECT,
            })
        );
        assert_eq!(
            show.clone()
                .edited(ShowEdit::RemoveFixtureType { id: type_id }),
            Err(ShowError::InUse {
                kind: ObjectKind::FixtureType,
                id: type_id,
            })
        );
        assert_eq!(
            show.clone().edited(ShowEdit::RemoveProgram { id: PROGRAM }),
            Err(ShowError::NoProgram)
        );
        let second = Uuid::from_u128(13);
        let groups: Vec<Uuid> = show.groups().iter().map(|group| group.id).collect();
        let show = show
            .edited(ShowEdit::PutProgram(Program::blank(
                second,
                groups,
                &mut Uuid::new_v4,
            )))
            .expect("second")
            .put_grid(group_id, vec![])
            .expect("empty group")
            .edited(ShowEdit::RemoveFixtures {
                ids: vec![fixture_id],
            })
            .expect("fixture")
            .edited(ShowEdit::RemoveFixtureType { id: type_id })
            .expect("type")
            .edited(ShowEdit::RemoveProgram { id: second })
            .expect("program")
            .edited(ShowEdit::RemoveGroup { id: group_id })
            .expect("group with its clip")
            .edited(ShowEdit::RemoveEffect { id: EFFECT })
            .expect("effect no clip plays");
        assert!(grids_of(&show).is_empty());
        assert_eq!(show.programs().len(), 1);
    }

    /// A gobo wheel fits a Generic and a Scene group, a Dim neither. When the type loses the wheel,
    /// both groups lose it too.
    #[test]
    fn a_scene_group_holds_generic_capabilities_and_nothing_lumeton_mixes() {
        let type_id = Uuid::from_u128(6);
        let dim_type = dim_of(type_id);
        let placed = fixture(Uuid::from_u128(9), type_id, Uuid::from_u128(8), dim_type);
        let (generic, scenes) = (Uuid::from_u128(3), Uuid::from_u128(4));
        let show = show()
            .edited(ShowEdit::PutFixtureType {
                stage_id: STAGE,
                fixture_type: dimmer_and_gobo_type(type_id),
            })
            .and_then(|show| {
                show.edited(ShowEdit::PatchFixture {
                    stage_id: STAGE,
                    imported_type: None,
                    fixture: placed,
                })
            })
            .and_then(|show| {
                show.edited(ShowEdit::PutGroup(Group {
                    content: GroupContent::Generic {
                        mix: GroupMix::NEUTRAL,
                    },
                    ..group(generic)
                }))
            })
            .and_then(|show| show.edited(ShowEdit::PutGroup(scene_group(scenes, &[]))))
            .expect("groups");
        let capability = |of_type: Uuid| capability_instance_of(&show, of_type);
        assert_eq!(
            show.clone().put_grid(scenes, vec![capability(dim_type)]),
            Err(ShowError::GroupTypeMismatch {
                group_id: scenes,
                instance_id: capability(dim_type),
            })
        );
        let show = show
            .clone()
            .put_grid(generic, vec![capability(GOBO_WHEEL)])
            .and_then(|show| show.put_grid(scenes, vec![capability(GOBO_WHEEL)]))
            .expect("what Lumeton does not mix");

        // The gobo wheel becomes a red mixer color, so both groups lose it and their grids.
        let mut mixing = show.fixture_type(type_id).expect("type").clone();
        let wheel_ch = mixing.capabilities[1].body.ch().expect("wheel");
        mixing.capabilities[1] = Capability::new(
            color_of(type_id),
            CapabilityBody::ColorMixer {
                color_space: ColorSpace::Rgb,
                ranges: [(MixerColor::Red, test_types::whole(wheel_ch))].into(),
            },
        );
        let show = show.with_type(STAGE, mixing);
        assert!(grids_of(&show).is_empty());
    }
}
