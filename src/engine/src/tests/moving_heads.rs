//! How motion reaches a moving head: effects give angles from home, the group maps them onto the
//! travel of each head, and the result is clipped once, at the output.

use super::common;
use super::common::{STAGE, blank_show};
use crate::model::ShowEdit;

use crate::model::{
    AxisTravel, BlendMode, CapabilityBody, EffectType, FixtureType, GroupAssignment, GroupContent,
    GroupMix, MotionAxis, MotionInvert, MotionMapping, NewClipContent, Show, ShowError,
};
use crate::value::{Motion, Percent};
use common::{
    TypeBuilder, all_track, assigned_on_first_stage, dmx_at, fixture_at, group, motion_of,
    play_whole_program, put_track, steady_effect, track_of, with_group,
};
use uuid::Uuid;

const SECOND_STAGE: Uuid = Uuid::from_u128(901);
const FIXTURE: Uuid = Uuid::from_u128(2);
const HEAD_TYPE: Uuid = Uuid::from_u128(10);
const HEAD_INSTANCE: Uuid = Uuid::from_u128(12);
const GROUP: Uuid = Uuid::from_u128(20);
const SECOND_GROUP: Uuid = Uuid::from_u128(21);

/// 540 degrees of pan, with home a quarter into the travel.
const QUARTER_HOME_PAN: AxisTravel = AxisTravel::new(-135.0, 405.0);

/// 8 bit pan and tilt, resting at home; tilt travels 180 degrees.
fn head_type(pan: AxisTravel) -> FixtureType {
    TypeBuilder::new(HEAD_TYPE, "Head")
        .motion(None, 1, (pan.from_deg, pan.to_deg), (-90.0, 90.0))
        .build()
}

fn pan_of(head_type: &mut FixtureType) -> &mut Option<MotionAxis> {
    match &mut head_type.capabilities[0].body {
        CapabilityBody::Motion { pan, .. } => pan,
        _ => panic!("the head moves first"),
    }
}

fn head_show_with(pan: AxisTravel) -> Show {
    head_show_of(head_type(pan))
}

fn head_show_of(fixture_type: FixtureType) -> Show {
    let fixture = fixture_at(
        FIXTURE,
        Some(HEAD_TYPE),
        1,
        1,
        &[(HEAD_INSTANCE, motion_of(HEAD_TYPE))],
    );
    blank_show()
        .with_type(STAGE, fixture_type)
        .with_fixture(STAGE, fixture)
}

fn head_show() -> Show {
    head_show_with(QUARTER_HOME_PAN)
}

fn motion_group(mapping: MotionMapping) -> GroupContent {
    GroupContent::Motion {
        motion_mapping: mapping,
        mix: GroupMix::NEUTRAL,
    }
}

/// Points the head with the track of `group_id`, or of the group for all heads. The clip has the id
/// `number + 500`.
fn aiming(show: Show, number: u128, group_id: Option<Uuid>, motion: Motion, blend: f32) -> Show {
    let effect_id = Uuid::from_u128(number + 200);
    let aim = [motion.pan().fraction(), motion.tilt().fraction()];
    let effect = steady_effect(effect_id, "Aim", EffectType::Motion, &aim);
    let show = show.edited(ShowEdit::PutEffect(effect)).unwrap();
    let track = match group_id {
        Some(group_id) => track_of(&show, group_id),
        None => all_track(&show, EffectType::Motion),
    };
    let (track_id, group_id) = (track.id, track.group_id);
    let show = play_whole_program(
        show,
        track_id,
        number + 500,
        NewClipContent::Effect(effect_id),
    );
    show.set_blend(group_id, Percent::from_fraction(blend))
        .unwrap()
}

fn aim(pan: f32, tilt: f32) -> Motion {
    Motion::new(Percent::from_fraction(pan), Percent::from_fraction(tilt))
}

fn pan_and_tilt_bytes(show: &Show) -> [u8; 2] {
    let dmx = dmx_at(show, 0.0);
    [dmx.bytes()[0], dmx.bytes()[1]]
}

const PAN: MotionInvert = MotionInvert {
    pan: true,
    ..MotionInvert::NONE
};

const UP_DOWN: MotionInvert = MotionInvert {
    up_down: true,
    ..MotionInvert::NONE
};

fn inverted(show: Show, invert: MotionInvert) -> Show {
    let mut grid = show.stages()[0].group_grid(GROUP).unwrap().clone();
    grid.invert = Some(invert);
    assigned_on_first_stage(show, GroupAssignment::Grid(grid)).unwrap()
}

#[test]
fn a_head_whose_axis_has_no_travel_yet_stays_in_home_whatever_plays() {
    let mut without_travel = head_type(QUARTER_HOME_PAN);
    let pan = pan_of(&mut without_travel).as_mut().unwrap();
    (pan.from_deg, pan.to_deg) = (None, None);
    let show = head_show_of(without_travel);
    let show = aiming(show, 1, None, aim(0.75, 0.75), 1.0);
    assert_eq!(pan_and_tilt_bytes(&show), [64, 128]);
}

#[test]
fn a_head_with_a_single_axis_moves_that_axis_alone() {
    // Without pan the head has only a tilt.
    let mut tilt_only = head_type(QUARTER_HOME_PAN);
    *pan_of(&mut tilt_only) = None;
    let show = head_show_of(tilt_only);
    // 45 degrees up from straight down is three quarters of the tilt travel.
    let show = aiming(show, 1, None, aim(0.5, 0.625), 1.0);
    assert_eq!(pan_and_tilt_bytes(&show), [64, 191]);
}

#[test]
fn a_motion_group_maps_real_degrees_or_the_full_travel_and_inverts_per_axis_on_its_stage() {
    // Pan 0.75 is +90 degrees: a sixth of 540 degrees past home.
    for (mapping, pan) in [
        (MotionMapping::RealDegrees, 106),
        (MotionMapping::FullTravel, 191),
    ] {
        let show = with_group(
            head_show(),
            GROUP,
            motion_group(mapping),
            vec![Some(HEAD_INSTANCE)],
        );
        let show = aiming(show, 1, Some(GROUP), aim(0.75, 0.5), 1.0);
        assert_eq!(pan_and_tilt_bytes(&show), [pan, 128], "{mapping:?}");
    }

    // The group for all heads uses real degrees.
    let show = aiming(head_show(), 1, None, aim(0.75, 0.5), 1.0);
    assert_eq!(pan_and_tilt_bytes(&show), [106, 128]);

    // Invert acts per axis and only on its stage.
    let show = with_group(
        head_show(),
        GROUP,
        motion_group(MotionMapping::FullTravel),
        vec![Some(HEAD_INSTANCE)],
    );
    let show = aiming(show, 1, Some(GROUP), aim(0.2, 0.8), 1.0);
    let show = inverted(
        show,
        MotionInvert {
            tilt: true,
            ..MotionInvert::NONE
        },
    );
    assert_eq!(pan_and_tilt_bytes(&show), [51, 51]);

    // In real degrees it mirrors up and down: 45 degrees off straight up, out of reach for the
    // hanging head, becomes 45 degrees off straight down on the same side.
    let show = with_group(
        head_show(),
        GROUP,
        motion_group(MotionMapping::RealDegrees),
        vec![Some(HEAD_INSTANCE)],
    );
    let show = aiming(show, 1, Some(GROUP), aim(0.5, 0.875), 1.0);
    assert_eq!(pan_and_tilt_bytes(&show), [64, 255]);
    assert_eq!(pan_and_tilt_bytes(&inverted(show, UP_DOWN)), [64, 191]);

    // Real degrees follow the mounting. Tilt 0.25 leans a hanging head toward the audience; a head
    // turned -90 degrees about X already beams there at home, and one turned a quarter about Z pans
    // back first.
    for ((x_deg, z_deg), bytes) in [
        ((0.0, 0.0), [64, 0]),
        ((-90.0, 0.0), [64, 128]),
        ((0.0, 90.0), [21, 0]),
    ] {
        let mut show = head_show();
        let mut stage = show.stages()[0].clone();
        let fixture = &mut stage.fixtures[0];
        fixture.rotation_x_deg = x_deg;
        fixture.rotation_z_deg = z_deg;
        show = show.edited(ShowEdit::PutStage(stage)).unwrap();
        let show = aiming(show, 1, None, aim(0.5, 0.25), 1.0);
        assert_eq!(
            pan_and_tilt_bytes(&show),
            bytes,
            "rotation x {x_deg} z {z_deg}"
        );
    }
}

#[test]
fn tracks_mix_in_travel_and_clip_once_at_the_output() {
    // Straight up lies half a travel past the end stop. A half blend toward the middle then meets
    // the end stop exactly; clipping after each track would have stopped at three quarters.
    let show = head_show_with(AxisTravel::new(-90.0, 90.0));
    let show = with_group(
        show,
        GROUP,
        motion_group(MotionMapping::FullTravel),
        vec![Some(HEAD_INSTANCE)],
    );
    let show = aiming(show, 1, None, aim(0.5, 1.0), 1.0);
    let show = aiming(show, 2, Some(GROUP), aim(0.5, 0.5), 0.5);
    let [pan, tilt] = pan_and_tilt_bytes(&show);
    assert_eq!(pan, 128);
    assert!(tilt == 0 || tilt == 255, "{tilt}");
}

#[test]
fn an_invert_goes_with_the_mapping_of_its_group_and_turns_something_round() {
    for (mapping, unlike) in [
        (MotionMapping::RealDegrees, PAN),
        (MotionMapping::FullTravel, UP_DOWN),
    ] {
        let show = with_group(
            head_show(),
            GROUP,
            motion_group(mapping),
            vec![Some(HEAD_INSTANCE)],
        );
        let put = |invert| {
            let mut grid = show.stages()[0].group_grid(GROUP).unwrap().clone();
            grid.invert = Some(invert);
            assigned_on_first_stage(show.clone(), GroupAssignment::Grid(grid))
        };
        assert_eq!(
            put(unlike),
            Err(ShowError::InvertUnlikeMotion {
                stage_id: STAGE,
                group_id: GROUP,
            }),
            "{mapping:?}"
        );
        assert_eq!(
            put(MotionInvert::NONE),
            Err(ShowError::InvertTurnsNothing {
                stage_id: STAGE,
                group_id: GROUP,
            }),
            "{mapping:?}"
        );
    }
}

#[test]
fn a_new_motion_mapping_drops_the_invert_on_every_stage_and_keeps_the_venue() {
    for (from, invert, to) in [
        (MotionMapping::FullTravel, PAN, MotionMapping::RealDegrees),
        (
            MotionMapping::RealDegrees,
            UP_DOWN,
            MotionMapping::FullTravel,
        ),
    ] {
        let show = with_group(
            head_show(),
            GROUP,
            motion_group(from),
            vec![Some(HEAD_INSTANCE)],
        );
        let show = inverted(show, invert)
            .edited(ShowEdit::DuplicateStage {
                id: STAGE,
                copy_id: SECOND_STAGE,
            })
            .unwrap();
        // Any other edit of the group keeps it.
        let mut renamed = group(GROUP, motion_group(from));
        renamed.name = "Heads".to_owned();
        let show = show.edited(ShowEdit::PutGroup(renamed)).unwrap();
        for stage in show.stages() {
            assert_eq!(stage.group_grid(GROUP).unwrap().invert, Some(invert));
        }
        let venue_before = show.stages()[1].fixtures.clone();

        let show = show
            .edited(ShowEdit::PutGroup(group(GROUP, motion_group(to))))
            .unwrap();
        for stage in show.stages() {
            let grid = stage.group_grid(GROUP).unwrap();
            assert_eq!(grid.invert, None, "{to:?}");
            assert_eq!(grid.cells().len(), 1);
        }
        assert_eq!(show.stages()[1].fixtures, venue_before);
    }
}

/// Sets the clip of the last track to Relative.
fn last_relative(show: Show) -> Show {
    let last = show.programs()[0].tracks.last().unwrap().id;
    put_track(show, last, |track| {
        track.arrangement_clips[0].clip.blend_mode = BlendMode::Relative;
    })
}

#[test]
fn relative_moves_the_mix_below_by_the_offset_of_the_clip_from_its_center() {
    // In full travel the offset is that of the effect: pan 0.3 + (0.6 - 0.5), tilt 0.5 + (0.7 -
    // 0.5).
    for (blend, bytes) in [(1.0, [102, 179]), (0.5, [89, 153])] {
        let show = with_group(
            head_show(),
            GROUP,
            motion_group(MotionMapping::FullTravel),
            vec![Some(HEAD_INSTANCE)],
        );
        let show = with_group(
            show,
            SECOND_GROUP,
            motion_group(MotionMapping::FullTravel),
            vec![Some(HEAD_INSTANCE)],
        );
        let show = aiming(show, 1, Some(GROUP), aim(0.3, 0.5), 1.0);
        let show = aiming(show, 2, Some(SECOND_GROUP), aim(0.6, 0.7), blend);
        assert_eq!(
            pan_and_tilt_bytes(&last_relative(show)),
            bytes,
            "blend {blend}"
        );
    }
}

#[test]
fn relative_adds_real_degrees_in_the_travel_of_each_head() {
    // Pan +90 on top of +90 degrees is half a turn, a third of 540 degrees past home.
    let show = with_group(
        head_show(),
        SECOND_GROUP,
        motion_group(MotionMapping::RealDegrees),
        vec![Some(HEAD_INSTANCE)],
    );
    let show = aiming(show, 1, None, aim(0.75, 0.5), 1.0);
    let show = aiming(show, 2, Some(SECOND_GROUP), aim(0.75, 0.5), 1.0);
    assert_eq!(pan_and_tilt_bytes(&last_relative(show)), [149, 128]);

    // Front stays front and left stays left on a standing head, a slanted head pans too, and a
    // head that beams to the side moves like a hanging one. An invert of up and down leaves the
    // offset as it is.
    let small_lean_to_audience = aim(0.5, 0.48);
    let small_lean_away = aim(0.5, 0.52);
    let small_pan = aim(0.6, 0.5);
    for (x_deg, offset, bytes) in [
        (0.0, small_lean_to_audience, [64, 117]),
        (0.0, small_lean_away, [64, 138]),
        (0.0, small_pan, [81, 128]),
        (180.0, small_lean_to_audience, [64, 138]),
        (180.0, small_lean_away, [64, 117]),
        (180.0, small_pan, [47, 128]),
        (35.0, small_pan, [81, 128]),
        (270.0, small_lean_to_audience, [64, 117]),
    ] {
        let mut show = head_show();
        let mut stage = show.stages()[0].clone();
        stage.fixtures[0].rotation_x_deg = x_deg;
        show = show.edited(ShowEdit::PutStage(stage)).unwrap();
        let show = with_group(
            show,
            GROUP,
            motion_group(MotionMapping::RealDegrees),
            vec![Some(HEAD_INSTANCE)],
        );
        let show = last_relative(aiming(show, 1, Some(GROUP), offset, 1.0));
        assert_eq!(
            [
                pan_and_tilt_bytes(&show),
                pan_and_tilt_bytes(&inverted(show, UP_DOWN)),
            ],
            [bytes; 2],
            "rotation x {x_deg}, {offset:?}"
        );
    }
}
