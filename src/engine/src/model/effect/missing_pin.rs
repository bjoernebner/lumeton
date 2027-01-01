//! What keeps an effect from giving light: an Output without a wire, or an input that needs a wire
//! and has none. A half-built effect changes no light, but it never fails.

use super::{Effect, PinAddress};
use serde::Serialize;
use ts_rs::TS;
use uuid::Uuid;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct MissingPin {
    pub effect_id: Uuid,
    pub pin: PinAddress,
}

impl Effect {
    /// Every Output pin while none of them has a wire, then every node input that needs a wire and
    /// has none, even on nodes that feed nothing.
    pub(crate) fn missing_pins(&self) -> Vec<MissingPin> {
        let output = self
            .output_pins()
            .into_iter()
            .filter(|_| !self.output_has_a_wire())
            .map(|(pin, _)| PinAddress::Output {
                pin: pin.to_string(),
            });
        output
            .chain(self.unwired_needed_inputs())
            .map(|pin| MissingPin {
                effect_id: self.id,
                pin,
            })
            .collect()
    }

    pub(super) fn unwired_needed_inputs(&self) -> impl Iterator<Item = PinAddress> + '_ {
        self.nodes().iter().flat_map(|placed| {
            placed
                .node
                .pins()
                .into_iter()
                .filter(|(name, pin)| {
                    pin.wire().is_none()
                        && placed
                            .node
                            .input_rule(name)
                            .is_ok_and(|rule| !rule.takes_value)
                })
                .map(|(name, _)| PinAddress::Node {
                    node_id: placed.id,
                    pin: name.to_string(),
                })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::MissingPin;
    use crate::model::{
        EditorPosition, Effect, EffectEdit, EffectType, Form, Node, PinAddress, PlacedNode,
    };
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

    fn missing(effect: &Effect) -> Vec<String> {
        effect
            .missing_pins()
            .into_iter()
            .map(|MissingPin { pin, .. }| match pin {
                PinAddress::Output { pin } => pin,
                PinAddress::Node { pin, .. } => pin,
            })
            .collect()
    }

    #[test]
    fn an_output_without_a_wire_is_missing() {
        let mut effect = Effect::new(Uuid::from_u128(3), "Sparkle".into(), EffectType::Dim);
        let random = add(&mut effect, 1, "Random");
        assert_eq!(missing(&effect), ["level"]);
        effect.set_output_wire("level", random, "out").unwrap();
        assert!(effect.missing_pins().is_empty());
    }

    #[test]
    fn a_chase_needs_a_wire_into_its_index_wired_on_to_the_output_or_not() {
        for chase_type in ["ChaseStep", "ChaseWindow"] {
            let mut effect = Effect::new(Uuid::from_u128(3), "Run".into(), EffectType::Dim);
            effect
                .apply(EffectEdit::SetForm { form: Form::Line })
                .unwrap();
            let place = effect.place().unwrap().0;
            let chase = add(&mut effect, 1, chase_type);
            assert_eq!(missing(&effect), ["level", "index"]);
            effect.set_output_wire("level", chase, "out").unwrap();
            assert_eq!(missing(&effect), ["index"]);
            assert!(!effect.gives_light());
            effect.set_wire(chase, "index", place, "xIndex").unwrap();
            assert!(effect.missing_pins().is_empty());
            assert!(effect.gives_light());
            add(&mut effect, 2, chase_type);
            assert_eq!(missing(&effect), ["index"]);
            assert!(!effect.gives_light());
        }
    }

    #[test]
    fn one_wire_is_enough_and_the_free_pin_gives_its_fixed_value() {
        let mut effect = Effect::new(Uuid::from_u128(3), "Wash".into(), EffectType::Color);
        let random = add(&mut effect, 1, "Random");
        assert_eq!(missing(&effect), ["hue", "saturation"]);
        effect.set_output_wire("hue", random, "out").unwrap();
        assert!(effect.missing_pins().is_empty());
    }
}
