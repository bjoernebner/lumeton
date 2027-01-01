//! Nodes that compare levels and answer full (true) or off (false).

use super::{NodeCategory, NodeDefinition, input, result};
use crate::node::NodeResults;
use crate::value::Percent;

pub(super) fn less_than() -> NodeDefinition {
    NodeDefinition::new(
        "LessThan",
        "Less Than",
        NodeCategory::Math,
        "1 if A is less than B, else 0.",
        vec![
            input("a", "A", Percent::ZERO),
            input("b", "B", Percent::ZERO),
        ],
        vec![result::<Percent>("out", "Out")],
        |inputs, _| {
            let a: Percent = inputs.get(0)?;
            let b: Percent = inputs.get(1)?;
            Some(flag(a < b))
        },
    )
}

pub(super) fn greater_than() -> NodeDefinition {
    NodeDefinition::new(
        "GreaterThan",
        "Greater Than",
        NodeCategory::Math,
        "1 if A is greater than B, else 0.",
        vec![
            input("a", "A", Percent::ZERO),
            input("b", "B", Percent::ZERO),
        ],
        vec![result::<Percent>("out", "Out")],
        |inputs, _| {
            let a: Percent = inputs.get(0)?;
            let b: Percent = inputs.get(1)?;
            Some(flag(a > b))
        },
    )
}

fn flag(matched: bool) -> NodeResults {
    NodeResults::one(if matched { Percent::ONE } else { Percent::ZERO })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::node::{NodeContext, NodeInputs, ValueSource};
    use crate::value::Value;

    fn out(definition: NodeDefinition, a: f32, b: f32) -> Percent {
        let sources = [a, b]
            .map(|fraction| ValueSource::Fixed(Value::from(Percent::from_fraction(fraction))));
        let results = (definition.evaluate)(
            &NodeInputs::new(&sources, &[], &[]),
            &NodeContext::default(),
        )
        .unwrap();
        results.get(0).unwrap().to::<Percent>().unwrap()
    }

    #[test]
    fn less_than_is_full_only_while_a_is_below_b() {
        for (a, b, answer) in [
            (0.2, 0.5, Percent::ONE),
            (0.5, 0.2, Percent::ZERO),
            (0.5, 0.5, Percent::ZERO),
        ] {
            assert_eq!(out(less_than(), a, b), answer, "{a} < {b}");
        }
    }

    #[test]
    fn greater_than_is_full_only_while_a_is_above_b() {
        for (a, b, answer) in [
            (0.5, 0.2, Percent::ONE),
            (0.2, 0.5, Percent::ZERO),
            (0.5, 0.5, Percent::ZERO),
        ] {
            assert_eq!(out(greater_than(), a, b), answer, "{a} > {b}");
        }
    }
}
