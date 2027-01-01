//! The list of what the made types leave open: every channel of a lamp with a remark, as its source
//! describes it.

use super::lamps::json_lines;
use super::sources::SourceMode;
use crate::type_proposal::{Reason, Remark};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Serialize)]
struct Row {
    lamp: String,
    file: String,
    channel: String,
    reasons: BTreeSet<Reason>,
    /// Its addresses by the names of the types.
    types: BTreeMap<String, Vec<u16>>,
    group: String,
    ranges: Vec<String>,
}

/// In the order of the lamps and of the channels in their files. A channel several modes share is
/// one row.
#[derive(Debug, Default)]
pub(super) struct OpenList {
    may_play: Vec<Row>,
    others: Vec<Row>,
}

impl OpenList {
    /// `name` is that of the type of this mode.
    pub(super) fn add(&mut self, lamp: &str, name: &str, mode: &SourceMode, remarks: &[Remark]) {
        for channel in &mode.channels {
            let of_channel = remarks.iter().filter(|one| one.channel == channel.address);
            let reasons = of_channel.map(|remark| remark.reason);
            // What an import knows and only offers is not part of a factory type.
            let reasons: BTreeSet<Reason> = reasons
                .filter(|reason| *reason != Reason::OnlyOffered)
                .collect();
            if reasons.is_empty() {
                continue;
            }
            let rows = if channel.may_play {
                &mut self.may_play
            } else {
                &mut self.others
            };
            let of_lamp = rows.iter_mut().rev().take_while(|row| row.lamp == lamp);
            let same = of_lamp.into_iter().find(|row| {
                row.channel == channel.name
                    && row.reasons == reasons
                    && row.group == channel.group
                    && row.ranges == channel.ranges
            });
            let addresses = match same {
                Some(row) => row.types.entry(name.to_owned()).or_default(),
                None => {
                    rows.push(Row {
                        lamp: lamp.to_owned(),
                        file: mode.file.clone(),
                        channel: channel.name.clone(),
                        reasons,
                        types: BTreeMap::from([(name.to_owned(), vec![channel.address])]),
                        group: channel.group.clone(),
                        ranges: channel.ranges.clone(),
                    });
                    continue;
                }
            };
            addresses.push(channel.address);
        }
    }

    pub(super) fn sort(&mut self) {
        for rows in [&mut self.may_play, &mut self.others] {
            rows.sort_by(|one, other| one.lamp.cmp(&other.lamp));
        }
    }

    /// The channels about something a show may play.
    pub(super) fn may_play(&self) -> String {
        json_lines(&self.may_play)
    }

    /// Programs, speeds and maintenance.
    pub(super) fn others(&self) -> String {
        json_lines(&self.others)
    }
}
