use crate::model::StageBox;
use crate::runtime::at;
use crate::runtime::motion::MotionStretch;
use crate::value::DmxValue;

/// The column and row in the grid of a group, both from 0.
#[derive(Clone, Copy)]
pub(crate) struct GridPosition {
    pub column: u32,
    pub columns: u32,
    pub row: u32,
    pub rows: u32,
}

impl GridPosition {
    /// For a group without a grid.
    pub(crate) const ONLY: Self = Self {
        column: 0,
        columns: 1,
        row: 0,
        rows: 1,
    };
}

#[derive(Clone)]
pub(crate) struct CompiledGroupMember {
    pub instance_index: usize,
    pub grid_position: GridPosition,
}

#[derive(Clone)]
pub(crate) struct CompiledGroup {
    pub members: Vec<CompiledGroupMember>,
    /// The box of the group's zone, by which clips and mask measure the members. `None` for a grid.
    pub zone_box: Option<StageBox>,
    /// Only used by Motion groups.
    pub motion_stretch: MotionStretch,
    /// `None` for any type but Scene.
    pub scene_dmx: Option<SceneDmx>,
}

/// The DMX value of every member for every scene of a Scene group, laid out for a plain lookup in
/// the tick.
#[derive(Clone, Default)]
pub(crate) struct SceneDmx {
    scene_count: usize,
    /// Member by member, one entry per scene. `None` where nothing is assigned.
    values: Vec<Option<DmxValue>>,
}

impl SceneDmx {
    /// `values` holds `scene_count` entries per member.
    pub(crate) fn new(scene_count: usize, values: Vec<Option<DmxValue>>) -> Self {
        Self {
            scene_count,
            values,
        }
    }

    /// `None` when nothing is assigned; the member then sends nothing.
    pub(crate) fn value(&self, member: usize, scene: usize) -> Option<DmxValue> {
        if scene >= self.scene_count {
            return None;
        }
        *at(&self.values, member * self.scene_count + scene)?
    }
}
