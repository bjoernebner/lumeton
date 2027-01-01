//! A group with a zone plays every light of its kind in the box of the zone. Its clips and its mask
//! run through that box, so a wave runs over several groups as one.

use super::common;
use super::common::{DIM, STAGE, blank_show};
use crate::model::ShowEdit;

use crate::model::{
    Effect, EffectEdit, EffectType, Form, Group, GroupAssignment, GroupHolds, Mask, MaskShape,
    NewClipContent, Show, StagePoint, StageSize, Zone, ZoneAxis, ZoneBox, ZoneGroupAssignment,
};
use common::{
    TypeBuilder, dim_of, dmx_at, fixture_at, group, play_whole_program, steady_effect, track_of,
};
use uuid::Uuid;

const DIMMER_TYPE: Uuid = Uuid::from_u128(8);
const FLOOR: Uuid = Uuid::from_u128(70);
/// Full level, half level, and a line whose level is the light's `x`.
const FULL: Uuid = Uuid::from_u128(11);
const HALF: Uuid = Uuid::from_u128(12);
const LEVEL_IS_X: Uuid = Uuid::from_u128(13);
/// Two Dim groups with the zone `Floor`, `LOWER` below.
const LOWER: Uuid = Uuid::from_u128(30);
const UPPER: Uuid = Uuid::from_u128(31);

/// The Dim of dimmer `light`, from 0.
fn dim(light: u128) -> Uuid {
    Uuid::from_u128(100 + light)
}

/// Four dimmers on channels 1 to 4 at -3 m, -1 m, 1 m and 3 m. The zone `Floor` has no box.
fn show_with_a_row_of_dimmers() -> Show {
    let mut level_is_x = Effect::new(LEVEL_IS_X, "Level is x".into(), EffectType::Dim);
    level_is_x
        .apply(EffectEdit::SetForm { form: Form::Line })
        .unwrap();
    let place = level_is_x.place().unwrap().0;
    level_is_x.set_output_wire("level", place, "x").unwrap();
    let mut show = blank_show().with_type(
        STAGE,
        TypeBuilder::new(DIMMER_TYPE, "Dimmer")
            .dimmer(None, 1)
            .build(),
    );
    for (light, x) in (0_u8..).zip([-3.0, -1.0, 1.0, 3.0]) {
        let mut fixture = fixture_at(
            Uuid::from_u128(200 + u128::from(light)),
            Some(DIMMER_TYPE),
            i32::from(light) + 1,
            i32::from(light) + 1,
            &[(dim(u128::from(light)), dim_of(DIMMER_TYPE))],
        );
        fixture.x = x;
        show = show.with_fixture(STAGE, fixture);
    }
    for effect in [
        steady_effect(FULL, "Full", EffectType::Dim, &[1.0]),
        steady_effect(HALF, "Half", EffectType::Dim, &[0.5]),
        level_is_x,
    ] {
        show = show.edited(ShowEdit::PutEffect(effect)).unwrap();
    }
    show.edited(ShowEdit::PutZone(Zone {
        id: FLOOR,
        name: "Floor".into(),
    }))
    .unwrap()
}

/// Adds a Dim group with the zone that plays the effect.
fn with_zone_group(
    show: Show,
    group_id: Uuid,
    zone_id: Option<Uuid>,
    mask: Option<Mask>,
    effect: Uuid,
) -> Show {
    let holds = GroupHolds::Zone { zone_id, mask };
    let zone_group = Group {
        holds,
        ..group(group_id, DIM)
    };
    let show = show.edited(ShowEdit::PutGroup(zone_group)).unwrap();
    let track_id = track_of(&show, group_id).id;
    let clip_id = group_id.as_u128() + 1000;
    play_whole_program(show, track_id, clip_id, NewClipContent::Effect(effect))
}

/// Draws the box of the zone from `from` to `to` meters along the width.
fn with_box(show: Show, zone_id: Uuid, from: f64, to: f64) -> Show {
    let mut stage = show.stages()[0].clone();
    stage
        .show_setup
        .zone_boxes
        .retain(|zone_box| zone_box.zone_id != zone_id);
    stage.show_setup.zone_boxes.push_back(ZoneBox {
        zone_id,
        from: StagePoint::new(from, -1.0, 0.0),
        to: StagePoint::new(to, 1.0, 2.0),
    });
    show.edited(ShowEdit::PutStage(stage)).unwrap()
}

fn excluding(show: Show, group_id: Uuid, lights: &[u128]) -> Show {
    let assignment = GroupAssignment::Zone(ZoneGroupAssignment {
        group_id,
        excluded: lights.iter().map(|light| dim(*light)).collect(),
        invert: None,
    });
    common::assigned_on_first_stage(show, assignment).unwrap()
}

/// Left to right.
fn levels(show: &Show) -> [u8; 4] {
    let dmx = dmx_at(show, 0.0);
    let bytes = dmx.bytes();
    [bytes[0], bytes[1], bytes[2], bytes[3]]
}

#[test]
fn a_zone_group_plays_what_lies_in_the_box_of_its_zone_and_the_whole_stage_without_a_box() {
    let show = with_zone_group(show_with_a_row_of_dimmers(), UPPER, Some(FLOOR), None, FULL);
    assert_eq!(
        levels(&show),
        [255; 4],
        "a zone this stage draws no box for is the whole stage, as All"
    );
    // A light on a face of the box is inside.
    assert_eq!(
        levels(&with_box(show.clone(), FLOOR, -1.0, 2.0)),
        [0, 255, 255, 0]
    );
    assert_eq!(levels(&with_box(show.clone(), FLOOR, 5.0, 6.0)), [0; 4]);
    // The zone All needs no box.
    let all = with_zone_group(show, LOWER, None, None, FULL);
    assert_eq!(levels(&all), [255; 4]);
}

#[test]
fn a_light_a_stage_excludes_from_a_group_still_plays_in_another_group_of_the_zone() {
    let show = with_box(show_with_a_row_of_dimmers(), FLOOR, -3.0, 3.0);
    let show = with_zone_group(show, LOWER, Some(FLOOR), None, HALF);
    let show = with_zone_group(show, UPPER, Some(FLOOR), None, FULL);
    assert_eq!(levels(&show), [255; 4]);
    let excluded = excluding(show, UPPER, &[0, 3]);
    assert_eq!(levels(&excluded), [128, 255, 255, 128]);
    let dark = excluding(excluded, LOWER, &[0]);
    assert_eq!(levels(&dark), [0, 255, 255, 128]);
}

#[test]
fn a_wave_runs_through_the_box_of_a_zone_as_one_over_all_groups_of_the_zone() {
    // The box starts at the first light and ends 2 m past the last, so the lights stand at 0, a
    // quarter, half and three quarters.
    let show = with_box(show_with_a_row_of_dimmers(), FLOOR, -3.0, 5.0);
    let one_group = with_zone_group(show.clone(), UPPER, Some(FLOOR), None, LEVEL_IS_X);
    let as_one = levels(&one_group);
    assert_eq!(as_one, [0, 64, 128, 191]);
    // Each light reads its place in the box, not among the lights of its own group.
    let two_groups = with_zone_group(one_group, LOWER, Some(FLOOR), None, LEVEL_IS_X);
    let two_groups = excluding(two_groups, UPPER, &[0, 1]);
    let two_groups = excluding(two_groups, LOWER, &[2, 3]);
    assert_eq!(levels(&two_groups), as_one);
    // In a wider box the same lights span less of the wave.
    let wider = with_box(two_groups, FLOOR, -3.0, 13.0);
    assert_eq!(levels(&wider), [0, 32, 64, 96]);
    // The zone All is the whole stage: on 10 m the lights stand at a fifth to four fifths.
    let mut stage = show.stages()[0].clone();
    stage.width = StageSize::new(10.0).unwrap();
    let wide = show.edited(ShowEdit::PutStage(stage)).unwrap();
    let all = with_zone_group(wide, LOWER, None, None, LEVEL_IS_X);
    assert_eq!(levels(&all), [51, 102, 153, 204]);
}

#[test]
fn a_mask_lets_the_track_through_by_the_place_of_each_light_in_the_box() {
    let show = with_box(show_with_a_row_of_dimmers(), FLOOR, -3.0, 5.0);
    let masked = |shape, reverse| {
        let mask = Mask {
            axis: ZoneAxis::Width,
            shape,
            reverse,
        };
        levels(&with_zone_group(
            show.clone(),
            UPPER,
            Some(FLOOR),
            Some(mask),
            FULL,
        ))
    };
    assert_eq!(masked(MaskShape::Linear, false), [0, 64, 128, 191]);
    assert_eq!(masked(MaskShape::Linear, true), [255, 191, 128, 64]);
    assert_eq!(masked(MaskShape::Mirrored, false), [0, 128, 255, 128]);
    assert_eq!(masked(MaskShape::Mirrored, true), [255, 128, 0, 128]);
    // Along the height all four hang on the bottom face.
    let along_height = Mask {
        axis: ZoneAxis::Height,
        shape: MaskShape::Linear,
        reverse: true,
    };
    let show = with_zone_group(show, UPPER, Some(FLOOR), Some(along_height), FULL);
    assert_eq!(levels(&show), [255; 4]);
}

#[test]
fn a_light_in_two_zones_plays_in_the_groups_of_both() {
    let middle = Uuid::from_u128(71);
    let show = show_with_a_row_of_dimmers()
        .edited(ShowEdit::PutZone(Zone {
            id: middle,
            name: "Middle".into(),
        }))
        .unwrap();
    let show = with_box(with_box(show, FLOOR, -3.0, -1.0), middle, -1.0, 1.0);
    let show = with_zone_group(show, LOWER, Some(FLOOR), None, HALF);
    let show = with_zone_group(show, UPPER, Some(middle), None, FULL);
    // The second light lies in both boxes, and the upper track wins.
    assert_eq!(levels(&show), [128, 255, 255, 0]);
}
