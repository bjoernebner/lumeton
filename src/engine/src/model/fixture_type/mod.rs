//! A fixture type: one kind of fixture in one DMX mode. `part` is the tree of its parts,
//! `capability` what it can do, `warning` what does not fit together, `edit` the changes with
//! consequences, `source` the file it came from, `file` a type in a file of its own.

use crate::dmx::{MixerColor, UNIVERSE_SIZE};
use crate::model::NewId;
use imbl::Vector;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet, VecDeque};
use strum::VariantArray;
use ts_rs::TS;
use uuid::Uuid;

mod capability;
mod edit;
mod error;
mod file;
mod part;
mod source;
mod warning;

pub(crate) use capability::{
    AxisTravel, Capability, CapabilityBody, CapabilityColor, ChannelRange, Channels, DmxRange,
    HeldBy, LevelPlay, MotionAxis, Setting, UsedSpan,
};
pub(crate) use edit::FixtureTypeEdit;
pub(crate) use error::FixtureTypeError;
pub(crate) use file::FixtureTypeFile;
pub(crate) use part::{AxisLengths, FixturePart, PartPose, find_part};
use part::{
    check_parts, collect_poses, for_each_part, for_each_part_mut, remove_part_from, siblings_of_mut,
};
pub(crate) use source::{FixtureSource, SourceFormat};
pub(crate) use warning::{FixtureTypeWarning, TypeProblem};

/// What the UI offers for a fixture type.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub(crate) struct FixtureTypeRules {
    pub mixer_colors: Vec<MixerColor>,
    pub max_channels: usize,
}

impl FixtureTypeRules {
    pub(crate) fn allowed() -> Self {
        Self {
            mixer_colors: MixerColor::VARIANTS.to_vec(),
            max_channels: FixtureType::MAX_CHANNELS,
        }
    }
}

/// A kind of fixture in one DMX mode: its channels, its parts (e.g. the cells of an LED bar) and
/// its capabilities. Another mode of the same device is another type.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(try_from = "StoredFixtureType", rename_all = "camelCase")]
pub struct FixtureType {
    pub id: Uuid,
    pub manufacturer: String,
    pub name: String,
    /// `None` for a type built in Lumeton.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub source: Option<FixtureSource>,
    #[ts(as = "Vec<FixturePart>")]
    pub parts: Vector<FixturePart>,
    /// What each channel sends while nothing plays it. The length is the number of DMX addresses
    /// the fixture takes.
    pub defaults: Vec<u8>,
    #[ts(as = "Vec<Capability>")]
    pub capabilities: Vector<Capability>,
}

/// The stored form, before it is checked.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct StoredFixtureType {
    id: Uuid,
    manufacturer: String,
    name: String,
    #[serde(default)]
    source: Option<FixtureSource>,
    parts: Vector<FixturePart>,
    defaults: Vec<u8>,
    capabilities: Vector<Capability>,
}

impl TryFrom<StoredFixtureType> for FixtureType {
    type Error = FixtureTypeError;

    fn try_from(stored: StoredFixtureType) -> Result<Self, FixtureTypeError> {
        let fixture_type = Self {
            id: stored.id,
            manufacturer: stored.manufacturer,
            name: stored.name,
            source: stored.source,
            parts: stored.parts,
            defaults: stored.defaults,
            capabilities: stored.capabilities,
        };
        fixture_type.check()?;
        Ok(fixture_type)
    }
}

impl FixtureType {
    /// A fixture never reaches beyond its universe.
    pub(crate) const MAX_CHANNELS: usize = UNIVERSE_SIZE;

    /// How deep parts may nest. The JSON reader stops at 128 levels, each part takes two, and the
    /// rest is for the show around them.
    pub(crate) const MAX_PART_DEPTH: usize = 50;

    pub(crate) fn channel_count(&self) -> usize {
        self.defaults.len()
    }

    pub(crate) fn capability(&self, id: Uuid) -> Option<&Capability> {
        self.capabilities.iter().find(|item| item.id == id)
    }

    pub(crate) fn capability_ids(&self) -> Vec<Uuid> {
        self.capabilities.iter().map(|item| item.id).collect()
    }

    /// What the address sends at rest. A channel the type lacks counts as 0.
    pub(crate) fn default_of(&self, ch: Channels) -> u32 {
        ch.channels().fold(0, |value, channel| {
            let byte = usize::from(channel)
                .checked_sub(1)
                .and_then(|index| self.defaults.get(index));
            (value << 8) | u32::from(byte.copied().unwrap_or(0))
        })
    }

    /// Each virtual dimmer with the color it dims, in order: the first of a part dims the first
    /// color there, the second the second. It dims a mixer or a color wheel with a dark setting.
    /// Mixers come first, because they dim smoothly.
    pub(crate) fn virtual_dimmers(&self) -> Vec<(Uuid, Option<Uuid>)> {
        let is_mixer = |body: &CapabilityBody| matches!(body, CapabilityBody::ColorMixer { .. });
        let is_dark_wheel = |body: &CapabilityBody| {
            matches!(body, CapabilityBody::ColorWheel { .. }) && body.has_dark_setting()
        };
        let of_kind = |picks: fn(&CapabilityBody) -> bool| {
            let capabilities = self.capabilities.iter();
            capabilities.filter(move |capability| picks(&capability.body))
        };
        // The colors of each part that have no dimmer yet.
        let mut colors: HashMap<Option<Uuid>, VecDeque<Uuid>> = HashMap::new();
        for color in of_kind(is_mixer).chain(of_kind(is_dark_wheel)) {
            colors.entry(color.part_id).or_default().push_back(color.id);
        }
        of_kind(|body| matches!(body, CapabilityBody::VirtualDimmer {}))
            .map(|dimmer| {
                let of_part = colors.get_mut(&dimmer.part_id);
                (dimmer.id, of_part.and_then(VecDeque::pop_front))
            })
            .collect()
    }

    /// The color a virtual dimmer dims.
    #[cfg(test)]
    pub(crate) fn dimmed_color(&self, virtual_dimmer_id: Uuid) -> Option<&Capability> {
        let (_, color_id) = self
            .virtual_dimmers()
            .into_iter()
            .find(|(dimmer_id, _)| *dimmer_id == virtual_dimmer_id)?;
        self.capability(color_id?)
    }

    /// At any depth.
    pub(crate) fn part(&self, id: Uuid) -> Option<&FixturePart> {
        find_part(&self.parts, id)
    }

    /// Where every part sits at rest, by its id; `None` is the type itself.
    pub(crate) fn part_poses(&self) -> HashMap<Option<Uuid>, PartPose> {
        let mut poses = HashMap::from([(None, PartPose::CENTER)]);
        collect_poses(&self.parts, PartPose::CENTER, &mut poses);
        poses
    }

    /// Where each capability sits at rest: the pose of its part.
    pub(crate) fn capability_poses(&self) -> HashMap<Uuid, PartPose> {
        let poses = self.part_poses();
        self.capabilities
            .iter()
            .filter_map(|capability| Some((capability.id, *poses.get(&capability.part_id)?)))
            .collect()
    }

    /// The type as `id`, with new ids for its parts and capabilities.
    pub(crate) fn with_fresh_ids(self, id: Uuid, new_id: NewId) -> Self {
        self.copy_with_fresh_ids(id, new_id).0
    }

    /// Whether both describe the same fixture, whatever their names and ids.
    #[cfg(test)]
    pub(crate) fn same_definition(&self, other: &FixtureType) -> bool {
        self.definition() == other.definition()
    }

    /// The type without its name and with ids counted up.
    #[cfg(test)]
    fn definition(&self) -> FixtureType {
        let mut counter = 0u128;
        let mut next_id = || {
            counter += 1;
            Uuid::from_u128(counter)
        };
        FixtureType {
            name: String::new(),
            ..self.clone().with_fresh_ids(Uuid::nil(), &mut next_id)
        }
    }

    /// The type as `id` with fresh ids, and the new id for each old one, so references from outside
    /// can follow.
    pub(crate) fn copy_with_fresh_ids(
        mut self,
        id: Uuid,
        new_id: NewId,
    ) -> (Self, HashMap<Uuid, Uuid>) {
        let mut ids = HashMap::new();
        ids.insert(self.id, id);
        self.id = id;
        for_each_part_mut(&mut self.parts, &mut |part| {
            let id = new_id();
            ids.insert(part.id, id);
            part.id = id;
        });
        rekey_capabilities(self.capabilities.iter_mut(), &mut ids, new_id);
        (self, ids)
    }

    /// Finds what makes a type unreadable. Contradictions that arise while editing, such as two
    /// capabilities on one channel, are no errors: [`FixtureType::warnings`] names them, and the
    /// capability does not play until they are solved.
    pub(crate) fn check(&self) -> Result<(), FixtureTypeError> {
        let mut part_ids = HashSet::new();
        check_parts(&self.parts, 1, &mut part_ids)?;
        if self.defaults.len() > Self::MAX_CHANNELS {
            return Err(FixtureTypeError::TooManyChannels {
                channels: self.defaults.len(),
            });
        }
        let mut capability_ids = HashSet::new();
        for capability in &self.capabilities {
            let capability_id = capability.id;
            if !capability_ids.insert(capability_id) {
                return Err(FixtureTypeError::CapabilityIdTaken(capability_id));
            }
            if let Some(part_id) = capability.part_id
                && !part_ids.contains(&part_id)
            {
                return Err(FixtureTypeError::CapabilityPartNotFound {
                    capability_id,
                    part_id,
                });
            }
            self.check_body(capability)?;
            for ch in capability.body.addresses() {
                if !ch.is_address() {
                    return Err(FixtureTypeError::NoAddress(capability_id));
                }
            }
            for range in capability.body.ranges() {
                let full = range.ch.full();
                if range.span().1 > full {
                    return Err(FixtureTypeError::ValueBeyondResolution {
                        capability_id,
                        full,
                    });
                }
            }
            let full = capability.body.ch().map_or(0, Channels::full);
            for setting in capability.body.settings() {
                if setting.name.trim().is_empty() {
                    return Err(FixtureTypeError::SettingNameEmpty(capability_id));
                }
                if setting.dmx_from.max(setting.dmx_to) > full {
                    return Err(FixtureTypeError::ValueBeyondResolution {
                        capability_id,
                        full,
                    });
                }
            }
        }
        Ok(())
    }

    fn check_body(&self, capability: &Capability) -> Result<(), FixtureTypeError> {
        let capability_id = capability.id;
        match &capability.body {
            CapabilityBody::Custom { name, .. } if name.trim().is_empty() => {
                return Err(FixtureTypeError::CustomWithoutName(capability_id));
            }
            CapabilityBody::ColorMixer { ranges, .. } if ranges.is_empty() => {
                return Err(FixtureTypeError::MixerWithoutColor(capability_id));
            }
            CapabilityBody::ColorWheel { settings, .. } => {
                let has_both = |setting: &Setting| setting.dark && setting.color.is_some();
                if let Some(setting) = settings.iter().find(|setting| has_both(setting)) {
                    return Err(FixtureTypeError::DarkSettingWithColor {
                        capability_id,
                        setting: setting.name.clone(),
                    });
                }
            }
            CapabilityBody::Motion { pan, tilt } => {
                if pan.is_none() && tilt.is_none() {
                    return Err(FixtureTypeError::MotionWithoutAxis(capability_id));
                }
                for axis in [pan, tilt].into_iter().flatten() {
                    if axis.from_deg.is_some() != axis.to_deg.is_some() {
                        return Err(FixtureTypeError::TravelEndAlone(capability_id));
                    }
                    if axis.travel().is_some_and(|travel| !travel.is_travel()) {
                        return Err(FixtureTypeError::AxisTravel(capability_id));
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }
}

/// Gives every capability a new id and updates its part. `ids` holds the new ids of the parts and
/// collects those of the capabilities.
pub(super) fn rekey_capabilities<'a>(
    capabilities: impl Iterator<Item = &'a mut Capability>,
    ids: &mut HashMap<Uuid, Uuid>,
    new_id: NewId,
) {
    for capability in capabilities {
        let id = new_id();
        ids.insert(capability.id, id);
        capability.id = id;
        capability.part_id = capability
            .part_id
            .map(|part_id| ids.get(&part_id).copied().unwrap_or(part_id));
    }
}

#[cfg(test)]
pub(crate) mod test_types {
    use super::*;
    use crate::dmx::ColorSpace;

    /// The id of the Dim that the helpers give the type or a part.
    pub(crate) fn dim_of(place: Uuid) -> Uuid {
        Uuid::from_u128(place.as_u128() | (0xA1 << 96))
    }

    /// The id of the Color that the helpers give the type or a part.
    pub(crate) fn color_of(place: Uuid) -> Uuid {
        Uuid::from_u128(place.as_u128() | (0xA2 << 96))
    }

    pub(crate) fn blank_type(id: Uuid, name: &str) -> FixtureType {
        FixtureType {
            id,
            manufacturer: "Generic".into(),
            name: name.into(),
            source: None,
            parts: Vector::new(),
            defaults: Vec::new(),
            capabilities: Vector::new(),
        }
    }

    /// Adds a channel that rests on 0.
    pub(crate) fn add_channel(fixture_type: &mut FixtureType) -> Channels {
        fixture_type.defaults.push(0);
        Channels::of_8_bit(fixture_type.defaults.len() as u16)
    }

    /// The whole range of an 8 bit address.
    pub(crate) fn whole(ch: Channels) -> ChannelRange {
        ChannelRange::new(ch, 0, 255)
    }

    /// Adds a Custom capability, which a Generic group can hold, on a channel of its own.
    pub(crate) fn add_custom(
        fixture_type: &mut FixtureType,
        capability_id: Uuid,
        name: &str,
    ) -> Channels {
        let ch = add_channel(fixture_type);
        let body = CapabilityBody::Custom {
            name: name.to_owned(),
            range: whole(ch),
            settings: Vec::new(),
        };
        let capability = Capability::new(capability_id, body);
        fixture_type.capabilities.push_back(capability);
        ch
    }

    /// Adds a dimmer channel. It replaces the virtual dimmer of the place, if there is one.
    pub(crate) fn add_dimmer_in(fixture_type: &mut FixtureType, part_id: Option<Uuid>) -> Channels {
        let id = dim_of(part_id.unwrap_or(fixture_type.id));
        let ch = add_channel(fixture_type);
        let body = CapabilityBody::Dim(LevelPlay {
            range: whole(ch),
            settings: Vec::new(),
        });
        fixture_type
            .capabilities
            .retain(|capability| capability.id != id);
        let dim = Capability::new(id, body).in_part(part_id);
        fixture_type.capabilities.push_front(dim);
        ch
    }

    pub(crate) fn add_dimmer(fixture_type: &mut FixtureType) -> Channels {
        add_dimmer_in(fixture_type, None)
    }

    /// Adds a color mixer, one channel per color, with a virtual dimmer unless the place has a Dim.
    pub(crate) fn add_mixer_in(
        fixture_type: &mut FixtureType,
        part_id: Option<Uuid>,
        mixer_colors: &[MixerColor],
    ) {
        let place = part_id.unwrap_or(fixture_type.id);
        let ranges = mixer_colors
            .iter()
            .map(|mixer_color| (*mixer_color, whole(add_channel(fixture_type))))
            .collect();
        let body = CapabilityBody::ColorMixer {
            color_space: ColorSpace::Rgb,
            ranges,
        };
        let color = Capability::new(color_of(place), body);
        fixture_type.capabilities.push_back(color.in_part(part_id));
        if fixture_type.capability(dim_of(place)).is_none() {
            let dim = Capability::new(dim_of(place), CapabilityBody::VirtualDimmer {});
            fixture_type.capabilities.push_back(dim.in_part(part_id));
        }
    }

    pub(crate) fn add_mixer(fixture_type: &mut FixtureType, mixer_colors: &[MixerColor]) {
        add_mixer_in(fixture_type, None, mixer_colors);
    }

    /// One dimmer channel.
    pub(crate) fn dimmer_type(id: Uuid, name: &str) -> FixtureType {
        let mut fixture_type = blank_type(id, name);
        add_dimmer(&mut fixture_type);
        fixture_type
    }

    /// Red, green and blue with a virtual dimmer.
    pub(crate) fn rgb_type(id: Uuid, name: &str) -> FixtureType {
        let mut fixture_type = blank_type(id, name);
        add_mixer(
            &mut fixture_type,
            &[MixerColor::Red, MixerColor::Green, MixerColor::Blue],
        );
        fixture_type
    }
}

#[cfg(test)]
mod tests {
    use super::test_types::*;
    use super::*;
    use crate::dmx::ColorSpace;
    use crate::model::rotation::AxisDegrees;
    use crate::persistence::from_json;
    use crate::value::{Color, Percent};
    use serde_json::{Value, json};
    use std::collections::BTreeMap;

    pub(super) const TYPE: Uuid = Uuid::from_u128(1);

    pub(super) fn id(number: u128) -> Uuid {
        Uuid::from_u128(number)
    }

    fn range(coarse: u16, dmx_from: u32, dmx_to: u32) -> Value {
        json!({ "ch": { "coarse": coarse }, "dmxFrom": dmx_from, "dmxTo": dmx_to })
    }

    /// A Custom capability with the id `0x200 + number`.
    fn custom(number: u128, range: Value) -> Value {
        json!({
            "id": id(0x200 + number), "name": "Macro", "kind": "custom", "range": range,
        })
    }

    /// Reads a type from JSON.
    fn typed(channels: usize, capabilities: Value) -> Result<FixtureType, String> {
        from_json::<FixtureType>(json!({
            "id": TYPE, "manufacturer": "Generic", "name": "Lamp", "parts": [],
            "defaults": vec![0; channels], "capabilities": capabilities,
        }))
        .map_err(|error| error.to_string())
    }

    pub(super) fn check_of(fixture_type: &FixtureType) -> Result<(), FixtureTypeError> {
        fixture_type.check()
    }

    #[test]
    fn a_type_has_a_rest_value_per_channel_and_at_most_a_universe_of_them() {
        let mut lamp = dimmer_type(TYPE, "Lamp");
        assert_eq!(lamp.channel_count(), 1);
        lamp.defaults = vec![0, 128, 255];
        assert_eq!(check_of(&lamp), Ok(()));
        assert_eq!(lamp.channel_count(), 3);
        lamp.defaults = vec![0; 513];
        assert_eq!(
            check_of(&lamp),
            Err(FixtureTypeError::TooManyChannels { channels: 513 })
        );
        let beyond_a_byte = from_json::<FixtureType>(json!({
            "id": TYPE, "manufacturer": "Generic", "name": "Lamp", "parts": [],
            "defaults": [256], "capabilities": [],
        }));
        assert!(beyond_a_byte.is_err());
    }

    fn setting(name: &str, dmx_from: u32, dmx_to: u32) -> Value {
        json!({ "name": name, "dmxFrom": dmx_from, "dmxTo": dmx_to })
    }

    #[test]
    fn settings_lie_on_the_address_of_their_capability_and_have_names() {
        let wheel = |range_to: u32, settings: Value| {
            let gobo = json!({
                "id": id(0x201), "kind": "gobo", "range": range(1, 0, range_to),
                "settings": settings,
            });
            typed(2, json!([gobo]))
        };
        let read = wheel(19, json!([setting("Open", 0, 9), setting("Stars", 10, 19)])).unwrap();
        let gobo = &read.capabilities[0].body;
        assert_eq!(
            gobo.played_range(),
            Some(ChannelRange::new(Channels::of_8_bit(1), 0, 19))
        );
        assert_eq!(gobo.ch(), Some(Channels::of_8_bit(1)));
        // One value sends itself, a range its middle.
        assert_eq!(Setting::new("50 Hz", 180, 180).sent(), 180);
        assert_eq!(gobo.settings()[1].sent(), 14);
        // A setting may lie outside the range of its capability.
        let outside = json!([setting("Shake", 200, 255), setting("Open", 0, 9)]);
        assert!(wheel(19, outside).is_ok());
        assert!(wheel(19, json!([])).is_ok());
        let unnamed = wheel(19, json!([setting(" ", 0, 9)])).unwrap_err();
        assert!(unnamed.contains("has an empty name"), "{unnamed}");
        let beyond = wheel(19, json!([setting("Open", 250, 256)])).unwrap_err();
        assert!(beyond.contains("beyond the 255"), "{beyond}");
        let mut elsewhere = setting("Index", 0, 255);
        elsewhere["ch"] = json!({ "coarse": 2 });
        let error = wheel(19, json!([elsewhere])).unwrap_err();
        assert!(error.contains("unknown field"), "{error}");
        let on_off = json!({
            "id": id(0x201), "kind": "onOff", "ch": { "coarse": 2 },
            "settings": [setting("Off", 0, 7), setting("On", 8, 255)],
        });
        let read = typed(2, json!([on_off])).unwrap();
        assert_eq!(read.capabilities[0].body.ch(), Some(Channels::of_8_bit(2)));
        assert_eq!(read.capabilities[0].body.channels(), [2]);
    }

    #[test]
    fn a_setting_of_a_color_wheel_is_dark_or_has_a_color() {
        let mut fixture_type = blank_type(TYPE, "Lamp");
        add_wheel_in(&mut fixture_type, None, id(0x201), off().dark());
        assert_eq!(check_of(&fixture_type), Ok(()));
        if let CapabilityBody::ColorWheel { settings, .. } = &mut fixture_type.capabilities[0].body
        {
            settings[1].dark = true;
        }
        assert_eq!(
            check_of(&fixture_type),
            Err(FixtureTypeError::DarkSettingWithColor {
                capability_id: id(0x201),
                setting: "Red".into(),
            })
        );
    }

    #[test]
    fn a_capability_names_a_part_of_its_type() {
        let mut placed = custom(1, range(1, 0, 255));
        placed["partId"] = json!(id(77));
        let error = typed(2, json!([placed])).unwrap_err();
        assert!(error.contains("which was not found"), "{error}");
    }

    #[test]
    fn only_a_custom_capability_has_a_name() {
        let zoom = json!({ "id": id(0x201), "kind": "zoom", "range": range(1, 0, 255) });
        let mut named = zoom.clone();
        named["name"] = json!("Beam Angle");
        let error = typed(1, json!([named])).unwrap_err();
        assert!(error.contains("unknown field"), "{error}");
        let mut blank = custom(1, range(1, 0, 255));
        blank["name"] = json!(" ");
        let error = typed(1, json!([blank])).unwrap_err();
        assert!(error.contains("needs a name"), "{error}");
        let mut nameless = custom(1, range(1, 0, 255));
        nameless.as_object_mut().unwrap().remove("name");
        assert!(typed(1, json!([nameless])).is_err());
        let mut unknown = zoom;
        unknown["attribute"] = json!("Zoom");
        let error = typed(1, json!([unknown])).unwrap_err();
        assert!(error.contains("unknown field"), "{error}");
        let mut dimmer = json!({ "id": id(0x201), "kind": "virtualDimmer" });
        assert!(typed(1, json!([dimmer.clone()])).is_ok());
        dimmer["colorId"] = json!(id(0x202));
        let error = typed(1, json!([dimmer])).unwrap_err();
        assert!(error.contains("unknown field"), "{error}");
    }

    fn motion_type(pan_ends: Option<(f64, f64)>, tilt: bool) -> Result<FixtureType, String> {
        let mut pan = json!({ "range": range(1, 0, 255) });
        if let Some((from, to)) = pan_ends {
            pan["fromDeg"] = json!(from);
            pan["toDeg"] = json!(to);
        }
        let mut motion = json!({ "id": id(0x201), "kind": "motion", "pan": pan });
        if tilt {
            motion["tilt"] = json!({ "range": range(2, 0, 255), "fromDeg": -90, "toDeg": 90 });
        }
        typed(2, json!([motion]))
    }

    #[test]
    fn a_motion_may_have_a_single_axis_and_an_axis_no_travel_yet() {
        assert!(motion_type(Some((-270.0, 270.0)), true).is_ok());
        assert!(motion_type(Some((-270.0, 270.0)), false).is_ok());
        assert!(motion_type(None, true).is_ok());
        assert!(motion_type(Some((270.0, -270.0)), true).is_ok());
        assert!(motion_type(Some((0.0, 1.0)), true).is_ok(), "one degree");
        for (from, to) in [(10.0, 540.0), (-0.25, 0.25)] {
            let error = motion_type(Some((from, to)), true).unwrap_err();
            assert!(error.contains("travel"), "{error}");
        }
        let none = json!({ "id": id(0x201), "kind": "motion" });
        let error = typed(1, json!([none])).unwrap_err();
        assert!(error.contains("needs a pan or a tilt"), "{error}");
    }

    #[test]
    fn a_part_needs_a_finite_offset_and_rotation() {
        let mut fixture_type = dimmer_type(TYPE, "Lamp");
        fixture_type
            .parts
            .push_back(part(id(5), 0.0, Vector::new()));
        assert_eq!(check_of(&fixture_type), Ok(()));
        fixture_type.parts[0].offset.x = f64::NAN;
        assert_eq!(
            check_of(&fixture_type),
            Err(FixtureTypeError::PartOffset(id(5)))
        );
        fixture_type.parts[0].offset.x = 0.0;
        fixture_type.parts[0].rotation.z = f64::INFINITY;
        assert_eq!(
            check_of(&fixture_type),
            Err(FixtureTypeError::PartRotation(id(5)))
        );
    }

    /// Half a meter to the right of its parent, turned by `z_deg` about Z.
    fn part(id: Uuid, z_deg: f64, parts: Vector<FixturePart>) -> FixturePart {
        FixturePart {
            id,
            name: "Part".into(),
            offset: AxisLengths::new(0.5, 0.0, 0.0),
            rotation: AxisDegrees::new(0.0, 0.0, z_deg),
            parts,
        }
    }

    /// A bar with a carrier, turned a quarter about Z, that holds a cell with a mixer.
    pub(super) fn bar_with_cell() -> (FixtureType, Uuid, Uuid) {
        let (carrier, cell) = (id(5), id(6));
        let mut bar = blank_type(TYPE, "Bar");
        let nested = Vector::unit(part(cell, 0.0, Vector::new()));
        bar.parts.push_back(part(carrier, 90.0, nested));
        add_mixer_in(&mut bar, Some(cell), &[MixerColor::Red]);
        (bar, carrier, cell)
    }

    #[test]
    fn a_capability_sits_where_the_offsets_and_rotations_of_its_parts_put_it() {
        let (mut bar, _, cell) = bar_with_cell();
        add_dimmer(&mut bar);
        let poses = bar.capability_poses();
        let rounded = |offset: AxisLengths| {
            let round = |value: f64| (value * 1e9).round() / 1e9;
            (round(offset.x), round(offset.y), round(offset.z))
        };
        // The quarter turn of the carrier puts the cell upstage.
        assert_eq!(rounded(poses[&color_of(cell)].offset), (0.5, 0.5, 0.0));
        assert_eq!(rounded(poses[&dim_of(TYPE)].offset), (0.0, 0.0, 0.0));
    }

    #[test]
    fn a_copy_under_fresh_ids_names_each_new_id_by_the_one_it_replaces_and_holds_together() {
        let (bar, _, cell) = bar_with_cell();
        let (copy, ids) = bar
            .clone()
            .copy_with_fresh_ids(Uuid::new_v4(), &mut Uuid::new_v4);
        assert_eq!(check_of(&copy), Ok(()));
        assert_eq!(ids[&bar.id], copy.id);
        let color = &copy.capabilities[0];
        assert_eq!(color.id, ids[&color_of(cell)]);
        assert_eq!(color.part_id, Some(ids[&cell]));
        assert_eq!(color.body.channels(), [1]);
    }

    /// A position of a color wheel, without a color.
    pub(super) fn off() -> Setting {
        Setting::new("Off", 0, 9)
    }

    /// Adds a wheel on a channel of its own, with `off` and red.
    pub(super) fn add_wheel_in(
        fixture_type: &mut FixtureType,
        part_id: Option<Uuid>,
        id: Uuid,
        off: Setting,
    ) {
        let red = Setting::new("Red", 10, 19).with_color(Color::new(Percent::ZERO, Percent::ONE));
        let body = CapabilityBody::ColorWheel {
            ch: add_channel(fixture_type),
            settings: vec![off, red],
        };
        let wheel = Capability::new(id, body).in_part(part_id);
        fixture_type.capabilities.push_back(wheel);
    }

    #[test]
    fn a_virtual_dimmer_dims_a_color_of_its_part_and_of_several_each_its_own() {
        let (mut bar, _, cell) = bar_with_cell();
        add_mixer(&mut bar, &[MixerColor::Red]);
        assert_eq!(
            bar.virtual_dimmers(),
            [
                (dim_of(cell), Some(color_of(cell))),
                (dim_of(TYPE), Some(color_of(TYPE))),
            ]
        );
        assert_eq!(bar.dimmed_color(dim_of(cell)).unwrap().id, color_of(cell));
        // A second virtual dimmer has no second color to dim, and a wheel that never goes dark is
        // none.
        add_wheel_in(&mut bar, Some(cell), id(0x72), off());
        let second = Capability::new(id(0x70), CapabilityBody::VirtualDimmer {});
        bar.capabilities.push_back(second.in_part(Some(cell)));
        assert_eq!(bar.virtual_dimmers()[2], (id(0x70), None));
        assert!(bar.dimmed_color(id(0x70)).is_none());
        add_wheel_in(&mut bar, Some(cell), id(0x73), off().dark());
        assert_eq!(bar.virtual_dimmers()[2], (id(0x70), Some(id(0x73))));
        // A second mixer comes before the wheel, wherever it stands.
        let ch = add_channel(&mut bar);
        let body = CapabilityBody::ColorMixer {
            color_space: ColorSpace::Rgb,
            ranges: BTreeMap::from([(MixerColor::Blue, whole(ch))]),
        };
        bar.capabilities
            .push_back(Capability::new(id(0x71), body).in_part(Some(cell)));
        assert_eq!(bar.virtual_dimmers()[2], (id(0x70), Some(id(0x71))));
    }

    #[test]
    fn an_address_is_coarse_then_fine_then_micro_and_counts_its_values_in_its_bytes() {
        let fine = json!({ "ch": { "coarse": 1, "fine": 2 }, "dmxFrom": 0, "dmxTo": 0xffff });
        let read = typed(2, json!([custom(1, fine)])).unwrap();
        let ch = read.capabilities[0].body.ch().unwrap();
        assert_eq!((ch.bytes(), ch.full()), (2, 0xffff));
        // Coarse first.
        let mut defaults = read;
        defaults.defaults = vec![0x80, 0x01];
        assert_eq!(defaults.default_of(ch), 0x8001);
        // The bytes need not lie next to each other.
        let apart = json!({
            "ch": { "coarse": 1, "fine": 5, "micro": 3 }, "dmxFrom": 0, "dmxTo": 0xff_ffff,
        });
        assert!(typed(5, json!([custom(1, apart)])).is_ok());
        let beyond = typed(1, json!([custom(1, range(1, 0, 256))])).unwrap_err();
        assert!(beyond.contains("beyond the 255"), "{beyond}");
        for broken in [
            json!({ "coarse": 0 }),
            json!({ "coarse": 1, "micro": 3 }),
            json!({ "coarse": 1, "fine": 0 }),
        ] {
            let range = json!({ "ch": broken, "dmxFrom": 0, "dmxTo": 255 });
            let error = typed(3, json!([custom(1, range)])).unwrap_err();
            assert!(error.contains("channels count from 1"), "{error}");
        }
    }
}
