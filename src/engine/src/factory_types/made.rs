//! Makes a type of every mode of both sources, and says which are not fit to ship.

use super::lamps::Lamp;
use super::open_list::OpenList;
use super::pictures::Pictures;
use super::same_device::device_key;
use super::sources::{Origin, SourceMode};
use super::{gives_light, problem_of};
use crate::library::file_stem;
use crate::model::{CapabilityBody, FixturePart, FixtureType, FixtureTypeFile, LevelPlay};
use crate::persistence::write_document;
use crate::type_proposal::attribute::DIMMER;
use crate::type_proposal::stretch::LEFT_OVER;
use crate::type_proposal::{ModeContent, ReadChannel, Reason, TypeHead, type_name};
use imbl::Vector;
use std::collections::{BTreeMap, HashSet};
use uuid::Uuid;

#[derive(Default)]
pub(super) struct Made {
    pub lamps: Vec<Lamp>,
    /// The text of each type by its place in the library.
    pub types: BTreeMap<String, String>,
    pub open: OpenList,
    /// The modes of QLC+ whose device the OFL has.
    pub in_both: usize,
}

/// Gives every name in a folder once, also where `band` and `Band` are the same name.
#[derive(Default)]
struct FreeNames(HashSet<String>);

impl FreeNames {
    fn free(&mut self, folder: &str, name: &str) -> String {
        let name = file_stem(name).expect("a name with letters");
        let numbered = (2..).map(|number| format!("{name} ({number})"));
        let mut names = std::iter::once(name.clone()).chain(numbered);
        let is_free = |name: &String| {
            let place = format!("{folder}/{name}").to_lowercase();
            self.0.insert(place)
        };
        names.find(is_free).expect("numbers do not end")
    }
}

/// `modes` are those of the OFL, then those of QLC+. A device the OFL gives a type for is not taken
/// from QLC+ too.
pub(super) fn made_of(modes: &[SourceMode], pictures: &mut Pictures) -> Made {
    let mut made = Made::default();
    let mut names = FreeNames::default();
    let mut in_ofl = HashSet::new();
    let mut without_types = Vec::new();
    for device in modes.chunk_by(|one, next| one.file == next.file) {
        let Some(first) = device.first() else {
            continue;
        };
        let key = device_key(&first.manufacturer, &first.device);
        if first.origin == Origin::Qlc && in_ofl.contains(&key) {
            made.in_both += device.len();
        } else if device.iter().any(|mode| mode.content.is_ok()) {
            if first.origin == Origin::Ofl {
                in_ofl.insert(key);
            }
            made.add(device, &mut names, pictures);
        } else {
            without_types.push(device);
        }
    }
    // Last, so they take no name from a lamp with types.
    for device in without_types {
        made.add(device, &mut names, pictures);
    }
    made.lamps.sort_by(|one, other| one.lamp.cmp(&other.lamp));
    made.open.sort();
    made
}

impl Made {
    /// `modes` are those of one file.
    fn add(&mut self, modes: &[SourceMode], names: &mut FreeNames, pictures: &mut Pictures) {
        let Some(first) = modes.first() else {
            return;
        };
        let manufacturer = file_stem(&first.manufacturer).expect("a name with letters");
        let device = names.free(&manufacturer, &first.device);
        let mut lamp = Lamp {
            lamp: format!("{manufacturer}/{device}"),
            file: first.file.clone(),
            sha256: first.file_hash.clone(),
            held_back: BTreeMap::new(),
            without_type: BTreeMap::new(),
        };
        for mode in modes {
            let (parts, content) = match &mode.content {
                Ok(content) => content,
                Err(reason) => {
                    lamp.without_type.insert(mode.name.clone(), reason.clone());
                    continue;
                }
            };
            let mut fixture_type = type_of(mode, parts, content);
            name_pictures(&mut fixture_type, mode.origin, pictures);
            let channel_count = fixture_type.channel_count();
            let file_name = names.free(&lamp.lamp, &type_name(&device, channel_count, &mode.name));
            let path = format!("{}/{file_name}.lumtype", lamp.lamp);
            let (_, name) = Lamp::of_path(&path).expect("the name starts with the device");
            if let Some(reason) = reason_to_hold_back(mode, content, &fixture_type) {
                lamp.held_back.insert(name.to_owned(), reason.to_owned());
            }
            self.open.add(&lamp.lamp, name, mode, &content.remarks);
            let file = FixtureTypeFile::of(fixture_type);
            let text = write_document(&file).expect("a document") + "\n";
            self.types.insert(path, text);
        }
        self.lamps.push(lamp);
    }
}

/// Its ids are the same in every run.
fn type_of(mode: &SourceMode, parts: &Vector<FixturePart>, content: &ModeContent) -> FixtureType {
    let head = TypeHead {
        manufacturer: &mode.manufacturer,
        device: &mode.device,
        mode: &mode.name,
        source: None,
    };
    let made = content.fixture_type(head, parts.clone(), Uuid::new_v4);
    let mut count = 0;
    let mut next_id = || {
        count += 1;
        Uuid::from_u128(count)
    };
    made.expect("the reader has checked it with more capabilities")
        .with_fresh_ids(Uuid::nil(), &mut next_id)
}

/// Replaces the pictures of the source by those of the library.
fn name_pictures(fixture_type: &mut FixtureType, origin: Origin, pictures: &mut Pictures) {
    for capability in &mut fixture_type.capabilities {
        if let CapabilityBody::Gobo(LevelPlay { settings, .. }) = &mut capability.body {
            for setting in settings {
                let image = setting.image.take();
                // The stage draws a pattern of its own for a name without a picture.
                setting.image = image.map(|image| {
                    let picture = pictures.name_of(origin, &image);
                    picture.unwrap_or_else(|| setting.name.clone())
                });
            }
        }
    }
}

/// Why the type does not ship before someone has cleaned it, or `None`.
fn reason_to_hold_back(
    mode: &SourceMode,
    content: &ModeContent,
    fixture_type: &FixtureType,
) -> Option<&'static str> {
    if let Some(problem) = problem_of(fixture_type) {
        return Some(problem);
    }
    if !gives_light(fixture_type) {
        return Some("it has neither Dim nor Color nor fog");
    }
    let has = |reason| content.remarks.iter().any(|remark| remark.reason == reason);
    if has(Reason::SeveralMixers) {
        return Some("a part has several colors, and the file does not say which belong together");
    }
    if has(Reason::RestsClosed) {
        return Some("a shutter rests closed");
    }
    let may_be_dark = mode.channels.iter().any(|said| {
        let mut channels = content.channels.iter();
        let channel = channels.find(|channel| channel.ch.coarse == said.address);
        LIGHT_GROUPS.contains(&said.group.as_str()) && channel.is_some_and(rests_unread)
    });
    may_be_dark.then_some("nothing says whether a dimmer or shutter lets light through at rest")
}

/// The groups of QLC+ whose channels can keep a light off.
const LIGHT_GROUPS: [&str; 2] = ["Intensity", "Shutter"];

/// Whether nothing says what the channel does at rest, and no Dim plays it.
fn rests_unread(channel: &ReadChannel) -> bool {
    let is_unread = channel.functions.iter().any(|function| {
        let (from, to) = function.dmx_span();
        function.attribute == LEFT_OVER && (from..=to).contains(&channel.default)
    });
    is_unread && channel.widest(DIMMER).is_none()
}
