//! The bytes of the fixture check and of the channel test, which lie over the show: a highlighted
//! fixture, or one channel tested on every fixture of a type. The engine thread computes them, the
//! frame thread only copies them.

use super::instances::{PatchedFixture, SilentCapabilities};
use crate::dmx::{DmxUniverse, PatchAddress, UNIVERSE_SIZE};
use crate::model::{Fixture, Show, ShowError, Stage};
use crate::runtime::{DimTarget, HeadAngles, aimed_bytes, fixture_bytes_at};
use crate::value::Percent;
use serde::Deserialize;
use ts_rs::TS;
use uuid::Uuid;

/// One channel of a fixture type at a value, to see what the real fixtures do with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TestedChannel {
    pub fixture_type_id: Uuid,
    /// Counted from 1.
    pub channel: u16,
    pub value: u8,
}

#[derive(Clone, Debug, PartialEq, thiserror::Error)]
pub enum ChannelTestError {
    #[error("Fixture type {0} is not on the stage the show plays on.")]
    TypeNotOnStage(Uuid),
    #[error(
        "Fixture type {fixture_type_id} has {channels} channels, so it has no channel {channel}."
    )]
    NoChannel {
        fixture_type_id: Uuid,
        channel: u16,
        channels: usize,
    },
    #[error(transparent)]
    Show(#[from] ShowError),
}

/// What a highlighted fixture sends: every Dim full, every Color open, every head at home, and the
/// default on all other channels. If a default keeps the shutter closed, the fixture stays dark
/// here too.
pub(crate) fn highlight_bytes(
    show: &Show,
    fixture: &Fixture,
) -> Result<Vec<(PatchAddress, u8)>, ShowError> {
    let Some(patched) = PatchedFixture::of(show, fixture)? else {
        return Ok(Vec::new());
    };
    let mut bytes = patched.default_bytes();
    let mut lit = [None; UNIVERSE_SIZE];
    let home = HeadAngles {
        pan_deg: 0.0,
        tilt_deg: 0.0,
    };
    aimed_bytes(&super::fixture_targets(show, fixture)?, home, &mut lit);
    bytes.extend(fixture_bytes_at(fixture.start_address.universe, lit));
    Ok(bytes)
}

/// Every channel of every fixture of the type: the tested one at its value, the others at their
/// default with every Dim full. Colors stay on their default too, or a single mixer color would not
/// show. Without a fixture of the type there is nothing to send.
pub(crate) fn tested_channel_bytes(
    show: &Show,
    stage: &Stage,
    tested: TestedChannel,
) -> Result<Vec<(PatchAddress, u8)>, ChannelTestError> {
    let TestedChannel {
        fixture_type_id,
        channel,
        value,
    } = tested;
    let channels = stage
        .fixture_type(fixture_type_id)
        .ok_or(ChannelTestError::TypeNotOnStage(fixture_type_id))?
        .channel_count();
    if channel == 0 || usize::from(channel) > channels {
        return Err(ChannelTestError::NoChannel {
            fixture_type_id,
            channel,
            channels,
        });
    }
    let mut bytes = Vec::new();
    let mut silent = SilentCapabilities::default();
    for fixture in &stage.fixtures {
        if fixture.fixture_type_id != Some(fixture_type_id) {
            continue;
        }
        let Some(patched) = PatchedFixture::of_type(show, fixture, &mut silent)? else {
            continue;
        };
        let defaults = patched.default_bytes();
        let mut dmx = DmxUniverse::new();
        for (at, byte) in &defaults {
            dmx.write_u8(at.address, *byte);
        }
        for capability in &patched.fixture_type.capabilities {
            if let Some(output) = patched.dim_output(capability) {
                DimTarget::new(capability.id, output).write(&mut dmx, Percent::ONE);
            }
        }
        bytes.extend((1..).zip(defaults).map(|(own_channel, (at, _))| {
            let byte = if own_channel == channel {
                value
            } else {
                dmx.channel(at.address)
            };
            (at, byte)
        }));
    }
    Ok(bytes)
}
