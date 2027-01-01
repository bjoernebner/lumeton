use crate::dmx::UniverseNumber;
use crate::model::StagePoint;
use crate::runtime::at;
use crate::runtime::target::{ColorTarget, DimTarget, Target};
use crate::value::Percent;

pub(crate) struct CompiledInstance {
    pub universe: UniverseNumber,
    /// Where the part of the capability sits on the stage.
    pub position: StagePoint,
    pub target: Target,
    /// The last track that plays the instance in this frame, however faint its clip. Among
    /// instances that share a channel, the topmost one gets it.
    pub top_track_index: Option<usize>,
    /// The nearest dimmer channel or On/Off in the part of the capability or above it, by index
    /// into the instances. The FX Chain names it, and the blind mix sets it full.
    pub(crate) light_dimmer: Option<usize>,
}

impl CompiledInstance {
    pub(crate) fn new(universe: UniverseNumber, position: StagePoint, target: Target) -> Self {
        Self {
            universe,
            position,
            target,
            top_track_index: None,
            light_dimmer: None,
        }
    }

    /// The layer that decides who gets a shared channel. A color and its virtual dimmer count as
    /// one, because they write the same channels.
    pub(crate) fn pack_layer(&self, instances: &[CompiledInstance]) -> Option<usize> {
        let dimmer = match &self.target {
            Target::Color(color) => color.linked_virtual_dimmer,
            _ => None,
        };
        let dimmer_track = dimmer
            .and_then(|index| at(instances, index))
            .and_then(|dimmer| dimmer.top_track_index);
        self.top_track_index.max(dimmer_track)
    }
}

/// `None` when the instance at `index` is no Dim.
pub(crate) fn dim_at(instances: &[CompiledInstance], index: usize) -> Option<&DimTarget> {
    match &at(instances, index)?.target {
        Target::Dim(dimmer) => Some(dimmer),
        _ => None,
    }
}

/// The level of the virtual dimmer on `color`, if it has one.
pub(crate) fn virtual_dimmer_of(
    instances: &[CompiledInstance],
    color: &ColorTarget,
) -> Option<Percent> {
    Some(dim_at(instances, color.linked_virtual_dimmer?)?.value())
}
