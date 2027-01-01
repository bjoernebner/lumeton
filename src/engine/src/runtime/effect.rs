//! A compiled effect: its nodes in dependency order, each run once per fixture. The results go into
//! a buffer allocated at compile time, so evaluating allocates nothing.

use crate::model::GroupType;
use crate::node::{Evaluate, NodeContext, NodeInputs, ValueSource};
use crate::value::{Color, DmxValue, Motion, Percent, Step, Value};
use std::ops::Range;

#[derive(Clone)]
pub(crate) struct EffectStep {
    pub evaluate: Evaluate,
    /// Within [`EffectPlan::inputs`].
    pub inputs: Range<usize>,
    /// In the result buffer.
    pub first_result: usize,
    pub result_count: usize,
}

#[derive(Clone)]
pub(crate) struct EffectPlan {
    pub steps: Vec<EffectStep>,
    pub inputs: Vec<ValueSource>,
    /// Where each Output pin reads its value, in the order of the effect type's pins. The Scene
    /// effect has one, the scene the clip picks.
    pub outputs: Vec<ValueSource>,
}

impl EffectPlan {
    fn result_count(&self) -> usize {
        self.steps
            .iter()
            .map(|step| step.first_result + step.result_count)
            .max()
            .unwrap_or(0)
    }

    fn run(&self, results: &mut [Option<Value>], context: &NodeContext) {
        let parameter_values = context.parameter_values;
        for step in &self.steps {
            let sources = self.inputs.get(step.inputs.clone());
            debug_assert!(sources.is_some(), "a step reads inputs its plan lacks");
            let inputs = NodeInputs::new(sources.unwrap_or(&[]), results, parameter_values);
            let computed = (step.evaluate)(&inputs, context);
            let slots = results
                .iter_mut()
                .skip(step.first_result)
                .take(step.result_count);
            for (index, slot) in slots.enumerate() {
                *slot = computed.as_ref().and_then(|computed| computed.get(index));
            }
        }
    }

    /// Only valid after `run`.
    fn output(
        &self,
        index: usize,
        results: &[Option<Value>],
        context: &NodeContext,
    ) -> Option<Value> {
        NodeInputs::new(&self.outputs, results, context.parameter_values).value(index)
    }
}

/// What an effect gives one light, before the mask and the blend.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum PlayedValue {
    Dim(Percent),
    Color(Color),
    Motion(Motion),
    Level(Percent),
    Scene(DmxValue),
}

pub(crate) struct CompiledEffect {
    /// The type of group the effect plays on.
    output: GroupType,
    /// `None` while no wire reaches the Output, so the effect leaves the light alone.
    plan: Option<EffectPlan>,
    results: Vec<Option<Value>>,
}

impl CompiledEffect {
    pub(crate) fn new(output: GroupType, plan: Option<EffectPlan>) -> Self {
        let result_count = plan.as_ref().map_or(0, EffectPlan::result_count);
        Self {
            output,
            plan,
            results: vec![None; result_count],
        }
    }

    pub(crate) fn dim(&mut self, context: &NodeContext) -> Option<Percent> {
        self.run_for(GroupType::Dim, context)?;
        self.percent(0, context)
    }

    /// The brightness comes from the dimmer.
    pub(crate) fn color(&mut self, context: &NodeContext) -> Option<Color> {
        self.run_for(GroupType::Color, context)?;
        Some(Color::new(
            self.percent(0, context)?,
            self.percent(1, context)?,
        ))
    }

    /// 0.5 is the middle. Neither axis wraps around.
    pub(crate) fn motion(&mut self, context: &NodeContext) -> Option<Motion> {
        self.run_for(GroupType::Motion, context)?;
        Some(Motion::new(
            self.percent(0, context)?,
            self.percent(1, context)?,
        ))
    }

    /// 0 % to 100 % of the range of a Generic capability.
    pub(crate) fn level(&mut self, context: &NodeContext) -> Option<Percent> {
        self.run_for(GroupType::Generic, context)?;
        self.percent(0, context)
    }

    /// The index of the scene the clip picks, in the order of the group.
    pub(crate) fn scene(&mut self, context: &NodeContext) -> Option<usize> {
        self.run_for(GroupType::Scene, context)?;
        let step: Step = self.output_value(0, context)?.to()?;
        usize::try_from(step.value()).ok()
    }

    /// What the effect gives the light of `context`, for the effect preview. `None` for the Scene
    /// effect.
    pub(crate) fn light(&mut self, context: &NodeContext) -> Option<PlayedValue> {
        match self.output {
            GroupType::Dim => self.dim(context).map(PlayedValue::Dim),
            GroupType::Color => self.color(context).map(PlayedValue::Color),
            GroupType::Motion => self.motion(context).map(PlayedValue::Motion),
            GroupType::Generic => self.level(context).map(PlayedValue::Level),
            GroupType::Scene => None,
        }
    }

    /// `None` when the effect is for another type of group.
    fn run_for(&mut self, output: GroupType, context: &NodeContext) -> Option<()> {
        if self.output != output {
            return None;
        }
        self.plan.as_ref()?.run(&mut self.results, context);
        Some(())
    }

    fn output_value(&self, index: usize, context: &NodeContext) -> Option<Value> {
        self.plan.as_ref()?.output(index, &self.results, context)
    }

    fn percent(&self, index: usize, context: &NodeContext) -> Option<Percent> {
        self.output_value(index, context)?.to()
    }
}
