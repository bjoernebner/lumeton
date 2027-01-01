//! Puts together what ships: the cleaned type where there is one, else the made one. It needs no
//! source, so whoever cleans types can run it after every lamp.

use super::lamps::{Judged, Lamp, Verdict, Verdicts};
use super::sources::Origin;
use super::texts_in;
use crate::model::FixtureTypeFile;
use crate::persistence::{read_document, write_document};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

pub(super) const GENERATED: &str = "generated";
pub(super) const CLEANED: &str = "cleaned";
pub(super) const LAMPS: &str = "lamps.jsonl";
pub(super) const VERDICTS: &str = "verdicts.json";

#[derive(Debug)]
pub(super) struct Assembled {
    /// The text of each type by its place in the library.
    pub types: BTreeMap<String, String>,
    /// With the source files filled in.
    pub verdicts: Verdicts,
    /// One line for each verdict whose source is another one now or gives no such type. What was
    /// decided before still ships.
    pub to_decide: Vec<String>,
    counts: BTreeMap<Origin, Counts>,
}

#[derive(Debug, Default)]
struct Counts {
    lamps: BTreeSet<String>,
    types: usize,
    shipped_lamps: BTreeSet<String>,
    shipped: usize,
    cleaned: usize,
    unusable: usize,
    held_back: BTreeMap<String, usize>,
    without_type: usize,
}

/// `folder` holds the made and the cleaned types with their lamps and verdicts.
///
/// # Errors
///
/// Every place where the cleaned types and the verdicts do not fit together.
pub(super) fn assembled(folder: &Path) -> Result<Assembled, String> {
    let lamps = std::fs::read_to_string(folder.join(LAMPS)).expect(LAMPS);
    let lamps = lamps.lines().map(|line| {
        let lamp: Lamp = serde_json::from_str(line).expect(LAMPS);
        (lamp.lamp.clone(), lamp)
    });
    let lamps: BTreeMap<String, Lamp> = lamps.collect();
    let text = std::fs::read_to_string(folder.join(VERDICTS)).expect(VERDICTS);
    let mut verdicts: Verdicts =
        serde_json::from_str(&text).map_err(|error| format!("{VERDICTS}: {error}"))?;
    let generated = texts_in(&folder.join(GENERATED));
    let mut to_decide = Vec::new();
    for (name, judged) in &mut verdicts {
        let Some(lamp) = lamps.get(name) else {
            to_decide.push(format!("{name}: its source file is gone"));
            continue;
        };
        to_decide.extend(change_since(judged, lamp));
        let paths = judged.types.keys().map(|of| Lamp::path_of(name, of));
        let gone = paths.filter(|path| !generated.contains_key(path));
        to_decide.extend(gone.map(|path| format!("{path}: no mode gives this type")));
    }

    let cleaned = texts_in(&folder.join(CLEANED));
    let mut problems = problems_of(&cleaned, &verdicts);
    let mut types = BTreeMap::new();
    let mut counts: BTreeMap<Origin, Counts> = BTreeMap::new();
    for lamp in lamps.values() {
        let counts = counts.entry(Origin::of_file(&lamp.file)).or_default();
        counts.without_type += lamp.without_type.len();
    }
    for (path, text) in generated {
        let (lamp, name) = Lamp::of_path(&path).ok_or_else(|| format!("{path} is out of place"))?;
        let Some(made) = lamps.get(lamp) else {
            problems.push(format!("{path} has no line in {LAMPS}"));
            continue;
        };
        let counts = counts.entry(Origin::of_file(&made.file)).or_default();
        counts.types += 1;
        counts.lamps.insert(lamp.to_owned());
        let verdict = verdicts.get(lamp).and_then(|judged| judged.types.get(name));
        match (verdict, made.held_back.get(name)) {
            (Some(Verdict::Unusable(_)), _) => counts.unusable += 1,
            (Some(Verdict::Cleaned), _) => counts.cleaned += 1,
            (None, Some(reason)) => *counts.held_back.entry(reason.clone()).or_default() += 1,
            (Some(Verdict::Good), _) | (None, None) => {
                types.insert(path.clone(), text);
            }
        }
        if types.contains_key(&path) || verdict == Some(&Verdict::Cleaned) {
            counts.shipped += 1;
            counts.shipped_lamps.insert(lamp.to_owned());
        }
    }
    for (path, text) in cleaned {
        match in_own_format(&text) {
            Ok(text) => {
                types.insert(path, text);
            }
            Err(error) => problems.push(format!("{CLEANED}/{path}: {error}")),
        }
    }
    if !problems.is_empty() {
        return Err(problems.join("\n"));
    }
    Ok(Assembled {
        types,
        verdicts,
        to_decide,
        counts,
    })
}

/// Fills in the source of a new verdict. A line if the source of an old one is another one now.
fn change_since(judged: &mut Judged, lamp: &Lamp) -> Option<String> {
    let file = judged.file.get_or_insert_with(|| lamp.file.clone());
    let sha256 = judged.sha256.get_or_insert_with(|| lamp.sha256.clone());
    let changed = "has changed since the verdict; remove its sha256 once it is right";
    (*sha256 != lamp.sha256).then(|| format!("{}: {file} {changed}", lamp.lamp))
}

/// A cleaned type and its verdict belong together, so none gets lost.
fn problems_of(cleaned: &BTreeMap<String, String>, verdicts: &Verdicts) -> Vec<String> {
    let mut problems = Vec::new();
    let mut said = BTreeSet::new();
    for (lamp, judged) in verdicts {
        let types = judged.types.iter();
        let types = types.filter(|(_, verdict)| **verdict == Verdict::Cleaned);
        said.extend(types.map(|(name, _)| Lamp::path_of(lamp, name)));
    }
    for path in cleaned.keys().filter(|path| !said.contains(*path)) {
        problems.push(format!("{CLEANED}/{path} has no verdict \"cleaned\""));
    }
    for path in said.iter().filter(|path| !cleaned.contains_key(*path)) {
        problems.push(format!("{CLEANED}/{path} is missing"));
    }
    problems
}

/// Whoever cleans a type does not have to know how the engine writes its files.
fn in_own_format(text: &str) -> Result<String, String> {
    let file: FixtureTypeFile = read_document(text).map_err(|error| error.to_string())?;
    let text = write_document(&file).map_err(|error| error.to_string())?;
    Ok(text + "\n")
}

impl Assembled {
    pub(super) fn summary(&self) -> String {
        let mut text = String::new();
        for (origin, counts) in &self.counts {
            text += &format!(
                "{origin}: {} types of {} lamps made, {} types of {} lamps ship, {} of them cleaned\n",
                counts.types,
                counts.lamps.len(),
                counts.shipped,
                counts.shipped_lamps.len(),
                counts.cleaned,
            );
            for (reason, count) in &counts.held_back {
                text += &format!("  {count} held back: {reason}\n");
            }
            text += &format!("  {} judged unusable\n", counts.unusable);
            text += &format!("  {} modes without a type\n", counts.without_type);
        }
        if !self.to_decide.is_empty() {
            text += &format!("\nTo decide:\n  {}\n", self.to_decide.join("\n  "));
        }
        text
    }
}

mod tests {
    use super::*;
    use crate::model::FixtureType;
    use tempfile::TempDir;
    use uuid::Uuid;

    /// A type with this many channels, so the texts differ.
    fn type_text(channels: usize) -> String {
        let fixture_type = FixtureType {
            id: Uuid::nil(),
            manufacturer: "Acme".into(),
            name: String::new(),
            source: None,
            parts: imbl::Vector::new(),
            defaults: vec![0; channels],
            capabilities: imbl::Vector::new(),
        };
        write_document(&FixtureTypeFile::of(fixture_type)).unwrap() + "\n"
    }

    /// The lamp `Acme/Spot` with the made types `1ch` to `5ch`, of which `2ch` and `3ch` are held
    /// back, and `5ch` cleaned.
    fn folder(sha256: &str, verdicts: &str) -> TempDir {
        let folder = tempfile::tempdir().unwrap();
        let lamp = format!(
            r#"{{"lamp":"Acme/Spot","file":"ofl/spot.json","sha256":"{sha256}","heldBack":{{"2ch":"dark","3ch":"dark"}}}}"#
        );
        std::fs::write(folder.path().join(LAMPS), lamp).unwrap();
        std::fs::write(folder.path().join(VERDICTS), verdicts).unwrap();
        let made = (1..=5).map(|count| (GENERATED, count, count));
        for (kind, name, channels) in made.chain([(CLEANED, 5, 50)]) {
            let path = Lamp::path_of("Acme/Spot", &format!("{name}ch"));
            let path = folder.path().join(kind).join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, type_text(channels)).unwrap();
        }
        folder
    }

    /// The names of the types that ship, with their texts.
    fn shipped(assembled: &Assembled) -> Vec<(&str, &str)> {
        let types = assembled.types.iter();
        let types = types.map(|(path, text)| (Lamp::of_path(path).unwrap().1, text.as_str()));
        types.collect()
    }

    const VERDICT: &str = r#"{"Acme/Spot":{"types":{"3ch":"good","4ch":{"unusable":"two colors only"},"5ch":"cleaned"}}}"#;

    #[test]
    fn a_cleaned_type_replaces_the_made_one_and_a_verdict_lets_in_or_keeps_out() {
        let folder = folder("a", VERDICT);
        let assembled = assembled(folder.path()).unwrap();
        let texts = [1, 3, 50].map(type_text);
        assert_eq!(
            shipped(&assembled),
            [
                ("1ch", texts[0].as_str()),
                ("3ch", &texts[1]),
                ("5ch", &texts[2])
            ]
        );
        assert_eq!(assembled.to_decide, Vec::<String>::new());
        assert_eq!(assembled.verdicts["Acme/Spot"].sha256.as_deref(), Some("a"));
    }

    #[test]
    fn a_new_source_file_is_told_and_changes_no_verdict() {
        let judged = VERDICT.replace(
            r#""types""#,
            r#""file":"ofl/spot.json","sha256":"a","types""#,
        );
        let changed = assembled(folder("b", &judged).path()).unwrap();
        assert_eq!(changed.to_decide.len(), 1);
        assert_eq!(shipped(&changed).len(), 3);
        assert_eq!(changed.verdicts["Acme/Spot"].sha256.as_deref(), Some("a"));

        let without_mode = folder("a", &judged);
        let made = Lamp::path_of("Acme/Spot", "3ch");
        std::fs::remove_file(without_mode.path().join(GENERATED).join(made)).unwrap();
        assert_eq!(assembled(without_mode.path()).unwrap().to_decide.len(), 1);

        let gone = folder("a", &judged);
        std::fs::write(gone.path().join(LAMPS), "").unwrap();
        std::fs::remove_dir_all(gone.path().join(GENERATED)).unwrap();
        let gone = assembled(gone.path()).unwrap();
        assert_eq!(gone.to_decide.len(), 1);
        assert_eq!(shipped(&gone), [("5ch", type_text(50).as_str())]);
    }

    #[test]
    fn a_cleaned_type_and_its_verdict_must_both_be_there() {
        let without_verdict = folder("a", "{}");
        assert!(assembled(without_verdict.path()).is_err());
        let without_type = folder("a", VERDICT);
        std::fs::remove_dir_all(without_type.path().join(CLEANED)).unwrap();
        assert!(assembled(without_type.path()).is_err());
    }
}
