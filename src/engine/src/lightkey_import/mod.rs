//! Reads one mode of a fixture profile of Lightkey (`.lightkeyfxt`) into the parts and channels a
//! fixture type is made from.
//!
//! `plist` reads the file format of macOS, `archive` follows its links and `definition` holds the
//! profile, as far as Lumeton needs it. `beams` makes the parts, `channels` finds the addresses and
//! `functions` the functions; the rest is in `type_proposal`.
//!
//! A mistake in the file costs as little as possible: a broken value only its channel, parts or
//! addresses Lumeton cannot read the mode. Every number that takes memory has a limit far above real
//! files.

#![deny(
    clippy::indexing_slicing,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a Lightkey file comes from outside: no index and no cast may trust it"
)]

mod archive;
mod beams;
mod channels;
mod definition;
mod functions;
mod plist;
#[cfg(test)]
pub(crate) mod test_files;

use crate::model::{FixturePart, FixtureType};
use crate::type_proposal::{ContentRejection, ModeContent, Reason, Remark};
use beams::BeamParts;
use channels::placed_channels;
use definition::{Device, Mode};
use functions::ChannelReader;
use imbl::Vector;
use uuid::Uuid;

/// Why a Lightkey file cannot be read at all: what is wrong, what the user can do, then the
/// technical reason in parentheses.
#[derive(Debug, PartialEq, thiserror::Error)]
pub enum LightkeyFileError {
    #[error(
        "it is no fixture profile of Lightkey, maybe a web page saved in its place. Download it again. ({0})"
    )]
    NoProfile(&'static str),
    #[error("it is damaged. Download it again or look for another version. ({0})")]
    Damaged(&'static str),
    #[error(
        "it unpacks to far more than any real Lightkey file. Look for another version of the file."
    )]
    TooLarge,
}

/// Why Lumeton cannot show a mode, as a [`ModeRejection`](crate::source_file::ModeRejection).
#[derive(Clone, Debug, PartialEq, thiserror::Error)]
pub enum LightkeyModeRejection {
    #[error("it does not say how many channels it has")]
    NoFootprint,
    #[error("it says nothing about its channels")]
    NoChannel,
    #[error(
        "it needs more than the {} channels of a universe (it has {footprint})",
        FixtureType::MAX_CHANNELS
    )]
    TooManyChannels { footprint: usize },
    #[error("it does not say on which channel one of its functions lies")]
    UnknownChannel,
    #[error("one of its functions lies outside its channels (channel {channel} of {footprint})")]
    ChannelOutside { channel: i64, footprint: usize },
    #[error(
        "two of its parts share only some of their beams, and Lumeton reads parts that lie apart or inside each other ({first} and {second})"
    )]
    PartsCross { first: String, second: String },
    #[error(transparent)]
    Content(#[from] ContentRejection),
}

/// A parsed Lightkey file.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct LightkeyDefinition(Device);

type PartsAndContent = (Vector<FixturePart>, ModeContent);

impl LightkeyDefinition {
    pub(crate) fn read(file: &[u8]) -> Result<Self, LightkeyFileError> {
        Ok(Self(Device::read(file)?))
    }

    pub(crate) fn manufacturer(&self) -> &str {
        &self.0.manufacturer
    }

    pub(crate) fn device(&self) -> &str {
        &self.0.name
    }

    /// In the order of the file, each once.
    pub(crate) fn mode_names(&self) -> impl Iterator<Item = &str> {
        self.0.modes.iter().map(|mode| mode.name.as_str())
    }

    /// `None` when the file has no mode of this name.
    pub(crate) fn mode(
        &self,
        name: &str,
        new_id: fn() -> Uuid,
    ) -> Option<Result<PartsAndContent, LightkeyModeRejection>> {
        let mode = self.0.modes.iter().find(|mode| mode.name == name)?;
        Some(mode_content(&self.0, mode, new_id))
    }
}

fn mode_content(
    device: &Device,
    mode: &Mode,
    new_id: fn() -> Uuid,
) -> Result<PartsAndContent, LightkeyModeRejection> {
    let (placed, footprint) = placed_channels(mode, &device.beams)?;
    let used = placed
        .iter()
        .filter_map(|channel| channel.at_rest.as_ref().ok()?.beams.as_ref());
    let BeamParts { parts, part_of } = BeamParts::of(&device.beams, used.collect(), new_id)?;
    let reader = ChannelReader::of(device, &placed, new_id);
    let mut channels = Vec::new();
    let mut overlaps = Vec::new();
    for channel in &placed {
        let beams = channel
            .at_rest
            .as_ref()
            .ok()
            .and_then(|at_rest| at_rest.beams.as_ref());
        let part_id = beams.and_then(|beams| part_of.get(beams).copied());
        let (read, has_overlap) = reader.read(channel, part_id);
        channels.push(read);
        if has_overlap {
            overlaps.push(Remark {
                reason: Reason::SharedValues,
                channel: channel.ch.coarse,
            });
        }
    }
    let mut content = ModeContent::of(&parts, channels, footprint, new_id)?;
    content.remarks.append(&mut overlaps);
    content.remarks.sort_unstable();
    Ok((parts, content))
}

#[cfg(test)]
mod tests {
    use super::test_files::{
        Integer, Link, Nothing, Object, Real, Value, capability, device, file, light, mode,
        numbers, setting, single, strip, text, whole,
    };
    use super::*;
    use crate::model::{Capability, CapabilityBody, CapabilityColor};
    use crate::type_proposal::{TypeHead, stretch::LEFT_OVER};
    use crate::value::{Color, Percent};

    fn read(layout: Value, modes: Vec<Value>) -> LightkeyDefinition {
        LightkeyDefinition::read(&device(layout, modes)).unwrap()
    }

    fn mode_of(
        definition: &LightkeyDefinition,
        name: &str,
    ) -> Result<PartsAndContent, LightkeyModeRejection> {
        definition.mode(name, Uuid::new_v4).unwrap()
    }

    /// The only mode, whatever it is called.
    fn only_mode(
        layout: Value,
        footprint: i64,
        capabilities: Vec<Value>,
    ) -> Result<PartsAndContent, LightkeyModeRejection> {
        let definition = read(layout, vec![mode(footprint, capabilities)]);
        mode_of(&definition, &format!("{footprint}ch"))
    }

    fn content(footprint: i64, capabilities: Vec<Value>) -> ModeContent {
        only_mode(single(), footprint, capabilities).unwrap().1
    }

    /// What an import creates.
    fn created(content: &ModeContent) -> Vec<&Capability> {
        let created = content.proposed.iter().filter(|one| one.by_default);
        created.map(|one| &one.capability).collect()
    }

    /// Its kind with its values from 0 % to 100 %.
    fn played(content: &ModeContent) -> Vec<(&'static str, Vec<(u32, u32)>)> {
        let played = created(content).into_iter().map(|capability| {
            let ranges = capability.body.ranges();
            let ranges = ranges.iter().map(|range| (range.dmx_from, range.dmx_to));
            (capability.body.kind_name(), ranges.collect())
        });
        played.collect()
    }

    fn numbered(params: &[(&'static str, i64)]) -> Vec<(&'static str, Value)> {
        params
            .iter()
            .map(|(name, value)| (*name, Integer(*value)))
            .collect()
    }

    fn color_wheel(channel: i64) -> Value {
        let position = |from, to, color: Value| {
            setting(from, to, vec![("mode", Integer(0)), ("color", color)])
        };
        let rgb = |bytes: [u8; 3]| Object("LXRGBColor", vec![("Cmps", Value::Data(bytes.into()))]);
        let correction = |kind| Object("LXCorrectionColor", vec![("type", Integer(kind))]);
        let random = Object("LXSpecialColor", vec![("name", text("Random"))]);
        let split = Object(
            "LXSplitColor",
            vec![
                ("leftColor", rgb([255, 0, 0])),
                ("rightColor", rgb([0, 0, 255])),
            ],
        );
        let settings = vec![
            position(0, 9, rgb([255, 0, 0])),
            position(10, 19, split),
            position(20, 29, correction(0)),
            setting(30, 39, numbered(&[("mode", 1), ("direction", 1)])),
            position(40, 49, random),
        ];
        capability("LXColorWheelCapability", channel, settings)
    }

    #[test]
    fn a_moving_head_plays_what_its_file_says_and_rests_with_open_light() {
        let shutter = vec![
            setting(0, 0, numbered(&[("mode", 0)])),
            setting(10, 19, numbered(&[("mode", 1)])),
            setting(20, 129, numbered(&[("mode", 2), ("transformation", 1)])),
            setting(130, 255, numbered(&[("mode", 5)])),
        ];
        let turning = vec![
            setting(0, 99, numbered(&[("mode", 5), ("transformation", 1)])),
            setting(100, 109, numbered(&[("mode", 0)])),
            setting(110, 255, numbered(&[("mode", 5), ("direction", 1)])),
        ];
        let content = content(
            9,
            vec![
                whole("LXIntensityCapability", 6),
                // Alone on its channel this means all of it.
                capability("LXPanCapability", 1, vec![setting(0, 0, Vec::new())]),
                whole("LXTiltFineCapability", 4),
                whole("LXTiltCapability", 3),
                whole("LXPanFineCapability", 2),
                capability("LXShutterStrobeCapability", 5, shutter),
                color_wheel(7),
                capability("LXGoboRotationCapability", 8, turning),
            ],
        );
        assert_eq!(
            played(&content),
            [
                ("Motion", vec![(0, 65535), (0, 65535)]),
                ("Dim", vec![(0, 255)]),
                ("Color Wheel", vec![]),
                ("Strobe", vec![(129, 20)]),
                // Counterclockwise at 0 %, clockwise at 100 %.
                ("Gobo Rotation", vec![(255, 0)]),
            ]
        );
        // The mode has a ninth channel nobody described.
        assert_eq!(content.defaults, [128, 0, 128, 0, 14, 0, 0, 0, 0]);
        let CapabilityBody::Motion { pan, tilt } = &created(&content)[0].body else {
            panic!("a motion first");
        };
        // A travel of 0 degrees means the file does not know it.
        assert_eq!(pan.unwrap().from_deg, Some(-270.0));
        assert_eq!(tilt.unwrap().from_deg, None);

        let positions = created(&content)[2].body.settings();
        let positions: Vec<_> = positions
            .iter()
            .map(|at| (at.name.as_str(), at.color.map(CapabilityColor::color)))
            .collect();
        let red = Color::new(Percent::ZERO, Percent::ONE);
        assert_eq!(
            positions,
            [("Color 1", Some(red)), ("Color 2", None), ("CTO", None)]
        );
        let offered = content.proposed.iter().filter(|one| !one.by_default);
        let offered: Vec<&str> = offered.map(|one| one.capability.shown_name()).collect();
        assert_eq!(offered, ["Pulse Strobe", "Counterclockwise", "Random"]);
    }

    #[test]
    fn the_only_white_is_plain_and_cyan_magenta_and_yellow_alone_are_filters() {
        let mixed = |colors: &[&str]| {
            let channels = (1..).zip(colors);
            let lights = channels.map(|(channel, color)| light(channel, color));
            let content = content(colors.len() as i64, lights.collect());
            let made = created(&content)
                .into_iter()
                .find_map(|one| match &one.body {
                    CapabilityBody::ColorMixer {
                        color_space,
                        ranges,
                    } => {
                        let colors = ranges.keys().map(|color| format!("{color:?}"));
                        Some((format!("{color_space:?}"), colors.collect::<Vec<_>>()))
                    }
                    _ => None,
                });
            let (space, colors) = made.unwrap();
            format!("{space} {}", colors.join(" "))
        };
        assert_eq!(mixed(&["Red", "CoolWhite"]), "Rgb Red White");
        assert_eq!(
            mixed(&["Red", "WarmWhite", "CoolWhite"]),
            "Rgb Red WarmWhite ColdWhite"
        );
        assert_eq!(
            mixed(&["Cyan", "Magenta", "Yellow"]),
            "Cmy Cyan Magenta Yellow"
        );
    }

    #[test]
    fn channels_of_the_same_beams_are_one_part_and_all_beams_the_fixture_itself() {
        let gaps = Object(
            "NSMutableIndexSet",
            vec![
                ("NSRangeCount", Integer(2)),
                ("NSRangeData", Value::Data(vec![1, 1, 3, 1])),
            ],
        );
        let capabilities = || {
            vec![
                whole("LXIntensityCapability", 1).of_beams(0, 5),
                light(2, "Red").of_beams(0, 1),
                light(3, "Green").of_beams(0, 1),
                light(4, "Red").of_beams(1, 4),
                light(5, "Green").with("beamIndexes", gaps.clone()),
            ]
        };
        let shown = |layout| {
            let (parts, content) = only_mode(layout, 5, capabilities()).unwrap();
            let place = |part: &FixturePart| {
                let FixturePart { name, offset, .. } = part;
                format!("{name} at {} {}", offset.x, offset.y)
            };
            assert_eq!(parts.len(), 2);
            assert_eq!(parts[1].parts.len(), 1);
            let (one, ring, gaps) = (&parts[0], &parts[1], &parts[1].parts[0]);
            let part_ids: Vec<_> = content.channels.iter().map(|one| one.part_id).collect();
            let expected = [
                None,
                Some(one.id),
                Some(one.id),
                Some(ring.id),
                Some(gaps.id),
            ];
            assert_eq!(part_ids, expected);
            [place(one), place(ring), place(gaps)]
        };
        let in_a_row = [
            "Beam 1 at -0.2 0",
            "Beams 2-5 at 0.05 0",
            // Its middle lies left of that of the four.
            "Beams 2, 4 at -0.05 0",
        ];
        assert_eq!(shown(strip(5)), in_a_row);
        // Beams get places in every arrangement, known or not.
        assert_eq!(shown(Object("LXRowsBeamLayout", Vec::new())), in_a_row);
        assert_eq!(shown(strip(0)), in_a_row);
        assert_eq!(shown(strip(i64::MAX)), in_a_row);
        let rings = Value::List(vec![Integer(1), Integer(4), Integer(0)]);
        let rings = Object("LXRingsBeamLayout", vec![("beamsByRing", rings)]);
        assert_eq!(
            shown(rings),
            ["Beam 1 at 0 0", "Beams 2-5 at 0 0", "Beams 2, 4 at 0 0"]
        );
        let places = ["{-1, 0}", "{0, 0}", "{1, 0}", "{0, 1}", "{1, 1}"];
        let places = places.map(|at| Object("NSValue", vec![("NS.pointval", text(at))]));
        let grid = Object(
            "LXGridBeamLayout",
            vec![("beamLocations", Value::List(places.into()))],
        );
        assert_eq!(
            shown(grid),
            [
                "Beam 1 at -0.1 -0.05",
                "Beams 2-5 at 0.05 0",
                "Beams 2, 4 at -0.05 0"
            ]
        );
    }

    #[test]
    fn only_what_holds_while_the_switch_rests_is_read() {
        let holds_in = |first| {
            let fields = vec![
                ("modeChannel", Integer(0)),
                ("settingIndexes", numbers(first, 1)),
            ];
            Object("LXCapabilityCondition", fields)
        };
        let switch = |resting: u8| {
            let settings = [0, 100].map(|from| {
                let params = vec![("default", Value::Flag(from == resting))];
                setting(from, from + 99, params)
            });
            // Not the first channel: a condition counts only the switches.
            capability("LXModeCapability", 2, settings.into())
        };
        let names = |resting: u8| {
            let content = content(
                2,
                vec![
                    light(1, "Red").with("condition", holds_in(0)),
                    whole("LXCustomCapability", 1)
                        .with("customName", text("Speed"))
                        .with("condition", holds_in(1)),
                    switch(resting),
                ],
            );
            let functions = content.channels[0].functions.iter();
            let names: Vec<String> = functions.map(|function| function.shown_name()).collect();
            (names, content.defaults[1])
        };
        assert_eq!(names(0), (vec!["Red".to_owned()], 0));
        assert_eq!(names(100), (vec!["Speed".to_owned()], 100));
    }

    #[test]
    fn of_two_functions_on_the_same_values_the_first_counts_and_the_log_says_so() {
        let turning = vec![
            setting(0, 9, numbered(&[("mode", 0)])),
            setting(10, 255, numbered(&[("mode", 5)])),
        ];
        let content = content(
            1,
            vec![
                capability("LXGoboRotationCapability", 1, turning),
                whole("LXGoboAngleCapability", 1),
            ],
        );
        let attributes = content.channels[0].functions.iter();
        let attributes: Vec<&str> = attributes.map(|one| one.attribute.as_str()).collect();
        assert_eq!(attributes, ["Gobo1Pos"]);
        assert_eq!(played(&content), [("Gobo Rotation", vec![(0, 255)])]);
        let overlap = Remark {
            reason: Reason::SharedValues,
            channel: 1,
        };
        assert_eq!(content.remarks, [overlap]);
    }

    #[test]
    fn a_gobo_has_a_pattern_unless_the_wheel_is_open_there() {
        let position =
            |from, to, gobo: &str| setting(from, to, vec![("goboIdentifier", text(gobo))]);
        let settings = vec![
            position(0, 9, "builtin.open"),
            position(10, 19, "builtin.spiral_20"),
            position(20, 29, "numeric.3"),
            position(30, 39, "special.random"),
        ];
        let content = content(1, vec![capability("LXGoboCapability", 1, settings)]);
        let gobo = created(&content)[0].body.settings().iter();
        let gobo: Vec<_> = gobo
            .map(|at| (at.name.as_str(), at.image.as_deref()))
            .collect();
        assert_eq!(
            gobo,
            [
                ("Open", None),
                ("Spiral 20", Some("Spiral 20")),
                ("Gobo 3", Some("Gobo 3"))
            ]
        );
    }

    #[test]
    fn a_mistake_at_one_channel_leaves_only_that_channel_unread() {
        let zoom = || whole("LXZoomCapability", 1);
        let with_setting = |setting| capability("LXZoomCapability", 1, vec![setting]);
        let cases = [
            (with_setting(setting(9, 3, Vec::new())), Reason::BrokenValue),
            (with_setting(Link(4000)), Reason::BrokenValue),
            (with_setting(Nothing), Reason::BrokenValue),
            (zoom().with("settings", text("all")), Reason::BrokenValue),
            (
                with_setting(setting(0, 255, vec![("transformation", text("up"))])),
                Reason::BrokenValue,
            ),
            (
                with_setting(setting(0, 255, vec![("minAngle", Real(f64::NAN))])),
                Reason::BrokenValue,
            ),
            (
                zoom().with("condition", Object("LXCapabilityCondition", Vec::new())),
                Reason::BrokenValue,
            ),
            (zoom().of_beams(0, 5), Reason::ForeignPart),
            (zoom().of_beams(0, i64::MAX), Reason::ForeignPart),
            (zoom().of_beams(i64::MAX, i64::MAX), Reason::ForeignPart),
            (zoom().of_beams(-1, 1), Reason::BrokenValue),
        ];
        for (broken, reason) in cases {
            let said = format!("{broken:?}");
            let capabilities = vec![broken, whole("LXIntensityCapability", 2)];
            let (parts, content) = only_mode(strip(2), 2, capabilities).unwrap();
            assert_eq!(parts.len(), 0);
            let [unread, dimmer] = &content.channels[..] else {
                panic!("{said}");
            };
            assert_eq!(
                (unread.problem, unread.default),
                (Some(reason), 0),
                "{said}"
            );
            let [function] = &unread.functions[..] else {
                panic!("{said}");
            };
            assert_eq!(function.attribute, LEFT_OVER, "{said}");
            assert_eq!(function.shown_name(), "Zoom", "{said}");
            assert_eq!(function.dmx_span(), (0, 255), "{said}");
            assert_eq!(dimmer.problem, None);
            assert_eq!(played(&content), [("Dim", vec![(0, 255)])], "{said}");
        }
    }

    #[test]
    fn a_mode_with_broken_channels_or_parts_is_rejected_and_the_others_stay() {
        let zoom = || whole("LXZoomCapability", 1);
        let cases = [
            (mode(1, vec![]), LightkeyModeRejection::NoChannel),
            (
                mode(1, vec![]).with("footprint", text("1")),
                LightkeyModeRejection::NoFootprint,
            ),
            (Link(4000), LightkeyModeRejection::NoFootprint),
            (
                mode(513, vec![zoom()]),
                LightkeyModeRejection::TooManyChannels { footprint: 513 },
            ),
            (
                mode(1, vec![whole("LXZoomCapability", 2)]),
                LightkeyModeRejection::ChannelOutside {
                    channel: 2,
                    footprint: 1,
                },
            ),
            (
                mode(1, vec![Link(4000)]),
                LightkeyModeRejection::UnknownChannel,
            ),
            (
                mode(
                    2,
                    vec![
                        light(1, "Red").of_beams(0, 3),
                        light(2, "Red").of_beams(2, 2),
                    ],
                ),
                LightkeyModeRejection::PartsCross {
                    first: "Beams 1-3".into(),
                    second: "Beams 3-4".into(),
                },
            ),
        ];
        for (broken, rejection) in cases {
            let good = mode(1, vec![zoom()]).with("customName", text("Good"));
            let definition = read(strip(40), vec![broken, good]);
            let names: Vec<&str> = definition.mode_names().collect();
            assert_eq!(mode_of(&definition, names[0]).unwrap_err(), rejection);
            assert!(mode_of(&definition, "Good").is_ok());
        }
    }

    #[test]
    fn every_mode_can_be_chosen_by_its_name_and_the_type_is_called_after_it() {
        let channels = |count, name: Value| {
            mode(count, vec![whole("LXIntensityCapability", count)]).with("customName", name)
        };
        let definition = read(
            single(),
            vec![
                channels(3, Nothing),
                channels(
                    4,
                    Object("NSMutableString", vec![("NS.string", text(" Gr\u{fc}n "))]),
                ),
                channels(3, text("")),
                channels(5, text("3ch")),
            ],
        );
        let types: Vec<(&str, String, u16)> = definition
            .mode_names()
            .map(|name| {
                let (parts, content) = mode_of(&definition, name).unwrap();
                let head = TypeHead {
                    manufacturer: definition.manufacturer(),
                    device: definition.device(),
                    mode: name,
                    source: None,
                };
                let made = content.fixture_type(head, parts, Uuid::new_v4).unwrap();
                assert_eq!(made.manufacturer, "Acme");
                (name, made.name, content.channels[0].ch.coarse)
            })
            .collect();
        let expected = [
            ("3ch", "Spot 1 3ch", 3),
            ("Gr\u{fc}n", "Spot 1 4ch Gr\u{fc}n", 4),
            ("3ch (2)", "Spot 1 3ch (2)", 3),
            ("3ch (3)", "Spot 1 5ch 3ch (3)", 5),
        ];
        assert_eq!(
            types,
            expected.map(|(name, made, ch)| (name, made.to_owned(), ch))
        );
        assert!(definition.mode("4ch", Uuid::new_v4).is_none());
    }

    #[test]
    fn a_file_that_holds_no_fixture_says_why() {
        let read = |file: &[u8]| LightkeyDefinition::read(file).unwrap_err();
        let is_foreign = |error| matches!(error, LightkeyFileError::NoProfile(_));
        assert!(is_foreign(read(b"<!DOCTYPE html>")));
        let other = file(Object("LXCue", vec![("name", text("Intro"))]));
        assert!(is_foreign(read(&other)));
        let whole = device(single(), vec![mode(1, vec![light(1, "Red")])]);
        for length in 8..whole.len() {
            LightkeyDefinition::read(&whole[..length]).unwrap_err();
        }
        // Every mode links to the same 500 capabilities, so a small file unfolds to a large one.
        let many = Value::List((0..500).map(|_| light(1, "Red")).collect());
        let mut modes = vec![mode(1, vec![]).with("capabilities", Value::Shared(many.into()))];
        modes.extend((0..500).map(|_| mode(1, vec![]).with("capabilities", Value::Again)));
        assert_eq!(read(&device(single(), modes)), LightkeyFileError::TooLarge);
    }

    #[test]
    fn no_changed_byte_makes_the_reader_panic() {
        let position = Object("LXRGBColor", vec![("Cmps", Value::Data(vec![255, 0, 0]))]);
        let position = setting(0, 99, vec![("color", position)]);
        let capabilities = vec![
            whole("LXPanFineCapability", 2),
            whole("LXPanCapability", 1).of_beams(0, 1),
            capability("LXColorWheelCapability", 3, vec![position]),
        ];
        let good = device(strip(2), vec![mode(3, capabilities)]);
        for place in 0..good.len() {
            for byte in [0x00, 0xff] {
                let mut changed = good.clone();
                changed[place] = byte;
                let Ok(definition) = LightkeyDefinition::read(&changed) else {
                    continue;
                };
                for name in definition.mode_names() {
                    let _ = definition.mode(name, Uuid::new_v4);
                }
            }
        }
    }
}
