use super::CompileError;
use crate::model::{Group, GroupGrid, GroupType, MotionInvert, ObjectKind, Show, ShowError, Stage};
use crate::runtime::{CompiledGroup, CompiledGroupMember, GridPosition, MotionStretch, SceneDmx};
use std::collections::HashMap;
use uuid::Uuid;

/// Every group with what it holds on the stage: its grid, or the capabilities of its kind in its
/// zone except the excluded ones. An empty group plays dark.
pub(super) fn groups(
    show: &Show,
    stage: &Stage,
    instance_indices: &HashMap<Uuid, usize>,
) -> Result<HashMap<Uuid, CompiledGroup>, CompileError> {
    let stage_places = stage.places();
    let index_of = |instance_id: Uuid| {
        instance_indices
            .get(&instance_id)
            .copied()
            .ok_or(ShowError::NotFound {
                kind: ObjectKind::Capability,
                id: instance_id,
            })
    };
    let mut groups = HashMap::new();
    for group in show.all_groups() {
        let assignment = stage.group_assignment(group.id);
        let motion_stretch = match group.content.motion_mapping() {
            Some(mapping) => MotionStretch {
                mapping,
                invert: assignment
                    .and_then(|assignment| assignment.invert())
                    .unwrap_or(MotionInvert::NONE),
            },
            None => MotionStretch::REAL_DEGREES,
        };
        let grid = stage.group_grid(group.id);
        let mut members = Vec::new();
        if let Some(grid) = grid {
            for (cell, instance_id) in grid.instances() {
                members.push(CompiledGroupMember {
                    instance_index: index_of(instance_id)?,
                    grid_position: GridPosition {
                        column: cell.column,
                        columns: grid.columns(),
                        row: cell.row,
                        rows: grid.rows(),
                    },
                });
            }
        }
        let in_zone = stage_places.in_zone_of(group);
        if let Some((_, inside)) = &in_zone {
            let excluded = stage.zone_group_assignment(group.id);
            for capability in inside {
                if excluded.is_some_and(|zone| zone.excluded.contains(&capability.id)) {
                    continue;
                }
                members.push(CompiledGroupMember {
                    instance_index: index_of(capability.id)?,
                    grid_position: GridPosition::ONLY,
                });
            }
        }
        let scene_dmx = (group.group_type() == GroupType::Scene).then(|| match grid {
            Some(grid) => scene_dmx(group, grid),
            None => SceneDmx::default(),
        });
        groups.insert(
            group.id,
            CompiledGroup {
                members,
                zone_box: in_zone.map(|(zone_box, _)| zone_box),
                motion_stretch,
                scene_dmx,
            },
        );
    }
    Ok(groups)
}

/// In the order of the grid and of the group's scenes.
fn scene_dmx(group: &Group, grid: &GroupGrid) -> SceneDmx {
    let scenes = group.scenes();
    let values = grid
        .instances()
        .flat_map(|(_, instance_id)| {
            scenes
                .iter()
                .map(move |scene| grid.scene_dmx(instance_id, scene.id))
        })
        .collect();
    SceneDmx::new(scenes.len(), values)
}
