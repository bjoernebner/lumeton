//! Reads one mode of a GDTF file (DIN SPEC 15800) into the parts and channels a fixture type is made
//! from.
//!
//! `archive` unpacks the file and `definition` reads its XML, as far as Lumeton needs it. `parts` and
//! `channels` read the mode from that; the rest is in `type_proposal`.
//!
//! A mistake in the file costs as little as possible: a broken value only its channel, set or
//! position, a part or an address Lumeton cannot read the mode. Every size has a limit far above real
//! files, because a file can be built to unpack to far more than it looks.

#![deny(
    clippy::indexing_slicing,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a GDTF file comes from outside: no index and no cast may trust it"
)]

mod archive;
mod channels;
mod definition;
mod parts;
mod rejection;
#[cfg(test)]
pub(crate) mod test_files;

pub(crate) use rejection::GdtfModeRejection;

use crate::model::FixturePart;
use crate::type_proposal::{FileContents, ModeContent};
use archive::Archive;
use channels::{ChannelSource, channels_of};
use definition::{Device, Mode};
use imbl::Vector;
use parts::PartTree;
use std::collections::BTreeSet;
use uuid::Uuid;
use zip::result::ZipError;

/// Why a GDTF file cannot be read at all: what is wrong, what the user can do, then the technical
/// reason in parentheses.
#[derive(Debug, thiserror::Error)]
pub enum GdtfFileError {
    #[error("it is no GDTF file, maybe a web page saved in its place. Download it again. ({0})")]
    NoArchive(ZipError),
    #[error(
        "it describes no fixture. Look for another version of the file. (it holds no description.xml)"
    )]
    NoDefinition,
    #[error("it is damaged. Download it again or look for another version. ({0})")]
    Damaged(String),
    #[error(
        "it unpacks to far more than any real GDTF file. Look for another version of the file."
    )]
    TooLarge,
    #[error(
        "it nests parts far deeper than any real fixture. Look for another version of the file."
    )]
    TooDeep,
    #[error(
        "it describes {0} fixtures, and a GDTF file describes one. Look for another version of the file."
    )]
    FixtureTypes(usize),
}

/// A parsed GDTF file from the store.
#[derive(Clone, PartialEq)]
pub(crate) struct GdtfSource {
    device: Device,
    pub contents: FileContents,
}

impl std::fmt::Debug for GdtfSource {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("GdtfSource")
            .field("device", &self.device.name)
            .field("contents", &self.contents)
            .finish()
    }
}

impl GdtfSource {
    /// Without its pictures.
    pub(crate) fn read(file: &[u8]) -> Result<Self, GdtfFileError> {
        let device = Device::read(&Archive::open(file)?.definition()?)?;
        Ok(Self {
            device,
            contents: FileContents::default(),
        })
    }

    /// `file` is the one this was read from. A missing picture is a line for the Log, not an error.
    pub(crate) fn read_pictures(&mut self, file: &[u8]) -> Result<(), GdtfFileError> {
        let mut archive = Archive::open(file)?;
        let slots = self.device.wheels.iter().flat_map(|wheel| &wheel.slots);
        let pictures: BTreeSet<&String> = slots.filter_map(|slot| slot.picture.as_ref()).collect();
        for name in pictures {
            match archive.wheel_picture(name) {
                Ok(image) => {
                    self.contents.images.insert(name.clone(), image);
                }
                Err(reason) => self.contents.log_lines.push(format!(
                    "{}: the picture \"{name}\" of a wheel slot is not shown: {reason}",
                    self.device.name
                )),
            }
        }
        Ok(())
    }

    pub(crate) fn manufacturer(&self) -> &str {
        &self.device.manufacturer
    }

    pub(crate) fn device(&self) -> &str {
        &self.device.name
    }

    /// In the order of the file.
    pub(crate) fn mode_names(&self) -> impl Iterator<Item = &str> {
        self.device.modes.iter().map(|mode| mode.name.as_str())
    }

    /// `None` when the file has no mode of this name. `notes` gets what the mode comes without.
    pub(crate) fn mode(
        &self,
        name: &str,
        new_id: fn() -> Uuid,
        notes: &mut Vec<String>,
    ) -> Option<Result<(Vector<FixturePart>, ModeContent), GdtfModeRejection>> {
        let mode = self.device.modes.iter().find(|mode| mode.name == name)?;
        Some(mode_content(&self.device, mode, new_id, notes))
    }
}

/// GDTF writes an empty name for a thing without one.
fn own_name(name: &str) -> Option<&str> {
    (!name.trim().is_empty()).then_some(name)
}

/// The parts below the root geometry of the mode, and what is proposed from its channels.
fn mode_content(
    device: &Device,
    mode: &Mode,
    new_id: fn() -> Uuid,
    notes: &mut Vec<String>,
) -> Result<(Vector<FixturePart>, ModeContent), GdtfModeRejection> {
    let root = own_name(&mode.geometry).ok_or(GdtfModeRejection::ModeWithoutGeometry)?;
    let tree = PartTree::of_mode(device, root, new_id)?;
    let channels = channels_of(&ChannelSource::of(device, mode, new_id), &tree, notes)?;
    let footprint = channels.iter().flat_map(|channel| &channel.offsets).max();
    let footprint = usize::from(footprint.copied().unwrap_or(0));
    let content = ModeContent::of(&tree.parts, channels, footprint, new_id)?;
    Ok((tree.parts, content))
}

/// Tests of the reader with small GDTF files. `tests/gdtf_import.rs` checks whole imports.
#[cfg(test)]
mod tests {
    use super::test_files::{NO_MOVE, channel, description, mode, plain, simple};
    use super::*;
    use crate::model::FixturePart;
    use crate::type_proposal::stretch::LEFT_OVER;
    use crate::type_proposal::{ReadChannel, ReadFunction, Reason};
    use imbl::Vector;

    struct Reading {
        parts: Vector<FixturePart>,
        channels: Vec<ReadChannel>,
    }

    impl Reading {
        /// At any depth.
        fn part(&self, id: Uuid) -> Option<&FixturePart> {
            fn find(parts: &Vector<FixturePart>, id: Uuid) -> Option<&FixturePart> {
                parts.iter().find_map(|part| {
                    if part.id == id {
                        Some(part)
                    } else {
                        find(&part.parts, id)
                    }
                })
            }
            find(&self.parts, id)
        }
    }

    /// The modes, and what each came without as a line for the Log.
    fn import(description: &str) -> (Vec<Reading>, Vec<String>) {
        let device = Device::read(description).unwrap();
        let mut log_lines = Vec::new();
        let read = device.modes.iter().map(|mode| {
            let mut notes = Vec::new();
            let read = mode_content(&device, mode, Uuid::new_v4, &mut notes);
            log_lines.append(&mut notes);
            let (parts, content) = read.unwrap();
            Reading {
                parts,
                channels: content.channels,
            }
        });
        (read.collect(), log_lines)
    }

    /// The only mode, which must give no Log line.
    fn imported(description: &str) -> Reading {
        let (mut read, log_lines) = import(description);
        assert_eq!(log_lines, Vec::<String>::new());
        assert_eq!(read.len(), 1);
        read.remove(0)
    }

    fn found<'a>(read: &'a Reading, name: &str) -> (&'a ReadChannel, &'a ReadFunction) {
        read.channels
            .iter()
            .flat_map(|channel| channel.functions.iter().map(move |item| (channel, item)))
            .find(|(_, item)| item.shown_name() == name)
            .unwrap()
    }

    #[test]
    fn channels_of_a_shared_geometry_come_once_per_reference_moved_by_its_offset() {
        let geometries = format!(
            r#"<Geometry Name="Base" Position="{NO_MOVE}">
                 <GeometryReference Name="Cell 1" Geometry="Cell" Position="{NO_MOVE}"><Break DMXBreak="1" DMXOffset="2"/></GeometryReference>
                 <GeometryReference Name="Cell 2" Geometry="Cell" Position="{NO_MOVE}"><Break DMXBreak="1" DMXOffset="4"/></GeometryReference>
               </Geometry>
               <Geometry Name="Cell" Position="{NO_MOVE}"><Beam Name="Lens" Position="{NO_MOVE}"/></Geometry>"#
        );
        let channels = [
            simple("Base", 1, "Dimmer"),
            simple("Cell", 1, "ColorAdd_R"),
            simple("Lens", 2, "ColorAdd_G"),
        ]
        .concat();
        let read = imported(&description(
            "1.2",
            "",
            &geometries,
            &mode("5ch", "Base", &channels),
        ));
        let placed: Vec<_> = read
            .channels
            .iter()
            .map(|channel| {
                let part = channel.part_id.and_then(|id| read.part(id));
                (
                    channel.offsets.clone(),
                    channel.functions[0].attribute.as_str(),
                    part.map(|part| part.name.as_str()),
                )
            })
            .collect();
        assert_eq!(
            placed,
            [
                (vec![1], "Dimmer", None),
                (vec![2], "ColorAdd_R", Some("Cell 1")),
                (vec![3], "ColorAdd_G", Some("Lens")),
                (vec![4], "ColorAdd_R", Some("Cell 2")),
                (vec![5], "ColorAdd_G", Some("Lens")),
            ]
        );
        // Each reference has its own copy of the shared parts and channels.
        assert_eq!(read.parts[0].parts[0].name, "Lens");
        assert_eq!(read.parts[1].parts[0].name, "Lens");
        assert_ne!(
            read.channels[1].functions[0].id,
            read.channels[3].functions[0].id
        );
    }

    #[test]
    fn every_function_is_read_as_the_file_says() {
        let functions = r#"<ChannelFunction Name="Beam Angle" Attribute="Zoom" DMXFrom="0/1" PhysicalFrom="41.7" PhysicalTo="9"/>
            <ChannelFunction Name="Bubbles" Attribute="BubbleMachine1" DMXFrom="128/1" PhysicalFrom="0" PhysicalTo="1"/>
            <ChannelFunction Attribute="Zoom" DMXFrom="200/1" PhysicalFrom="0" PhysicalTo="100"/>
            <ChannelFunction Name="Wide" Attribute="ZOOM" DMXFrom="240/1" PhysicalFrom="0" PhysicalTo="100"/>"#;
        let read = imported(&plain(&mode(
            "2ch",
            "Base",
            &channel("Base", "1,2", "Zoom", functions),
        )));
        let (channel, zoom) = found(&read, "Beam Angle");
        assert_eq!(channel.offsets, [1, 2]);
        assert_eq!(zoom.attribute, "Zoom");
        assert_eq!(zoom.dmx_from, 0);
        // The ends stay as in the file, even in reverse.
        assert_eq!(zoom.physical, Some((41.7, 9.0)));
        // An unknown attribute stays as it is. The start counts in 16 bit, and 0 to 1 means the
        // file names no physical values.
        let (_, bubbles) = found(&read, "Bubbles");
        assert_eq!(bubbles.attribute, "BubbleMachine1");
        assert_eq!(bubbles.dmx_from, 0x8080);
        assert_eq!(bubbles.physical, None);
        // A function without a name is called by its attribute.
        let last = &channel.functions[2];
        assert_eq!((last.name.as_deref(), last.dmx_from), (None, 0xc8c8));
        assert_eq!(last.shown_name(), "Zoom");
        // A known attribute gets the spelling of the standard.
        let (_, wide) = found(&read, "Wide");
        assert_eq!(wide.attribute, "Zoom");
    }

    /// Own name, attribute, DMX start and physical ends.
    type Range<'a> = (Option<&'a str>, &'a str, u32, Option<(f64, f64)>);

    fn ranges(read: &Reading) -> Vec<Range<'_>> {
        read.channels[0]
            .functions
            .iter()
            .map(|item| {
                (
                    item.name.as_deref(),
                    item.attribute.as_str(),
                    item.dmx_from,
                    item.physical,
                )
            })
            .collect()
    }

    fn one_channel(offset: &str, attribute: &str, functions: &str) -> (Reading, Vec<String>) {
        let (mut read, log_lines) = import(&plain(&mode(
            "1ch",
            "Base",
            &channel("Base", offset, attribute, functions),
        )));
        (read.remove(0), log_lines)
    }

    /// Name, DMX values and physical ends.
    type Set<'a> = (Option<&'a str>, u32, u32, (f64, f64));

    fn sets(function: &ReadFunction) -> Vec<Set<'_>> {
        function
            .sets
            .iter()
            .map(|set| {
                (
                    set.name.as_deref(),
                    set.dmx_from,
                    set.dmx_to,
                    (set.physical_from, set.physical_to),
                )
            })
            .collect()
    }

    #[test]
    fn a_function_of_the_file_is_one_function_with_its_channel_sets_as_its_sets() {
        let functions = r#"<ChannelFunction Name="Macro" Attribute="Effects1" DMXFrom="0/1">
              <ChannelSet Name="Off" DMXFrom="0/1" PhysicalFrom="0" PhysicalTo="0"/>
              <ChannelSet Name="" DMXFrom="8/1"/>
              <ChannelSet DMXFrom="12/1"/>
              <ChannelSet Name="Chase 1" DMXFrom="16/1"/>
              <ChannelSet Name="Chase 2" DMXFrom="17/1"/>
              <ChannelSet DMXFrom="100/1"/>
            </ChannelFunction>
            <ChannelFunction Name="Reset" Attribute="FixtureGlobalReset" DMXFrom="250/1">
              <ChannelSet Name="Reset" DMXFrom="250/1"/>
            </ChannelFunction>
            <ChannelFunction Name="Spare" Attribute="Dummy" DMXFrom="252/1"/>"#;
        let (read, log_lines) = one_channel("1", "Effects1", functions);
        assert_eq!(log_lines, Vec::<String>::new());
        assert_eq!(
            ranges(&read),
            [
                (Some("Macro"), "Effects1", 0, None),
                (Some("Reset"), "FixtureGlobalReset", 250, None),
                (Some("Spare"), "Dummy", 252, None),
            ]
        );
        let channel = &read.channels[0];
        // A set reaches to the next one, and unnamed neighbours are one. The physical ends are
        // those of the set, or its share of the function's.
        assert_eq!(
            sets(&channel.functions[0]),
            [
                (Some("Off"), 0, 7, (0.0, 0.0)),
                (None, 8, 15, (8.0 / 249.0, 15.0 / 249.0)),
                (Some("Chase 1"), 16, 16, (16.0 / 249.0, 16.0 / 249.0)),
                (Some("Chase 2"), 17, 99, (17.0 / 249.0, 99.0 / 249.0)),
                (None, 100, 249, (100.0 / 249.0, 1.0)),
            ]
        );
        assert_eq!(
            sets(&channel.functions[1]),
            [(Some("Reset"), 250, 251, (0.0, 1.0))]
        );
        assert_eq!(sets(&channel.functions[2]), []);
    }

    #[test]
    fn a_name_that_only_repeats_the_attribute_is_no_name_of_its_own() {
        let named = |name: &str, attribute: &str| {
            let function = format!(
                r#"<ChannelFunction Name="{name}" Attribute="{attribute}" DMXFrom="0/1"/>"#
            );
            let (read, _) = one_channel("1", attribute, &function);
            let function = &read.channels[0].functions[0];
            (
                function.own_name().map(str::to_owned),
                function.shown_name(),
            )
        };
        let repeats = |shown: &str| (None, shown.to_owned());
        assert_eq!(named("ColorAdd_R 1", "ColorAdd_R"), repeats("Red"));
        assert_eq!(named("Dimmer 1", "Dimmer"), repeats("Dimmer"));
        assert_eq!(
            named("StrobeDuration 1", "StrobeDuration"),
            repeats("Strobe Duration")
        );
        assert_eq!(
            named("Strobe Duration", "StrobeDuration"),
            repeats("Strobe Duration")
        );
        assert_eq!(named("Color1", "Color1"), repeats("Color Wheel"));
        assert_eq!(
            named("Red Zone 1", "ColorAdd_R"),
            (Some("Red Zone 1".to_owned()), "Red Zone 1".to_owned())
        );
    }

    #[test]
    fn a_channel_set_beyond_its_channel_is_left_out_with_a_line() {
        let functions = r#"<ChannelFunction Name="Prism" Attribute="Prism1" DMXFrom="0/1">
              <ChannelSet Name="Open" DMXFrom="0/1"/>
              <ChannelSet Name="" DMXFrom="256/1"/>
            </ChannelFunction>"#;
        let (read, log_lines) = one_channel("1", "Prism1", functions);
        assert_eq!(ranges(&read), [(Some("Prism"), "Prism1", 0, None)]);
        assert_eq!(log_lines.len(), 1);
        assert!(log_lines[0].contains("\"256/1\""), "{log_lines:?}");
    }

    /// "Control" on address 1, and on address 2 two functions that depend on its value.
    fn mode_with_master(default: u8, second_from: u8) -> String {
        let control = format!(
            r#"<ChannelFunction Name="Control" Attribute="Control1" DMXFrom="0/1" Default="{default}/1"/>"#
        );
        let dependent = format!(
            r#"<ChannelFunction Name="Red" Attribute="ColorAdd_R" DMXFrom="0/1" ModeMaster="Base_Control1" ModeFrom="0/1" ModeTo="9/1"/>
               <ChannelFunction Name="Speed" Attribute="Effects1Rate" DMXFrom="0/1" ModeMaster="Base_Control1" ModeFrom="{second_from}/1" ModeTo="255/1"/>"#
        );
        let channels = [
            channel("Base", "1", "Control1", &control),
            channel("Base", "2", "ColorAdd_R", &dependent),
        ]
        .concat();
        plain(&mode("2ch", "Base", &channels))
    }

    #[test]
    fn of_functions_that_depend_on_another_channel_the_one_at_its_default_counts() {
        let names = |read: &Reading| -> Vec<String> {
            read.channels[1]
                .functions
                .iter()
                .map(|item| item.shown_name())
                .collect()
        };
        assert_eq!(names(&imported(&mode_with_master(0, 10))), ["Red"]);
        assert_eq!(names(&imported(&mode_with_master(200, 10))), ["Speed"]);
        // Where none holds, the channel still has its name.
        let neither = imported(&mode_with_master(15, 20));
        assert_eq!(unread_names(&neither.channels[1]), ["Red"]);
    }

    /// Of the functions that only say the file has something there.
    fn unread_names(channel: &ReadChannel) -> Vec<String> {
        let functions = channel.functions.iter();
        let unread = functions.filter(|function| function.attribute == LEFT_OVER);
        unread.map(ReadFunction::shown_name).collect()
    }

    #[test]
    fn a_mistake_at_one_channel_leaves_only_that_channel_unread() {
        let zoom = |from: &str, more: &str| {
            format!(
                r#"<ChannelFunction Name="Zoom" Attribute="Zoom" DMXFrom="{from}" Default="7/1" {more}>"#
            )
        };
        let sets = |sets: &str| format!("{}{sets}</ChannelFunction>", zoom("0/1", ""));
        let whole = sets("");
        let on_base = |functions: &str| channel("Base", "1", "Zoom", functions);
        let set = |from: u16| format!(r#"<ChannelSet Name="Set" DMXFrom="{from}/2"/>"#);
        let many_sets: String = (0..20_000).map(set).collect();
        let cases = [
            (on_base(&whole.repeat(2)), Reason::SharedStart, 7),
            (
                on_base(&sets(&[set(512), set(256)].concat())),
                Reason::SetOutOfPlace,
                7,
            ),
            (
                on_base(&format!("{}</ChannelFunction>", zoom("ten", ""))),
                Reason::BrokenValue,
                7,
            ),
            (
                on_base(&format!(
                    "{}</ChannelFunction>",
                    zoom("0/1", r#"PhysicalFrom="-nan(ind)""#)
                )),
                Reason::BrokenValue,
                7,
            ),
            (
                on_base(&format!(
                    "{}</ChannelFunction>",
                    zoom("0/1", r#"ModeMaster="Base_Nothing""#)
                )),
                Reason::BrokenValue,
                7,
            ),
            // Without its initial function the default is not known.
            (
                on_base(&whole).replace(
                    "Highlight",
                    r#"InitialFunction="Base_Zoom.Zoom.Nothing" Highlight"#,
                ),
                Reason::BrokenValue,
                0,
            ),
            (
                channel("Nowhere", "1", "Zoom", &whole),
                Reason::ForeignPart,
                7,
            ),
            (on_base(&sets(&many_sets)), Reason::TooLarge, 7),
        ];
        for (broken, reason, default) in cases {
            let channels = [broken, simple("Base", 2, "Dimmer")].concat();
            let read = imported(&plain(&mode("2ch", "Base", &channels)));
            let [broken, dimmer] = &read.channels[..] else {
                panic!("{:?}", read.channels);
            };
            assert_eq!((broken.ch.coarse, broken.default), (1, default));
            assert_eq!(broken.problem, Some(reason));
            assert_eq!(broken.functions.len(), 1);
            assert_eq!(unread_names(broken), ["Zoom"]);
            assert_eq!((dimmer.ch.coarse, dimmer.problem), (2, None));
            assert_eq!(dimmer.functions[0].attribute, "Dimmer");
        }
    }

    #[test]
    fn a_channel_of_a_part_the_mode_does_not_have_takes_no_address_from_another() {
        let channels = [simple("Nowhere", 1, "Zoom"), simple("Base", 1, "Dimmer")].concat();
        let (read, log_lines) = import(&plain(&mode("1ch", "Base", &channels)));
        assert_eq!(ranges(&read[0]), [(Some("Dimmer"), "Dimmer", 0, None)]);
        assert_eq!(read[0].channels.len(), 1);
        assert_eq!(
            log_lines,
            [
                "channel \"Zoom\" on \"Nowhere\": left out, because it sits on a part this mode does not have"
            ]
        );
    }

    #[test]
    fn logical_channels_share_a_channel_as_the_norm_says() {
        let split = r#"<DMXChannel DMXBreak="1" Offset="1" Geometry="Base" Highlight="None">
              <LogicalChannel Attribute="Dimmer">
                <ChannelFunction Name="Dimmer" Attribute="Dimmer" DMXFrom="0/1"/>
                <ChannelFunction Name="No dimmer" Attribute="NoFeature" DMXFrom="140/1"/>
              </LogicalChannel>
              <LogicalChannel Attribute="Shutter1">
                <ChannelFunction Name="No strobe" Attribute="NoFeature" DMXFrom="0/1"/>
                <ChannelFunction Name="Strobe" Attribute="Shutter1Strobe" DMXFrom="140/1"/>
                <ChannelFunction Name="Reserved" Attribute="NoFeature" DMXFrom="250/1"/>
              </LogicalChannel>
            </DMXChannel>"#;
        let read = imported(&plain(&mode("1ch", "Base", split)));
        let ranges: Vec<_> = read.channels[0]
            .functions
            .iter()
            .map(|item| (item.shown_name(), item.dmx_span()))
            .collect();
        // Each value belongs to the function that is not NoFeature.
        assert_eq!(
            ranges,
            [
                ("Dimmer".to_owned(), (0, 139)),
                ("Strobe".to_owned(), (140, 249)),
            ]
        );
    }

    #[test]
    fn of_two_functions_that_claim_the_same_values_the_first_stays_with_a_line() {
        let clash = r#"<DMXChannel DMXBreak="1" Offset="1" Geometry="Base" Highlight="None">
              <LogicalChannel Attribute="Prism1">
                <ChannelFunction Name="Prism" Attribute="Prism1" DMXFrom="0/1"/>
              </LogicalChannel>
              <LogicalChannel Attribute="Prism1PosRotate">
                <ChannelFunction Name="Stand" Attribute="Prism1PosRotate" DMXFrom="0/1"/>
                <ChannelFunction Name="Rotate" Attribute="Prism1PosRotate" DMXFrom="128/1"/>
              </LogicalChannel>
            </DMXChannel>"#;
        let (read, log_lines) = import(&plain(&mode("1ch", "Base", clash)));
        assert_eq!(
            log_lines,
            [
                "channel \"Prism1\" on \"Base\": left out \"Stand\", \"Rotate\", whose DMX values belong to a function before it"
            ]
        );
        let names: Vec<_> = read[0].channels[0]
            .functions
            .iter()
            .map(|function| function.name.as_deref())
            .collect();
        assert_eq!(names, [Some("Prism")]);
    }
}
