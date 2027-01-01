use crate::dmx::{ChannelAddress, ColorSpace, DmxAddress, DmxUniverse, MixerColor};
use crate::model::{BlendMode, HueShift};
use crate::runtime::color_mixer::{color_temperature_level, pack_color};
use crate::runtime::motion::{MotionStretch, MotionTravel, TravelLevel};
use crate::runtime::mounting::Mounting;
use crate::runtime::patched::{PatchedRange, PatchedSetting};
use crate::value::{Color, DmxValue, Interpolate, Motion, Percent};
use strum::{EnumCount, VariantArray};
use uuid::Uuid;

#[derive(Clone, Debug)]
pub(crate) enum DimOutput {
    Channel(PatchedRange),
    /// A virtual dimmer. The color reads the level when it packs.
    OnColor,
    /// 0 % sends the first dark setting, anything above the first other one. `dark` holds every
    /// dark setting, because the light is out in any of them.
    OnOff {
        dark: Vec<PatchedSetting>,
        light: PatchedSetting,
    },
}

impl DimOutput {
    /// How bright the bytes make the light. `None` for a virtual dimmer, which has no bytes.
    pub(crate) fn read(&self, dmx: &DmxUniverse) -> Option<f32> {
        match self {
            Self::Channel(range) => Some(range.read(dmx).unwrap_or(0.0)),
            Self::OnOff { dark, .. } => match dark_holds(dark, dmx) {
                Some(false) => Some(1.0),
                _ => Some(0.0),
            },
            Self::OnColor => None,
        }
    }
}

/// `None` while the fixture has no address.
pub(super) fn dark_holds(dark: &[PatchedSetting], dmx: &DmxUniverse) -> Option<bool> {
    let mut holds = false;
    for setting in dark {
        holds |= setting.read(dmx)?;
    }
    Some(holds)
}

#[derive(Clone)]
pub(crate) struct DimTarget {
    id: Uuid,
    pub(crate) output: DimOutput,
    /// The index of the color that a virtual dimmer dims.
    pub(crate) dims_color: Option<usize>,
    /// Starts dark, below every track.
    value: Percent,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct WheelSetting {
    pub setting: PatchedSetting,
    pub rgb: (f32, f32, f32),
}

impl WheelSetting {
    pub(crate) fn new(setting: PatchedSetting, color: Color) -> Self {
        Self {
            setting,
            rgb: color.rgb(),
        }
    }
}

#[derive(Clone, Debug)]
#[expect(
    clippy::large_enum_variant,
    reason = "the tick reads the mixer_colors of a mixer in place; a box would add a jump per color"
)]
pub(crate) enum ColorOutput {
    Mixer {
        color_space: ColorSpace,
        mixer_colors: [Option<PatchedRange>; MixerColor::COUNT],
    },
    Wheel {
        /// Only the settings that name a color.
        settings: Vec<WheelSetting>,
        /// A virtual dimmer at 0 % sends the first one. The light is out in any of them.
        dark: Vec<PatchedSetting>,
    },
    /// A Kelvin channel: 0 % warm, 100 % cold.
    Temperature(PatchedRange),
}

pub(crate) struct ColorTarget {
    id: Uuid,
    pub(crate) output: ColorOutput,
    pub(crate) linked_virtual_dimmer: Option<usize>,
    /// Starts white, below every track.
    value: Color,
}

pub(crate) struct MotionTarget {
    id: Uuid,
    pub(crate) pan: Option<PatchedRange>,
    pub(crate) tilt: Option<PatchedRange>,
    /// `None` when the travel of an axis is unknown. The channels then stay on their default.
    pub(crate) travel: Option<MotionTravel>,
    pub(crate) mounting: Mounting,
    /// In the travel of the head, unclipped until `pack`. Starts at home, below every track.
    value: [TravelLevel; 2],
}

pub(crate) struct GenericTarget {
    id: Uuid,
    pub(crate) output: PatchedRange,
    /// The default of the address as a level in the range. The first track blends from it.
    pub(crate) rest_level: Percent,
    /// What the capabilities of the fixture use of the address, to name the value it holds.
    pub(crate) capabilities: Vec<ChannelCapability>,
    /// `None` until a Generic clip plays the capability in this frame.
    value: Option<Percent>,
    /// `None` until a scene sets a value in this frame.
    scene: Option<DmxValue>,
}

/// The DMX values an instance uses on an address, the smaller first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ChannelCapability {
    pub dmx_from: u32,
    pub dmx_to: u32,
    pub instance_id: Uuid,
}

impl DimTarget {
    pub(crate) fn new(id: Uuid, output: DimOutput) -> Self {
        Self {
            id,
            output,
            dims_color: None,
            value: Percent::ZERO,
        }
    }

    pub(crate) fn id(&self) -> Uuid {
        self.id
    }

    pub(crate) fn value(&self) -> Percent {
        self.value
    }

    /// The show check allows only the modes of Dim; any other mixes as Override.
    pub(crate) fn mix(&mut self, value: Percent, blend: Percent, blend_mode: BlendMode) {
        let below = self.value.fraction();
        let top = value.fraction();
        let moded = match blend_mode {
            BlendMode::Lighten => below.max(top),
            BlendMode::Darken => below.min(top),
            BlendMode::Screen => 1.0 - (1.0 - below) * (1.0 - top),
            BlendMode::Override | BlendMode::Additive | BlendMode::Relative => top,
        };
        self.value = self
            .value
            .interpolate_toward(Percent::from_fraction(moded), blend);
    }

    /// Dark.
    pub(crate) fn reset(&mut self) {
        self.value = Percent::ZERO;
    }

    /// For the blind mix, where no blind group holds the Dim.
    pub(crate) fn stand_full(&mut self) {
        self.value = Percent::ONE;
    }

    pub(crate) fn scale(&mut self, factor: Percent) {
        self.value = self.value.multiply_with(factor);
    }

    /// Without a track this is dark.
    pub(crate) fn pack(&self, dmx: &mut DmxUniverse) {
        self.write(dmx, self.value);
    }

    /// The start value, for Blackout.
    pub(crate) fn pack_start(&self, dmx: &mut DmxUniverse) {
        self.write(dmx, Percent::ZERO);
    }

    pub(crate) fn write(&self, dmx: &mut DmxUniverse, value: Percent) {
        match &self.output {
            DimOutput::Channel(range) => range.write(dmx, value),
            DimOutput::OnColor => {}
            DimOutput::OnOff { dark, light } => {
                let picked = if value > Percent::ZERO {
                    Some(light)
                } else {
                    dark.first()
                };
                if let Some(picked) = picked {
                    picked.write(dmx);
                }
            }
        }
    }
}

impl ColorTarget {
    pub(crate) fn new(id: Uuid, output: ColorOutput) -> Self {
        Self {
            id,
            output,
            linked_virtual_dimmer: None,
            value: Color::WHITE,
        }
    }

    /// The show check allows only the modes of Color; any other mixes as Override.
    pub(crate) fn mix(&mut self, value: Color, blend: Percent, blend_mode: BlendMode) {
        let moded = match blend_mode {
            BlendMode::Additive => additive(self.value, value),
            BlendMode::Override
            | BlendMode::Lighten
            | BlendMode::Darken
            | BlendMode::Screen
            | BlendMode::Relative => value,
        };
        self.value = self.value.mix_toward(moded, blend);
    }

    /// White, which Additive leaves white.
    pub(crate) fn reset(&mut self) {
        self.value = Color::WHITE;
    }

    /// The saturation stays, so white stays white.
    pub(crate) fn turn_hue(&mut self, shift: HueShift) {
        self.value = Color::new(shift.turned(self.value.hue()), self.value.saturation());
    }

    /// Without a track this is white. `virtual_dimmer` is its level; a color without one sends at
    /// full.
    pub(crate) fn pack(&self, dmx: &mut DmxUniverse, virtual_dimmer: Option<Percent>) {
        self.write(dmx, self.value, virtual_dimmer.unwrap_or(Percent::ONE));
    }

    /// The start value, for Blackout. With a virtual dimmer it is dark.
    pub(crate) fn pack_start(&self, dmx: &mut DmxUniverse) {
        let dim = if self.linked_virtual_dimmer.is_some() {
            Percent::ZERO
        } else {
            Percent::ONE
        };
        self.write(dmx, Color::WHITE, dim);
    }

    /// As bright as the color goes, for aiming and checking a head: all emitters full, all CMY
    /// filters open, a wheel on the setting nearest white, a Kelvin channel neutral.
    pub(crate) fn pack_open(&self, dmx: &mut DmxUniverse) {
        match &self.output {
            ColorOutput::Mixer {
                color_space,
                mixer_colors,
            } => {
                let open = if *color_space == ColorSpace::Cmy {
                    Percent::ZERO
                } else {
                    Percent::ONE
                };
                for mixer_color in mixer_colors.iter().flatten() {
                    mixer_color.write(dmx, open);
                }
            }
            ColorOutput::Wheel { .. } | ColorOutput::Temperature(_) => {
                self.write(dmx, Color::WHITE, Percent::ONE);
            }
        }
    }

    pub(crate) fn write(&self, dmx: &mut DmxUniverse, color: Color, dim: Percent) {
        match &self.output {
            ColorOutput::Mixer {
                color_space,
                mixer_colors,
            } => pack_color(color, *color_space, mixer_colors, dim, dmx),
            ColorOutput::Wheel { settings, dark } => {
                let picked = if dim > Percent::ZERO {
                    nearest_setting(settings, color.rgb()).map(|nearest| nearest.setting)
                } else {
                    dark.first().copied()
                };
                if let Some(picked) = picked {
                    picked.write(dmx);
                }
            }
            // A Kelvin channel changes the tint, not the brightness, so no virtual dimmer scales
            // it.
            ColorOutput::Temperature(range) => range.write(dmx, color_temperature_level(color)),
        }
    }
}

/// By the distance of red, green and blue.
pub(crate) fn nearest_setting(
    settings: &[WheelSetting],
    (red, green, blue): (f32, f32, f32),
) -> Option<&WheelSetting> {
    let distance = |setting: &WheelSetting| {
        let (r, g, b) = setting.rgb;
        (r - red).powi(2) + (g - green).powi(2) + (b - blue).powi(2)
    };
    settings
        .iter()
        .min_by(|a, b| distance(a).total_cmp(&distance(b)))
}

impl MotionTarget {
    pub(crate) fn new(
        id: Uuid,
        pan: Option<PatchedRange>,
        tilt: Option<PatchedRange>,
        travel: Option<MotionTravel>,
        mounting: Mounting,
    ) -> Self {
        Self {
            id,
            pan,
            tilt,
            travel,
            mounting,
            value: travel.map_or([TravelLevel::new(0.0); 2], MotionTravel::home),
        }
    }

    /// Maps the motion into the travel of the head first, then mixes there. Relative moves the mix
    /// below by how far the effect points away from its center. The show check allows only the
    /// modes of Motion; any other mixes as Override.
    pub(crate) fn mix(
        &mut self,
        value: Motion,
        blend: Percent,
        stretch: MotionStretch,
        blend_mode: BlendMode,
    ) {
        let Some(travel) = self.travel else {
            return;
        };
        let toward = match blend_mode {
            BlendMode::Relative => stretch.moved(self.value, value, travel, self.mounting),
            BlendMode::Override
            | BlendMode::Lighten
            | BlendMode::Darken
            | BlendMode::Screen
            | BlendMode::Additive => stretch.levels(value, travel, self.mounting),
        };
        for (mixed, level) in self.value.iter_mut().zip(toward) {
            *mixed = mixed.interpolate_toward(level, blend);
        }
    }

    /// `None` while the travel of an axis is unknown.
    pub(crate) fn levels(&self, value: Motion, stretch: MotionStretch) -> Option<[TravelLevel; 2]> {
        Some(stretch.levels(value, self.travel?, self.mounting))
    }

    /// Home.
    pub(crate) fn reset(&mut self) {
        if let Some(travel) = self.travel {
            self.value = travel.home();
        }
    }

    /// In the travel of the head, unclipped.
    pub(crate) fn value(&self) -> [TravelLevel; 2] {
        self.value
    }

    /// Without a track this is home. A head with unknown travel leaves its channels on their
    /// default.
    pub(crate) fn pack(&self, dmx: &mut DmxUniverse) {
        if self.travel.is_some() {
            self.write(dmx, self.value);
        }
    }

    /// The start value, for Blackout.
    pub(crate) fn pack_start(&self, dmx: &mut DmxUniverse) {
        if let Some(travel) = self.travel {
            self.write(dmx, travel.home());
        }
    }

    pub(crate) fn write(&self, dmx: &mut DmxUniverse, [pan, tilt]: [TravelLevel; 2]) {
        for (axis, level) in [(self.pan, pan), (self.tilt, tilt)] {
            if let Some(axis) = axis {
                axis.write(dmx, level.clipped());
            }
        }
    }
}

impl GenericTarget {
    pub(crate) fn new(
        id: Uuid,
        output: PatchedRange,
        rest_level: Percent,
        capabilities: Vec<ChannelCapability>,
    ) -> Self {
        Self {
            id,
            output,
            rest_level,
            capabilities,
            value: None,
            scene: None,
        }
    }

    /// Marks the capability as played, from the default of its address on.
    pub(crate) fn take(&mut self) -> &mut Percent {
        self.value.get_or_insert(self.rest_level)
    }

    /// The first track blends from the default of the address.
    pub(crate) fn mix(&mut self, level: Percent, blend: Percent) {
        let value = self.take();
        *value = value.interpolate_toward(level, blend);
    }

    /// A scene is a switch: it replaces every level below, and neither blend nor fade acts on it.
    pub(crate) fn set_scene(&mut self, value: DmxValue) {
        self.scene = Some(value);
    }

    pub(crate) fn reset(&mut self) {
        self.value = None;
        self.scene = None;
    }

    /// Whether a track plays the capability in this frame.
    pub(crate) fn played(&self) -> bool {
        self.value.is_some() || self.scene.is_some()
    }

    /// A scene wins over a level. Writes nothing if no track plays the capability.
    pub(crate) fn pack(&self, dmx: &mut DmxUniverse) {
        if let Some(value) = self.scene {
            self.write_scene(dmx, value);
        } else if let Some(level) = self.value {
            self.write(dmx, level);
        }
    }

    pub(crate) fn write(&self, dmx: &mut DmxUniverse, level: Percent) {
        self.output.write(dmx, level);
    }

    /// Writes `value` into the coarse byte and 0 into the fine bytes. It may lie outside the range
    /// of the capability, because it is a value from the manual.
    pub(crate) fn write_scene(&self, dmx: &mut DmxUniverse, value: DmxValue) {
        for (index, address) in self.output.address.bytes().enumerate() {
            dmx.write_u8(address, if index == 0 { value.value() } else { 0 });
        }
    }

    /// The instance whose capability uses `value`, for a shared address.
    pub(crate) fn capability_at(&self, value: u32) -> Option<Uuid> {
        self.capabilities
            .iter()
            .find(|capability| (capability.dmx_from..=capability.dmx_to).contains(&value))
            .map(|capability| capability.instance_id)
    }
}

/// Adds the light per mixer color up to full, so red and green make yellow. Only hue and saturation
/// of the sum count, because the brightness belongs to the dimmer.
fn additive(below: Color, top: Color) -> Color {
    let (r1, g1, b1) = below.rgb();
    let (r2, g2, b2) = top.rgb();
    Color::from_rgb((r1 + r2).min(1.0), (g1 + g2).min(1.0), (b1 + b2).min(1.0))
}

/// What a channel carries, for the FX Chain.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ChannelRole {
    Level,
    MixerColor(MixerColor),
    Wheel,
    Pan,
    Tilt,
}

/// Each channel once, as far as the array reaches.
fn distinct(
    role: ChannelRole,
    addresses: impl Iterator<Item = ChannelAddress>,
) -> [Option<(ChannelRole, ChannelAddress)>; MixerColor::COUNT] {
    let mut ranges: [Option<(ChannelRole, ChannelAddress)>; MixerColor::COUNT] =
        [None; MixerColor::COUNT];
    let mut count = 0;
    for address in addresses {
        let known = ranges[..count]
            .iter()
            .flatten()
            .any(|(_, other)| *other == address);
        if !known && count < ranges.len() {
            ranges[count] = Some((role, address));
            count += 1;
        }
    }
    ranges
}

fn one(
    role: ChannelRole,
    address: ChannelAddress,
) -> [Option<(ChannelRole, ChannelAddress)>; MixerColor::COUNT] {
    let mut ranges = [None; MixerColor::COUNT];
    ranges[0] = Some((role, address));
    ranges
}

pub(crate) enum Target {
    Dim(DimTarget),
    Color(Box<ColorTarget>),
    Motion(MotionTarget),
    Generic(GenericTarget),
}

impl Target {
    pub(crate) fn id(&self) -> Uuid {
        match self {
            Self::Dim(target) => target.id,
            Self::Color(target) => target.id,
            Self::Motion(target) => target.id,
            Self::Generic(target) => target.id,
        }
    }

    /// Whether the instance writes in this frame. A Dim, Color or Motion always does.
    pub(crate) fn packs(&self) -> bool {
        match self {
            Self::Dim(_) | Self::Color(_) => true,
            Self::Motion(target) => target.travel.is_some(),
            Self::Generic(target) => target.played(),
        }
    }

    /// The coarse byte of every channel with what it carries. Empty for a virtual dimmer.
    pub(crate) fn channels(&self) -> impl Iterator<Item = (ChannelRole, DmxAddress)> + '_ {
        let ranges: [Option<(ChannelRole, ChannelAddress)>; MixerColor::COUNT] = match self {
            Self::Dim(target) => match &target.output {
                DimOutput::Channel(range) => one(ChannelRole::Level, range.address),
                DimOutput::OnOff { dark, light } => distinct(
                    ChannelRole::Level,
                    dark.iter()
                        .chain(std::iter::once(light))
                        .map(|setting| setting.address),
                ),
                DimOutput::OnColor => [None; MixerColor::COUNT],
            },
            Self::Color(target) => match &target.output {
                ColorOutput::Mixer { mixer_colors, .. } => {
                    let mut ranges = [None; MixerColor::COUNT];
                    for ((range, slot), mixer_color) in mixer_colors
                        .iter()
                        .zip(&mut ranges)
                        .zip(MixerColor::VARIANTS)
                    {
                        *slot = range
                            .map(|range| (ChannelRole::MixerColor(*mixer_color), range.address));
                    }
                    ranges
                }
                ColorOutput::Wheel { settings, dark } => distinct(
                    ChannelRole::Wheel,
                    settings
                        .iter()
                        .map(|wheel| wheel.setting.address)
                        .chain(dark.iter().map(|setting| setting.address)),
                ),
                ColorOutput::Temperature(range) => one(ChannelRole::Level, range.address),
            },
            Self::Motion(target) => {
                let mut ranges = [None; MixerColor::COUNT];
                ranges[0] = target.pan.map(|range| (ChannelRole::Pan, range.address));
                ranges[1] = target.tilt.map(|range| (ChannelRole::Tilt, range.address));
                ranges
            }
            Self::Generic(target) => one(ChannelRole::Level, target.output.address),
        };
        ranges
            .into_iter()
            .flatten()
            .filter_map(|(role, address)| Some((role, address.coarse?)))
    }

    pub(crate) fn reset(&mut self) {
        match self {
            Self::Dim(target) => target.reset(),
            Self::Color(target) => target.reset(),
            Self::Motion(target) => target.reset(),
            Self::Generic(target) => target.reset(),
        }
    }
}
