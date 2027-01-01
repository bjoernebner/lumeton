//! What the source file of a fixture type offers beyond what the type holds: every capability of
//! its DMX mode that the type lacks.

use super::{RejectedMode, SourceFile};
use crate::model::{Capability, CapabilityBody, FixturePart, FixtureSource, FixtureType, UsedSpan};
use crate::type_proposal::Proposed;
use imbl::Vector;
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use ts_rs::TS;
use uuid::Uuid;

/// A capability the user can add from the source file, on the channels of the file and in the
/// matching part of the type.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct SourceOffer {
    /// The place among everything the file offers for the mode, as `fixtureType.addFromSource`
    /// takes it.
    pub index: usize,
    pub capability: Capability,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct SourceOffers {
    pub offers: Vec<SourceOffer>,
    /// One line for each offer the type cannot take.
    pub log_lines: Vec<String>,
}

#[derive(Clone, Debug, thiserror::Error)]
pub enum SourceOfferError {
    #[error("Fixture type {type_id} comes from no file.")]
    NoSource { type_id: Uuid },
    #[error("{file_name} has no DMX mode \"{mode}\".")]
    ModeNotInFile { file_name: String, mode: String },
    #[error(transparent)]
    ModeRejected(#[from] RejectedMode),
    #[error("{file_name} does not offer entry {index} for fixture type {type_id}.")]
    NotOffered {
        file_name: String,
        index: usize,
        type_id: Uuid,
    },
}

/// The DMX mode a type comes from, as an import reads it.
#[derive(Debug)]
pub(crate) struct SourceMode {
    /// The names from the top of the tree in the file down to each part.
    part_names: HashMap<Uuid, Vec<String>>,
    proposed: Vec<Proposed>,
}

impl SourceMode {
    pub(crate) fn read(
        file: &SourceFile,
        source: &FixtureSource,
        new_id: fn() -> Uuid,
    ) -> Result<Self, SourceOfferError> {
        let read =
            file.mode(&source.mode, new_id)
                .ok_or_else(|| SourceOfferError::ModeNotInFile {
                    file_name: source.file_name.clone(),
                    mode: source.mode.clone(),
                })??;
        let mut part_names = HashMap::new();
        collect_part_names(&read.parts, &[], &mut |id, names| {
            part_names.insert(id, names);
        });
        Ok(Self {
            part_names,
            proposed: read.content.proposed,
        })
    }

    /// How many capabilities `fixture_type` can still take.
    pub(crate) fn count_offers(&self, fixture_type: &FixtureType) -> usize {
        self.offered(fixture_type).count()
    }

    /// The capabilities `fixture_type` lacks, with their places in the mode. One that collides with a
    /// capability of the type is left out, and so is one on a channel the type does not have.
    fn offered(&self, fixture_type: &FixtureType) -> impl Iterator<Item = (usize, &Capability)> {
        let mut held: HashMap<u16, Vec<UsedSpan>> = HashMap::new();
        for capability in &fixture_type.capabilities {
            for span in capability.body.used_spans() {
                for channel in span.ch.channels() {
                    held.entry(channel).or_default().push(span);
                }
            }
        }
        let is_held = move |span: &UsedSpan| {
            let on_channels = span.ch.channels().filter_map(|channel| held.get(&channel));
            let mut others = on_channels.flatten();
            others.any(|other| span.collides(*other).is_some())
        };
        self.in_file()
            .filter(|(_, capability)| !lies_beyond(capability, fixture_type))
            .filter(move |(_, capability)| !capability.body.used_spans().iter().any(&is_held))
    }

    /// Everything that writes a channel. The file does not know a virtual dimmer, which writes none.
    fn in_file(&self) -> impl Iterator<Item = (usize, &Capability)> {
        let capabilities = self.proposed.iter().map(|proposed| &proposed.capability);
        let places = capabilities.enumerate();
        places.filter(|(_, capability)| !capability.body.channels().is_empty())
    }
}

/// Whether the capability writes a channel the type no longer has.
fn lies_beyond(capability: &Capability, fixture_type: &FixtureType) -> bool {
    let channels = capability.body.channels();
    let last = channels.last().copied().unwrap_or(0);
    usize::from(last) > fixture_type.channel_count()
}

/// Parts match by their names, and what matches no part goes to the type itself.
pub(crate) fn source_offers(
    fixture_type: &FixtureType,
    source: &FixtureSource,
    mode: &SourceMode,
) -> SourceOffers {
    let mut parts_of_type: HashMap<Vec<String>, Uuid> = HashMap::new();
    collect_part_names(&fixture_type.parts, &[], &mut |id, names| {
        parts_of_type.entry(names).or_insert(id);
    });
    let offers = mode.offered(fixture_type).map(|(index, capability)| {
        let mut capability = capability.clone();
        capability.part_id = capability
            .part_id
            .and_then(|id| mode.part_names.get(&id))
            .and_then(|names| parts_of_type.get(names))
            .copied();
        SourceOffer { index, capability }
    });
    let offers = offers.collect();
    let without_channel = (mode.in_file())
        .filter(|(_, capability)| lies_beyond(capability, fixture_type))
        .count();
    let mut log_lines = Vec::new();
    if without_channel > 0 {
        let functions = if without_channel == 1 {
            "1 function".to_owned()
        } else {
            format!("{without_channel} functions")
        };
        log_lines.push(format!(
            "{}, {}: left out {functions} on channels the type no longer has",
            source.file_name, source.mode
        ));
    }
    SourceOffers { offers, log_lines }
}

/// `fixture_type` with these offers added, named by [`SourceOffer::index`]. A color brings a virtual
/// dimmer if nothing dims it, as in an import; the file does not know one.
pub(crate) fn with_source_offers(
    fixture_type: &FixtureType,
    source: &FixtureSource,
    mode: &SourceMode,
    indices: &[usize],
    new_id: fn() -> Uuid,
) -> Result<FixtureType, SourceOfferError> {
    let SourceOffers { mut offers, .. } = source_offers(fixture_type, source, mode);
    let mut taken = Vec::new();
    for index in indices {
        let at = offers.iter().position(|offer| offer.index == *index);
        let Some(at) = at else {
            return Err(SourceOfferError::NotOffered {
                file_name: source.file_name.clone(),
                index: *index,
                type_id: fixture_type.id,
            });
        };
        // The mode is read once, but two types may take the same offer.
        taken.push(Capability {
            id: new_id(),
            ..offers.swap_remove(at).capability
        });
    }
    let mut changed = fixture_type.clone();
    changed.capabilities.extend(taken.iter().cloned());
    let lacking = colors_without_dimmer(&changed);
    let with_dimmers = taken.into_iter().flat_map(|one| {
        let dimmer = lacking.contains(&one.id).then(|| {
            Capability::new(new_id(), CapabilityBody::VirtualDimmer {}).in_part(one.part_id)
        });
        [Some(one), dimmer].into_iter().flatten()
    });
    changed.capabilities = fixture_type.capabilities.clone();
    changed.capabilities.extend(with_dimmers);
    Ok(changed)
}

/// The colors that lack a virtual dimmer: a mixer without any Dim in its part, and a wheel that can go
/// dark and that nothing dims.
fn colors_without_dimmer(fixture_type: &FixtureType) -> HashSet<Uuid> {
    let has_own: HashSet<Uuid> = (fixture_type.virtual_dimmers().into_iter())
        .filter_map(|(_, color_id)| color_id)
        .collect();
    let dims = (fixture_type.capabilities.iter()).filter(|one| one.body.dims_lights());
    let dimmed_parts: HashSet<Option<Uuid>> = dims.map(|one| one.part_id).collect();
    let undimmed = fixture_type.undimmed_colors();
    let is_missing = |color: &&Capability| match color.body {
        CapabilityBody::ColorMixer { .. } => {
            !has_own.contains(&color.id) && !dimmed_parts.contains(&color.part_id)
        }
        _ => color.body.has_dark_setting() && undimmed.contains(&color.id),
    };
    let missing = fixture_type.capabilities.iter().filter(is_missing);
    missing.map(|color| color.id).collect()
}

/// Calls `found` for every part with the names from the top of the tree down to it.
fn collect_part_names(
    parts: &Vector<FixturePart>,
    above: &[String],
    found: &mut impl FnMut(Uuid, Vec<String>),
) {
    for part in parts {
        let mut names = above.to_vec();
        names.push(part.name.clone());
        collect_part_names(&part.parts, &names, found);
        found(part.id, names);
    }
}
