//! The tool that makes the fixture types of the factory library from the Open Fixture Library (OFL)
//! and the fixture files of QLC+, and the check of what ships. `tools/fixture-types.sh` gets both
//! sources and runs it.
//!
//! `made` makes a type of every mode, `open_list` lists what those leave open. Someone cleans types
//! by hand after that list, and `assembled` puts the library together from both. `lamps` holds the
//! files between these steps, all in `tools/fixture-types`.

mod assembled;
mod changes;
mod lamps;
mod made;
mod open_list;
mod pictures;
mod same_device;
mod sources;

use crate::library::{FactoryTypes, file_stem};
use crate::model::{CapabilityBody, FixtureSource, FixtureType, FixtureTypeFile, GoboImage};
use crate::persistence::{read_document, write_document};
use assembled::{CLEANED, GENERATED, LAMPS, VERDICTS, assembled};
use changes::Changes;
use lamps::json_lines;
use made::made_of;
use pictures::Pictures;
use sources::{all_modes, files_below, place_in};
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use uuid::Uuid;

const TYPES: &str = "fixtureTypes";
const GOBOS: &str = "gobos";

/// Windows takes 260 characters for a whole path, and the folder of an installed Lumeton already
/// uses about 110 of them.
const LONGEST_PATH: usize = 140;

/// Why a type is not worth shipping, or `None`.
fn problem_of(fixture_type: &FixtureType) -> Option<&'static str> {
    if fixture_type.capabilities.is_empty() {
        return Some("it has no capability");
    }
    if fixture_type.warnings().iter().any(|one| one.stops_play) {
        return Some("a warning keeps a capability from playing");
    }
    None
}

/// Whether it has a Dim, a Color or fog.
fn gives_light(fixture_type: &FixtureType) -> bool {
    let mut bodies = fixture_type.capabilities.iter().map(|one| &one.body);
    bodies.any(|body| {
        body.dims_lights()
            || matches!(
                body,
                CapabilityBody::ColorMixer { .. }
                    | CapabilityBody::ColorWheel { .. }
                    | CapabilityBody::Fog(_)
                    | CapabilityBody::Haze(_)
            )
    })
}

/// On several threads, because the library has many files.
fn on_threads<T: Sync>(items: &[T], check: impl Fn(&T) + Sync) {
    let next = AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for _ in 0..8 {
            scope.spawn(|| {
                while let Some(item) = items.get(next.fetch_add(1, Ordering::Relaxed)) {
                    check(item);
                }
            });
        }
    });
}

/// The text of every type below `folder` by its path from there.
fn texts_in(folder: &Path) -> BTreeMap<String, String> {
    let files = files_below(folder, "lumtype").into_iter();
    let texts = files.map(|file| {
        let text = std::fs::read_to_string(&file).expect(TYPES);
        (place_in(folder, &file), text)
    });
    texts.collect()
}

/// `root` holds the fixture types of the library.
fn check(root: &Path) {
    let types = FactoryTypes::list(root);
    assert_eq!(types.errors, Vec::<String>::new());

    let mut places = HashSet::new();
    for manufacturer in &types.manufacturers {
        let place = manufacturer.name.to_lowercase();
        assert!(places.insert(place), "{} twice", manufacturer.name);
        for device in &manufacturer.devices {
            let place = format!("{}/{}", manufacturer.name, device.name).to_lowercase();
            assert!(places.insert(place), "{} twice", device.name);
        }
    }
    let gobos = Mutex::new(BTreeSet::new());
    for file in &types.files {
        let path = file.path.strip_prefix(root).expect("in the folder");
        let path = path.to_str().expect("text");
        assert!(places.insert(path.to_lowercase()), "{path} twice");
        assert!(path.chars().count() <= LONGEST_PATH, "{path} is too long");
        let way = path.strip_suffix(".lumtype").expect("the ending");
        for name in way.split(std::path::MAIN_SEPARATOR) {
            assert_eq!(file_stem(name).as_deref(), Some(name), "{path}");
        }
    }
    on_threads(&types.files, |file| {
        let path = file.path.display();
        let text = std::fs::read_to_string(&file.path).expect("a file");
        let read: FixtureTypeFile =
            read_document(&text).unwrap_or_else(|error| panic!("{path}: {error}"));
        let written = write_document(&read).expect("a document") + "\n";
        assert!(text == written, "{path} is not in the format of the engine");
        let fixture_type = read.into_fixture_type(Uuid::nil(), String::new());
        assert_eq!(problem_of(&fixture_type), None, "{path}");
        // A cleaned laser has no Dim, only a capability of its own that turns it on.
        let place = place_in(root, &file.path);
        let is_cleaned = || tools().join(CLEANED).join(&place).is_file();
        assert!(gives_light(&fixture_type) || is_cleaned(), "{path} is dark");
        assert_eq!(fixture_type.source, None, "{path}");
        gobos.lock().expect("names").extend(gobos_of(&fixture_type));
    });
    let gobos = Vec::from_iter(gobos.into_inner().expect("names"));
    on_threads(&gobos, |gobo| {
        let png = std::fs::read(assets().join(GOBOS).join(format!("{gobo}.png")));
        let png = png.unwrap_or_else(|error| panic!("{gobo}: {error}"));
        assert_eq!(FixtureSource::file_hash_of(&png), *gobo);
        GoboImage::square_of_png(&png, 0).unwrap_or_else(|error| panic!("{gobo}: {error}"));
    });
}

/// The names of its pictures in the folder of the gobos.
fn gobos_of(fixture_type: &FixtureType) -> Vec<String> {
    let bodies = fixture_type.capabilities.iter().map(|one| &one.body);
    let settings = bodies.flat_map(|body| body.settings());
    let images = settings.filter_map(|setting| setting.image.as_ref());
    images
        .filter(|image| FixtureSource::is_file_hash(image))
        .cloned()
        .collect()
}

fn assets() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/library")
}

fn tools() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/fixture-types")
}

fn work() -> PathBuf {
    let work = std::env::var_os("LUMETON_FIXTURE_TYPES").expect("LUMETON_FIXTURE_TYPES");
    PathBuf::from(work)
}

fn write_types(folder: &Path, types: &BTreeMap<String, String>) {
    for (path, text) in types {
        let path = folder.join(path);
        std::fs::create_dir_all(path.parent().expect("a folder")).expect("a folder");
        std::fs::write(path, text).expect("a file");
    }
}

#[test]
fn every_factory_type_plays_and_lies_where_windows_and_linux_find_it() {
    check(&assets().join(TYPES));
}

/// Reads `ofl` and `qlcplus` in `$LUMETON_FIXTURE_TYPES` and writes what `tools/fixture-types` holds
/// of every lamp into `new` there, with the gobo pictures.
#[test]
#[ignore = "a tool behind tools/fixture-types.sh, not a check: it makes a type of every mode"]
fn make_the_factory_types() {
    let work = work();
    let mut pictures = Pictures::new(&work);
    let made = made_of(&all_modes(&work), &mut pictures);

    let new = work.join("new");
    write_types(&new.join(GENERATED), &made.types);
    pictures.write(&new.join(GOBOS));
    for (name, text) in [
        (LAMPS, json_lines(&made.lamps)),
        ("open.jsonl", made.open.may_play()),
        ("open-programs.jsonl", made.open.others()),
    ] {
        std::fs::write(new.join(name), text).expect(name);
    }
    let text = format!(
        "{}{} modes of QLC+ left out, because the OFL has the device\n",
        pictures.summary(),
        made.in_both
    );
    std::fs::write(work.join("made.txt"), text).expect("made.txt");
    std::fs::write(work.join("pictures.txt"), pictures.not_drawn()).expect("pictures.txt");
}

/// Puts the library together from `tools/fixture-types`, checks it and writes it into `new` in
/// `$LUMETON_FIXTURE_TYPES`, with `changes.txt` beside it.
#[test]
#[ignore = "a tool behind tools/fixture-types.sh, not a check: it puts together what ships"]
fn assemble_the_factory_types() {
    let work = work();
    let assembled = assembled(&tools()).unwrap_or_else(|problems| panic!("{problems}"));
    let new = work.join("new");
    write_types(&new.join(TYPES), &assembled.types);
    check(&new.join(TYPES));

    let verdicts = serde_json::to_string_pretty(&assembled.verdicts).expect("JSON") + "\n";
    std::fs::write(new.join(VERDICTS), verdicts).expect(VERDICTS);
    let changes = Changes::between(&texts_in(&assets().join(TYPES)), &assembled.types);
    let text = format!("{}\n{changes}", assembled.summary());
    std::fs::write(work.join("changes.txt"), text).expect("changes.txt");
}
