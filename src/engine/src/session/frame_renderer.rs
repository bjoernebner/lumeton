use super::client_messages::LiveFrame;
use crate::dmx::DmxUniverses;
use crate::node::ClockPosition;
use crate::prefs::Prefs;
use crate::runtime::{
    BeatClock, CompiledEffectPreview, CompiledShow, EffectPreviewClock, FixturePreviewPlan,
    FrameConsole, FramePosition, HeldBytes, LiveOutput, LiveProgram, PerformNow, PerformState,
    tick,
};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, SyncSender, TrySendError};
use std::time::{Duration, Instant};
use triple_buffer::Input;
use uuid::Uuid;

/// The most updates that wait for the renderer. What finds no room waits in the session.
pub(super) const UPDATES_ROOM: usize = 64;

/// Room for everything the renderer can give back before the session empties the channel. A frame
/// takes at most [`UPDATES_ROOM`] updates, and each gives back one message. Each of the three live
/// frames gives back one for the program before the updates and one for the program after.
pub(super) const RETIRED_ROOM: usize = UPDATES_ROOM + 2 * 3;

/// Everything the frame thread needs comes through one channel, so it never waits for a lock.
pub(super) enum RendererUpdate {
    /// The two halves only work together.
    Show {
        // Boxed, so the small variants do not carry the size of a compiled show.
        compiled_show: Box<CompiledShow>,
        live_program: Arc<LiveProgram>,
        /// The launches after they followed their clips, if that changed them.
        perform: Option<Arc<PerformState>>,
        /// A new buffer, if the stage has other universes than before.
        live_frames: Option<Input<LiveFrame>>,
    },
    FxChainFocus(Option<Uuid>),
    Pace(FramePace),
    Clock(BeatClock),
    Perform(Arc<PerformState>),
    /// The bytes held over the show.
    HeldBytes(Arc<HeldBytes>),
    EffectPreview(Option<Box<CompiledEffectPreview>>),
    BlindGroups(Arc<[Uuid]>),
}

/// The two prefs the frame thread keeps time by.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct FramePace {
    pub(super) tick_hz: f64,
    pub(super) light_ahead_ms: i32,
}

impl FramePace {
    pub(super) fn of(prefs: &Prefs) -> Self {
        Self {
            tick_hz: prefs.tick_hz(),
            light_ahead_ms: prefs.light_ahead_ms(),
        }
    }
}

/// What the renderer has replaced. It goes back to the session, because freeing a large show on the
/// frame thread could delay a frame.
#[expect(
    dead_code,
    reason = "the session only drops what comes back, it reads none of it"
)]
pub(super) enum Retired {
    /// Everything a show update replaced.
    Show {
        compiled_show: Box<CompiledShow>,
        live_program: Arc<LiveProgram>,
        perform: Option<Arc<PerformState>>,
        live_frames: Option<Input<LiveFrame>>,
    },
    Perform(Arc<PerformState>),
    HeldBytes(Arc<HeldBytes>),
    EffectPreview(Box<CompiledEffectPreview>),
    BlindGroups(Arc<[Uuid]>),
    /// What a live frame shared until it was written again.
    Shared {
        preview_plans: Option<Arc<[FixturePreviewPlan]>>,
        live_program: Option<Arc<LiveProgram>>,
        perform: Option<Arc<PerformState>>,
    },
}

/// The way back to the session. If the channel is full, the piece waits here until the next frame,
/// so the frame thread frees nothing.
struct RetiredSender {
    channel: SyncSender<Retired>,
    /// Room made once, so keeping a piece allocates nothing.
    kept: Vec<Retired>,
}

impl RetiredSender {
    /// [`RETIRED_ROOM`] is large enough that this stays empty while the session lives.
    const KEPT_ROOM: usize = 16;

    fn new(channel: SyncSender<Retired>) -> Self {
        Self {
            channel,
            kept: Vec::with_capacity(Self::KEPT_ROOM),
        }
    }

    fn send_kept(&mut self) {
        while let Some(replaced) = self.kept.pop() {
            if let Err(TrySendError::Full(replaced)) = self.channel.try_send(replaced) {
                self.kept.push(replaced);
                return;
            }
        }
    }

    /// Sending only fails for good when the session is gone, and then the process is ending.
    fn retire(&mut self, replaced: Retired) {
        let Err(TrySendError::Full(replaced)) = self.channel.try_send(replaced) else {
            return;
        };
        debug_assert!(false, "the channel back has room for every piece");
        if self.kept.len() < self.kept.capacity() {
            self.kept.push(replaced);
        }
    }
}

/// The renderer's ends of the channels to the session.
pub(super) struct RendererEnds {
    pub(super) updates: Receiver<RendererUpdate>,
    pub(super) retired: SyncSender<Retired>,
    pub(super) live_frames: Input<LiveFrame>,
}

/// Computes one frame per call on the frame thread. Updates from the session take effect at the
/// start of the next frame. A frame neither allocates nor frees.
pub struct FrameRenderer {
    compiled_show: Box<CompiledShow>,
    live_program: Arc<LiveProgram>,
    pace: FramePace,
    updates: Receiver<RendererUpdate>,
    retired: RetiredSender,
    clock: BeatClock,
    perform: Arc<PerformState>,
    /// The capability whose FX Chain is recorded.
    fx_chain_focus: Option<Uuid>,
    output: Arc<LiveOutput>,
    held_bytes: Arc<HeldBytes>,
    blind_group_ids: Arc<[Uuid]>,
    effect_preview: Option<Box<CompiledEffectPreview>>,
    effect_preview_clock: EffectPreviewClock,
    /// Has the universes of the stage of `compiled_show`.
    live_frames: Input<LiveFrame>,
}

impl std::fmt::Debug for FrameRenderer {
    /// The compiled show is far too big to print.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FrameRenderer")
            .field("pace", &self.pace)
            .finish_non_exhaustive()
    }
}

impl FrameRenderer {
    pub(super) fn new(
        compiled_show: CompiledShow,
        live_program: Arc<LiveProgram>,
        pace: FramePace,
        ends: RendererEnds,
        clock: BeatClock,
        perform: Arc<PerformState>,
        output: Arc<LiveOutput>,
    ) -> Self {
        Self {
            compiled_show: Box::new(compiled_show),
            live_program,
            pace,
            updates: ends.updates,
            retired: RetiredSender::new(ends.retired),
            clock,
            perform,
            fx_chain_focus: None,
            output,
            held_bytes: Arc::new(HeldBytes::default()),
            blind_group_ids: Arc::new([]),
            effect_preview: None,
            effect_preview_clock: EffectPreviewClock::default(),
            live_frames: ends.live_frames,
        }
    }

    pub fn tick_hz(&self) -> f64 {
        self.pace.tick_hz
    }

    /// The instant whose light a frame carries: later by the way to the lamp, or earlier if the
    /// pref is below zero.
    pub fn light_instant(&self, frame_start: Instant) -> Instant {
        let distance = Duration::from_millis(u64::from(self.pace.light_ahead_ms.unsigned_abs()));
        if self.pace.light_ahead_ms < 0 {
            // The system clock may have no instant before its own start.
            frame_start.checked_sub(distance).unwrap_or(frame_start)
        } else {
            frame_start + distance
        }
    }

    /// As the last frame rendered them, for the DMX outputs.
    pub fn dmx(&self) -> &DmxUniverses {
        &self.compiled_show.mixes.output.dmx
    }

    /// Computes the light for the instant `at` and hands the frame to the session, with the plans,
    /// the program and the perform state it was computed with.
    pub fn render_frame(&mut self, at: Instant) {
        self.retired.send_kept();
        let mut blind_changed = false;
        // At most a channel's worth per frame, so the channel back has room even while the session
        // keeps sending.
        for update in self.updates.try_iter().take(UPDATES_ROOM) {
            match update {
                RendererUpdate::Show {
                    compiled_show,
                    live_program,
                    perform,
                    live_frames,
                } => {
                    blind_changed = true;
                    let replaced = Retired::Show {
                        compiled_show: std::mem::replace(&mut self.compiled_show, compiled_show),
                        live_program: std::mem::replace(&mut self.live_program, live_program),
                        perform: perform
                            .map(|perform| std::mem::replace(&mut self.perform, perform)),
                        live_frames: live_frames.map(|live_frames| {
                            std::mem::replace(&mut self.live_frames, live_frames)
                        }),
                    };
                    self.retired.retire(replaced);
                }
                RendererUpdate::FxChainFocus(focus) => self.fx_chain_focus = focus,
                RendererUpdate::Pace(pace) => self.pace = pace,
                RendererUpdate::Clock(clock) => self.clock = clock,
                RendererUpdate::Perform(perform) => {
                    let old = std::mem::replace(&mut self.perform, perform);
                    self.retired.retire(Retired::Perform(old));
                }
                RendererUpdate::HeldBytes(held_bytes) => {
                    let old = std::mem::replace(&mut self.held_bytes, held_bytes);
                    self.retired.retire(Retired::HeldBytes(old));
                }
                RendererUpdate::BlindGroups(blind_group_ids) => {
                    blind_changed = true;
                    let old = std::mem::replace(&mut self.blind_group_ids, blind_group_ids);
                    self.retired.retire(Retired::BlindGroups(old));
                }
                RendererUpdate::EffectPreview(effect_preview) => {
                    if let Some(old) = std::mem::replace(&mut self.effect_preview, effect_preview) {
                        self.retired.retire(Retired::EffectPreview(old));
                    }
                }
            }
        }
        // These depend on the blind groups and the show, not on the frame.
        if blind_changed {
            self.compiled_show.set_blind_groups(&self.blind_group_ids);
        }
        let clock = self.clock;
        // Every beat of the frame comes from this tempo map.
        let tempo_map = &self.compiled_show.tempo_map;
        let seconds = clock.program_seconds_at(tempo_map, at);
        let beat = clock.program_beat_at(tempo_map, at);
        let audio_rests = clock.audio_rests();
        let tempo = ClockPosition {
            beat: clock.beat_at(tempo_map, at),
            seconds: clock.seconds_at(at),
        };
        let perform_beat = clock.perform_beat_at(tempo_map, at);
        let playing = clock.playing();
        let bpm = clock.bpm_at(tempo_map, at);
        let preview_position = self.effect_preview_clock.advance(at, playing, tempo, bpm);
        let jump_beat = clock.jump_beat_at(tempo_map, at);
        let meter = tempo_map.meter_at(beat);
        let (beat_in_bar, _) = clock.beat_in_bar_at(tempo_map, at);
        let blackout = self.output.blackout.value();
        tick(
            &mut self.compiled_show,
            &self.live_program,
            FramePosition {
                program_beat: beat,
                program_tempo: !audio_rests,
                tempo,
                playing,
            },
            PerformNow {
                state: &self.perform,
                beat: perform_beat,
            },
            self.fx_chain_focus,
            FrameConsole {
                blackout,
                held: &self.held_bytes,
                blind_group_ids: &self.blind_group_ids,
            },
        );
        let effect_preview = self
            .effect_preview
            .as_mut()
            .map(|effect_preview| effect_preview.render(preview_position));
        // An older frame that the session has let go of, overwritten in place.
        let frame = self.live_frames.input_buffer_mut();
        frame.beat = beat;
        frame.tempo_beat = tempo.beat;
        frame.seconds = seconds;
        frame.playing = playing;
        frame.audio_rests = audio_rests;
        frame.jump_beat = jump_beat;
        frame.bpm = bpm;
        frame.meter = meter;
        frame.beat_in_bar = beat_in_bar;
        frame.dmx.copy_from(&self.compiled_show.mixes.output.dmx);
        frame.fx_chain = self.compiled_show.mixes.output.fx_chain;
        frame
            .show_mix
            .write(blackout.then_some(&self.compiled_show.show_dmx));
        let blind = !self.blind_group_ids.is_empty();
        frame
            .blind_mix
            .write(blind.then_some(&self.compiled_show.mixes.blind.dmx));
        if blind {
            frame.blind_fx_chain = self.compiled_show.mixes.blind.fx_chain;
        }
        let preview_plans = share(&mut frame.preview_plans, &self.compiled_show.preview_plans);
        let live_program = share(&mut frame.live_program, &self.live_program);
        let perform = share(&mut frame.perform, &self.perform);
        if preview_plans.is_some() || live_program.is_some() || perform.is_some() {
            self.retired.retire(Retired::Shared {
                preview_plans,
                live_program,
                perform,
            });
        }
        frame.perform_beat = perform_beat;
        frame.effect_preview = effect_preview;
        self.live_frames.publish();
    }
}

/// Lets a frame share `current` and returns what it shared before. Dropping that here could free it
/// on the frame thread.
fn share<T: ?Sized>(shared: &mut Arc<T>, current: &Arc<T>) -> Option<Arc<T>> {
    (!Arc::ptr_eq(shared, current)).then(|| std::mem::replace(shared, Arc::clone(current)))
}
