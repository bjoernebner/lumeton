//! The shows that the model tests start from, with short ways to change them.

pub(crate) use super::super::{AddedClip, ObjectKind, Show, ShowEdit, ShowError, WrongContent};
pub(crate) use super::edit::{ClipPlace, FixtureCopy, NewClipContent, ZoneBoxItem};
pub(crate) use crate::dmx::{DmxAddress, PatchAddress, StageUniverses, UniverseNumber};
pub(crate) use crate::model::effect::{Effect, EffectError, EffectType};
pub(crate) use crate::model::fixture::{CapabilityInstance, Fixture, FixtureNumber};
pub(crate) use crate::model::fixture_type::{
    FixtureType, FixtureTypeError, test_types,
    test_types::{color_of, dim_of},
};
pub(crate) use crate::model::group::{Group, GroupContent, GroupHolds, GroupType};
pub(crate) use crate::model::group_assignment::{GroupAssignment, GroupGrid, ZoneGroupAssignment};
pub(crate) use crate::model::mask::{Mask, MaskShape};
pub(crate) use crate::model::mixer::GroupMix;
pub(crate) use crate::model::track::Track;
pub(crate) use crate::model::zone::{StageBox, StagePoint, Zone, ZoneAxis, ZoneBox};
pub(crate) use crate::model::{AccentColor, Program};
pub(crate) use crate::model::{
    ArrangedClip, Automation, BlendMode, Clip, ClipContent, ClipEffect, ClipParameter, ClipScene,
    FixedValue, Mode, ParameterSetting, PerformClip, PlayMode, Scene,
};
pub(crate) use crate::model::{Stage, StageSize};
pub(crate) use crate::value::{AutomationKey, DmxValue, Percent, Segment};
pub(crate) use imbl::{HashMap, Vector};
pub(crate) use uuid::Uuid;

pub(crate) use crate::dmx::{ColorSpace, MixerColor};

use super::GroupsOnStage;
pub(crate) use crate::model::{
    Axis, Capability, CapabilityBody, Direction, EffectEdit, FixtureTypeEdit, Form, HoldsKind,
    ModeAxis, PinValue,
};

pub(crate) const EFFECT: Uuid = Uuid::from_u128(1);
pub(crate) const PROGRAM: Uuid = Uuid::from_u128(11);
/// The only stage of `show()`.
pub(crate) const STAGE: Uuid = Uuid::from_u128(900);
pub(crate) fn show() -> Show {
    Show::blank(Uuid::from_u128(10), PROGRAM, STAGE, &mut Uuid::new_v4)
        .edited(ShowEdit::PutEffect(Effect::new(
            EFFECT,
            "Look".into(),
            EffectType::Dim,
        )))
        .expect("effect")
}
/// The first group of this type.
pub(crate) fn all_group(show: &Show, group_type: GroupType) -> &Group {
    show.groups()
        .iter()
        .find(|group| group.holds == GroupHolds::ALL && group.group_type() == group_type)
        .expect("group that holds the zone All")
}
/// The track of `All Dim`.
pub(crate) fn dim_track(show: &Show) -> Uuid {
    track_of_group(show, all_group(show, GroupType::Dim).id).id
}
pub(crate) fn track_of_group(show: &Show, group_id: Uuid) -> &Track {
    show.tracks()
        .find(|track| track.group_id == group_id)
        .expect("track")
}
/// Plays `EFFECT`, a point effect without parameters.
pub(crate) fn clip(id: Uuid) -> Clip {
    Clip {
        id,
        name: "Look".to_owned(),
        length: 16.0,
        offset: 0.0,
        fade_in: 0.0,
        fade_out: 0.0,
        blend_mode: BlendMode::Override,
        content: ClipContent::Effect(ClipEffect {
            effect_id: EFFECT,
            mode: Mode::Point {},
            blend: ParameterSetting::Value(Percent::ONE),
            parameters: HashMap::new(),
        }),
    }
}
pub(crate) fn arranged(id: Uuid, start: f64, length: f64) -> ArrangedClip {
    let mut clip = clip(id);
    clip.length = length;
    ArrangedClip { start, clip }
}
pub(crate) fn looping(clip: Clip) -> PerformClip {
    PerformClip {
        play: PlayMode::Loop,
        clip,
    }
}
pub(crate) fn track_of(show: &Show, id: Uuid) -> &Track {
    show.tracks().find(|track| track.id == id).expect("track")
}
pub(crate) fn clip_of(show: &Show, id: Uuid) -> &Clip {
    show.clips().find(|clip| clip.id == id).expect("clip")
}
pub(crate) fn parameters_of(clip: &Clip) -> &HashMap<Uuid, ClipParameter> {
    match &clip.content {
        ClipContent::Effect(played) => &played.parameters,
        ClipContent::Scene(_) => panic!("the clip picks a scene"),
    }
}
/// The only program of `show()`.
pub(crate) fn program_of(show: &Show) -> Program {
    show.program(PROGRAM).expect("program").clone()
}
/// Changes a track of the only program.
pub(crate) fn put_track(
    show: Show,
    track_id: Uuid,
    change: impl FnOnce(&mut Track),
) -> Result<Show, ShowError> {
    let mut program = program_of(&show);
    let track = program
        .tracks
        .iter_mut()
        .find(|track| track.id == track_id)
        .expect("track");
    change(track);
    show.edited(ShowEdit::PutProgram(program))
}
pub(crate) fn dimmer_type(type_id: Uuid) -> FixtureType {
    test_types::dimmer_type(type_id, "Dimmer")
}
/// The gobo wheel of `dimmer_and_gobo_type`.
pub(crate) const GOBO_WHEEL: Uuid = Uuid::from_u128(0x60b0);
/// A dimmer and a gobo wheel, each on a channel of its own.
pub(crate) fn dimmer_and_gobo_type(type_id: Uuid) -> FixtureType {
    let mut fixture_type = dimmer_type(type_id);
    test_types::add_custom(&mut fixture_type, GOBO_WHEEL, "Gobo");
    fixture_type
}
/// The instance on the first fixture of the stage.
pub(crate) fn capability_instance_of(show: &Show, capability_id: Uuid) -> Uuid {
    let mut instances = fixtures_of(show)[0].capability_instances.iter();
    instances
        .find(|instance| instance.capability_id == capability_id)
        .expect("capability instance")
        .id
}
/// Adds a red mixer color.
pub(crate) fn add_color(fixture_type: &mut FixtureType) {
    test_types::add_mixer(fixture_type, &[crate::dmx::MixerColor::Red]);
}
/// `capability_id` gets `instance_id`, the others get ids counted from it.
pub(crate) fn instances_of(
    fixture_type: &FixtureType,
    instance_id: Uuid,
    capability_id: Uuid,
) -> Vector<CapabilityInstance> {
    (1_u128..)
        .zip(fixture_type.capability_ids())
        .map(|(number, id)| CapabilityInstance {
            id: if id == capability_id {
                instance_id
            } else {
                Uuid::from_u128(instance_id.as_u128() + (number << 32))
            },
            capability_id: id,
        })
        .collect()
}
pub(crate) fn fixture(id: Uuid, type_id: Uuid, instance_id: Uuid, capability_id: Uuid) -> Fixture {
    Fixture {
        id,
        number: FixtureNumber::FIRST,
        fixture_type_id: Some(type_id),
        start_address: PatchAddress::FIRST,
        x: 0.0,
        y: 0.0,
        z: 0.0,
        rotation_x_deg: 0.0,
        rotation_y_deg: 0.0,
        rotation_z_deg: 0.0,
        capability_instances: instances_of(&dimmer_type(type_id), instance_id, capability_id),
    }
}
/// A Dim group with a grid.
pub(crate) fn group(id: Uuid) -> Group {
    Group {
        id,
        name: "Spots".into(),
        color: AccentColor::Cyan,
        muted: false,
        soloed: false,
        holds: GroupHolds::Grid {},
        content: GroupContent::Dim {
            mix: GroupMix::NEUTRAL,
        },
    }
}
/// A Dim group with the zone `All`.
pub(crate) fn group_of_all(id: Uuid) -> Group {
    Group {
        holds: GroupHolds::ALL,
        ..group(id)
    }
}
/// A Dim group with the zone.
pub(crate) fn zone_group(id: Uuid, zone_id: Uuid) -> Group {
    Group {
        holds: GroupHolds::Zone {
            zone_id: Some(zone_id),
            mask: None,
        },
        ..group(id)
    }
}
/// The zone `Floor`.
pub(crate) fn zone(id: Uuid) -> Zone {
    Zone {
        id,
        name: "Floor".into(),
    }
}
/// One row.
pub(crate) fn grid(group_id: Uuid, instances: Vec<Uuid>) -> GroupGrid {
    let columns = instances.len() as u32;
    GroupGrid::new(group_id, columns, 1, instances.into_iter().map(Some)).expect("grid")
}
pub(crate) fn fixtures_of(show: &Show) -> &Vector<Fixture> {
    &show.stage(STAGE).expect("stage").fixtures
}
pub(crate) fn grids_of(show: &Show) -> Vec<&GroupGrid> {
    show.stage(STAGE)
        .expect("stage")
        .show_setup
        .group_assignments
        .iter()
        .filter_map(|set| match set {
            GroupAssignment::Grid(grid) => Some(grid),
            GroupAssignment::Zone(_) => None,
        })
        .collect()
}
/// Edits the only stage of `show()`.
pub(crate) trait OnStage {
    /// Replaces the grid; without instances the group is empty.
    fn put_grid(self, group_id: Uuid, instances: Vec<Uuid>) -> Result<Show, ShowError>;
    fn on_stage(self, change: impl FnOnce(&mut Stage)) -> Result<Show, ShowError>;
}
impl OnStage for Show {
    fn on_stage(self, change: impl FnOnce(&mut Stage)) -> Result<Show, ShowError> {
        let mut stage = self.stage(STAGE)?.clone();
        change(&mut stage);
        self.edited(ShowEdit::PutStage(stage))
    }

    fn put_grid(self, group_id: Uuid, instances: Vec<Uuid>) -> Result<Show, ShowError> {
        let mut stage = self.stage(STAGE)?.clone();
        stage.drop_group_assignment(group_id);
        if !instances.is_empty() {
            stage.put_group_assignment(GroupAssignment::Grid(grid(group_id, instances)));
        }
        self.edited(ShowEdit::PutStage(stage))
    }
}
/// Rises from left to right.
pub(crate) fn mask() -> Mask {
    Mask {
        axis: ZoneAxis::Width,
        shape: MaskShape::Linear,
        reverse: false,
    }
}

pub(crate) const CLIP: Uuid = Uuid::from_u128(6);
pub(crate) const STARS: Uuid = Uuid::from_u128(71);

pub(crate) const CALM: Uuid = Uuid::from_u128(72);

pub(crate) const GOBO: Uuid = Uuid::from_u128(3);

/// `show()` with a clip on the track of `All Dim`.
pub(crate) fn show_with_clip() -> (Show, Uuid) {
    let show = show();
    let track_id = dim_track(&show);
    let show = show
        .edited(ShowEdit::PlaceClip {
            track_id,
            placed: arranged(CLIP, 0.0, 16.0),
        })
        .expect("clip");
    (show, track_id)
}

pub(crate) fn mode_of(show: &Show, clip_id: Uuid) -> Mode {
    clip_of(show, clip_id).mode()
}

/// `show()` with two dimmers on its stage and one on a second stage. Returns the Dim instances per
/// stage.
pub(crate) fn show_with_dimmers_on_two_stages() -> (Show, Uuid, [Vec<Uuid>; 2]) {
    let type_id = Uuid::from_u128(6);
    let second_stage = Uuid::from_u128(901);
    let dimmer = |type_id: Uuid, number: u128, start: i32| Fixture {
        number: FixtureNumber::try_from(start).expect("number"),
        start_address: PatchAddress {
            universe: UniverseNumber::FIRST,
            address: DmxAddress::try_from(start).expect("address"),
        },
        ..fixture(
            Uuid::from_u128(40 + number),
            type_id,
            Uuid::from_u128(50 + number),
            dim_of(type_id),
        )
    };
    let second_type = Uuid::from_u128(16);
    let mut stage = Stage::blank(second_stage);
    stage.fixture_types.push_back(dimmer_type(second_type));
    stage.fixtures.push_back(dimmer(second_type, 3, 1));
    let show = show()
        .edited(ShowEdit::PutFixtureType {
            stage_id: STAGE,
            fixture_type: dimmer_type(type_id),
        })
        .and_then(|show| {
            show.edited(ShowEdit::PatchFixture {
                stage_id: STAGE,
                imported_type: None,
                fixture: dimmer(type_id, 1, 1),
            })
        })
        .and_then(|show| {
            show.edited(ShowEdit::PatchFixture {
                stage_id: STAGE,
                imported_type: None,
                fixture: dimmer(type_id, 2, 2),
            })
        })
        .and_then(|show| show.edited(ShowEdit::AddStage(stage)))
        .expect("stages");
    let dims = [
        vec![Uuid::from_u128(51), Uuid::from_u128(52)],
        vec![Uuid::from_u128(53)],
    ];
    (show, second_stage, dims)
}

pub(crate) fn scene(id: Uuid, name: &str) -> Scene {
    Scene {
        id,
        name: name.to_owned(),
    }
}

pub(crate) fn scene_group(id: Uuid, scenes: &[(Uuid, &str)]) -> Group {
    Group {
        name: "Gobo".into(),
        content: GroupContent::Scene {
            scenes: scenes.iter().map(|(id, name)| scene(*id, name)).collect(),
        },
        ..group(id)
    }
}

/// `show()` with the Scene group `GOBO` and its scenes stars and calm.
pub(crate) fn show_with_scene_group() -> (Show, Uuid) {
    let gobo = scene_group(GOBO, &[(STARS, "stars"), (CALM, "calm")]);
    let show = show().edited(ShowEdit::PutGroup(gobo)).expect("group");
    let track_id = track_of_group(&show, GOBO).id;
    (show, track_id)
}

pub(crate) fn add_scene(show: Show, track_id: Uuid, clip_id: Uuid) -> Result<Show, ShowError> {
    show.edited(ShowEdit::AddClip {
        track_id,
        clip: AddedClip {
            clip_id,
            place: ClipPlace::Start(0.0),
            length: 4.0,
            content: NewClipContent::Scene {},
        },
    })
}

pub(crate) const TYPE: Uuid = Uuid::from_u128(6);
pub(crate) const FLOOR: Uuid = Uuid::from_u128(70);

/// `x` in meters from the stage center.
pub(crate) fn dimmer_at(fixture_id: u128, instance_id: u128, x: f64) -> Fixture {
    Fixture {
        number: FixtureNumber::try_from(fixture_id as i32).unwrap(),
        x,
        ..fixture(
            Uuid::from_u128(fixture_id),
            TYPE,
            Uuid::from_u128(instance_id),
            dim_of(TYPE),
        )
    }
}

/// The Dim group with the zone `Floor`.
pub(crate) const FLOOR_DIM: Uuid = Uuid::from_u128(4);

/// `show()` with dimmers at -2 m, 0 m and 3 m. `FLOOR_DIM` holds the zone `Floor`, which has no
/// box.
pub(crate) fn show_with_dimmers() -> Show {
    show()
        .with_type(STAGE, dimmer_type(TYPE))
        .with_fixture(STAGE, dimmer_at(1, 101, -2.0))
        .with_fixture(STAGE, dimmer_at(2, 102, 0.0))
        .with_fixture(STAGE, dimmer_at(3, 103, 3.0))
        .edited(ShowEdit::PutZone(zone(FLOOR)))
        .unwrap()
        .edited(ShowEdit::PutGroup(zone_group(FLOOR_DIM, FLOOR)))
        .unwrap()
}

pub(crate) fn floor_box(from: f64, to: f64) -> ZoneBox {
    ZoneBox {
        zone_id: FLOOR,
        from: StagePoint::new(from, -1.0, 0.0),
        to: StagePoint::new(to, 1.0, 0.0),
    }
}

pub(crate) fn on_stage(show: &Show) -> GroupsOnStage {
    show.groups_on_stages().remove(0)
}
