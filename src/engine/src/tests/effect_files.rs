//! Effect files: pins, Controls and their order, and the checks a stored effect must pass.

use crate::model::{
    ControlNode, EditorPosition, Effect, EffectError, EffectFile, EffectType, Form, Node, PinValue,
    PlacedNode,
};
use crate::persistence::{PersistenceError, read_document, write_document};
use crate::value::{Percent, Seed};
use uuid::Uuid;

fn read_effect(text: &str) -> Result<Effect, PersistenceError> {
    let file = read_document::<EffectFile>(text)?;
    Ok(file.into_effect(Uuid::from_u128(4), "New Effect".into()))
}

fn roundtrip(effect: &Effect) -> Effect {
    let text = write_document(&EffectFile::of(effect.clone())).unwrap();
    let file = read_document::<EffectFile>(&text);
    let file = file.unwrap_or_else(|error| panic!("{error}\n{text}"));
    file.into_effect(effect.id, effect.name.clone())
}

#[test]
fn the_output_has_only_the_pins_of_the_effect_type() {
    let with_output = |effect_type: &str, output: &str| {
        format!(
            r#"{{
            "formatVersion": 1,
            "type": "{effect_type}",
            "nodes": [{{"id": "00000000-0000-0000-0000-0000000000f0", "type": "Place", "place": {{"form": "point"}}}}],
            "output": {output}
        }}"#
        )
    };
    let rejected = |effect_type: &str, output: &str| {
        read_effect(&with_output(effect_type, output))
            .unwrap_err()
            .to_string()
    };
    let error = rejected("color", r#"{"level": {"assign": {"percent": 0.5}}}"#);
    assert!(
        error.contains("output, pin level: Output has no input `level`."),
        "{error}"
    );
    let error = rejected("color", r#"{"position": {"x": 0.0, "y": 0.0}}"#);
    assert!(error.starts_with("output.position"), "{error}");
    let error = rejected("dim", r#"{"level": {"assign": {"step": 2}}}"#);
    assert!(
        error.contains("output, pin level: Pin `level` takes Percent, not Step."),
        "{error}"
    );
    for (effect_type, output) in [
        ("dim", r#"{"level": {"assign": {"percent": 0.5}}}"#),
        (
            "color",
            r#"{"hue": {"assign": {"percent": 0.75}}, "saturation": {"assign": {"percent": 0.8}}}"#,
        ),
        (
            "motion",
            r#"{"pan": {"assign": {"percent": 0.25}}, "tilt": {"assign": {"percent": 0.75}}}"#,
        ),
    ] {
        let effect = read_effect(&with_output(effect_type, output)).unwrap();
        let stored = serde_json::to_value(&effect).unwrap();
        let expected: serde_json::Value = serde_json::from_str(output).unwrap();
        assert_eq!(stored["output"], expected);
        assert_eq!(roundtrip(&effect), effect);
    }
    // A missing pin keeps its fixed value and is written with it.
    let effect = read_effect(&with_output("color", "{}")).unwrap();
    assert_eq!(
        serde_json::to_value(&effect).unwrap()["output"],
        serde_json::json!({
            "hue": {"assign": {"percent": 0.0}},
            "saturation": {"assign": {"percent": 1.0}},
        })
    );
    assert_eq!(roundtrip(&effect), effect);
}

fn control(id: Uuid, name: &str) -> PlacedNode {
    PlacedNode {
        id,
        position: None,
        label: None,
        node: Node::control(ControlNode::holding(
            id,
            name,
            PinValue::Percent(Percent::ONE),
        )),
    }
}

#[test]
fn a_fresh_copy_renames_control_ids_in_wires() {
    let level = Uuid::from_u128(0xe1);
    let mut effect = Effect::new(Uuid::from_u128(4), "New Effect".into(), EffectType::Dim);
    effect.push_node(control(level, "Level"));
    effect.set_output_wire("level", level, "out").unwrap();
    let copy = effect.with_fresh_ids(Uuid::new_v4(), &mut Uuid::new_v4);
    let fresh = copy.parameters().next().unwrap().id;
    assert_ne!(fresh, level);
    let wired = copy.output_pins()[0].1.wire().map(|wire| wire.node);
    assert_eq!(wired, Some(fresh));
    assert_eq!(roundtrip(&copy), copy);

    // Both parameters of a color are renamed.
    let (hue, saturation) = (Uuid::from_u128(0xa1), Uuid::from_u128(0xa2));
    let controls = [color_control(0xa1, 0xa2)];
    let text = effect_with_controls(&controls);
    let mut effect = read_effect(&text).unwrap();
    let node = Uuid::from_u128(1);
    effect
        .set_output_wire("saturation", node, "saturation")
        .unwrap();
    let copy = effect.with_fresh_ids(Uuid::new_v4(), &mut Uuid::new_v4);
    let mut renamed = copy.parameters().map(|parameter| parameter.id);
    assert!(renamed.all(|id| id != hue && id != saturation));
    let names: Vec<_> = copy.parameters().map(|p| &*p.name).collect();
    assert_eq!(names, ["Key", "Paleness"]);
    let wired = copy.output_pins()[1].1.wire().cloned().unwrap();
    assert_ne!(wired.node, node);
    assert_eq!(wired.result, "saturation");
    assert_eq!(roundtrip(&copy), copy);
}

fn one_node(node: &str) -> String {
    format!(
        r#"{{"formatVersion": 1, "type": "dim", "nodes": [{{"id": "00000000-0000-0000-0000-0000000000f0", "type": "Place", "place": {{"form": "point"}}}},{node}],
        "output": {{}}}}"#
    )
}

#[test]
fn a_control_needs_its_settings_and_only_a_control_has_them() {
    let read = |node: &str| read_effect(&one_node(node)).unwrap_err().to_string();
    let bare = read(r#"{"id": "00000000-0000-0000-0000-000000000001", "type": "Control"}"#);
    assert!(
        bare.contains("A Control needs its `control` settings: its kind, name and default."),
        "{bare}"
    );
    let sine = read(
        r#"{"id": "00000000-0000-0000-0000-000000000001", "type": "Sine",
        "position": {"x": 0.0, "y": 0.0}, "control": {"kind": "level", "parameters": [{"id": "00000000-0000-0000-0000-000000000001", "name": "Level", "default": {"percent": 1.0}}]}}"#,
    );
    assert!(
        sine.contains("Only a Control has `control` settings"),
        "{sine}"
    );

    let (hue, saturation) = (Uuid::from_u128(0xa1), Uuid::from_u128(0xa2));
    let controls = [color_control(0xa1, 0xa2)];
    let text = effect_with_controls(&controls);
    let effect = read_effect(&text).unwrap();
    let names: Vec<_> = effect
        .parameters()
        .map(|parameter| (parameter.id, parameter.name.clone()))
        .collect();
    assert_eq!(
        names,
        [
            (hue, "Key".to_string()),
            (saturation, "Paleness".to_string())
        ]
    );
    let stored: serde_json::Value =
        serde_json::from_str(&write_document(&EffectFile::of(effect.clone())).unwrap()).unwrap();
    assert_eq!(
        stored["nodes"][1],
        serde_json::json!({
            "id": "00000000-0000-0000-0000-000000000001",
            "type": "Control",
            "control": {
                "kind": "color",
                "parameters": [{"id": hue, "name": "Key", "default": {"percent": 0.75}}, {"id": saturation, "name": "Paleness", "default": {"percent": 0.8}}]
            },
        })
    );
    assert_eq!(roundtrip(&effect), effect);

    let twice = effect_with_controls(&[color_control(0xa1, 0xa1)]);
    let error = read_effect(&twice).unwrap_err().to_string();
    assert!(
        error.contains(&format!(
            "Parameter id {hue} is taken twice in this effect."
        )),
        "{error}"
    );
}

#[test]
fn the_graph_shows_controls_and_the_place_in_its_rail_and_every_other_node_by_position() {
    let read = |node: &str| read_effect(&one_node(node)).unwrap_err().to_string();
    let placed_control = read_effect(
        &one_node(
            r#"{"id": "00000000-0000-0000-0000-000000000001", "type": "Control",
            "position": {"x": 0.0, "y": 0.0}, "control": {"kind": "level", "parameters": [{"id": "00000000-0000-0000-0000-000000000001", "name": "Level", "default": {"percent": 1.0}}]}}"#,
        ),
    )
    .unwrap_err()
    .to_string();
    assert!(
        placed_control.contains("has a position; the graph shows it in its control rail"),
        "{placed_control}"
    );
    let floating = read(r#"{"id": "00000000-0000-0000-0000-000000000001", "type": "Sine"}"#);
    assert!(floating.contains("has no position"), "{floating}");
}

#[test]
fn a_node_keeps_its_label_and_a_control_has_its_name_instead() {
    let sine = |label: &str| {
        one_node(&format!(
            r#"{{"id": "00000000-0000-0000-0000-000000000001", "type": "Sine",
            "position": {{"x": 0.0, "y": 0.0}}, "label": {label}}}"#
        ))
    };
    let effect = read_effect(&sine(r#""Wave X""#)).unwrap();
    assert_eq!(effect.nodes()[1].label.as_deref(), Some("Wave X"));
    assert_eq!(roundtrip(&effect), effect);
    let blank = read_effect(&sine(r#""  ""#)).unwrap_err().to_string();
    assert!(blank.contains("has an empty label"), "{blank}");
    let control = read_effect(
        &one_node(
            r#"{"id": "00000000-0000-0000-0000-000000000001", "type": "Control", "label": "Parameter",
            "control": {"kind": "level", "parameters": [{"id": "00000000-0000-0000-0000-000000000001", "name": "Level", "default": {"percent": 1.0}}]}}"#,
        ),
    )
    .unwrap_err()
    .to_string();
    assert!(
        control.contains("has a label; a Control has its own name"),
        "{control}"
    );
}

#[test]
fn a_seed_is_a_setting_of_the_random_nodes_without_a_pin() {
    let random = |seed: &str| {
        one_node(&format!(
            r#"{{"id": "00000000-0000-0000-0000-000000000001", "type": "Random",
            "position": {{"x": 0.0, "y": 0.0}}{seed}}}"#
        ))
    };
    let effect = read_effect(&random(r#", "seed": 7"#)).unwrap();
    assert_eq!(effect.nodes()[1].node.seed(), Some(Seed::new(7)));
    assert_eq!(roundtrip(&effect), effect);
    let unseeded = read_effect(&random("")).unwrap_err().to_string();
    assert!(unseeded.contains("Random needs its Seed."), "{unseeded}");
    let sine = read_effect(&one_node(
        r#"{"id": "00000000-0000-0000-0000-000000000001", "type": "Sine",
        "position": {"x": 0.0, "y": 0.0}, "seed": 7}"#,
    ))
    .unwrap_err()
    .to_string();
    assert!(sine.contains("Sine has no Seed"), "{sine}");

    let mut effect = Effect::new(Uuid::from_u128(4), "New Effect".into(), EffectType::Dim);
    effect.push_node(PlacedNode {
        id: Uuid::from_u128(1),
        position: Some(EditorPosition { x: 0.0, y: 0.0 }),
        label: None,
        node: Node::new("Random").unwrap(),
    });
    effect.push_node(control(Uuid::from_u128(2), "Level"));
    assert_eq!(
        effect.set_wire(Uuid::from_u128(1), "seed", Uuid::from_u128(2), "out"),
        Err(EffectError::UnknownInput {
            node_type: "Random",
            pin: "seed".into()
        })
    );
}

#[test]
fn the_stops_of_a_gradient_are_a_setting_that_must_be_whole_and_in_order() {
    let gradient = |stops: &str| {
        one_node(&format!(
            r#"{{"id": "00000000-0000-0000-0000-000000000001", "type": "Gradient",
            "position": {{"x": 0.0, "y": 0.0}}{stops}}}"#
        ))
    };
    let read_error = |text: String| read_effect(&text).unwrap_err().to_string();
    let stop = |position: f32| format!(r#"{{"position": {position}, "hue": 0, "saturation": 1}}"#);
    let stops = |positions: &[f32]| {
        let list: Vec<String> = positions.iter().map(|position| stop(*position)).collect();
        format!(r#", "stops": [{}]"#, list.join(", "))
    };

    let effect = read_effect(&gradient(&stops(&[0.0, 0.5, 0.5, 1.0]))).unwrap();
    assert_eq!(effect.nodes()[1].node.stops().unwrap().as_slice().len(), 4);
    assert_eq!(roundtrip(&effect), effect);

    let missing = read_error(gradient(""));
    assert!(missing.contains("Gradient needs its stops."), "{missing}");
    let unordered = read_error(gradient(&stops(&[0.0, 0.6, 0.4])));
    assert!(
        unordered.contains("Stop 3 sits before stop 2"),
        "{unordered}"
    );
    let sine = read_error(one_node(&format!(
        r#"{{"id": "00000000-0000-0000-0000-000000000001", "type": "Sine",
        "position": {{"x": 0.0, "y": 0.0}}{}}}"#,
        stops(&[0.0, 1.0])
    )));
    assert!(sine.contains("Sine has no stops"), "{sine}");
}

/// A Color effect with one Control per entry of `controls`. A parameter with the id `NODE` gets the
/// id of its node.
fn effect_with_controls(controls: &[String]) -> String {
    let nodes: Vec<String> = controls
        .iter()
        .enumerate()
        .map(|(index, control)| {
            let id = Uuid::from_u128(index as u128 + 1);
            let control = control.replace("NODE", &id.to_string());
            format!(r#"{{"id": "{id}", "type": "Control", "control": {control}}}"#)
        })
        .collect();
    format!(
        r#"{{"formatVersion": 1, "type": "color", "nodes": [{{"id": "00000000-0000-0000-0000-0000000000f0", "type": "Place", "place": {{"form": "point"}}}},{}], "output": {{}}}}"#,
        nodes.join(",")
    )
}

fn one_parameter(kind: &str, default: &str) -> String {
    format!(
        r#"{{"kind": "{kind}", "parameters": [{{"id": "NODE", "name": "X", "default": {default}}}]}}"#
    )
}

fn color_control(hue: u128, saturation: u128) -> String {
    format!(
        r#"{{"kind": "color",
            "parameters": [{{"id": "{}", "name": "Key", "default": {{"percent": 0.75}}}}, {{"id": "{}", "name": "Paleness", "default": {{"percent": 0.8}}}}]
        }}"#,
        Uuid::from_u128(hue),
        Uuid::from_u128(saturation)
    )
}

const LEVEL: &str = r#"{"percent": 0.5}"#;

#[test]
fn an_effect_has_8_places_for_the_parameters_of_its_eight_kinds_of_controls() {
    let kinds = [
        ("motion", LEVEL),
        ("hue", r#"{"percent": 0.75}"#),
        ("temperature", LEVEL),
        ("step", r#"{"step": 2}"#),
        (
            "beatCycle",
            r#"{"noteValue": {"numerator": 1, "denominator": 4}}"#,
        ),
        ("timeCycle", r#"{"milliseconds": 500}"#),
    ];
    // Six Controls with one parameter and a color fill the eight places. The remaining kind, a
    // level, fills the effects below.
    let mut controls: Vec<String> = kinds
        .iter()
        .map(|(kind, default)| one_parameter(kind, default))
        .collect();
    controls.push(color_control(0xa1, 0xa2));
    let effect = read_effect(&effect_with_controls(&controls)).unwrap();
    assert_eq!(effect.parameters().count(), 8);
    assert_eq!(roundtrip(&effect), effect);

    let rejected = |controls: &[String]| {
        read_effect(&effect_with_controls(controls))
            .unwrap_err()
            .to_string()
    };
    let nine = vec![one_parameter("level", LEVEL); 9];
    let error = rejected(&nine);
    assert!(
        error.contains("Level needs one place, none is left."),
        "{error}"
    );
    let mut seven_and_a_color = vec![one_parameter("level", LEVEL); 7];
    seven_and_a_color.push(color_control(0xa1, 0xa2));
    let error = rejected(&seven_and_a_color);
    assert!(
        error.contains("Color needs two places, one is left."),
        "{error}"
    );
}

/// Its Output has no wire.
fn effect_with_nodes(nodes: &str) -> String {
    format!(
        r#"{{
        "formatVersion": 1,
        "type": "dim",
        "nodes": [{nodes}],
        "output": {{}}
    }}"#
    )
}

fn place_node(id: u8, settings: &str) -> String {
    format!(r#"{{"id": "00000000-0000-0000-0000-0000000000f{id}", "type": "Place"{settings}}}"#)
}

#[test]
fn an_effect_has_exactly_one_place_which_holds_its_form() {
    let line = r#", "place": {"form": "line"}"#;
    let effect = read_effect(&effect_with_nodes(&place_node(0, line))).unwrap();
    assert_eq!(effect.form(), Form::Line);
    assert_eq!(roundtrip(&effect), effect);

    let rejected = |nodes: &str| {
        read_effect(&effect_with_nodes(nodes))
            .unwrap_err()
            .to_string()
    };
    assert!(rejected("").contains("An effect has exactly one Place, not 0."));
    let two = format!("{},{}", place_node(0, line), place_node(1, line));
    assert!(rejected(&two).contains("An effect has exactly one Place, not 2."));
    assert!(rejected(&place_node(0, "")).contains("A Place needs its form."));
    // The Place holds no axes, because each clip chooses its own.
    let with_axes =
        r#", "place": {"form": "line", "default": {"x": {"axis": "row", "direction": "forward"}}}"#;
    assert!(
        rejected(&place_node(0, with_axes)).contains("unknown field `default`"),
        "{}",
        rejected(&place_node(0, with_axes))
    );
    let labelled = format!(r#", "label": "Place"{line}"#);
    assert!(rejected(&place_node(0, &labelled)).contains("The Place has a label"));
    let on_the_canvas = format!(r#", "position": {{"x": 0.0, "y": 0.0}}{line}"#);
    assert!(
        rejected(&place_node(0, &on_the_canvas))
            .contains("has a position; the graph shows it in its control rail.")
    );
    let on_a_sine = place_node(0, line).replace(r#""type": "Place""#, r#""type": "Sine""#);
    assert!(rejected(&on_a_sine).contains("Only a Place has a form, not Sine."));
}

/// Input `pin` of the node is wired to `result` of the Place.
fn wired_to_the_place(form: &str, node_type: &str, pin: &str, result: &str) -> String {
    let nodes = format!(
        r#"{},
        {{
            "id": "00000000-0000-0000-0000-0000000000c1",
            "type": "{node_type}",
            "position": {{"x": 0.0, "y": 0.0}},
            "pins": {{"{pin}": {{"wire": {{"node": "00000000-0000-0000-0000-0000000000f0", "result": "{result}"}}}}}}
        }}"#,
        place_node(0, &format!(r#", "place": {{"form": "{form}"}}"#))
    );
    effect_with_nodes(&nodes)
}

#[test]
fn a_wire_reads_only_what_the_form_gives() {
    let read = |form: &str, result: &str| {
        read_effect(&wired_to_the_place(form, "Sine", "phase", result))
            .map_err(|error| error.to_string())
    };
    assert!(read("line", "x").is_ok());
    let error = read("line", "y").unwrap_err();
    assert!(error.contains("Place has no result `y`."), "{error}");
    let error = read("point", "x").unwrap_err();
    assert!(error.contains("Place has no result `x`."), "{error}");
    assert!(read("area", "y").is_ok());
}

#[test]
fn a_chase_takes_the_index_of_the_place_and_only_by_wire() {
    let read = |form: &str, node_type: &str, pin: &str, result: &str| {
        read_effect(&wired_to_the_place(form, node_type, pin, result))
            .map_err(|error| error.to_string())
    };
    for chase in ["ChaseWindow", "ChaseStep"] {
        let along_x = read("line", chase, "index", "xIndex").unwrap();
        assert_eq!(roundtrip(&along_x), along_x);
        assert!(read("area", chase, "index", "yIndex").is_ok());
        let error = read("line", chase, "index", "yIndex").unwrap_err();
        assert!(error.contains("Place has no result `yIndex`."), "{error}");
        // An index is no percent, so neither fits the input of the other.
        let error = read("line", chase, "index", "x").unwrap_err();
        assert!(
            error.contains("Pin `index` takes LightIndex, not Percent."),
            "{error}"
        );
    }
    let error = read("line", "Sine", "phase", "xIndex").unwrap_err();
    assert!(
        error.contains("Pin `phase` takes Percent, not LightIndex."),
        "{error}"
    );

    // A chase without its wire is half-built but valid: it is stored without the index and reads
    // the same again.
    let unwired = effect_with_nodes(&format!(
        r#"{},
        {{"id": "00000000-0000-0000-0000-0000000000c1", "type": "ChaseWindow", "position": {{"x": 0.0, "y": 0.0}}}}"#,
        place_node(0, r#", "place": {"form": "point"}"#)
    ));
    let effect = read_effect(&unwired).unwrap();
    let stored = serde_json::to_value(&effect).unwrap();
    assert!(
        stored["nodes"][1]["pins"].get("index").is_none(),
        "{stored}"
    );
    assert_eq!(roundtrip(&effect), effect);
    let fixed = unwired.replace(
        r#""type": "ChaseWindow","#,
        r#""type": "ChaseWindow", "pins": {"index": {"assign": {"step": 1}}},"#,
    );
    let error = read_effect(&fixed).unwrap_err().to_string();
    assert!(error.contains("Pin `index` takes only a wire."), "{error}");
}
