use crate::node::PinError;
use crate::value::GradientError;
use uuid::Uuid;

#[derive(Clone, Debug, PartialEq, thiserror::Error)]
pub enum EffectError {
    #[error("Node type `{0}` is unknown.")]
    UnknownNodeType(String),
    #[error("Node {0} does not exist.")]
    NodeNotFound(Uuid),
    #[error("Node id {0} is used more than once.")]
    NodeIdTaken(Uuid),
    #[error("{node_type} has no input `{pin}`.")]
    UnknownInput {
        node_type: &'static str,
        pin: String,
    },
    #[error("{node_type} has no result `{result}`.")]
    UnknownResult {
        node_type: &'static str,
        result: String,
    },
    #[error(transparent)]
    Pin(#[from] PinError),
    #[error("Pin `{pin}` has no wire to take off.")]
    NotWired { pin: String },
    #[error("Wiring node {node} this way would close a loop.")]
    WireLoop { node: Uuid },
    #[error("A Control needs its `control` settings: its kind, name and default.")]
    ControlWithoutSettings,
    #[error("A {kind} control takes `{takes}` as its default.")]
    ControlDefault {
        /// The kind of the Control as shown (`Motion`).
        kind: &'static str,
        /// The unit as files write it (`percent`).
        takes: &'static str,
    },
    #[error(
        "A {kind} control has {takes} {noun}; a color has two, its hue and its saturation, every other kind one.",
        noun = if *takes == 1 { "parameter" } else { "parameters" }
    )]
    ControlParameterCount {
        /// The kind of the Control as shown (`Motion`).
        kind: &'static str,
        takes: usize,
    },
    #[error("Only a Control has `control` settings, not {node_type}.")]
    SettingsOnNonControl { node_type: String },
    #[error("A Place needs its form.")]
    PlaceWithoutSettings,
    #[error("Only a Place has a form, not {node_type}.")]
    SettingsOnNonPlace { node_type: String },
    #[error("An effect has exactly one Place, not {count}.")]
    PlaceCount { count: usize },
    #[error("The Place stays: every effect has exactly one.")]
    PlaceNotRemovable,
    #[error("The Place has a label; it is named by what it is.")]
    LabelOnPlace,
    #[error("No nodes to remove.")]
    NoNodesToRemove,
    #[error("Effect name is empty.")]
    EmptyName,
    #[error("{kind} needs {}, {}.", places_needed(.needed), places_left(.left))]
    NoPlaceForControl {
        /// The kind of the Control as shown (`Color`).
        kind: &'static str,
        needed: usize,
        left: usize,
    },
    #[error("Parameter id {0} is taken twice in this effect.")]
    ParameterIdTaken(Uuid),
    #[error("Parameter name is empty.")]
    EmptyParameterName,
    #[error("{node_type} has no Seed; only Random, Random Step and Perlin Noise have one.")]
    NoSeed { node_type: &'static str },
    #[error("{node_type} needs its Seed.")]
    NoSeedGiven { node_type: &'static str },
    #[error("{node_type} has no stops; only a Gradient has them.")]
    NoStops { node_type: &'static str },
    #[error("{node_type} needs its stops.")]
    NoStopsGiven { node_type: &'static str },
    #[error(transparent)]
    Gradient(#[from] GradientError),
    #[error("Editor position is not finite.")]
    PositionNotFinite,
    #[error("{node_type} {node} has a position; the graph shows it in its control rail.")]
    RailNodeWithPosition { node: Uuid, node_type: &'static str },
    #[error("Node {0} has no position.")]
    NodeWithoutPosition(Uuid),
    #[error("Control {0} has a label; a Control has its own name.")]
    LabelOnControl(Uuid),
    #[error("Node {0} has an empty label; leave the label out instead.")]
    EmptyLabel(Uuid),
}

/// One place per parameter.
fn places_needed(needed: &usize) -> String {
    match needed {
        1 => "one place".to_string(),
        2 => "two places".to_string(),
        more => format!("{more} places"),
    }
}

fn places_left(left: &usize) -> String {
    match left {
        0 => "none is left".to_string(),
        1 => "one is left".to_string(),
        more => format!("{more} are left"),
    }
}
