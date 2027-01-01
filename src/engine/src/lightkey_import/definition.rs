//! The fixture profile in a Lightkey file, as far as Lumeton reads it. What is broken in a capability
//! stays in its place as [`Unreadable`], so it costs only its channel.

use super::LightkeyFileError;
use super::archive::{Record, Unreadable, Written, opened};
use super::beams::BeamLayout;
use super::plist::{Object, PropertyListError};
use std::collections::{BTreeSet, HashSet};
use std::ops::Range;

/// Capabilities, settings, their values and ranges of beams together. The largest real file has
/// 30,000, but several modes can link to the same capability, so the size of the file is no limit.
const MAX_ENTRIES: usize = 200_000;

/// The largest real file has 142.
const MAX_MODES: usize = 1024;

/// Enough for every second beam of a fixture that fills a universe.
const MAX_RANGE_BYTES: usize = 2048;

/// The one device of a file. Names without a text are empty.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Device {
    pub name: String,
    pub manufacturer: String,
    /// `None` when the file does not know the travel.
    pub pan_deg: Option<f64>,
    pub tilt_deg: Option<f64>,
    pub beams: BeamLayout,
    pub modes: Vec<Mode>,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Mode {
    /// Unique in the file.
    pub name: String,
    /// How many channels it has.
    pub footprint: Written<i64>,
    /// In no order: the file holds a set.
    pub capabilities: Vec<Capability>,
}

/// What a range of a channel does.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Capability {
    /// `ColorWheel` for the class `LXColorWheelCapability`, `None` without a class.
    pub kind: Option<String>,
    /// Counts from 0.
    pub channel: Written<i64>,
    pub content: Written<Content>,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Content {
    /// Given by whoever wrote the file.
    pub name: Option<String>,
    /// The beams it belongs to, `None` for the whole fixture.
    pub beams: Option<IndexSet>,
    /// Which gobo wheel or prism it turns, from 0.
    pub wheel: Option<i64>,
    pub condition: Option<Condition>,
    /// Never empty.
    pub settings: Vec<Setting>,
}

/// The capability holds only while a channel that switches the fixture stands in some of its
/// settings.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Condition {
    /// Counts the switching channels of the mode from 0, not all of its channels.
    pub switch: i64,
    pub settings: IndexSet,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Setting {
    pub from: u8,
    pub to: u8,
    params: Vec<(String, Param)>,
}

#[derive(Clone, Debug, PartialEq)]
enum Param {
    Flag(bool),
    Integer(i64),
    Real(f64),
    Text(String),
    Color(WheelColor),
    Unreadable,
}

/// The color of a wheel position.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum WheelColor {
    Rgb([u8; 3]),
    /// A filter without a color in the file.
    Named(String),
    /// No position, but something the wheel does by itself, like `Random`.
    Program(String),
    /// Two colors side by side, or a kind Lumeton does not know.
    Other,
}

/// `NSIndexSet`: ranges of numbers that lie apart, in rising order.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct IndexSet(Vec<Range<u64>>);

/// Counts what is read from the file.
struct Entries(usize);

impl Entries {
    fn count(&mut self, more: usize) -> Result<(), LightkeyFileError> {
        self.0 += more;
        if self.0 > MAX_ENTRIES {
            return Err(LightkeyFileError::TooLarge);
        }
        Ok(())
    }
}

impl From<PropertyListError> for LightkeyFileError {
    fn from(error: PropertyListError) -> Self {
        match error {
            PropertyListError::NoPropertyList => Self::NoProfile("it holds no property list"),
            PropertyListError::BrokenTables => Self::Damaged("its table of objects is broken"),
        }
    }
}

impl From<Unreadable> for LightkeyFileError {
    fn from(_: Unreadable) -> Self {
        Self::Damaged("its fixture has a broken value")
    }
}

impl Device {
    pub(super) fn read(file: &[u8]) -> Result<Self, LightkeyFileError> {
        let no_profile = LightkeyFileError::NoProfile("it holds no fixture");
        let Some(profile) = opened(file)?.record("fixtureProfile")? else {
            return Err(no_profile);
        };
        if profile.class()? != "LXFixtureProfile" {
            return Err(no_profile);
        }
        let mut entries = Entries(0);
        let mut modes = Vec::new();
        let mut names = HashSet::new();
        for mode in profile.items("personalities")? {
            if modes.len() == MAX_MODES {
                return Err(LightkeyFileError::TooLarge);
            }
            modes.push(Mode::read(mode, &mut names, &mut entries)?);
        }
        let travel = |name| {
            let degrees = profile.real(name).ok().flatten();
            degrees.filter(|degrees| degrees.is_finite() && *degrees > 0.0)
        };
        Ok(Self {
            name: own_text(profile, "name")?.unwrap_or_default(),
            manufacturer: own_text(profile, "manufacturer")?.unwrap_or_default(),
            pan_deg: travel("panRange"),
            tilt_deg: travel("tiltRange"),
            beams: BeamLayout::read(profile, &modes),
            modes,
        })
    }
}

impl Mode {
    fn read(
        mode: Written<Record<'_>>,
        names: &mut HashSet<String>,
        entries: &mut Entries,
    ) -> Result<Self, LightkeyFileError> {
        let footprint = mode.and_then(|mode| mode.integer("footprint")?.ok_or(Unreadable));
        let name = mode.and_then(|mode| own_text(mode, "customName"));
        let name = name.ok().flatten().unwrap_or_else(|| match footprint {
            Ok(count) => format!("{count}ch"),
            Err(Unreadable) => "Mode".to_owned(),
        });
        let mut capabilities = Vec::new();
        let items = mode.and_then(|mode| mode.items("capabilities"));
        for item in items.into_iter().flatten() {
            entries.count(1)?;
            capabilities.push(Capability::read(item, entries)?);
        }
        Ok(Self {
            name: free_name(name, names),
            footprint,
            capabilities,
        })
    }
}

/// `name`, or `name (2)` where another mode has it. The user chooses a mode by its name, and the file
/// is read again by it.
fn free_name(name: String, taken: &mut HashSet<String>) -> String {
    let mut free = name.clone();
    let mut number = 2;
    while !taken.insert(free.clone()) {
        free = format!("{name} ({number})");
        number += 1;
    }
    free
}

/// A text that says something.
fn own_text(record: Record<'_>, name: &str) -> Written<Option<String>> {
    let text = record.text(name)?;
    let text = text.map(|text| text.trim().to_owned());
    Ok(text.filter(|text| !text.is_empty()))
}

impl Capability {
    fn read(
        capability: Written<Record<'_>>,
        entries: &mut Entries,
    ) -> Result<Self, LightkeyFileError> {
        let class = capability.and_then(Record::class).ok();
        let kind = class.map(|class| {
            let bare = class.strip_prefix("LX").unwrap_or(&class);
            bare.strip_suffix("Capability").unwrap_or(bare).to_owned()
        });
        let mut settings = Vec::new();
        let items = capability.and_then(|capability| capability.items("settings"));
        for item in items.into_iter().flatten() {
            let setting = item.and_then(Setting::read);
            entries.count(1 + setting.as_ref().map_or(0, |setting| setting.params.len()))?;
            settings.push(setting);
        }
        let settings = settings.into_iter().collect::<Written<_>>();
        let content = capability.and_then(|capability| Content::read(capability, settings?));
        let beams = content
            .as_ref()
            .ok()
            .and_then(|content| content.beams.as_ref());
        entries.count(beams.map_or(0, |beams| beams.0.len()))?;
        Ok(Self {
            kind: kind.filter(|kind| !kind.is_empty()),
            channel: capability
                .and_then(|capability| capability.integer("channel")?.ok_or(Unreadable)),
            content,
        })
    }
}

impl Content {
    /// Without settings nothing says what it does. A broken list of them reads as empty.
    fn read(capability: Record<'_>, settings: Vec<Setting>) -> Written<Self> {
        if settings.is_empty() {
            return Err(Unreadable);
        }
        let gobo_wheel = capability.integer("goboWheelIndex")?;
        let condition = capability.record("condition")?;
        Ok(Self {
            name: own_text(capability, "customName")?,
            beams: IndexSet::read(capability, "beamIndexes")?,
            wheel: gobo_wheel.or(capability.integer("prismWheelIndex")?),
            condition: condition.map(Condition::read).transpose()?,
            settings,
        })
    }
}

impl Condition {
    fn read(condition: Record<'_>) -> Written<Self> {
        Ok(Self {
            switch: condition.integer("modeChannel")?.ok_or(Unreadable)?,
            settings: IndexSet::read(condition, "settingIndexes")?.ok_or(Unreadable)?,
        })
    }
}

impl IndexSet {
    fn read(record: Record<'_>, name: &str) -> Written<Option<Self>> {
        let Some(set) = record.record(name)? else {
            return Ok(None);
        };
        let number = |name| {
            let number = set.integer(name)?.ok_or(Unreadable)?;
            u64::try_from(number).map_err(|_| Unreadable)
        };
        let numbers = match number("NSRangeCount")? {
            0 => Vec::new(),
            1 => vec![number("NSLocation")?, number("NSLength")?],
            _ => numbers_in(set.data("NSRangeData")?.ok_or(Unreadable)?)?,
        };
        let (ranges, rest) = numbers.as_chunks();
        let ranges = ranges.iter().map(|[first, length]| {
            let end = first.checked_add(*length)?;
            Some(*first..end)
        });
        let ranges: Vec<_> = ranges.collect::<Option<_>>().ok_or(Unreadable)?;
        let lie_apart = ranges.is_sorted_by(|one, next| one.end <= next.start);
        (rest.is_empty() && lie_apart)
            .then_some(Some(Self(ranges)))
            .ok_or(Unreadable)
    }

    pub(super) fn holds(&self, number: usize) -> bool {
        self.0.iter().any(|range| range.contains(&(number as u64)))
    }

    /// One above the greatest number. `None` if it is too great to count.
    pub(super) fn end(&self) -> Option<usize> {
        let end = self.0.last().map_or(0, |range| range.end);
        usize::try_from(end).ok()
    }

    /// `None` if one is `limit` or above.
    pub(super) fn numbers_below(&self, limit: usize) -> Option<BTreeSet<usize>> {
        self.end().filter(|end| *end <= limit)?;
        let numbers = self.0.iter().cloned().flatten();
        numbers.map(|number| usize::try_from(number).ok()).collect()
    }
}

/// First number and length of each range in turn, 7 bit in a byte, the lowest first. The highest bit
/// of a byte says that the number goes on.
fn numbers_in(bytes: &[u8]) -> Written<Vec<u64>> {
    if bytes.len() > MAX_RANGE_BYTES {
        return Err(Unreadable);
    }
    let mut numbers = Vec::new();
    let (mut number, mut shift) = (0, 0);
    for byte in bytes {
        let part = u64::from(byte & 0x7f);
        let shifted = part.checked_shl(shift).ok_or(Unreadable)?;
        if shifted >> shift != part {
            return Err(Unreadable);
        }
        number |= shifted;
        shift += 7;
        if byte & 0x80 == 0 {
            numbers.push(number);
            (number, shift) = (0, 0);
        }
    }
    if shift > 0 {
        return Err(Unreadable);
    }
    Ok(numbers)
}

impl Setting {
    fn read(setting: Record<'_>) -> Written<Self> {
        let range = setting.record("$0")?.ok_or(Unreadable)?;
        // The file writes bytes with a sign: -1 is 255.
        let end = |name| {
            let value = range.integer(name)?.ok_or(Unreadable)?;
            let byte = i8::try_from(value).map(i8::cast_unsigned);
            byte.or_else(|_| u8::try_from(value))
                .map_err(|_| Unreadable)
        };
        let (from, to) = (end("$0")?, end("$1")?);
        if from > to {
            return Err(Unreadable);
        }
        let params = setting.entries("params")?.into_iter();
        let params = params.map(|(name, value)| {
            let value = value.and_then(|object| Param::read(setting, object));
            (name, value.unwrap_or(Param::Unreadable))
        });
        Ok(Self {
            from,
            to,
            params: params.collect(),
        })
    }

    fn param(&self, name: &str) -> Option<&Param> {
        let mut params = self.params.iter();
        params
            .find(|(named, _)| named == name)
            .map(|(_, param)| param)
    }

    /// One of the numbers by which Lightkey tells kinds apart. A file leaves out some of them where
    /// they are 0.
    pub(super) fn code(&self, name: &str) -> Written<i64> {
        match self.param(name) {
            None => Ok(0),
            Some(Param::Integer(value)) => Ok(*value),
            Some(_) => Err(Unreadable),
        }
    }

    pub(super) fn real(&self, name: &str) -> Written<Option<f64>> {
        match self.param(name) {
            None => Ok(None),
            Some(Param::Integer(value)) => Ok(Some(*value as f64)),
            Some(Param::Real(value)) if value.is_finite() => Ok(Some(*value)),
            Some(_) => Err(Unreadable),
        }
    }

    pub(super) fn flag(&self, name: &str) -> Written<bool> {
        match self.param(name) {
            None => Ok(false),
            Some(Param::Flag(value)) => Ok(*value),
            Some(_) => Err(Unreadable),
        }
    }

    /// Whether the channel rests here. Only some kinds of capabilities say so.
    pub(super) fn is_default(&self) -> bool {
        self.flag("default") == Ok(true)
    }

    /// `None` for a text that says nothing.
    pub(super) fn text(&self, name: &str) -> Written<Option<&str>> {
        match self.param(name) {
            None => Ok(None),
            Some(Param::Text(text)) => Ok(Some(text.trim()).filter(|text| !text.is_empty())),
            Some(_) => Err(Unreadable),
        }
    }

    pub(super) fn color(&self) -> Written<Option<&WheelColor>> {
        match self.param("color") {
            None => Ok(None),
            Some(Param::Color(color)) => Ok(Some(color)),
            Some(_) => Err(Unreadable),
        }
    }
}

impl Param {
    /// `beside` is any record of the same archive.
    fn read<'a>(beside: Record<'a>, object: Object<'a>) -> Written<Self> {
        Ok(match object {
            Object::Flag(value) => Self::Flag(value),
            Object::Integer(value) => Self::Integer(value),
            Object::Real(value) => Self::Real(value),
            object => match beside.text_in(object.clone()) {
                Ok(text) => Self::Text(text),
                Err(Unreadable) => Self::Color(WheelColor::read(beside.record_in(object)?)?),
            },
        })
    }
}

impl WheelColor {
    fn read(color: Record<'_>) -> Written<Self> {
        let name = || own_text(color, "name");
        Ok(match color.class()?.as_str() {
            "LXRGBColor" => {
                let bytes = color.data("Cmps")?.ok_or(Unreadable)?;
                Self::Rgb(bytes.try_into().map_err(|_| Unreadable)?)
            }
            "LXCorrectionColor" => match color.integer("type")? {
                Some(0) => Self::Named("CTO".to_owned()),
                Some(1) => Self::Named("CTB".to_owned()),
                _ => Self::Other,
            },
            "LXBuiltInColor" => name()?.map_or(Self::Other, Self::Named),
            "LXSpecialColor" => name()?.map_or(Self::Other, Self::Program),
            _ => Self::Other,
        })
    }
}
