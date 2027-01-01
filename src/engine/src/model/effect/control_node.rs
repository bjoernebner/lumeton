//! The Control node: values that each clip playing the effect sets itself. A Control has one
//! parameter, a color has two, hue and saturation. A clip keeps its value under the parameter's id.
//!
//! Most kinds hand their parameter to the graph as `out`. A cycle turns its duration into `phase`
//! and `step`, a temperature becomes `hue` and `saturation`.

use std::collections::HashMap;

use super::{EffectError, PinValue};
use crate::model::clip_parameter::ClipParameter;
use crate::node::{Evaluate, ResultDefinition, cycle, temperature};
use crate::value::{Milliseconds, NoteValue, Percent, Step, Value, ValueKind};
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

pub(super) const CONTROL: &str = "Control";

/// In menu order.
#[derive(strum::VariantArray, Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub(crate) enum ControlKind {
    Level,
    Motion,
    Hue,
    Color,
    Temperature,
    Step,
    BeatCycle,
    TimeCycle,
}

impl ControlKind {
    /// The unit as files write it.
    const fn default_unit(self) -> &'static str {
        match self {
            Self::Level | Self::Motion | Self::Hue | Self::Color | Self::Temperature => "percent",
            Self::Step => "step",
            Self::BeatCycle => "noteValue",
            Self::TimeCycle => "milliseconds",
        }
    }

    const fn takes(self, default: PinValue) -> bool {
        matches!(
            (self, default),
            (
                Self::Level | Self::Motion | Self::Hue | Self::Color | Self::Temperature,
                PinValue::Percent(_)
            ) | (Self::Step, PinValue::Step(_))
                | (Self::BeatCycle, PinValue::NoteValue(_))
                | (Self::TimeCycle, PinValue::Milliseconds(_))
        )
    }

    /// The name in the menu.
    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::Level => "Level",
            Self::Motion => "Motion",
            Self::Hue => "Hue",
            Self::Color => "Color",
            Self::Temperature => "Temperature",
            Self::Step => "Step",
            Self::BeatCycle => "Beat Cycle",
            Self::TimeCycle => "Time Cycle",
        }
    }

    pub(super) const fn description(self) -> &'static str {
        match self {
            Self::Level => "A level from 0 to 100 %.",
            Self::Motion => {
                "A level around its middle, for pan and tilt: the middle is home, the knob \
                 turns to either side of it."
            }
            Self::Hue => "A hue, once around the color circle.",
            Self::Color => {
                "A color with two parameters, its hue and its saturation, each with a name of its \
                 own."
            }
            Self::Temperature => {
                "A white from warm to cold, as hue and saturation: warm white at Warm 100 %, \
                 white at Neutral, cold white at Cold 100 %."
            }
            Self::Step => "A whole number from 0, such as the width of a chase.",
            Self::BeatCycle => {
                "Cycles with the song, once per its duration, a note value: phase runs from 0 \
                 to 1 each cycle, step counts the whole cycles so far. Follows tempo changes."
            }
            Self::TimeCycle => {
                "Cycles in clock time, once per its duration in milliseconds, whatever the \
                 tempo: phase runs from 0 to 1 each cycle, step counts the whole cycles so far."
            }
        }
    }

    /// The names and defaults a new Control of the kind starts with.
    pub(super) fn fresh_parameters(self) -> Vec<(&'static str, PinValue)> {
        let hue = PinValue::Percent(Percent::ZERO);
        match self {
            Self::Level => vec![("Level", PinValue::Percent(Percent::ONE))],
            Self::Motion => vec![("Motion", PinValue::Percent(Percent::HALF))],
            Self::Hue => vec![("Hue", hue)],
            Self::Color => vec![("Hue", hue), ("Sat", PinValue::Percent(Percent::ONE))],
            Self::Temperature => vec![("Temperature", PinValue::Percent(Percent::HALF))],
            Self::Step => vec![("Step", PinValue::Step(Step::new(1)))],
            Self::BeatCycle => vec![("Rate", PinValue::NoteValue(NoteValue::new(1, 1)))],
            Self::TimeCycle => vec![("Speed", PinValue::Milliseconds(Milliseconds::new(1000)))],
        }
    }

    pub(super) fn results(self) -> &'static [ResultDefinition] {
        match self {
            Self::Level | Self::Motion => &LEVEL_RESULTS,
            Self::Hue => &HUE_RESULTS,
            Self::Step => &STEP_RESULTS,
            Self::Color | Self::Temperature => &COLOR_RESULTS,
            Self::BeatCycle | Self::TimeCycle => &CYCLE_RESULTS,
        }
    }

    /// How the kind computes its results from its parameter. `None` when each parameter is a result
    /// as it is.
    pub(crate) fn conversion(self) -> Option<Evaluate> {
        match self {
            Self::BeatCycle => Some(cycle::beat_cycle),
            Self::TimeCycle => Some(cycle::time_cycle),
            Self::Temperature => Some(temperature::temperature),
            Self::Level | Self::Motion | Self::Hue | Self::Step | Self::Color => None,
        }
    }
}

const LEVEL_RESULTS: [ResultDefinition; 1] =
    [ResultDefinition::new("out", "Out", ValueKind::Percent)];
const HUE_RESULTS: [ResultDefinition; 1] = [ResultDefinition::hue("out", "Out")];
const STEP_RESULTS: [ResultDefinition; 1] = [ResultDefinition::new("out", "Out", ValueKind::Step)];
/// The same names as the pins of a Color effect and the results of a Gradient.
const COLOR_RESULTS: [ResultDefinition; 2] = [
    ResultDefinition::hue("hue", "Hue"),
    ResultDefinition::new("saturation", "Sat", ValueKind::Percent),
];
const CYCLE_RESULTS: [ResultDefinition; 2] = [
    ResultDefinition::new("phase", "Phase", ValueKind::Percent),
    ResultDefinition::new("step", "Step", ValueKind::Step),
];

/// One parameter of a Control, which a clip sets or drives with a curve. `default` is what a new
/// clip starts with and fixes the unit. `hue` makes a curve glide the shorter way around the
/// circle.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Parameter {
    pub id: Uuid,
    pub name: String,
    pub default: PinValue,
    pub hue: bool,
}

impl Parameter {
    pub(crate) fn new(id: Uuid, name: String, default: PinValue) -> Self {
        Self {
            id,
            name,
            default,
            hue: false,
        }
    }

    pub(crate) fn start_value(&self) -> Value {
        self.default.into()
    }

    pub(super) fn fresh_clip_parameter(&self) -> ClipParameter {
        ClipParameter::holding(self.default)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ControlNode {
    kind: ControlKind,
    /// One, or hue and saturation of a color.
    parameters: Vec<Parameter>,
}

impl ControlNode {
    /// Checks that the parameters fit the kind: their number and the unit of their defaults.
    pub(crate) fn new(
        kind: ControlKind,
        mut parameters: Vec<Parameter>,
    ) -> Result<Self, EffectError> {
        let takes = kind.fresh_parameters().len();
        if parameters.len() != takes {
            return Err(EffectError::ControlParameterCount {
                kind: kind.label(),
                takes,
            });
        }
        for (index, parameter) in parameters.iter_mut().enumerate() {
            check_name(&parameter.name)?;
            if !kind.takes(parameter.default) {
                return Err(EffectError::ControlDefault {
                    kind: kind.label(),
                    takes: kind.default_unit(),
                });
            }
            parameter.hue = index == 0 && matches!(kind, ControlKind::Hue | ControlKind::Color);
        }
        Ok(Self { kind, parameters })
    }

    /// A Control with one parameter, its kind chosen by `default`.
    #[cfg(test)]
    pub(crate) fn holding(parameter_id: Uuid, name: &str, default: PinValue) -> Self {
        let kind = match default {
            PinValue::Percent(_) => ControlKind::Level,
            PinValue::Step(_) => ControlKind::Step,
            PinValue::NoteValue(_) => ControlKind::BeatCycle,
            PinValue::Milliseconds(_) => ControlKind::TimeCycle,
        };
        let parameter = Parameter::new(parameter_id, name.into(), default);
        Self::new(kind, vec![parameter]).expect("control")
    }

    pub(crate) fn kind(&self) -> ControlKind {
        self.kind
    }

    /// In the order of the results.
    pub(crate) fn parameters(&self) -> &[Parameter] {
        &self.parameters
    }

    pub(crate) fn results(&self) -> &'static [ResultDefinition] {
        self.kind.results()
    }

    /// Gives every parameter its new id from `ids`.
    pub(super) fn rekey(&mut self, ids: &HashMap<Uuid, Uuid>) {
        for parameter in &mut self.parameters {
            if let Some(id) = ids.get(&parameter.id) {
                parameter.id = *id;
            }
        }
    }
}

fn check_name(name: &str) -> Result<(), EffectError> {
    if name.trim().is_empty() {
        return Err(EffectError::EmptyParameterName);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{ControlKind, ControlNode, Parameter};
    use crate::model::effect::{EffectError, PinValue};
    use crate::value::{Percent, Step, ValueKind};
    use strum::VariantArray;
    use uuid::Uuid;

    const ONE: Uuid = Uuid::from_u128(1);
    const HUE: Uuid = Uuid::from_u128(2);
    const SATURATION: Uuid = Uuid::from_u128(3);

    fn parameter(id: Uuid, name: &str, default: PinValue) -> Parameter {
        Parameter::new(id, name.into(), default)
    }

    fn one(kind: ControlKind, name: &str, default: PinValue) -> Result<ControlNode, EffectError> {
        ControlNode::new(kind, vec![parameter(ONE, name, default)])
    }

    fn color_of(hue: Parameter, saturation: Parameter) -> Result<ControlNode, EffectError> {
        ControlNode::new(ControlKind::Color, vec![hue, saturation])
    }

    fn color(hue: &str, saturation: &str) -> Result<ControlNode, EffectError> {
        color_of(
            parameter(HUE, hue, PinValue::Percent(Percent::HALF)),
            parameter(SATURATION, saturation, PinValue::Percent(Percent::ONE)),
        )
    }

    #[test]
    fn a_control_needs_a_name() {
        assert_eq!(
            one(ControlKind::Level, " ", PinValue::Percent(Percent::ONE)),
            Err(EffectError::EmptyParameterName)
        );
        assert_eq!(color("Key", " "), Err(EffectError::EmptyParameterName));
    }

    #[test]
    fn every_fresh_control_is_of_the_kind_the_menu_names() {
        for kind in ControlKind::VARIANTS {
            let fresh = kind.fresh_parameters();
            let parameters = (1..)
                .zip(&fresh)
                .map(|(id, (name, default))| parameter(Uuid::from_u128(id), name, *default))
                .collect();
            let control = ControlNode::new(*kind, parameters).unwrap();
            assert_eq!(control.kind(), *kind);
            assert_eq!(control.parameters().len(), fresh.len());
        }
    }

    #[test]
    fn a_control_takes_a_default_in_the_unit_of_its_kind() {
        let percent = PinValue::Percent(Percent::HALF);
        let step = PinValue::Step(Step::new(1));
        for kind in [
            ControlKind::Level,
            ControlKind::Motion,
            ControlKind::Hue,
            ControlKind::Temperature,
        ] {
            assert!(one(kind, "Pan", percent).is_ok());
            assert_eq!(
                one(kind, "Pan", step),
                Err(EffectError::ControlDefault {
                    kind: kind.label(),
                    takes: "percent"
                })
            );
        }
        assert_eq!(
            one(ControlKind::Step, "Width", percent)
                .unwrap_err()
                .to_string(),
            "A Step control takes `step` as its default."
        );
    }

    #[test]
    fn a_color_has_two_parameters_and_every_other_kind_one() {
        let percent = PinValue::Percent(Percent::HALF);
        assert_eq!(
            one(ControlKind::Color, "Key", percent)
                .unwrap_err()
                .to_string(),
            "A Color control has 2 parameters; a color has two, its hue and its saturation, every other kind one."
        );
        let two = vec![
            parameter(HUE, "A", percent),
            parameter(SATURATION, "B", percent),
        ];
        assert_eq!(
            ControlNode::new(ControlKind::Level, two),
            Err(EffectError::ControlParameterCount {
                kind: "Level",
                takes: 1
            })
        );
    }

    #[test]
    fn a_parameter_keeps_its_id_and_only_that_of_a_hue_is_a_hue() {
        let quarter = PinValue::Percent(Percent::from_fraction(0.25));
        let control = one(ControlKind::Hue, "Hue", quarter).unwrap();
        let parameters = control.parameters();
        let hue = Parameter {
            hue: true,
            ..parameter(ONE, "Hue", quarter)
        };
        assert_eq!(parameters, [hue]);
        assert_eq!(
            parameters[0].start_value(),
            Percent::from_fraction(0.25).into()
        );
        for kind in [ControlKind::Level, ControlKind::Motion] {
            let control = one(kind, "Pan", quarter).unwrap();
            assert_eq!(control.parameters(), [parameter(ONE, "Pan", quarter)]);
        }
    }

    #[test]
    fn a_color_has_a_hue_and_a_saturation_knob_with_names_and_ids_of_their_own() {
        let control = color("Key", "Paleness").unwrap();
        assert_eq!(control.kind(), ControlKind::Color);
        let parameters = control.parameters();
        let named: Vec<_> = parameters
            .iter()
            .map(|parameter| (parameter.id, &*parameter.name, parameter.hue))
            .collect();
        assert_eq!(named, [(HUE, "Key", true), (SATURATION, "Paleness", false)]);
        let results: Vec<_> = control
            .results()
            .iter()
            .map(|result| (result.name, result.label, result.kind, result.hue))
            .collect();
        assert_eq!(
            results,
            [
                ("hue", "Hue", ValueKind::Percent, true),
                ("saturation", "Sat", ValueKind::Percent, false),
            ]
        );
        assert!(control.kind().conversion().is_none());
    }

    #[test]
    fn the_knobs_of_a_color_each_take_a_percent() {
        let percent = PinValue::Percent(Percent::ONE);
        let step = PinValue::Step(Step::new(1));
        let wrong_unit = Err(EffectError::ControlDefault {
            kind: "Color",
            takes: "percent",
        });
        assert_eq!(
            color_of(
                parameter(HUE, "Hue", step),
                parameter(SATURATION, "Sat", percent)
            ),
            wrong_unit
        );
        assert_eq!(
            color_of(
                parameter(HUE, "Hue", percent),
                parameter(SATURATION, "Sat", step)
            ),
            wrong_unit
        );
    }
}
