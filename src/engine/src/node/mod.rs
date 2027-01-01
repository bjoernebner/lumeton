//! Effect node types. Each is defined once, with its inputs, its results and how it computes them.
//! The effect model, the catalog and the compiler all read these definitions.

mod arithmetic;
mod color;
mod compare;
mod context;
pub(crate) mod cycle;
mod evaluate;
mod noise;
pub(crate) mod place;
mod shape;
pub(crate) mod temperature;

pub(crate) use context::{ClockPosition, LightPlace, NodeContext};
pub(crate) use evaluate::{Evaluate, NodeInputs, NodeResults, ValueSource};

use crate::value::{GradientStops, Percent, Seed, TypedValue, Value, ValueKind};
use serde::Serialize;
use std::sync::LazyLock;
use ts_rs::TS;

pub(crate) struct NodeDefinition {
    pub type_name: &'static str,
    /// The name in the UI (`Phase Shift`); files keep `type_name`.
    pub label: &'static str,
    pub category: NodeCategory,
    /// For the node inspector.
    pub description: &'static str,
    pub inputs: Vec<InputDefinition>,
    pub results: Vec<ResultDefinition>,
    /// The Seed a new node starts with. A setting, not a pin: evaluation reads it after the inputs.
    pub seed: Option<Seed>,
    /// The stops a new Gradient starts with. A setting like the Seed, read after the inputs.
    pub stops: Option<GradientStops>,
    pub evaluate: Evaluate,
}

impl NodeDefinition {
    fn new(
        type_name: &'static str,
        label: &'static str,
        category: NodeCategory,
        description: &'static str,
        inputs: Vec<InputDefinition>,
        results: Vec<ResultDefinition>,
        evaluate: Evaluate,
    ) -> Self {
        Self {
            type_name,
            label,
            category,
            description,
            inputs,
            results,
            seed: None,
            stops: None,
            evaluate,
        }
    }

    fn seeded(self) -> Self {
        Self {
            seed: Some(Seed::new(0)),
            ..self
        }
    }

    fn with_stops(self) -> Self {
        Self {
            stops: Some(GradientStops::hue_circle()),
            ..self
        }
    }
}

impl PartialEq for NodeDefinition {
    fn eq(&self, other: &Self) -> bool {
        self.type_name == other.type_name
    }
}

impl std::fmt::Debug for NodeDefinition {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(self.type_name)
    }
}

/// In the order of the palette.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub(crate) enum NodeCategory {
    /// The place of a light.
    Space,
    /// A shape over a phase.
    Wave,
    Math,
    Color,
}

pub(crate) struct InputDefinition {
    pub name: &'static str,
    pub label: &'static str,
    pub rule: PinRule,
    /// The value without a wire. For a wire-only input it is just a filler: the effect gives no
    /// light until the wire arrives.
    pub default: Value,
}

/// One result of a node, of a Control or of the Place.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[ts(rename = "PaletteResult")]
pub(crate) struct ResultDefinition {
    pub name: &'static str,
    pub label: &'static str,
    pub kind: ValueKind,
    /// The percent is a hue, one turn from 0 to 1.
    pub hue: bool,
}

impl ResultDefinition {
    pub(crate) const fn new(name: &'static str, label: &'static str, kind: ValueKind) -> Self {
        Self {
            name,
            label,
            kind,
            hue: false,
        }
    }

    pub(crate) const fn hue(name: &'static str, label: &'static str) -> Self {
        Self {
            name,
            label,
            kind: ValueKind::Percent,
            hue: true,
        }
    }
}

/// What a pin accepts: values of one kind, as a wire or as a fixed value. The index of a light only
/// comes by wire. `hue` makes the UI show the percent in degrees.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct PinRule {
    pub kind: ValueKind,
    pub takes_value: bool,
    pub hue: bool,
}

impl PinRule {
    pub(crate) const fn value_or_wire(kind: ValueKind) -> Self {
        Self {
            kind,
            takes_value: true,
            hue: false,
        }
    }

    pub(crate) const fn wire_only(kind: ValueKind) -> Self {
        Self {
            kind,
            takes_value: false,
            hue: false,
        }
    }

    pub(crate) const fn hue() -> Self {
        Self {
            kind: ValueKind::Percent,
            takes_value: true,
            hue: true,
        }
    }

    pub(crate) fn check_value(self, pin: &str, value: Value) -> Result<(), PinError> {
        if !self.takes_value {
            return Err(PinError::WireOnly {
                pin: pin.to_string(),
            });
        }
        self.check_kind(pin, value.kind())
    }

    /// A wire converts nothing, so only the pin's own kind fits. Note values and milliseconds belong
    /// to Controls and never travel on a wire.
    pub(crate) fn check_wire(self, pin: &str, source: ValueKind) -> Result<(), PinError> {
        self.check_kind(pin, source)
    }

    fn check_kind(self, pin: &str, found: ValueKind) -> Result<(), PinError> {
        if found == self.kind {
            Ok(())
        } else {
            Err(PinError::KindMismatch {
                pin: pin.to_string(),
                expected: self.kind,
                found,
            })
        }
    }
}

#[derive(Clone, Debug, PartialEq, thiserror::Error)]
pub enum PinError {
    #[error("Pin `{pin}` takes {expected:?}, not {found:?}.")]
    KindMismatch {
        pin: String,
        expected: ValueKind,
        found: ValueKind,
    },
    #[error("Pin `{pin}` takes only a wire.")]
    WireOnly { pin: String },
}

fn input<T: TypedValue>(name: &'static str, label: &'static str, default: T) -> InputDefinition {
    InputDefinition {
        name,
        label,
        rule: PinRule::value_or_wire(T::KIND),
        default: default.into(),
    }
}

/// `T::default()` only fills the pin until the wire arrives.
fn wire_input<T: TypedValue + Default>(name: &'static str, label: &'static str) -> InputDefinition {
    InputDefinition {
        name,
        label,
        rule: PinRule::wire_only(T::KIND),
        default: T::default().into(),
    }
}

fn hue_input(name: &'static str, label: &'static str, default: Percent) -> InputDefinition {
    InputDefinition {
        name,
        label,
        rule: PinRule::hue(),
        default: default.into(),
    }
}

fn result<T: TypedValue>(name: &'static str, label: &'static str) -> ResultDefinition {
    ResultDefinition::new(name, label, T::KIND)
}

/// In the order of the node palette. Place and Control are not here: the model keeps them on their
/// own.
static DEFINITIONS: LazyLock<Vec<NodeDefinition>> = LazyLock::new(|| {
    vec![
        place::angle(),
        place::radius(),
        place::spread(),
        place::chase_window(),
        place::chase_step(),
        shape::sine(),
        shape::triangle(),
        shape::square(),
        noise::random(),
        noise::random_step(),
        noise::perlin_noise(),
        arithmetic::multiply(),
        arithmetic::minimum(),
        arithmetic::maximum(),
        arithmetic::invert(),
        arithmetic::clamp(),
        arithmetic::mix(),
        arithmetic::map(),
        arithmetic::curve(),
        arithmetic::offset(),
        arithmetic::phase_shift(),
        arithmetic::phase_repeat(),
        arithmetic::quantize(),
        shape::window(),
        compare::less_than(),
        compare::greater_than(),
        color::color_mix(),
        color::gradient(),
    ]
});

pub(crate) fn definitions() -> &'static [NodeDefinition] {
    &DEFINITIONS
}

pub(crate) fn definition(type_name: &str) -> Option<&'static NodeDefinition> {
    definitions()
        .iter()
        .find(|definition| definition.type_name == type_name)
}

#[cfg(test)]
mod tests {
    use super::definitions;
    use crate::node::NodeResults;
    use std::collections::HashSet;

    #[test]
    fn every_node_type_has_a_unique_name_camel_case_pins_and_fits_its_results() {
        let mut names = HashSet::new();
        for definition in definitions() {
            assert!(
                names.insert(definition.type_name),
                "{}",
                definition.type_name
            );
            assert!(definition.results.len() <= NodeResults::CAPACITY);
            let names = definition.inputs.iter().map(|input| input.name);
            for name in names.chain(definition.results.iter().map(|result| result.name)) {
                let camel_case = name.starts_with(|first: char| first.is_ascii_lowercase())
                    && name.chars().all(|letter| letter.is_ascii_alphanumeric());
                assert!(
                    camel_case,
                    "{}: pin {name} is not camelCase",
                    definition.type_name
                );
            }
            for input in &definition.inputs {
                assert_eq!(input.default.kind(), input.rule.kind, "{}", input.name);
            }
        }
    }
}
