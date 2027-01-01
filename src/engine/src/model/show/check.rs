use super::{ObjectKind, Show, ShowError, WrongContent, all_finite, require_name, unique};
use crate::model::Program;
use crate::model::clip::{ArrangedClip, Clip, ClipContent, ClipEffect};
use crate::model::fixture::{CapabilityInstance, Fixture};
use crate::model::fixture_type::HeldBy;
use crate::model::group::{Group, GroupHolds, GroupType, MotionMapping};
use crate::model::group_assignment::{
    GroupAssignment, GroupGrid, MotionInvert, ZoneGroupAssignment,
};
use crate::model::stage::Stage;
use crate::model::track::Track;
use std::collections::{HashMap, HashSet};
use uuid::Uuid;

impl Show {
    pub(super) fn checked(self) -> Result<Self, ShowError> {
        self.check()?;
        Ok(self)
    }

    pub(crate) fn check(&self) -> Result<(), ShowError> {
        if self.programs.is_empty() {
            return Err(ShowError::NoProgram);
        }
        unique(
            ObjectKind::Effect,
            self.effects.iter().map(|effect| effect.id),
        )?;
        unique(
            ObjectKind::FixtureType,
            self.all_fixture_types().map(|fixture_type| fixture_type.id),
        )?;
        if self.stages.is_empty() {
            return Err(ShowError::NoStage);
        }
        unique(ObjectKind::Stage, self.stages.iter().map(|stage| stage.id))?;
        unique(
            ObjectKind::Fixture,
            self.all_fixtures().map(|fixture| fixture.id),
        )?;
        unique(ObjectKind::Group, self.all_groups().map(|group| group.id))?;
        if self.all_groups().count() > Program::MAX_TRACKS {
            return Err(ShowError::TooManyGroups {
                max: Program::MAX_TRACKS,
            });
        }
        unique(
            ObjectKind::Program,
            self.programs.iter().map(|program| program.id),
        )?;
        unique(ObjectKind::Track, self.tracks().map(|track| track.id))?;
        unique(
            ObjectKind::Clip,
            self.tracks()
                .flat_map(|track| track.clips().map(|clip| clip.id)),
        )?;
        for effect in &self.effects {
            effect.check().map_err(|error| ShowError::Effect {
                effect_id: effect.id,
                error,
            })?;
        }
        for fixture_type in self.all_fixture_types() {
            require_name(ObjectKind::FixtureType, fixture_type.id, &fixture_type.name)?;
            fixture_type
                .check()
                .map_err(|error| ShowError::FixtureType {
                    type_id: fixture_type.id,
                    error,
                })?;
        }
        self.check_zones()?;
        for group in self.all_groups() {
            self.check_group(group)?;
        }
        let is_scene = |group: &&Group| group.group_type() == GroupType::Scene;
        let misplaced = (self.groups.iter().filter(is_scene))
            .chain(self.scene_groups.iter().filter(|group| !is_scene(group)))
            .next();
        if let Some(group) = misplaced {
            return Err(ShowError::GroupInWrongList { group_id: group.id });
        }
        unique(
            ObjectKind::Scene,
            self.scene_groups
                .iter()
                .flat_map(|group| group.scenes().iter().map(|scene| scene.id)),
        )?;
        let mut instance_ids = Vec::new();
        for stage in &self.stages {
            self.check_stage(stage, &mut instance_ids)?;
        }
        unique(ObjectKind::Capability, instance_ids.iter().copied())?;
        for program in &self.programs {
            require_name(ObjectKind::Program, program.id, &program.name)?;
            let tracks_are_groups = program.tracks.len() == self.all_groups().count()
                && program
                    .tracks
                    .iter()
                    .zip(self.all_groups())
                    .all(|(track, group)| track.group_id == group.id);
            if !tracks_are_groups {
                return Err(ShowError::TracksUnlikeGroups {
                    program_id: program.id,
                });
            }
            check_cue_names(program)?;
            program
                .check_markers()
                .map_err(|error| ShowError::Program {
                    program_id: program.id,
                    error,
                })?;
            for (track, group) in program.tracks.iter().zip(self.all_groups()) {
                check_clip_places(track)?;
                for clip in track.clips() {
                    self.check_clip(clip, group, track.id)?;
                }
            }
        }
        Ok(())
    }

    fn check_group(&self, group: &Group) -> Result<(), ShowError> {
        require_name(ObjectKind::Group, group.id, &group.name)?;
        for scene in group.scenes() {
            require_name(ObjectKind::Scene, scene.id, &scene.name)?;
        }
        if let GroupHolds::Zone { zone_id, .. } = group.holds {
            if !group.group_type().may_hold_zone() {
                return Err(ShowError::ZoneOfGenericCapabilities {
                    group_id: group.id,
                    group_type: group.group_type(),
                });
            }
            if let Some(zone_id) = zone_id {
                self.zone(zone_id)?;
            }
        }
        Ok(())
    }

    /// The clip is valid and its content fits the group.
    fn check_clip(&self, clip: &Clip, group: &Group, track_id: Uuid) -> Result<(), ShowError> {
        let clip_id = clip.id;
        let group_type = group.group_type();
        require_name(ObjectKind::Clip, clip_id, &clip.name)?;
        clip.check().map_err(|error| ShowError::Clip {
            track_id,
            clip_id,
            error,
        })?;
        if !group_type.blend_modes().contains(&clip.blend_mode) {
            return Err(ShowError::BlendModeType {
                clip_id,
                blend_mode: clip.blend_mode,
                group_type,
            });
        }
        match (&clip.content, group_type) {
            (ClipContent::Scene(_), GroupType::Scene) => self.check_clip_values(clip, group),
            (ClipContent::Scene(_), _) => Err(ShowError::ClipContentType {
                clip_id,
                content: WrongContent::Scene,
                group_type,
            }),
            (ClipContent::Effect(_), GroupType::Scene) => Err(ShowError::ClipContentType {
                clip_id,
                content: WrongContent::Effect,
                group_type,
            }),
            (ClipContent::Effect(played), _) => self.check_clip_effect(clip_id, played, group),
        }
    }

    /// The effect fits the type of the group, and the mode fits the form of the effect and what the
    /// group holds.
    fn check_clip_effect(
        &self,
        clip_id: Uuid,
        played: &ClipEffect,
        group: &Group,
    ) -> Result<(), ShowError> {
        let group_type = group.group_type();
        let effect = self.effect(played.effect_id)?;
        if GroupType::of_effect(effect.effect_type()) != group_type {
            return Err(ShowError::ClipContentType {
                clip_id,
                content: WrongContent::EffectOfAnotherType,
                group_type,
            });
        }
        if played.mode.form() != effect.form() {
            return Err(ShowError::ClipModeForm {
                clip_id,
                mode: played.mode,
                form: effect.form(),
            });
        }
        let held = group.holds.source();
        if !played.mode.runs_on(held) {
            return Err(ShowError::ClipAxisSource { clip_id, held });
        }
        let expected = effect.clip_parameters();
        for (parameter_id, parameter) in &played.parameters {
            let fits = expected
                .iter()
                .any(|(id, fresh)| id == parameter_id && fresh.same_kind(parameter));
            if !fits {
                return Err(ShowError::ParameterMismatch {
                    clip_id,
                    parameter_id: *parameter_id,
                });
            }
            if !parameter.stepped_keys_hold() {
                return Err(ShowError::SteppedCurveNotHeld {
                    clip_id,
                    parameter_id: *parameter_id,
                });
            }
        }
        match expected
            .iter()
            .find(|(id, _)| !played.parameters.contains_key(id))
        {
            Some((parameter_id, _)) => Err(ShowError::ParameterMissing {
                clip_id,
                parameter_id: *parameter_id,
            }),
            None => Ok(()),
        }
    }

    /// The values a clip holds, fixed or on curves. This is the part of `check` that a knob can
    /// break.
    pub(super) fn check_clip_values(&self, clip: &Clip, group: &Group) -> Result<(), ShowError> {
        let ClipContent::Scene(clip_scene) = &clip.content else {
            return Ok(());
        };
        let scenes = group.scenes();
        if let Some(scene_id) = clip_scene
            .scene_ids()
            .into_iter()
            .find(|scene_id| !scenes.iter().any(|scene| scene.id == *scene_id))
        {
            return Err(ShowError::SceneOfAnotherGroup {
                clip_id: clip.id,
                scene_id,
                group_id: group.id,
            });
        }
        if !clip_scene.scene_id.keys_hold() {
            return Err(ShowError::SceneCurveNotHeld { clip_id: clip.id });
        }
        Ok(())
    }

    /// Fixture numbers are unique, every fixture stands in the stage, and what the stage sets for a
    /// group fits that group.
    fn check_stage(&self, stage: &Stage, instance_ids: &mut Vec<Uuid>) -> Result<(), ShowError> {
        require_name(ObjectKind::Stage, stage.id, &stage.name)?;
        let mut numbers = HashMap::new();
        for fixture in &stage.fixtures {
            if let Some(first) = numbers.insert(fixture.number, fixture.id) {
                return Err(ShowError::FixtureNumberTwice {
                    number: fixture.number,
                    first,
                    second: fixture.id,
                });
            }
            self.check_fixture(stage, fixture, instance_ids)?;
            if !stage.universes.holds(fixture.start_address.universe) {
                return Err(ShowError::UniverseNotOnStage {
                    stage_id: stage.id,
                    number: fixture.number,
                    universe: fixture.start_address.universe,
                    universes: stage.universes.clone(),
                });
            }
            if !stage.holds(fixture) {
                return Err(ShowError::OutsideStage {
                    stage_id: stage.id,
                    number: fixture.number,
                });
            }
        }
        self.check_zone_boxes(stage)?;
        let stage_id = stage.id;
        let instances = instance_kinds(stage);
        let mut assigned = HashSet::new();
        for assignment in &stage.show_setup.group_assignments {
            let group_id = assignment.group_id();
            let group = self.group(group_id)?;
            if !assigned.insert(group_id) {
                return Err(ShowError::AssignedTwice { stage_id, group_id });
            }
            let held = group.holds.source();
            if assignment.source() != held {
                return Err(ShowError::AssignmentUnlikeGroup {
                    stage_id,
                    group_id,
                    assigned: assignment.source(),
                    held,
                });
            }
            if let Some(invert) = assignment.invert() {
                let fits = match group.content.motion_mapping() {
                    Some(MotionMapping::RealDegrees) => !invert.pan && !invert.tilt,
                    Some(MotionMapping::FullTravel) => !invert.up_down,
                    None => false,
                };
                if !fits {
                    return Err(ShowError::InvertUnlikeMotion { stage_id, group_id });
                }
                if invert == MotionInvert::NONE {
                    return Err(ShowError::InvertTurnsNothing { stage_id, group_id });
                }
            }
            match assignment {
                GroupAssignment::Grid(grid) => {
                    check_grid(stage_id, group, grid, &instances)?;
                }
                GroupAssignment::Zone(zone) => {
                    check_zone_assignment(stage_id, group, zone, &instances)?;
                }
            }
        }
        let mut left_out = HashSet::new();
        for group_id in &stage.show_setup.groups_left_out {
            self.group(*group_id)?;
            if !left_out.insert(*group_id) {
                return Err(ShowError::LeftOutTwice {
                    stage_id,
                    group_id: *group_id,
                });
            }
        }
        Ok(())
    }

    fn check_fixture(
        &self,
        stage: &Stage,
        fixture: &Fixture,
        instance_ids: &mut Vec<Uuid>,
    ) -> Result<(), ShowError> {
        all_finite(
            ObjectKind::Fixture,
            fixture.id,
            [
                fixture.x,
                fixture.y,
                fixture.z,
                fixture.rotation_x_deg,
                fixture.rotation_y_deg,
                fixture.rotation_z_deg,
            ],
        )?;
        instance_ids.extend(fixture.instance_ids());
        let Some(type_id) = fixture.fixture_type_id else {
            if fixture.instance_ids().next().is_some() {
                return Err(ShowError::InstancesWithoutType(fixture.id));
            }
            return Ok(());
        };
        let fixture_type = stage
            .fixture_type(type_id)
            .ok_or(ShowError::FixtureTypeNotOnStage {
                stage_id: stage.id,
                type_id,
            })?;
        check_instances(
            fixture.id,
            &fixture.capability_instances,
            &fixture_type.capability_ids(),
        )
    }

    /// The checks of the zones that need no stage.
    fn check_zones(&self) -> Result<(), ShowError> {
        unique(ObjectKind::Zone, self.zones.iter().map(|zone| zone.id))?;
        for zone in &self.zones {
            require_name(ObjectKind::Zone, zone.id, &zone.name)?;
        }
        Ok(())
    }

    /// At most one box per zone, and each a valid one.
    fn check_zone_boxes(&self, stage: &Stage) -> Result<(), ShowError> {
        let stage_id = stage.id;
        let mut drawn = HashSet::new();
        for zone_box in &stage.show_setup.zone_boxes {
            let zone_id = zone_box.zone_id;
            self.zone(zone_id)?;
            if !drawn.insert(zone_id) {
                return Err(ShowError::ZoneBoxTwice { stage_id, zone_id });
            }
            if !zone_box.stage_box().is_valid() {
                return Err(ShowError::ZoneBoxEdges { stage_id, zone_id });
            }
        }
        Ok(())
    }
}

/// A fixture has exactly one instance per capability of its type.
fn check_instances(
    fixture_id: Uuid,
    instances: &imbl::Vector<CapabilityInstance>,
    capability_ids: &[Uuid],
) -> Result<(), ShowError> {
    let mut seen = HashSet::new();
    for instance in instances {
        let capability_id = instance.capability_id;
        if !capability_ids.contains(&capability_id) {
            return Err(ShowError::ForeignCapability {
                fixture_id,
                capability_id,
            });
        }
        if !seen.insert(capability_id) {
            return Err(ShowError::CapabilityTwice {
                fixture_id,
                capability_id,
            });
        }
    }
    match capability_ids.iter().find(|id| !seen.contains(*id)) {
        Some(id) => Err(ShowError::MissingCapability {
            fixture_id,
            capability_id: *id,
        }),
        None => Ok(()),
    }
}

/// Which kind of group can hold each capability instance of the stage.
fn instance_kinds(stage: &Stage) -> HashMap<Uuid, HeldBy> {
    let mut kinds = HashMap::new();
    for fixture in &stage.fixtures {
        let Some(fixture_type) = stage.type_of(fixture) else {
            continue;
        };
        for instance in &fixture.capability_instances {
            if let Some(capability) = fixture_type.capability(instance.capability_id) {
                kinds.insert(instance.id, capability.held_by());
            }
        }
    }
    kinds
}

/// The instance exists on the stage and is of the group's kind.
fn check_instance(
    stage_id: Uuid,
    group: &Group,
    instance_id: Uuid,
    instances: &HashMap<Uuid, HeldBy>,
) -> Result<(), ShowError> {
    let group_id = group.id;
    let Some(kind) = instances.get(&instance_id) else {
        return Err(ShowError::NotOnStage {
            stage_id,
            group_id,
            instance_id,
        });
    };
    if *kind != group.group_type().holds_kind() {
        return Err(ShowError::GroupTypeMismatch {
            group_id,
            instance_id,
        });
    }
    Ok(())
}

fn check_grid(
    stage_id: Uuid,
    group: &Group,
    grid: &GroupGrid,
    instances: &HashMap<Uuid, HeldBy>,
) -> Result<(), ShowError> {
    let group_id = group.id;
    if grid.instances().next().is_none() {
        return Err(ShowError::EmptyGrid { stage_id, group_id });
    }
    let mut seen = HashSet::new();
    for (_, instance_id) in grid.instances() {
        check_instance(stage_id, group, instance_id, instances)?;
        if !seen.insert(instance_id) {
            return Err(ShowError::TwiceInGroup {
                group_id,
                instance_id,
            });
        }
    }
    check_scene_assignments(stage_id, group, grid)
}

/// The assignment sets something, and excludes each capability at most once. The excluded ones need
/// not lie in the zone, because its box may move.
fn check_zone_assignment(
    stage_id: Uuid,
    group: &Group,
    zone: &ZoneGroupAssignment,
    instances: &HashMap<Uuid, HeldBy>,
) -> Result<(), ShowError> {
    let group_id = group.id;
    if !zone.says_something() {
        return Err(ShowError::EmptyZoneAssignment { stage_id, group_id });
    }
    let mut seen = HashSet::new();
    for instance_id in &zone.excluded {
        let instance_id = *instance_id;
        check_instance(stage_id, group, instance_id, instances)?;
        if !seen.insert(instance_id) {
            return Err(ShowError::ExcludedTwice {
                stage_id,
                group_id,
                instance_id,
            });
        }
    }
    Ok(())
}

fn check_scene_assignments(
    stage_id: Uuid,
    group: &Group,
    grid: &GroupGrid,
) -> Result<(), ShowError> {
    let group_id = group.id;
    if grid.scene_assignments.is_empty() {
        return Ok(());
    }
    if group.group_type() != GroupType::Scene {
        return Err(ShowError::AssignmentOutsideSceneGroup { stage_id, group_id });
    }
    let scenes = group.scenes();
    for (instance_id, by_scene) in &grid.scene_assignments {
        let instance_id = *instance_id;
        if !grid.contains(instance_id) {
            return Err(ShowError::AssignmentOutsideGrid {
                stage_id,
                group_id,
                instance_id,
            });
        }
        if by_scene.is_empty() {
            return Err(ShowError::AssignmentWithoutScene {
                stage_id,
                group_id,
                instance_id,
            });
        }
        if let Some(scene_id) = by_scene
            .keys()
            .find(|scene_id| !scenes.iter().any(|scene| scene.id == **scene_id))
        {
            return Err(ShowError::AssignmentOfUnknownScene {
                stage_id,
                group_id,
                scene_id: *scene_id,
            });
        }
    }
    Ok(())
}

fn check_cue_names(program: &Program) -> Result<(), ShowError> {
    let program_id = program.id;
    if program.cue_names.len() > Track::MAX_PERFORM_ROWS {
        return Err(ShowError::TooManyCueNames { program_id });
    }
    if program.cue_names.last().is_some_and(Option::is_none) {
        return Err(ShowError::TrailingUnnamedCue { program_id });
    }
    match program
        .cue_names
        .iter()
        .position(|name| name.as_ref().is_some_and(|name| name.trim().is_empty()))
    {
        Some(row) => Err(ShowError::EmptyCueName { program_id, row }),
        None => Ok(()),
    }
}

/// The arranged clips lie in the program without overlap, and the perform rows end with a clip.
fn check_clip_places(track: &Track) -> Result<(), ShowError> {
    for placed in &track.arrangement_clips {
        placed.check().map_err(|error| ShowError::Clip {
            track_id: track.id,
            clip_id: placed.clip.id,
            error,
        })?;
    }
    if track.perform_clips.len() > Track::MAX_PERFORM_ROWS {
        return Err(ShowError::TooManyPerformRows { track_id: track.id });
    }
    if track.perform_clips.last().is_some_and(Option::is_none) {
        return Err(ShowError::TrailingEmptyPerformRow { track_id: track.id });
    }
    let mut by_start: Vec<&ArrangedClip> = track.arrangement_clips.iter().collect();
    by_start.sort_by(|left, right| left.start.total_cmp(&right.start));
    for pair in by_start.windows(2) {
        if pair[1].start < pair[0].end() {
            return Err(ShowError::ClipsOverlap {
                track_id: track.id,
                first: pair[0].clip.id,
                second: pair[1].clip.id,
            });
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::test_shows::*;
    use crate::model::LevelPlay;

    #[test]
    fn a_clip_a_grid_and_a_fixture_type_must_point_at_something_real() {
        let missing = Uuid::from_u128(99);
        let blank = Show::blank(Uuid::from_u128(10), PROGRAM, STAGE, &mut Uuid::new_v4);
        let track_id = dim_track(&blank);
        assert_eq!(
            blank.edited(ShowEdit::PlaceClip {
                track_id,
                placed: arranged(Uuid::from_u128(6), 0.0, 16.0)
            }),
            Err(ShowError::NotFound {
                kind: ObjectKind::Effect,
                id: EFFECT,
            })
        );
        let show = show();
        assert_eq!(
            show.clone().put_grid(Uuid::from_u128(3), vec![missing]),
            Err(ShowError::NotFound {
                kind: ObjectKind::Group,
                id: Uuid::from_u128(3),
            })
        );
        assert_eq!(
            show.edited(ShowEdit::PutGroup(group(Uuid::from_u128(3))))
                .expect("group")
                .put_grid(Uuid::from_u128(3), vec![missing]),
            Err(ShowError::NotOnStage {
                stage_id: STAGE,
                group_id: Uuid::from_u128(3),
                instance_id: missing,
            })
        );
    }

    #[test]
    fn a_group_keeps_and_holds_only_its_type_and_its_track_plays_only_effects_of_that_type() {
        let type_id = Uuid::from_u128(6);
        let capability_id = dim_of(type_id);
        let (cap, group_id) = (Uuid::from_u128(8), Uuid::from_u128(3));
        let colors = Group {
            name: "Colors".into(),
            content: GroupContent::Color {
                mix: GroupMix::NEUTRAL,
            },
            ..group(group_id)
        };
        let show = show()
            .with_type(STAGE, dimmer_type(type_id))
            .with_fixture(
                STAGE,
                fixture(Uuid::from_u128(9), type_id, cap, capability_id),
            )
            .edited(ShowEdit::PutGroup(colors.clone()))
            .expect("empty");
        assert_eq!(
            show.clone().put_grid(group_id, vec![cap]),
            Err(ShowError::GroupTypeMismatch {
                group_id,
                instance_id: cap,
            })
        );
        // A Scene group holds Generic capabilities, so no Dim.
        let scenes = Uuid::from_u128(4);
        let with_scenes = show
            .clone()
            .edited(ShowEdit::PutGroup(Group {
                content: GroupContent::Scene { scenes: Vec::new() },
                ..group(scenes)
            }))
            .expect("scene group");
        assert_eq!(
            with_scenes.put_grid(scenes, vec![cap]),
            Err(ShowError::GroupTypeMismatch {
                group_id: scenes,
                instance_id: cap,
            })
        );
        let dims = Group {
            content: GroupContent::Dim {
                mix: GroupMix::NEUTRAL,
            },
            ..colors
        };
        assert_eq!(
            show.clone().edited(ShowEdit::PutGroup(dims)),
            Err(ShowError::GroupTypeChanged(group_id))
        );
        let track_id = track_of_group(&show, group_id).id;
        let clip_id = Uuid::from_u128(6);
        assert_eq!(
            show.clone().edited(ShowEdit::PlaceClip {
                track_id,
                placed: arranged(clip_id, 0.0, 16.0)
            }),
            Err(ShowError::ClipContentType {
                clip_id,
                content: WrongContent::EffectOfAnotherType,
                group_type: crate::model::GroupType::Color,
            })
        );
        let wash = Uuid::from_u128(2);
        let mut lightened = arranged(clip_id, 0.0, 16.0);
        lightened.clip.content = ClipContent::Effect(ClipEffect {
            effect_id: wash,
            mode: Mode::Point {},
            blend: ParameterSetting::Value(Percent::ONE),
            parameters: HashMap::new(),
        });
        lightened.clip.blend_mode = BlendMode::Lighten;
        let show = show
            .edited(ShowEdit::PutEffect(Effect::new(
                wash,
                "Wash".into(),
                EffectType::Color,
            )))
            .expect("wash");
        assert_eq!(
            show.clone().edited(ShowEdit::PlaceClip {
                track_id,
                placed: lightened.clone()
            }),
            Err(ShowError::BlendModeType {
                clip_id,
                blend_mode: BlendMode::Lighten,
                group_type: crate::model::GroupType::Color,
            })
        );
        lightened.clip.blend_mode = BlendMode::Additive;
        assert!(
            show.edited(ShowEdit::PlaceClip {
                track_id,
                placed: lightened
            })
            .is_ok()
        );
    }

    #[test]
    fn a_fixture_type_must_hold_together_and_a_pose_must_be_finite() {
        let type_id = Uuid::from_u128(6);
        let capability_id = dim_of(type_id);
        let mut fixture_type = dimmer_type(type_id);
        if let crate::model::CapabilityBody::Dim(LevelPlay { range, .. }) =
            &mut fixture_type.capabilities[0].body
        {
            range.dmx_to = 256;
        }
        assert_eq!(
            show().edited(ShowEdit::PutFixtureType {
                stage_id: STAGE,
                fixture_type: fixture_type.clone()
            }),
            Err(ShowError::FixtureType {
                type_id,
                error: FixtureTypeError::ValueBeyondResolution {
                    capability_id,
                    full: 255,
                },
            })
        );
        let mut placed = fixture(
            Uuid::from_u128(9),
            type_id,
            Uuid::from_u128(8),
            capability_id,
        );
        placed.x = f64::NAN;
        assert_eq!(
            show()
                .with_type(STAGE, dimmer_type(type_id))
                .edited(ShowEdit::PatchFixture {
                    stage_id: STAGE,
                    imported_type: None,
                    fixture: placed
                }),
            Err(ShowError::NotFinite {
                kind: ObjectKind::Fixture,
                id: Uuid::from_u128(9),
            })
        );
    }

    #[test]
    fn two_fixtures_of_a_stage_cannot_share_a_number() {
        let type_id = Uuid::from_u128(6);
        let capability_id = dim_of(type_id);
        let show = show().with_type(STAGE, dimmer_type(type_id)).with_fixture(
            STAGE,
            fixture(
                Uuid::from_u128(9),
                type_id,
                Uuid::from_u128(8),
                capability_id,
            ),
        );
        let mut second = fixture(
            Uuid::from_u128(11),
            type_id,
            Uuid::from_u128(12),
            capability_id,
        );
        assert_eq!(
            show.clone().edited(ShowEdit::PatchFixture {
                stage_id: STAGE,
                imported_type: None,
                fixture: second.clone()
            }),
            Err(ShowError::FixtureNumberTwice {
                number: FixtureNumber::FIRST,
                first: Uuid::from_u128(9),
                second: second.id,
            })
        );
        second.number = FixtureNumber::try_from(2).expect("number");
        let show = show.with_fixture(STAGE, second.clone());
        // The first fixture takes the number of the second; the error names both.
        let mut stage = show.stage(STAGE).expect("stage").clone();
        stage
            .fixtures
            .iter_mut()
            .find(|fixture| fixture.id == Uuid::from_u128(9))
            .expect("first")
            .number = second.number;
        assert_eq!(
            show.edited(ShowEdit::PutStage(stage)),
            Err(ShowError::FixtureNumberTwice {
                number: second.number,
                first: Uuid::from_u128(9),
                second: second.id,
            })
        );
    }

    #[test]
    fn a_show_holds_at_most_64_groups() {
        let with_groups = |count: u128| {
            (0..count).try_fold(show(), |show, n| {
                show.edited(ShowEdit::PutGroup(group(Uuid::from_u128(100 + n))))
            })
        };
        // The three groups of a new show count too.
        assert!(with_groups(61).is_ok());
        assert_eq!(with_groups(62), Err(ShowError::TooManyGroups { max: 64 }));
    }

    #[test]
    fn only_a_dim_color_or_motion_group_holds_a_zone_and_only_one_of_the_show() {
        let group_id = Uuid::from_u128(3);
        for content in [
            GroupContent::Generic {
                mix: GroupMix::NEUTRAL,
            },
            GroupContent::Scene { scenes: Vec::new() },
        ] {
            let group_type = content.group_type();
            let of_generic_capabilities = Group {
                content,
                ..group_of_all(group_id)
            };
            assert_eq!(
                show().edited(ShowEdit::PutGroup(of_generic_capabilities)),
                Err(ShowError::ZoneOfGenericCapabilities {
                    group_id,
                    group_type,
                })
            );
        }
        let unknown = Uuid::from_u128(77);
        assert_eq!(
            show().edited(ShowEdit::PutGroup(zone_group(group_id, unknown))),
            Err(ShowError::NotFound {
                kind: ObjectKind::Zone,
                id: unknown,
            })
        );
        let masked = Group {
            holds: GroupHolds::Zone {
                zone_id: None,
                mask: Some(mask()),
            },
            ..group(group_id)
        };
        assert!(show().edited(ShowEdit::PutGroup(masked)).is_ok());
    }

    #[test]
    fn a_file_names_each_zone_once_held_by_a_group_or_not() {
        let floor_id = Uuid::from_u128(70);
        let stored = |zones: serde_json::Value| {
            let mut stored = serde_json::to_value(show()).unwrap();
            stored["zones"] = zones;
            serde_json::from_value::<Show>(stored).map_err(|error| error.to_string())
        };
        let floor = serde_json::to_value(zone(floor_id)).unwrap();
        assert!(stored(serde_json::json!([])).is_ok());
        assert!(stored(serde_json::json!([floor])).is_ok());
        assert!(stored(serde_json::json!([floor, floor])).is_err());
    }

    #[test]
    fn a_clip_runs_along_the_axes_of_what_its_group_holds() {
        let grid_group = Uuid::from_u128(3);
        let mut line = Effect::new(EFFECT, "Look".into(), EffectType::Dim);
        line.apply(crate::model::EffectEdit::SetForm {
            form: crate::model::Form::Line,
        })
        .expect("line");
        let show = show()
            .edited(ShowEdit::PutEffect(line))
            .and_then(|show| show.edited(ShowEdit::PutGroup(group(grid_group))))
            .expect("show");
        let along = |track_id: Uuid, axis| {
            let mut placed = arranged(Uuid::from_u128(6), 0.0, 16.0);
            placed.clip.content = ClipContent::Effect(ClipEffect {
                effect_id: EFFECT,
                mode: Mode::Line {
                    x: crate::model::ModeAxis {
                        axis,
                        direction: crate::model::Direction::Forward,
                    },
                },
                blend: ParameterSetting::Value(Percent::ONE),
                parameters: HashMap::new(),
            });
            show.clone()
                .edited(ShowEdit::PlaceClip { track_id, placed })
        };
        use crate::model::{Axis, HoldsKind};
        let in_zone = dim_track(&show);
        let on_grid = track_of_group(&show, grid_group).id;
        let wrong = |held| {
            Err(ShowError::ClipAxisSource {
                clip_id: Uuid::from_u128(6),
                held,
            })
        };
        for axis in [Axis::Width, Axis::Depth, Axis::Height] {
            assert!(along(in_zone, axis).is_ok());
            assert_eq!(along(on_grid, axis), wrong(HoldsKind::Grid));
        }
        for axis in [Axis::Column, Axis::Row] {
            assert!(along(on_grid, axis).is_ok());
            assert_eq!(along(in_zone, axis), wrong(HoldsKind::Zone));
        }
    }

    #[test]
    fn a_stage_sets_for_a_group_what_the_group_holds_and_leaves_each_group_out_once() {
        let type_id = Uuid::from_u128(6);
        let (dim, other_dim) = (Uuid::from_u128(8), Uuid::from_u128(18));
        let grid_group = Uuid::from_u128(3);
        let second = Fixture {
            number: FixtureNumber::try_from(2).expect("number"),
            ..fixture(Uuid::from_u128(19), type_id, other_dim, dim_of(type_id))
        };
        let show = show()
            .edited(ShowEdit::PutFixtureType {
                stage_id: STAGE,
                fixture_type: dimmer_type(type_id),
            })
            .and_then(|show| {
                let first = fixture(Uuid::from_u128(9), type_id, dim, dim_of(type_id));
                show.edited(ShowEdit::PatchFixture {
                    stage_id: STAGE,
                    imported_type: None,
                    fixture: first,
                })
            })
            .and_then(|show| {
                show.edited(ShowEdit::PatchFixture {
                    stage_id: STAGE,
                    imported_type: None,
                    fixture: second,
                })
            })
            .and_then(|show| show.edited(ShowEdit::PutGroup(group(grid_group))))
            .expect("show");
        let all_dim = all_group(&show, GroupType::Dim).id;
        let all_color = all_group(&show, GroupType::Color).id;
        let all_motion = all_group(&show, GroupType::Motion).id;
        let excluding = |group_id, excluded: &[Uuid]| {
            GroupAssignment::Zone(ZoneGroupAssignment {
                group_id,
                excluded: excluded.iter().copied().collect(),
                invert: None,
            })
        };
        let with = |assignments: Vec<GroupAssignment>| {
            show.clone()
                .on_stage(|stage| stage.show_setup.group_assignments = assignments.into())
        };
        assert!(with(vec![excluding(all_dim, &[dim, other_dim])]).is_ok());
        let unlike = |assigned, held| {
            let (stage_id, group_id) = (
                STAGE,
                if assigned == crate::model::HoldsKind::Grid {
                    all_dim
                } else {
                    grid_group
                },
            );
            Err(ShowError::AssignmentUnlikeGroup {
                stage_id,
                group_id,
                assigned,
                held,
            })
        };
        use crate::model::HoldsKind::{Grid, Zone as InZone};
        assert_eq!(
            with(vec![GroupAssignment::Grid(grid(all_dim, vec![dim]))]),
            unlike(Grid, InZone)
        );
        assert_eq!(
            with(vec![excluding(grid_group, &[dim])]),
            unlike(InZone, Grid)
        );
        assert_eq!(
            with(vec![excluding(all_dim, &[])]),
            Err(ShowError::EmptyZoneAssignment {
                stage_id: STAGE,
                group_id: all_dim,
            })
        );
        assert_eq!(
            with(vec![excluding(all_dim, &[dim, dim])]),
            Err(ShowError::ExcludedTwice {
                stage_id: STAGE,
                group_id: all_dim,
                instance_id: dim,
            })
        );
        assert_eq!(
            with(vec![
                excluding(all_dim, &[dim]),
                excluding(all_dim, &[other_dim])
            ]),
            Err(ShowError::AssignedTwice {
                stage_id: STAGE,
                group_id: all_dim,
            })
        );
        assert_eq!(
            with(vec![excluding(all_color, &[dim])]),
            Err(ShowError::GroupTypeMismatch {
                group_id: all_color,
                instance_id: dim,
            })
        );
        let missing = Uuid::from_u128(99);
        assert_eq!(
            with(vec![excluding(all_dim, &[missing])]),
            Err(ShowError::NotOnStage {
                stage_id: STAGE,
                group_id: all_dim,
                instance_id: missing,
            })
        );
        // An invert alone is enough, on a motion group with `fullTravel`.
        let inverted = |group_id| {
            GroupAssignment::Zone(ZoneGroupAssignment {
                group_id,
                excluded: Vector::new(),
                invert: Some(crate::model::MotionInvert {
                    pan: true,
                    ..crate::model::MotionInvert::NONE
                }),
            })
        };
        assert_eq!(
            with(vec![inverted(all_motion)]),
            Err(ShowError::InvertUnlikeMotion {
                stage_id: STAGE,
                group_id: all_motion,
            })
        );
        let raw = Group {
            content: GroupContent::Motion {
                motion_mapping: crate::model::MotionMapping::FullTravel,
                mix: GroupMix::NEUTRAL,
            },
            ..all_group(&show, GroupType::Motion).clone()
        };
        let raw = show
            .clone()
            .edited(ShowEdit::PutGroup(raw))
            .expect("full travel");
        let turned = raw
            .on_stage(|stage| stage.put_group_assignment(inverted(all_motion)))
            .expect("invert");
        // Real degrees need no invert, so the assignment goes.
        let real = turned
            .edited(ShowEdit::PutGroup(
                all_group(&show, GroupType::Motion).clone(),
            ))
            .expect("real degrees");
        assert_eq!(
            real.stage(STAGE)
                .expect("stage")
                .group_assignment(all_motion),
            None
        );

        let leaving_out = |groups: Vec<Uuid>| {
            show.clone()
                .on_stage(|stage| stage.show_setup.groups_left_out = groups.into())
        };
        assert!(leaving_out(vec![grid_group, all_dim]).is_ok());
        assert_eq!(
            leaving_out(vec![grid_group, grid_group]),
            Err(ShowError::LeftOutTwice {
                stage_id: STAGE,
                group_id: grid_group,
            })
        );
        assert_eq!(
            leaving_out(vec![missing]),
            Err(ShowError::NotFound {
                kind: ObjectKind::Group,
                id: missing,
            })
        );
        let removed = leaving_out(vec![grid_group])
            .and_then(|show| show.edited(ShowEdit::RemoveGroup { id: grid_group }))
            .expect("removed");
        assert!(
            removed
                .stage(STAGE)
                .expect("stage")
                .show_setup
                .groups_left_out
                .is_empty()
        );
    }

    #[test]
    fn a_fixture_stands_inside_its_stage_and_the_stage_cannot_shrink_past_it() {
        let type_id = Uuid::from_u128(6);
        let capability_id = dim_of(type_id);
        let placed = |x, y, z| {
            let mut fixture = fixture(
                Uuid::from_u128(9),
                type_id,
                Uuid::from_u128(8),
                capability_id,
            );
            (fixture.x, fixture.y, fixture.z) = (x, y, z);
            fixture
        };
        let show = show().with_type(STAGE, dimmer_type(type_id));
        let outside = Err(ShowError::OutsideStage {
            stage_id: STAGE,
            number: FixtureNumber::FIRST,
        });
        // The blank stage is 6 x 4 x 4 m: x and y from its center, z from the floor.
        for (x, y, z) in [
            (3.1, 0.0, 0.0),
            (0.0, -2.1, 0.0),
            (0.0, 0.0, -0.1),
            (0.0, 0.0, 4.1),
        ] {
            assert_eq!(
                show.clone().edited(ShowEdit::PatchFixture {
                    stage_id: STAGE,
                    imported_type: None,
                    fixture: placed(x, y, z)
                }),
                outside
            );
        }
        let at_the_edge = show.with_fixture(STAGE, placed(3.0, -2.0, 4.0));
        let mut narrow = at_the_edge.stage(STAGE).expect("stage").clone();
        narrow.width = StageSize::new(5.0).expect("meters");
        assert_eq!(at_the_edge.edited(ShowEdit::PutStage(narrow)), outside);
    }

    #[test]
    fn a_fixture_is_patched_in_a_universe_of_its_stage_and_the_stage_keeps_that_universe() {
        let type_id = Uuid::from_u128(6);
        let patched_in = |universe| {
            let mut fixture = fixture(
                Uuid::from_u128(9),
                type_id,
                Uuid::from_u128(8),
                dim_of(type_id),
            );
            fixture.start_address.universe = UniverseNumber::try_from(universe).expect("universe");
            fixture
        };
        let stage_universes = |universes: &[i32]| {
            let numbers: Vec<_> = universes
                .iter()
                .map(|universe| UniverseNumber::try_from(*universe).expect("universe"))
                .collect();
            StageUniverses::try_from(numbers).expect("universes")
        };
        let with_universes = |show: &Show, universes: &[i32]| {
            let mut stage = show.stage(STAGE).expect("stage").clone();
            stage.universes = stage_universes(universes);
            show.clone().edited(ShowEdit::PutStage(stage))
        };
        let not_on_stage = |universe, universes: &[i32]| {
            Err(ShowError::UniverseNotOnStage {
                stage_id: STAGE,
                number: FixtureNumber::FIRST,
                universe: UniverseNumber::try_from(universe).expect("universe"),
                universes: stage_universes(universes),
            })
        };
        let show = show().with_type(STAGE, dimmer_type(type_id));
        // The blank stage only has universe 1.
        assert_eq!(
            show.clone().edited(ShowEdit::PatchFixture {
                stage_id: STAGE,
                imported_type: None,
                fixture: patched_in(2)
            }),
            not_on_stage(2, &[1])
        );
        // Universe 5 is none of 1, 3 and 7.
        let gapped = with_universes(&show, &[1, 3, 7]).expect("three universes");
        assert_eq!(
            gapped.clone().edited(ShowEdit::PatchFixture {
                stage_id: STAGE,
                imported_type: None,
                fixture: patched_in(5)
            }),
            not_on_stage(5, &[1, 3, 7])
        );
        let show = gapped.with_fixture(STAGE, patched_in(3));
        // A universe with a fixture in it cannot go, an empty one can.
        assert_eq!(with_universes(&show, &[1, 7]), not_on_stage(3, &[1, 7]));
        assert_eq!(
            with_universes(&show, &[1, 7])
                .map(|_| ())
                .unwrap_err()
                .to_string(),
            format!("Fixture 1 is patched in universe 3, but stage {STAGE} has universes 1 and 7.")
        );
        assert!(with_universes(&show, &[3]).is_ok());
        assert!(with_universes(&show, &[2, 3, 9]).is_ok());
    }

    #[test]
    fn a_name_of_only_spaces_is_empty() {
        assert_eq!(
            show().edited(ShowEdit::PutEffect(Effect::new(
                EFFECT,
                "   ".into(),
                EffectType::Dim
            ))),
            Err(ShowError::Effect {
                effect_id: EFFECT,
                error: EffectError::EmptyName,
            })
        );
        let show = show();
        let mut program = program_of(&show);
        program.name = " ".into();
        assert_eq!(
            show.edited(ShowEdit::PutProgram(program)),
            Err(ShowError::EmptyName {
                kind: ObjectKind::Program,
                id: PROGRAM,
            })
        );
    }
    #[test]
    fn a_stage_draws_one_box_per_zone_of_the_show_with_edges_from_smaller_to_greater() {
        let show = show_with_dimmers();
        let with = |boxes: Vec<ZoneBox>| {
            show.clone()
                .on_stage(|stage| stage.show_setup.zone_boxes = boxes.into())
        };
        assert!(with(vec![floor_box(0.0, 0.0)]).is_ok(), "a box may be flat");
        assert_eq!(
            with(vec![floor_box(1.0, 0.0)]),
            Err(ShowError::ZoneBoxEdges {
                stage_id: STAGE,
                zone_id: FLOOR
            })
        );
        assert!(with(vec![floor_box(f64::NAN, 0.0)]).is_err());
        assert_eq!(
            with(vec![floor_box(0.0, 1.0), floor_box(2.0, 3.0)]),
            Err(ShowError::ZoneBoxTwice {
                stage_id: STAGE,
                zone_id: FLOOR
            })
        );
        let unknown = Uuid::from_u128(77);
        assert_eq!(
            with(vec![ZoneBox {
                zone_id: unknown,
                ..floor_box(0.0, 1.0)
            }]),
            Err(ShowError::NotFound {
                kind: ObjectKind::Zone,
                id: unknown
            })
        );
    }
}
