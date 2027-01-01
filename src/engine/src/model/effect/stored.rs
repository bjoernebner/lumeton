//! Effects in files and messages: a flat node list with named pins. It is read by replaying it
//! through the editing API, so a stored effect obeys the same rules as one built in the editor.

use super::PinValue;
use super::control_node::ControlKind;
use crate::model::{
    ControlNode, EditorPosition, Effect, EffectError, EffectType, Form, Node, Parameter, Pin,
    PinSource, PlaceNode, PlacedNode, Wire,
};
use crate::value::{GradientStop, GradientStops, Seed};
use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::collections::BTreeMap;
use ts_rs::TS;
use uuid::Uuid;

impl Serialize for Effect {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        StoredEffect::from(self).serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for Effect {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        StoredEffect::deserialize(deserializer)?
            .into_effect()
            .map_err(D::Error::custom)
    }
}

#[derive(Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(rename = "Effect")]
pub(crate) struct StoredEffect {
    id: Uuid,
    name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    description: Option<String>,
    #[serde(rename = "type")]
    effect_type: EffectType,
    nodes: Vec<StoredNode>,
    /// The pins of the Output by name. A missing pin keeps its default.
    output: BTreeMap<String, StoredPin>,
}

/// The content of an effect file. It has neither id nor name, because the place and the name of the
/// file say both.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "StoredEffectFile", into = "StoredEffectFile")]
pub(crate) struct EffectFile(Effect);

impl EffectFile {
    pub(crate) fn of(effect: Effect) -> Self {
        Self(Effect {
            id: Uuid::nil(),
            name: String::new(),
            ..effect
        })
    }

    pub(crate) fn effect_type(&self) -> EffectType {
        self.0.effect_type()
    }

    pub(crate) fn form(&self) -> Form {
        self.0.form()
    }

    pub(crate) fn description(&self) -> &str {
        &self.0.description
    }

    pub(crate) fn into_effect(self, id: Uuid, name: String) -> Effect {
        Effect { id, name, ..self.0 }
    }
}

impl TryFrom<StoredEffectFile> for EffectFile {
    type Error = StoredEffectError;

    fn try_from(stored: StoredEffectFile) -> Result<Self, StoredEffectError> {
        let effect = stored.into_effect(Uuid::nil(), String::new())?;
        effect.check_graph().map_err(StoredEffectError::Graph)?;
        Ok(Self(effect))
    }
}

impl From<EffectFile> for StoredEffectFile {
    fn from(file: EffectFile) -> Self {
        Self::from(&file.0)
    }
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct StoredEffectFile {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    description: Option<String>,
    #[serde(rename = "type")]
    effect_type: EffectType,
    nodes: Vec<StoredNode>,
    output: BTreeMap<String, StoredPin>,
}

#[derive(Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(rename = "EffectNode")]
struct StoredNode {
    id: Uuid,
    #[serde(rename = "type")]
    type_name: String,
    /// Every node but a Control and the Place has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    position: Option<EditorPosition>,
    /// A Control has its name in `control`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    label: Option<String>,
    /// A Control must have it, no other node may.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    control: Option<StoredControl>,
    /// The Place must have it, no other node may.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    place: Option<StoredPlace>,
    /// Node types with randomness must have it, no other node may.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    seed: Option<Seed>,
    /// A Gradient must have them, no other node may.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    stops: Option<Vec<GradientStop>>,
    /// A missing pin keeps the node's default.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pins: BTreeMap<String, StoredPin>,
}

/// Exactly one source per pin: `{"assign": …}` or `{"wire": …}`.
#[derive(Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(rename = "PinSource")]
enum StoredPin {
    Assign(PinValue),
    Wire(Wire),
}

/// A Control: its kind and its parameters, one for every kind but a color, which has hue and
/// saturation.
#[derive(Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(rename = "ControlSettings")]
struct StoredControl {
    kind: ControlKind,
    parameters: Vec<StoredParameter>,
}

/// Clip parameters go by this id.
#[derive(Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(rename = "Parameter")]
struct StoredParameter {
    id: Uuid,
    name: String,
    default: PinValue,
}

impl StoredControl {
    fn into_control(self) -> Result<ControlNode, EffectError> {
        let parameters = self.parameters.into_iter().map(Parameter::from).collect();
        ControlNode::new(self.kind, parameters)
    }
}

impl From<&ControlNode> for StoredControl {
    fn from(control: &ControlNode) -> Self {
        Self {
            kind: control.kind(),
            parameters: control.parameters().iter().map(Into::into).collect(),
        }
    }
}

impl From<StoredParameter> for Parameter {
    fn from(parameter: StoredParameter) -> Self {
        Self::new(parameter.id, parameter.name, parameter.default)
    }
}

impl From<&Parameter> for StoredParameter {
    fn from(parameter: &Parameter) -> Self {
        Self {
            id: parameter.id,
            name: parameter.name.clone(),
            default: parameter.default,
        }
    }
}

#[derive(Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(rename = "PlaceSettings")]
struct StoredPlace {
    form: Form,
}

#[derive(Debug, thiserror::Error)]
enum StoredEffectError {
    #[error("node {node}: {error}")]
    Node { node: Uuid, error: EffectError },
    #[error("node {node}, pin {pin}: {error}")]
    Wire {
        node: Uuid,
        pin: String,
        error: EffectError,
    },
    #[error("output, pin {pin}: {error}")]
    Output { pin: String, error: EffectError },
    #[error(transparent)]
    Graph(EffectError),
}

impl StoredEffect {
    fn into_effect(self) -> Result<Effect, StoredEffectError> {
        let content = StoredEffectFile {
            description: self.description,
            effect_type: self.effect_type,
            nodes: self.nodes,
            output: self.output,
        };
        let effect = content.into_effect(self.id, self.name)?;
        effect.check().map_err(StoredEffectError::Graph)?;
        Ok(effect)
    }
}

impl StoredEffectFile {
    /// Not checked as a whole yet.
    fn into_effect(self, id: Uuid, name: String) -> Result<Effect, StoredEffectError> {
        let mut effect = Effect::without_nodes(id, name, self.effect_type);
        effect.description = self.description.unwrap_or_default();
        let mut wires = Vec::new();
        for stored in self.nodes {
            let node = stored.id;
            let (placed, pending) = stored
                .into_placed()
                .map_err(|error| StoredEffectError::Node { node, error })?;
            wires.extend(pending.into_iter().map(|(pin, wire)| (node, pin, wire)));
            effect.push_node(placed);
        }
        for (node, pin, wire) in wires {
            if let Err(error) = effect.set_wire(node, &pin, wire.node, &wire.result) {
                return Err(StoredEffectError::Wire { node, pin, error });
            }
        }
        for (pin, stored) in self.output {
            let applied = match stored {
                StoredPin::Assign(value) => effect.set_output_value(&pin, value.into()),
                StoredPin::Wire(wire) => effect.set_output_wire(&pin, wire.node, &wire.result),
            };
            if let Err(error) = applied {
                return Err(StoredEffectError::Output { pin, error });
            }
        }
        Ok(effect)
    }
}

/// Wires into a node's pins by pin name, connected once all nodes exist.
type PinWires = Vec<(String, Wire)>;

impl StoredNode {
    fn into_placed(self) -> Result<(PlacedNode, PinWires), EffectError> {
        let mut node = match (self.control, self.place) {
            (Some(control), None) => {
                let node = Node::control(control.into_control()?);
                if self.type_name != node.type_name() {
                    return Err(EffectError::SettingsOnNonControl {
                        node_type: self.type_name,
                    });
                }
                node
            }
            (None, Some(place)) => {
                let node = Node::place(PlaceNode::new(place.form));
                if self.type_name != node.type_name() {
                    return Err(EffectError::SettingsOnNonPlace {
                        node_type: self.type_name,
                    });
                }
                node
            }
            (Some(_), Some(_)) => {
                return Err(EffectError::SettingsOnNonPlace {
                    node_type: self.type_name,
                });
            }
            (None, None) => Node::new(&self.type_name)?,
        };
        match self.seed {
            Some(seed) => node.set_seed(seed)?,
            None if node.seed().is_some() => {
                return Err(EffectError::NoSeedGiven {
                    node_type: node.type_name(),
                });
            }
            None => {}
        }
        match self.stops {
            Some(stops) => node.set_stops(GradientStops::new(&stops)?)?,
            None if node.stops().is_some() => {
                return Err(EffectError::NoStopsGiven {
                    node_type: node.type_name(),
                });
            }
            None => {}
        }
        let mut wires = Vec::new();
        for (pin, stored) in self.pins {
            match stored {
                StoredPin::Assign(value) => {
                    node.set_value(&pin, value.into())?;
                }
                StoredPin::Wire(wire) => {
                    node.input_rule(&pin)?;
                    wires.push((pin, wire));
                }
            }
        }
        let placed = PlacedNode {
            id: self.id,
            position: self.position,
            label: self.label,
            node,
        };
        Ok((placed, wires))
    }
}

impl From<&Effect> for StoredEffect {
    fn from(effect: &Effect) -> Self {
        let StoredEffectFile {
            description,
            effect_type,
            nodes,
            output,
        } = effect.into();
        Self {
            id: effect.id,
            name: effect.name.clone(),
            description,
            effect_type,
            nodes,
            output,
        }
    }
}

impl From<&Effect> for StoredEffectFile {
    fn from(effect: &Effect) -> Self {
        let output = effect
            .output_pins()
            .into_iter()
            .filter_map(|(name, pin)| Some((name.to_string(), stored_pin(pin)?)))
            .collect();
        Self {
            description: Some(effect.description.clone()).filter(|text| !text.is_empty()),
            effect_type: effect.effect_type(),
            nodes: effect.nodes().iter().map(StoredNode::from).collect(),
            output,
        }
    }
}

impl From<&PlacedNode> for StoredNode {
    fn from(placed: &PlacedNode) -> Self {
        let node = &placed.node;
        Self {
            id: placed.id,
            type_name: node.type_name().to_string(),
            position: placed.position,
            label: placed.label.clone(),
            control: node.as_control().map(StoredControl::from),
            place: node
                .as_place()
                .map(|place| StoredPlace { form: place.form() }),
            seed: node.seed(),
            stops: node.stops().map(|stops| stops.as_slice().to_vec()),
            pins: node
                .pins()
                .into_iter()
                .filter_map(|(name, pin)| Some((name.to_string(), stored_pin(pin)?)))
                .collect(),
        }
    }
}

/// `None` for values that only travel on wires. Pin rules keep them out of fixed pins.
fn stored_pin(pin: &Pin) -> Option<StoredPin> {
    match pin.source() {
        PinSource::Assign(value) => PinValue::of(*value).map(StoredPin::Assign),
        PinSource::Wire(wire) => Some(StoredPin::Wire(wire.clone())),
    }
}
