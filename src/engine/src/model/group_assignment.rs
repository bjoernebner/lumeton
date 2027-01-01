use crate::model::mode::HoldsKind;
use crate::value::DmxValue;
use imbl::Vector;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use ts_rs::TS;
use uuid::Uuid;

/// What a motion group turns round on one stage. It adapts the show to a venue whose heads hang
/// differently, so it is part of the show setup. Each motion mapping has its own switches.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct MotionInvert {
    /// Only with `fullTravel`.
    pub pan: bool,
    /// Only with `fullTravel`.
    pub tilt: bool,
    /// Only with `realDegrees`: mirrors the direction in the room at the horizontal, so left, right,
    /// front and back stay.
    #[serde(default)]
    pub up_down: bool,
}

impl MotionInvert {
    pub(crate) const NONE: Self = Self {
        pan: false,
        tilt: false,
        up_down: false,
    };
}

/// What one stage sets for a group: the cells of its grid, or the changes to its zone. A group
/// without any setting has no assignment.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "holds", rename_all = "camelCase")]
pub(crate) enum GroupAssignment {
    Grid(GroupGrid),
    Zone(ZoneGroupAssignment),
}

/// The changes one stage makes to a group that holds a zone. Without any the assignment is left
/// out.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct ZoneGroupAssignment {
    pub group_id: Uuid,
    /// Capabilities in the zone that the group leaves out here, in the order they were excluded.
    #[serde(default, skip_serializing_if = "Vector::is_empty")]
    #[ts(optional, as = "Option<Vec<Uuid>>")]
    pub excluded: Vector<Uuid>,
    /// Only on a motion group, and only when it turns something round.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub invert: Option<MotionInvert>,
}

impl ZoneGroupAssignment {
    /// Whether the assignment sets anything. If not, it is not stored.
    pub(crate) fn says_something(&self) -> bool {
        !self.excluded.is_empty() || self.invert.is_some()
    }
}

impl GroupAssignment {
    pub(crate) fn group_id(&self) -> Uuid {
        match self {
            Self::Grid(grid) => grid.group_id,
            Self::Zone(zone) => zone.group_id,
        }
    }

    pub(crate) fn source(&self) -> HoldsKind {
        match self {
            Self::Grid(_) => HoldsKind::Grid,
            Self::Zone(_) => HoldsKind::Zone,
        }
    }

    pub(crate) fn grid(&self) -> Option<&GroupGrid> {
        match self {
            Self::Grid(grid) => Some(grid),
            Self::Zone(_) => None,
        }
    }

    pub(crate) fn grid_mut(&mut self) -> Option<&mut GroupGrid> {
        match self {
            Self::Grid(grid) => Some(grid),
            Self::Zone(_) => None,
        }
    }

    pub(crate) fn zone(&self) -> Option<&ZoneGroupAssignment> {
        match self {
            Self::Grid(_) => None,
            Self::Zone(zone) => Some(zone),
        }
    }

    pub(crate) fn invert(&self) -> Option<MotionInvert> {
        match self {
            Self::Grid(grid) => grid.invert,
            Self::Zone(zone) => zone.invert,
        }
    }

    pub(crate) fn invert_mut(&mut self) -> &mut Option<MotionInvert> {
        match self {
            Self::Grid(grid) => &mut grid.invert,
            Self::Zone(zone) => &mut zone.invert,
        }
    }

    /// The assignment for a copied stage: `copies` maps old instances to new ones.
    pub(crate) fn with_copies(&self, copies: &std::collections::HashMap<Uuid, Uuid>) -> Self {
        match self {
            Self::Grid(grid) => Self::Grid(grid.with_copies(copies)),
            Self::Zone(zone) => Self::Zone(ZoneGroupAssignment {
                excluded: zone
                    .excluded
                    .iter()
                    .map(|id| copies.get(id).copied().unwrap_or(*id))
                    .collect(),
                ..zone.clone()
            }),
        }
    }

    /// The assignment without removed instances. Their cells stay empty. `None` when nothing is
    /// left to set.
    pub(crate) fn without_instances(
        self,
        removed: &std::collections::HashSet<Uuid>,
    ) -> Option<Self> {
        match self {
            Self::Grid(grid) => {
                let grid = grid.without_instances(removed);
                let holds_any = grid.instances().next().is_some();
                holds_any.then_some(Self::Grid(grid))
            }
            Self::Zone(mut zone) => {
                zone.excluded.retain(|id| !removed.contains(id));
                zone.says_something().then_some(Self::Zone(zone))
            }
        }
    }
}

/// The grid of a group on one stage: `columns` × `rows` cells in reading order, each with a
/// capability instance or empty. Empty cells count, so an effect sees the same column and row
/// whatever is patched.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", try_from = "StoredGroupGrid")]
pub(crate) struct GroupGrid {
    pub group_id: Uuid,
    columns: u32,
    rows: u32,
    #[ts(as = "Vec<Option<Uuid>>")]
    cells: Vector<Option<Uuid>>,
    /// Only on a motion group, and only when it turns something round.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub invert: Option<MotionInvert>,
    /// Only on a Scene group. Without an entry a capability sends nothing for a scene.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    #[ts(optional, as = "Option<SceneAssignments>")]
    pub scene_assignments: SceneAssignments,
}

/// The DMX value per capability instance and scene id. It goes into the coarse byte, with the fine
/// bytes at 0, and may lie outside the range of the capability. It is set per fixture, because two
/// fixtures of one type may carry different gobos.
pub(super) type SceneAssignments = BTreeMap<Uuid, BTreeMap<Uuid, DmxValue>>;

/// The stored form, before the size is checked.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct StoredGroupGrid {
    group_id: Uuid,
    columns: u32,
    rows: u32,
    cells: Vec<Option<Uuid>>,
    #[serde(default)]
    invert: Option<MotionInvert>,
    #[serde(default)]
    scene_assignments: SceneAssignments,
}

impl TryFrom<StoredGroupGrid> for GroupGrid {
    type Error = GroupGridError;

    fn try_from(stored: StoredGroupGrid) -> Result<Self, GroupGridError> {
        let mut grid = Self::new(stored.group_id, stored.columns, stored.rows, stored.cells)?;
        grid.invert = stored.invert;
        grid.scene_assignments = stored.scene_assignments;
        Ok(grid)
    }
}

/// Counted from the top left.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GridCell {
    pub column: u32,
    pub row: u32,
}

impl GroupGrid {
    /// As many one-channel capabilities as a universe has room for.
    pub(crate) const MAX_CELLS: usize = 512;

    pub(crate) fn new(
        group_id: Uuid,
        columns: u32,
        rows: u32,
        cells: impl IntoIterator<Item = Option<Uuid>>,
    ) -> Result<Self, GroupGridError> {
        let size = Self::cell_count(columns, rows)?;
        let cells: Vector<Option<Uuid>> = cells.into_iter().collect();
        if cells.len() != size {
            return Err(GroupGridError::CellCount {
                expected: size,
                found: cells.len(),
            });
        }
        Ok(Self {
            group_id,
            columns,
            rows,
            cells,
            invert: None,
            scene_assignments: SceneAssignments::new(),
        })
    }

    fn cell_count(columns: u32, rows: u32) -> Result<usize, GroupGridError> {
        let size = usize::try_from(u64::from(columns) * u64::from(rows)).unwrap_or(usize::MAX);
        if size == 0 || size > Self::MAX_CELLS {
            return Err(GroupGridError::Size { columns, rows });
        }
        Ok(size)
    }

    pub(crate) fn columns(&self) -> u32 {
        self.columns
    }

    pub(crate) fn rows(&self) -> u32 {
        self.rows
    }

    #[cfg(test)]
    pub(crate) fn cells(&self) -> &Vector<Option<Uuid>> {
        &self.cells
    }

    /// In reading order.
    pub(crate) fn instances(&self) -> impl Iterator<Item = (GridCell, Uuid)> + '_ {
        let columns = self.columns as usize;
        self.cells
            .iter()
            .enumerate()
            .filter_map(move |(index, cell)| {
                let instance_id = (*cell)?;
                let cell = GridCell {
                    column: u32::try_from(index % columns).ok()?,
                    row: u32::try_from(index / columns).ok()?,
                };
                Some((cell, instance_id))
            })
    }

    pub(crate) fn contains(&self, instance_id: Uuid) -> bool {
        self.cells.contains(&Some(instance_id))
    }

    pub(crate) fn scene_dmx(&self, instance_id: Uuid, scene_id: Uuid) -> Option<DmxValue> {
        self.scene_assignments
            .get(&instance_id)?
            .get(&scene_id)
            .copied()
    }

    pub(crate) fn drop_scenes(&mut self, scene_ids: &[Uuid]) {
        for by_scene in self.scene_assignments.values_mut() {
            by_scene.retain(|scene_id, _| !scene_ids.contains(scene_id));
        }
        self.scene_assignments
            .retain(|_, by_scene| !by_scene.is_empty());
    }

    /// Puts `ids` into the empty cells from `start` on. An id the group already has keeps its cell.
    /// When the cells run out, a single row gets more columns and several rows get more rows.
    pub(crate) fn place(&mut self, start: usize, ids: &[Uuid]) -> Result<(), GroupGridError> {
        if start >= self.cells.len() {
            return Err(GroupGridError::NoCell(start));
        }
        let mut cells: Vec<Option<Uuid>> = self.cells.iter().copied().collect();
        let mut free = start;
        for id in ids {
            if cells.contains(&Some(*id)) {
                continue;
            }
            while cells.get(free).is_some_and(Option::is_some) {
                free += 1;
            }
            match cells.get_mut(free) {
                Some(cell) => *cell = Some(*id),
                None => cells.push(Some(*id)),
            }
        }
        let size = |count: usize| u32::try_from(count).unwrap_or(u32::MAX);
        let (columns, rows) = if self.rows == 1 {
            (size(cells.len()), 1)
        } else {
            let rows = cells.len().div_ceil(self.columns as usize);
            cells.resize(rows * self.columns as usize, None);
            (self.columns, size(rows))
        };
        let grown = Self::new(self.group_id, columns, rows, cells)?;
        self.columns = grown.columns;
        self.rows = grown.rows;
        self.cells = grown.cells;
        Ok(())
    }

    /// The grid at a new size. Every cell keeps its column and row, and only empty columns and rows
    /// can go.
    pub(crate) fn resized(&self, columns: u32, rows: u32) -> Result<Self, GroupGridError> {
        Self::cell_count(columns, rows)?;
        let mut cut = self
            .instances()
            .filter(|(cell, _)| cell.column >= columns || cell.row >= rows);
        if let Some((first, instance)) = cut.next() {
            return Err(GroupGridError::Cut {
                columns,
                rows,
                instance,
                first,
                more: cut.count(),
            });
        }
        let at = |column: u32, row: u32| {
            if column >= self.columns || row >= self.rows {
                return None;
            }
            let index = u64::from(row) * u64::from(self.columns) + u64::from(column);
            usize::try_from(index)
                .ok()
                .and_then(|index| self.cells.get(index).copied().flatten())
        };
        let cells = (0..rows).flat_map(|row| (0..columns).map(move |column| at(column, row)));
        let mut resized = Self::new(self.group_id, columns, rows, cells)?;
        resized.invert = self.invert;
        resized.scene_assignments = self.scene_assignments.clone();
        Ok(resized)
    }

    /// The grid for a copied stage: `copies` maps old instances to new ones.
    pub(crate) fn with_copies(&self, copies: &std::collections::HashMap<Uuid, Uuid>) -> Self {
        let cells = self
            .cells
            .iter()
            .map(|cell| cell.map(|id| copies.get(&id).copied().unwrap_or(id)))
            .collect();
        let scene_assignments = self
            .scene_assignments
            .iter()
            .map(|(id, by_scene)| (copies.get(id).copied().unwrap_or(*id), by_scene.clone()))
            .collect();
        Self {
            cells,
            scene_assignments,
            ..self.clone()
        }
    }

    /// Empties the cells of removed instances. The grid keeps its size.
    pub(crate) fn without_instances(mut self, drop: &std::collections::HashSet<Uuid>) -> Self {
        if drop.is_empty() {
            return self;
        }
        self.cells = self
            .cells
            .into_iter()
            .map(|cell| cell.filter(|id| !drop.contains(id)))
            .collect();
        self.scene_assignments.retain(|id, _| !drop.contains(id));
        self
    }
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum GroupGridError {
    #[error("A group grid of {columns} × {rows} cells needs 1 to {max} cells.", max = GroupGrid::MAX_CELLS)]
    Size { columns: u32, rows: u32 },
    #[error("The grid has {expected} cells, but lists {found}.")]
    CellCount { expected: usize, found: usize },
    #[error("The grid has no cell {0}.")]
    NoCell(usize),
    #[error(
        "A grid of {columns} × {rows} cells would cut {instance} in column {column}, row {row}{others}; only empty columns and rows can go.",
        column = .first.column + 1,
        row = .first.row + 1,
        others = others_cut(*.more),
    )]
    Cut {
        columns: u32,
        rows: u32,
        /// The instance in `first`, by which the client finds the fixture.
        instance: Uuid,
        /// The first held cell outside the new size, in reading order.
        first: GridCell,
        /// How many more held cells lie outside.
        more: usize,
    },
}

fn others_cut(more: usize) -> String {
    if more == 0 {
        String::new()
    } else {
        format!(" and {more} more")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(number: u128) -> Uuid {
        Uuid::from_u128(number)
    }

    fn group(cells: &[Option<u128>]) -> GroupGrid {
        let count = cells.len() as u32;
        GroupGrid::new(Uuid::nil(), count, 1, cells.iter().map(|cell| cell.map(id))).unwrap()
    }

    fn cells(group: &GroupGrid) -> Vec<Option<Uuid>> {
        group.cells().iter().copied().collect()
    }

    #[test]
    fn placed_capabilities_fill_the_empty_cells_from_the_start_and_keep_the_cell_they_have() {
        let mut placed = group(&[Some(1), None, Some(2), None, None]);
        placed.place(2, &[id(1), id(3)]).unwrap();
        assert_eq!(
            cells(&placed),
            vec![Some(id(1)), None, Some(id(2)), Some(id(3)), None]
        );
        assert_eq!(placed.place(5, &[id(4)]), Err(GroupGridError::NoCell(5)));
    }

    #[test]
    fn what_finds_no_empty_cell_goes_on_at_the_end() {
        let mut row = group(&[Some(1), None]);
        row.place(0, &[id(2), id(3), id(4)]).unwrap();
        assert_eq!((row.columns(), row.rows()), (4, 1));
        assert_eq!(cells(&row), [1, 2, 3, 4].map(|number| Some(id(number))));

        let two_rows = [Some(id(1)), Some(id(2)), Some(id(3)), None];
        let mut rows = GroupGrid::new(Uuid::nil(), 2, 2, two_rows).unwrap();
        rows.place(0, &[id(4), id(5)]).unwrap();
        assert_eq!((rows.columns(), rows.rows()), (2, 3));
        assert_eq!(cells(&rows)[3..], [Some(id(4)), Some(id(5)), None]);

        let all: Vec<Uuid> = (1..=GroupGrid::MAX_CELLS as u128 + 1).map(id).collect();
        assert!(matches!(
            rows.place(0, &all),
            Err(GroupGridError::Size { .. })
        ));
        assert_eq!(rows.rows(), 3, "a refused place changes nothing");
    }

    #[test]
    fn instances_know_their_column_and_row() {
        let grid = GroupGrid::new(
            Uuid::nil(),
            3,
            2,
            [Some(id(1)), None, None, None, Some(id(2)), None],
        )
        .unwrap();
        let instances: Vec<(u32, u32, Uuid)> = grid
            .instances()
            .map(|(cell, instance_id)| (cell.column, cell.row, instance_id))
            .collect();
        assert_eq!(instances, vec![(0, 0, id(1)), (1, 1, id(2))]);
    }

    #[test]
    fn an_assignment_is_written_as_holds_grid_or_zone_with_the_group() {
        let zone = GroupAssignment::Zone(ZoneGroupAssignment {
            group_id: id(1),
            excluded: Vector::unit(id(5)),
            invert: None,
        });
        let stored = serde_json::to_value(&zone).unwrap();
        assert_eq!(
            stored,
            serde_json::json!({ "holds": "zone", "groupId": id(1), "excluded": [id(5)] })
        );
        assert_eq!(
            serde_json::from_value::<GroupAssignment>(stored).unwrap(),
            zone
        );
        let grid = GroupAssignment::Grid(group(&[Some(2), None]));
        let stored = serde_json::to_value(&grid).unwrap();
        assert_eq!(stored["holds"], "grid");
        assert_eq!(stored["columns"], 2);
        assert_eq!(
            serde_json::from_value::<GroupAssignment>(stored).unwrap(),
            grid
        );
        let read = |json: serde_json::Value| serde_json::from_value::<GroupAssignment>(json);
        assert!(
            read(serde_json::json!({ "holds": "zone", "groupId": id(1), "columns": 1 })).is_err()
        );
        assert!(read(serde_json::json!({ "holds": "grid", "groupId": id(1) })).is_err());
        assert!(read(serde_json::json!({ "groupId": id(1) })).is_err());
    }

    #[test]
    fn what_a_stage_assigns_stays_with_its_capability_and_goes_with_it() {
        let dmx = |value| DmxValue::new(value);
        let stored = format!(
            r#"{{"groupId":"{nil}","columns":2,"rows":1,"cells":["{a}","{b}"],
                "sceneAssignments":{{"{a}":{{"{stars}":40,"{calm}":80}},"{b}":{{"{stars}":12}}}}}}"#,
            nil = Uuid::nil(),
            a = id(1),
            b = id(2),
            stars = id(7),
            calm = id(8),
        );
        let mut grid: GroupGrid = serde_json::from_str(&stored).unwrap();
        assert_eq!(grid.scene_dmx(id(1), id(8)), Some(dmx(80)));
        assert_eq!(grid.scene_dmx(id(2), id(8)), None);
        let written = serde_json::to_value(&grid).unwrap();
        assert_eq!(
            written["sceneAssignments"][id(2).to_string()][id(7).to_string()],
            12
        );
        assert!(
            serde_json::to_value(group(&[Some(1)]))
                .unwrap()
                .get("sceneAssignments")
                .is_none()
        );
        // A capability that moves keeps its values.
        grid.place(0, &[id(2)]).unwrap();
        assert_eq!(grid.scene_dmx(id(2), id(7)), Some(dmx(12)));
        let copies = std::collections::HashMap::from([(id(1), id(11)), (id(2), id(12))]);
        let copy = grid.with_copies(&copies);
        assert_eq!(copy.scene_dmx(id(12), id(7)), Some(dmx(12)));
        assert_eq!(copy.scene_dmx(id(2), id(7)), None);
        grid.drop_scenes(&[id(7)]);
        assert_eq!(grid.scene_dmx(id(1), id(7)), None);
        assert_eq!(grid.scene_dmx(id(1), id(8)), Some(dmx(80)));
        assert!(!grid.scene_assignments.contains_key(&id(2)));
        let left = grid.without_instances(&std::collections::HashSet::from([id(1)]));
        assert!(left.scene_assignments.is_empty());
    }

    #[test]
    fn an_assignment_forgets_capabilities_that_go_and_goes_once_it_says_nothing() {
        let gone = std::collections::HashSet::from([id(5)]);
        let zone = |excluded: &[u128], invert| {
            GroupAssignment::Zone(ZoneGroupAssignment {
                group_id: id(1),
                excluded: excluded.iter().map(|number| id(*number)).collect(),
                invert,
            })
        };
        assert_eq!(
            zone(&[5, 6], None).without_instances(&gone),
            Some(zone(&[6], None))
        );
        assert_eq!(zone(&[5], None).without_instances(&gone), None);
        let turned = Some(MotionInvert {
            pan: true,
            ..MotionInvert::NONE
        });
        assert_eq!(
            zone(&[5], turned).without_instances(&gone),
            Some(zone(&[], turned))
        );
        let grid = GroupAssignment::Grid(group(&[Some(5), None]));
        assert_eq!(grid.without_instances(&gone), None);
    }

    #[test]
    fn a_resized_grid_keeps_every_cell_at_its_column_and_row() {
        let mut grid = GroupGrid::new(
            Uuid::nil(),
            2,
            2,
            [Some(id(1)), None, Some(id(2)), Some(id(3))],
        )
        .unwrap();
        grid.scene_assignments
            .insert(id(1), BTreeMap::from([(id(7), DmxValue::new(40))]));
        grid.invert = Some(MotionInvert {
            pan: true,
            ..MotionInvert::NONE
        });
        let grown = grid.resized(3, 3).unwrap();
        assert_eq!((grown.columns(), grown.rows()), (3, 3));
        assert_eq!(
            cells(&grown),
            vec![
                Some(id(1)),
                None,
                None,
                Some(id(2)),
                Some(id(3)),
                None,
                None,
                None,
                None
            ]
        );
        assert_eq!(grown.scene_dmx(id(1), id(7)), Some(DmxValue::new(40)));
        assert_eq!(grown.invert, grid.invert);
        assert_eq!(
            grown.resized(2, 2).unwrap(),
            grid,
            "empty columns and rows go"
        );
    }

    #[test]
    fn a_size_that_would_cut_a_held_cell_is_refused() {
        let grid = GroupGrid::new(
            Uuid::nil(),
            3,
            2,
            [None, None, Some(id(1)), None, Some(id(2)), Some(id(3))],
        )
        .unwrap();
        let cut = grid.resized(2, 2).unwrap_err();
        assert_eq!(
            cut,
            GroupGridError::Cut {
                columns: 2,
                rows: 2,
                instance: id(1),
                first: GridCell { column: 2, row: 0 },
                more: 1,
            }
        );
        assert_eq!(
            cut.to_string(),
            format!(
                "A grid of 2 × 2 cells would cut {} in column 3, row 1 and 1 more; only empty columns and rows can go.",
                id(1)
            )
        );
        assert!(matches!(
            grid.resized(0, 2),
            Err(GroupGridError::Size { .. })
        ));
        assert!(matches!(
            grid.resized(256, 3),
            Err(GroupGridError::Size { .. })
        ));
        let row = group(&[Some(1), None, Some(2)]);
        assert_eq!(
            row.resized(2, 1).unwrap_err().to_string(),
            format!(
                "A grid of 2 × 1 cells would cut {} in column 3, row 1; only empty columns and rows can go.",
                id(2)
            )
        );
        let row = group(&[Some(1), None, None]);
        assert_eq!(cells(&row.resized(1, 1).unwrap()), vec![Some(id(1))]);
    }

    #[test]
    fn a_grid_needs_one_cell_per_place() {
        let new =
            |columns, rows, count| GroupGrid::new(Uuid::nil(), columns, rows, vec![None; count]);
        assert_eq!(
            new(0, 1, 0),
            Err(GroupGridError::Size {
                columns: 0,
                rows: 1
            })
        );
        assert_eq!(
            new(2, 2, 3),
            Err(GroupGridError::CellCount {
                expected: 4,
                found: 3
            })
        );
        assert!(new(512, 2, 1024).is_err());
    }
}
