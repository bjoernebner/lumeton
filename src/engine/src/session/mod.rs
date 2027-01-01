//! The engine as one object. `Session` holds the show with its history, the transport, the live
//! state, the library and the prefs, and handles every message of a client or a MIDI input. After
//! an edit it compiles the show for the `FrameRenderer`; what clients should hear goes out as
//! `Outgoing`. The engine thread owns it alone.

mod client_messages;
mod clock;
mod console;
mod controller;
mod daw;
mod effect_preview;
mod factory_gobos;
mod fixture_file;
mod frame_renderer;
mod gesture;
mod handle;
mod held_lights;
mod library;
mod perform;
mod prefs_store;
mod program_audio_files;
mod program_control;
mod response;
mod show_file;
mod source_files;
mod tempo;

pub use crate::input_source::InputSource;
#[cfg(test)]
pub(crate) use client_messages::publishes_show;
pub use client_messages::{Outgoing, Recipient};
pub(crate) use console::ConsoleMessageError;
pub use controller::{ControllerFeedback, ControllerLedState};
pub use fixture_file::{FixtureFileJob, ReadFixtureFile};
pub use frame_renderer::FrameRenderer;
pub use program_control::MidiHandled;
pub(crate) use response::News;
pub use response::{Handled, HostRequest};
#[cfg(test)]
pub(crate) use response::{Reply, Response};
pub(crate) use tempo::TapError;

use crate::compile::{CompileError, Compiled, compile};
use crate::dmx::StageUniverses;
use crate::library::{Library, LibraryEntryKind, LibraryError};
use crate::midi::MidiInput;
use crate::model::ShowError;
use crate::model::{History, Show, ShowFile};
use crate::persistence::DocumentFileError;
use crate::prefs::{
    ConsoleState, ControllerAssignment, DmxOutputAssignment, Prefs, PrefsError, PrefsFile,
    ProgramControl, UsbConverter,
};
use crate::remote_key::RemoteKey;
use crate::runtime::{BeatClock, TapRun};
use crate::runtime::{LiveOutput, LiveProgram, PerformState, TempoMap};
use crate::source_file::{ImportError, SourceOfferError};
use crate::source_store::{SourceMissing, SourceStore};
use client_messages::LiveFrame;
use clock::ProgramClock;
use frame_renderer::{FramePace, RendererEnds, RendererUpdate, Retired};
use gesture::Gesture;
use held_lights::HeldLights;
use prefs_store::PrefsStore;
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, SyncSender, TrySendError};
use std::time::Instant;
use triple_buffer::Output;
use uuid::Uuid;

#[derive(Debug, thiserror::Error)]
pub enum SessionError {
    #[error("Stop playback first: this takes away the program that plays.")]
    ProgramSwitchWhilePlaying,
    #[error("Stop playback first: this changes the stage the show plays on.")]
    StageChangeWhilePlaying,
    #[error(transparent)]
    Show(#[from] ShowError),
    #[error(transparent)]
    Compile(#[from] CompileError),
    #[error(transparent)]
    Library(#[from] LibraryError),
    #[error(transparent)]
    Prefs(#[from] PrefsError),
    #[error("Show has no path yet.")]
    ShowHasNoPath,
    #[error("Path {path} is not absolute.")]
    PathNotAbsolute { path: PathBuf },
    #[error("{path} is imported one DMX mode at a time, and the import names none.")]
    ModeNotNamed { path: PathBuf },
    #[error(transparent)]
    File(#[from] DocumentFileError),
    #[error(transparent)]
    FixtureFile(#[from] ImportError),
    #[error(transparent)]
    SourceOffer(#[from] SourceOfferError),
    #[error(transparent)]
    SourceMissing(SourceMissing),
    #[error("The gesture was undone, its result does not compile: {0}")]
    GestureDiscarded(CompileError),
    #[error("{op} is not a gesture edit.")]
    NotAGestureEdit { op: String },
    #[error("{kind} entries of the library are not handed out whole.")]
    NotHandedOut { kind: LibraryEntryKind },
    #[error(transparent)]
    Console(#[from] ConsoleMessageError),
    #[error(
        "{op} reaches into the computer Lumeton runs on, which only the Lumeton desktop app may."
    )]
    DesktopOnly { op: String },
}

#[derive(Clone, Debug)]
pub struct SessionStart {
    pub prefs: Prefs,
    /// From the prefs file.
    pub console: ConsoleState,
    /// From the prefs file.
    pub remote_key: Option<RemoteKey>,
    pub prefs_path: PathBuf,
    pub library: Library,
    pub sources: SourceStore,
    /// The assets that ship with the app. A relative audio path in a show names a file in them.
    pub assets: PathBuf,
    /// The source of new ids, random in the app.
    pub new_id: fn() -> Uuid,
}

/// Prefs file and library lie inside `folder`, so tests never write into the working directory.
#[cfg(test)]
pub(crate) fn test_start(folder: &Path) -> SessionStart {
    SessionStart {
        prefs: Prefs::default(),
        console: ConsoleState::default(),
        remote_key: None,
        prefs_path: folder.join("prefs.json"),
        library: Library::new(
            crate::library::FactoryLibrary::default(),
            crate::library::UserLibrary::new(folder.join("library")),
        ),
        sources: SourceStore::new(folder.join("sources")),
        assets: folder.to_path_buf(),
        new_id: Uuid::new_v4,
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Playhead {
    pub beat: f64,
    pub seconds: f64,
    pub playing: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ProgramAudio {
    /// `None` without audio, or if its file is missing.
    pub path: Option<String>,
    pub volume: f32,
    pub muted: bool,
    /// False with a tempo from outside, even while the program plays.
    pub playing: bool,
    pub file_seconds: f64,
}

pub(crate) fn file_seconds(seconds: f64, offset_ms: i64) -> f64 {
    seconds - offset_ms as f64 / 1000.0
}

/// The editable show and everything around it. The frame thread gets its work through a
/// [`FrameRenderer`]: knobs, faders and Blackout through atomics, everything else over a channel.
pub struct Session {
    history: History,
    renderer_updates: SyncSender<RendererUpdate>,
    /// Updates that found no room in the channel, the oldest first.
    waiting_updates: VecDeque<RendererUpdate>,
    /// What the renderer has replaced, to be freed here.
    retired: Receiver<Retired>,
    live_frames: Output<LiveFrame>,
    output: Arc<LiveOutput>,
    /// Shared with the frame thread: a knob stores its value here and plays at once.
    live_program: Arc<LiveProgram>,
    clock: ProgramClock,
    /// The program beat at which Stop over MIDI came, for a Continue without a position. Whatever
    /// else moves the playhead ends it.
    midi_stopped_at: Option<f64>,
    tap_run: TapRun,
    /// Who holds the nudge of the beat.
    nudged_by: Option<InputSource>,
    /// Whether the MIDI clock or the Link session that leads the tempo arrives.
    outside_tempo: tempo::OutsideTempoWatch,
    perform: Arc<PerformState>,
    active_program: Uuid,
    /// Not part of the history, like the active program.
    active_stage: Uuid,
    /// The stage at the last save or open. Choosing another one makes the show unsaved without an
    /// undo step.
    saved_stage: Uuid,
    /// For each added stage the one that played before, so undoing the addition goes back to it.
    stage_before: HashMap<Uuid, Uuid>,
    path: Option<PathBuf>,
    /// `output` carries Blackout to the frame thread.
    prefs: PrefsStore,
    library: Library,
    gesture: Option<Gesture>,
    held_lights: HeldLights,
    /// The files the fixture types come from, by hash. Read once, and looked for again when a show
    /// or stage opens.
    source_files: source_files::SourceFiles,
    factory_gobos: factory_gobos::FactoryGobos,
    program_audio_files: program_audio_files::ProgramAudioFiles,
    demo_show: PathBuf,
    new_id: fn() -> Uuid,
    /// In the order they were named.
    blind_group_ids: Vec<Uuid>,
    preview: Option<effect_preview::Preview>,
    controllers: controller::Controllers,
    /// Their pads end with the next frame.
    ended_daw_notes: Vec<InputSource>,
    /// What the clients have not heard yet. Every way into the session ends by sending it.
    news: News,
    /// What went wrong at the start, for the first client.
    unheard_at_start: Vec<String>,
}

impl std::fmt::Debug for Session {
    /// The show is far too big to print; the file tells sessions apart.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Session")
            .field("path", &self.path)
            .finish_non_exhaustive()
    }
}

impl Session {
    pub fn new(start: SessionStart) -> Result<(Self, FrameRenderer), CompileError> {
        Self::start(blank_show_file(start.new_id), None, start)
    }

    pub fn open(
        path: impl AsRef<Path>,
        start: SessionStart,
    ) -> Result<(Self, FrameRenderer), SessionError> {
        let path = path.as_ref();
        let file = show_file::read_show_file(path)?;
        Ok(Self::start(file, Some(path.to_path_buf()), start)?)
    }

    /// For tests that build their own show. It has no file and plays on its first stage.
    #[cfg(test)]
    pub(crate) fn with_show(
        show: Show,
        start: SessionStart,
    ) -> Result<(Self, FrameRenderer), CompileError> {
        let active_stage_id = show.stages().front().ok_or(ShowError::NoStage)?.id;
        Self::start(
            ShowFile {
                active_stage_id,
                relative_audio_paths: BTreeMap::new(),
                show,
            },
            None,
            start,
        )
    }

    fn start(
        file: ShowFile,
        path: Option<PathBuf>,
        start: SessionStart,
    ) -> Result<(Self, FrameRenderer), CompileError> {
        let history = History::new(file.show);
        let active_program = program_to_play(history.present(), None)?;
        let active_stage = file.active_stage_id;
        let Compiled {
            show: compiled_show,
            live,
        } = compile(history.present(), active_program, active_stage)?;
        let (renderer_updates, updates) = mpsc::sync_channel(frame_renderer::UPDATES_ROOM);
        let (retire, retired) = mpsc::sync_channel(frame_renderer::RETIRED_ROOM);
        let live_program = Arc::new(live);
        let perform = Arc::new(PerformState::default());
        let (rendered_frames, live_frames) =
            client_messages::live_frames(&compiled_show, &live_program, &perform);
        let output = LiveOutput::new();
        output.blackout.store(start.console.blackout);
        let mut session = Self {
            history,
            renderer_updates,
            waiting_updates: VecDeque::new(),
            retired,
            live_frames,
            output: Arc::new(output),
            live_program,
            clock: ProgramClock::stopped(compiled_show.tempo_map.clone()),
            midi_stopped_at: None,
            tap_run: TapRun::default(),
            nudged_by: None,
            outside_tempo: tempo::OutsideTempoWatch::default(),
            perform,
            active_program,
            active_stage,
            saved_stage: active_stage,
            stage_before: HashMap::new(),
            path,
            prefs: PrefsStore::new(
                PrefsFile {
                    prefs: start.prefs,
                    console: start.console,
                    remote_key: start.remote_key,
                },
                start.prefs_path,
            ),
            library: start.library,
            gesture: None,
            held_lights: HeldLights::default(),
            source_files: source_files::SourceFiles::new(start.sources, start.new_id),
            factory_gobos: factory_gobos::FactoryGobos::new(
                start.assets.join("library").join("gobos"),
            ),
            demo_show: start.assets.join("shows").join("demo.lum"),
            program_audio_files: program_audio_files::ProgramAudioFiles::new(start.assets),
            new_id: start.new_id,
            blind_group_ids: Vec::new(),
            preview: None,
            controllers: controller::Controllers::default(),
            ended_daw_notes: Vec::new(),
            news: News::default(),
            unheard_at_start: Vec::new(),
        };
        let beat_clock = session.beat_clock_for(session.prefs.current().tempo(), Instant::now());
        session.clock.set(beat_clock);
        session.load_controllers(Instant::now());
        if let Err(error) = session.prefs.complete_remote_key() {
            session.news.report(&error);
        }
        for line in session
            .source_files
            .look_again_in(session.history.present())
        {
            session.news.report(&line);
        }
        session.unheard_at_start = std::mem::take(&mut session.news.lines);
        session
            .program_audio_files
            .look_again_in(session.history.present());
        let renderer = FrameRenderer::new(
            compiled_show,
            Arc::clone(&session.live_program),
            FramePace::of(session.prefs.current()),
            RendererEnds {
                updates,
                retired: retire,
                live_frames: rendered_frames,
            },
            session.clock.beat_clock(),
            Arc::clone(&session.perform),
            Arc::clone(&session.output),
        );
        Ok((session, renderer))
    }

    /// The host opens those whose universe the stage has.
    pub fn dmx_outputs(&self) -> &[DmxOutputAssignment] {
        self.prefs.current().dmx_outputs()
    }

    pub fn usb_converters(&self) -> &[UsbConverter] {
        self.prefs.current().usb_converters()
    }

    /// The host lets other devices in with it; `None` while remote access is off.
    pub fn remote_key(&self) -> Option<&RemoteKey> {
        self.prefs.remote_key()
    }

    /// Called when the host could not open the port. Switches the pref off, so the menu is right
    /// and the next start does not try again.
    pub fn refuse_remote_access(&mut self) -> Vec<Outgoing> {
        let prefs = self.prefs.current().clone().with_remote_access(false);
        if let Err(error) = self.prefs.put(prefs) {
            self.news.report(&error);
        }
        self.news.show = true;
        self.tell_everyone()
    }

    /// The host opens the input.
    pub fn program_control(&self) -> &ProgramControl {
        self.prefs.current().program_control()
    }

    /// The host opens the input.
    pub fn daw_input(&self) -> Option<&MidiInput> {
        self.prefs.current().daw_input()
    }

    /// The host opens the inputs.
    pub fn controllers(&self) -> &[ControllerAssignment] {
        self.prefs.current().controllers()
    }

    /// Those of the compiled show, which every frame renders.
    pub fn stage_universes(&self) -> &StageUniverses {
        self.live_frames.output_buffer().dmx.numbers()
    }

    pub(crate) fn dirty(&self) -> bool {
        self.history.dirty() || self.active_stage != self.saved_stage
    }

    pub(super) fn mark_saved(&mut self) {
        self.history.mark_saved();
        self.saved_stage = self.active_stage;
    }

    pub(crate) fn playhead(&self) -> Playhead {
        self.playhead_at(Instant::now())
    }

    fn playhead_at(&self, now: Instant) -> Playhead {
        Playhead {
            beat: self.clock.playhead_beat(now),
            seconds: self.clock.seconds(now),
            playing: self.clock.playing(),
        }
    }

    pub fn program_audio(&self, now: Instant) -> ProgramAudio {
        let playhead = self.playhead_at(now);
        let program = self.active_program();
        ProgramAudio {
            path: program
                .and_then(|program| program.audio_path.clone())
                .filter(|path| !self.program_audio_files.is_missing(path)),
            volume: self.prefs.console().audio_volume.fraction(),
            muted: self.prefs.console().audio_muted,
            playing: playhead.playing && !self.clock.beat_clock().audio_rests(),
            file_seconds: file_seconds(
                playhead.seconds,
                program.map(|program| program.audio_offset_ms).unwrap_or(0),
            ),
        }
    }

    /// Updates arrive in the order given.
    fn send_to_renderer(&mut self, update: RendererUpdate) {
        self.waiting_updates.push_back(update);
        self.hand_over_updates();
    }

    /// The host calls this after every frame, even without a client, so updates that found no room
    /// can follow.
    pub fn frame_rendered(&mut self) {
        self.end_daw_notes();
        self.hand_over_updates();
    }

    /// Sends the waiting updates as far as there is room and never waits for the frame thread.
    /// Frees what earlier updates replaced first, so that does not pile up.
    fn hand_over_updates(&mut self) {
        self.retired.try_iter().for_each(drop);
        while let Some(update) = self.waiting_updates.pop_front() {
            match self.renderer_updates.try_send(update) {
                Ok(()) => {}
                Err(TrySendError::Full(update)) => {
                    self.waiting_updates.push_front(update);
                    return;
                }
                // The renderer is gone, so there is nothing to update.
                Err(TrySendError::Disconnected(_)) => {
                    self.waiting_updates.clear();
                    return;
                }
            }
        }
    }

    /// Sends both halves of the program and the launches in one update, so no frame mixes old and
    /// new. A stage with other universes also gets a new buffer for the live frames.
    fn send_show(&mut self, compiled: Compiled, now: Instant) {
        let Compiled {
            show: compiled_show,
            live,
        } = compiled;
        self.clock.set_tempo_map(compiled_show.tempo_map.clone());
        self.keep_blind_groups_of_show();
        let perform = self.perform_carried_over(&live, now).map(Arc::new);
        if let Some(perform) = &perform {
            self.perform = Arc::clone(perform);
        }
        self.live_program = Arc::new(live);
        let universes = compiled_show.mixes.output.dmx.numbers();
        let live_frames =
            (universes != self.live_frames.output_buffer().dmx.numbers()).then(|| {
                let (rendered_frames, live_frames) =
                    client_messages::live_frames(&compiled_show, &self.live_program, &self.perform);
                self.live_frames = live_frames;
                rendered_frames
            });
        self.send_to_renderer(RendererUpdate::Show {
            compiled_show: Box::new(compiled_show),
            live_program: Arc::clone(&self.live_program),
            perform,
            live_frames,
        });
    }

    /// Replaces the show without replacing the live handles.
    pub(super) fn install_show(
        &mut self,
        file: ShowFile,
        path: Option<PathBuf>,
        now: Instant,
    ) -> Result<(), CompileError> {
        let history = History::new(file.show);
        let active_program = program_to_play(history.present(), None)?;
        let active_stage = file.active_stage_id;
        let compiled = compile(history.present(), active_program, active_stage)?;
        self.history = history;
        self.program_audio_files
            .look_again_in(self.history.present());
        self.path = path;
        self.active_program = active_program;
        self.active_stage = active_stage;
        self.saved_stage = active_stage;
        self.stage_before.clear();
        self.gesture = None;
        self.stop_transport();
        self.take_start_tempo(&compiled.show.tempo_map, now);
        self.held_lights = HeldLights::default();
        if !self.blind_group_ids.is_empty() {
            self.set_blind_groups(Vec::new());
        }
        self.send_show(compiled, now);
        self.send_held_bytes();
        self.follow_effect_preview();
        self.news.show = true;
        Ok(())
    }

    /// An older show may fail to compile, for example with another active program. Then nothing
    /// changes.
    pub(crate) fn undo(&mut self, now: Instant) -> Result<(), SessionError> {
        let Some(previous) = self.history.previous() else {
            return Ok(());
        };
        let prepared = self.prepare_on(previous, self.stage_after_undo(previous))?;
        self.refuse_while_playing(&prepared)?;
        self.history.undo();
        self.step_to(prepared, now);
        Ok(())
    }

    /// See [`Session::undo`].
    pub(crate) fn redo(&mut self, now: Instant) -> Result<(), SessionError> {
        let Some(next) = self.history.next() else {
            return Ok(());
        };
        let prepared = self.prepare(next)?;
        self.refuse_while_playing(&prepared)?;
        self.history.redo();
        self.step_to(prepared, now);
        Ok(())
    }

    pub(super) fn step_to(&mut self, prepared: PreparedShow, now: Instant) {
        self.switch_to(prepared, now);
        self.news.show = true;
    }

    /// Refused while playing, because another program would stop the show and another stage would
    /// play it on other fixtures. Only choosing a program is allowed, since that starts it from
    /// bar 1 ([`Session::start_program`]).
    pub(super) fn refuse_while_playing(&self, next: &PreparedShow) -> Result<(), SessionError> {
        if !self.clock.playing() {
            return Ok(());
        }
        if next.program != self.active_program {
            return Err(SessionError::ProgramSwitchWhilePlaying);
        }
        if next.stage != self.active_stage {
            return Err(SessionError::StageChangeWhilePlaying);
        }
        Ok(())
    }

    /// Compiles `show` before it becomes the present. Keeps the active program if `show` has it,
    /// otherwise plays the first one.
    pub(super) fn prepare(&self, show: &Show) -> Result<PreparedShow, CompileError> {
        self.prepare_on(show, self.stage_kept(show))
    }

    /// The active stage if `show` has it, otherwise the next one after it or the nearest before it.
    /// If the two shows share no stage, the first one.
    pub(super) fn stage_kept(&self, show: &Show) -> Uuid {
        let has = |id: Uuid| show.stages().iter().any(|stage| stage.id == id);
        if has(self.active_stage) {
            return self.active_stage;
        }
        let present = self.history.present().stages();
        let neighbor = present
            .iter()
            .position(|stage| stage.id == self.active_stage)
            .and_then(|index| {
                let after = present.iter().skip(index + 1);
                let before = present.iter().take(index).rev();
                after
                    .chain(before)
                    .map(|stage| stage.id)
                    .find(|id| has(*id))
            });
        neighbor
            .or_else(|| show.stages().front().map(|stage| stage.id))
            .unwrap_or(self.active_stage)
    }

    /// If the undo takes back the stage that plays, this is the one that played before it.
    fn stage_after_undo(&self, show: &Show) -> Uuid {
        let has = |id: &Uuid| show.stages().iter().any(|stage| stage.id == *id);
        if has(&self.active_stage) {
            return self.active_stage;
        }
        self.stage_before
            .get(&self.active_stage)
            .copied()
            .filter(has)
            .unwrap_or_else(|| self.stage_kept(show))
    }

    /// [`Session::prepare`] on `stage`.
    pub(super) fn prepare_on(
        &self,
        show: &Show,
        stage: Uuid,
    ) -> Result<PreparedShow, CompileError> {
        let program = program_to_play(show, Some(self.active_program))?;
        let stage = stage_to_play(show, stage)?;
        Ok(PreparedShow {
            program,
            stage,
            compiled: compile(show, program, stage)?,
        })
    }

    /// The show it was compiled from must be the present by now.
    pub(super) fn switch_to(&mut self, prepared: PreparedShow, now: Instant) {
        if prepared.program != self.active_program {
            self.active_program = prepared.program;
            self.stop_transport();
            self.take_start_tempo(&prepared.compiled.show.tempo_map, now);
        }
        // The playhead stays: whoever compares two stages looks at the same place of the program.
        self.active_stage = prepared.stage;
        let tempo_map = prepared.compiled.show.tempo_map.clone();
        self.change_clock(|clock, _| clock.follow_tempo_map(&tempo_map, now));
        self.send_show(prepared.compiled, now);
        self.send_held_bytes();
        self.follow_effect_preview();
    }

    /// `change` gets the tempo map of the program that plays.
    pub(super) fn change_clock(&mut self, change: impl FnOnce(&mut BeatClock, &TempoMap)) {
        let mut beat_clock = self.clock.beat_clock();
        change(&mut beat_clock, self.clock.tempo_map());
        self.set_clock(beat_clock);
    }

    /// Hands the clock to the renderer if it changed.
    pub(super) fn set_clock(&mut self, beat_clock: BeatClock) {
        if self.clock.set(beat_clock) {
            self.send_to_renderer(RendererUpdate::Clock(beat_clock));
        }
    }

    pub(super) fn play(&mut self, now: Instant) {
        self.midi_stopped_at = None;
        self.change_clock(|clock, tempo_map| clock.play(tempo_map, now));
    }

    /// Also empties the perform rows. A tempo from outside keeps its tempo.
    pub(super) fn stop_transport(&mut self) {
        self.midi_stopped_at = None;
        self.set_clock(self.clock.beat_clock().stopped());
        if *self.perform != PerformState::default() {
            self.replace_perform(PerformState::default());
        }
    }
}

/// A compiled show that the renderer does not have yet.
pub(super) struct PreparedShow {
    pub(super) program: Uuid,
    pub(super) stage: Uuid,
    pub(super) compiled: Compiled,
}

/// One program and one stage.
pub(super) fn blank_show_file(mut new_id: fn() -> Uuid) -> ShowFile {
    let active_stage_id = new_id();
    ShowFile {
        active_stage_id,
        relative_audio_paths: BTreeMap::new(),
        show: Show::blank(new_id(), new_id(), active_stage_id, &mut new_id),
    }
}

/// Fails when the show does not have the stage.
fn stage_to_play(show: &Show, stage: Uuid) -> Result<Uuid, ShowError> {
    show.stages()
        .iter()
        .any(|candidate| candidate.id == stage)
        .then_some(stage)
        .ok_or(ShowError::NoStage)
}

/// `current` if the show has it, otherwise the first one.
fn program_to_play(show: &Show, current: Option<Uuid>) -> Result<Uuid, ShowError> {
    let programs = show.programs();
    current
        .filter(|id| programs.iter().any(|program| program.id == *id))
        .or_else(|| programs.front().map(|program| program.id))
        .ok_or(ShowError::NoProgram)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::ShowEdit;
    use crate::model::{
        AddedClip, ClipPlace, Effect, EffectType, NewClipContent, PinValue, Program, Show,
    };
    use crate::session::Reply;
    use crate::value::Percent;

    /// The track of `All Dim`.
    pub(super) const TRACK: Uuid = Uuid::from_u128(1);
    pub(super) const EFFECT: Uuid = Uuid::from_u128(2);
    pub(super) const PROGRAM: Uuid = Uuid::from_u128(5);
    pub(super) const CONTROL: Uuid = Uuid::from_u128(7);
    pub(super) const CLIP: Uuid = Uuid::from_u128(8);
    pub(super) const UI: InputSource = InputSource::LocalClient(1);

    pub(super) fn session() -> Session {
        session_and_renderer().0
    }

    /// A blank show with `effect`; the track of `All Dim` is `TRACK`.
    fn show_with(effect: Effect) -> Show {
        let show = Show::blank(
            Uuid::from_u128(4),
            PROGRAM,
            Uuid::from_u128(6),
            &mut Uuid::new_v4,
        )
        .edited(ShowEdit::PutEffect(effect))
        .expect("effect");
        let mut program = show.programs()[0].clone();
        program.tracks[0].id = TRACK;
        show.edited(ShowEdit::PutProgram(program)).expect("program")
    }

    /// Prefs file and library lie in a folder that lives as long as the test's thread.
    fn session_with(show: Show) -> (Session, FrameRenderer) {
        thread_local! {
            static FOLDERS: std::cell::RefCell<Vec<tempfile::TempDir>> =
                const { std::cell::RefCell::new(Vec::new()) };
        }
        let folder = tempfile::tempdir().unwrap();
        let start = test_start(folder.path());
        FOLDERS.with_borrow_mut(|folders| folders.push(folder));
        Session::with_show(show, start).expect("show")
    }

    pub(super) fn session_and_renderer() -> (Session, FrameRenderer) {
        let effect = Effect::new(EFFECT, "New Effect".to_string(), EffectType::Dim);
        session_with(show_with(effect))
    }

    /// The track plays `CLIP`, 16 beats from the program start, whose effect has the percent
    /// control `CONTROL`.
    pub(super) fn session_with_percent_control() -> Session {
        let effect = Effect::new(EFFECT, "New Effect".to_string(), EffectType::Dim)
            .with_output_control(CONTROL, "Level", PinValue::Percent(Percent::ZERO));
        let show = show_with(effect)
            .edited(ShowEdit::AddClip {
                track_id: TRACK,
                clip: AddedClip {
                    clip_id: CLIP,
                    place: ClipPlace::Start(0.0),
                    length: 16.0,
                    content: NewClipContent::Effect(EFFECT),
                },
            })
            .expect("clip");
        session_with(show).0
    }

    /// The group of `TRACK`.
    pub(super) fn group_id(session: &Session) -> Uuid {
        session.history.present().groups()[0].id
    }

    /// The blend fader of the group of `TRACK`.
    pub(super) fn blend_message(session: &Session, fraction: f32) -> String {
        let group_id = group_id(session);
        format!(
            r#"{{"formatVersion":1,"type":"console","body":{{"kind":"blend","groupId":"{group_id}","value":{fraction}}}}}"#
        )
    }

    pub(super) fn committed_blend(session: &Session) -> f32 {
        let mix = session.history.present().groups()[0].mix();
        mix.expect("a group that plays effects").blend.fraction()
    }

    pub(super) fn command(op: &str, body: &str) -> String {
        format!(
            r#"{{"formatVersion":1,"type":"command","requestId":"{op}","op":"{op}","body":{body}}}"#
        )
    }

    pub(super) fn console_message(body: &str) -> String {
        format!(r#"{{"formatVersion":1,"type":"console","body":{body}}}"#)
    }

    pub(super) fn mute(session: &Session, on: bool) -> String {
        let group_id = group_id(session);
        format!(
            r#"{{"formatVersion":1,"type":"console","body":{{"kind":"mute","groupId":"{group_id}","on":{on}}}}}"#
        )
    }

    /// In the live strip; `muted` asks the show.
    pub(super) fn live_muted(session: &Session) -> bool {
        session
            .live_program
            .strip(group_id(session))
            .is_some_and(|strip| strip.mute.value())
    }

    pub(super) fn muted(session: &Session) -> bool {
        session.history.present().groups()[0].muted
    }

    /// A `program.put` for an existing or a new program after `change`.
    pub(super) fn put_program(
        session: &Session,
        id: Uuid,
        change: impl FnOnce(&mut Program),
    ) -> String {
        let show = session.history.present();
        let mut program = match show.program(id) {
            Ok(program) => program.clone(),
            Err(_) => Program::blank(
                id,
                show.all_groups().map(|group| group.id),
                &mut Uuid::new_v4,
            ),
        };
        change(&mut program);
        command(
            "program.put",
            &serde_json::to_string(&program).expect("json"),
        )
    }

    pub(super) fn is_applied(response: &Response) -> bool {
        matches!(&response.reply, Reply::Ack(ack) if ack.ok)
    }
}
