//! Where fixtures land in their universe, and what happens when they do not fit or overlap.

use super::common;
use super::common::{STAGE, blank_show, holding};
use crate::model::ShowEdit;

use crate::dmx::{DmxAddress, DmxUniverse};
use crate::model::{EffectType, Fixture, FixtureType, PatchProblem, Show};
use common::{Frame, TypeBuilder, dim_of, dmx_at, fixture_at, patch_address, stage_universes};
use imbl::Vector;
use uuid::Uuid;

const DIMMER_TYPE: Uuid = Uuid::from_u128(10);

/// 16 bit, so two addresses.
fn dimmer_type() -> FixtureType {
    TypeBuilder::new(DIMMER_TYPE, "Dimmer 16 bit")
        .dimmer(None, 2)
        .build()
}

/// The stage must have `universe`.
fn fixture_in(universe: i32, fixture_id: u128, start: i32) -> Fixture {
    Fixture {
        start_address: patch_address(universe, start),
        ..fixture(fixture_id, start)
    }
}

/// With a gap, as venues number them.
fn with_universes_1_and_7(show: Show) -> Show {
    let mut stage = show.stage(STAGE).unwrap().clone();
    stage.universes = stage_universes(&[1, 7]);
    show.edited(ShowEdit::PutStage(stage)).unwrap()
}

fn address(value: i32) -> DmxAddress {
    DmxAddress::try_from(value).unwrap()
}

/// Its Dim instance has the id `fixture_id + 1`.
fn fixture(fixture_id: u128, start: i32) -> Fixture {
    fixture_at(
        Uuid::from_u128(fixture_id),
        Some(DIMMER_TYPE),
        i32::try_from(fixture_id).unwrap(),
        start,
        &[(Uuid::from_u128(fixture_id + 1), dim_of(DIMMER_TYPE))],
    )
}

/// Adds a Dim track that holds the fixture at `level`.
fn lighting(show: Show, fixture_id: u128, level: f32) -> Show {
    let instance_id = Uuid::from_u128(fixture_id + 1);
    holding(
        show,
        fixture_id * 1000,
        instance_id,
        EffectType::Dim,
        &[level],
    )
}

const MODE_CHANNEL_TYPE: Uuid = Uuid::from_u128(12);

/// A dimmer with a second channel that no capability writes.
fn mode_channel_type() -> FixtureType {
    TypeBuilder::new(MODE_CHANNEL_TYPE, "Dimmer with mode channel")
        .dimmer(None, 1)
        .free_channel(1, 200)
        .build()
}

fn stage_of_dimmers() -> Show {
    blank_show().with_type(STAGE, dimmer_type())
}

fn output(show: Show) -> DmxUniverse {
    dmx_at(&show, 0.0)
}

#[test]
fn a_fixture_that_runs_past_the_universe_sends_nothing() {
    let show = stage_of_dimmers().with_fixture(STAGE, fixture(20, 512));
    let show = lighting(show, 20, 1.0);
    let dmx = output(show);
    assert!(dmx.bytes().iter().all(|byte| *byte == 0));

    let show = stage_of_dimmers().with_fixture(STAGE, fixture(20, 511));
    let show = lighting(show, 20, 1.0);
    let dmx = output(show);
    assert_eq!(dmx.channel(address(511)), 255);
    assert_eq!(dmx.channel(address(512)), 255);
}

#[test]
fn each_universe_carries_only_its_own_fixtures() {
    let show = with_universes_1_and_7(stage_of_dimmers())
        .with_fixture(STAGE, fixture(20, 1))
        .with_fixture(STAGE, fixture_in(7, 30, 1))
        .with_fixture(STAGE, fixture_in(7, 40, 101));
    let show = lighting(show, 20, 0.5);
    let show = lighting(show, 30, 1.0);
    let show = lighting(show, 40, 1.0);
    let universes = Frame::default().of(&show).mixes.output.dmx;
    let lit = |universe: i32| -> Vec<(usize, u8)> {
        let number = patch_address(universe, 1).universe;
        let bytes = universes.universe(number).unwrap().bytes();
        let lit = bytes.iter().enumerate().filter(|(_, byte)| **byte > 0);
        lit.map(|(index, byte)| (index + 1, *byte)).collect()
    };
    // None for the gap between them.
    assert_eq!(universes.numbers(), &stage_universes(&[1, 7]));
    assert!(universes.universe(patch_address(2, 1).universe).is_none());
    // The same address in two universes is two channels: 1.1 at half, 7.1 at full.
    assert_eq!(lit(1), vec![(1, 128)]);
    assert_eq!(lit(7), vec![(1, 255), (2, 255), (101, 255), (102, 255)]);
}

#[test]
fn on_a_shared_channel_the_later_fixture_wins() {
    let show = stage_of_dimmers()
        .with_fixture(STAGE, fixture(20, 1))
        .with_fixture(STAGE, fixture(30, 2));
    // The track of the later fixture comes first, so the order of the fixtures decides, not that of
    // the tracks.
    let show = lighting(show, 30, 1.0);
    let show = lighting(show, 20, 0.5);
    let dmx = output(show);
    assert_eq!(dmx.channel(address(1)), 128);
    assert_eq!(dmx.channel(address(2)), 255);
    assert_eq!(dmx.channel(address(3)), 255);
}

/// The universe with the first and last address, and the problem.
type Patch = (Option<(u16, u16, u16)>, Option<PatchProblem>);

/// In show order.
fn patches(show: &Show) -> Vec<Patch> {
    show.fixture_patches()
        .into_iter()
        .map(|patch| {
            let addresses = patch.addresses.map(|range| {
                (
                    range.universe.value(),
                    range.first.value(),
                    range.last.value(),
                )
            });
            (addresses, patch.problem)
        })
        .collect()
}

#[test]
fn fixtures_that_share_an_address_of_one_universe_overlap() {
    let show = with_universes_1_and_7(stage_of_dimmers())
        .with_fixture(STAGE, fixture(20, 1))
        .with_fixture(STAGE, fixture(30, 2))
        .with_fixture(STAGE, fixture(40, 3))
        .with_fixture(STAGE, fixture(50, 10))
        .with_fixture(STAGE, fixture_in(7, 60, 1))
        .with_fixture(STAGE, fixture_in(7, 70, 2));
    let overlap = |first, ids: &[u128]| {
        Some(PatchProblem::Overlap {
            first_address: address(first),
            fixture_ids: ids.iter().map(|id| Uuid::from_u128(*id)).collect(),
        })
    };
    assert_eq!(
        patches(&show),
        vec![
            (Some((1, 1, 2)), overlap(2, &[30])),
            (Some((1, 2, 3)), overlap(2, &[20, 40])),
            (Some((1, 3, 4)), overlap(3, &[30])),
            (Some((1, 10, 11)), None),
            // The same addresses in another universe are other channels.
            (Some((7, 1, 2)), overlap(2, &[70])),
            (Some((7, 2, 3)), overlap(2, &[60])),
        ]
    );
}

#[test]
fn a_channel_without_a_capability_belongs_to_the_fixture() {
    let mut with_mode_channel = fixture(20, 1);
    with_mode_channel.fixture_type_id = Some(MODE_CHANNEL_TYPE);
    let show = stage_of_dimmers()
        .with_type(STAGE, mode_channel_type())
        .with_fixture(STAGE, with_mode_channel)
        .with_fixture(STAGE, fixture(30, 2));
    assert_eq!(
        patches(&show)[0],
        (
            Some((1, 1, 2)),
            Some(PatchProblem::Overlap {
                first_address: address(2),
                fixture_ids: vec![Uuid::from_u128(30)],
            })
        )
    );
}

#[test]
fn a_fixture_that_sends_nothing_says_why_and_overlaps_nothing() {
    let mut untyped = fixture(40, 1);
    untyped.fixture_type_id = None;
    untyped.capability_instances = Vector::new();
    let show = with_universes_1_and_7(stage_of_dimmers())
        .with_fixture(STAGE, fixture(20, 511))
        .with_fixture(STAGE, fixture(30, 512))
        .with_fixture(STAGE, untyped)
        .with_fixture(STAGE, fixture_in(7, 50, 511))
        .with_fixture(STAGE, fixture_in(7, 60, 512));
    let past_universe_end = Some(PatchProblem::PastUniverseEnd { last_address: 513 });
    assert_eq!(
        patches(&show),
        vec![
            (Some((1, 511, 512)), None),
            (None, past_universe_end.clone()),
            (None, Some(PatchProblem::NoFixtureType)),
            // A footprint never runs on into the next universe.
            (Some((7, 511, 512)), None),
            (None, past_universe_end),
        ]
    );
}

#[test]
fn a_fixture_type_without_channels_patches_nothing() {
    let empty_type = TypeBuilder::new(DIMMER_TYPE, "Empty").build();
    let mut empty = fixture(20, 1);
    empty.capability_instances = Vector::new();
    let show = stage_of_dimmers()
        .with_type(STAGE, empty_type)
        .with_fixture(STAGE, empty);
    assert_eq!(patches(&show), vec![(None, Some(PatchProblem::NoChannels))]);
}
