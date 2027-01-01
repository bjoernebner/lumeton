use crate::dmx::{DmxUniverses, PatchAddress};
use crate::node::ClockPosition;
use crate::runtime::fx_chain::FxChainHold;
use crate::runtime::instance::CompiledInstance;
use crate::runtime::live_parameter::LiveCell;
use crate::runtime::live_program::LiveProgram;
use crate::runtime::perform::PerformNow;
use crate::runtime::show::{CompiledShow, MixPass, OutputSwitches};
use uuid::Uuid;

/// The bytes held over the show: highlighted fixtures (`highlight`), aimed heads (`headAim`) and
/// tested channels (`channelTest`), each over the one before. The engine thread builds the list and
/// the frame thread only copies the bytes.
#[derive(Debug, Default)]
pub(crate) struct HeldBytes(Vec<HeldByte>);

#[derive(Debug)]
struct HeldByte {
    at: PatchAddress,
    byte: u8,
    holder: FxChainHold,
}

impl HeldBytes {
    /// Puts the bytes over those already there.
    pub(crate) fn lay(
        &mut self,
        holder: FxChainHold,
        bytes: impl IntoIterator<Item = (PatchAddress, u8)>,
    ) {
        self.0.extend(
            bytes
                .into_iter()
                .map(|(at, byte)| HeldByte { at, byte, holder }),
        );
    }

    /// The topmost hold on a channel of the capability.
    pub(crate) fn holder_of(&self, instance: &CompiledInstance) -> Option<FxChainHold> {
        self.0
            .iter()
            .rev()
            .find(|held| {
                held.at.universe == instance.universe
                    && instance
                        .target
                        .channels()
                        .any(|(_, address)| address == held.at.address)
            })
            .map(|held| held.holder)
    }

    /// A byte of a universe the stage lacks goes nowhere.
    fn apply(&self, dmx: &mut DmxUniverses) {
        for held in &self.0 {
            if let Some(universe) = dmx.universe_mut(held.at.universe) {
                universe.write_u8(held.at.address, held.byte);
            }
        }
    }
}

/// Console state that the frame thread reads at the start of every frame.
pub(crate) struct LiveOutput {
    pub blackout: LiveCell<bool>,
}

impl LiveOutput {
    pub(crate) fn new() -> Self {
        Self {
            blackout: LiveCell::new(false),
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct FrameConsole<'a> {
    /// Read once at the start, so the whole frame agrees on it.
    pub blackout: bool,
    pub held: &'a HeldBytes,
    /// The groups whose look is computed beside the output.
    pub blind_group_ids: &'a [Uuid],
}

/// Where a frame stands: the arrangement on its program beat, the pads and their effects on the
/// [`BeatClock`](super::BeatClock).
#[derive(Clone, Copy)]
pub(crate) struct FramePosition {
    /// Of the arrangement.
    pub program_beat: f64,
    /// False with a tempo from outside.
    pub program_tempo: bool,
    pub tempo: ClockPosition,
    pub playing: bool,
}

/// Computes one frame into `CompiledShow::mixes`. `focus` is the capability whose FX Chain is
/// recorded.
///
/// While a group is blind, the blind mix comes first, into `Mixes::blind`;
/// `CompiledShow::set_blind_groups` must have run for these groups. The output comes last, because
/// the targets keep its state. Under Blackout the light of the show also goes into
/// `CompiledShow::show_dmx`.
pub(crate) fn tick(
    show: &mut CompiledShow,
    live: &LiveProgram,
    position: FramePosition,
    perform: PerformNow<'_>,
    focus: Option<Uuid>,
    console: FrameConsole<'_>,
) {
    let FrameConsole {
        blackout,
        held,
        blind_group_ids,
    } = console;
    let mix = |show: &mut CompiledShow, pass: MixPass<'_>| {
        mix_pass(show, live, position, perform, focus, pass);
    };
    if !blind_group_ids.is_empty() {
        mix(show, MixPass::Blind(blind_group_ids));
    }
    mix(show, MixPass::Output(OutputSwitches { blackout, held }));
}

/// One mix of a frame: the tracks, the master `hue`, the Master Dim, then packing.
///
/// The blind mix is the mixer as if only the blind groups were on Solo. Dims that no blind group
/// holds stand full where they light a capability of one.
fn mix_pass(
    show: &mut CompiledShow,
    live: &LiveProgram,
    position: FramePosition,
    perform: PerformNow<'_>,
    focus: Option<Uuid>,
    pass: MixPass<'_>,
) {
    // The blind mix has neither Blackout nor held bytes.
    let switches = match pass {
        MixPass::Output(switches) => Some(switches),
        MixPass::Blind(_) => None,
    };
    let master = live.master();
    show.pack_defaults(pass);
    show.reset_targets(pass);
    show.mix_tracks(position, perform, live, focus, pass);
    show.order_packing(pass);
    show.turn_hues(master.hue.value());
    show.record_after_master(master.master_dim.value(), pass);
    show.scale_dimmers(master.master_dim.value());
    show.pack_played(pass);
    if let Some(OutputSwitches { blackout, held }) = switches {
        held.apply(&mut show.mixes.output.dmx);
        // Blackout only acts at the output; the show goes on behind it. The check and aimed heads
        // go out all the same, past the Master Dim, so they work on a dark stage.
        if blackout {
            show.black_out();
            held.apply(&mut show.mixes.output.dmx);
        }
    }
    show.record_output(pass);
}
