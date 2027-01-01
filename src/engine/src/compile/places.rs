//! What the mode of a clip gives each light of its group: its place and its index along each axis.
//! This depends only on show and stage, so it is computed once and the frame thread only reads it.

use crate::model::{Axis, Mode, ModeAxis};
use crate::node::LightPlace;
use crate::runtime::{CompiledGroup, CompiledGroupMember, CompiledInstance};
use crate::value::{LightIndex, Percent};

/// In member order. The mask plays no part, because it dims lights and does not renumber them.
pub(super) fn places(
    mode: Mode,
    group: &CompiledGroup,
    instances: &[CompiledInstance],
) -> Vec<LightPlace> {
    let along = |axis: Option<ModeAxis>, member: &CompiledGroupMember| {
        axis.map(|axis| axis_place(axis.axis, member, group, instances))
    };
    let (x_scale, y_scale) = scales(mode, group);
    let x_indexes = indexes_along(mode.x(), group, instances);
    let y_indexes = indexes_along(mode.y(), group, instances);
    group
        .members
        .iter()
        .zip(x_indexes.into_iter().zip(y_indexes))
        .map(|(member, (x_index, y_index))| LightPlace {
            x: number_of_mode(mode.x(), along(mode.x(), member), x_scale),
            y: number_of_mode(mode.y(), along(mode.y(), member), y_scale),
            x_index,
            y_index,
        })
        .collect()
}

/// The place along one axis, 0 to 1. In a grid it is the middle of the column or row, so no two
/// lights of a loop fall together. In a zone it is the share of the box without a margin, or the
/// middle where the box is flat.
fn axis_place(
    axis: Axis,
    member: &CompiledGroupMember,
    group: &CompiledGroup,
    instances: &[CompiledInstance],
) -> f32 {
    let grid = &member.grid_position;
    let place = match (axis, axis.zone_axis()) {
        (Axis::Column, _) => field_middle(grid.column, grid.columns),
        (Axis::Row, _) => field_middle(grid.row, grid.rows),
        (_, zone_axis) => zone_axis
            .zip(group.zone_box)
            .zip(instances.get(member.instance_index))
            .map_or(0.5, |((zone_axis, zone_box), instance)| {
                zone_box.share(instance.position, zone_axis) as f32
            }),
    };
    Percent::from_fraction(place).fraction()
}

fn field_middle(index: u32, count: u32) -> f32 {
    (index as f32 + 0.5) / count.max(1) as f32
}

/// The number a light reads: its place drawn to the middle by `scale`, run in the direction of the
/// axis. 0 for a number the form does not have.
fn number_of_mode(axis: Option<ModeAxis>, place: Option<f32>, scale: f32) -> Percent {
    let (Some(axis), Some(place)) = (axis, place) else {
        return Percent::ZERO;
    };
    let scaled = 0.5 + (place - 0.5) * scale;
    Percent::from_fraction(axis.direction.number_at(scaled))
}

/// How much of 0 to 1 `x` and `y` span. In a linked area the longer side spans all of it and the
/// shorter one its share.
fn scales(mode: Mode, group: &CompiledGroup) -> (f32, f32) {
    let Mode::Area { x, y, linked: true } = mode else {
        return (1.0, 1.0);
    };
    let (x_side, y_side) = (side(x.axis, group), side(y.axis, group));
    let longer = x_side.max(y_side);
    if longer <= 0.0 {
        return (1.0, 1.0);
    }
    ((x_side / longer) as f32, (y_side / longer) as f32)
}

/// In grid fields, or in meters of the zone's box.
fn side(axis: Axis, group: &CompiledGroup) -> f64 {
    let grid = group.members.first().map(|member| member.grid_position);
    match (axis, axis.zone_axis()) {
        (Axis::Column, _) => grid.map_or(1.0, |grid| f64::from(grid.columns)),
        (Axis::Row, _) => grid.map_or(1.0, |grid| f64::from(grid.rows)),
        (_, zone_axis) => zone_axis
            .zip(group.zone_box)
            .map_or(0.0, |(zone_axis, zone_box)| zone_box.length(zone_axis)),
    }
}

/// The index of every member along `axis`. In a grid it is the column or row, and empty cells
/// count, because a gap is there on purpose. In a zone the lights are counted by their places, and
/// lights at the same place share an index. A folding direction counts from the middle.
fn indexes_along(
    axis: Option<ModeAxis>,
    group: &CompiledGroup,
    instances: &[CompiledInstance],
) -> Vec<LightIndex> {
    let Some(ModeAxis { axis, direction }) = axis else {
        return vec![LightIndex::ONLY; group.members.len()];
    };
    if axis.zone_axis().is_none() {
        let column = axis == Axis::Column;
        let grid = group.members.first().map(|member| member.grid_position);
        let count = grid.map_or(1, |grid| if column { grid.columns } else { grid.rows });
        return group
            .members
            .iter()
            .map(|member| {
                let grid = member.grid_position;
                let index = if column { grid.column } else { grid.row };
                direction.field_index(index, count)
            })
            .collect();
    }
    let places: Vec<f32> = group
        .members
        .iter()
        .map(|member| {
            let place = axis_place(axis, member, group, instances);
            // Folded before rounding, because the two lights of a pair may round to different
            // spots.
            if direction.folds() {
                (place - 0.5).abs()
            } else {
                (place * SPOTS).round() / SPOTS
            }
        })
        .collect();
    let (ranks, count) = ranks(&places);
    ranks
        .into_iter()
        .map(|rank| direction.counted(rank, count))
        .collect()
}

/// The spots along a side of a zone's box, for directions that do not fold.
const SPOTS: f32 = 1000.0;

/// Closer than this counts as the same place, 1.6 mm on 8 m. Two lights of a pair may hang that
/// little askew, while the pixels of a bar lie further apart.
const SAME_PLACE: f32 = 2e-4;

/// The rank of each place among the different ones, and how many there are.
fn ranks(places: &[f32]) -> (Vec<u32>, u32) {
    let mut spots = places.to_vec();
    spots.sort_unstable_by(f32::total_cmp);
    spots.dedup_by(|next, spot| *next - *spot < SAME_PLACE);
    let ranks = places
        .iter()
        .map(|place| {
            let rank = spots
                .partition_point(|spot| spot <= place)
                .saturating_sub(1);
            u32::try_from(rank).unwrap_or(u32::MAX)
        })
        .collect();
    (ranks, u32::try_from(spots.len()).unwrap_or(u32::MAX))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Direction, StageBox, StagePoint};
    use crate::runtime::{DimOutput, DimTarget, GridPosition, MotionStretch, Target};
    use uuid::Uuid;

    /// Two rows of four, 2 m apart from -3 m on. The second row hangs 1 m further back and higher.
    fn lights() -> Vec<CompiledInstance> {
        (0..8)
            .map(|index| {
                let (column, row) = (f64::from(index % 4), f64::from(index / 4));
                CompiledInstance::new(
                    crate::dmx::UniverseNumber::FIRST,
                    StagePoint::new(-3.0 + 2.0 * column, row, 2.0 + row),
                    Target::Dim(DimTarget::new(Uuid::nil(), DimOutput::OnColor)),
                )
            })
            .collect()
    }

    fn group(
        zone_box: Option<StageBox>,
        grid_position: impl Fn(u32) -> GridPosition,
    ) -> CompiledGroup {
        CompiledGroup {
            members: (0..8)
                .map(|index| CompiledGroupMember {
                    instance_index: index as usize,
                    grid_position: grid_position(index),
                })
                .collect(),
            zone_box,
            motion_stretch: MotionStretch::REAL_DEGREES,
            scene_dmx: None,
        }
    }

    /// 4 x 2 cells.
    fn grid_group() -> CompiledGroup {
        group(None, |index| GridPosition {
            column: index % 4,
            columns: 4,
            row: index / 4,
            rows: 2,
        })
    }

    /// 8 x 4 x 4 m around the stage center, from the floor up.
    const ROOM: StageBox = StageBox {
        from: StagePoint::new(-4.0, -2.0, 0.0),
        to: StagePoint::new(4.0, 2.0, 4.0),
    };

    fn zone_group(zone_box: StageBox) -> CompiledGroup {
        group(Some(zone_box), |_| GridPosition::ONLY)
    }

    fn axis(axis: Axis, direction: Direction) -> ModeAxis {
        ModeAxis { axis, direction }
    }

    fn line(along: Axis, direction: Direction) -> Mode {
        Mode::Line {
            x: axis(along, direction),
        }
    }

    fn area(x: Axis, y: Axis, linked: bool) -> Mode {
        Mode::Area {
            x: axis(x, Direction::Forward),
            y: axis(y, Direction::Forward),
            linked,
        }
    }

    /// What the eight lights get. The count is the same for all of them.
    struct Placed {
        x: Vec<f32>,
        y: Vec<f32>,
        x_indexes: Vec<u32>,
        x_count: u32,
        y_indexes: Vec<u32>,
        y_count: u32,
    }

    fn placed_in(group: &CompiledGroup, mode: Mode) -> Placed {
        let places = places(mode, group, &lights());
        let indexes = |of: fn(&LightPlace) -> LightIndex| -> (Vec<u32>, u32) {
            let count = places.first().map_or(0, |place| of(place).count());
            assert!(places.iter().all(|place| of(place).count() == count));
            let indexes = places.iter().map(|place| of(place).index()).collect();
            (indexes, count)
        };
        let (x_indexes, x_count) = indexes(|place| place.x_index);
        let (y_indexes, y_count) = indexes(|place| place.y_index);
        Placed {
            x: places.iter().map(|place| place.x.fraction()).collect(),
            y: places.iter().map(|place| place.y.fraction()).collect(),
            x_indexes,
            x_count,
            y_indexes,
            y_count,
        }
    }

    fn on_grid(mode: Mode) -> Placed {
        placed_in(&grid_group(), mode)
    }

    fn in_room(mode: Mode) -> Placed {
        placed_in(&zone_group(ROOM), mode)
    }

    #[test]
    fn a_light_of_the_grid_sits_in_the_middle_of_its_field_and_reverse_turns_the_line() {
        let columns = on_grid(line(Axis::Column, Direction::Forward));
        assert_eq!(columns.x[..4], [0.125, 0.375, 0.625, 0.875]);
        assert_eq!(columns.x[4..], columns.x[..4]);
        assert_eq!(columns.x_indexes, [0, 1, 2, 3, 0, 1, 2, 3]);
        assert_eq!(columns.x_count, 4);
        let reversed = on_grid(line(Axis::Column, Direction::Reverse));
        assert_eq!(reversed.x[..4], [0.875, 0.625, 0.375, 0.125]);
        assert_eq!(reversed.x_indexes[..4], [3, 2, 1, 0]);
        assert_eq!(field_middle(0, 1), 0.5);
    }

    #[test]
    fn a_light_of_a_zone_sits_at_its_share_of_the_box_and_on_a_face_at_0_or_1() {
        // -3 m in a box 8 m wide from -4 m is an eighth from the left.
        let room = in_room(line(Axis::Width, Direction::Forward));
        assert_eq!(room.x[..4], [0.125, 0.375, 0.625, 0.875]);
        // A box that ends at the outer lights puts them on its faces, so in a loop both read the
        // same.
        let fitted = StageBox {
            from: StagePoint::new(-3.0, 0.0, 2.0),
            to: StagePoint::new(3.0, 1.0, 3.0),
        };
        let fitted = placed_in(&zone_group(fitted), line(Axis::Width, Direction::Forward));
        let thirds = [0.0, 1.0 / 3.0, 2.0 / 3.0, 1.0];
        for (x, third) in fitted.x[..4].iter().zip(thirds) {
            assert!((x - third).abs() < 1e-6, "{x} is not {third}");
        }
        assert_eq!(fitted.x_indexes[..4], [0, 1, 2, 3]);
    }

    #[test]
    fn along_an_axis_the_box_is_flat_on_every_light_stands_in_the_middle() {
        let flat = StageBox {
            from: StagePoint::new(-4.0, 0.0, 0.0),
            to: StagePoint::new(4.0, 0.0, 4.0),
        };
        let depth = placed_in(&zone_group(flat), line(Axis::Depth, Direction::Forward));
        assert_eq!(depth.x, [0.5; 8]);
        assert_eq!(depth.x_indexes, [0; 8]);
        assert_eq!(depth.x_count, 1);
        // The flat axis stays in the middle.
        let linked = placed_in(&zone_group(flat), area(Axis::Width, Axis::Depth, true));
        assert_eq!(linked.y, [0.5; 8]);
        assert_eq!(linked.x[..4], [0.125, 0.375, 0.625, 0.875]);
    }

    #[test]
    fn an_unlinked_area_runs_each_number_over_its_own_side() {
        let room = in_room(area(Axis::Width, Axis::Height, false));
        // 2 m of 4 m is the middle.
        assert_eq!((room.x[0], room.y[0]), (0.125, 0.5));
        assert_eq!((room.x[7], room.y[7]), (0.875, 0.75));
        assert_eq!((room.x_count, room.y_count), (4, 2));
        let grid = on_grid(area(Axis::Row, Axis::Column, false));
        assert_eq!((grid.x[0], grid.x[4]), (0.25, 0.75));
        assert_eq!(grid.y[..4], [0.125, 0.375, 0.625, 0.875]);
        assert_eq!(grid.x_indexes, [0, 0, 0, 0, 1, 1, 1, 1]);
        assert_eq!(grid.y_indexes, [0, 1, 2, 3, 0, 1, 2, 3]);
        assert_eq!((grid.x_count, grid.y_count), (2, 4));
    }

    #[test]
    fn a_linked_area_keeps_the_longer_side_and_centers_the_shorter_one_at_the_same_scale() {
        // 8 m wide and 4 m high: a meter is an eighth along both, so the height spans the middle
        // half.
        let room = in_room(area(Axis::Width, Axis::Height, true));
        assert_eq!((room.x[0], room.y[0]), (0.125, 0.5));
        assert_eq!((room.x[7], room.y[7]), (0.875, 0.625));
        // 4 columns and 2 rows: a field is a quarter along both.
        let grid = on_grid(area(Axis::Column, Axis::Row, true));
        assert_eq!(grid.x[..4], [0.125, 0.375, 0.625, 0.875]);
        assert_eq!((grid.y[0], grid.y[4]), (0.375, 0.625));
        let turned = on_grid(Mode::Area {
            x: axis(Axis::Column, Direction::Forward),
            y: axis(Axis::Row, Direction::Reverse),
            linked: true,
        });
        assert_eq!((turned.y[0], turned.y[4]), (0.625, 0.375));
    }

    #[test]
    fn lights_of_a_zone_count_in_the_order_of_their_places_and_share_the_index_of_one() {
        let width = in_room(line(Axis::Width, Direction::Forward));
        assert_eq!(width.x_indexes, [0, 1, 2, 3, 0, 1, 2, 3]);
        assert_eq!(width.x_count, 4);
        let depth = in_room(line(Axis::Depth, Direction::Reverse));
        assert_eq!(depth.x_indexes, [1, 1, 1, 1, 0, 0, 0, 0]);
        assert_eq!(depth.x_count, 2);
        // Linking scales the numbers, not the indexes.
        let linked = in_room(area(Axis::Height, Axis::Width, true));
        assert_eq!(linked.x_indexes, [0, 0, 0, 0, 1, 1, 1, 1]);
        assert_eq!(linked.y_indexes, [0, 1, 2, 3, 0, 1, 2, 3]);
        assert_eq!((linked.x_count, linked.y_count), (2, 4));
    }

    #[test]
    fn an_area_counts_each_number_along_its_own_axis_and_reverse_counts_backwards() {
        let turned = on_grid(Mode::Area {
            x: axis(Axis::Column, Direction::Forward),
            y: axis(Axis::Row, Direction::Reverse),
            linked: true,
        });
        assert_eq!(turned.x_indexes, [0, 1, 2, 3, 0, 1, 2, 3]);
        assert_eq!(turned.y_indexes, [1, 1, 1, 1, 0, 0, 0, 0]);
    }

    #[test]
    fn a_folding_direction_counts_from_the_middle_of_the_grid_and_of_the_box() {
        let grid = on_grid(line(Axis::Column, Direction::CenterOut));
        assert_eq!(grid.x[..4], [0.75, 0.25, 0.25, 0.75]);
        assert_eq!(grid.x_indexes[..4], [1, 0, 0, 1]);
        assert_eq!(grid.x_count, 2);
        let room = in_room(line(Axis::Width, Direction::EdgesIn));
        assert_eq!(room.x[..4], [0.25, 0.75, 0.75, 0.25]);
        assert_eq!(room.x_indexes[..4], [0, 1, 1, 0]);
        assert_eq!(room.x_count, 2);
        // Two rows fold into one.
        let rows = on_grid(line(Axis::Row, Direction::CenterOut));
        assert_eq!(rows.x_indexes, [0; 8]);
        assert_eq!(rows.x_count, 1);
    }

    #[test]
    fn two_lights_at_the_same_distance_from_the_middle_of_a_box_share_an_index() {
        // Eight lights 1 m apart, the last one 1 mm askew.
        let even = &[-3.5, -2.5, -1.5, -0.5, 0.5, 1.5, 2.5, 3.501][..];
        // With an odd count one light hangs in the middle.
        let odd = &[-2.0, -1.0, 0.0, 1.0, 2.0][..];
        for (row, direction, expected) in [
            (even, Direction::CenterOut, &[3, 2, 1, 0, 0, 1, 2, 3][..]),
            (even, Direction::EdgesIn, &[0, 1, 2, 3, 3, 2, 1, 0]),
            (even, Direction::Forward, &[0, 1, 2, 3, 4, 5, 6, 7]),
            (odd, Direction::CenterOut, &[2, 1, 0, 1, 2]),
            (odd, Direction::EdgesIn, &[0, 1, 2, 1, 0]),
        ] {
            let row: Vec<CompiledInstance> = row
                .iter()
                .map(|x| {
                    CompiledInstance::new(
                        crate::dmx::UniverseNumber::FIRST,
                        StagePoint::new(*x, 0.0, 2.0),
                        Target::Dim(DimTarget::new(Uuid::nil(), DimOutput::OnColor)),
                    )
                })
                .collect();
            let places = places(line(Axis::Width, direction), &zone_group(ROOM), &row);
            let lights = places.iter().take(row.len());
            let indexes: Vec<u32> = lights.map(|place| place.x_index.index()).collect();
            assert_eq!(indexes, expected, "{direction:?}");
        }
    }

    #[test]
    fn empty_cells_of_the_grid_count() {
        let mut group = grid_group();
        group
            .members
            .retain(|member| member.grid_position.column != 1);
        let places = places(line(Axis::Column, Direction::Forward), &group, &lights());
        let indexes: Vec<u32> = places.iter().map(|place| place.x_index.index()).collect();
        assert_eq!(indexes, [0, 2, 3, 0, 2, 3]);
        assert!(places.iter().all(|place| place.x_index.count() == 4));
    }

    #[test]
    fn a_number_the_form_does_not_have_stays_0_and_its_light_is_the_only_one() {
        let group = grid_group();
        let point = places(Mode::Point {}, &group, &lights());
        assert!(point.iter().all(|place| {
            place.x == Percent::ZERO
                && place.y == Percent::ZERO
                && place.x_index == LightIndex::ONLY
                && place.y_index == LightIndex::ONLY
        }));
        let line = places(line(Axis::Column, Direction::Forward), &group, &lights());
        assert!(line.iter().all(|place| place.y_index == LightIndex::ONLY));
    }
}
