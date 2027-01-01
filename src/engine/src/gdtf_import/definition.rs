//! The definition in a GDTF file (`description.xml`), as far as Lumeton reads it. A broken value stays
//! in its place as [`Unreadable`], so it costs only the channel, set or part that needs it.

use super::GdtfFileError;
use crate::model::FixtureType;
use crate::type_proposal::LONGEST_TEXT;
use roxmltree::{Document, Node, ParsingOptions};

/// Elements and the texts between them. The largest real definition has about 150,000.
const MAX_NODES: u32 = 2_000_000;

/// GDTF uses none, and the XML reader copies all of them for every element that adds one.
const MAX_NAMESPACES: usize = 100;

/// Free texts of any length, which Lumeton does not read.
const REMARKS: [&str; 2] = ["Description", "Text"];

/// How deep geometries may nest; real files reach 10. A geometry reference puts one such tree into
/// another.
const MAX_DEPTH: usize = FixtureType::MAX_PART_DEPTH / 2;

/// The text the file has in place of a value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Unreadable(pub String);

pub(super) type Written<T> = Result<T, Unreadable>;

/// The names on the way to a thing: `Head_Dimmer.Dimmer.Dimmer 1`.
pub(super) type Link = Vec<String>;

/// The one device of a file. Names without a text are empty.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Device {
    pub name: String,
    pub manufacturer: String,
    pub wheels: Vec<Wheel>,
    /// The trees a mode or a geometry reference stands on.
    pub geometries: Vec<Geometry>,
    pub modes: Vec<Mode>,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Wheel {
    pub name: String,
    pub slots: Vec<WheelSlot>,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct WheelSlot {
    /// `None` when the slot only names a filter.
    pub color: Written<Option<CieColor>>,
    pub picture: Option<String>,
}

/// CIE xyY.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct CieColor {
    pub x: f64,
    pub y: f64,
    pub luminance: f64,
}

impl CieColor {
    const WHITE: Self = Self {
        x: 0.3127,
        y: 0.3290,
        luminance: 100.0,
    };

    fn parse(text: &str) -> Option<Self> {
        let [x, y, luminance] = numbers(text)?;
        Some(Self { x, y, luminance })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Geometry {
    pub name: String,
    pub position: Written<Matrix>,
    /// Set when it stands for another geometry.
    pub reference: Option<GeometryReference>,
    pub children: Vec<Geometry>,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct GeometryReference {
    pub geometry: String,
    pub breaks: Vec<Break>,
}

/// Where the channels of a referenced geometry start within a DMX break.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Break {
    pub number: Written<i32>,
    /// Counts from 1.
    pub offset: Written<u32>,
}

/// Four rows; the last column is the offset in meters.
pub(super) type Matrix = [[f64; 4]; 4];

const NO_MOVE: Matrix = [
    [1.0, 0.0, 0.0, 0.0],
    [0.0, 1.0, 0.0, 0.0],
    [0.0, 0.0, 1.0, 0.0],
    [0.0, 0.0, 0.0, 1.0],
];

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Mode {
    pub name: String,
    pub geometry: String,
    pub channels: Vec<Channel>,
    /// The relations of the kind `Multiply`.
    pub multiplies: Vec<Multiply>,
}

/// The channel `master` scales the function `follower`.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Multiply {
    pub master: Link,
    pub follower: Link,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Channel {
    pub dmx_break: Written<DmxBreak>,
    /// Coarse first, empty for a channel without an address. Relative to the geometry reference its
    /// geometry sits in.
    pub offsets: Written<Vec<i32>>,
    pub geometry: String,
    pub initial_function: Option<Link>,
    /// Only in GDTF 1.0, which writes it here and not on the functions.
    pub default: Option<Written<DmxValue>>,
    pub logical_channels: Vec<LogicalChannel>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum DmxBreak {
    Number(i32),
    /// The geometry reference names it.
    Overwrite,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct LogicalChannel {
    pub attribute: String,
    pub functions: Vec<ChannelFunction>,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct ChannelFunction {
    pub name: String,
    pub attribute: String,
    pub dmx_from: Written<DmxValue>,
    pub default: Written<DmxValue>,
    pub physical_from: Written<f64>,
    pub physical_to: Written<f64>,
    /// Empty without one.
    pub wheel: String,
    pub mode_master: Option<ModeMaster>,
    pub sets: Vec<ChannelSet>,
}

/// The function applies while the channel `master` is between `from` and `to`.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct ModeMaster {
    pub master: Link,
    pub from: Written<DmxValue>,
    pub to: Written<DmxValue>,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct ChannelSet {
    pub name: String,
    pub dmx_from: Written<DmxValue>,
    pub physical_from: Option<Written<f64>>,
    pub physical_to: Option<Written<f64>>,
    /// The place of a slot on the wheel of the function, from 0.
    pub slot: Option<usize>,
}

/// `128/1`: a value and its bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct DmxValue {
    value: u64,
    /// 1 to 8, and `value` fits into them.
    bytes: u8,
    /// Written with an `s`: toward more bytes zeros follow instead of a repetition.
    shifting: bool,
}

impl DmxValue {
    const ZERO: Self = Self {
        value: 0,
        bytes: 1,
        shifting: false,
    };

    fn parse(text: &str) -> Option<Self> {
        let (value, bytes) = text.split_once('/')?;
        let (bytes, shifting) = match bytes.strip_suffix('s') {
            Some(bytes) => (bytes, true),
            None => (bytes, false),
        };
        let read = Self {
            value: value.trim().parse().ok()?,
            bytes: bytes.trim().parse().ok()?,
            shifting,
        };
        let fits = (1..=8).contains(&read.bytes) && read.value <= read.full();
        fits.then_some(read)
    }

    pub(super) fn bytes(self) -> u8 {
        self.bytes
    }

    /// The greatest value of its bytes.
    fn full(self) -> u64 {
        u64::MAX >> (64 - 8 * u32::from(self.bytes))
    }

    /// 0 to 1.
    pub(super) fn share(self) -> f64 {
        self.value as f64 / self.full() as f64
    }

    /// The value in the resolution of a channel of 1 to 3 bytes. Converted as GDTF does: toward fewer
    /// bytes the upper ones stay, toward more the bytes repeat (`255/1` is full everywhere).
    pub(super) fn in_resolution(self, bytes: usize) -> u32 {
        let own_bits = 8 * u32::from(self.bytes);
        let bits = match bytes {
            1 => 8,
            2 => 16,
            _ => 24,
        };
        let converted = if bits <= own_bits {
            self.value >> (own_bits - bits)
        } else if self.shifting {
            self.value << (bits - own_bits)
        } else {
            let mut repeated = 0;
            let mut missing = bits;
            while missing >= own_bits {
                missing -= own_bits;
                repeated |= self.value << missing;
            }
            repeated | (self.value >> (own_bits - missing))
        };
        #[expect(
            clippy::cast_possible_truncation,
            reason = "at most 24 bits, because the value fits into its own bytes"
        )]
        let converted = converted as u32;
        converted
    }
}

impl Device {
    pub(super) fn read(xml: &str) -> Result<Self, GdtfFileError> {
        if xml.matches("xmlns").count() > MAX_NAMESPACES {
            return Err(GdtfFileError::TooLarge);
        }
        let options = ParsingOptions {
            nodes_limit: MAX_NODES,
            ..ParsingOptions::default()
        };
        let document = Document::parse_with_options(xml, options).map_err(|error| match error {
            roxmltree::Error::NodesLimitReached => GdtfFileError::TooLarge,
            error => GdtfFileError::Damaged(error.to_string()),
        })?;
        let mut attributes = document.descendants().flat_map(|node| node.attributes());
        if attributes.any(|one| one.value().len() > LONGEST_TEXT && !REMARKS.contains(&one.name()))
        {
            return Err(GdtfFileError::TooLarge);
        }
        let root = document.root_element();
        let devices: Vec<Node<'_, '_>> = children(root, "FixtureType").collect();
        let [device] = devices.as_slice() else {
            return Err(GdtfFileError::FixtureTypes(devices.len()));
        };
        let device = *device;
        let is_1_0 = root.attribute("DataVersion") == Some("1.0");
        let geometries = (children(device, "Geometries"))
            .flat_map(|geometries| Geometry::all_in(geometries, 1))
            .collect::<Result<_, _>>()?;
        Ok(Self {
            name: name_of(device),
            manufacturer: device
                .attribute("Manufacturer")
                .unwrap_or_default()
                .to_owned(),
            wheels: in_collect(device, "Wheels", "Wheel")
                .map(Wheel::read)
                .collect(),
            geometries,
            modes: in_collect(device, "DMXModes", "DMXMode")
                .map(|mode| Mode::read(mode, is_1_0))
                .collect(),
        })
    }

    pub(super) fn geometry(&self, name: &str) -> Option<&Geometry> {
        self.geometries
            .iter()
            .find(|geometry| geometry.name == name)
    }

    pub(super) fn wheel(&self, name: &str) -> Option<&Wheel> {
        let mut wheels = self.wheels.iter();
        wheels.find(|wheel| !name.is_empty() && wheel.name == name)
    }
}

impl Wheel {
    fn read(wheel: Node<'_, '_>) -> Self {
        let slots = children(wheel, "Slot").map(|slot| WheelSlot {
            color: {
                let without = filled(slot, "Filter").is_none().then_some(CieColor::WHITE);
                written(slot, "Color", without, |text| {
                    CieColor::parse(text).map(Some)
                })
            },
            picture: filled(slot, "MediaFileName").map(str::to_owned),
        });
        Self {
            name: name_of(wheel),
            slots: slots.collect(),
        }
    }
}

/// What a geometry can be. Its other children describe it.
const GEOMETRIES: [&str; 18] = [
    "Geometry",
    "Axis",
    "FilterBeam",
    "FilterColor",
    "FilterGobo",
    "FilterShaper",
    "Beam",
    "MediaServerLayer",
    "MediaServerCamera",
    "MediaServerMaster",
    "Display",
    REFERENCE,
    "Laser",
    "WiringObject",
    "Inventory",
    "Structure",
    "Support",
    "Magnet",
];

const REFERENCE: &str = "GeometryReference";

impl Geometry {
    fn all_in(
        above: Node<'_, '_>,
        depth: usize,
    ) -> impl Iterator<Item = Result<Self, GdtfFileError>> {
        above
            .children()
            .filter(|child| GEOMETRIES.contains(&child.tag_name().name()))
            .map(move |geometry| Self::read(geometry, depth))
    }

    fn read(geometry: Node<'_, '_>, depth: usize) -> Result<Self, GdtfFileError> {
        if depth > MAX_DEPTH {
            return Err(GdtfFileError::TooDeep);
        }
        let is_reference = geometry.tag_name().name() == REFERENCE;
        Ok(Self {
            name: name_of(geometry),
            position: written(geometry, "Position", NO_MOVE, matrix),
            reference: is_reference.then(|| GeometryReference {
                geometry: name_in(geometry, "Geometry"),
                breaks: children(geometry, "Break")
                    .map(|named| Break {
                        number: written(named, "DMXBreak", 1, number),
                        offset: written(named, "DMXOffset", 1, number),
                    })
                    .collect(),
            }),
            children: Self::all_in(geometry, depth + 1).collect::<Result<_, _>>()?,
        })
    }
}

impl Mode {
    fn read(mode: Node<'_, '_>, is_1_0: bool) -> Self {
        let multiplies = in_collect(mode, "Relations", "Relation")
            .filter(|relation| relation.attribute("Type") == Some("Multiply"))
            .filter_map(|relation| {
                Some(Multiply {
                    master: link(relation, "Master")?,
                    follower: link(relation, "Follower")?,
                })
            });
        Self {
            name: name_of(mode),
            geometry: name_in(mode, "Geometry"),
            channels: in_collect(mode, "DMXChannels", "DMXChannel")
                .map(|channel| Channel::read(channel, is_1_0))
                .collect(),
            multiplies: multiplies.collect(),
        }
    }
}

impl Channel {
    fn read(channel: Node<'_, '_>, is_1_0: bool) -> Self {
        let logical_channels = children(channel, "LogicalChannel").map(|logical| LogicalChannel {
            attribute: link(logical, "Attribute").unwrap_or_default().join("."),
            functions: children(logical, "ChannelFunction")
                .map(ChannelFunction::read)
                .collect(),
        });
        Self {
            dmx_break: written(channel, "DMXBreak", DmxBreak::Number(1), |text| {
                if text == "Overwrite" {
                    Some(DmxBreak::Overwrite)
                } else {
                    number(text).map(DmxBreak::Number)
                }
            }),
            offsets: written(channel, "Offset", Vec::new(), |text| {
                if text.is_empty() || text == "None" {
                    Some(Vec::new())
                } else {
                    text.split(',').map(number).collect()
                }
            }),
            geometry: name_in(channel, "Geometry"),
            initial_function: link(channel, "InitialFunction"),
            default: is_1_0.then(|| written(channel, "Default", DmxValue::ZERO, DmxValue::parse)),
            logical_channels: logical_channels.collect(),
        }
    }

    /// The number of its functions and their sets.
    pub(super) fn entries(&self) -> usize {
        let functions = self.logical_channels.iter().flat_map(|one| &one.functions);
        functions.map(|function| 1 + function.sets.len()).sum()
    }

    /// The standard makes it of the geometry and the first attribute.
    pub(super) fn name(&self) -> String {
        let logical = self.logical_channels.first();
        let attribute = logical.map_or("", LogicalChannel::name);
        format!("{}_{attribute}", self.geometry)
    }

    /// The function that applies at rest: the one `InitialFunction` links to, otherwise the first.
    pub(super) fn initial_function(&self) -> Written<Option<&ChannelFunction>> {
        let Some(link) = &self.initial_function else {
            let logical = self.logical_channels.first();
            return Ok(logical.and_then(|logical| logical.functions.first()));
        };
        let is_own = link.first() == Some(&self.name());
        let function = is_own.then(|| self.function_at(link)).flatten();
        function.map(Some).ok_or_else(|| Unreadable(link.join(".")))
    }

    /// The value at rest: that of the initial function, in GDTF 1.0 that of the channel.
    pub(super) fn default_in_file(&self) -> Written<DmxValue> {
        if let Some(default) = &self.default {
            return default.clone();
        }
        let function = self.initial_function()?;
        function.map_or(Ok(DmxValue::ZERO), |function| function.default.clone())
    }

    /// The function a link leads to. Its first name is that of a channel.
    pub(super) fn function_at(&self, link: &Link) -> Option<&ChannelFunction> {
        let [_, logical, function] = link.as_slice() else {
            return None;
        };
        let mut logical_channels = self.logical_channels.iter();
        let logical = logical_channels.find(|channel| channel.name() == logical)?;
        let mut functions = logical.functions.iter();
        functions.find(|named| !function.is_empty() && named.name == *function)
    }
}

impl LogicalChannel {
    fn name(&self) -> &str {
        self.attribute.split('.').next().unwrap_or_default()
    }
}

impl ChannelFunction {
    fn read(function: Node<'_, '_>) -> Self {
        let sets = children(function, "ChannelSet").map(|set| ChannelSet {
            name: name_of(set),
            dmx_from: written(set, "DMXFrom", DmxValue::ZERO, DmxValue::parse),
            physical_from: (set.has_attribute("PhysicalFrom"))
                .then(|| written(set, "PhysicalFrom", 0.0, finite)),
            physical_to: (set.has_attribute("PhysicalTo"))
                .then(|| written(set, "PhysicalTo", 1.0, finite)),
            slot: (set.attribute("WheelSlotIndex"))
                .and_then(number::<usize>)
                .and_then(|slot| slot.checked_sub(1)),
        });
        Self {
            name: name_of(function),
            attribute: link(function, "Attribute")
                .map_or_else(|| "NoFeature".to_owned(), |names| names.join(".")),
            dmx_from: written(function, "DMXFrom", DmxValue::ZERO, DmxValue::parse),
            default: written(function, "Default", DmxValue::ZERO, DmxValue::parse),
            physical_from: written(function, "PhysicalFrom", 0.0, finite),
            physical_to: written(function, "PhysicalTo", 1.0, finite),
            wheel: name_in(function, "Wheel"),
            mode_master: link(function, "ModeMaster").map(|master| ModeMaster {
                master,
                from: written(function, "ModeFrom", DmxValue::ZERO, DmxValue::parse),
                to: written(function, "ModeTo", DmxValue::ZERO, DmxValue::parse),
            }),
            sets: sets.collect(),
        }
    }
}

fn children<'a, 'input: 'a>(
    above: Node<'a, 'input>,
    tag: &'static str,
) -> impl Iterator<Item = Node<'a, 'input>> {
    above
        .children()
        .filter(move |child| child.tag_name().name() == tag)
}

/// GDTF puts lists into an element of their own.
fn in_collect<'a, 'input: 'a>(
    above: Node<'a, 'input>,
    collect: &'static str,
    tag: &'static str,
) -> impl Iterator<Item = Node<'a, 'input>> {
    children(above, collect).flat_map(move |list| children(list, tag))
}

/// `default` without the attribute.
fn written<T>(
    node: Node<'_, '_>,
    attribute: &str,
    default: T,
    parse: impl FnOnce(&str) -> Option<T>,
) -> Written<T> {
    let Some(text) = node.attribute(attribute) else {
        return Ok(default);
    };
    parse(text.trim()).ok_or_else(|| Unreadable(text.to_owned()))
}

fn filled<'a>(node: Node<'a, '_>, attribute: &str) -> Option<&'a str> {
    node.attribute(attribute).filter(|text| !text.is_empty())
}

fn link(node: Node<'_, '_>, attribute: &str) -> Option<Link> {
    Some(filled(node, attribute)?.split('.').map(allowed).collect())
}

fn name_of(node: Node<'_, '_>) -> String {
    name_in(node, "Name")
}

fn name_in(node: Node<'_, '_>, attribute: &str) -> String {
    allowed(node.attribute(attribute).unwrap_or_default())
}

/// The standard allows only some characters in a name, and `.` separates the names of a link. Every
/// other one becomes a `_`, so names and links to them stay equal.
fn allowed(name: &str) -> String {
    let is_allowed =
        |letter: char| letter.is_ascii_alphanumeric() || " \"#%'()*+-/:;<=>@_`".contains(letter);
    name.chars()
        .map(|letter| if is_allowed(letter) { letter } else { '_' })
        .collect()
}

fn number<T: std::str::FromStr>(text: &str) -> Option<T> {
    text.trim().parse().ok()
}

fn finite(text: &str) -> Option<f64> {
    number(text).filter(|number: &f64| number.is_finite())
}

fn numbers<const N: usize>(text: &str) -> Option<[f64; N]> {
    let numbers: Option<Vec<f64>> = text.split(',').map(finite).collect();
    numbers?.try_into().ok()
}

/// `{1,0,0,0}{0,1,0,0}{0,0,1,0}{0,0,0,1}`
pub(super) fn matrix(text: &str) -> Option<Matrix> {
    let rows = text.strip_prefix('{')?.strip_suffix('}')?.split("}{");
    let rows: Option<Vec<[f64; 4]>> = rows.map(numbers).collect();
    rows?.try_into().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dmx_value_is_read_in_the_resolution_of_its_channel() {
        let read = |text: &str, bytes| {
            let value = DmxValue::parse(text);
            value.map(|value| value.in_resolution(bytes))
        };
        assert_eq!(read("128/1", 1), Some(128));
        assert_eq!(read("255/1", 2), Some(65535));
        assert_eq!(read("128/1s", 2), Some(32768));
        assert_eq!(read("32768/2", 1), Some(128));
        assert_eq!(read("128/1", 3), Some(0x80_8080));
        assert_eq!(read("4660/2", 3), Some(0x12_3412));
        assert_eq!(read("256/1", 1), None);
    }
}
