//! Reads one mode of a fixture file of QLC+ (`.qxf`) into the parts and channels a fixture type is
//! made from.
//!
//! `definition` holds the XML, `layout` finds the addresses and heads, and `functions` reads the
//! presets; the rest is in `type_proposal`. A mode Lumeton cannot show is left out with its reason.
//! The files do not say where a device rests, so three defaults are filled in: home is the middle of
//! a travel, an axis rests at home, and a shutter rests open.

#![deny(
    clippy::indexing_slicing,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a QLC+ file comes from outside: no index and no cast may trust it"
)]

mod definition;
mod functions;
mod layout;

use crate::model::{Channels, FixturePart};
#[cfg(test)]
use crate::type_proposal::SourceChannel;
use crate::type_proposal::{ContentRejection, LONGEST_TEXT, ModeContent};
use definition::{Fixture, ModeSpec, Physical};
#[cfg(test)]
use functions::source_channel;
use functions::{ChannelReader, ModeFacts};
use imbl::Vector;
use layout::{parts_of, placed_channels};
use uuid::Uuid;

/// Why a QLC+ file cannot be read at all: what is wrong, what the user can do, then the technical
/// reason in parentheses.
#[derive(Debug, thiserror::Error)]
pub enum QlcFileError {
    #[error(
        "it is no fixture file of QLC+, or it is damaged. Look for another version of the file. ({0})"
    )]
    NoFixture(#[from] quick_xml::DeError),
    #[error(
        "it holds a text far longer than any in a real fixture. Look for another version of the file."
    )]
    EndlessText,
}

/// Why Lumeton cannot show a mode, as a [`ModeRejection`](crate::source_file::ModeRejection).
#[derive(Clone, Debug, PartialEq, thiserror::Error)]
pub enum QlcModeRejection {
    #[error("it needs more than the 512 channels of a universe")]
    TooManyChannels,
    #[error("it has no channel")]
    NoChannel,
    #[error("one of its channels is missing in the file (channel \"{0}\")")]
    ChannelNotFound(String),
    #[error("two of its channels share a DMX address (one is channel \"{0}\")")]
    AddressTwice(String),
    #[error(
        "one of its channels uses more than the {most} DMX addresses Lumeton plays (channel \"{0}\")",
        most = Channels::MAX_BYTES
    )]
    TooManyBytes(String),
    #[error(
        "one of its channels names DMX values it does not have, or some of them twice (channel \"{0}\")"
    )]
    ValuesOutOfPlace(String),
    #[error("head {0} has a channel the mode does not have")]
    HeadWithoutChannel(usize),
    #[error(
        "some of the heads share channel {0}; Lumeton reads a channel of one head or of all of them"
    )]
    HeadsShareChannel(usize),
    #[error(transparent)]
    Content(#[from] ContentRejection),
}

/// A parsed `.qxf` file.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct QlcDefinition(Fixture);

impl QlcDefinition {
    pub(crate) fn read(file: &[u8]) -> Result<Self, QlcFileError> {
        let fixture: Fixture = quick_xml::de::from_reader(file)?;
        if fixture.shown_texts().any(|text| text.len() > LONGEST_TEXT) {
            return Err(QlcFileError::EndlessText);
        }
        Ok(Self(fixture))
    }

    pub(crate) fn manufacturer(&self) -> &str {
        &self.0.manufacturer
    }

    pub(crate) fn device(&self) -> &str {
        &self.0.model
    }

    /// In the order of the file.
    pub(crate) fn mode_names(&self) -> impl Iterator<Item = &str> {
        self.0.modes.iter().map(|mode| mode.name.as_str())
    }

    /// `None` when the file has no mode of this name.
    pub(crate) fn mode(
        &self,
        name: &str,
        new_id: fn() -> Uuid,
    ) -> Option<Result<(Vector<FixturePart>, ModeContent), QlcModeRejection>> {
        Some(self.content(self.mode_named(name)?, new_id))
    }

    /// Of two modes with one name the first counts.
    fn mode_named(&self, name: &str) -> Option<&ModeSpec> {
        self.0.modes.iter().find(|mode| mode.name == name)
    }

    /// The channels of the mode as the file describes them. None for a mode Lumeton cannot show.
    #[cfg(test)]
    pub(crate) fn source_channels(&self, name: &str) -> Vec<SourceChannel> {
        let mode = self.mode_named(name);
        let placed = mode.and_then(|mode| placed_channels(&self.0, mode).ok());
        let (placed, _) = placed.unwrap_or_default();
        placed.iter().map(source_channel).collect()
    }

    fn content(
        &self,
        mode: &ModeSpec,
        new_id: fn() -> Uuid,
    ) -> Result<(Vector<FixturePart>, ModeContent), QlcModeRejection> {
        let fixture = &self.0;
        let unknown = Physical::default();
        let physical = (mode.physical.as_ref())
            .or(fixture.physical.as_ref())
            .unwrap_or(&unknown);
        let (placed, footprint) = placed_channels(fixture, mode)?;
        if footprint == 0 {
            return Err(QlcModeRejection::NoChannel);
        }
        let (parts, part_of) = parts_of(mode, physical, &placed, new_id);
        let reader = ChannelReader {
            facts: &ModeFacts::of(&placed, fixture, physical),
            new_id,
        };
        let mut channels = Vec::new();
        for channel in &placed {
            let part_id = channel.head.and_then(|head| part_of.get(&head).copied());
            channels.push(reader.read(channel, part_id)?);
        }
        let content = ModeContent::of(&parts, channels, footprint, new_id)?;
        Ok((parts, content))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Capability, CapabilityBody, CapabilityColor};
    use crate::type_proposal::{Reason, Remark};
    use crate::value::{Color, Percent};

    /// A device with one mode, `Basic`.
    fn device(category: &str, channels: &str, mode: &str) -> QlcDefinition {
        let file = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
            <!DOCTYPE FixtureDefinition>
            <FixtureDefinition xmlns="http://www.qlcplus.org/FixtureDefinition">
             <Creator><Name>Q Light Controller Plus</Name></Creator>
             <Manufacturer>Acme</Manufacturer><Model>Spot</Model><Type>{category}</Type>
             {channels}
             <Mode Name="Basic">{mode}</Mode>
             <Physical>
              <Dimensions Weight="1" Width="400" Height="100" Depth="100"/>
              <Focus Type="Head" PanMax="540" TiltMax="0"/>
             </Physical>
            </FixtureDefinition>"#
        );
        QlcDefinition::read(file.as_bytes()).unwrap()
    }

    /// The channels of a mode in the order of `names`.
    fn numbered(names: &[&str]) -> String {
        let channels = names.iter().enumerate();
        let channels = channels
            .map(|(number, name)| format!(r#"<Channel Number="{number}">{name}</Channel>"#));
        channels.collect()
    }

    /// A channel without a preset, its capabilities as `from-to preset|text`.
    fn channel(name: &str, group: &str, capabilities: &[&str]) -> String {
        let mut text = format!(r#"<Channel Name="{name}"><Group Byte="0">{group}</Group>"#);
        for capability in capabilities {
            let (range, said) = capability.split_once(' ').unwrap();
            let (from, to) = range.split_once('-').unwrap();
            let (preset, said) = said.split_once('|').unwrap();
            let preset = match preset.split_once('=') {
                Some((preset, color)) => format!(r#"Preset="{preset}" Res1="{color}""#),
                None if preset.is_empty() => String::new(),
                None => format!(r#"Preset="{preset}""#),
            };
            text += &format!(r#"<Capability Min="{from}" Max="{to}" {preset}>{said}</Capability>"#);
        }
        text + "</Channel>"
    }

    fn preset(name: &str, preset: &str) -> String {
        format!(r#"<Channel Name="{name}" Preset="{preset}"/>"#)
    }

    type Read = Result<(Vector<FixturePart>, ModeContent), QlcModeRejection>;

    fn read(definition: &QlcDefinition) -> Read {
        definition.mode("Basic", Uuid::new_v4).unwrap()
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

    fn unread(channel: u16) -> Remark {
        Remark {
            reason: Reason::Unread,
            channel,
        }
    }

    #[test]
    fn a_moving_head_plays_its_presets_and_rests_with_open_light() {
        let channels = [
            preset("Pan", "PositionPan"),
            preset("Pan Fine", "PositionPanFine"),
            preset("Tilt", "PositionTilt"),
            channel(
                "Shutter",
                "Shutter",
                &[
                    "0-9 ShutterClose|Closed",
                    "10-19 ShutterOpen|Open",
                    "20-255 StrobeFastToSlow|Strobe",
                ],
            ),
            preset("Dimmer", "IntensityDimmer"),
            channel(
                "Color wheel",
                "Colour",
                &[
                    "0-9 ColorMacro=#ffffff|Open",
                    "10-19 ColorMacro=#ff0000|Red",
                    "20-29 ColorMacro=#000000|Closed",
                    "30-255 |Rainbow, slow to fast",
                ],
            ),
        ];
        let names = [
            "Pan",
            "Pan Fine",
            "Tilt",
            "Shutter",
            "Dimmer",
            "Color wheel",
        ];
        let (_, content) = read(&device(
            "Moving Head",
            &channels.concat(),
            &numbered(&names),
        ))
        .unwrap();
        assert_eq!(
            played(&content),
            [
                ("Motion", vec![(0, 65535), (0, 255)]),
                ("Dim", vec![(0, 255)]),
                ("Color Wheel", vec![]),
                ("Strobe", vec![(255, 20)]),
            ]
        );
        assert_eq!(content.defaults, [128, 0, 128, 14, 0, 0]);
        let CapabilityBody::Motion { pan, tilt } = &created(&content)[0].body else {
            panic!("a motion first");
        };
        // A travel of 0 degrees means the file does not know it.
        assert_eq!(pan.as_ref().unwrap().from_deg, Some(-270.0));
        assert_eq!(tilt.as_ref().unwrap().from_deg, None);
        // Black is dark and not white, but beside a dimmer it needs no virtual one.
        let positions = created(&content)[2].body.settings().iter();
        let shown: Vec<(Option<Color>, bool)> = positions
            .map(|at| (at.color.map(CapabilityColor::color), at.dark))
            .collect();
        let red = Color::new(Percent::ZERO, Percent::ONE);
        assert_eq!(
            shown,
            [
                (Some(Color::WHITE), false),
                (Some(red), false),
                (None, true)
            ]
        );
    }

    #[test]
    fn a_channel_without_a_preset_is_only_offered_with_its_texts_whatever_they_say() {
        let channels = [
            channel("Dimmer", "Intensity", &["0-9 |Off", "10-255 |0 - 100 %"]),
            channel("Frost", "Beam", &["0-255 |0-100%"]),
            channel("Reset", "Maintenance", &["0-255 |Reset"]),
        ];
        let names = ["Dimmer", "Frost", "Reset"];
        let (_, content) = read(&device("Other", &channels.concat(), &numbered(&names))).unwrap();
        assert_eq!(played(&content), []);
        let offered = content.proposed.iter().map(|one| {
            let settings = one.capability.body.settings().iter();
            let texts = settings.map(|setting| setting.name.as_str());
            (one.capability.shown_name(), texts.collect())
        });
        let offered: Vec<(&str, Vec<&str>)> = offered.collect();
        assert_eq!(
            offered,
            [
                ("Dimmer", vec!["Off", "0 - 100 %"]),
                ("Frost", vec!["0-100%"]),
                ("Reset", vec![]),
            ]
        );
        assert_eq!(content.remarks, [unread(1), unread(2), unread(3)]);
    }

    #[test]
    fn a_fine_byte_joins_the_channel_with_its_preset_or_stays_unread() {
        let channels = [
            preset("Left", "IntensityRed"),
            preset("Right", "IntensityRed"),
            preset("Left 16 bit", "IntensityRedFine"),
            preset("Right 16 bit", "IntensityRedFine"),
            preset("Focus", "BeamFocusFarNear"),
            preset("Focus 16 bit", "BeamFocusFine"),
            preset("Blue", "IntensityBlueFine"),
            // Marked as fine by mistake.
            channel(
                "Shutter",
                "Shutter",
                &["0-9 ShutterOpen|", "10-255 StrobeSlowToFast|"],
            )
            .replace(r#"Byte="0""#, r#"Byte="1""#),
        ];
        let names = [
            "Left",
            "Right",
            "Left 16 bit",
            "Right 16 bit",
            "Focus",
            "Focus 16 bit",
            "Blue",
            "Shutter",
        ];
        let (_, content) = read(&device("Other", &channels.concat(), &numbered(&names))).unwrap();
        let addresses: Vec<&[u16]> = content.channels.iter().map(|one| &*one.offsets).collect();
        assert_eq!(addresses, [&[1, 3][..], &[2, 4], &[5, 6], &[7], &[8]]);
        assert!(content.remarks.contains(&unread(7)));
        assert!(played(&content).contains(&("Strobe", vec![(10, 255)])));
    }

    #[test]
    fn heads_become_parts_side_by_side_and_what_all_share_stays_on_the_device() {
        let channels = [
            preset("Dimmer", "IntensityDimmer"),
            preset("Red 1", "IntensityRed"),
            preset("Red 2", "IntensityRed"),
            preset("White", "IntensityWhite"),
        ]
        .concat();
        let mode = |first: &str, second: &str| {
            let head = |numbers: &str| {
                let numbers = numbers.split(' ');
                let channels = numbers.map(|number| format!("<Channel>{number}</Channel>"));
                format!("<Head>{}</Head>", channels.collect::<String>())
            };
            let channels = numbered(&["Dimmer", "Red 1", "Red 2", "White"]);
            format!("{channels}{}{}{}", head(first), head(second), head("0"))
        };
        let (parts, content) = read(&device("Other", &channels, &mode("0 1", "0 2"))).unwrap();
        let places: Vec<(&str, f64)> = parts
            .iter()
            .map(|part| (part.name.as_str(), part.offset.x))
            .collect();
        // The third head has no channel of its own.
        assert_eq!(places, [("Head 1", -0.1333), ("Head 2", 0.0)]);
        let part_of: Vec<Option<Uuid>> = content.channels.iter().map(|one| one.part_id).collect();
        assert_eq!(part_of, [None, Some(parts[0].id), Some(parts[1].id), None]);

        let shared = read(&device("Other", &channels, &mode("0 1 3", "0 2 3")));
        assert_eq!(shared.unwrap_err(), QlcModeRejection::HeadsShareChannel(4));
        let beyond = read(&device("Other", &channels, &mode("0 1", "0 9")));
        assert_eq!(beyond.unwrap_err(), QlcModeRejection::HeadWithoutChannel(2));
    }

    #[test]
    fn a_switched_channel_is_the_one_at_rest() {
        let mode_channel = r#"<Channel Name="Mode"><Group Byte="0">Maintenance</Group>
            <Capability Min="0" Max="99" Preset="Alias">Manual
             <Alias Mode="Basic" Channel="Speed" With="Dimmer"/>
             <Alias Mode="Other" Channel="Red" With="Speed"/>
            </Capability>
            <Capability Min="100" Max="255">Programs</Capability></Channel>"#;
        let channels = [
            mode_channel.to_owned(),
            channel("Speed", "Speed", &["0-255 |Program speed"]),
            preset("Dimmer", "IntensityDimmer"),
            preset("Red", "IntensityRed"),
        ];
        let names = numbered(&["Mode", "Speed", "Red"]);
        let (_, content) = read(&device("Other", &channels.concat(), &names)).unwrap();
        let kinds: Vec<&str> = played(&content).into_iter().map(|(kind, _)| kind).collect();
        assert_eq!(kinds, ["Dim", "Color Mixer"]);
    }

    #[test]
    fn a_mode_whose_file_contradicts_itself_is_left_out_with_its_reason() {
        let red = preset("Red", "IntensityRed");
        for ranges in [
            ["0-99 |", "50-255 |"],
            ["200-100 |", "201-255 |"],
            ["0-9 |", "10-4294967295 |"],
        ] {
            let other = channel("Other", "Effect", &ranges);
            assert_eq!(
                read(&device("Other", &other, &numbered(&["Other"]))).unwrap_err(),
                QlcModeRejection::ValuesOutOfPlace("Other".into())
            );
        }
        assert_eq!(
            read(&device("Other", &red, &numbered(&["Red", "Gone"]))).unwrap_err(),
            QlcModeRejection::ChannelNotFound("Gone".into())
        );
        assert_eq!(
            read(&device("Other", &red, "")).unwrap_err(),
            QlcModeRejection::NoChannel
        );
    }
}
