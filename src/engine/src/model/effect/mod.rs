//! An effect: a graph of nodes that gives each light its value. The node types are defined in
//! `crate::node`; here are the nodes of one effect, their wires and their rules. `stored` is the
//! form of files and messages, `palette` what the UI offers.

mod control_node;
mod edit;
mod error;
mod missing_pin;
mod node;
mod palette;
mod pin;
mod place_node;
mod stored;

use crate::model::NewId;
use std::collections::{HashMap, HashSet};

use imbl::Vector;
use serde::{Deserialize, Serialize};

#[cfg(test)]
pub(crate) use control_node::ControlKind;
pub(crate) use control_node::{ControlNode, Parameter};
pub(crate) use edit::{EffectEdit, PinAddress};
pub(crate) use error::EffectError;
pub(crate) use missing_pin::MissingPin;
pub(crate) use node::Node;
pub(crate) use palette::{
    PaletteControl, PaletteGradient, PaletteNode, PaletteOutput, PalettePlace, palette,
    palette_control, palette_gradient, palette_output, palette_place,
};
pub(crate) use pin::PinValue;
pub(crate) use pin::{Pin, PinSource, Wire};
pub(crate) use place_node::PlaceNode;
pub(crate) use stored::EffectFile;

use crate::model::clip_parameter::ClipParameter;
use crate::model::mode::Form;
use crate::node::PinRule;
use crate::value::{Percent, Value, ValueKind};
use ts_rs::TS;
use uuid::Uuid;

/// What an effect drives, fixed when it is created. Its Output has the pins of this type.
#[derive(strum::VariantArray, Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum EffectType {
    Dim,
    Color,
    Motion,
    Generic,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct OutputPin {
    pub name: &'static str,
    pub label: &'static str,
    pub rule: PinRule,
    pub default: Value,
}

impl OutputPin {
    const fn level(name: &'static str, label: &'static str, default: Percent) -> Self {
        Self {
            name,
            label,
            rule: PinRule::value_or_wire(ValueKind::Percent),
            default: Value::Percent(default),
        }
    }
}

const DIM_PINS: [OutputPin; 1] = [OutputPin::level("level", "Level", Percent::ONE)];
const COLOR_PINS: [OutputPin; 2] = [
    OutputPin {
        name: "hue",
        label: "Hue",
        rule: PinRule::hue(),
        default: Value::Percent(Percent::ZERO),
    },
    OutputPin::level("saturation", "Sat", Percent::ONE),
];
const MOTION_PINS: [OutputPin; 2] = [
    OutputPin::level("pan", "Pan", Percent::HALF),
    OutputPin::level("tilt", "Tilt", Percent::HALF),
];
const GENERIC_PINS: [OutputPin; 1] = [OutputPin::level("level", "Level", Percent::ZERO)];

impl EffectType {
    /// Every pin is a percent. For Motion 0.5 is the middle, for Generic the percent runs over each
    /// capability's range.
    pub(crate) fn output_pins(self) -> &'static [OutputPin] {
        match self {
            Self::Dim => &DIM_PINS,
            Self::Color => &COLOR_PINS,
            Self::Motion => &MOTION_PINS,
            Self::Generic => &GENERIC_PINS,
        }
    }

    fn output_pin(self, pin: &str) -> Result<(usize, &'static OutputPin), EffectError> {
        self.output_pins()
            .iter()
            .enumerate()
            .find(|(_, found)| found.name == pin)
            .ok_or_else(|| unknown_output(pin))
    }
}

/// The name of the Output in errors.
const OUTPUT: &str = "Output";

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub(crate) struct EditorPosition {
    pub x: f64,
    pub y: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct PlacedNode {
    pub id: Uuid,
    /// Where the card sits on the canvas. `None` for the Place and the Controls, which the graph
    /// shows in its rail.
    pub position: Option<EditorPosition>,
    /// The name the user gave the node. A Control has its own name instead.
    pub label: Option<String>,
    pub node: Node,
}

/// Files and messages carry the stored form.
#[derive(Clone, Debug, PartialEq, TS)]
#[ts(as = "stored::StoredEffect")]
pub struct Effect {
    pub id: Uuid,
    pub name: String,
    pub description: String,
    /// The order of the Controls is also that of a clip's parameters and curves.
    nodes: Vector<PlacedNode>,
    effect_type: EffectType,
    /// One pin per [`EffectType::output_pins`], in the same order.
    output: Vec<Pin>,
}

impl Effect {
    /// The most parameters the Controls of an effect may have. The frame thread keeps the values of
    /// a clip in an array of this length.
    pub(crate) const MAX_PARAMETERS: usize = 8;

    /// Its Place has no axes and its Output no wire.
    #[cfg(test)]
    pub(crate) fn new(id: Uuid, name: String, effect_type: EffectType) -> Self {
        let mut effect = Self::without_nodes(id, name, effect_type);
        effect.push_node(PlacedNode {
            id: Uuid::new_v4(),
            position: None,
            label: None,
            node: Node::place(PlaceNode::new(Form::Point)),
        });
        effect
    }

    /// For reading a stored effect, whose nodes bring the Place.
    fn without_nodes(id: Uuid, name: String, effect_type: EffectType) -> Self {
        Self {
            id,
            name,
            description: String::new(),
            effect_type,
            nodes: Vector::new(),
            output: effect_type
                .output_pins()
                .iter()
                .map(|pin| Pin::assigned(pin.default))
                .collect(),
        }
    }

    /// Every checked effect has exactly one.
    pub(crate) fn place(&self) -> Option<(Uuid, &PlaceNode)> {
        self.nodes
            .iter()
            .find_map(|placed| Some((placed.id, placed.node.as_place()?)))
    }

    pub(crate) fn form(&self) -> Form {
        self.place().map_or(Form::Point, |(_, place)| place.form())
    }

    pub(crate) fn effect_type(&self) -> EffectType {
        self.effect_type
    }

    pub(crate) fn nodes(&self) -> &Vector<PlacedNode> {
        &self.nodes
    }

    pub(crate) fn node(&self, id: Uuid) -> Result<&Node, EffectError> {
        self.nodes
            .iter()
            .find(|placed| placed.id == id)
            .map(|placed| &placed.node)
            .ok_or(EffectError::NodeNotFound(id))
    }

    /// In the order of the nodes.
    pub(crate) fn parameters(&self) -> impl Iterator<Item = &Parameter> {
        self.controls().flat_map(ControlNode::parameters)
    }

    /// The clip parameters of a new clip, by parameter id.
    pub(crate) fn clip_parameters(&self) -> Vec<(Uuid, ClipParameter)> {
        self.parameters()
            .map(|parameter| (parameter.id, parameter.fresh_clip_parameter()))
            .collect()
    }

    /// The values the effect preview plays.
    pub(crate) fn parameter_start_values(&self) -> Vec<Value> {
        self.parameters().map(Parameter::start_value).collect()
    }

    /// The fixed parameter values of a clip, for its preview. A parameter the clip lacks has its
    /// default.
    pub(crate) fn parameter_values_of_clip(
        &self,
        clip_parameters: &imbl::HashMap<Uuid, ClipParameter>,
    ) -> Vec<Value> {
        self.parameters()
            .map(|parameter| {
                clip_parameters
                    .get(&parameter.id)
                    .map(ClipParameter::fixed_value)
                    .map_or_else(|| parameter.start_value(), Value::from)
            })
            .collect()
    }

    pub(crate) fn push_node(&mut self, node: PlacedNode) {
        self.nodes.push_back(node);
    }

    /// The effect as `id`, with new node and parameter ids; wires follow them.
    pub(crate) fn with_fresh_ids(mut self, id: Uuid, new_id: NewId) -> Self {
        let nodes = self.nodes.iter().map(|placed| placed.id);
        let ids: HashMap<Uuid, Uuid> = nodes
            .chain(self.parameters().map(|parameter| parameter.id))
            .map(|id| (id, new_id()))
            .collect();
        self.id = id;
        for placed in self.nodes.iter_mut() {
            if let Some(id) = ids.get(&placed.id) {
                placed.id = *id;
            }
            placed.node.rekey(&ids);
        }
        for pin in &mut self.output {
            pin.rekey(&ids);
        }
        self
    }

    /// In the order of [`EffectType::output_pins`].
    pub(crate) fn output_pins(&self) -> Vec<(&'static str, &Pin)> {
        self.effect_type
            .output_pins()
            .iter()
            .map(|pin| pin.name)
            .zip(&self.output)
            .collect()
    }

    pub(crate) fn output_rule(&self, pin: &str) -> Result<PinRule, EffectError> {
        Ok(self.effect_type.output_pin(pin)?.1.rule)
    }

    /// Whether a wire reaches the Output and every input that needs a wire has one. Without that
    /// the effect leaves the fixtures alone.
    pub(crate) fn gives_light(&self) -> bool {
        self.output_has_a_wire() && self.unwired_needed_inputs().next().is_none()
    }

    fn output_has_a_wire(&self) -> bool {
        self.output.iter().any(|pin| pin.wire().is_some())
    }

    /// The value applies while the pin has no wire.
    pub(crate) fn set_output_value(&mut self, pin: &str, value: Value) -> Result<(), EffectError> {
        let rule = self.output_rule(pin)?;
        self.output_pin_mut(pin)?.assign(rule, pin, value)
    }

    pub(crate) fn set_output_wire(
        &mut self,
        pin: &str,
        source: Uuid,
        result: &str,
    ) -> Result<(), EffectError> {
        let source_kind = self.node(source)?.result_kind(result)?;
        let wire = Wire {
            node: source,
            result: result.to_string(),
        };
        let rule = self.output_rule(pin)?;
        self.output_pin_mut(pin)?
            .connect(rule, pin, source_kind, wire)
    }

    fn output_pin_mut(&mut self, pin: &str) -> Result<&mut Pin, EffectError> {
        let (index, _) = self.effect_type.output_pin(pin)?;
        self.output
            .get_mut(index)
            .ok_or_else(|| unknown_output(pin))
    }

    /// Wires input `pin` of `node` to `result` of `source`.
    pub(crate) fn set_wire(
        &mut self,
        node: Uuid,
        pin: &str,
        source: Uuid,
        result: &str,
    ) -> Result<(), EffectError> {
        let source_kind = self.node(source)?.result_kind(result)?;
        if self.depends_on(source, node) {
            return Err(EffectError::WireLoop { node });
        }
        let wire = Wire {
            node: source,
            result: result.to_string(),
        };
        self.node_mut(node)?.connect(pin, source_kind, wire)
    }

    pub(crate) fn check(&self) -> Result<(), EffectError> {
        if self.name.trim().is_empty() {
            return Err(EffectError::EmptyName);
        }
        self.check_graph()
    }

    /// Every rule but the one for the name, which an effect file does not hold.
    fn check_graph(&self) -> Result<(), EffectError> {
        let mut ids = HashSet::new();
        let mut places = 0;
        for placed in &self.nodes {
            let is_place = placed.node.as_place().is_some();
            if is_place {
                places += 1;
                if placed.label.is_some() {
                    return Err(EffectError::LabelOnPlace);
                }
            }
            let in_rail = is_place || placed.node.as_control().is_some();
            match (placed.position, in_rail) {
                (Some(position), false) if !position.x.is_finite() || !position.y.is_finite() => {
                    return Err(EffectError::PositionNotFinite);
                }
                (Some(_), false) | (None, true) => {}
                (Some(_), true) => {
                    return Err(EffectError::RailNodeWithPosition {
                        node: placed.id,
                        node_type: placed.node.type_name(),
                    });
                }
                (None, false) => return Err(EffectError::NodeWithoutPosition(placed.id)),
            }
            match (&placed.label, placed.node.as_control()) {
                (Some(_), Some(_)) => return Err(EffectError::LabelOnControl(placed.id)),
                (Some(label), None) if label.trim().is_empty() => {
                    return Err(EffectError::EmptyLabel(placed.id));
                }
                _ => {}
            }
            if !ids.insert(placed.id) {
                return Err(EffectError::NodeIdTaken(placed.id));
            }
        }
        if places != 1 {
            return Err(EffectError::PlaceCount { count: places });
        }
        self.check_controls()
    }

    /// Checks that the parameters fit into `MAX_PARAMETERS` and that no two share an id.
    fn check_controls(&self) -> Result<(), EffectError> {
        let mut ids = HashSet::new();
        for control in self.controls() {
            let parameters = control.parameters();
            let left = Self::MAX_PARAMETERS.saturating_sub(ids.len());
            if parameters.len() > left {
                return Err(EffectError::NoPlaceForControl {
                    kind: control.kind().label(),
                    needed: parameters.len(),
                    left,
                });
            }
            for parameter in parameters {
                if !ids.insert(parameter.id) {
                    return Err(EffectError::ParameterIdTaken(parameter.id));
                }
            }
        }
        Ok(())
    }

    /// In the order of the nodes.
    fn controls(&self) -> impl Iterator<Item = &ControlNode> {
        self.nodes
            .iter()
            .filter_map(|placed| placed.node.as_control())
    }

    /// Whether `start` is `node` or takes a value from it, directly or through other nodes.
    fn depends_on(&self, start: Uuid, node: Uuid) -> bool {
        let mut open = vec![start];
        let mut seen = HashSet::new();
        while let Some(current) = open.pop() {
            if current == node {
                return true;
            }
            if !seen.insert(current) {
                continue;
            }
            if let Ok(found) = self.node(current) {
                open.extend(found.wires().map(|wire| wire.node));
            }
        }
        false
    }

    fn node_mut(&mut self, id: Uuid) -> Result<&mut Node, EffectError> {
        self.nodes
            .iter_mut()
            .find(|placed| placed.id == id)
            .map(|placed| &mut placed.node)
            .ok_or(EffectError::NodeNotFound(id))
    }
}

fn unknown_output(pin: &str) -> EffectError {
    EffectError::UnknownInput {
        node_type: OUTPUT,
        pin: pin.to_string(),
    }
}

#[cfg(test)]
impl Effect {
    /// Adds a Control as the only one, wired straight to the first Output pin. Its parameter has
    /// the same id.
    pub(crate) fn with_output_control(mut self, id: Uuid, name: &str, default: PinValue) -> Self {
        let control = ControlNode::holding(id, name, default);
        self.push_node(PlacedNode {
            id,
            position: None,
            label: None,
            node: Node::control(control),
        });
        let pin = self.effect_type.output_pins()[0].name;
        self.set_output_wire(pin, id, "out").expect("wire");
        self
    }
}
