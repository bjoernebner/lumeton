//! What the UI offers to build effects from.

use super::control_node::ControlKind;
use super::place_node::PLACE_NODE;
use super::{Effect, EffectType, PinValue};
use crate::model::mode::{Axis, Direction, Form, HoldsKind};
use crate::node::ResultDefinition;
use crate::node::{InputDefinition, NodeCategory, PinRule, definitions};
use crate::value::{GradientStop, GradientStops, Seed, Value, ValueKind};
use serde::Serialize;
use strum::VariantArray;
use ts_rs::TS;

/// A pin as the UI sees it. Without `assign`, its default, it only takes a wire. `hue` marks a
/// percent that the UI shows as a color and in degrees.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PalettePin {
    pub name: &'static str,
    pub label: &'static str,
    pub kind: ValueKind,
    pub hue: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub assign: Option<PinValue>,
}

impl PalettePin {
    fn new(name: &'static str, label: &'static str, rule: PinRule, default: Value) -> Self {
        Self {
            name,
            label,
            kind: rule.kind,
            hue: rule.hue,
            assign: rule.takes_value.then(|| PinValue::of(default)).flatten(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub(crate) struct PaletteNode {
    #[serde(rename = "type")]
    pub type_name: &'static str,
    pub label: &'static str,
    pub category: NodeCategory,
    pub description: &'static str,
    pub pins: Vec<PalettePin>,
    pub results: Vec<ResultDefinition>,
    /// The Seed a new node starts with, for node types with randomness.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub seed: Option<Seed>,
    /// The stops a new Gradient starts with.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional, as = "Option<Vec<GradientStop>>")]
    pub stops: Option<GradientStops>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PaletteGradient {
    pub min_stops: usize,
    pub max_stops: usize,
}

/// The Output. Every effect has exactly one, so it is not among the nodes to add.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub(crate) struct PaletteOutput {
    pub description: &'static str,
    pub types: Vec<PaletteOutputPins>,
}

#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub(crate) struct PaletteOutputPins {
    #[serde(rename = "type")]
    pub effect_type: EffectType,
    pub pins: Vec<PalettePin>,
}

/// The Place. Every effect has exactly one, so it is not among the nodes to add. Its form decides
/// its results.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub(crate) struct PalettePlace {
    #[serde(rename = "type")]
    pub type_name: &'static str,
    pub description: &'static str,
    pub forms: Vec<PaletteForm>,
    /// In menu order.
    pub axes: Vec<PaletteAxis>,
    /// In menu order.
    pub directions: Vec<PaletteDirection>,
}

#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PaletteForm {
    pub form: Form,
    pub results: Vec<ResultDefinition>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, TS)]
pub(crate) struct PaletteAxis {
    pub axis: Axis,
    pub source: HoldsKind,
    /// The axis in its place when the group changes between grid and zone.
    pub counterpart: Axis,
    pub description: &'static str,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, TS)]
pub(crate) struct PaletteDirection {
    pub direction: Direction,
    pub label: &'static str,
    pub description: &'static str,
}

/// The Control. It has parameters instead of pins, so it is not among the node types. `kinds` is in
/// menu order.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PaletteControl {
    pub description: &'static str,
    pub kinds: Vec<PaletteControlKind>,
    /// The most parameters the Controls of an effect may have together.
    pub max_parameters: usize,
}

/// One kind of Control: the parameters a new one takes and what it gives the graph.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub(crate) struct PaletteControlKind {
    pub kind: ControlKind,
    /// The name as shown (`Beat Cycle`).
    pub label: &'static str,
    pub description: &'static str,
    pub parameters: Vec<PaletteParameter>,
    pub results: Vec<ResultDefinition>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, TS)]
pub(crate) struct PaletteParameter {
    pub name: &'static str,
    pub default: PinValue,
}

/// In palette order, category by category.
pub(crate) fn palette() -> Vec<PaletteNode> {
    definitions()
        .iter()
        .map(|definition| PaletteNode {
            type_name: definition.type_name,
            label: definition.label,
            category: definition.category,
            description: definition.description,
            pins: definition.inputs.iter().map(palette_pin).collect(),
            results: definition.results.clone(),
            seed: definition.seed,
            stops: definition.stops,
        })
        .collect()
}

pub(crate) fn palette_output() -> PaletteOutput {
    PaletteOutput {
        description: "What the effect gives each fixture, as its kind says: a dim level, the hue \
            and saturation of a color, or pan and tilt with 50 % in the middle. While no pin has a \
            wire, the effect leaves the light to the tracks above.",
        types: EffectType::VARIANTS
            .iter()
            .copied()
            .map(|effect_type| PaletteOutputPins {
                effect_type,
                pins: effect_type
                    .output_pins()
                    .iter()
                    .map(|pin| PalettePin::new(pin.name, pin.label, pin.rule, pin.default))
                    .collect(),
            })
            .collect(),
    }
}

pub(crate) fn palette_place() -> PalettePlace {
    PalettePlace {
        type_name: PLACE_NODE,
        description: "What the effect reads from each light, as its form says: nothing for a \
            point, x for a line, x and y for an area, each from 0 to 1 and with its index, which \
            light of how many the light is along it. The mode of a clip picks the axis of each and the direction it runs.",
        forms: Form::VARIANTS
            .iter()
            .copied()
            .map(|form| PaletteForm {
                form,
                results: form.results().to_vec(),
            })
            .collect(),
        axes: Axis::VARIANTS
            .iter()
            .copied()
            .map(|axis| PaletteAxis {
                axis,
                source: axis.source(),
                counterpart: axis.on(match axis.source() {
                    HoldsKind::Grid => HoldsKind::Zone,
                    HoldsKind::Zone => HoldsKind::Grid,
                }),
                description: axis.description(),
            })
            .collect(),
        directions: Direction::VARIANTS
            .iter()
            .copied()
            .map(|direction| PaletteDirection {
                direction,
                label: direction.label(),
                description: direction.description(),
            })
            .collect(),
    }
}

pub(crate) fn palette_control() -> PaletteControl {
    PaletteControl {
        description: "One parameter, a color two, that each clip that plays the effect sets \
            itself. An effect has eight places for parameters.",
        kinds: ControlKind::VARIANTS
            .iter()
            .map(|kind| PaletteControlKind {
                kind: *kind,
                label: kind.label(),
                description: kind.description(),
                parameters: kind
                    .fresh_parameters()
                    .into_iter()
                    .map(|(name, default)| PaletteParameter { name, default })
                    .collect(),
                results: kind.results().to_vec(),
            })
            .collect(),
        max_parameters: Effect::MAX_PARAMETERS,
    }
}

pub(crate) fn palette_gradient() -> PaletteGradient {
    PaletteGradient {
        min_stops: GradientStops::MIN,
        max_stops: GradientStops::MAX,
    }
}

fn palette_pin(input: &InputDefinition) -> PalettePin {
    PalettePin::new(input.name, input.label, input.rule, input.default)
}

#[cfg(test)]
mod tests {
    use super::{palette, palette_control, palette_output};

    use crate::value::ValueKind;
    use std::collections::HashSet;

    #[test]
    fn the_palette_lists_each_category_in_one_run() {
        let mut finished = HashSet::new();
        let mut current = None;
        for node in palette() {
            if current != Some(node.category) {
                assert!(
                    finished.insert(node.category),
                    "{} out of its category",
                    node.type_name
                );
                current = Some(node.category);
            }
        }
    }

    #[test]
    fn pins_and_results_that_mean_a_hue_say_so() {
        let nodes = palette();
        let node = |type_name: &str| nodes.iter().find(|node| node.type_name == type_name);
        let color_mix = node("ColorMix").unwrap();
        let hue_pins: Vec<_> = color_mix.pins.iter().filter(|pin| pin.hue).collect();
        assert_eq!(
            hue_pins.iter().map(|pin| pin.name).collect::<Vec<_>>(),
            ["aHue", "bHue"]
        );
        let hue_results: Vec<_> = color_mix.results.iter().map(|result| result.hue).collect();
        assert_eq!(hue_results, [true, false]);
        let gradient = node("Gradient").unwrap();
        let results: Vec<_> = gradient
            .results
            .iter()
            .map(|result| (result.name, result.kind, result.hue))
            .collect();
        assert_eq!(
            results,
            [
                ("hue", ValueKind::Percent, true),
                ("saturation", ValueKind::Percent, false),
            ]
        );
    }

    #[test]
    fn wires_carry_only_a_percent_a_step_or_the_index_of_a_light() {
        let mut carried = HashSet::new();
        for node in palette() {
            carried.extend(node.results.iter().map(|result| result.kind));
            carried.extend(node.pins.iter().map(|pin| pin.kind));
        }
        let control = palette_control();
        carried.extend(
            control
                .kinds
                .iter()
                .flat_map(|kind| &kind.results)
                .map(|result| result.kind),
        );
        let output = palette_output();
        carried.extend(
            output
                .types
                .iter()
                .flat_map(|entry| &entry.pins)
                .map(|pin| pin.kind),
        );
        assert_eq!(
            carried,
            HashSet::from([ValueKind::Percent, ValueKind::Step, ValueKind::LightIndex])
        );
    }
}
