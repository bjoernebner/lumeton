use super::CompileError;
use super::places::places;
use crate::model::{Mask, Mode, ObjectKind, Program, Show, ShowError, StageBox};
use crate::node::LightPlace;
use crate::runtime::{CompiledGroup, CompiledInstance, CompiledTrack};
use crate::value::Percent;
use std::collections::HashMap;
use uuid::Uuid;

pub(super) fn tracks(
    program: &Program,
    show: &Show,
    instances: &[CompiledInstance],
    groups: &HashMap<Uuid, CompiledGroup>,
) -> Result<Vec<CompiledTrack>, CompileError> {
    let mut tracks = Vec::new();
    for track in &program.tracks {
        let group = show.group(track.group_id)?;
        let compiled_group = groups.get(&track.group_id).ok_or(ShowError::NotFound {
            kind: ObjectKind::Group,
            id: track.group_id,
        })?;
        let mut places_by_mode: Vec<(Mode, Vec<LightPlace>)> = Vec::new();
        for clip in track.clips() {
            let mode = clip.mode();
            if !places_by_mode.iter().any(|(found, _)| *found == mode) {
                places_by_mode.push((mode, places(mode, compiled_group, instances)));
            }
        }
        tracks.push(CompiledTrack {
            id: track.id,
            group_id: track.group_id,
            mask: group
                .holds
                .mask()
                .zip(compiled_group.zone_box)
                .map(|(mask, zone_box)| compiled_mask(mask, &zone_box, instances)),
            places: places_by_mode,
        });
    }
    Ok(tracks)
}

/// What the mask lets through at each instance of the stage, by its place in the box. Nothing
/// outside the box.
fn compiled_mask(mask: Mask, zone_box: &StageBox, instances: &[CompiledInstance]) -> Vec<Percent> {
    instances
        .iter()
        .map(|instance| {
            let place = instance.position;
            if zone_box.holds(place) {
                mask.factor(zone_box, place)
            } else {
                Percent::ZERO
            }
        })
        .collect()
}
