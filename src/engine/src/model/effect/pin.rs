use std::collections::HashMap;

use super::EffectError;
use crate::node::PinRule;
use crate::value::{Milliseconds, NoteValue, Percent, Step, Value, ValueKind};
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

/// A connection to the result `result` of node `node`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub(crate) struct Wire {
    pub node: Uuid,
    pub result: String,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum PinSource {
    Assign(Value),
    Wire(Wire),
}

/// A node input or a pin of the Output: a fixed value or a wire.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Pin(PinSource);

impl Pin {
    pub(super) fn assigned(value: Value) -> Self {
        Self(PinSource::Assign(value))
    }

    pub(crate) fn source(&self) -> &PinSource {
        &self.0
    }

    pub(crate) fn wire(&self) -> Option<&Wire> {
        match &self.0 {
            PinSource::Wire(wire) => Some(wire),
            PinSource::Assign(_) => None,
        }
    }

    pub(super) fn assign(
        &mut self,
        rule: PinRule,
        name: &str,
        value: Value,
    ) -> Result<(), EffectError> {
        rule.check_value(name, value)?;
        self.0 = PinSource::Assign(value);
        Ok(())
    }

    pub(super) fn connect(
        &mut self,
        rule: PinRule,
        name: &str,
        source: ValueKind,
        wire: Wire,
    ) -> Result<(), EffectError> {
        rule.check_wire(name, source)?;
        self.0 = PinSource::Wire(wire);
        Ok(())
    }

    /// Follows a wired node to its new id; ids that `ids` lacks stay.
    pub(super) fn rekey(&mut self, ids: &HashMap<Uuid, Uuid>) {
        if let PinSource::Wire(wire) = &mut self.0
            && let Some(node) = ids.get(&wire.node)
        {
            wire.node = *node;
        }
    }
}

/// A fixed pin value or Control default, tagged with its unit: `{"percent": 0.5}` for a half. A
/// light index only travels on wires and a Seed is a node setting, so neither has a form here.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum PinValue {
    Percent(Percent),
    NoteValue(NoteValue),
    Step(Step),
    Milliseconds(Milliseconds),
}

impl PinValue {
    /// `None` for a value without a stored form.
    pub fn of(value: Value) -> Option<Self> {
        match value {
            Value::Percent(value) => Some(Self::Percent(value)),
            Value::NoteValue(value) => Some(Self::NoteValue(value)),
            Value::Step(value) => Some(Self::Step(value)),
            Value::Milliseconds(value) => Some(Self::Milliseconds(value)),
            Value::Seed(_) | Value::LightIndex(_) => None,
        }
    }
}

impl From<PinValue> for Value {
    fn from(value: PinValue) -> Self {
        match value {
            PinValue::Percent(value) => Self::Percent(value),
            PinValue::NoteValue(value) => Self::NoteValue(value),
            PinValue::Step(value) => Self::Step(value),
            PinValue::Milliseconds(value) => Self::Milliseconds(value),
        }
    }
}
