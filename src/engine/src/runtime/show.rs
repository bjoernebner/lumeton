use crate::dmx::{DmxUniverse, DmxUniverses, PatchAddress, UniverseNumber};
use crate::model::{Effect, GroupMix, HueShift};
use crate::node::{ClockPosition, NodeContext};
use crate::runtime::TempoMap;
use crate::runtime::effect::{CompiledEffect, PlayedValue};
use crate::runtime::fx_chain::{
    ChainFocus, FxChain, FxChainBlend, FxChainClip, FxChainMix, FxChainSkip, FxChainTrack,
    OutputContext, after_master_mix, chain_mix, channel_base, played_mix,
};
use crate::runtime::group::CompiledGroup;
use crate::runtime::instance::{CompiledInstance, virtual_dimmer_of};
use crate::runtime::live_program::{LiveProgram, StripMix};
use crate::runtime::mixer_knobs::PlaceScale;
use crate::runtime::motion::MotionStretch;
use crate::runtime::perform::PerformNow;
use crate::runtime::preview::FixturePreviewPlan;
use crate::runtime::target::Target;
use crate::runtime::tick::{FramePosition, HeldBytes};
use crate::runtime::track::{ClipMix, ClipPlaces, CompiledTrack};
use crate::runtime::{at, at_mut};
use crate::value::Percent;
use crate::value::Value;
use std::collections::HashMap;
use std::sync::Arc;
use uuid::Uuid;

pub(crate) struct CompiledShow {
    /// What the patched fixtures send while nothing plays a channel.
    pub default_bytes: Vec<(PatchAddress, u8)>,
    pub mixes: Mixes,
    /// The order in which the instances write below the tracks and under Blackout. A Dim comes
    /// after a Color that shares a channel with it, so the light is dark.
    pub base_pack_order: Vec<usize>,
    /// The instances of each fixture, as a range of the pack orders.
    pub pack_fixtures: Vec<std::ops::Range<usize>>,
    /// The position of each instance in `base_pack_order`.
    pub pack_rank: Vec<usize>,
    pub groups: HashMap<Uuid, CompiledGroup>,
    /// By effect id; the effect of a Scene group by its track id.
    pub effects: HashMap<Uuid, CompiledEffect>,
    pub tracks: Vec<CompiledTrack>,
    /// In beats, 0 for a program without arranged clips.
    pub program_end: f64,
    /// Fixture by fixture.
    pub instances: Vec<CompiledInstance>,
    /// Shared, so each frame can carry the plans that match its bytes without a copy.
    pub preview_plans: Arc<[FixturePreviewPlan]>,
    /// A spare universe where the FX Chain packs one instance alone to read it back.
    pub fx_chain_scratch: DmxUniverse,
    pub tempo_map: TempoMap,
    /// Under Blackout: the light that would go out without it.
    pub show_dmx: DmxUniverses,
}

pub(crate) struct Mix {
    pub dmx: DmxUniverses,
    pub fx_chain: FxChain,
    /// The instances in the order they write, sorted every frame by `order_packing`, so the topmost
    /// layer gets a shared channel. The order of the last frame stays, so there is little to sort.
    pub pack_order: Vec<usize>,
    /// By instance index: the Dims this mix sets full below every track. Only the blind mix has any
    /// (`set_blind_groups`).
    pub full_dims: Vec<bool>,
}

pub(crate) struct Mixes {
    pub output: Mix,
    /// What the blind groups alone would send, never on an output.
    pub blind: Mix,
}

impl Mixes {
    fn of(&mut self, pass: MixPass<'_>) -> &mut Mix {
        match pass {
            MixPass::Output(_) => &mut self.output,
            MixPass::Blind(_) => &mut self.blind,
        }
    }
}

/// What acts on the output after the master. The blind mix has none of it.
#[derive(Clone, Copy)]
pub(crate) struct OutputSwitches<'a> {
    pub blackout: bool,
    pub held: &'a HeldBytes,
}

#[derive(Clone, Copy)]
pub(crate) enum MixPass<'a> {
    /// Every track, with Mute and Solo.
    Output(OutputSwitches<'a>),
    /// Only the tracks of these groups, whatever Mute and Solo say.
    Blind(&'a [Uuid]),
}

/// Records the FX Chain while the tracks are mixed.
struct FxChainRecorder<'a> {
    default_bytes: &'a [(PatchAddress, u8)],
    /// The order of the base layer. The other lists are still those of the last frame.
    pack_order: &'a [usize],
    full_dims: &'a [bool],
    pack_rank: &'a [usize],
    fx_chain: &'a mut FxChain,
    scratch: &'a mut DmxUniverse,
    focus: Option<ChainFocus>,
}

/// What a track plays, before Mute and Solo decide whether it counts.
#[derive(Clone, Copy)]
struct TrackEntry {
    clip: Option<FxChainClip>,
    blend: FxChainBlend,
}

/// One track at one instance of the chain, by their indexes, and what the mask lets through there.
#[derive(Clone, Copy)]
struct ChainPlace {
    track_index: usize,
    index: usize,
    mask: Percent,
}

/// Every member of the track's group that the chain takes.
fn chain_places<'a>(
    focus: Option<ChainFocus>,
    group: &'a CompiledGroup,
    track: &'a CompiledTrack,
    track_index: usize,
    instances: &'a [CompiledInstance],
) -> impl Iterator<Item = ChainPlace> + 'a {
    group
        .members
        .iter()
        .map(|member| member.instance_index)
        .filter(move |index| focus.is_some_and(|focus| focus.takes(instances, *index)))
        .map(move |index| ChainPlace {
            track_index,
            index,
            mask: track.mask_at(index).unwrap_or(Percent::ZERO),
        })
}

impl FxChainRecorder<'_> {
    fn mix(&mut self, instances: &[CompiledInstance], index: usize) -> FxChainMix {
        match at(instances, index) {
            Some(instance) => chain_mix(instance, self.default_bytes, self.scratch),
            None => FxChainMix::Empty,
        }
    }

    /// Must run after the targets are reset.
    fn record_base(&mut self, instances: &[CompiledInstance]) {
        let (base, full) = match self.focus {
            Some(ChainFocus::Mixed(index)) => (
                self.mix(instances, index),
                self.full_dims.get(index).copied().unwrap_or(false),
            ),
            Some(ChainFocus::Channel(channel)) => (
                channel_base(
                    instances,
                    self.pack_order,
                    self.full_dims,
                    channel,
                    self.default_bytes,
                    self.scratch,
                ),
                false,
            ),
            None => return,
        };
        self.fx_chain.set_base(base, full);
    }

    fn entry(&self, track: &CompiledTrack, entry: TrackEntry, place: ChainPlace) -> FxChainTrack {
        FxChainTrack {
            track_id: track.id,
            order: (
                at(self.pack_rank, place.index)
                    .copied()
                    .unwrap_or(usize::MAX),
                place.track_index,
            ),
            clip: entry.clip,
            skip_reason: None,
            blend: entry.blend,
            mask: place.mask,
            played: FxChainMix::Empty,
            mix: FxChainMix::Empty,
        }
    }

    fn record_skipped(
        &mut self,
        track: &CompiledTrack,
        entry: TrackEntry,
        place: ChainPlace,
        reason: FxChainSkip,
        instances: &[CompiledInstance],
    ) {
        let mix = self.mix(instances, place.index);
        let recorded = FxChainTrack {
            skip_reason: Some(reason),
            mix,
            ..self.entry(track, entry, place)
        };
        self.fx_chain.push(recorded);
    }

    /// `played` is what the effect gives before the mask and the blend.
    fn record_mixed(
        &mut self,
        track: &CompiledTrack,
        entry: TrackEntry,
        place: ChainPlace,
        played: Option<(PlayedValue, MotionStretch)>,
        instances: &[CompiledInstance],
    ) {
        let mix = self.mix(instances, place.index);
        let played = match (played, at(instances, place.index)) {
            (Some((value, stretch)), Some(instance)) => {
                played_mix(instance, value, stretch, self.default_bytes, self.scratch)
            }
            _ => FxChainMix::Empty,
        };
        let skip_reason = if entry.blend.blend <= Percent::ZERO {
            Some(FxChainSkip::BlendZero)
        } else if place.mask <= Percent::ZERO {
            Some(FxChainSkip::MaskZero)
        } else {
            None
        };
        let recorded = FxChainTrack {
            skip_reason,
            played,
            mix,
            ..self.entry(track, entry, place)
        };
        self.fx_chain.push(recorded);
    }
}

impl CompiledShow {
    /// Finds the Dims that the blind mix sets full: those that light a capability of a blind group
    /// without being in one themselves. So a blind Color group shows its colors without a Dim
    /// group. Called when the blind groups or the show change, not per frame.
    pub(crate) fn set_blind_groups(&mut self, blind_group_ids: &[Uuid]) {
        let CompiledShow {
            mixes,
            groups,
            instances,
            ..
        } = self;
        let full_dims = &mut mixes.blind.full_dims;
        full_dims.fill(false);
        let held = || {
            blind_group_ids
                .iter()
                .filter_map(|group_id| groups.get(group_id))
                .flat_map(|group| group.members.iter().map(|member| member.instance_index))
        };
        for index in held() {
            let Some(instance) = at(instances, index) else {
                continue;
            };
            let virtual_dimmer = match &instance.target {
                Target::Color(color) => color.linked_virtual_dimmer,
                _ => None,
            };
            for dim in [virtual_dimmer, instance.light_dimmer]
                .into_iter()
                .flatten()
            {
                if let Some(full) = at_mut(full_dims, dim) {
                    *full = true;
                }
            }
        }
        for index in held() {
            if let Some(full) = at_mut(full_dims, index) {
                *full = false;
            }
        }
    }

    /// Puts every target back to its start value, and in the blind mix the Dims of `full_dims` to
    /// full.
    pub(crate) fn reset_targets(&mut self, pass: MixPass<'_>) {
        for instance in &mut self.instances {
            instance.target.reset();
            instance.top_track_index = None;
        }
        let full_dims = &self.mixes.of(pass).full_dims;
        for (instance, full) in self.instances.iter_mut().zip(full_dims) {
            if *full && let Target::Dim(dimmer) = &mut instance.target {
                dimmer.stand_full();
            }
        }
    }

    /// Sorts the instances of each fixture by layer, and on one layer by `base_pack_order`, so the
    /// topmost one writes a shared channel last. Runs after the tracks are mixed. Sorts in place,
    /// without allocating.
    pub(crate) fn order_packing(&mut self, pass: MixPass<'_>) {
        let CompiledShow {
            mixes,
            pack_fixtures,
            pack_rank,
            instances,
            ..
        } = self;
        let pack_order = &mut mixes.of(pass).pack_order;
        for fixture in pack_fixtures.iter() {
            let Some(own) = pack_order.get_mut(fixture.clone()) else {
                debug_assert!(false, "a fixture names places the pack order lacks");
                continue;
            };
            own.sort_unstable_by_key(|index| {
                let layer =
                    at(instances, *index).and_then(|instance| instance.pack_layer(instances));
                (layer, at(pack_rank, *index).copied())
            });
        }
    }

    /// Whether `beat` lies past the last arranged clip. Never true for a program without any.
    fn program_over(&self, beat: f64) -> bool {
        self.program_end > 0.0 && beat >= self.program_end
    }

    /// Mixes every track with the clip it plays, each effect on the clock of its clip
    /// ([`PlayingClip::effect_clock`]).
    pub(crate) fn mix_tracks(
        &mut self,
        position: FramePosition,
        perform: PerformNow<'_>,
        live: &LiveProgram,
        focus: Option<Uuid>,
        pass: MixPass<'_>,
    ) {
        let FramePosition {
            program_beat,
            playing: transport_playing,
            ..
        } = position;
        let solo_active = live.any_soloed();
        let master_speed = live.master().speed.value();
        // While the transport stands or the program is over, a track without a clip counts as
        // stopped.
        let stopped = !transport_playing || self.program_over(program_beat);
        debug_assert_eq!(
            self.tracks.len(),
            live.tracks().len(),
            "the two halves of a compiled program hold the same tracks"
        );
        let CompiledShow {
            tracks,
            effects,
            groups,
            instances,
            fx_chain_scratch,
            mixes,
            default_bytes,
            base_pack_order,
            pack_rank,
            tempo_map,
            ..
        } = self;
        let Mix {
            fx_chain,
            full_dims,
            ..
        } = mixes.of(pass);
        fx_chain.begin(focus);
        let mut recorder = FxChainRecorder {
            default_bytes,
            pack_order: base_pack_order,
            full_dims,
            pack_rank,
            fx_chain,
            scratch: fx_chain_scratch,
            focus: focus.and_then(|focus_id| ChainFocus::of(instances, focus_id)),
        };
        recorder.record_base(instances);
        for (track_index, (track, clips)) in tracks.iter().zip(live.tracks()).enumerate() {
            debug_assert_eq!(track.id, clips.track_id, "the halves pair track by track");
            let Some(group) = groups.get(&track.group_id) else {
                continue;
            };
            let focus = recorder.focus;
            let playing = clips.playing_clip(program_beat, perform);
            let Some(strip) = live.strip(track.group_id) else {
                debug_assert!(false, "a compiled program has the strip of every group");
                continue;
            };
            // A Scene group has no fader and no knobs.
            let group_mix = strip
                .mix
                .as_ref()
                .map_or(GroupMix::NEUTRAL, StripMix::value);
            let blend = group_mix
                .blend
                .multiply_with(playing.map_or(Percent::ONE, |playing| playing.strength()));
            let entry = TrackEntry {
                clip: playing.map(|playing| FxChainClip {
                    id: playing.clip.id,
                    source: playing.source,
                }),
                blend: FxChainBlend {
                    blend,
                    fader: group_mix.blend,
                    clip_blend: playing.map_or(Percent::ONE, |playing| playing.blend()),
                    fade: playing.map_or(Percent::ONE, |playing| playing.fade()),
                    fade_edge: playing.and_then(|playing| playing.fade_edge()),
                },
            };
            let soloed = strip.solo.value();
            let muted = strip.mute.value();
            let gate = match pass {
                MixPass::Output(_) if solo_active && !soloed => Some(FxChainSkip::NotSoloed),
                MixPass::Output(_) if !solo_active && muted => Some(FxChainSkip::Muted),
                MixPass::Blind(blind) if !blind.contains(&track.group_id) => {
                    Some(FxChainSkip::NotBlind)
                }
                MixPass::Output(_) | MixPass::Blind(_) => None,
            };
            let gate = if let Some(reason) = gate {
                Err(reason)
            } else if stopped {
                playing.ok_or(FxChainSkip::Stopped)
            } else {
                playing.ok_or(FxChainSkip::NoClip)
            };
            let playing = match gate {
                Ok(playing) => playing,
                Err(reason) => {
                    for place in chain_places(focus, group, track, track_index, instances) {
                        recorder.record_skipped(track, entry, place, reason, instances);
                    }
                    continue;
                }
            };
            let clip = playing.clip;
            let (Some(effect), Some(places)) =
                (effects.get_mut(&clip.effect_key), track.places(clip.mode))
            else {
                debug_assert!(false, "compile gives every clip its effect and its places");
                continue;
            };
            let content_beat = playing.content_beat();
            let mut parameter_values = [Value::Percent(Percent::ZERO); Effect::MAX_PARAMETERS];
            for (value, (_, parameter)) in parameter_values.iter_mut().zip(&clip.parameters) {
                *value = parameter.value(content_beat);
            }
            // The checks of the effect keep the parameters within `MAX_PARAMETERS`.
            let parameter_count = clip.parameters.len().min(Effect::MAX_PARAMETERS);
            // The speed only scales the clock of the effect. The clip, its curves and its fades
            // keep the program's time.
            let speed = group_mix.speed.with_master(master_speed);
            let scale = group_mix.scale.factor();
            let clock = playing.effect_clock(position, tempo_map);
            let clip_context = NodeContext {
                clock: ClockPosition {
                    beat: clock.beat * speed,
                    seconds: clock.seconds * speed,
                },
                parameter_values: &parameter_values[..parameter_count],
                ..NodeContext::default()
            };
            let mix = ClipMix {
                track_index,
                blend,
                blend_mode: clip.blend_mode,
            };
            let clip_places = ClipPlaces {
                places,
                scale: PlaceScale::new(clip.mode, scale),
            };
            track.apply(effect, instances, group, clip_places, mix, clip_context);
            for place in chain_places(focus, group, track, track_index, instances) {
                let played = track
                    .played_at(
                        effect,
                        instances,
                        group,
                        clip_places,
                        clip_context,
                        place.index,
                    )
                    .map(|value| (value, group.motion_stretch));
                recorder.record_mixed(track, entry, place, played, instances);
            }
        }
        recorder.fx_chain.order_tracks();
    }

    /// Turns the mixed colors by the master `hue`, before they become levels of mixer colors.
    /// Scenes and Generic tracks hold DMX values, so they stay. A shift of 0 touches nothing, so
    /// the light stays bit for bit the same.
    pub(crate) fn turn_hues(&mut self, shift: HueShift) {
        if shift == HueShift::NONE {
            return;
        }
        for instance in &mut self.instances {
            if let Target::Color(target) = &mut instance.target {
                target.turn_hue(shift);
            }
        }
    }

    /// Must run after `turn_hues` and before `scale_dimmers`.
    pub(crate) fn record_after_master(&mut self, master_dim: Percent, pass: MixPass<'_>) {
        let Mix {
            fx_chain,
            pack_order,
            ..
        } = self.mixes.of(pass);
        let Some(instance) = fx_chain
            .focus(&self.instances)
            .and_then(|focus| focus.mixed_writer(&self.instances, pack_order))
            .and_then(|index| at(&self.instances, index))
        else {
            return;
        };
        let mix = after_master_mix(
            instance,
            master_dim,
            &self.default_bytes,
            &mut self.fx_chain_scratch,
        );
        fx_chain.set_after_master(mix);
    }

    /// Must run after packing and after the held bytes, so the chain ends in the bytes that go out.
    pub(crate) fn record_output(&mut self, pass: MixPass<'_>) {
        let Mix {
            dmx,
            fx_chain,
            pack_order,
            ..
        } = self.mixes.of(pass);
        let Some(focus) = fx_chain.focus(&self.instances) else {
            return;
        };
        let explained = focus.explained();
        let Some(instance) = at(&self.instances, explained) else {
            return;
        };
        let Some(dmx) = dmx.universe(instance.universe) else {
            return;
        };
        let (blackout, held_by) = match pass {
            MixPass::Output(switches) => (switches.blackout, switches.held.holder_of(instance)),
            MixPass::Blind(_) => (false, None),
        };
        let context = OutputContext {
            dmx,
            instances: &self.instances,
            blackout,
            held: held_by,
            // Under Blackout or a hold nothing of the show packs.
            last_writer: if blackout || held_by.is_some() {
                None
            } else {
                last_writer(pack_order, &self.instances, explained)
            },
        };
        fx_chain.record_output(focus, &context);
    }

    /// Virtual dimmers read the scaled value when they pack.
    pub(crate) fn scale_dimmers(&mut self, master_dim: Percent) {
        for instance in &mut self.instances {
            if let Target::Dim(target) = &mut instance.target {
                target.scale(master_dim);
            }
        }
    }

    pub(crate) fn pack_defaults(&mut self, pass: MixPass<'_>) {
        let dmx = &mut self.mixes.of(pass).dmx;
        dmx.clear();
        pack_defaults(&self.default_bytes, dmx);
    }

    /// Keeps the packed light in `show_dmx` and sends the base layer instead: every Dim dark, every
    /// Color white, every Motion at home. Writes in `base_pack_order`, so a Dim that shares a
    /// channel with a Color stays dark.
    pub(crate) fn black_out(&mut self) {
        let dmx = &mut self.mixes.output.dmx;
        std::mem::swap(dmx, &mut self.show_dmx);
        dmx.clear();
        pack_defaults(&self.default_bytes, dmx);
        for index in &self.base_pack_order {
            let Some(instance) = at(&self.instances, *index) else {
                continue;
            };
            let Some(universe) = dmx.universe_mut(instance.universe) else {
                continue;
            };
            pack_start_value(&instance.target, universe);
        }
    }

    /// Writes the targets over the default values in the order of `order_packing`. Fixtures may
    /// share addresses, e.g. during patching; the later one wins.
    pub(crate) fn pack_played(&mut self, pass: MixPass<'_>) {
        let Mix {
            dmx, pack_order, ..
        } = self.mixes.of(pass);
        for index in pack_order {
            let Some(instance) = at(&self.instances, *index) else {
                continue;
            };
            let Some(universe) = dmx.universe_mut(instance.universe) else {
                continue;
            };
            pack_target(&instance.target, &self.instances, universe);
        }
    }
}

/// The last instance in `pack_order` that writes in this frame and shares a channel with the one at
/// `explained`.
fn last_writer(
    pack_order: &[usize],
    instances: &[CompiledInstance],
    explained: usize,
) -> Option<usize> {
    let explained = at(instances, explained)?;
    let mut writer = None;
    for index in pack_order {
        let Some(instance) = at(instances, *index) else {
            continue;
        };
        if instance.universe != explained.universe || !instance.target.packs() {
            continue;
        }
        let shares = instance.target.channels().any(|(_, address)| {
            explained
                .target
                .channels()
                .any(|(_, explained_address)| explained_address == address)
        });
        if shares {
            writer = Some(*index);
        }
    }
    writer
}

fn pack_defaults(default_bytes: &[(PatchAddress, u8)], dmx: &mut DmxUniverses) {
    for (at, default) in default_bytes {
        if let Some(universe) = dmx.universe_mut(at.universe) {
            universe.write_u8(at.address, *default);
        }
    }
}

/// For the FX Chain, which packs a capability alone.
pub(crate) fn pack_defaults_of_universe(
    default_bytes: &[(PatchAddress, u8)],
    number: UniverseNumber,
    universe: &mut DmxUniverse,
) {
    for (at, default) in default_bytes {
        if at.universe == number {
            universe.write_u8(at.address, *default);
        }
    }
}

/// A Generic capability has no start value and keeps the default of its address.
pub(crate) fn pack_start_value(target: &Target, dmx: &mut DmxUniverse) {
    match target {
        Target::Dim(target) => target.pack_start(dmx),
        Target::Color(target) => target.pack_start(dmx),
        Target::Motion(target) => target.pack_start(dmx),
        Target::Generic(_) => {}
    }
}

/// A Generic capability that no track plays writes nothing.
pub(crate) fn pack_target(target: &Target, instances: &[CompiledInstance], dmx: &mut DmxUniverse) {
    match target {
        Target::Dim(target) => target.pack(dmx),
        Target::Color(target) => target.pack(dmx, virtual_dimmer_of(instances, target)),
        Target::Motion(target) => target.pack(dmx),
        Target::Generic(target) => target.pack(dmx),
    }
}
