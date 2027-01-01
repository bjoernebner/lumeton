//! Finds the channels of a QLC+ mode with their bytes, and the heads they sit in.

use super::QlcModeRejection;
use super::definition::{ChannelSpec, Fixture, ModeSpec, Physical};
use crate::dmx::UNIVERSE_SIZE;
use crate::model::{AxisDegrees, AxisLengths, FixturePart};
use imbl::Vector;
use std::collections::{BTreeMap, HashMap};
use uuid::Uuid;

/// Ends the preset of a fine channel.
const FINE: &str = "Fine";

/// In meters, for a device without any size.
const PITCH_WITHOUT_SIZE: f64 = 0.1;

#[derive(Clone, Debug)]
pub(super) struct PlacedChannel<'a> {
    pub spec: &'a ChannelSpec,
    /// The number of its head, or `None` for the device itself.
    pub head: Option<usize>,
    /// The addresses of its bytes, coarse first.
    pub offsets: Vec<u16>,
}

/// The channels sorted by address, and the size of the mode.
pub(super) fn placed_channels<'a>(
    fixture: &'a Fixture,
    mode: &ModeSpec,
) -> Result<(Vec<PlacedChannel<'a>>, usize), QlcModeRejection> {
    let mut specs: HashMap<&str, &ChannelSpec> = HashMap::new();
    for spec in &fixture.channels {
        // Of two channels with one name the first counts.
        specs.entry(spec.name.trim()).or_insert(spec);
    }
    // Each has an address of its own.
    if mode.channels.len() > UNIVERSE_SIZE {
        return Err(QlcModeRejection::TooManyChannels);
    }
    let heads = heads_of(mode)?;
    let mut footprint = 0;
    let mut coarse: Vec<PlacedChannel<'a>> = Vec::new();
    let mut fine: Vec<PlacedChannel<'a>> = Vec::new();
    for channel in &mode.channels {
        let address = channel
            .number
            .checked_add(1)
            .filter(|address| *address <= UNIVERSE_SIZE)
            .and_then(|address| u16::try_from(address).ok())
            .ok_or(QlcModeRejection::TooManyChannels)?;
        footprint = footprint.max(usize::from(address));
        let name = at_rest(&specs, mode, &channel.name)?;
        let spec = specs
            .get(name)
            .ok_or_else(|| QlcModeRejection::ChannelNotFound(name.to_owned()))?;
        let placed = PlacedChannel {
            spec,
            head: heads.get(&channel.number).copied(),
            offsets: vec![address],
        };
        if is_fine(spec) {
            fine.push(placed);
        } else {
            coarse.push(placed);
        }
    }
    let by_address =
        |one: &PlacedChannel<'_>, other: &PlacedChannel<'_>| one.offsets.cmp(&other.offsets);
    coarse.sort_by(by_address);
    fine.sort_by(by_address);
    let mut alone = Vec::new();
    for byte in fine {
        match coarse.iter_mut().find(|channel| is_byte_of(&byte, channel)) {
            Some(channel) => channel.offsets.extend(byte.offsets),
            // It stays a channel of its own that nothing plays.
            None => alone.push(byte),
        }
    }
    coarse.append(&mut alone);
    coarse.sort_by(by_address);
    let twice = coarse
        .array_windows()
        .find(|[one, other]| one.offsets.first() == other.offsets.first());
    if let Some([channel, _]) = twice {
        return Err(QlcModeRejection::AddressTwice(channel.spec.name.clone()));
    }
    Ok((coarse, footprint))
}

/// The channel that stands for `name` while every channel rests.
fn at_rest<'a>(
    specs: &HashMap<&str, &'a ChannelSpec>,
    mode: &'a ModeSpec,
    name: &'a str,
) -> Result<&'a str, QlcModeRejection> {
    let name = name.trim();
    for channel in &mode.channels {
        let trigger = channel.name.trim();
        let spec = specs
            .get(trigger)
            .ok_or_else(|| QlcModeRejection::ChannelNotFound(trigger.to_owned()))?;
        let rest = u32::from(spec.default.unwrap_or(0));
        let there = (spec.capabilities.iter()).find(|one| (one.from..=one.to).contains(&rest));
        let alias = there.and_then(|there| {
            (there.aliases.iter())
                .find(|alias| alias.mode.trim() == mode.name.trim() && alias.channel.trim() == name)
        });
        if let Some(alias) = alias {
            return Ok(alias.with.trim());
        }
    }
    Ok(name)
}

/// Whether the channel is the fine byte of another.
fn is_fine(spec: &ChannelSpec) -> bool {
    match (&spec.preset, &spec.group) {
        (Some(preset), _) => preset.ends_with(FINE),
        // Some files mark a coarse channel by mistake, but only that has several capabilities.
        (None, Some(group)) => group.byte > 0 && spec.capabilities.len() < 2,
        (None, None) => false,
    }
}

/// Whether `fine` is the missing byte of `coarse`: both have the same head and preset. Of several
/// coarse channels the first without a fine byte counts, because files list both in one order.
fn is_byte_of(fine: &PlacedChannel<'_>, coarse: &PlacedChannel<'_>) -> bool {
    let (Some(preset), Some(fine_preset)) = (&coarse.spec.preset, &fine.spec.preset) else {
        return false;
    };
    let has_room = coarse.offsets.len() == 1 && coarse.head == fine.head;
    // `BeamZoomFine` belongs to `BeamZoomSmallBig`.
    let stem = fine_preset.strip_suffix(FINE);
    has_room && stem.is_some_and(|stem| preset.starts_with(stem))
}

/// The head of each channel, by the number of the channel. A channel all heads share belongs to the
/// device itself.
fn heads_of(mode: &ModeSpec) -> Result<HashMap<usize, usize>, QlcModeRejection> {
    // Sorted, so the rejection names the same channel every time.
    let mut heads: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for (index, head) in mode.heads.iter().enumerate() {
        for number in &head.channels {
            if mode
                .channels
                .iter()
                .all(|channel| channel.number != *number)
            {
                return Err(QlcModeRejection::HeadWithoutChannel(index + 1));
            }
            let sharing = heads.entry(*number).or_default();
            if !sharing.contains(&index) {
                sharing.push(index);
            }
        }
    }
    let mut head_of = HashMap::new();
    for (number, sharing) in heads {
        match sharing.as_slice() {
            several if several.len() == mode.heads.len() => {}
            [only] => {
                head_of.insert(number, *only);
            }
            _ => return Err(QlcModeRejection::HeadsShareChannel(number + 1)),
        }
    }
    Ok(head_of)
}

/// A part for each head that has a channel of its own, by the number of the head. They stand in a
/// grid as wide as the device, or in one row when the file does not arrange them.
pub(super) fn parts_of(
    mode: &ModeSpec,
    physical: &Physical,
    channels: &[PlacedChannel<'_>],
    new_id: fn() -> Uuid,
) -> (Vector<FixturePart>, HashMap<usize, Uuid>) {
    let count = mode.heads.len();
    let columns = match physical.layout {
        Some(layout) if layout.columns.checked_mul(layout.rows) == Some(count) => layout.columns,
        Some(layout) if layout.rows == count => 1,
        _ => count,
    };
    let columns = columns.max(1);
    let rows = count.div_ceil(columns);
    let size = physical.dimensions;
    let pitch = if columns > 1 {
        size.width / columns as f64
    } else {
        size.height / rows.max(1) as f64
    };
    let pitch = if pitch > 0.0 && pitch.is_finite() {
        pitch / 1000.0
    } else {
        PITCH_WITHOUT_SIZE
    };
    let from_middle = |at: usize, count: usize| {
        let offset = (at as f64 - (count as f64 - 1.0) / 2.0) * pitch;
        // Rounded to a tenth of a millimeter, so files hold readable numbers.
        (offset * 10_000.0).round() / 10_000.0 + 0.0
    };
    let mut parts = Vector::new();
    let mut part_of = HashMap::new();
    for head in 0..count {
        if channels.iter().all(|channel| channel.head != Some(head)) {
            continue;
        }
        let id = new_id();
        part_of.insert(head, id);
        parts.push_back(FixturePart {
            id,
            name: format!("Head {}", head + 1),
            offset: AxisLengths::new(
                from_middle(head % columns, columns),
                from_middle(head / columns, rows),
                0.0,
            ),
            rotation: AxisDegrees::new(0.0, 0.0, 0.0),
            parts: Vector::new(),
        });
    }
    (parts, part_of)
}
