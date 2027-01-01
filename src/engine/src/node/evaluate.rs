//! What a node sees while it computes, and what it hands back.

use crate::node::NodeContext;
use crate::value::{TypedValue, Value};

/// Computes one node for one fixture. `None` means it has no value, for example because an input
/// has none.
pub(crate) type Evaluate = fn(&NodeInputs, &NodeContext) -> Option<NodeResults>;

/// Where an input or an output takes its value from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum ValueSource {
    Fixed(Value),
    /// A result of an earlier step in the same plan.
    Result(usize),
    /// A parameter of the playing clip, by its place in the effect.
    Parameter(usize),
}

/// The inputs in the order of the node's definition.
pub(crate) struct NodeInputs<'a> {
    sources: &'a [ValueSource],
    results: &'a [Option<Value>],
    parameters: &'a [Value],
}

impl<'a> NodeInputs<'a> {
    pub(crate) fn new(
        sources: &'a [ValueSource],
        results: &'a [Option<Value>],
        parameters: &'a [Value],
    ) -> Self {
        Self {
            sources,
            results,
            parameters,
        }
    }

    pub(crate) fn len(&self) -> usize {
        self.sources.len()
    }

    /// The compiler has checked the kinds, so `None` only means the input has no value.
    pub(crate) fn get<T: TypedValue>(&self, index: usize) -> Option<T> {
        self.value(index)?.to()
    }

    pub(crate) fn value(&self, index: usize) -> Option<Value> {
        match *self.sources.get(index)? {
            ValueSource::Fixed(value) => Some(value),
            ValueSource::Result(slot) => {
                debug_assert!(
                    slot < self.results.len(),
                    "a wire reads a result nobody gives"
                );
                *self.results.get(slot)?
            }
            ValueSource::Parameter(parameter) => {
                let value = self.parameters.get(parameter).copied();
                debug_assert!(value.is_some(), "the clip lacks parameter {parameter}");
                value
            }
        }
    }
}

/// The results in the order of the node's definition.
#[derive(Clone, Copy)]
pub(crate) struct NodeResults {
    values: [Value; Self::CAPACITY],
}

impl NodeResults {
    pub(crate) const CAPACITY: usize = 4;

    pub(crate) fn one(a: impl TypedValue) -> Self {
        let a = a.into();
        Self {
            values: [a; Self::CAPACITY],
        }
    }

    pub(crate) fn two(a: impl TypedValue, b: impl TypedValue) -> Self {
        let a = a.into();
        Self {
            values: [a, b.into(), a, a],
        }
    }

    pub(crate) fn four(
        a: impl TypedValue,
        b: impl TypedValue,
        c: impl TypedValue,
        d: impl TypedValue,
    ) -> Self {
        Self {
            values: [a.into(), b.into(), c.into(), d.into()],
        }
    }

    pub(crate) fn get(&self, index: usize) -> Option<Value> {
        self.values.get(index).copied()
    }
}
