//! The pixels of an OFL device and their groups, and the parts a mode makes of them.

use super::OflModeRejection;
use super::definition::{GroupSpec, MatrixSpec, Physical};
use crate::model::{AxisDegrees, AxisLengths, FixturePart};
use imbl::Vector;
use regex_lite::Regex;
use std::collections::{BTreeSet, HashMap};
use uuid::Uuid;

/// Of the pixels and of their groups, each. More than a universe can hold, so a broken file cannot
/// take all memory.
const MOST_PIXELS: usize = 4096;

/// In meters, for a file without any size.
const PITCH_WITHOUT_SIZE: f64 = 0.1;

#[derive(Clone, Debug)]
struct Pixel {
    name: String,
    /// On x, y and z, from 1.
    at: [usize; 3],
}

#[derive(Clone, Debug)]
pub(super) struct Matrix {
    /// Along x, y and z.
    size: [usize; 3],
    /// Sorted by name, numbers by their value.
    pixels: Vec<Pixel>,
    /// In the order of the file, with the indices of their pixels.
    groups: Vec<(String, BTreeSet<usize>)>,
}

impl Matrix {
    pub(super) fn of(spec: &MatrixSpec) -> Result<Self, OflModeRejection> {
        let (size, mut pixels) = match (&spec.pixel_keys, spec.pixel_count) {
            (Some(keys), _) => named_pixels(keys),
            (None, Some(size)) => counted_pixels(size)?,
            (None, None) => ([0; 3], Vec::new()),
        };
        if pixels.len().max(spec.pixel_groups.len()) > MOST_PIXELS {
            return Err(OflModeRejection::TooManyPixels);
        }
        pixels.sort_by_cached_key(|pixel| by_number(&pixel.name));
        let groups = spec.pixel_groups.iter().map(|(name, group)| {
            let members = pixels
                .iter()
                .enumerate()
                .filter(|(_, pixel)| holds(group, pixel))
                .map(|(index, _)| index);
            (name.clone(), members.collect())
        });
        let groups = groups.collect();
        Ok(Self {
            size,
            pixels,
            groups,
        })
    }

    /// Every pixel, then every group.
    pub(super) fn names(&self) -> impl Iterator<Item = &str> {
        let pixels = self.pixels.iter().map(|pixel| pixel.name.as_str());
        pixels.chain(self.groups.iter().map(|(name, _)| name.as_str()))
    }

    /// The names that `repeatFor` stands for: the groups in the order of the file, the pixels by
    /// name (`eachPixelABC`), or the pixels along the axes, the fastest first (`eachPixelXYZ`).
    pub(super) fn each(&self, order: &str) -> Option<Vec<&str>> {
        let axes = match order.strip_prefix("eachPixel")? {
            "Group" => return Some(self.groups.iter().map(|(name, _)| name.as_str()).collect()),
            "ABC" => {
                return Some(
                    self.pixels
                        .iter()
                        .map(|pixel| pixel.name.as_str())
                        .collect(),
                );
            }
            axes => axes,
        };
        let axis = |letter: char| "XYZ".find(letter);
        let axes: Vec<usize> = axes.chars().rev().map(axis).collect::<Option<_>>()?;
        let mut pixels: Vec<&Pixel> = self.pixels.iter().collect();
        pixels.sort_by_key(|pixel| {
            let place = axes.iter().map(|axis| pixel.at.get(*axis).copied());
            place.collect::<Vec<_>>()
        });
        Some(pixels.iter().map(|pixel| pixel.name.as_str()).collect())
    }

    fn members(&self, name: &str) -> Option<BTreeSet<usize>> {
        let pixel = self.pixels.iter().position(|pixel| pixel.name == name);
        if let Some((_, members)) = self.groups.iter().find(|(group, _)| group == name) {
            return Some(members.clone());
        }
        pixel.map(|index| BTreeSet::from([index]))
    }

    /// In meters from the middle of the device.
    fn center(&self, members: &BTreeSet<usize>, pitch: [f64; 3]) -> [f64; 3] {
        let mut center = [0.0; 3];
        for pixel in members.iter().filter_map(|index| self.pixels.get(*index)) {
            for (((sum, at), size), pitch) in
                center.iter_mut().zip(pixel.at).zip(self.size).zip(pitch)
            {
                *sum += (at as f64 - (size as f64 + 1.0) / 2.0) * pitch / members.len() as f64;
            }
        }
        center
    }

    /// In meters: from the size of the pixels, or that of the device shared among them.
    fn pitch(&self, device: &Physical, mode: &Physical) -> [f64; 3] {
        if let Some(pixels) = mode
            .matrix_pixels
            .as_ref()
            .or(device.matrix_pixels.as_ref())
        {
            let mut pitch = [0.0; 3];
            for ((pitch, size), gap) in pitch.iter_mut().zip(pixels.dimensions).zip(pixels.spacing)
            {
                *pitch = (size + gap) / 1000.0;
            }
            if pitch.iter().all(|pitch| *pitch > 0.0 && pitch.is_finite()) {
                return pitch;
            }
        }
        let Some([width, height, depth]) = mode.dimensions.or(device.dimensions) else {
            return [PITCH_WITHOUT_SIZE; 3];
        };
        let [columns, rows, layers] = self.size;
        let pitch = if columns > 1 {
            width / columns as f64
        } else {
            height.max(depth) / rows.max(layers).max(1) as f64
        };
        [pitch / 1000.0; 3]
    }
}

/// A part for each pixel and group the channels name, with the groups above their pixels. A group
/// of all pixels is the device itself.
#[derive(Debug, Default)]
pub(super) struct PixelParts {
    pub parts: Vector<FixturePart>,
    /// `None` for the device itself.
    pub part_of: HashMap<String, Option<Uuid>>,
}

/// A part while its tree is built.
struct Node<'a> {
    name: &'a str,
    members: BTreeSet<usize>,
    id: Uuid,
    /// The smallest group around it.
    parent: Option<usize>,
}

impl PixelParts {
    /// `used` are the names the channels sit in, in the order of the mode.
    pub(super) fn of(
        matrix: &Matrix,
        used: &[&str],
        device: &Physical,
        mode: &Physical,
        new_id: fn() -> Uuid,
    ) -> Result<Self, OflModeRejection> {
        let mut part_of = HashMap::new();
        let mut nodes: Vec<Node<'_>> = Vec::new();
        for name in used {
            let members = matrix
                .members(name)
                .filter(|members| !members.is_empty())
                .ok_or_else(|| OflModeRejection::PixelNotFound((*name).to_owned()))?;
            if members.len() == matrix.pixels.len() {
                part_of.insert((*name).to_owned(), None);
                continue;
            }
            // Two names for the same pixels are one part, named after the first.
            let same = nodes.iter().find(|node| node.members == members);
            let id = same.map_or_else(new_id, |node| node.id);
            if same.is_none() {
                nodes.push(Node {
                    name,
                    members,
                    id,
                    parent: None,
                });
            }
            part_of.insert((*name).to_owned(), Some(id));
        }
        for index in 0..nodes.len() {
            let Some(node) = nodes.get(index) else {
                continue;
            };
            let mut parent: Option<(usize, usize)> = None;
            for (at, other) in nodes.iter().enumerate() {
                if at == index || node.members.is_disjoint(&other.members) {
                    continue;
                }
                if node.members.is_subset(&other.members) {
                    let size = other.members.len();
                    if parent.is_none_or(|(_, smallest)| size < smallest) {
                        parent = Some((at, size));
                    }
                } else if !other.members.is_subset(&node.members) {
                    return Err(OflModeRejection::PixelGroupsCross {
                        first: node.name.to_owned(),
                        second: other.name.to_owned(),
                    });
                }
            }
            if let Some(node) = nodes.get_mut(index) {
                node.parent = parent.map(|(at, _)| at);
            }
        }
        let pitch = matrix.pitch(device, mode);
        Ok(Self {
            parts: tree(matrix, &nodes, None, [0.0; 3], pitch),
            part_of,
        })
    }
}

/// The parts below `parent`, whose center is `above`.
fn tree(
    matrix: &Matrix,
    nodes: &[Node<'_>],
    parent: Option<usize>,
    above: [f64; 3],
    pitch: [f64; 3],
) -> Vector<FixturePart> {
    let children = nodes
        .iter()
        .enumerate()
        .filter(|(_, node)| node.parent == parent);
    let parts = children.map(|(index, node)| {
        let center = matrix.center(&node.members, pitch);
        let mut offset = [0.0; 3];
        for ((offset, center), above) in offset.iter_mut().zip(center).zip(above) {
            // Rounded to a tenth of a millimeter, so files hold readable numbers.
            *offset = ((center - above) * 10_000.0).round() / 10_000.0 + 0.0;
        }
        let [x, y, z] = offset;
        let is_pixel = matrix.pixels.iter().any(|pixel| pixel.name == node.name);
        FixturePart {
            id: node.id,
            name: if is_pixel {
                format!("Pixel {}", node.name)
            } else {
                node.name.to_owned()
            },
            offset: AxisLengths::new(x, y, z),
            rotation: AxisDegrees::new(0.0, 0.0, 0.0),
            parts: tree(matrix, nodes, Some(index), center, pitch),
        }
    });
    parts.collect()
}

fn named_pixels(keys: &[Vec<Vec<Option<String>>>]) -> ([usize; 3], Vec<Pixel>) {
    let mut size = [0, 0, keys.len()];
    let mut pixels = Vec::new();
    for (z, rows) in (1..).zip(keys) {
        for (y, row) in (1..).zip(rows) {
            let [columns, row_count, _] = &mut size;
            *columns = (*columns).max(row.len());
            *row_count = (*row_count).max(rows.len());
            for (x, name) in (1..).zip(row) {
                if let Some(name) = name {
                    pixels.push(Pixel {
                        name: name.clone(),
                        at: [x, y, z],
                    });
                }
            }
        }
    }
    (size, pixels)
}

/// Pixels without names, called as the OFL does: a number, `(x, y)` or `(x, y, z)`.
fn counted_pixels(size: [usize; 3]) -> Result<([usize; 3], Vec<Pixel>), OflModeRejection> {
    let [columns, rows, layers] = size;
    let count = columns
        .checked_mul(rows)
        .and_then(|n| n.checked_mul(layers));
    if count.is_none_or(|count| count > MOST_PIXELS) {
        return Err(OflModeRejection::TooManyPixels);
    }
    let mut pixels = Vec::new();
    for z in 1..=layers {
        for y in 1..=rows {
            for x in 1..=columns {
                let wide: Vec<String> = [(x, columns), (y, rows), (z, layers)]
                    .into_iter()
                    .filter(|(_, count)| *count > 1)
                    .map(|(at, _)| at.to_string())
                    .collect();
                let name = match wide.as_slice() {
                    [] => "1".to_owned(),
                    [only] => only.clone(),
                    several => format!("({})", several.join(", ")),
                };
                pixels.push(Pixel {
                    name,
                    at: [x, y, z],
                });
            }
        }
    }
    Ok((size, pixels))
}

fn holds(group: &GroupSpec, pixel: &Pixel) -> bool {
    match group {
        GroupSpec::All(_) => true,
        GroupSpec::Keys(names) => names.contains(&pixel.name),
        GroupSpec::Where { x, y, z, name } => {
            let on_axes = [x, y, z]
                .into_iter()
                .zip(pixel.at)
                .all(|(rules, at)| rules.iter().all(|rule| is_there(rule, at)));
            let named = |pattern: &String| {
                Regex::new(pattern).is_ok_and(|pattern| pattern.is_match(&pixel.name))
            };
            on_axes && name.iter().all(named)
        }
    }
}

/// Whether `at` matches a rule of the OFL: `=2`, `>=5`, `<=8`, `even`, `odd`, `3n` or `3n+1`.
fn is_there(rule: &str, at: usize) -> bool {
    let number = |text: &str| text.parse::<usize>().ok();
    if let Some(least) = rule.strip_prefix(">=") {
        return number(least).is_some_and(|least| at >= least);
    }
    if let Some(most) = rule.strip_prefix("<=") {
        return number(most).is_some_and(|most| at <= most);
    }
    if let Some(only) = rule.strip_prefix('=') {
        return number(only) == Some(at);
    }
    let (step, rest) = match rule {
        "even" => (Some(2), Some(0)),
        "odd" => (Some(2), Some(1)),
        _ => match rule.split_once('n') {
            Some((step, "")) => (number(step), Some(0)),
            Some((step, rest)) => (number(step), rest.strip_prefix('+').and_then(number)),
            None => (None, None),
        },
    };
    match (step, rest) {
        (Some(step), Some(rest)) => at.checked_rem(step) == Some(rest),
        _ => false,
    }
}

/// A sort key that puts `2` before `10`.
fn by_number(name: &str) -> Vec<(bool, u64, String)> {
    let mut pieces = Vec::new();
    let mut rest = name;
    while let Some(first) = rest.chars().next() {
        let digits = first.is_ascii_digit();
        let end = rest
            .find(|letter: char| letter.is_ascii_digit() != digits)
            .unwrap_or(rest.len());
        let (piece, after) = rest.split_at(end);
        let number = piece.parse().ok().filter(|_| digits);
        pieces.push(match number {
            Some(number) => (false, number, String::new()),
            None => (true, 0, piece.to_lowercase()),
        });
        rest = after;
    }
    pieces
}
