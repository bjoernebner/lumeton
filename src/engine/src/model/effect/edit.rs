//! Graph edits with consequences beyond the pin they name. The engine works these out, so every
//! client gets the same result.

use std::collections::HashSet;

use super::pin::{Pin, Wire};
use super::place_node::PlaceNode;
use super::{Effect, EffectError, Node};
use crate::model::mode::Form;
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

/// A pin of a node or of the Output: `{"node": {"nodeId": …, "pin": "rate"}}` or `{"output":
/// {"pin": "hue"}}`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub enum PinAddress {
    #[serde(rename_all = "camelCase")]
    Node {
        node_id: Uuid,
        pin: String,
    },
    Output {
        pin: String,
    },
}

#[derive(Clone, Debug, PartialEq, Deserialize, TS)]
#[serde(
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub(crate) enum EffectEdit {
    /// Pins wired to a removed node go back to their default.
    RemoveNodes(Vec<Uuid>),
    ConnectPins {
        pin: PinAddress,
        wire: Wire,
    },
    DisconnectPin {
        pin: PinAddress,
    },
    /// Pins wired to a result the new form lacks go back to their default.
    SetForm {
        form: Form,
    },
}

impl Effect {
    pub(crate) fn apply(&mut self, edit: EffectEdit) -> Result<(), EffectError> {
        match edit {
            EffectEdit::RemoveNodes(ids) => self.remove_nodes(&ids)?,
            EffectEdit::ConnectPins { pin, wire } => match pin {
                PinAddress::Node { node_id, pin } => {
                    self.set_wire(node_id, &pin, wire.node, &wire.result)?;
                }
                PinAddress::Output { pin } => {
                    self.set_output_wire(&pin, wire.node, &wire.result)?;
                }
            },
            EffectEdit::DisconnectPin { pin } => match pin {
                PinAddress::Node { node_id, pin } => self.node_mut(node_id)?.disconnect(&pin)?,
                PinAddress::Output { pin } => self.disconnect_output(&pin)?,
            },
            EffectEdit::SetForm { form } => self.set_form(form)?,
        }
        self.check()
    }

    fn remove_nodes(&mut self, ids: &[Uuid]) -> Result<(), EffectError> {
        if ids.is_empty() {
            return Err(EffectError::NoNodesToRemove);
        }
        for id in ids {
            if self.node(*id)?.as_place().is_some() {
                return Err(EffectError::PlaceNotRemovable);
            }
        }
        let removed: HashSet<Uuid> = ids.iter().copied().collect();
        self.nodes.retain(|placed| !removed.contains(&placed.id));
        self.unwire(&|wire| removed.contains(&wire.node));
        Ok(())
    }

    fn set_form(&mut self, form: Form) -> Result<(), EffectError> {
        let Some(placed) = self
            .nodes
            .iter_mut()
            .find(|placed| placed.node.as_place().is_some())
        else {
            return Err(EffectError::PlaceCount { count: 0 });
        };
        let place_id = placed.id;
        placed.node = Node::place(PlaceNode::new(form));
        self.unwire(&|wire| {
            wire.node == place_id
                && !form
                    .results()
                    .iter()
                    .any(|result| result.name == wire.result)
        });
        Ok(())
    }

    fn unwire(&mut self, gone: &dyn Fn(&Wire) -> bool) {
        for placed in self.nodes.iter_mut() {
            placed.node.unwire(gone);
        }
        let definitions = self.effect_type.output_pins();
        for (definition, pin) in definitions.iter().zip(&mut self.output) {
            if pin.wire().is_some_and(gone) {
                *pin = Pin::assigned(definition.default);
            }
        }
    }

    fn disconnect_output(&mut self, pin: &str) -> Result<(), EffectError> {
        let (index, definition) = self.effect_type.output_pin(pin)?;
        match self.output.get_mut(index) {
            Some(found) if found.wire().is_some() => {
                *found = Pin::assigned(definition.default);
                Ok(())
            }
            _ => Err(EffectError::NotWired {
                pin: pin.to_string(),
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{EffectEdit, PinAddress};
    use crate::model::effect::{
        ControlKind, ControlNode, EditorPosition, Effect, EffectError, EffectType, Node, Parameter,
        PinSource, PinValue, PlacedNode, Wire,
    };
    use crate::node::PinError;
    use crate::value::{NoteValue, Percent, Value, ValueKind};
    use uuid::Uuid;

    const CYCLE: Uuid = Uuid::from_u128(1);
    const SINE: Uuid = Uuid::from_u128(2);

    fn placed(id: Uuid, type_name: &str) -> PlacedNode {
        PlacedNode {
            id,
            position: Some(EditorPosition { x: 0.0, y: 0.0 }),
            label: None,
            node: Node::new(type_name).unwrap(),
        }
    }

    fn control(id: Uuid, name: &str, default: PinValue) -> PlacedNode {
        PlacedNode {
            id,
            position: None,
            label: None,
            node: Node::control(ControlNode::holding(id, name, default)),
        }
    }

    fn pin(node_id: Uuid, pin: &str) -> PinAddress {
        PinAddress::Node {
            node_id,
            pin: pin.to_string(),
        }
    }

    fn wire(node: Uuid, result: &str) -> Wire {
        Wire {
            node,
            result: result.to_string(),
        }
    }

    /// A beat cycle `Rate` into Sine into the dimmer.
    fn chain() -> Effect {
        let mut effect = Effect::new(Uuid::from_u128(9), "Chain".into(), EffectType::Dim);
        effect.push_node(control(
            CYCLE,
            "Rate",
            PinValue::NoteValue(NoteValue::new(1, 4)),
        ));
        effect.push_node(placed(SINE, "Sine"));
        effect.set_wire(SINE, "phase", CYCLE, "phase").unwrap();
        effect.set_output_wire("level", SINE, "out").unwrap();
        effect
    }

    fn output(pin: &str) -> PinAddress {
        PinAddress::Output {
            pin: pin.to_string(),
        }
    }

    fn level(effect: &Effect) -> &PinSource {
        effect.output_pins()[0].1.source()
    }

    #[test]
    fn removing_a_node_resets_the_pins_it_fed_and_drops_its_control() {
        let mut effect = chain();
        effect.apply(EffectEdit::RemoveNodes(vec![CYCLE])).unwrap();
        assert!(effect.clip_parameters().is_empty());
        let sine = effect.node(SINE).unwrap().pin("phase").unwrap();
        assert!(matches!(
            sine.source(),
            PinSource::Assign(Value::Percent(_))
        ));
        effect.apply(EffectEdit::RemoveNodes(vec![SINE])).unwrap();
        assert_eq!(level(&effect), &PinSource::Assign(Percent::ONE.into()));
        assert!(!effect.gives_light());
        assert_eq!(
            effect.apply(EffectEdit::RemoveNodes(vec![SINE])),
            Err(EffectError::NodeNotFound(SINE))
        );

        let mut wash = Effect::new(Uuid::from_u128(9), "Wash".into(), EffectType::Color);
        let (hue, saturation) = (Uuid::from_u128(0xa1), Uuid::from_u128(0xa2));
        let half = PinValue::Percent(Percent::HALF);
        let parameters = [(hue, "Key"), (saturation, "Paleness")];
        let color = ControlNode::new(
            ControlKind::Color,
            parameters
                .map(|(id, name)| Parameter::new(id, name.into(), half))
                .into(),
        );
        wash.push_node(PlacedNode {
            id: CYCLE,
            position: None,
            label: None,
            node: Node::control(color.unwrap()),
        });
        wash.set_output_wire("hue", CYCLE, "hue").unwrap();
        wash.set_output_wire("saturation", CYCLE, "saturation")
            .unwrap();
        wash.apply(EffectEdit::RemoveNodes(vec![CYCLE])).unwrap();
        assert!(wash.clip_parameters().is_empty());
        assert!(!wash.gives_light());
    }

    #[test]
    fn another_form_takes_the_wires_off_the_results_that_go_away() {
        use crate::model::Form;
        let multiply = Uuid::from_u128(6);
        let mut effect = chain();
        effect.push_node(placed(multiply, "Multiply"));
        let (place, _) = effect.place().unwrap();
        effect
            .apply(EffectEdit::SetForm { form: Form::Area })
            .unwrap();
        effect.set_wire(multiply, "a", place, "x").unwrap();
        effect.set_wire(multiply, "b", place, "y").unwrap();
        effect.set_output_wire("level", place, "y").unwrap();

        effect
            .apply(EffectEdit::SetForm { form: Form::Line })
            .unwrap();
        assert_eq!(effect.form(), Form::Line);
        let chase = Uuid::from_u128(7);
        effect.push_node(placed(chase, "ChaseStep"));
        effect.set_wire(chase, "index", place, "xIndex").unwrap();
        let node = effect.node(multiply).unwrap();
        assert_eq!(node.pin("a").unwrap().wire(), Some(&wire(place, "x")));
        assert!(matches!(
            node.pin("b").unwrap().source(),
            PinSource::Assign(Value::Percent(_))
        ));
        assert!(!effect.gives_light());

        effect
            .apply(EffectEdit::SetForm { form: Form::Point })
            .unwrap();
        for (node, pin) in [(multiply, "a"), (chase, "index")] {
            let pin = effect.node(node).unwrap().pin(pin).unwrap();
            assert!(pin.wire().is_none(), "{pin:?}");
        }
        assert_eq!(
            effect.set_wire(multiply, "a", place, "x"),
            Err(EffectError::UnknownResult {
                node_type: "Place",
                result: "x".into()
            })
        );
    }

    #[test]
    fn the_place_stays_when_nodes_are_removed() {
        let mut effect = chain();
        let (place, _) = effect.place().unwrap();
        assert_eq!(
            effect.apply(EffectEdit::RemoveNodes(vec![SINE, place])),
            Err(EffectError::PlaceNotRemovable)
        );
        assert!(effect.node(SINE).is_ok());
    }

    #[test]
    fn a_control_feeds_only_pins_of_its_kind() {
        let level = Uuid::from_u128(7);
        let mut effect = chain();
        effect.push_node(control(level, "Level", PinValue::Percent(Percent::ONE)));
        assert_eq!(
            effect.apply(EffectEdit::ConnectPins {
                pin: pin(SINE, "phase"),
                wire: wire(CYCLE, "step"),
            }),
            Err(EffectError::Pin(PinError::KindMismatch {
                pin: "phase".into(),
                expected: ValueKind::Percent,
                found: ValueKind::Step,
            }))
        );
        assert_eq!(
            effect.apply(EffectEdit::ConnectPins {
                pin: pin(SINE, "phase"),
                wire: wire(CYCLE, "out"),
            }),
            Err(EffectError::UnknownResult {
                node_type: "Control",
                result: "out".into(),
            })
        );
        effect
            .apply(EffectEdit::ConnectPins {
                pin: pin(SINE, "phase"),
                wire: wire(level, "out"),
            })
            .unwrap();
        effect
            .apply(EffectEdit::ConnectPins {
                pin: output("level"),
                wire: wire(level, "out"),
            })
            .unwrap();
    }

    #[test]
    fn the_output_has_the_pins_of_the_effect_type_and_each_takes_a_percent() {
        let hue = Uuid::from_u128(7);
        let mut effect = Effect::new(Uuid::from_u128(9), "Wash".into(), EffectType::Color);
        effect.push_node(placed(SINE, "Sine"));
        effect.push_node(control(hue, "Hue", PinValue::Percent(Percent::HALF)));
        effect.push_node(control(
            CYCLE,
            "Width",
            PinValue::Step(crate::value::Step::new(1)),
        ));
        assert_eq!(
            effect.apply(EffectEdit::ConnectPins {
                pin: output("level"),
                wire: wire(SINE, "out"),
            }),
            Err(EffectError::UnknownInput {
                node_type: "Output",
                pin: "level".into(),
            })
        );
        assert_eq!(
            effect.apply(EffectEdit::ConnectPins {
                pin: output("saturation"),
                wire: wire(CYCLE, "out"),
            }),
            Err(EffectError::Pin(PinError::KindMismatch {
                pin: "saturation".into(),
                expected: ValueKind::Percent,
                found: ValueKind::Step,
            }))
        );
        // A hue is a percent, so any percent wire fits.
        for (pin, source) in [("hue", SINE), ("saturation", hue), ("hue", hue)] {
            effect
                .apply(EffectEdit::ConnectPins {
                    pin: output(pin),
                    wire: wire(source, "out"),
                })
                .unwrap();
        }
    }

    #[test]
    fn an_output_pin_without_a_wire_keeps_a_fixed_value() {
        let mut effect = Effect::new(Uuid::from_u128(9), "Wash".into(), EffectType::Color);
        let pins: Vec<_> = effect
            .output_pins()
            .into_iter()
            .map(|(name, pin)| (name, pin.source().clone()))
            .collect();
        assert_eq!(
            pins,
            [
                ("hue", PinSource::Assign(Percent::ZERO.into())),
                ("saturation", PinSource::Assign(Percent::ONE.into())),
            ]
        );
        effect
            .set_output_value("saturation", Percent::HALF.into())
            .unwrap();
        assert!(!effect.gives_light(), "a fixed value is no wire");
        effect.push_node(placed(SINE, "Sine"));
        effect.set_output_wire("hue", SINE, "out").unwrap();
        assert!(effect.gives_light());
        let motion = Effect::new(Uuid::from_u128(8), "Look".into(), EffectType::Motion);
        for (_, pin) in motion.output_pins() {
            assert_eq!(pin.source(), &PinSource::Assign(Percent::HALF.into()));
        }
    }

    #[test]
    fn taking_a_wire_off_puts_the_default_back() {
        let mut effect = chain();
        effect
            .apply(EffectEdit::DisconnectPin {
                pin: pin(SINE, "phase"),
            })
            .unwrap();
        let phase = effect.node(SINE).unwrap().pin("phase").unwrap();
        assert!(matches!(phase.source(), PinSource::Assign(_)));
        assert_eq!(
            effect.apply(EffectEdit::DisconnectPin {
                pin: pin(SINE, "phase"),
            }),
            Err(EffectError::NotWired {
                pin: "phase".into()
            })
        );
        effect
            .apply(EffectEdit::DisconnectPin {
                pin: output("level"),
            })
            .unwrap();
        assert_eq!(level(&effect), &PinSource::Assign(Percent::ONE.into()));
        assert_eq!(
            effect.apply(EffectEdit::DisconnectPin {
                pin: output("level"),
            }),
            Err(EffectError::NotWired {
                pin: "level".into()
            })
        );
    }

    #[test]
    fn a_wire_that_closes_a_loop_is_rejected() {
        let mut effect = chain();
        let invert = Uuid::from_u128(5);
        effect.push_node(placed(invert, "Invert"));
        effect.set_wire(SINE, "phase", invert, "out").unwrap();
        assert_eq!(
            effect.set_wire(invert, "input", SINE, "out"),
            Err(EffectError::WireLoop { node: invert })
        );
        assert_eq!(
            effect.set_wire(SINE, "phase", SINE, "out"),
            Err(EffectError::WireLoop { node: SINE })
        );
    }
}
