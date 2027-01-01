use super::clip::{ArrangedClip, Clip, PerformClip};
use crate::model::NewId;
use imbl::Vector;
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

/// A group in one program. Name, color, mask and the mixer strip belong to the group.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Track {
    pub id: Uuid,
    pub group_id: Uuid,
    /// Sorted by start, without overlap.
    #[ts(as = "Vec<ArrangedClip>")]
    pub arrangement_clips: Vector<ArrangedClip>,
    /// From top to bottom, `null` for an empty row. The list ends with a clip.
    #[ts(as = "Vec<Option<PerformClip>>")]
    pub perform_clips: Vector<Option<PerformClip>>,
}

impl Track {
    /// Few enough for the frame thread to walk through a chain of `next` clips.
    pub(crate) const MAX_PERFORM_ROWS: usize = 64;

    pub(crate) fn empty(id: Uuid, group_id: Uuid) -> Self {
        Self {
            id,
            group_id,
            arrangement_clips: Vector::new(),
            perform_clips: Vector::new(),
        }
    }

    /// Replaces a clip with the same id. The placed clip cuts away what lies beneath it, and may
    /// split a clip in two.
    pub(crate) fn place_clip(&mut self, placed: ArrangedClip, new_id: NewId) {
        let clips = std::mem::take(&mut self.arrangement_clips);
        let (id, start, end) = (placed.clip.id, placed.start, placed.end());
        self.arrangement_clips = clips
            .iter()
            .filter(|other| other.clip.id != id)
            .flat_map(|other| other.outside(start, end, new_id))
            .flatten()
            .chain([placed])
            .collect();
        self.arrangement_clips
            .sort_by(|left, right| left.start.total_cmp(&right.start));
    }

    /// Replaces what the row holds.
    pub(crate) fn place_perform_clip(&mut self, row: usize, placed: PerformClip) {
        while self.perform_clips.len() <= row {
            self.perform_clips.push_back(None);
        }
        self.perform_clips.set(row, Some(placed));
    }

    pub(crate) fn clips(&self) -> impl Iterator<Item = &Clip> {
        self.arrangement_clips
            .iter()
            .map(|placed| &placed.clip)
            .chain(
                self.perform_clips
                    .iter()
                    .flatten()
                    .map(|placed| &placed.clip),
            )
    }

    pub(crate) fn clips_mut(&mut self) -> impl Iterator<Item = &mut Clip> {
        self.arrangement_clips
            .iter_mut()
            .map(|placed| &mut placed.clip)
            .chain(
                self.perform_clips
                    .iter_mut()
                    .flatten()
                    .map(|placed| &mut placed.clip),
            )
    }
}
