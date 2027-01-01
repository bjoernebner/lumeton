//! The second stage of every import. The reader of a format (`gdtf_import`,
//! `ofl_import`, `qlc_import`, `lightkey_import`) finds parts and channels with their functions; here
//! the capabilities are proposed from them.

#![deny(
    clippy::indexing_slicing,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "what a file from outside was read into: no index and no cast may trust it"
)]

pub(crate) mod attribute;
mod functions;
mod name;
mod proposal;
mod remark;
pub(crate) mod stretch;
mod ultraviolet;

pub(crate) use functions::{ReadChannel, ReadFunction, ReadSet, SlotColor};
pub(crate) use name::type_name;
pub(crate) use proposal::Proposed;
pub(crate) use remark::{Reason, Remark, log_lines};

use crate::model::{
    FixturePart, FixtureSource, FixtureType, FixtureTypeError, GoboImage, TypeProblem,
};
use imbl::Vector;
use proposal::{default_of, proposed_capabilities};
use std::collections::HashMap;
use ultraviolet::settle_ultraviolet;
use uuid::Uuid;

/// The most functions and sets on all channels of a mode, far above the 5,925 of the largest real one.
/// A file says them once for many channels, so its size is no limit.
pub(crate) const MOST_ENTRIES: usize = 16_384;

/// The most bytes of a name or a remark, twice those of the longest real one. A mode repeats its
/// texts for every channel and part.
pub(crate) const LONGEST_TEXT: usize = 1000;

/// A mode Lumeton can show, with every capability it offers.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ModeContent {
    pub channels: Vec<ReadChannel>,
    pub proposed: Vec<Proposed>,
    /// Sorted, each once.
    pub remarks: Vec<Remark>,
    /// What every address sends at rest.
    pub defaults: Vec<u8>,
}

/// What a file holds beside its definition: the pictures of its wheel slots.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct FileContents {
    /// By name.
    pub images: HashMap<String, GoboImage>,
    /// One line for each picture the file names but does not hold.
    pub log_lines: Vec<String>,
}

/// A channel as its file describes it, for the list of what the factory types leave open.
#[cfg(test)]
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct SourceChannel {
    /// Of its coarse byte.
    pub address: u16,
    pub name: String,
    /// What it is about, in the words of the source.
    pub group: String,
    /// Whether a show may play that; it plays no programs, speeds and maintenance.
    pub may_play: bool,
    /// What each range of DMX values does: `0-9 Closed`.
    pub ranges: Vec<String>,
}

/// Why a mode gives no fixture type, for every format.
#[derive(Clone, Debug, PartialEq, thiserror::Error)]
pub enum ContentRejection {
    #[error(
        "\"{axis}\"{} travels from {from}° to {to}°; Lumeton reads a travel that holds 0° and is at least 1° long",
        on_part(.part)
    )]
    Travel {
        axis: String,
        /// `None` for the fixture itself.
        part: Option<String>,
        from: f64,
        to: f64,
    },
    #[error(
        "two capabilities its functions give both use channel {channel}; Lumeton reads a mode whose capabilities lie apart"
    )]
    CapabilitiesCollide { channel: u16 },
    #[error("Lumeton cannot make a valid fixture type of it ({0})")]
    Invalid(#[from] FixtureTypeError),
}

fn on_part(part: &Option<String>) -> String {
    part.as_ref()
        .map(|part| format!(" on \"{part}\""))
        .unwrap_or_default()
}

/// The device and mode a type is made from.
#[derive(Clone, Debug)]
pub(crate) struct TypeHead<'a> {
    pub manufacturer: &'a str,
    pub device: &'a str,
    pub mode: &'a str,
    /// The file the user can take more from later. A factory type has none.
    pub source: Option<FixtureSource>,
}

impl ModeContent {
    /// `footprint` is the number of addresses of the mode.
    pub(crate) fn of(
        parts: &Vector<FixturePart>,
        mut channels: Vec<ReadChannel>,
        footprint: usize,
        new_id: fn() -> Uuid,
    ) -> Result<Self, ContentRejection> {
        settle_ultraviolet(&mut channels);
        let (proposed, mut remarks) = proposed_capabilities(parts, &channels, new_id)?;
        let broken = channels.iter().filter_map(|channel| {
            let reason = channel.problem?;
            Some(channel.remark(reason))
        });
        remarks.extend(broken);
        if channels.iter().any(ReadChannel::is_lamp) {
            let closed = channels.iter().filter(|channel| channel.rests_closed());
            remarks.extend(closed.map(|channel| channel.remark(Reason::RestsClosed)));
        }
        remarks.sort_unstable();
        remarks.dedup();
        let defaults = default_of(&channels, footprint);
        // Checked with everything the file offers, so each offer can be added later.
        let alone = FixtureType {
            id: new_id(),
            manufacturer: String::new(),
            name: String::new(),
            source: None,
            parts: parts.clone(),
            defaults: defaults.clone(),
            capabilities: proposed
                .iter()
                .map(|proposed| proposed.capability.clone())
                .collect(),
        };
        alone.check()?;
        // No two offers may collide.
        let collides = alone.warnings().into_iter().find_map(|warning| {
            let (TypeProblem::ChannelShared { channel, .. }
            | TypeProblem::ChannelTwice { channel, .. }) = warning.problem
            else {
                return None;
            };
            Some(channel)
        });
        if let Some(channel) = collides {
            return Err(ContentRejection::CapabilitiesCollide { channel });
        }
        Ok(Self {
            channels,
            proposed,
            remarks,
            defaults,
        })
    }

    /// The type an import makes, with the default capabilities.
    pub(crate) fn fixture_type(
        &self,
        head: TypeHead<'_>,
        parts: Vector<FixturePart>,
        new_id: fn() -> Uuid,
    ) -> Result<FixtureType, FixtureTypeError> {
        let created = self.proposed.iter().filter(|proposed| proposed.by_default);
        let fixture_type = FixtureType {
            id: new_id(),
            manufacturer: head.manufacturer.to_owned(),
            name: type_name(head.device, self.defaults.len(), head.mode),
            source: head.source,
            parts,
            defaults: self.defaults.clone(),
            capabilities: created
                .map(|proposed| proposed.capability.clone())
                .collect(),
        };
        fixture_type.check()?;
        Ok(fixture_type)
    }
}
