//! Where each fixture sits in its universe, and what keeps it from sending as patched. A fixture
//! listens on its whole footprint, gaps included, so two fixtures that share any address overlap.

use super::{Fixture, Show, Stage};
use crate::dmx::{DmxAddress, PatchAddress, UniverseNumber};
use serde::Serialize;
use std::num::NonZeroUsize;
use ts_rs::TS;
use uuid::Uuid;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct FixturePatch {
    pub fixture_id: Uuid,
    /// `None` when the fixture sends nothing.
    pub addresses: Option<AddressRange>,
    pub problem: Option<PatchProblem>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct AddressRange {
    pub universe: UniverseNumber,
    pub first: DmxAddress,
    pub last: DmxAddress,
}

impl AddressRange {
    /// `None` past the end of the universe.
    fn from_start(start: PatchAddress, channel_count: NonZeroUsize) -> Option<Self> {
        Some(Self {
            universe: start.universe,
            first: start.address,
            last: start.address.offset(channel_count.get() - 1)?,
        })
    }

    /// The first address both ranges take.
    fn overlap(self, other: Self) -> Option<DmxAddress> {
        if self.universe != other.universe {
            return None;
        }
        let first = self.first.max(other.first);
        (first <= self.last.min(other.last)).then_some(first)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum PatchProblem {
    NoFixtureType,
    /// The type has no channels, so the fixture sends nothing.
    NoChannels,
    /// The footprint runs past address 512, so the fixture sends nothing.
    PastUniverseEnd {
        last_address: usize,
    },
    /// Other fixtures listen on some of these addresses, from `first_address` on.
    Overlap {
        first_address: DmxAddress,
        fixture_ids: Vec<Uuid>,
    },
}

impl Show {
    /// Stage by stage: each stage has universes of its own, so only its own fixtures can overlap.
    pub(crate) fn fixture_patches(&self) -> Vec<FixturePatch> {
        self.stages().iter().flat_map(stage_patches).collect()
    }
}

impl Stage {
    /// The first address with room after every fixture in `universe`. If there is none, the search
    /// goes on as in `next_free_address`.
    pub(crate) fn free_address_after_last(
        &self,
        universe: UniverseNumber,
        channel_count: NonZeroUsize,
    ) -> Option<PatchAddress> {
        let last = self
            .fixtures
            .iter()
            .filter_map(|fixture| footprint(self, fixture).ok())
            .filter(|range| range.universe == universe)
            .map(|range| range.last)
            .max();
        match last {
            Some(address) => {
                self.next_free_address(PatchAddress { universe, address }, channel_count)
            }
            // Nothing listens here, and no type has more channels than a universe has addresses.
            None => Some(PatchAddress {
                universe,
                address: DmxAddress::FIRST,
            }),
        }
    }

    /// The next address after `from` with room for `channel_count` channels: up to the end of its
    /// universe, then through the following ones, then from the first. `None` when the stage has no
    /// room.
    pub(crate) fn next_free_address(
        &self,
        from: PatchAddress,
        channel_count: NonZeroUsize,
    ) -> Option<PatchAddress> {
        let taken: Vec<AddressRange> = self
            .fixtures
            .iter()
            .filter_map(|fixture| footprint(self, fixture).ok())
            .collect();
        let addresses = || {
            self.universes.iter().flat_map(|universe| {
                DmxAddress::all().map(move |address| PatchAddress { universe, address })
            })
        };
        let place = |at: &PatchAddress| (at.universe, at.address);
        let after = addresses().filter(|at| place(at) > place(&from));
        let before = addresses().filter(|at| place(at) <= place(&from));
        after.chain(before).find(|start| {
            AddressRange::from_start(*start, channel_count)
                .is_some_and(|range| taken.iter().all(|other| range.overlap(*other).is_none()))
        })
    }
}

fn stage_patches(stage: &Stage) -> Vec<FixturePatch> {
    let footprints: Vec<(Uuid, Result<AddressRange, PatchProblem>)> = stage
        .fixtures
        .iter()
        .map(|fixture| (fixture.id, footprint(stage, fixture)))
        .collect();
    footprints
        .iter()
        .map(|(fixture_id, footprint)| match footprint {
            Err(problem) => FixturePatch {
                fixture_id: *fixture_id,
                addresses: None,
                problem: Some(problem.clone()),
            },
            Ok(range) => {
                let overlaps: Vec<(DmxAddress, Uuid)> = footprints
                    .iter()
                    .filter(|(other_id, _)| other_id != fixture_id)
                    .filter_map(|(other_id, other)| {
                        Some((range.overlap(*other.as_ref().ok()?)?, *other_id))
                    })
                    .collect();
                let problem =
                    overlaps
                        .iter()
                        .map(|(address, _)| *address)
                        .min()
                        .map(|first_address| PatchProblem::Overlap {
                            first_address,
                            fixture_ids: overlaps.iter().map(|(_, id)| *id).collect(),
                        });
                FixturePatch {
                    fixture_id: *fixture_id,
                    addresses: Some(*range),
                    problem,
                }
            }
        })
        .collect()
}

fn footprint(stage: &Stage, fixture: &Fixture) -> Result<AddressRange, PatchProblem> {
    let start = fixture.start_address;
    let fixture_type = stage.type_of(fixture).ok_or(PatchProblem::NoFixtureType)?;
    let channel_count =
        NonZeroUsize::new(fixture_type.channel_count()).ok_or(PatchProblem::NoChannels)?;
    AddressRange::from_start(start, channel_count).ok_or(PatchProblem::PastUniverseEnd {
        last_address: usize::from(start.address.value()) + channel_count.get() - 1,
    })
}
