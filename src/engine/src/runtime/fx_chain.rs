use crate::dmx::{ChannelAddress, DmxUniverse, MixerColor, PatchAddress};
use crate::model::Program;
use crate::runtime::at;
use crate::runtime::clip::{ClipSource, FadeEdge};
use crate::runtime::effect::PlayedValue;
use crate::runtime::instance::{CompiledInstance, dim_at};
use crate::runtime::motion::{MotionStretch, TravelLevel};
use crate::runtime::patched::read_value;
use crate::runtime::preview::color_rgb;
use crate::runtime::show::{pack_defaults_of_universe, pack_start_value};
use crate::runtime::target::{ChannelRole, ColorTarget, DimOutput, DimTarget, Target};
use crate::value::Percent;
use serde::Serialize;
use strum::EnumCount;
use ts_rs::TS;
use uuid::Uuid;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub(crate) enum FxChainSkip {
    Muted,
    /// Another track is on Solo.
    NotSoloed,
    /// Only in the blind mix.
    NotBlind,
    NoClip,
    /// The transport stands or the program is over.
    Stopped,
    /// The clip changes no value, but its track still counts as a layer for a shared channel.
    BlendZero,
    /// Like `BlendZero`, by the mask of the group.
    MaskZero,
}

/// What an instance holds at one place of the chain, each value a fraction of 1. The color comes
/// without the Dim of its light.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub(crate) enum FxChainMix {
    Empty,
    Dim {
        dim: f32,
    },
    Color {
        r: f32,
        g: f32,
        b: f32,
    },
    /// Places in the travel of the head, 0 at the DMX start and 1 at the end. Before `output` they
    /// may lie beyond it.
    Motion {
        pan: f32,
        tilt: f32,
    },
    Channel {
        value: f32,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub(crate) struct FxChainClip {
    pub id: Uuid,
    pub source: ClipSource,
}

/// How strongly a track covers what lies below, factor by factor. `blend` is the product.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub(crate) struct FxChainBlend {
    pub blend: Percent,
    pub fader: Percent,
    pub clip_blend: Percent,
    pub fade: Percent,
    /// The fade that holds the clip back, if any.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub fade_edge: Option<FadeEdge>,
}

impl FxChainBlend {
    pub(crate) const FULL: Self = Self {
        blend: Percent::ONE,
        fader: Percent::ONE,
        clip_blend: Percent::ONE,
        fade: Percent::ONE,
        fade_edge: None,
    };
}

/// What one track does to the focused instance, or on a channel to one instance that writes it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub(crate) struct FxChainTrack {
    pub track_id: Uuid,
    /// The rank of the instance on the base layer (`pack_rank`), then the index of the track. The
    /// chain sorts by it.
    #[serde(skip)]
    #[ts(skip)]
    pub order: (usize, usize),
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub clip: Option<FxChainClip>,
    /// `None` while the track adds something.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub skip_reason: Option<FxChainSkip>,
    pub blend: FxChainBlend,
    pub mask: Percent,
    /// Before the mask and the blend.
    pub played: FxChainMix,
    /// After this track.
    pub mix: FxChainMix,
}

impl FxChainTrack {
    fn placeholder() -> Self {
        Self {
            track_id: Uuid::nil(),
            order: (0, 0),
            clip: None,
            skip_reason: None,
            blend: FxChainBlend::FULL,
            mask: Percent::ONE,
            played: FxChainMix::Empty,
            mix: FxChainMix::Empty,
        }
    }
}

/// What a channel of the capability carries.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub(crate) enum FxChainChannelRole {
    Level,
    MixerColor { mixer_color: MixerColor },
    Wheel,
    Pan,
    Tilt,
}

impl From<ChannelRole> for FxChainChannelRole {
    fn from(role: ChannelRole) -> Self {
        match role {
            ChannelRole::Level => Self::Level,
            ChannelRole::MixerColor(mixer_color) => Self::MixerColor { mixer_color },
            ChannelRole::Wheel => Self::Wheel,
            ChannelRole::Pan => Self::Pan,
            ChannelRole::Tilt => Self::Tilt,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub(crate) struct FxChainChannel {
    /// The DMX address of its coarse byte.
    pub address: u16,
    pub role: FxChainChannelRole,
    pub byte: u8,
}

impl FxChainChannel {
    const NONE: Self = Self {
        address: 0,
        role: FxChainChannelRole::Level,
        byte: 0,
    };
}

/// What holds bytes of the capability over the show.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub(crate) enum FxChainHold {
    /// A client aims the head (`headAim`).
    Aiming,
    /// The fixture check (`highlight`).
    Check,
    /// The test of a channel of the type (`channelTest`).
    Test,
}

/// The Dim that dims a color, with the level it sends.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub(crate) struct FxChainDim {
    pub instance_id: Uuid,
    pub level: Percent,
}

/// What goes out for the focused instance, and what acted on it after the master.
#[derive(Clone, Copy, Debug, PartialEq)]
struct FxChainOutput {
    mix: FxChainMix,
    channels: [FxChainChannel; MixerColor::COUNT],
    channel_count: usize,
    blackout: bool,
    held: Option<FxChainHold>,
    set_by: Option<Uuid>,
    dim: Option<FxChainDim>,
    byte_instance_id: Option<Uuid>,
}

impl FxChainOutput {
    const NONE: Self = Self {
        mix: FxChainMix::Empty,
        channels: [FxChainChannel::NONE; MixerColor::COUNT],
        channel_count: 0,
        blackout: false,
        held: None,
        set_by: None,
        dim: None,
        byte_instance_id: None,
    };
}

pub(crate) struct OutputContext<'a> {
    pub dmx: &'a DmxUniverse,
    pub instances: &'a [CompiledInstance],
    pub blackout: bool,
    pub held: Option<FxChainHold>,
    /// The instance that wrote the bytes last. `None` under Blackout or a hold.
    pub last_writer: Option<usize>,
}

/// What the FX Chain explains, by index into the instances.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ChainFocus {
    /// A Dim, Color or Motion.
    Mixed(usize),
    /// The address of the Generic capability at this index, with every instance that can write it.
    Channel(usize),
}

impl ChainFocus {
    /// `None` while the stage has no such instance.
    pub(crate) fn of(instances: &[CompiledInstance], focus_id: Uuid) -> Option<Self> {
        let index = instances
            .iter()
            .position(|instance| instance.target.id() == focus_id)?;
        match &at(instances, index)?.target {
            Target::Generic(_) => Some(Self::Channel(index)),
            Target::Dim(_) | Target::Color(_) | Target::Motion(_) => Some(Self::Mixed(index)),
        }
    }

    pub(crate) fn explained(self) -> usize {
        match self {
            Self::Mixed(index) | Self::Channel(index) => index,
        }
    }

    /// Whether the instance belongs in the chain. On a channel these are all instances that write
    /// it, and the virtual dimmer of a color among them, because it scales those bytes.
    pub(crate) fn takes(self, instances: &[CompiledInstance], index: usize) -> bool {
        match self {
            Self::Mixed(focus) => index == focus,
            Self::Channel(channel) => {
                writes_channel(instances, channel, index)
                    || at(instances, index).is_some_and(|instance| {
                        matches!(&instance.target, Target::Dim(dimmer)
                            if dimmer.dims_color.is_some_and(|color| writes_channel(instances, channel, color)))
                    })
            }
        }
    }

    /// The Dim, Color or Motion on the master card: the focused one, or on a channel the last that
    /// writes into it.
    pub(crate) fn mixed_writer(
        self,
        instances: &[CompiledInstance],
        pack_order: &[usize],
    ) -> Option<usize> {
        match self {
            Self::Mixed(index) => Some(index),
            Self::Channel(channel) => pack_order.iter().copied().rfind(|index| {
                writes_channel(instances, channel, *index)
                    && at(instances, *index).is_some_and(|instance| {
                        matches!(
                            instance.target,
                            Target::Dim(_) | Target::Color(_) | Target::Motion(_)
                        )
                    })
            }),
        }
    }
}

/// Whether the instance at `index` writes the coarse byte of the capability at `channel`.
fn writes_channel(instances: &[CompiledInstance], channel: usize, index: usize) -> bool {
    let (Some(channel), Some(instance)) = (at(instances, channel), at(instances, index)) else {
        return false;
    };
    let Target::Generic(target) = &channel.target else {
        return false;
    };
    let Some(coarse) = target.output.address.coarse else {
        return false;
    };
    instance.universe == channel.universe
        && instance
            .target
            .channels()
            .any(|(_, address)| address == coarse)
}

/// How the value of the focused instance came about in one frame: the base layer, the tracks, the
/// master and what goes out. A fixed buffer, so the frame thread records and copies it without
/// allocating.
#[derive(Clone, Copy)]
pub(crate) struct FxChain {
    instance_id: Option<Uuid>,
    base: FxChainMix,
    base_blind_full: bool,
    tracks: [FxChainTrack; Program::MAX_TRACKS],
    track_count: usize,
    after_master: FxChainMix,
    output: FxChainOutput,
}

impl FxChain {
    pub(crate) fn new() -> Self {
        Self {
            instance_id: None,
            base: FxChainMix::Empty,
            base_blind_full: false,
            tracks: [FxChainTrack::placeholder(); Program::MAX_TRACKS],
            track_count: 0,
            after_master: FxChainMix::Empty,
            output: FxChainOutput::NONE,
        }
    }

    pub(crate) fn begin(&mut self, focus: Option<Uuid>) {
        self.instance_id = focus;
        self.base = FxChainMix::Empty;
        self.base_blind_full = false;
        self.track_count = 0;
        self.after_master = FxChainMix::Empty;
        self.output = FxChainOutput::NONE;
    }

    pub(crate) fn focus(&self, instances: &[CompiledInstance]) -> Option<ChainFocus> {
        ChainFocus::of(instances, self.instance_id?)
    }

    /// The value before any track mixes. `blind_full` says that the blind mix sets this Dim full.
    pub(crate) fn set_base(&mut self, base: FxChainMix, blind_full: bool) {
        self.base = base;
        self.base_blind_full = blind_full;
    }

    /// Keeps at most `MAX_TRACKS` entries and drops the rest. On a channel one track can have
    /// several.
    pub(crate) fn push(&mut self, track: FxChainTrack) {
        if let Some(entry) = self.tracks.get_mut(self.track_count) {
            *entry = track;
            self.track_count += 1;
        }
    }

    /// By instance in the order of the base layer, then by track. Sorts in place, without
    /// allocating.
    pub(crate) fn order_tracks(&mut self) {
        if let Some(tracks) = self.tracks.get_mut(..self.track_count) {
            tracks.sort_unstable_by_key(|track| track.order);
        }
    }

    pub(crate) fn set_after_master(&mut self, after_master: FxChainMix) {
        self.after_master = after_master;
    }

    pub(crate) fn record_output(&mut self, focus: ChainFocus, context: &OutputContext<'_>) {
        let explained = focus.explained();
        let Some(instance) = at(context.instances, explained) else {
            return;
        };
        let last_writer = context
            .last_writer
            .and_then(|index| at(context.instances, index));
        let set_by = last_writer
            .map(|writer| writer.target.id())
            .filter(|id| Some(*id) != self.instance_id);
        let mut output = FxChainOutput {
            mix: output_mix(instance, context.dmx, context.blackout),
            blackout: context.blackout,
            held: context.held,
            set_by,
            ..FxChainOutput::NONE
        };
        for ((role, address), slot) in instance.target.channels().zip(&mut output.channels) {
            *slot = FxChainChannel {
                address: address.value(),
                role: role.into(),
                byte: context.dmx.channel(address),
            };
            output.channel_count += 1;
        }
        // A color names the Dim of its light: its virtual dimmer, else the nearest Dim above. A
        // channel names the virtual dimmer that scaled its byte.
        let dim = match (
            focus,
            &instance.target,
            last_writer.map(|writer| &writer.target),
        ) {
            (ChainFocus::Mixed(_), Target::Color(color), _) => {
                color.linked_virtual_dimmer.or(instance.light_dimmer)
            }
            (ChainFocus::Channel(_), _, Some(Target::Color(color))) => color.linked_virtual_dimmer,
            _ => None,
        };
        output.dim = dim
            .and_then(|index| dim_at(context.instances, index))
            .map(|dim| FxChainDim {
                instance_id: dim.id(),
                level: Percent::from_fraction(dim_level(dim, context.dmx, context.blackout)),
            });
        if let Target::Generic(generic) = &instance.target {
            output.byte_instance_id = read_value(context.dmx, generic.output.address)
                .and_then(|value| generic.capability_at(value));
        }
        self.output = output;
    }

    pub(crate) fn view(&self) -> Option<FxChainView<'_>> {
        let output = &self.output;
        Some(FxChainView {
            instance_id: self.instance_id?,
            base: self.base,
            base_blind_full: self.base_blind_full,
            tracks: &self.tracks[..self.track_count],
            after_master: self.after_master,
            output: FxChainOutputView {
                mix: output.mix,
                channels: &output.channels[..output.channel_count],
                blackout: output.blackout,
                held: output.held,
                set_by: output.set_by,
                dim: output.dim,
                byte_instance_id: output.byte_instance_id,
            },
        })
    }
}

#[derive(Clone, Copy, Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct FxChainView<'a> {
    pub instance_id: Uuid,
    /// The value below every track: for Dim, Color and Motion the start value, for a Generic
    /// capability what its address sends at rest.
    pub(crate) base: FxChainMix,
    /// In the blind mix this Dim stands full, because no blind group holds it but one holds what it
    /// lights.
    pub(crate) base_blind_full: bool,
    /// Every track whose group holds the instance, in track order. On a Generic capability the
    /// tracks of every instance that can write its address, instance by instance.
    pub(crate) tracks: &'a [FxChainTrack],
    /// The value after `hue` and the Master Dim. Empty on a channel that only Generic capabilities
    /// write.
    pub(crate) after_master: FxChainMix,
    pub(crate) output: FxChainOutputView<'a>,
}

#[derive(Clone, Copy, Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub(crate) struct FxChainOutputView<'a> {
    /// Read back from the outgoing bytes.
    pub(crate) mix: FxChainMix,
    /// Empty for a virtual dimmer.
    pub(crate) channels: &'a [FxChainChannel],
    pub(crate) blackout: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub(crate) held: Option<FxChainHold>,
    /// The capability that has the bytes, if it is not the focused one. Among those that share a
    /// channel the topmost layer wins.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub(crate) set_by: Option<Uuid>,
    /// The Dim that dims the color, or the virtual dimmer of a color that wrote the channel last.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub(crate) dim: Option<FxChainDim>,
    /// On a Generic capability: the capability of the fixture that uses the outgoing value, e.g.
    /// the strobe on a shutter channel.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub(crate) byte_instance_id: Option<Uuid>,
}

/// The value the instance holds now, packed alone into `scratch` and read back, so the chain counts
/// in real bytes. A color packs without its Dim.
pub(crate) fn chain_mix(
    instance: &CompiledInstance,
    default_bytes: &[(PatchAddress, u8)],
    scratch: &mut DmxUniverse,
) -> FxChainMix {
    prepare(instance, default_bytes, scratch);
    match &instance.target {
        Target::Dim(target) => {
            target.pack(scratch);
            dim_mix(target, target.value(), scratch)
        }
        Target::Color(target) => {
            target.pack(scratch, None);
            color_mix(target, scratch)
        }
        Target::Motion(target) => motion_mix(target.value()),
        Target::Generic(target) => {
            target.pack(scratch);
            channel_mix(target.output.address, scratch)
        }
    }
}

/// What the address of the Generic capability at `channel` sends below every track. Dims in
/// `full_dims` count as full.
pub(crate) fn channel_base(
    instances: &[CompiledInstance],
    pack_order: &[usize],
    full_dims: &[bool],
    channel: usize,
    default_bytes: &[(PatchAddress, u8)],
    scratch: &mut DmxUniverse,
) -> FxChainMix {
    let Some(instance) = at(instances, channel) else {
        return FxChainMix::Empty;
    };
    let Target::Generic(target) = &instance.target else {
        return FxChainMix::Empty;
    };
    prepare(instance, default_bytes, scratch);
    for index in pack_order {
        if let Some(writer) = at(instances, *index)
            && writes_channel(instances, channel, *index)
        {
            match &writer.target {
                Target::Dim(dimmer) if full_dims.get(*index).copied().unwrap_or(false) => {
                    dimmer.write(scratch, Percent::ONE);
                }
                target => pack_start_value(target, scratch),
            }
        }
    }
    channel_mix(target.output.address, scratch)
}

/// What the effect alone would make of the capability.
pub(crate) fn played_mix(
    instance: &CompiledInstance,
    played: PlayedValue,
    stretch: MotionStretch,
    default_bytes: &[(PatchAddress, u8)],
    scratch: &mut DmxUniverse,
) -> FxChainMix {
    prepare(instance, default_bytes, scratch);
    match (&instance.target, played) {
        (Target::Dim(target), PlayedValue::Dim(value)) => {
            target.write(scratch, value);
            dim_mix(target, value, scratch)
        }
        (Target::Color(target), PlayedValue::Color(value)) => {
            target.write(scratch, value, Percent::ONE);
            color_mix(target, scratch)
        }
        (Target::Motion(target), PlayedValue::Motion(value)) => target
            .levels(value, stretch)
            .map_or(FxChainMix::Empty, motion_mix),
        (Target::Generic(target), PlayedValue::Level(level)) => {
            target.write(scratch, level);
            channel_mix(target.output.address, scratch)
        }
        (Target::Generic(target), PlayedValue::Scene(value)) => {
            target.write_scene(scratch, value);
            channel_mix(target.output.address, scratch)
        }
        _ => FxChainMix::Empty,
    }
}

pub(crate) fn after_master_mix(
    instance: &CompiledInstance,
    master_dim: Percent,
    default_bytes: &[(PatchAddress, u8)],
    scratch: &mut DmxUniverse,
) -> FxChainMix {
    let Target::Dim(target) = &instance.target else {
        return chain_mix(instance, default_bytes, scratch);
    };
    prepare(instance, default_bytes, scratch);
    let scaled = target.value().multiply_with(master_dim);
    target.write(scratch, scaled);
    dim_mix(target, scaled, scratch)
}

/// Puts the default bytes of the instance's universe into `scratch`.
fn prepare(
    instance: &CompiledInstance,
    default_bytes: &[(PatchAddress, u8)],
    scratch: &mut DmxUniverse,
) {
    scratch.clear();
    pack_defaults_of_universe(default_bytes, instance.universe, scratch);
}

/// A virtual dimmer has no bytes of its own and shows `value`.
fn dim_mix(target: &DimTarget, value: Percent, dmx: &DmxUniverse) -> FxChainMix {
    FxChainMix::Dim {
        dim: match &target.output {
            DimOutput::Channel(range) => range.read(dmx).unwrap_or(0.0),
            DimOutput::OnColor | DimOutput::OnOff { .. } => value.fraction(),
        },
    }
}

fn color_mix(target: &ColorTarget, dmx: &DmxUniverse) -> FxChainMix {
    let (r, g, b) = color_rgb(&target.output, dmx);
    FxChainMix::Color { r, g, b }
}

fn motion_mix([pan, tilt]: [TravelLevel; 2]) -> FxChainMix {
    FxChainMix::Motion {
        pan: pan.value(),
        tilt: tilt.value(),
    }
}

/// As a share of its full value.
fn channel_mix(address: ChannelAddress, dmx: &DmxUniverse) -> FxChainMix {
    let full = crate::model::Channels::full_of(address.bytes().count());
    let value = read_value(dmx, address).unwrap_or(0);
    FxChainMix::Channel {
        value: if full == 0 {
            0.0
        } else {
            value as f32 / full as f32
        },
    }
}

fn output_mix(instance: &CompiledInstance, dmx: &DmxUniverse, blackout: bool) -> FxChainMix {
    match &instance.target {
        Target::Dim(target) => FxChainMix::Dim {
            dim: dim_level(target, dmx, blackout),
        },
        Target::Color(target) => color_mix(target, dmx),
        Target::Motion(target) => {
            let read = |axis: Option<crate::runtime::PatchedRange>| {
                axis.and_then(|axis| axis.read(dmx)).unwrap_or(0.0)
            };
            FxChainMix::Motion {
                pan: read(target.pan),
                tilt: read(target.tilt),
            }
        }
        Target::Generic(target) => channel_mix(target.output.address, dmx),
    }
}

/// A virtual dimmer has no bytes and shows its level, 0 under Blackout.
fn dim_level(target: &DimTarget, dmx: &DmxUniverse, blackout: bool) -> f32 {
    target.output.read(dmx).unwrap_or(if blackout {
        0.0
    } else {
        target.value().fraction()
    })
}
