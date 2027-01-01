//! The beams of a Lightkey fixture, and the parts a mode makes of them. Channels that name the same
//! beams belong to the same part.

use super::LightkeyModeRejection;
use super::archive::{Record, Unreadable, Written};
use super::definition::{IndexSet, Mode};
use crate::model::{AxisDegrees, AxisLengths, FixturePart};
use imbl::Vector;
use std::cmp::Reverse;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::f64::consts::TAU;
use uuid::Uuid;

/// More than a universe can hold, so a broken file cannot take all memory.
const MAX_BEAMS: usize = 4096;

/// In meters, between two beams. A Lightkey file holds no size.
const PITCH: f64 = 0.1;

pub(super) type Beams = BTreeSet<usize>;

/// Where each beam lies, in steps from the middle of the fixture: to the right and upstage.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct BeamLayout(Vec<[f64; 2]>);

impl BeamLayout {
    /// Beams whose arrangement the file does not say, or in a way Lumeton cannot read, stand in a
    /// row.
    pub(super) fn read(profile: Record<'_>, modes: &[Mode]) -> Self {
        let layout = profile.record("beamLayout").ok().flatten();
        let places = layout.and_then(|layout| places_in(layout).ok().flatten());
        let places = places.filter(|places| !places.is_empty());
        Self(places.unwrap_or_else(|| row(beams_named_in(modes))))
    }

    /// The beams of the part a capability belongs to, `None` for the whole fixture.
    pub(super) fn part(&self, set: &IndexSet) -> Result<Option<Beams>, UnknownBeam> {
        let beams = set.numbers_below(self.0.len()).ok_or(UnknownBeam)?;
        let is_whole = beams.is_empty() || beams.len() == self.0.len();
        Ok((!is_whole).then_some(beams))
    }

    fn center(&self, beams: &Beams) -> [f64; 2] {
        let places = beams.iter().filter_map(|beam| self.0.get(*beam));
        let mut center = [0.0; 2];
        for place in places {
            for (sum, at) in center.iter_mut().zip(place) {
                *sum += at * PITCH / beams.len() as f64;
            }
        }
        center
    }
}

/// The capability names a beam the fixture does not have.
pub(super) struct UnknownBeam;

/// How many beams the capabilities count up to.
fn beams_named_in(modes: &[Mode]) -> usize {
    let capabilities = modes.iter().flat_map(|mode| &mode.capabilities);
    let sets = capabilities.filter_map(|one| one.content.as_ref().ok()?.beams.as_ref());
    let ends = sets.filter_map(IndexSet::end);
    ends.filter(|end| *end <= MAX_BEAMS).max().unwrap_or(1)
}

/// `None` for an arrangement Lumeton does not know, or with more beams than any fixture has.
fn places_in(layout: Record<'_>) -> Written<Option<Vec<[f64; 2]>>> {
    let row_of = |name| {
        let count = layout.integer(name)?;
        let count = count.and_then(|count| usize::try_from(count).ok());
        Ok(count.filter(|count| *count <= MAX_BEAMS).map(row))
    };
    match layout.class()?.as_str() {
        "LXSingleBeamLayout" => Ok(Some(row(1))),
        "LXStripBeamLayout" => row_of("length"),
        // Several PARs or moving heads.
        "LXUndefinedBeamLayout" => row_of("numberOfBeams"),
        "LXGridBeamLayout" => {
            let locations = layout.items("beamLocations")?.take(MAX_BEAMS + 1);
            let places = locations.map(|location| {
                let text = location?.text("NS.pointval")?;
                text.as_deref().and_then(point).ok_or(Unreadable)
            });
            let places: Vec<_> = places.collect::<Written<_>>()?;
            Ok((places.len() <= MAX_BEAMS).then(|| around_middle(places)))
        }
        "LXRingsBeamLayout" | "LXHexagonsBeamLayout" => Ok(layout
            .counts("beamsByRing")?
            .and_then(|counts| rings(&counts))),
        _ => Ok(None),
    }
}

fn row(count: usize) -> Vec<[f64; 2]> {
    around_middle((0..count).map(|beam| [beam as f64, 0.0]).collect())
}

/// From the center outward. The file does not say where a ring starts, so it starts on the right.
fn rings(counts: &[usize]) -> Option<Vec<[f64; 2]>> {
    let mut sums = counts.iter();
    let total = sums.try_fold(0_usize, |sum, count| sum.checked_add(*count))?;
    if total > MAX_BEAMS {
        return None;
    }
    let has_center = counts.first() == Some(&1);
    let first_radius = if has_center { 0.0 } else { 1.0 };
    let rings = counts.iter().enumerate().flat_map(|(ring, count)| {
        let radius = ring as f64 + first_radius;
        (0..*count).map(move |beam| {
            let (up, right) = (TAU * beam as f64 / *count as f64).sin_cos();
            [right * radius, up * radius]
        })
    });
    Some(rings.collect())
}

/// `{-1, 0}`: column and row.
fn point(text: &str) -> Option<[f64; 2]> {
    let (column, row) = text.strip_prefix('{')?.strip_suffix('}')?.split_once(',')?;
    let number = |text: &str| {
        text.trim()
            .parse()
            .ok()
            .filter(|number: &f64| number.is_finite())
    };
    Some([number(column)?, number(row)?])
}

fn around_middle(mut places: Vec<[f64; 2]>) -> Vec<[f64; 2]> {
    let ends = |axis: fn(&[f64; 2]) -> f64| {
        let least = places.iter().map(axis).fold(f64::INFINITY, f64::min);
        let most = places.iter().map(axis).fold(f64::NEG_INFINITY, f64::max);
        f64::midpoint(least, most)
    };
    let middle = [ends(|[column, _]| *column), ends(|[_, row]| *row)];
    for place in &mut places {
        for (at, middle) in place.iter_mut().zip(middle) {
            *at -= middle;
        }
    }
    places
}

/// The parts of a mode.
#[derive(Debug, Default)]
pub(super) struct BeamParts {
    pub parts: Vector<FixturePart>,
    pub part_of: HashMap<Beams, Uuid>,
}

struct Node {
    beams: Beams,
    id: Uuid,
    inner: Vec<Node>,
}

impl BeamParts {
    pub(super) fn of(
        layout: &BeamLayout,
        used: HashSet<&Beams>,
        new_id: fn() -> Uuid,
    ) -> Result<Self, LightkeyModeRejection> {
        let mut used: Vec<&Beams> = used.into_iter().collect();
        // A part comes after everything it can lie in.
        used.sort_by_key(|beams| (Reverse(beams.len()), beams.first().copied()));
        let mut nodes = Vec::new();
        let mut part_of = HashMap::new();
        for beams in used {
            let id = new_id();
            part_of.insert(beams.clone(), id);
            let node = Node {
                beams: beams.clone(),
                id,
                inner: Vec::new(),
            };
            insert(&mut nodes, node)?;
        }
        Ok(Self {
            parts: parts_of(layout, nodes, [0.0; 2]),
            part_of,
        })
    }
}

/// Puts the node into the innermost one around it.
fn insert(nodes: &mut Vec<Node>, node: Node) -> Result<(), LightkeyModeRejection> {
    for other in nodes.iter_mut() {
        if node.beams.is_subset(&other.beams) {
            return insert(&mut other.inner, node);
        }
        if !node.beams.is_disjoint(&other.beams) {
            return Err(LightkeyModeRejection::PartsCross {
                first: name_of(&other.beams),
                second: name_of(&node.beams),
            });
        }
    }
    nodes.push(node);
    Ok(())
}

/// The parts inside the one with its center at `above`.
fn parts_of(layout: &BeamLayout, mut nodes: Vec<Node>, above: [f64; 2]) -> Vector<FixturePart> {
    nodes.sort_by(|one, other| one.beams.cmp(&other.beams));
    let parts = nodes.into_iter().map(|node| {
        let center = layout.center(&node.beams);
        // Rounded to a tenth of a millimeter, so files hold readable numbers.
        let offset = |axis: fn([f64; 2]) -> f64| {
            ((axis(center) - axis(above)) * 10_000.0).round() / 10_000.0 + 0.0
        };
        FixturePart {
            id: node.id,
            name: name_of(&node.beams),
            offset: AxisLengths::new(offset(|[x, _]| x), offset(|[_, y]| y), 0.0),
            rotation: AxisDegrees::new(0.0, 0.0, 0.0),
            parts: parts_of(layout, node.inner, center),
        }
    });
    parts.collect()
}

/// `Beam 1`, `Beams 2-7` or `Beams 1, 3, 5`, counted from 1 as Lightkey shows them.
fn name_of(beams: &Beams) -> String {
    let beams: Vec<usize> = beams.iter().map(|beam| beam + 1).collect();
    let runs = beams.chunk_by(|one, next| one + 1 == *next);
    let runs = runs.filter_map(|run| match run {
        [] => None,
        [only] => Some(only.to_string()),
        [first, .., last] => Some(format!("{first}-{last}")),
    });
    let word = if beams.len() == 1 { "Beam" } else { "Beams" };
    format!("{word} {}", runs.collect::<Vec<_>>().join(", "))
}
