//! Compiles an effect graph into one plan for its Output. Only nodes the Output reaches are
//! compiled, each once and after the nodes that feed it. A Control is no step: the pins it feeds
//! read the clip's parameter directly. Only cycles and temperatures get a step that converts it.

use super::CompileError;
use crate::model::{Effect, EffectError, GroupType, Node, PinSource, Program, Show, Wire};
use crate::node::{Evaluate, ValueSource};
use crate::runtime::{CompiledEffect, EffectPlan, EffectStep};
use std::collections::{HashMap, HashSet};
use uuid::Uuid;

pub(super) fn effects(
    show: &Show,
    program: &Program,
) -> Result<HashMap<Uuid, CompiledEffect>, CompileError> {
    let mut effects = HashMap::new();
    for effect in show.effects() {
        let compiled = compile_effect(effect).map_err(|error| CompileError::Effect {
            effect_id: effect.id,
            error,
        })?;
        effects.insert(effect.id, compiled);
    }
    for track in &program.tracks {
        let group_type = show.group(track.group_id)?.group_type();
        if group_type == GroupType::Scene {
            effects.insert(track.id, compile_scene_effect());
        }
    }
    Ok(effects)
}

/// Its Output reads the one parameter of the clip, the scene. The track of a Scene group has it
/// under its own id.
fn compile_scene_effect() -> CompiledEffect {
    let plan = EffectPlan {
        steps: Vec::new(),
        inputs: Vec::new(),
        outputs: vec![ValueSource::Parameter(0)],
    };
    CompiledEffect::new(GroupType::Scene, Some(plan))
}

pub(crate) fn compile_effect(effect: &Effect) -> Result<CompiledEffect, EffectError> {
    let plan = EffectPlanBuilder::new(effect).build()?;
    Ok(CompiledEffect::new(
        GroupType::of_effect(effect.effect_type()),
        plan,
    ))
}

struct EffectPlanBuilder<'a> {
    effect: &'a Effect,
    steps: Vec<EffectStep>,
    inputs: Vec<ValueSource>,
    result_count: usize,
    /// The first result of each node that has a step.
    compiled: HashMap<Uuid, usize>,
    /// The nodes being compiled now. Meeting one again means a loop of wires.
    open: HashSet<Uuid>,
}

impl<'a> EffectPlanBuilder<'a> {
    fn new(effect: &'a Effect) -> Self {
        Self {
            effect,
            steps: Vec::new(),
            inputs: Vec::new(),
            result_count: 0,
            compiled: HashMap::new(),
            open: HashSet::new(),
        }
    }

    /// `None` while the effect gives no light (see [`Effect::gives_light`]).
    fn build(mut self) -> Result<Option<EffectPlan>, EffectError> {
        if !self.effect.gives_light() {
            return Ok(None);
        }
        let mut outputs = Vec::new();
        for (_, pin) in self.effect.output_pins() {
            outputs.push(self.source(pin.source())?);
        }
        Ok(Some(EffectPlan {
            steps: self.steps,
            inputs: self.inputs,
            outputs,
        }))
    }

    fn source(&mut self, source: &PinSource) -> Result<ValueSource, EffectError> {
        match source {
            PinSource::Assign(value) => Ok(ValueSource::Fixed(*value)),
            PinSource::Wire(wire) => self.wired(wire),
        }
    }

    fn wired(&mut self, wire: &Wire) -> Result<ValueSource, EffectError> {
        let node = self.effect.node(wire.node)?;
        let (result, _) = node.result(&wire.result)?;
        if let Some(control) = node.as_control() {
            // A Control that converts reads its one parameter; any other gives one parameter per
            // result.
            let conversion = control.kind().conversion();
            let read = if conversion.is_some() { 0 } else { result };
            // In the same order as the values of a clip.
            let clip_parameter = control
                .parameters()
                .get(read)
                .and_then(|read| {
                    let mut parameters = self.effect.parameters();
                    parameters.position(|parameter| parameter.id == read.id)
                })
                .map(ValueSource::Parameter)
                .ok_or_else(|| EffectError::UnknownResult {
                    node_type: node.type_name(),
                    result: wire.result.clone(),
                })?;
            return Ok(match conversion {
                Some(evaluate) => {
                    let first =
                        self.conversion(wire.node, evaluate, clip_parameter, node.results().len());
                    ValueSource::Result(first + result)
                }
                None => clip_parameter,
            });
        }
        let first = self.node(wire.node, node)?;
        Ok(ValueSource::Result(first + result))
    }

    /// Adds the step that converts the duration or temperature. Returns its first result.
    fn conversion(
        &mut self,
        id: Uuid,
        evaluate: Evaluate,
        clip_parameter: ValueSource,
        result_count: usize,
    ) -> usize {
        if let Some(first) = self.compiled.get(&id) {
            return *first;
        }
        let start = self.inputs.len();
        self.inputs.push(clip_parameter);
        self.push_step(id, evaluate, start, result_count)
    }

    /// Adds a step whose inputs start at `start`. Returns its first result.
    fn push_step(
        &mut self,
        id: Uuid,
        evaluate: Evaluate,
        start: usize,
        result_count: usize,
    ) -> usize {
        let first = self.result_count;
        self.steps.push(EffectStep {
            evaluate,
            inputs: start..self.inputs.len(),
            first_result: first,
            result_count,
        });
        self.result_count += result_count;
        self.compiled.insert(id, first);
        first
    }

    /// Adds the step for `node` after those of its inputs. Returns its first result.
    fn node(&mut self, id: Uuid, node: &Node) -> Result<usize, EffectError> {
        if let Some(first) = self.compiled.get(&id) {
            return Ok(*first);
        }
        if !self.open.insert(id) {
            return Err(EffectError::WireLoop { node: id });
        }
        let mut sources = Vec::new();
        for (_, pin) in node.pins() {
            sources.push(self.source(pin.source())?);
        }
        sources.extend(node.setting_inputs().into_iter().map(ValueSource::Fixed));
        let start = self.inputs.len();
        self.inputs.extend(sources);
        let first = self.push_step(id, node.evaluate(), start, node.results().len());
        self.open.remove(&id);
        Ok(first)
    }
}

#[cfg(test)]
mod tests {
    use super::compile_effect;
    use crate::model::{
        ControlKind, ControlNode, EditorPosition, Effect, EffectEdit, EffectError, EffectFile,
        EffectType, Node, Parameter, PinValue, PlacedNode,
    };
    use crate::model::{Form, PlaceNode};
    use crate::node::{LightPlace, NodeContext};
    use crate::value::{LightIndex, Percent, Value};
    use uuid::Uuid;

    fn add(effect: &mut Effect, id: u128, type_name: &str) -> Uuid {
        let id = Uuid::from_u128(id);
        effect.push_node(PlacedNode {
            id,
            position: Some(EditorPosition { x: 0.0, y: 0.0 }),
            label: None,
            node: Node::new(type_name).unwrap(),
        });
        id
    }

    /// A line effect and the id of its Place.
    fn line(name: &str) -> (Effect, Uuid) {
        let mut effect = Effect::new(Uuid::from_u128(3), name.into(), EffectType::Dim);
        effect
            .apply(EffectEdit::SetForm { form: Form::Line })
            .unwrap();
        let (place, _) = effect.place().unwrap();
        (effect, place)
    }

    fn at(x: f32, y: f32) -> NodeContext<'static> {
        NodeContext {
            place: LightPlace {
                x: Percent::from_fraction(x),
                y: Percent::from_fraction(y),
                ..LightPlace::default()
            },
            ..NodeContext::default()
        }
    }

    #[test]
    fn the_place_gives_each_light_the_numbers_of_its_form() {
        let mut effect = Effect::new(Uuid::from_u128(3), "Plane".into(), EffectType::Dim);
        let (place, _) = effect.place().unwrap();
        assert!(matches!(
            effect.set_output_wire("level", place, "x"),
            Err(EffectError::UnknownResult { .. })
        ));
        effect
            .apply(EffectEdit::SetForm { form: Form::Area })
            .unwrap();
        assert_eq!(
            effect.place().map(|(_, place)| *place),
            Some(PlaceNode::new(Form::Area))
        );
        effect.set_output_wire("level", place, "y").unwrap();
        let mut compiled = compile_effect(&effect).unwrap();
        assert_eq!(
            compiled.dim(&at(0.2, 0.7)),
            Some(Percent::from_fraction(0.7))
        );
    }

    #[test]
    fn a_result_feeding_two_inputs_is_computed_once() {
        let (mut effect, place) = line("Diamond");
        let multiply = add(&mut effect, 2, "Multiply");
        effect.set_wire(multiply, "a", place, "x").unwrap();
        effect.set_wire(multiply, "b", place, "x").unwrap();
        effect.set_output_wire("level", multiply, "out").unwrap();
        let mut compiled = compile_effect(&effect).unwrap();
        let context = at(0.5, 0.0);
        assert_eq!(compiled.dim(&context), Some(Percent::from_fraction(0.25)));
    }

    #[test]
    fn a_long_chain_compiles() {
        let (mut effect, mut previous) = line("Chain");
        let mut output = "x";
        for id in 2..=200 {
            let invert = add(&mut effect, id, "Invert");
            effect.set_wire(invert, "input", previous, output).unwrap();
            previous = invert;
            output = "out";
        }
        effect.set_output_wire("level", previous, "out").unwrap();
        let mut compiled = compile_effect(&effect).unwrap();
        assert_eq!(compiled.dim(&at(0.0, 0.0)), Some(Percent::ONE));
    }

    #[test]
    fn an_output_without_a_wire_leaves_the_light_untouched() {
        let mut effect = Effect::new(Uuid::from_u128(3), "Half built".into(), EffectType::Dim);
        add(&mut effect, 1, "Sine");
        let mut compiled = compile_effect(&effect).unwrap();
        assert_eq!(compiled.dim(&NodeContext::default()), None);
    }

    #[test]
    fn a_cycle_control_turns_the_duration_in_the_clips_parameter_into_phase_and_step() {
        use crate::node::ClockPosition;
        use crate::value::Milliseconds;
        let (mut effect, place) = line("Stepper");
        let cycle = Uuid::from_u128(0xc);
        let default = PinValue::Milliseconds(Milliseconds::new(1000));
        effect.push_node(PlacedNode {
            id: cycle,
            position: None,
            label: None,
            node: Node::control(ControlNode::holding(cycle, "Speed", default)),
        });
        let chase = add(&mut effect, 1, "ChaseStep");
        effect.set_wire(chase, "index", place, "xIndex").unwrap();
        effect.set_wire(chase, "step", cycle, "step").unwrap();
        let product = add(&mut effect, 2, "Multiply");
        effect.set_wire(product, "a", chase, "out").unwrap();
        effect.set_wire(product, "b", cycle, "phase").unwrap();
        effect.set_output_wire("level", product, "out").unwrap();
        let mut compiled = compile_effect(&effect).unwrap();
        // The cycle lasts 500 ms, so after 1.25 s it is half through its third.
        let parameter_values = [Value::Milliseconds(Milliseconds::new(500))];
        let level = |compiled: &mut crate::runtime::CompiledEffect, light: u32| {
            compiled.dim(&NodeContext {
                clock: ClockPosition {
                    beat: 0.0,
                    seconds: 1.25,
                },
                place: LightPlace {
                    x_index: LightIndex::new(light, 4),
                    ..LightPlace::default()
                },
                parameter_values: &parameter_values,
            })
        };
        assert_eq!(level(&mut compiled, 2), Some(Percent::HALF));
        assert_eq!(level(&mut compiled, 1), Some(Percent::ZERO));
    }

    fn control(effect: &mut Effect, id: u128, name: &str, default: PinValue) -> Uuid {
        let id = Uuid::from_u128(id);
        effect.push_node(PlacedNode {
            id,
            position: None,
            label: None,
            node: Node::control(ControlNode::holding(id, name, default)),
        });
        id
    }

    #[test]
    fn an_effect_writes_only_the_channels_of_its_type() {
        let mut effect = Effect::new(Uuid::from_u128(3), "Full".into(), EffectType::Dim);
        let level = control(&mut effect, 1, "Level", PinValue::Percent(Percent::ONE));
        effect.set_output_wire("level", level, "out").unwrap();
        let mut compiled = compile_effect(&effect).unwrap();
        let parameter_values = [Value::Percent(Percent::ONE)];
        let context = NodeContext {
            parameter_values: &parameter_values,
            ..NodeContext::default()
        };
        assert_eq!(compiled.dim(&context), Some(Percent::ONE));
        assert_eq!(compiled.color(&context), None);
        assert_eq!(compiled.motion(&context), None);
    }

    #[test]
    fn a_color_is_the_hue_and_saturation_of_its_output() {
        use crate::value::Color;
        let mut effect = Effect::new(Uuid::from_u128(3), "Wash".into(), EffectType::Color);
        effect
            .set_output_value("saturation", Percent::from_fraction(0.8).into())
            .unwrap();
        let mut compiled = compile_effect(&effect).unwrap();
        assert_eq!(
            compiled.color(&NodeContext::default()),
            None,
            "fixed values alone give no light"
        );
        let default = PinValue::Percent(Percent::ZERO);
        let hue = control(&mut effect, 1, "Hue", default);
        effect.set_output_wire("hue", hue, "out").unwrap();
        let mut compiled = compile_effect(&effect).unwrap();
        let parameter_values = [Value::Percent(Percent::from_fraction(0.25))];
        let context = NodeContext {
            parameter_values: &parameter_values,
            ..NodeContext::default()
        };
        assert_eq!(
            compiled.color(&context),
            Some(Color::new(
                Percent::from_fraction(0.25),
                Percent::from_fraction(0.8)
            )),
            "the free saturation gives its fixed value"
        );
        assert_eq!(compiled.dim(&context), None);
    }

    #[test]
    fn a_motion_is_the_pan_and_tilt_of_its_output_and_pan_stops_at_its_ends() {
        use crate::value::Motion;
        let (mut effect, place) = {
            let mut effect = Effect::new(Uuid::from_u128(3), "Look".into(), EffectType::Motion);
            effect
                .apply(EffectEdit::SetForm { form: Form::Line })
                .unwrap();
            let (place, _) = effect.place().unwrap();
            (effect, place)
        };
        let offset = Uuid::from_u128(1);
        let mut node = Node::new("Offset").unwrap();
        node.set_value("shift", Percent::from_fraction(0.9).into())
            .unwrap();
        effect.push_node(PlacedNode {
            id: offset,
            position: Some(EditorPosition { x: 0.0, y: 0.0 }),
            label: None,
            node,
        });
        effect.set_wire(offset, "input", place, "x").unwrap();
        effect.set_output_wire("pan", offset, "out").unwrap();
        let mut compiled = compile_effect(&effect).unwrap();
        assert_eq!(
            compiled.motion(&at(0.2, 0.0)),
            Some(Motion::new(Percent::from_fraction(0.6), Percent::HALF)),
            "the free tilt stays in the middle"
        );
        assert_eq!(
            compiled.motion(&at(0.8, 0.0)),
            Some(Motion::new(Percent::ONE, Percent::HALF)),
            "pan does not wrap around"
        );
    }

    #[test]
    fn a_control_reads_its_parameter_in_the_order_of_the_controls_and_feeds_several_pins() {
        let mut effect = Effect::new(Uuid::from_u128(3), "Mixed".into(), EffectType::Dim);
        for (id, name) in [(0xb, "Amount"), (0xa, "A")] {
            control(&mut effect, id, name, PinValue::Percent(Percent::ZERO));
        }
        let mix = Uuid::from_u128(1);
        let mut mix_node = Node::new("Mix").unwrap();
        mix_node.set_value("b", Percent::ONE.into()).unwrap();
        effect.push_node(PlacedNode {
            id: mix,
            position: Some(EditorPosition { x: 0.0, y: 0.0 }),
            label: None,
            node: mix_node,
        });
        let multiply = add(&mut effect, 2, "Multiply");
        effect
            .set_wire(mix, "a", Uuid::from_u128(0xa), "out")
            .unwrap();
        effect
            .set_wire(mix, "amount", Uuid::from_u128(0xb), "out")
            .unwrap();
        effect
            .set_wire(multiply, "a", Uuid::from_u128(0xb), "out")
            .unwrap();
        effect.set_wire(multiply, "b", mix, "out").unwrap();
        effect.set_output_wire("level", multiply, "out").unwrap();
        let mut compiled = compile_effect(&effect).unwrap();
        let parameter_values = [
            Value::Percent(Percent::from_fraction(0.5)),
            Value::Percent(Percent::from_fraction(0.2)),
        ];
        let context = NodeContext {
            parameter_values: &parameter_values,
            ..NodeContext::default()
        };
        // Mix of 0.2 toward 1 by 0.5 is 0.6, times the same 0.5.
        assert_eq!(compiled.dim(&context), Some(Percent::from_fraction(0.3)));
    }

    fn parameter(id: u128, name: &str, default: PinValue) -> crate::model::Parameter {
        crate::model::Parameter::new(Uuid::from_u128(id), name.into(), default)
    }

    #[test]
    fn a_color_control_feeds_hue_and_saturation_each_from_the_place_of_its_own_parameter() {
        use crate::value::Color;
        let mut effect = Effect::new(Uuid::from_u128(3), "Wash".into(), EffectType::Color);
        // A level before the hue and the saturation of the color.
        let level = Uuid::from_u128(0xb);
        effect.push_node(PlacedNode {
            id: level,
            position: None,
            label: None,
            node: Node::control(ControlNode::holding(
                level,
                "Level",
                PinValue::Percent(Percent::ONE),
            )),
        });
        let color = Uuid::from_u128(0xc);
        let control = ControlNode::new(
            ControlKind::Color,
            vec![
                parameter(0xa1, "Key", PinValue::Percent(Percent::ZERO)),
                parameter(0xa2, "Paleness", PinValue::Percent(Percent::ONE)),
            ],
        )
        .unwrap();
        effect.push_node(PlacedNode {
            id: color,
            position: None,
            label: None,
            node: Node::control(control),
        });
        assert!(matches!(
            effect.set_output_wire("hue", color, "out"),
            Err(EffectError::UnknownResult { .. })
        ));
        effect.set_output_wire("hue", color, "hue").unwrap();
        effect
            .set_output_wire("saturation", color, "saturation")
            .unwrap();
        let mut compiled = compile_effect(&effect).unwrap();
        let parameter_values = [
            Value::Percent(Percent::ONE),
            Value::Percent(Percent::from_fraction(0.75)),
            Value::Percent(Percent::from_fraction(0.4)),
        ];
        let context = NodeContext {
            parameter_values: &parameter_values,
            ..NodeContext::default()
        };
        assert_eq!(
            compiled.color(&context),
            Some(Color::new(
                Percent::from_fraction(0.75),
                Percent::from_fraction(0.4)
            ))
        );
        assert_eq!(
            effect.parameter_start_values(),
            [
                Percent::ONE.into(),
                Percent::ZERO.into(),
                Percent::ONE.into()
            ],
            "the start values come in the order of the Controls"
        );
    }

    #[test]
    fn a_temperature_control_turns_the_position_of_its_clip_parameter_into_hue_and_saturation() {
        let mut effect = Effect::new(Uuid::from_u128(3), "White".into(), EffectType::Color);
        let temperature = Uuid::from_u128(1);
        let neutral = parameter(1, "Temperature", PinValue::Percent(Percent::HALF));
        effect.push_node(PlacedNode {
            id: temperature,
            position: None,
            label: None,
            node: Node::control(ControlNode::new(ControlKind::Temperature, vec![neutral]).unwrap()),
        });
        effect.set_output_wire("hue", temperature, "hue").unwrap();
        effect
            .set_output_wire("saturation", temperature, "saturation")
            .unwrap();
        let mut compiled = compile_effect(&effect).unwrap();
        let mut color_at = |position: f32| {
            let parameter_values = [Value::Percent(Percent::from_fraction(position))];
            let color = compiled
                .color(&NodeContext {
                    parameter_values: &parameter_values,
                    ..NodeContext::default()
                })
                .unwrap();
            (
                (color.hue().fraction() * 360.0).round(),
                (color.saturation().fraction() * 100.0).round(),
            )
        };
        assert_eq!(color_at(0.0), (30.0, 57.0), "the warm white");
        assert_eq!(color_at(0.5).1, 0.0, "neutral is white");
        assert_eq!(color_at(1.0), (210.0, 57.0), "the cold white");
    }

    #[test]
    fn every_kind_of_control_fits_every_effect_type() {
        use crate::model::palette_control;
        for &effect_type in <EffectType as strum::VariantArray>::VARIANTS {
            for kind in palette_control().kinds {
                let mut effect = Effect::new(Uuid::from_u128(3), "Any".into(), effect_type);
                let node = Uuid::from_u128(1);
                // None of the ids is that of the node.
                let parameters: Vec<Parameter> = (0xa1..)
                    .zip(&kind.parameters)
                    .map(|(id, fresh)| parameter(id, fresh.name, fresh.default))
                    .collect();
                let count = parameters.len();
                let control = ControlNode::new(kind.kind, parameters).unwrap();
                effect.push_node(PlacedNode {
                    id: node,
                    position: None,
                    label: None,
                    node: Node::control(control),
                });
                effect.check().unwrap();
                let pin = effect_type.output_pins()[0].name;
                if let Some(result) = kind
                    .results
                    .iter()
                    .find(|result| result.kind == crate::value::ValueKind::Percent)
                {
                    effect.set_output_wire(pin, node, result.name).unwrap();
                }
                compile_effect(&effect).unwrap();
                assert_eq!(
                    effect.clip_parameters().len(),
                    count,
                    "{effect_type:?} {:?}",
                    kind.kind
                );
            }
        }
    }

    /// With their parameters at the defaults.
    fn factory_effects() -> Vec<(Effect, Vec<Value>)> {
        let library = crate::library::FactoryLibrary::shipped();
        assert_eq!(library.file_errors(), Vec::<String>::new());
        library
            .trees()
            .effects
            .all_entries()
            .map(|entry| {
                let effect = library.read::<EffectFile>(entry.id).unwrap();
                let effect = effect.into_effect(entry.id);
                let parameter_values = effect.parameter_start_values();
                (effect, parameter_values)
            })
            .collect()
    }

    /// The names for parameters of factory effects, so a knob means the same on every effect.
    const PARAMETER_WORDS: [&str; 16] = [
        "Rate",
        "Size",
        "Width",
        "Spread",
        "Soft",
        "Waves",
        "A",
        "A Sat",
        "B",
        "B Sat",
        "Level",
        "Hue",
        "Sat",
        "Temperature",
        "Pan",
        "Tilt",
    ];

    #[test]
    fn every_factory_effect_names_its_parameters_with_the_fixed_words() {
        for (effect, _) in factory_effects() {
            for parameter in effect.parameters() {
                assert!(
                    PARAMETER_WORDS.contains(&parameter.name.as_str()),
                    "{}: parameter {}",
                    effect.name,
                    parameter.name
                );
            }
        }
    }

    #[test]
    fn the_factory_effects_of_one_type_have_names_of_their_own() {
        let mut names = Vec::new();
        for (effect, _) in factory_effects() {
            let name = (effect.effect_type(), effect.name.clone());
            assert!(!names.contains(&name), "{} twice", effect.name);
            names.push(name);
        }
    }

    #[test]
    fn every_factory_effect_lights_every_place_at_any_time() {
        let effects = factory_effects();
        assert!(effects.len() >= 30, "{}", effects.len());
        for (effect, parameter_values) in effects {
            let mut compiled = compile_effect(&effect).unwrap();
            for step in 0..64 {
                let beat = f64::from(step) * 0.125;
                for row in 0..4_u8 {
                    for column in 0..8_u8 {
                        let context = NodeContext {
                            clock: crate::node::ClockPosition {
                                beat,
                                seconds: beat * 0.5,
                            },
                            place: LightPlace {
                                x: Percent::from_fraction((f32::from(column) + 0.5) / 8.0),
                                y: Percent::from_fraction((f32::from(row) + 0.5) / 4.0),
                                x_index: LightIndex::new(u32::from(column), 8),
                                y_index: LightIndex::new(u32::from(row), 4),
                            },
                            parameter_values: &parameter_values,
                        };
                        let lit = match effect.effect_type() {
                            crate::model::EffectType::Dim => compiled.dim(&context).is_some(),
                            crate::model::EffectType::Color => compiled.color(&context).is_some(),
                            crate::model::EffectType::Motion => compiled.motion(&context).is_some(),
                            crate::model::EffectType::Generic => compiled.level(&context).is_some(),
                        };
                        assert!(lit, "{} gives no light at beat {beat}", effect.name);
                    }
                }
            }
        }
    }
}
