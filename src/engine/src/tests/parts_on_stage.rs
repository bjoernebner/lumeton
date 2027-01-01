//! A light stands where its part of the fixture sits, so a zone sees each cell of an LED bar on its
//! own.

use super::common::factory_fixture_type;
use super::common::{COLOR, STAGE, blank_show};
use super::common::{all_track, dmx_at, play_whole_program, steady_effect, track_of};
use crate::dmx::PatchAddress;
use crate::model::ShowEdit;
use crate::model::{
    AccentColor, AxisDegrees, AxisLengths, Fixture, FixtureNumber, FixturePart, Group, GroupHolds,
    Show, StagePoint, Zone, ZoneBox,
};
use crate::model::{EffectType, NewClipContent};
use uuid::Uuid;

const LEFT: Uuid = Uuid::from_u128(70);
const LEFT_COLOR: Uuid = Uuid::from_u128(71);

/// The 8-cell bar of the library, one meter long, at the stage center. The group `Left Color` holds
/// a zone that ends at the center line.
fn show_with_bar(rotation_z_deg: f64) -> Show {
    let bar = factory_fixture_type("Stairville", "LED Bar 240_8", "24ch");
    let mut fixture = Fixture::new(
        Uuid::new_v4(),
        bar.id,
        FixtureNumber::FIRST,
        PatchAddress::FIRST,
        StagePoint::new(0.0, 0.0, 0.0),
    );
    fixture.rotation_z_deg = rotation_z_deg;
    let left = Zone {
        id: LEFT,
        name: "Left".into(),
    };
    let left_color = Group {
        id: LEFT_COLOR,
        name: "Left Color".into(),
        color: AccentColor::Pink,
        muted: false,
        soloed: false,
        holds: GroupHolds::Zone {
            zone_id: Some(LEFT),
            mask: None,
        },
        content: COLOR,
    };
    let show = blank_show()
        .with_type(STAGE, bar)
        .with_fixture(STAGE, fixture)
        .edited(ShowEdit::PutZone(left))
        .unwrap()
        .edited(ShowEdit::PutGroup(left_color))
        .unwrap();
    let mut stage = show.stages()[0].clone();
    stage.show_setup.zone_boxes.push_back(ZoneBox {
        zone_id: LEFT,
        from: StagePoint::new(-6.0, -4.0, 0.0),
        to: StagePoint::new(0.0, 4.0, 6.0),
    });
    show.edited(ShowEdit::PutStage(stage)).unwrap()
}

/// Which cells `Left Color` holds, cell 1 first. The group plays red, the others stay white.
fn cells_in_the_zone(show: &Show) -> Vec<bool> {
    let (red, full) = (Uuid::from_u128(80), Uuid::from_u128(81));
    let show = [
        steady_effect(red, "Red", EffectType::Color, &[0.0, 1.0]),
        steady_effect(full, "Full", EffectType::Dim, &[1.0]),
    ]
    .into_iter()
    .fold(show.clone(), |show, effect| {
        show.edited(ShowEdit::PutEffect(effect)).unwrap()
    });
    let (left, dims) = (
        track_of(&show, LEFT_COLOR).id,
        all_track(&show, EffectType::Dim).id,
    );
    let show = play_whole_program(show, left, 82, NewClipContent::Effect(red));
    let show = play_whole_program(show, dims, 83, NewClipContent::Effect(full));
    // Red, green and blue per cell, one cell after the other.
    let dmx = dmx_at(&show, 0.0);
    let cells = dmx.bytes()[..24].chunks(3);
    cells.map(|cell| cell == [255, 0, 0]).collect()
}

const IN: bool = true;
const OUT: bool = false;

#[test]
fn of_a_bar_that_reaches_out_of_a_zone_only_the_cells_inside_play_in_it() {
    assert_eq!(
        cells_in_the_zone(&show_with_bar(0.0)),
        [IN, IN, IN, IN, OUT, OUT, OUT, OUT]
    );
}

#[test]
fn a_turned_bar_turns_its_cells_with_it() {
    // Turned half around, cell 1 hangs on the right.
    assert_eq!(
        cells_in_the_zone(&show_with_bar(180.0)),
        [OUT, OUT, OUT, OUT, IN, IN, IN, IN]
    );
}

#[test]
fn a_part_turned_in_its_fixture_carries_the_parts_below_it_along() {
    // On a carrier turned a quarter about Z, the bar runs from downstage to upstage, a meter left
    // of the center line.
    let mut show = show_with_bar(0.0);
    let mut bar = show.stages()[0].fixture_types[0].clone();
    let cells = std::mem::take(&mut bar.parts);
    bar.parts.push_back(FixturePart {
        id: Uuid::from_u128(77),
        name: "Carrier".into(),
        offset: AxisLengths::new(-1.0, 0.0, 0.0),
        rotation: AxisDegrees::new(0.0, 0.0, 90.0),
        parts: cells,
    });
    show = show.with_type(STAGE, bar);
    assert_eq!(cells_in_the_zone(&show), [IN; 8]);
}
