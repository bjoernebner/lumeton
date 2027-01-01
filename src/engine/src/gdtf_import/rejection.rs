use super::definition::Channel;
use crate::model::{Channels, FixtureType};
use crate::type_proposal::ContentRejection;
use std::fmt;

/// A DMX channel as the user finds it in the file: the attribute of its first logical channel and
/// its geometry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChannelLabel {
    pub attribute: String,
    pub geometry: String,
}

impl ChannelLabel {
    pub(super) fn in_file(channel: &Channel) -> Self {
        let logical = channel.logical_channels.first();
        Self {
            attribute: logical.map_or_else(String::new, |logical| logical.attribute.clone()),
            geometry: channel.geometry.clone(),
        }
    }
}

impl fmt::Display for ChannelLabel {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "channel \"{}\" on \"{}\"",
            self.attribute, self.geometry
        )
    }
}

/// Why Lumeton cannot show a DMX mode: in plain words, then what the file says in parentheses. The
/// text goes on after `cannot be imported:`.
#[derive(Clone, Debug, PartialEq, thiserror::Error)]
pub enum GdtfModeRejection {
    #[error("it does not say which parts it has (the mode names no geometry)")]
    ModeWithoutGeometry,
    #[error("its parts are missing in the file (geometry \"{0}\")")]
    GeometryNotFound(String),
    #[error("one of its parts has no name (a geometry below \"{0}\")")]
    GeometryWithoutName(String),
    #[error(
        "one of its parts is missing in the file (geometry reference \"{reference}\" points to \"{geometry}\")"
    )]
    ReferenceNotFound { reference: String, geometry: String },
    #[error(
        "its parts repeat inside parts that repeat, and Lumeton reads one level (geometry reference \"{0}\" sits inside a referenced geometry)"
    )]
    NestedReference(String),
    #[error("one of its parts is scaled, mirrored or has a broken position (geometry \"{0}\")")]
    Position(String),
    #[error("it has more than {most} parts, far more than any real fixture")]
    TooManyParts { most: usize },
    #[error(
        "one of its channels uses {bytes} DMX addresses, and Lumeton plays up to {} ({channel})",
        Channels::MAX_BYTES
    )]
    TooManyBytes { channel: ChannelLabel, bytes: usize },
    #[error(
        "it writes a DMX address in a form Lumeton does not read (\"{written}\" for {channel})"
    )]
    AddressForm {
        channel: ChannelLabel,
        written: String,
    },
    #[error("one of its DMX addresses is below 1 ({0})")]
    AddressBelow1(ChannelLabel),
    #[error("it does not say at which DMX address one of its parts starts ({0})")]
    NoStartAddress(ChannelLabel),
    #[error(
        "it needs several start addresses, and a fixture in Lumeton has one (DMX breaks {first} and {second})"
    )]
    SeveralBreaks { first: i32, second: i32 },
    #[error("none of its channels has a DMX address")]
    NoChannel,
    #[error(
        "it needs more than the {} channels of a universe ({channel} is at {address})",
        FixtureType::MAX_CHANNELS
    )]
    TooManyChannels { channel: ChannelLabel, address: i64 },
    #[error("two of its channels share DMX address {address} ({first} and {second})")]
    AddressTwice {
        address: u16,
        first: ChannelLabel,
        second: ChannelLabel,
    },
    #[error(transparent)]
    Content(#[from] ContentRejection),
}
