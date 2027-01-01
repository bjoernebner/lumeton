//! The light that input sources hold over the show: aimed heads, the highlights of the fixture
//! check, and tested channels. Live state, empty after a show loads. When a source goes away, its
//! light goes too. The bytes are computed here, and the frame thread only copies them over the
//! show (`HeldBytes`).

use super::console::ConsoleMessageError;
use super::{InputSource, RendererUpdate, Session};
use crate::compile::{TestedChannel, fixture_targets, highlight_bytes, tested_channel_bytes};
use crate::dmx::UNIVERSE_SIZE;
use crate::model::{AxisTravel, Show};
use crate::runtime::{
    FxChainHold, HeadAngles, HeldBytes, MotionTravel, Target, aimed_bytes, fixture_bytes_at,
};
use std::collections::BTreeMap;
use std::sync::Arc;
use uuid::Uuid;

/// In the order it was set.
#[derive(Default)]
pub(super) struct HeldLights {
    /// By fixture. The last aim points the head; when its source lets go, the one before counts
    /// again.
    head_aims: BTreeMap<Uuid, Vec<(InputSource, HeadAngles)>>,
    highlights: Vec<(InputSource, Uuid)>,
    /// At most one per source.
    channel_tests: Vec<(InputSource, TestedChannel)>,
}

impl HeldLights {
    /// `None` lets go.
    pub(super) fn aim_head(
        &mut self,
        source: InputSource,
        fixture_id: Uuid,
        angles: Option<HeadAngles>,
    ) {
        let aims = self.head_aims.entry(fixture_id).or_default();
        aims.retain(|(aimed_by, _)| *aimed_by != source);
        if let Some(angles) = angles {
            aims.push((source, angles));
        }
        if aims.is_empty() {
            self.head_aims.remove(&fixture_id);
        }
    }

    /// Replaces the list of `source`. An empty one lets go.
    pub(super) fn highlight(&mut self, source: InputSource, fixture_ids: Vec<Uuid>) {
        self.highlights.retain(|(by, _)| *by != source);
        self.highlights.extend(
            fixture_ids
                .into_iter()
                .map(|fixture_id| (source, fixture_id)),
        );
    }

    /// Replaces the channel the source tested before. `None` lets go.
    pub(super) fn test_channel(&mut self, source: InputSource, tested: Option<TestedChannel>) {
        self.channel_tests.retain(|(by, _)| *by != source);
        self.channel_tests
            .extend(tested.map(|tested| (source, tested)));
    }

    /// Returns true when it held anything.
    pub(super) fn let_go_of(&mut self, source: InputSource) -> bool {
        let before = self.count();
        self.head_aims.retain(|_, aims| {
            aims.retain(|(aimed_by, _)| *aimed_by != source);
            !aims.is_empty()
        });
        self.highlights.retain(|(by, _)| *by != source);
        self.channel_tests.retain(|(by, _)| *by != source);
        before != self.count()
    }

    fn count(&self) -> usize {
        self.head_aims.values().map(Vec::len).sum::<usize>()
            + self.highlights.len()
            + self.channel_tests.len()
    }

    /// Computes the held bytes for the show as it is now, and drops what the show does not carry: a
    /// removed fixture, a head without its axis, a tested channel that is gone.
    pub(super) fn drop_stale_and_pack(&mut self, show: &Show, stage_id: Uuid) -> HeldBytes {
        let Ok(stage) = show.stage(stage_id) else {
            *self = Self::default();
            return HeldBytes::default();
        };
        let mut bytes_over_show = HeldBytes::default();
        self.highlights.retain(|(_, fixture_id)| {
            let bytes = stage
                .fixture(*fixture_id)
                .and_then(|fixture| highlight_bytes(show, fixture).ok());
            let kept = bytes.is_some();
            bytes_over_show.lay(FxChainHold::Check, bytes.into_iter().flatten());
            kept
        });
        self.head_aims.retain(|fixture_id, aims| {
            let Some((_, angles)) = aims.last() else {
                return false;
            };
            let aimed = stage.fixture(*fixture_id).and_then(|fixture| {
                let targets = fixture_targets(show, fixture).ok()?;
                targets
                    .iter()
                    .any(|target| matches!(target, Target::Motion(_)))
                    .then_some((fixture.start_address.universe, targets))
            });
            let Some((universe, targets)) = aimed else {
                return false;
            };
            let mut bytes = [None; UNIVERSE_SIZE];
            aimed_bytes(&targets, *angles, &mut bytes);
            bytes_over_show.lay(FxChainHold::Aiming, fixture_bytes_at(universe, bytes));
            true
        });
        self.channel_tests.retain(|(_, tested)| {
            let bytes = tested_channel_bytes(show, stage, *tested).ok();
            let kept = bytes.is_some();
            bytes_over_show.lay(FxChainHold::Test, bytes.into_iter().flatten());
            kept
        });
        bytes_over_show
    }
}

impl Session {
    /// Uses the show that plays, including a running gesture.
    pub(super) fn send_held_bytes(&mut self) {
        let show = self.current_show().clone();
        let held = self
            .held_lights
            .drop_stale_and_pack(&show, self.active_stage);
        self.send_to_renderer(RendererUpdate::HeldBytes(Arc::new(held)));
    }
}

/// The fixture must be on the active stage and its head must reach the angles.
pub(super) fn check_head_aim(
    show: &Show,
    active_stage: Uuid,
    fixture_id: Uuid,
    angles: HeadAngles,
) -> Result<(), ConsoleMessageError> {
    let fixture = show
        .stage(active_stage)?
        .fixture(fixture_id)
        .ok_or(ConsoleMessageError::FixtureNotOnStage(fixture_id))?;
    let travels: Vec<MotionTravel> = fixture_targets(show, fixture)?
        .iter()
        .filter_map(|target| match target {
            Target::Motion(motion) => motion.travel,
            _ => None,
        })
        .collect();
    if travels.is_empty() {
        return Err(ConsoleMessageError::FixtureWithoutHead(fixture_id));
    }
    for travel in travels {
        reaches(fixture_id, "pan", travel.pan, angles.pan_deg)?;
        reaches(fixture_id, "tilt", travel.tilt, angles.tilt_deg)?;
    }
    Ok(())
}

fn reaches(
    fixture_id: Uuid,
    axis: &'static str,
    travel: Option<AxisTravel>,
    degrees: f64,
) -> Result<(), ConsoleMessageError> {
    // A head without this axis stands at 0 degrees.
    let travel = travel.unwrap_or(AxisTravel::new(0.0, 0.0));
    let (low, high) = (
        travel.from_deg.min(travel.to_deg),
        travel.from_deg.max(travel.to_deg),
    );
    if (low..=high).contains(&degrees) {
        Ok(())
    } else {
        Err(ConsoleMessageError::AimOutsideTravel {
            fixture_id,
            axis,
            degrees,
            from_deg: travel.from_deg,
            to_deg: travel.to_deg,
        })
    }
}

/// The fixtures must be on the active stage, each named once.
pub(super) fn check_highlight(
    show: &Show,
    active_stage: Uuid,
    fixture_ids: &[Uuid],
) -> Result<(), ConsoleMessageError> {
    let stage = show.stage(active_stage)?;
    for (place, fixture_id) in fixture_ids.iter().enumerate() {
        if stage.fixture(*fixture_id).is_none() {
            return Err(ConsoleMessageError::FixtureNotOnStage(*fixture_id));
        }
        if fixture_ids.iter().take(place).any(|id| id == fixture_id) {
            return Err(ConsoleMessageError::HighlightedTwice(*fixture_id));
        }
    }
    Ok(())
}

/// The type must be on the active stage and have the channel.
pub(super) fn check_channel_test(
    show: &Show,
    active_stage: Uuid,
    tested: TestedChannel,
) -> Result<(), ConsoleMessageError> {
    tested_channel_bytes(show, show.stage(active_stage)?, tested)?;
    Ok(())
}
