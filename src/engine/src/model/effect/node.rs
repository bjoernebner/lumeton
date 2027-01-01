use std::collections::HashMap;

use super::EffectError;
use super::control_node::{self, ControlNode};
use super::pin::{Pin, Wire};
use super::place_node::{self, PlaceNode};
use crate::node::{
    Evaluate, InputDefinition, NodeDefinition, PinRule, ResultDefinition, definition, place,
};
use crate::value::{GradientStops, Seed, Value, ValueKind};
use uuid::Uuid;

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Node(NodeKind);

#[derive(Clone, Debug, PartialEq)]
pub(super) enum NodeKind {
    /// A node type of [`crate::node`].
    Defined(DefinedNode),
    Control(ControlNode),
    Place(PlaceNode),
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct DefinedNode {
    definition: &'static NodeDefinition,
    /// One pin per definition input, in the same order.
    pins: Vec<Pin>,
    seed: Option<Seed>,
    stops: Option<GradientStops>,
}

impl Node {
    /// A node with its defaults. For a Control and the Place see [`Self::control`] and
    /// [`Self::place`].
    pub(crate) fn new(type_name: &str) -> Result<Self, EffectError> {
        if type_name == control_node::CONTROL {
            return Err(EffectError::ControlWithoutSettings);
        }
        if type_name == place_node::PLACE_NODE {
            return Err(EffectError::PlaceWithoutSettings);
        }
        let definition = definition(type_name)
            .ok_or_else(|| EffectError::UnknownNodeType(type_name.to_string()))?;
        let pins = definition
            .inputs
            .iter()
            .map(|input| Pin::assigned(input.default))
            .collect();
        Ok(Self(NodeKind::Defined(DefinedNode {
            definition,
            pins,
            seed: definition.seed,
            stops: definition.stops,
        })))
    }

    pub(crate) fn control(control: ControlNode) -> Self {
        Self(NodeKind::Control(control))
    }

    pub(crate) fn place(place: PlaceNode) -> Self {
        Self(NodeKind::Place(place))
    }

    pub(crate) fn as_control(&self) -> Option<&ControlNode> {
        match &self.0 {
            NodeKind::Control(control) => Some(control),
            _ => None,
        }
    }

    pub(crate) fn as_place(&self) -> Option<&PlaceNode> {
        match &self.0 {
            NodeKind::Place(place) => Some(place),
            _ => None,
        }
    }

    /// `None` for node types without randomness.
    pub(crate) fn seed(&self) -> Option<Seed> {
        match &self.0 {
            NodeKind::Defined(node) => node.seed,
            _ => None,
        }
    }

    pub(crate) fn set_seed(&mut self, seed: Seed) -> Result<(), EffectError> {
        let node_type = self.type_name();
        match &mut self.0 {
            NodeKind::Defined(DefinedNode {
                seed: Some(found), ..
            }) => {
                *found = seed;
                Ok(())
            }
            _ => Err(EffectError::NoSeed { node_type }),
        }
    }

    /// `None` for every node but a Gradient.
    pub(crate) fn stops(&self) -> Option<&GradientStops> {
        match &self.0 {
            NodeKind::Defined(node) => node.stops.as_ref(),
            _ => None,
        }
    }

    pub(crate) fn set_stops(&mut self, stops: GradientStops) -> Result<(), EffectError> {
        let node_type = self.type_name();
        match &mut self.0 {
            NodeKind::Defined(DefinedNode {
                stops: Some(found), ..
            }) => {
                *found = stops;
                Ok(())
            }
            _ => Err(EffectError::NoStops { node_type }),
        }
    }

    pub(crate) fn type_name(&self) -> &'static str {
        match &self.0 {
            NodeKind::Defined(node) => node.definition.type_name,
            NodeKind::Control(_) => control_node::CONTROL,
            NodeKind::Place(_) => place_node::PLACE_NODE,
        }
    }

    /// Computes the results from the inputs: first [`Self::pins`], then [`Self::setting_inputs`].
    /// The compiler reads the value of a Control from the clip instead, and converts it with
    /// `ControlKind::conversion`.
    pub(crate) fn evaluate(&self) -> Evaluate {
        match &self.0 {
            NodeKind::Defined(node) => node.definition.evaluate,
            NodeKind::Control(_) => |_, _| None,
            NodeKind::Place(_) => place::light_place,
        }
    }

    /// The settings that evaluation reads after the pins: the Seed, or position, hue and saturation
    /// of each gradient stop.
    pub(crate) fn setting_inputs(&self) -> Vec<Value> {
        match &self.0 {
            NodeKind::Defined(node) => {
                let stops = node.stops.iter().flat_map(|stops| stops.as_slice());
                node.seed
                    .map(Value::Seed)
                    .into_iter()
                    .chain(stops.flat_map(|stop| {
                        let color = stop.color();
                        [stop.position(), color.hue(), color.saturation()].map(Value::Percent)
                    }))
                    .collect()
            }
            NodeKind::Control(_) | NodeKind::Place(_) => Vec::new(),
        }
    }

    fn inputs(&self) -> &'static [InputDefinition] {
        match &self.0 {
            NodeKind::Defined(node) => &node.definition.inputs,
            NodeKind::Control(_) | NodeKind::Place(_) => &[],
        }
    }

    /// In the order evaluation computes them.
    pub(crate) fn results(&self) -> &'static [ResultDefinition] {
        match &self.0 {
            NodeKind::Defined(node) => &node.definition.results,
            NodeKind::Control(control) => control.results(),
            NodeKind::Place(place) => place.form().results(),
        }
    }

    fn input(&self, pin: &str) -> Result<(usize, &'static InputDefinition), EffectError> {
        self.inputs()
            .iter()
            .enumerate()
            .find(|(_, input)| input.name == pin)
            .ok_or_else(|| self.unknown_input(pin))
    }

    pub(crate) fn result(
        &self,
        result: &str,
    ) -> Result<(usize, &'static ResultDefinition), EffectError> {
        self.results()
            .iter()
            .enumerate()
            .find(|(_, found)| found.name == result)
            .ok_or_else(|| EffectError::UnknownResult {
                node_type: self.type_name(),
                result: result.to_string(),
            })
    }

    pub(crate) fn set_value(&mut self, pin: &str, value: Value) -> Result<(), EffectError> {
        let rule = self.input_rule(pin)?;
        self.pin_mut(pin)?.assign(rule, pin, value)
    }

    pub(crate) fn input_rule(&self, pin: &str) -> Result<PinRule, EffectError> {
        Ok(self.input(pin)?.1.rule)
    }

    pub(crate) fn result_kind(&self, result: &str) -> Result<ValueKind, EffectError> {
        Ok(self.result(result)?.1.kind)
    }

    /// In the order evaluation reads them.
    pub(crate) fn pins(&self) -> Vec<(&'static str, &Pin)> {
        match &self.0 {
            NodeKind::Defined(node) => node
                .definition
                .inputs
                .iter()
                .map(|input| input.name)
                .zip(&node.pins)
                .collect(),
            NodeKind::Control(_) | NodeKind::Place(_) => Vec::new(),
        }
    }

    #[cfg(test)]
    pub(super) fn pin(&self, name: &str) -> Result<&Pin, EffectError> {
        self.pins()
            .into_iter()
            .find(|(pin, _)| *pin == name)
            .map(|(_, pin)| pin)
            .ok_or_else(|| self.unknown_input(name))
    }

    pub(super) fn unwire(&mut self, gone: &dyn Fn(&Wire) -> bool) {
        match &mut self.0 {
            NodeKind::Defined(node) => {
                for (input, pin) in node.definition.inputs.iter().zip(&mut node.pins) {
                    if pin.wire().is_some_and(gone) {
                        *pin = Pin::assigned(input.default);
                    }
                }
            }
            NodeKind::Control(_) | NodeKind::Place(_) => {}
        }
    }

    pub(super) fn wires(&self) -> impl Iterator<Item = &Wire> {
        self.pins().into_iter().filter_map(|(_, pin)| pin.wire())
    }

    pub(super) fn connect(
        &mut self,
        pin: &str,
        source: ValueKind,
        wire: Wire,
    ) -> Result<(), EffectError> {
        let rule = self.input_rule(pin)?;
        self.pin_mut(pin)?.connect(rule, pin, source, wire)
    }

    pub(super) fn disconnect(&mut self, pin: &str) -> Result<(), EffectError> {
        let (_, input) = self.input(pin)?;
        let found = self.pin_mut(pin)?;
        if found.wire().is_none() {
            return Err(EffectError::NotWired {
                pin: pin.to_string(),
            });
        }
        *found = Pin::assigned(input.default);
        Ok(())
    }

    pub(super) fn rekey(&mut self, ids: &HashMap<Uuid, Uuid>) {
        match &mut self.0 {
            NodeKind::Defined(node) => {
                for pin in &mut node.pins {
                    pin.rekey(ids);
                }
            }
            NodeKind::Control(control) => control.rekey(ids),
            NodeKind::Place(_) => {}
        }
    }

    fn pin_mut(&mut self, pin: &str) -> Result<&mut Pin, EffectError> {
        let (index, _) = self.input(pin)?;
        let error = self.unknown_input(pin);
        let found = match &mut self.0 {
            NodeKind::Defined(node) => node.pins.get_mut(index),
            NodeKind::Control(_) | NodeKind::Place(_) => None,
        };
        found.ok_or(error)
    }

    fn unknown_input(&self, pin: &str) -> EffectError {
        EffectError::UnknownInput {
            node_type: self.type_name(),
            pin: pin.to_string(),
        }
    }
}
