use super::definition::{
    Break, Channel, ChannelFunction, CieColor, Device, DmxBreak, DmxValue, Mode, Unreadable, Wheel,
    WheelSlot, Written,
};
use super::own_name;
use super::parts::{GeometryPlace, PartTree};
use super::rejection::{ChannelLabel, GdtfModeRejection};
use crate::model::{CapabilityColor, Channels, FixtureType};
use crate::type_proposal::attribute::{
    NO_FEATURE, label_of, picks_color_wheel_slot, standard_spelling,
};
use crate::type_proposal::stretch::LEFT_OVER;
use crate::type_proposal::{MOST_ENTRIES, ReadChannel, ReadFunction, ReadSet, Reason, SlotColor};
use crate::value::{Color, Percent};
use std::collections::{BTreeMap, HashMap};
use std::ptr;
use uuid::Uuid;

/// A mode with the links between its channels resolved once.
pub(super) struct ChannelSource<'a> {
    device: &'a Device,
    mode: &'a Mode,
    new_id: fn() -> Uuid,
    /// Of two channels with one name the first counts.
    by_name: HashMap<String, usize>,
    /// By the place of a channel: the dimmers without an address that scale its default.
    dimmed_by: HashMap<usize, Vec<&'a Channel>>,
}

impl<'a> ChannelSource<'a> {
    pub(super) fn of(device: &'a Device, mode: &'a Mode, new_id: fn() -> Uuid) -> Self {
        let mut by_name = HashMap::new();
        for (index, channel) in mode.channels.iter().enumerate() {
            by_name.entry(channel.name()).or_insert(index);
        }
        let mut source = Self {
            device,
            mode,
            new_id,
            by_name,
            dimmed_by: HashMap::new(),
        };
        for multiply in &mode.multiplies {
            let ([master], Some(follower)) =
                (multiply.master.as_slice(), multiply.follower.first())
            else {
                continue;
            };
            let (Some((_, master)), Some((index, channel))) =
                (source.channel_named(master), source.channel_named(follower))
            else {
                continue;
            };
            let follower = channel.function_at(&multiply.follower);
            let scales_default = match (channel.initial_function(), follower) {
                (Ok(Some(initial)), Some(follower)) => ptr::eq(initial, follower),
                _ => false,
            };
            if scales_default && master.offsets.as_ref().is_ok_and(Vec::is_empty) {
                source.dimmed_by.entry(index).or_default().push(master);
            }
        }
        source
    }

    fn channel_named(&self, name: &str) -> Option<(usize, &'a Channel)> {
        let index = *self.by_name.get(name)?;
        Some((index, self.mode.channels.get(index)?))
    }

    /// What the channel at `index` sends at rest. A dimmer without an address that scales it (a
    /// relation `Multiply`) counts in with its own default.
    fn default_of(&self, index: usize, channel: &Channel, bytes: usize) -> Written<u32> {
        let mut scaled = f64::from(channel.default_in_file()?.in_resolution(bytes));
        for dimmer in self.dimmed_by.get(&index).into_iter().flatten() {
            scaled *= dimmer.default_in_file()?.share();
        }
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "the default of a channel times shares of 0 to 1 stays inside the channel"
        )]
        let scaled = scaled.round() as u32;
        Ok(scaled)
    }
}

/// The channels of a mode, sorted by address. A channel without an address is left out. One in a
/// shared geometry comes once per geometry reference, moved by its offset. A channel the file
/// contradicts itself about keeps its address and its default, but what it does stays unread.
pub(super) fn channels_of(
    source: &ChannelSource<'_>,
    tree: &PartTree<'_>,
    notes: &mut Vec<String>,
) -> Result<Vec<ReadChannel>, GdtfModeRejection> {
    let mut channels = Vec::new();
    let mut entries = 0;
    for placed in placed_channels(source.mode, tree, notes)? {
        let (channel, bytes) = (placed.channel, placed.bytes);
        let default = source.default_of(placed.index, channel, bytes);
        let own_entries = placed.places.len().saturating_mul(channel.entries());
        let functions = match &default {
            _ if placed.is_foreign => Err(Reason::ForeignPart),
            _ if entries + own_entries > MOST_ENTRIES => Err(Reason::TooLarge),
            Err(_) => Err(Reason::BrokenValue),
            Ok(_) => functions_of(source, channel, bytes, notes),
        };
        let problem = functions.as_ref().err().copied();
        if problem.is_none() {
            entries += own_entries;
        }
        let mut functions = functions.unwrap_or_default();
        if functions.is_empty() {
            functions.extend(unread_function(source, channel, bytes));
        }
        for (part_id, offsets) in placed.places {
            let functions = functions.iter().cloned().map(|function| ReadFunction {
                id: (source.new_id)(),
                ..function
            });
            channels.push(ReadChannel {
                id: (source.new_id)(),
                part_id,
                ch: Channels::of_channels(&offsets).ok_or_else(|| {
                    GdtfModeRejection::TooManyBytes {
                        channel: ChannelLabel::in_file(channel),
                        bytes,
                    }
                })?,
                offsets,
                default: *default.as_ref().unwrap_or(&0),
                functions: functions.collect(),
                problem,
            });
        }
    }
    channels.sort_by_key(|channel| channel.ch.coarse);
    Ok(channels)
}

/// A channel of the file with the parts it lands on and its addresses there.
struct PlacedChannel<'a> {
    /// Its place in the file.
    index: usize,
    channel: &'a Channel,
    bytes: usize,
    places: Vec<(Option<Uuid>, Vec<u16>)>,
    /// Its geometry is not in the mode.
    is_foreign: bool,
}

/// Only the addresses are looked at, so a mode Lumeton cannot patch is rejected before its functions
/// are read.
fn placed_channels<'a>(
    mode: &'a Mode,
    tree: &PartTree<'_>,
    notes: &mut Vec<String>,
) -> Result<Vec<PlacedChannel<'a>>, GdtfModeRejection> {
    let mut placed = Vec::new();
    let mut foreign = Vec::new();
    let mut addresses = Addresses::default();
    for (index, channel) in mode.channels.iter().enumerate() {
        let offsets = channel.offsets.as_deref();
        let offsets = offsets.map_err(|Unreadable(written)| GdtfModeRejection::AddressForm {
            channel: ChannelLabel::in_file(channel),
            written: written.clone(),
        })?;
        if offsets.is_empty() {
            continue;
        }
        let bytes = offsets.len();
        if bytes > Channels::MAX_BYTES {
            return Err(GdtfModeRejection::TooManyBytes {
                channel: ChannelLabel::in_file(channel),
                bytes,
            });
        }
        let mut places = Vec::new();
        for place in tree.places_of(&channel.geometry) {
            let label = ChannelLabel {
                geometry: place.part_name.to_owned(),
                ..ChannelLabel::in_file(channel)
            };
            let (dmx_break, start) = start_of(channel, place, &label)?;
            places.push((
                place.part_id,
                addresses.take(dmx_break, start, offsets, &label)?,
            ));
        }
        let is_foreign = places.is_empty();
        let list = if is_foreign {
            &mut foreign
        } else {
            &mut placed
        };
        list.push(PlacedChannel {
            index,
            channel,
            bytes,
            places,
            is_foreign,
        });
    }
    // The addresses of a foreign channel may count from a part this mode does not have, so those of
    // the other channels come first.
    for mut channel in foreign {
        let label = ChannelLabel::in_file(channel.channel);
        let taken = match (&channel.channel.dmx_break, &channel.channel.offsets) {
            (Ok(DmxBreak::Number(dmx_break)), Ok(offsets)) => {
                addresses.take(*dmx_break, 1, offsets, &label).ok()
            }
            _ => None,
        };
        match taken {
            Some(offsets) => {
                channel.places.push((None, offsets));
                placed.push(channel);
            }
            None => notes.push(format!(
                "{label}: left out, because it sits on a part this mode does not have"
            )),
        }
    }
    if placed.is_empty() {
        return Err(GdtfModeRejection::NoChannel);
    }
    Ok(placed)
}

/// The DMX break of a channel, and the address its offsets count from.
fn start_of(
    channel: &Channel,
    place: &GeometryPlace<'_>,
    label: &ChannelLabel,
) -> Result<(i32, u32), GdtfModeRejection> {
    let readable = |Unreadable(written): &Unreadable| GdtfModeRejection::AddressForm {
        channel: label.clone(),
        written: written.clone(),
    };
    let dmx_break = channel.dmx_break.as_ref().map_err(readable)?;
    let named: Option<&Break> = match (dmx_break, place.breaks) {
        (DmxBreak::Number(dmx_break), None) => return Ok((*dmx_break, 1)),
        (DmxBreak::Number(dmx_break), Some(breaks)) => {
            let mut breaks = breaks.iter();
            breaks.find(|named| named.number.as_ref() == Ok(dmx_break))
        }
        // GDTF: the last break of the reference overwrites.
        (DmxBreak::Overwrite, breaks) => breaks.and_then(<[Break]>::last),
    };
    let named = named.ok_or_else(|| GdtfModeRejection::NoStartAddress(label.clone()))?;
    let number = named.number.as_ref().map_err(readable)?;
    let offset = named.offset.as_ref().map_err(readable)?;
    Ok((*number, *offset))
}

/// The addresses of a mode, each with its channel. Gaps are fine: they rest at 0.
#[derive(Default)]
struct Addresses {
    dmx_break: Option<i32>,
    taken: BTreeMap<u16, ChannelLabel>,
}

impl Addresses {
    /// Takes what lies `offsets` from `start`, both counted from 1.
    fn take(
        &mut self,
        dmx_break: i32,
        start: u32,
        offsets: &[i32],
        label: &ChannelLabel,
    ) -> Result<Vec<u16>, GdtfModeRejection> {
        let first = *self.dmx_break.get_or_insert(dmx_break);
        if first != dmx_break {
            return Err(GdtfModeRejection::SeveralBreaks {
                first,
                second: dmx_break,
            });
        }
        let mut addresses = Vec::new();
        for offset in offsets {
            let address = i64::from(*offset) + i64::from(start) - 1;
            if *offset < 1 || address < 1 {
                return Err(GdtfModeRejection::AddressBelow1(label.clone()));
            }
            let address = u16::try_from(address)
                .ok()
                .filter(|address| usize::from(*address) <= FixtureType::MAX_CHANNELS)
                .ok_or_else(|| GdtfModeRejection::TooManyChannels {
                    channel: label.clone(),
                    address,
                })?;
            let before = self.taken.get(&address);
            let before = before.or_else(|| addresses.contains(&address).then_some(label));
            if let Some(before) = before {
                return Err(GdtfModeRejection::AddressTwice {
                    address,
                    first: before.clone(),
                    second: label.clone(),
                });
            }
            addresses.push(address);
        }
        for address in &addresses {
            self.taken.insert(*address, label.clone());
        }
        Ok(addresses)
    }
}

/// A function with its DMX values, from its start to one below the next function of its logical
/// channel.
#[derive(Clone, Copy)]
struct FunctionRange<'a> {
    function: &'a ChannelFunction,
    from: u32,
    to: u32,
}

impl FunctionRange<'_> {
    fn has_function(&self) -> bool {
        attribute_of(self.function) != NO_FEATURE
    }
}

/// GDTF ignores the case of attribute names, Lumeton does not, so known ones get the spelling of
/// the standard.
fn attribute_of(function: &ChannelFunction) -> &str {
    standard_spelling(&function.attribute).unwrap_or(&function.attribute)
}

/// Whether a function applies while the channel it depends on (`ModeMaster`) has its default.
/// Lumeton has no conditions, so a type shows what the fixture does at rest.
fn holds_at_rest(source: &ChannelSource<'_>, function: &ChannelFunction) -> Result<bool, Reason> {
    let Some(link) = &function.mode_master else {
        return Ok(true);
    };
    let master = link.master.first();
    let (_, master) = master
        .and_then(|name| source.channel_named(name))
        .ok_or(Reason::BrokenValue)?;
    let default = master.default_in_file()?;
    let (from, to) = (link.from.clone()?, link.to.clone()?);
    // Compared in the coarsest of the three resolutions, where the conversion keeps their order.
    let bytes = default.bytes().min(from.bytes()).min(to.bytes());
    let read = |value: DmxValue| value.in_resolution(usize::from(bytes));
    Ok((read(from)..=read(to)).contains(&read(default)))
}

fn ranges_at_rest<'a>(
    source: &ChannelSource<'_>,
    channel: &'a Channel,
    bytes: usize,
) -> Result<Vec<Vec<FunctionRange<'a>>>, Reason> {
    let full = Channels::full_of(bytes);
    let mut logical_channels = Vec::new();
    for logical in &channel.logical_channels {
        let mut ranges = Vec::new();
        for function in &logical.functions {
            if holds_at_rest(source, function)? {
                ranges.push(FunctionRange {
                    function,
                    from: function.dmx_from.clone()?.in_resolution(bytes),
                    to: full,
                });
            }
        }
        ranges.sort_by_key(|range| range.from);
        let mut neighbours = ranges.array_windows();
        if neighbours.any(|[before, after]| before.from == after.from) {
            return Err(Reason::SharedStart);
        }
        let next_starts: Vec<u32> = ranges.iter().skip(1).map(|range| range.from).collect();
        for (range, next) in ranges.iter_mut().zip(next_starts) {
            range.to = next - 1;
        }
        logical_channels.push(ranges);
    }
    Ok(logical_channels)
}

/// The logical channels of a channel share its DMX values, and each value belongs to the function
/// that is not `NoFeature`. If two functions claim the same values, the first wins and the other
/// gives a Log line.
fn functions_of(
    source: &ChannelSource<'_>,
    channel: &Channel,
    bytes: usize,
    notes: &mut Vec<String>,
) -> Result<Vec<ReadFunction>, Reason> {
    let label = ChannelLabel::in_file(channel);
    let logical_channels = ranges_at_rest(source, channel, bytes)?;
    let mut kept: Vec<FunctionRange<'_>> = Vec::new();
    let mut left_out = Vec::new();
    for range in logical_channels.iter().flatten() {
        if !range.has_function() {
            continue;
        }
        let first = kept
            .iter()
            .find(|first| first.from <= range.to && range.from <= first.to);
        match first {
            Some(_) => {
                let name = own_name(&range.function.name).unwrap_or(&range.function.attribute);
                left_out.push(format!("\"{name}\""));
            }
            None => kept.push(*range),
        }
    }
    if !left_out.is_empty() {
        notes.push(format!(
            "{label}: left out {}, whose DMX values belong to a function before it",
            left_out.join(", ")
        ));
    }
    kept.sort_by_key(|range| range.from);
    kept.iter()
        .map(|piece| function_of(source, piece, bytes, &label, notes))
        .collect()
}

/// The whole channel under its name in the file, for a channel without a function that could be read
/// or that holds at rest. `None` if the file says that it does nothing.
fn unread_function(
    source: &ChannelSource<'_>,
    channel: &Channel,
    bytes: usize,
) -> Option<ReadFunction> {
    let functions = (channel.logical_channels.iter()).flat_map(|logical| &logical.functions);
    let mut attributes = functions.map(attribute_of);
    let attribute = attributes.find(|attribute| *attribute != NO_FEATURE)?;
    Some(ReadFunction {
        id: (source.new_id)(),
        name: None,
        attribute: LEFT_OVER.to_owned(),
        label: Some(label_of(attribute)),
        dmx_from: 0,
        dmx_to: Channels::full_of(bytes),
        physical: None,
        sets: Vec::new(),
    })
}

/// What a `ChannelSet` marks, or what lies before the first one.
struct Stretch {
    name: Option<String>,
    from: u32,
    to: u32,
    /// As the set itself names them.
    physical: (Option<f64>, Option<f64>),
    color: Option<SlotColor>,
    image: Option<String>,
}

impl Stretch {
    /// Whether it is like an unnamed neighbour.
    fn is_plain(&self) -> bool {
        self.name.is_none() && self.color.is_none() && self.image.is_none()
    }
}

/// One function with its `ChannelSet`s. The physical ends of a set are its own, or its share of
/// those of the function. Unnamed stretches side by side become one set.
fn function_of(
    source: &ChannelSource<'_>,
    piece: &FunctionRange<'_>,
    bytes: usize,
    label: &ChannelLabel,
    notes: &mut Vec<String>,
) -> Result<ReadFunction, Reason> {
    let function = piece.function;
    let physical_from = function.physical_from.clone()?;
    let physical_to = function.physical_to.clone()?;
    let mut kept: Vec<Stretch> = Vec::new();
    for mut stretch in stretches_of(source, piece, bytes, label, notes)? {
        match kept.last_mut() {
            Some(last) if last.is_plain() && stretch.is_plain() => {
                last.to = stretch.to;
                last.physical = (None, None);
            }
            Some(last) => {
                last.to = stretch.from - 1;
                kept.push(stretch);
            }
            None => {
                stretch.from = piece.from;
                kept.push(stretch);
            }
        }
    }
    if let Some(last) = kept.last_mut() {
        last.to = piece.to;
    }
    let length = f64::from(piece.to - piece.from);
    let physical_at = |dmx: u32| {
        if length > 0.0 {
            physical_from + (physical_to - physical_from) * f64::from(dmx - piece.from) / length
        } else {
            physical_from
        }
    };
    let sets = kept.into_iter().map(|stretch| {
        let (from, to) = stretch.physical;
        ReadSet {
            name: stretch.name,
            dmx_from: stretch.from,
            dmx_to: stretch.to,
            physical_from: from.unwrap_or_else(|| physical_at(stretch.from)),
            physical_to: to.unwrap_or_else(|| physical_at(stretch.to)),
            color: stretch.color,
            image: stretch.image,
        }
    });
    // GDTF assumes 0 to 1 for a function without physical values.
    let named_ends = (physical_from, physical_to) != (0.0, 1.0);
    Ok(ReadFunction {
        id: (source.new_id)(),
        name: own_name(&function.name).map(str::to_owned),
        attribute: attribute_of(function).to_owned(),
        label: None,
        dmx_from: piece.from,
        dmx_to: piece.to,
        physical: named_ends.then_some((physical_from, physical_to)),
        sets: sets.collect(),
    })
}

/// The stretches of the `ChannelSet`s in DMX order. An unnamed one comes first if the first set
/// starts later than the function.
fn stretches_of(
    source: &ChannelSource<'_>,
    piece: &FunctionRange<'_>,
    bytes: usize,
    label: &ChannelLabel,
    notes: &mut Vec<String>,
) -> Result<Vec<Stretch>, Reason> {
    let function = piece.function;
    let wheel = source.device.wheel(&function.wheel);
    let is_color_wheel = picks_color_wheel_slot(attribute_of(function));
    let mut stretches: Vec<Stretch> = Vec::new();
    for set in &function.sets {
        let dmx_from = match &set.dmx_from {
            Ok(dmx_from) => dmx_from.in_resolution(bytes),
            // A set the channel can never send, so the function goes on without it.
            Err(Unreadable(written)) => {
                notes.push(format!(
                    "{label}: left out the channel set \"{}\", because \"{written}\" is no DMX value",
                    set.name
                ));
                continue;
            }
        };
        let inside = (piece.from..=piece.to).contains(&dmx_from);
        let after_last = stretches.last().is_none_or(|last| last.from < dmx_from);
        if !(inside && after_last) {
            return Err(Reason::SetOutOfPlace);
        }
        let slot = wheel.and_then(|wheel| wheel.slots.get(set.slot?));
        if let Some(Err(Unreadable(written))) = slot.map(|slot| &slot.color) {
            notes.push(format!(
                "{label}: \"{}\" has no color, because \"{written}\" is none",
                set.name
            ));
        }
        let color = wheel.zip(slot).and_then(|(wheel, slot)| {
            let color = slot.color.as_ref().ok().copied().flatten()?;
            if is_color_wheel && is_black(color, wheel) {
                return Some(SlotColor::Black);
            }
            capability_color(color).map(SlotColor::Light)
        });
        stretches.push(Stretch {
            name: own_name(&set.name).map(str::to_owned),
            from: dmx_from,
            to: piece.to,
            physical: (
                set.physical_from.clone().transpose()?,
                set.physical_to.clone().transpose()?,
            ),
            color,
            image: slot.and_then(|slot| slot.picture.clone()),
        });
    }
    let next_starts: Vec<u32> = stretches.iter().skip(1).map(|next| next.from).collect();
    for (stretch, next) in stretches.iter_mut().zip(next_starts) {
        stretch.to = next - 1;
    }
    let first_from = stretches.first().map(|first| first.from);
    if let Some(first_from) = first_from.filter(|from| *from > piece.from) {
        stretches.insert(
            0,
            Stretch {
                name: None,
                from: piece.from,
                to: first_from - 1,
                physical: (None, None),
                color: None,
                image: None,
            },
        );
    }
    Ok(stretches)
}

impl From<Unreadable> for Reason {
    fn from(_: Unreadable) -> Self {
        Self::BrokenValue
    }
}

/// Whether the slot lets no light through: it has no luminance, but another slot of its wheel does.
/// Without any luminance on the wheel the file does not say it.
fn is_black(color: CieColor, wheel: &Wheel) -> bool {
    let has_light =
        |slot: &WheelSlot| matches!(slot.color, Ok(Some(color)) if color.luminance > 0.0);
    color.luminance == 0.0 && wheel.slots.iter().any(has_light)
}

/// Hue and saturation of the slot, from CIE xyY. The brightness is dropped, because it belongs to
/// the dimmer.
fn capability_color(color: CieColor) -> Option<CapabilityColor> {
    let (x, y) = (color.x, color.y);
    if y <= 0.0 {
        return None;
    }
    let (big_x, big_z) = (x / y, (1.0 - x - y) / y);
    let linear = [
        3.2406 * big_x - 1.5372 - 0.4986 * big_z,
        -0.9689 * big_x + 1.8758 + 0.0415 * big_z,
        0.0557 * big_x - 0.2040 + 1.0570 * big_z,
    ]
    .map(|light: f64| light.max(0.0));
    let brightest = linear.iter().copied().fold(0.0, f64::max);
    if brightest <= 0.0 {
        return None;
    }
    let [red, green, blue] = linear.map(|light| {
        let light = light / brightest;
        if light <= 0.003_130_8 {
            12.92 * light
        } else {
            1.055 * light.powf(1.0 / 2.4) - 0.055
        }
    });
    #[expect(
        clippy::cast_possible_truncation,
        reason = "shares of light from 0 to 1; whole degrees and percents survive f32"
    )]
    let measured = Color::from_rgb(red as f32, green as f32, blue as f32);
    // Rounded, because slot colors are measured values.
    let saturation = (measured.saturation().fraction() * 100.0).round();
    let degrees = if saturation == 0.0 {
        0.0
    } else {
        (measured.hue().fraction() * 360.0)
            .round()
            .rem_euclid(360.0)
    };
    Some(CapabilityColor::new(Color::new(
        Percent::from_fraction(degrees / 360.0),
        Percent::from_fraction(saturation / 100.0),
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slot_color(x: f64, y: f64) -> Option<CapabilityColor> {
        let luminance = 50.0;
        capability_color(CieColor { x, y, luminance })
    }

    fn hue_and_saturation(x: f64, y: f64) -> (f64, f64) {
        let color = slot_color(x, y).expect("color").color();
        (
            (f64::from(color.hue().fraction()) * 360.0).round(),
            (f64::from(color.saturation().fraction()) * 100.0).round(),
        )
    }

    #[test]
    fn a_slot_color_keeps_its_hue_and_saturation_and_drops_its_brightness() {
        assert_eq!(hue_and_saturation(0.3127, 0.3290), (0.0, 0.0), "white");
        assert_eq!(hue_and_saturation(0.64, 0.33), (0.0, 100.0), "red");
        assert_eq!(hue_and_saturation(0.3, 0.6), (120.0, 100.0), "green");
        assert_eq!(hue_and_saturation(0.15, 0.06), (240.0, 100.0), "blue");
        let (hue, saturation) = hue_and_saturation(0.4193, 0.5053);
        assert!((55.0..=65.0).contains(&hue), "yellow at {hue}");
        assert!(saturation > 80.0);
        assert_eq!(slot_color(0.3, 0.0), None);
    }
}
