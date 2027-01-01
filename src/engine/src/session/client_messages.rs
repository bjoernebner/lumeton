use super::Session;
use crate::dmx::DmxUniverses;
use crate::library::{LibraryListing, MovedLibraryEntry};
use crate::model::{Effect, FixtureType, Meter, MeterDenominator, MeterNumerator, ShowError};
use crate::protocol::{
    HostDevices, LiveBlind, LiveMessage, ServerMessage, SessionState, ShowMessage, encode,
};
use crate::remote_key::RemoteKey;
use crate::runtime::{
    CompiledShow, EffectPreviewFrame, FixturePreview, FixturePreviewPlan, FxChain, LiveProgram,
    PerformNow, PerformState, TempoMap, previews_from_dmx,
};
use crate::value::Bpm;
use std::sync::Arc;
use triple_buffer::{Input, Output, triple_buffer};

/// The universes of a mix that only some frames have. The room is made once, so the frame thread
/// allocates nothing.
#[derive(Clone)]
pub(super) struct SideMix {
    in_frame: bool,
    dmx: DmxUniverses,
}

impl SideMix {
    fn room_like(dmx: &DmxUniverses) -> Self {
        Self {
            in_frame: false,
            dmx: dmx.clone(),
        }
    }

    pub(super) fn write(&mut self, computed: Option<&DmxUniverses>) {
        self.in_frame = computed.is_some();
        if let Some(computed) = computed {
            self.dmx.copy_from(computed);
        }
    }

    fn dmx(&self) -> Option<&DmxUniverses> {
        self.in_frame.then_some(&self.dmx)
    }
}

/// What the frame thread computed for one frame, which the session turns into the live message. The
/// frames lie in a triple buffer, so neither side waits for the other.
#[derive(Clone)]
pub(super) struct LiveFrame {
    pub(super) beat: f64,
    /// The beat that the pads, their effects and the metronome lamps count.
    pub(super) tempo_beat: f64,
    pub(super) seconds: f64,
    pub(super) playing: bool,
    /// With a tempo from outside.
    pub(super) audio_rests: bool,
    /// Where a waiting seek will land.
    pub(super) jump_beat: Option<f64>,
    /// The tempo of the beat clock.
    pub(super) bpm: Bpm,
    /// At the playhead.
    pub(super) meter: Meter,
    /// For the metronome lamps.
    pub(super) beat_in_bar: f64,
    /// For the stage the frame was rendered for.
    pub(super) dmx: DmxUniverses,
    pub(super) fx_chain: FxChain,
    /// The light that Blackout holds back; empty without Blackout.
    pub(super) show_mix: SideMix,
    /// Empty without a blind group.
    pub(super) blind_mix: SideMix,
    /// Only valid while the frame has a blind mix.
    pub(super) blind_fx_chain: FxChain,
    pub(super) preview_plans: Arc<[FixturePreviewPlan]>,
    pub(super) live_program: Arc<LiveProgram>,
    pub(super) perform: Arc<PerformState>,
    pub(super) perform_beat: f64,
    /// `None` while no effect is previewed.
    pub(super) effect_preview: Option<EffectPreviewFrame>,
}

/// A buffer with room for the universes of the show's stage. A stage with other universes needs a
/// new one, which the session makes because the frame thread never allocates. It holds no frame
/// until the first is rendered.
pub(super) fn live_frames(
    compiled_show: &CompiledShow,
    live_program: &Arc<LiveProgram>,
    perform: &Arc<PerformState>,
) -> (Input<LiveFrame>, Output<LiveFrame>) {
    triple_buffer(&LiveFrame {
        beat: 0.0,
        tempo_beat: 0.0,
        seconds: 0.0,
        playing: false,
        audio_rests: false,
        jump_beat: None,
        bpm: Bpm::DEFAULT,
        meter: Meter {
            numerator: MeterNumerator::FOUR,
            denominator: MeterDenominator::Four,
        },
        beat_in_bar: 0.0,
        dmx: compiled_show.mixes.output.dmx.clone(),
        fx_chain: FxChain::new(),
        show_mix: SideMix::room_like(&compiled_show.show_dmx),
        blind_mix: SideMix::room_like(&compiled_show.mixes.blind.dmx),
        blind_fx_chain: FxChain::new(),
        preview_plans: Arc::clone(&compiled_show.preview_plans),
        live_program: Arc::clone(live_program),
        perform: Arc::clone(perform),
        perform_beat: 0.0,
        effect_preview: None,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Recipient {
    Sender,
    Everyone,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Outgoing {
    pub recipient: Recipient,
    pub text: String,
}

impl Outgoing {
    pub fn to_sender(text: String) -> Self {
        Self {
            recipient: Recipient::Sender,
            text,
        }
    }

    pub(super) fn to_everyone(text: String) -> Self {
        Self {
            recipient: Recipient::Everyone,
            text,
        }
    }
}

#[cfg(test)]
pub(crate) fn publishes_show(messages: &[Outgoing]) -> bool {
    let show = r#"{"formatVersion":1,"type":"show","#;
    messages
        .iter()
        .any(|message| message.text.starts_with(show))
}

impl Session {
    /// Never fails for a published show, because `Show::check` has already built every tempo map.
    fn show_message_body(&self) -> Result<ShowMessage<'_>, ShowError> {
        let playhead = self.playhead();
        let show = self.history.present();
        let tempo_maps = show
            .programs()
            .iter()
            .map(|program| {
                let map = TempoMap::of(program).map_err(|error| ShowError::Program {
                    program_id: program.id,
                    error,
                })?;
                Ok((program.id, map.segments().copied().collect()))
            })
            .collect::<Result<_, ShowError>>()?;
        Ok(ShowMessage {
            show,
            missing_pins: show
                .effects()
                .iter()
                .flat_map(Effect::missing_pins)
                .collect(),
            fixture_patches: show.fixture_patches(),
            fixture_type_warnings: show
                .all_fixture_types()
                .flat_map(FixtureType::warnings)
                .collect(),
            source_files: self.source_files.states(show.all_fixture_types()),
            source_offer_counts: self.source_files.offer_counts(show.all_fixture_types()),
            factory_gobos: self.factory_gobos.pictures_of(show.all_fixture_types()),
            programs_without_audio_file: self.program_audio_files.programs_without_file(show),
            removal_blocks: show.removal_blocks(),
            groups_on_stages: show.groups_on_stages(),
            tempo_maps,
            session: SessionState {
                path: self
                    .path
                    .as_ref()
                    .map(|path| path.to_string_lossy().into_owned()),
                dirty: self.dirty(),
                active_program_id: self.active_program,
                active_stage_id: self.active_stage,
                beat: playhead.beat,
                playing: playhead.playing,
                prefs: self.prefs.current(),
                remote_code: self.prefs.remote_key().map(RemoteKey::code),
            },
        })
    }

    pub(crate) fn library_listing(&self) -> LibraryListing {
        self.library.list()
    }

    /// If the show cannot be laid out, this is an `error` message that says why.
    pub fn show_message(&self) -> String {
        match self.show_message_body() {
            Ok(body) => encode(&ServerMessage::Show(Box::new(body))),
            Err(error) => encode(&ServerMessage::Error {
                message: &format!("The show could not be sent: {error}"),
                to_everyone: true,
            }),
        }
    }

    pub(super) fn library_message(
        &self,
        request_id: Option<&str>,
        moved: &[MovedLibraryEntry],
    ) -> String {
        library_message(request_id, &self.library_listing(), moved)
    }

    /// Everything a client needs before its first command. The first client also gets what went
    /// wrong at the start.
    pub fn greeting_messages(&mut self) -> Vec<String> {
        let mut messages = vec![
            encode(&ServerMessage::catalog()),
            self.library_message(None, &[]),
            self.show_message(),
        ];
        messages.append(&mut self.unheard_at_start);
        messages
    }

    /// The live message for the newest frame, `None` if there is no new one. The stage previews
    /// come from the frame's own bytes, so they show exactly what went out.
    pub fn live_message(&mut self, devices: HostDevices<'_>) -> Option<String> {
        if !self.live_frames.update() {
            return None;
        }
        let frame = self.live_frames.output_buffer();
        let previews_of = |dmx| previews_from_dmx(&frame.preview_plans, dmx);
        let previews: Vec<FixturePreview> = previews_of(&frame.dmx);
        let show_previews: Option<Vec<FixturePreview>> = frame.show_mix.dmx().map(previews_of);
        let blind_previews: Option<Vec<FixturePreview>> = frame.blind_mix.dmx().map(previews_of);
        let perform = PerformNow {
            state: &frame.perform,
            beat: frame.perform_beat,
        };
        Some(encode(&ServerMessage::Live(Box::new(LiveMessage {
            beat: frame.beat,
            tempo_beat: frame.tempo_beat,
            seconds: frame.seconds,
            playing: frame.playing,
            audio_rests: frame.audio_rests,
            jump_beat: frame.jump_beat,
            bpm: frame.bpm,
            meter_numerator: frame.meter.numerator,
            meter_denominator: frame.meter.denominator,
            beat_in_bar: frame.beat_in_bar,
            blackout: self.prefs.console().blackout,
            audio_volume: self.prefs.console().audio_volume,
            audio_muted: self.prefs.console().audio_muted,
            locked: self.prefs.console().locked,
            parameters: &frame.live_program.samples(frame.beat, perform),
            performs: &frame.live_program.performs(perform),
            previews: &previews,
            show_previews: show_previews.as_deref(),
            tick_hz: self.prefs.current().tick_hz(),
            dmx_outputs: devices.dmx_outputs,
            unusable_dmx_devices: devices.unusable_dmx_devices,
            midi_inputs: devices.midi_inputs,
            program_control_input: devices.program_control_input,
            daw_input: devices.daw_input,
            controller_inputs: devices.controller_inputs,
            bank: self.bank_frame(),
            mixer: frame.live_program.mixer(),
            audio_error: devices.audio_error,
            engine_behind: devices.engine_behind,
            fx_chain: frame.fx_chain.view(),
            blind_group_ids: &self.blind_group_ids,
            blind: blind_previews.as_deref().map(|previews| LiveBlind {
                previews,
                fx_chain: frame.blind_fx_chain.view(),
            }),
            effect_preview: frame.effect_preview.as_ref().map(EffectPreviewFrame::view),
        }))))
    }
}

fn library_message(
    request_id: Option<&str>,
    listing: &LibraryListing,
    moved: &[MovedLibraryEntry],
) -> String {
    encode(&ServerMessage::Library {
        request_id,
        factory: &listing.factory,
        user: &listing.user,
        broken_files: &listing.broken_files,
        file_errors: &listing.file_errors,
        user_folders: &listing.user_folders,
        moved,
    })
}
