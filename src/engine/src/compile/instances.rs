use super::CompileError;
use crate::dmx::{ChannelAddress, MixerColor, PatchAddress};
use crate::model::LevelPlay;
use crate::model::{
    Capability, CapabilityBody, CapabilityInstance, ChannelRange, Channels, Fixture, FixturePart,
    FixtureType, HeldBy, MotionAxis, PartPose, Setting, Show, ShowError, Stage,
};
use crate::runtime::{
    ChannelCapability, ColorOutput, ColorTarget, CompiledInstance, DimOutput, DimTarget,
    GenericTarget, MotionTarget, MotionTravel, Mounting, PatchedRange, PatchedSetting, Target,
    WheelSetting,
};
use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::rc::Rc;
use strum::EnumCount;
use uuid::Uuid;

pub(super) struct PatchedStage {
    /// In the order of the fixtures and their instances. Zone groups keep this order.
    pub instances: Vec<CompiledInstance>,
    /// The index in `instances` by id.
    pub indices: HashMap<Uuid, usize>,
    /// What the fixtures send while nothing plays a channel.
    pub default_bytes: Vec<(PatchAddress, u8)>,
    /// Fixture by fixture, in the order they write on the base layer: Color and Motion, then Dim,
    /// then the rest.
    pub pack_order: Vec<usize>,
    /// The instances of each fixture, as a range of `pack_order`.
    pub pack_fixtures: Vec<Range<usize>>,
}

pub(super) fn patched_stage(show: &Show, stage: &Stage) -> Result<PatchedStage, CompileError> {
    let mut patched = PatchedStage {
        instances: Vec::new(),
        indices: HashMap::new(),
        default_bytes: Vec::new(),
        pack_order: Vec::new(),
        pack_fixtures: Vec::new(),
    };
    let mut silent = SilentCapabilities::default();
    for fixture in &stage.fixtures {
        // A fixture without a type sends nothing.
        let Some(fixture) = PatchedFixture::of_type(show, fixture, &mut silent)? else {
            continue;
        };
        patched.default_bytes.extend(fixture.default_bytes());
        let poses = fixture.fixture_type.capability_poses();
        let first = patched.instances.len();
        let first_packed = patched.pack_order.len();
        let universe = fixture.fixture.start_address.universe;
        for instance in &fixture.fixture.capability_instances {
            let pose = fixture.pose_of(&poses, instance.capability_id)?;
            patched.indices.insert(instance.id, patched.instances.len());
            patched.instances.push(CompiledInstance::new(
                universe,
                fixture.fixture.part_place(pose.offset),
                fixture.target(instance, pose)?,
            ));
        }
        let capabilities = first..patched.instances.len();
        fixture.link_virtual_dimmers(&mut patched.instances[capabilities.clone()], first);
        fixture.link_light_dimmers(&mut patched.instances[capabilities.clone()], first);
        patched.pack_order.extend(fixture.pack_order(capabilities));
        patched
            .pack_fixtures
            .push(first_packed..patched.pack_order.len());
    }
    Ok(patched)
}

/// Dim, Color and Motion of one fixture, for a live tool that drives it.
pub(crate) fn fixture_targets(show: &Show, fixture: &Fixture) -> Result<Vec<Target>, ShowError> {
    let Some(fixture) = PatchedFixture::of(show, fixture)? else {
        return Ok(Vec::new());
    };
    let poses = fixture.fixture_type.capability_poses();
    let mut targets = Vec::new();
    for instance in &fixture.fixture.capability_instances {
        let pose = fixture.pose_of(&poses, instance.capability_id)?;
        let target = fixture.target(instance, pose)?;
        if !matches!(target, Target::Generic(_)) {
            targets.push(target);
        }
    }
    Ok(targets)
}

/// Pairs of a Color, Motion or Generic capability and its nearest dimmer channel or On/Off, from
/// its own part up.
fn collect_light_dimmers(
    fixture_type: &FixtureType,
    part_id: Option<Uuid>,
    parts: &imbl::Vector<FixturePart>,
    dim_above: Option<Uuid>,
    lit_by: &mut Vec<(Uuid, Uuid)>,
) {
    let here = || {
        fixture_type
            .capabilities
            .iter()
            .filter(move |capability| capability.part_id == part_id)
    };
    let dim = here()
        .find(|capability| capability.body.dims_lights())
        .map(|capability| capability.id)
        .or(dim_above);
    if let Some(dim) = dim {
        for capability in here() {
            if capability.held_by() != HeldBy::Dim {
                lit_by.push((capability.id, dim));
            }
        }
    }
    for part in parts {
        collect_light_dimmers(fixture_type, Some(part.id), &part.parts, dim, lit_by);
    }
}

pub(super) struct MotionOutput {
    pub pan: Option<PatchedRange>,
    pub tilt: Option<PatchedRange>,
    pub travel: Option<MotionTravel>,
}

/// The capabilities of each fixture type that do not play, found once per type.
#[derive(Default)]
pub(super) struct SilentCapabilities {
    by_type: HashMap<Uuid, Rc<HashSet<Uuid>>>,
    /// For the preview, which reads what really goes out: a capability that does not play keeps its
    /// address there and shows its default.
    none: bool,
}

impl SilentCapabilities {
    pub(super) fn none() -> Self {
        Self {
            by_type: HashMap::new(),
            none: true,
        }
    }
}

pub(super) struct PatchedFixture<'a> {
    pub fixture: &'a Fixture,
    pub fixture_type: &'a FixtureType,
    /// A fixture that runs past the end of its universe has no address, so it sends nothing at all.
    fits: bool,
    /// The capabilities that do not play because of a contradiction in the type.
    silent: Rc<HashSet<Uuid>>,
}

impl<'a> PatchedFixture<'a> {
    /// `None` for a fixture without a type.
    pub(super) fn of(show: &'a Show, fixture: &'a Fixture) -> Result<Option<Self>, ShowError> {
        Self::of_type(show, fixture, &mut SilentCapabilities::default())
    }

    /// `silent` keeps its findings for the next fixture of the same type.
    pub(super) fn of_type(
        show: &'a Show,
        fixture: &'a Fixture,
        silent: &mut SilentCapabilities,
    ) -> Result<Option<Self>, ShowError> {
        let Some(type_id) = fixture.fixture_type_id else {
            return Ok(None);
        };
        let fixture_type = show.fixture_type(type_id)?;
        let fits = match fixture_type.channel_count().checked_sub(1) {
            Some(last) => fixture.start_address.address.offset(last).is_some(),
            None => true,
        };
        let none = silent.none;
        let silent = silent.by_type.entry(type_id).or_insert_with(|| {
            Rc::new(if none {
                HashSet::new()
            } else {
                fixture_type.silent_capabilities()
            })
        });
        Ok(Some(Self {
            fixture,
            fixture_type,
            fits,
            silent: Rc::clone(silent),
        }))
    }

    pub(super) fn default_bytes(&self) -> Vec<(PatchAddress, u8)> {
        if !self.fits {
            return Vec::new();
        }
        let start = self.fixture.start_address;
        let defaults = self.fixture_type.defaults.iter().enumerate();
        defaults
            .filter_map(|(offset, default)| {
                let address = start.address.offset(offset)?;
                Some((
                    PatchAddress {
                        universe: start.universe,
                        address,
                    },
                    *default,
                ))
            })
            .collect()
    }

    /// Empty for a fixture that does not fit its universe and for a capability that does not play.
    fn address_of(&self, capability: &Capability, ch: Channels) -> ChannelAddress {
        if !self.fits || self.silent.contains(&capability.id) {
            return ChannelAddress::default();
        }
        let address = ch.address(self.fixture.start_address.address);
        // A fixture that fits its universe has every channel its type names.
        debug_assert!(address.is_some(), "{ch:?} lies outside a fixture that fits");
        address.unwrap_or_default()
    }

    /// A capability without a pose means a broken show, so it is an error and not the center.
    fn pose_of(
        &self,
        poses: &HashMap<Uuid, PartPose>,
        capability_id: Uuid,
    ) -> Result<PartPose, ShowError> {
        poses
            .get(&capability_id)
            .copied()
            .ok_or(ShowError::ForeignCapability {
                fixture_id: self.fixture.id,
                capability_id,
            })
    }

    pub(super) fn capability(&self, capability_id: Uuid) -> Result<&'a Capability, ShowError> {
        self.fixture_type
            .capability(capability_id)
            .ok_or(ShowError::ForeignCapability {
                fixture_id: self.fixture.id,
                capability_id,
            })
    }

    pub(super) fn range(&self, capability: &Capability, range: ChannelRange) -> PatchedRange {
        PatchedRange {
            address: self.address_of(capability, range.ch),
            dmx: range.level_range(),
        }
    }

    /// In the resolution of the range.
    pub(super) fn default_of(&self, range: ChannelRange) -> u32 {
        self.fixture_type.default_of(range.ch)
    }

    pub(super) fn setting(&self, capability: &Capability, setting: &Setting) -> PatchedSetting {
        let address = match capability.body.ch() {
            Some(ch) => self.address_of(capability, ch),
            None => ChannelAddress::default(),
        };
        PatchedSetting {
            address,
            dmx_from: setting.dmx_from,
            dmx_to: setting.dmx_to,
            sent: setting.sent(),
        }
    }

    /// Every setting in which the light is dark, in the order of the type.
    pub(super) fn dark_settings(&self, capability: &Capability) -> Vec<PatchedSetting> {
        let settings = capability.body.settings().iter();
        let dark = settings.filter(|setting| setting.dark);
        dark.map(|setting| self.setting(capability, setting))
            .collect()
    }

    /// Only the settings with a color.
    pub(super) fn wheel_settings(&self, capability: &Capability) -> Vec<WheelSetting> {
        let colored = capability.body.settings().iter().filter_map(|setting| {
            let color = setting.color?.color();
            Some(WheelSetting::new(self.setting(capability, setting), color))
        });
        colored.collect()
    }

    /// `None` for any kind but the Dim kinds.
    pub(super) fn dim_output(&self, capability: &Capability) -> Option<DimOutput> {
        match &capability.body {
            CapabilityBody::Dim(LevelPlay { range, .. }) => {
                Some(DimOutput::Channel(self.range(capability, *range)))
            }
            CapabilityBody::VirtualDimmer {} => Some(DimOutput::OnColor),
            CapabilityBody::OnOff { settings, .. } => {
                // If the dark or the other setting is missing, one without an address takes its
                // place, so the On/Off reads as dark.
                let nowhere = PatchedSetting::default();
                let mut dark = self.dark_settings(capability);
                if dark.is_empty() {
                    dark.push(nowhere);
                }
                let light = settings.iter().find(|setting| !setting.dark);
                Some(DimOutput::OnOff {
                    dark,
                    light: light.map_or(nowhere, |light| self.setting(capability, light)),
                })
            }
            _ => None,
        }
    }

    /// `None` for any kind but the Color kinds.
    pub(super) fn color_output(&self, capability: &Capability) -> Option<ColorOutput> {
        match &capability.body {
            CapabilityBody::ColorMixer {
                color_space,
                ranges,
            } => {
                let mut mixer_colors = [None; MixerColor::COUNT];
                for (mixer_color, range) in ranges {
                    mixer_colors[mixer_color.index()] = Some(self.range(capability, *range));
                }
                Some(ColorOutput::Mixer {
                    color_space: *color_space,
                    mixer_colors,
                })
            }
            CapabilityBody::ColorWheel { .. } => Some(ColorOutput::Wheel {
                settings: self.wheel_settings(capability),
                dark: self.dark_settings(capability),
            }),
            CapabilityBody::ColorTemperature(LevelPlay { range, .. }) => {
                Some(ColorOutput::Temperature(self.range(capability, *range)))
            }
            _ => None,
        }
    }

    /// `None` for any kind but Motion. The travel is `None` while an axis does not say its own.
    pub(super) fn motion_output(&self, capability: &Capability) -> Option<MotionOutput> {
        let CapabilityBody::Motion { pan, tilt } = &capability.body else {
            return None;
        };
        let range = |axis: &Option<MotionAxis>| axis.map(|axis| self.range(capability, axis.range));
        // A missing axis is fine, one without a travel is not.
        let travel_of = |axis: &Option<MotionAxis>| match axis {
            Some(axis) => axis.travel().map(Some),
            None => Some(None),
        };
        let travel = travel_of(pan)
            .zip(travel_of(tilt))
            .map(|(pan, tilt)| MotionTravel { pan, tilt });
        Some(MotionOutput {
            pan: range(pan),
            tilt: range(tilt),
            travel,
        })
    }

    /// `pose` is where the part of the capability sits.
    fn target(&self, instance: &CapabilityInstance, pose: PartPose) -> Result<Target, ShowError> {
        let id = instance.id;
        let capability = self.capability(instance.capability_id)?;
        if let Some(MotionOutput { pan, tilt, travel }) = self.motion_output(capability) {
            let mounting = Mounting::of(self.fixture).of_part(pose.rotation);
            return Ok(Target::Motion(MotionTarget::new(
                id, pan, tilt, travel, mounting,
            )));
        }
        if let Some(output) = self.dim_output(capability) {
            return Ok(Target::Dim(DimTarget::new(id, output)));
        }
        if let Some(output) = self.color_output(capability) {
            return Ok(Target::Color(Box::new(ColorTarget::new(id, output))));
        }
        // A Generic group plays every other capability over its range.
        let played = capability
            .body
            .played_range()
            .ok_or(ShowError::ForeignCapability {
                fixture_id: self.fixture.id,
                capability_id: capability.id,
            })?;
        let range = self.range(capability, played);
        Ok(Target::Generic(GenericTarget::new(
            id,
            range,
            range.level_of(self.default_of(played)),
            self.capabilities_on(played.ch),
        )))
    }

    /// What the capabilities of the fixture use of the address `ch`, to name a value there.
    fn capabilities_on(&self, ch: Channels) -> Vec<ChannelCapability> {
        let mut capabilities = Vec::new();
        for instance in &self.fixture.capability_instances {
            let Some(capability) = self.fixture_type.capability(instance.capability_id) else {
                continue;
            };
            for span in capability.body.used_spans() {
                if span.ch == ch {
                    capabilities.push(ChannelCapability {
                        dmx_from: span.dmx_from,
                        dmx_to: span.dmx_to,
                        instance_id: instance.id,
                    });
                }
            }
        }
        capabilities
    }

    /// Links each color with its virtual dimmer. `first` is the index of the fixture's first
    /// instance in the stage's list.
    fn link_virtual_dimmers(&self, own: &mut [CompiledInstance], first: usize) {
        let instances = &self.fixture.capability_instances;
        let place_of = |capability_id: Uuid| {
            instances
                .iter()
                .position(|instance| instance.capability_id == capability_id)
        };
        for (dimmer_id, color_id) in self.fixture_type.virtual_dimmers() {
            let (Some(dimmer_index), Some(color_index)) =
                (place_of(dimmer_id), color_id.and_then(place_of))
            else {
                continue;
            };
            let Some(CompiledInstance {
                target: Target::Color(color),
                ..
            }) = own.get_mut(color_index)
            else {
                continue;
            };
            color.linked_virtual_dimmer = Some(first + dimmer_index);
            if let Some(CompiledInstance {
                target: Target::Dim(dimmer),
                ..
            }) = own.get_mut(dimmer_index)
            {
                dimmer.dims_color = Some(first + color_index);
            }
        }
    }

    /// Links each Color, Motion and Generic capability with its nearest dimmer channel or On/Off,
    /// for the FX Chain and the blind mix (`CompiledShow::set_blind_groups`).
    fn link_light_dimmers(&self, own: &mut [CompiledInstance], first: usize) {
        let mut lit_by = Vec::new();
        collect_light_dimmers(
            self.fixture_type,
            None,
            &self.fixture_type.parts,
            None,
            &mut lit_by,
        );
        let instances = &self.fixture.capability_instances;
        let place_of = |capability_id: Uuid| {
            instances
                .iter()
                .position(|instance| instance.capability_id == capability_id)
        };
        for (lit_id, dim_id) in lit_by {
            let (Some(lit_index), Some(dim_index)) = (place_of(lit_id), place_of(dim_id)) else {
                continue;
            };
            if let Some(lit) = own.get_mut(lit_index) {
                lit.light_dimmer = Some(first + dim_index);
            }
        }
    }

    /// The order of the base layer: Color and Motion, then Dim, then the rest. So a Dim wins a
    /// channel it shares with a Color, and the light is dark while nothing plays it.
    fn pack_order(&self, own: Range<usize>) -> Vec<usize> {
        let type_order = self.fixture_type.capability_ids();
        let rank = |instance: &CapabilityInstance| {
            let capability_id = instance.capability_id;
            let held_by = self
                .fixture_type
                .capability(capability_id)
                .map(|capability| capability.held_by());
            let kind = match held_by {
                Some(HeldBy::Dim) => 1,
                Some(HeldBy::Generic) => 2,
                _ => 0,
            };
            let place = type_order.iter().position(|id| *id == capability_id);
            (kind, place)
        };
        let mut order: Vec<(usize, &CapabilityInstance)> =
            own.zip(&self.fixture.capability_instances).collect();
        order.sort_by_key(|(_, instance)| rank(instance));
        order.into_iter().map(|(index, _)| index).collect()
    }
}
