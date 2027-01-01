//! Repeatable randomness: the same place in a clip always gives the same light.

use super::{NodeCategory, NodeDefinition, input, result};
use crate::node::NodeResults;
use crate::value::{Percent, Seed, Step};

pub(super) fn random() -> NodeDefinition {
    NodeDefinition::new(
        "Random",
        "Random",
        NodeCategory::Wave,
        "A random level per place X, Y that each place keeps; without X and Y all lights share one. Seed picks another pattern.",
        vec![
            input("x", "X", Percent::ZERO),
            input("y", "Y", Percent::ZERO),
        ],
        vec![result::<Percent>("out", "Out")],
        |inputs, _| {
            let seed: Seed = inputs.get(2)?;
            Some(NodeResults::one(random_level(
                Step::new(0),
                seed,
                inputs.get(0)?,
                inputs.get(1)?,
            )))
        },
    )
    .seeded()
}

pub(super) fn random_step() -> NodeDefinition {
    NodeDefinition::new(
        "RandomStep",
        "Random Step",
        NodeCategory::Wave,
        "A random level per place X, Y that changes with every count of Step; without X and Y all lights share one. The same Step, place and Seed always give the same level; Seed picks another pattern.",
        vec![
            input("step", "Step", Step::new(0)),
            input("x", "X", Percent::ZERO),
            input("y", "Y", Percent::ZERO),
        ],
        vec![result::<Percent>("out", "Out")],
        |inputs, _| {
            let step: Step = inputs.get(0)?;
            let seed: Seed = inputs.get(3)?;
            Some(NodeResults::one(random_level(
                step,
                seed,
                inputs.get(1)?,
                inputs.get(2)?,
            )))
        },
    )
    .seeded()
}

/// The random level of a place. Places with the same numbers get the same level, so with only `x`
/// wired a whole column rolls together.
fn random_level(step: Step, seed: Seed, x: Percent, y: Percent) -> Percent {
    let step = mix32(step.value() as u32);
    // Adding 0 turns negative zero into zero, so equal numbers have equal bits.
    let x = mix32((x.fraction() + 0.0).to_bits());
    let y = mix32((y.fraction() + 0.0).to_bits().wrapping_add(0x9e37_79b9));
    let place = mix32(x ^ y.rotate_left(16));
    let mixed = mix32(step ^ place ^ mix32(seed.value() as u32));
    let unit = (mixed & 0x00ff_ffff) as f32 / (0x00ff_ffff as f32);
    Percent::from_fraction(unit)
}

pub(super) fn perlin_noise() -> NodeDefinition {
    NodeDefinition::new(
        "PerlinNoise",
        "Perlin Noise",
        NodeCategory::Wave,
        "Smooth noise over X and Y. Grain sets 1 to 16 noise cells across 0 to 1; Seed picks another pattern.",
        vec![
            input("x", "X", Percent::ZERO),
            input("y", "Y", Percent::ZERO),
            input("grain", "Grain", Percent::from_fraction(0.2)),
        ],
        vec![result::<Percent>("out", "Out")],
        |inputs, _| {
            let grain: Percent = inputs.get(2)?;
            let cells = 1.0 + 15.0 * grain.fraction();
            let x: Percent = inputs.get(0)?;
            let y: Percent = inputs.get(1)?;
            let seed: Seed = inputs.get(3)?;
            let sample = noise(x, y, cells, seed.value());
            Some(NodeResults::one(Percent::from_fraction(0.5 + 0.5 * sample)))
        },
    )
    .seeded()
}

fn mix32(mut value: u32) -> u32 {
    value ^= value >> 16;
    value = value.wrapping_mul(0x7feb352d);
    value ^= value >> 15;
    value = value.wrapping_mul(0x846ca68b);
    value ^= value >> 16;
    value
}

fn fade(t: f32) -> f32 {
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

fn gradient(hash: i32, x: f32, y: f32) -> f32 {
    match hash & 3 {
        0 => x + y,
        1 => -x + y,
        2 => x - y,
        _ => -x - y,
    }
}

/// The seed goes into the hash, because added to `x` and `y` it would only move the same pattern
/// around.
fn lattice(x: i32, y: i32, seed: i32) -> i32 {
    let mut hash = (x as u32).wrapping_mul(0x9e3779b9) ^ (y as u32);
    hash = hash.wrapping_add(mix32(seed as u32));
    hash ^= hash >> 16;
    hash = hash.wrapping_mul(0x7feb352d);
    hash ^= hash >> 15;
    hash as i32
}

fn lerp(below: f32, value: f32, weight: f32) -> f32 {
    below + weight * (value - below)
}

fn noise(x: Percent, y: Percent, cells: f32, seed: i32) -> f32 {
    let x = x.fraction() * cells;
    let y = y.fraction() * cells;
    let x0 = x.floor() as i32;
    let y0 = y.floor() as i32;
    let xf = x - x0 as f32;
    let yf = y - y0 as f32;
    let u = fade(xf);
    let v = fade(yf);
    let x1 = lerp(
        gradient(lattice(x0, y0, seed), xf, yf),
        gradient(lattice(x0 + 1, y0, seed), xf - 1.0, yf),
        u,
    );
    let x2 = lerp(
        gradient(lattice(x0, y0 + 1, seed), xf, yf - 1.0),
        gradient(lattice(x0 + 1, y0 + 1, seed), xf - 1.0, yf - 1.0),
        u,
    );
    lerp(x1, x2, v)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::node::{NodeContext, NodeInputs, ValueSource};
    use crate::value::Value;

    fn fixed(value: impl Into<Value>) -> ValueSource {
        ValueSource::Fixed(value.into())
    }

    fn level(definition: &NodeDefinition, inputs: &[ValueSource]) -> Percent {
        let results =
            (definition.evaluate)(&NodeInputs::new(inputs, &[], &[]), &NodeContext::default())
                .unwrap();
        results.get(0).unwrap().to().unwrap()
    }

    /// The level in field `column` of 8 along x and `row` of 8 along y.
    fn random_at(column: u32, row: u32, seed: i32) -> Percent {
        let inputs = [place(column), place(row), fixed(Seed::new(seed))];
        level(&random(), &inputs)
    }

    fn place(field: u32) -> ValueSource {
        fixed(Percent::from_fraction((field as f32 + 0.5) / 8.0))
    }

    /// The level in field `column` of 8 along x.
    fn random_step_at(column: u32, step: i32) -> Percent {
        let inputs = [
            fixed(Step::new(step)),
            place(column),
            place(0),
            fixed(Seed::new(0)),
        ];
        level(&random_step(), &inputs)
    }

    #[test]
    fn a_random_gives_each_place_a_level_of_its_own_that_the_seed_changes() {
        let levels: Vec<Percent> = (0..64)
            .map(|light| random_at(light % 8, light / 8, 0))
            .collect();
        for (index, level) in levels.iter().enumerate() {
            assert!(
                levels[index + 1..].iter().all(|other| other != level),
                "light {index} shares its level"
            );
        }
        assert_eq!(random_at(3, 5, 0), random_at(3, 5, 0));
        assert_ne!(random_at(3, 5, 0), random_at(5, 3, 0));
        let reseeded: Vec<Percent> = (0..8).map(|column| random_at(column, 0, 7)).collect();
        assert!(levels.iter().zip(&reseeded).all(|(a, b)| a != b));
    }

    #[test]
    fn a_random_step_changes_the_levels_with_every_step_and_starts_like_a_random() {
        let first: Vec<Percent> = (0..8).map(|column| random_step_at(column, 0)).collect();
        let kept: Vec<Percent> = (0..8).map(|column| random_at(column, 0, 0)).collect();
        assert_eq!(first, kept);
        let next: Vec<Percent> = (0..8).map(|column| random_step_at(column, 1)).collect();
        assert!(first.iter().zip(&next).all(|(a, b)| a != b));
    }

    #[test]
    fn another_seed_of_perlin_noise_is_a_pattern_of_its_own_and_not_the_same_one_moved() {
        // The slopes of a pattern at the corners of 16 by 16 cells.
        let corners = |seed: i32, moved_x: i32, moved_y: i32| -> Vec<i32> {
            (0..256)
                .map(|corner| lattice(corner % 16 + moved_x, corner / 16 + moved_y, seed) & 3)
                .collect()
        };
        let first = corners(0, 0, 0);
        for seed in [1, 2, 7, 174, 256, -1] {
            for moved in 0..17 * 17 {
                let (x, y) = (moved % 17 - 8, moved / 17 - 8);
                let other = corners(seed, x, y);
                let alike = first.iter().zip(&other).filter(|(a, b)| a == b).count();
                // One in four slopes is alike by chance.
                assert!(
                    alike < 150,
                    "seed {seed} moved by {x}, {y}: {alike} of 256 alike"
                );
            }
        }
    }
}
