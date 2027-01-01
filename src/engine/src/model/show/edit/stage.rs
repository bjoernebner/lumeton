use super::super::{ObjectKind, Show, ShowError, find, position, remove, upsert};
use super::new_id_free;
use crate::model::NewId;
use crate::model::fixture::{CapabilityInstance, Fixture};
use crate::model::fixture_type::{FixtureType, FixtureTypeEdit};
use crate::model::stage::Stage;
use crate::model::zone::{StageBox, StagePoint, ZoneAxis};
use imbl::Vector;
use serde::Deserialize;
use std::collections::{HashMap, HashSet};
use std::num::NonZeroUsize;
use ts_rs::TS;
use uuid::Uuid;

impl Show {
    pub(super) fn put_fixture_type(
        mut self,
        stage_id: Uuid,
        fixture_type: FixtureType,
        new_id: NewId,
    ) -> Result<Self, ShowError> {
        let fixture_type = self.with_held_source(fixture_type)?;
        let type_id = fixture_type.id;
        let mut stage = self.stage(stage_id)?.clone();
        upsert(&mut stage.fixture_types, fixture_type);
        let stage = self.aligned_stage(stage, Some(type_id), new_id);
        upsert(&mut self.stages, stage);
        Ok(self)
    }

    /// Keeps the source file the show knows for the type: an edit can neither remove nor change it.
    /// Only a new type brings its own.
    fn with_held_source(&self, mut fixture_type: FixtureType) -> Result<FixtureType, ShowError> {
        let Ok(held) = self.fixture_type(fixture_type.id) else {
            return Ok(fixture_type);
        };
        match (&fixture_type.source, &held.source) {
            (None, _) => fixture_type.source.clone_from(&held.source),
            (Some(named), Some(held)) if named == held => {}
            (Some(named), _) => {
                return Err(ShowError::SourceChanged {
                    type_id: fixture_type.id,
                    file_name: named.file_name.clone(),
                });
            }
        }
        Ok(fixture_type)
    }

    /// The fixtures follow as after a put.
    pub(super) fn edit_fixture_type(
        self,
        type_id: Uuid,
        edit: FixtureTypeEdit,
        new_id: NewId,
    ) -> Result<Self, ShowError> {
        let stage_id = self.stage_of_fixture_type(type_id)?.id;
        let mut fixture_type = self.fixture_type(type_id)?.clone();
        fixture_type
            .apply(edit, new_id)
            .map_err(|error| ShowError::FixtureType { type_id, error })?;
        self.put_fixture_type(stage_id, fixture_type, new_id)
    }

    /// Only for a stage the show has; a new one comes through `add_stage`. Its fixture types keep
    /// their source files.
    pub(super) fn put_stage(self, mut stage: Stage, new_id: NewId) -> Result<Self, ShowError> {
        position(&self.stages, stage.id)?;
        for fixture_type in stage.fixture_types.iter_mut() {
            *fixture_type = self.with_held_source(fixture_type.clone())?;
        }
        self.store_stage(stage, new_id)
    }

    pub(super) fn add_stage(self, stage: Stage, new_id: NewId) -> Result<Self, ShowError> {
        new_id_free(
            find(&self.stages, stage.id).is_ok(),
            ObjectKind::Stage,
            stage.id,
        )?;
        self.store_stage(stage, new_id)
    }

    pub(super) fn duplicate_stage(
        mut self,
        stage_id: Uuid,
        copy_id: Uuid,
        new_id: NewId,
    ) -> Result<Self, ShowError> {
        let index = position(&self.stages, stage_id)?;
        let original = find(&self.stages, stage_id)?;
        let copy = original.copy(copy_id, new_id);
        self.stages.insert(index + 1, copy);
        Ok(self)
    }

    pub(super) fn remove_stage(mut self, stage_id: Uuid) -> Result<Self, ShowError> {
        let index = position(&self.stages, stage_id)?;
        self.stages.remove(index);
        Ok(self)
    }

    pub(super) fn put_fixture(
        self,
        stage_id: Uuid,
        fixture: Fixture,
        new_id: NewId,
    ) -> Result<Self, ShowError> {
        let mut stage = self.stage(stage_id)?.clone();
        upsert(&mut stage.fixtures, fixture);
        self.store_stage(stage, new_id)
    }

    /// Aligns the capability instances of every fixture to its type, so the engine and not the
    /// client decides them.
    fn store_stage(mut self, stage: Stage, new_id: NewId) -> Result<Self, ShowError> {
        let stage = self.aligned_stage(stage, None, new_id);
        upsert(&mut self.stages, stage);
        Ok(self)
    }

    /// Aligns the fixtures to their types, or only those of `only_type`. Removed instances leave
    /// empty cells, and a grid without any capability goes.
    fn aligned_stage(&self, mut stage: Stage, only_type: Option<Uuid>, new_id: NewId) -> Stage {
        let stored: HashMap<Uuid, &Fixture> = self
            .all_fixtures()
            .map(|fixture| (fixture.id, fixture))
            .collect();
        let mut removed = HashSet::new();
        stage.fixtures = stage
            .fixtures
            .iter()
            .map(|fixture| {
                if only_type.is_some_and(|type_id| fixture.fixture_type_id != Some(type_id)) {
                    return fixture.clone();
                }
                let aligned = aligned_fixture(&stage.fixture_types, fixture.clone(), new_id);
                let before = stored.get(&fixture.id).copied().unwrap_or(fixture);
                removed.extend(dropped_instance_ids(before, &aligned));
                aligned
            })
            .collect();
        stage.without_instances(&removed)
    }

    /// One edit for both, so one undo takes back the type and the fixture.
    pub(super) fn patch_fixture(
        self,
        stage_id: Uuid,
        imported_type: Option<FixtureType>,
        fixture: Fixture,
        new_id: NewId,
    ) -> Result<Self, ShowError> {
        new_id_free(
            self.stage_of_fixture(fixture.id).is_ok(),
            ObjectKind::Fixture,
            fixture.id,
        )?;
        let show = match imported_type {
            Some(fixture_type) => self.put_fixture_type(stage_id, fixture_type, new_id)?,
            None => self,
        };
        show.put_fixture(stage_id, fixture, new_id)
    }

    /// The fixture gets new instances, and the old ones leave their groups. This is also how a
    /// fixture changes its DMX mode.
    pub(super) fn set_fixture_type(
        self,
        fixture_id: Uuid,
        fixture_type_id: Uuid,
        new_id: NewId,
    ) -> Result<Self, ShowError> {
        let stage = self.stage_of_fixture(fixture_id)?;
        let stage_id = stage.id;
        let mut fixture = find(&stage.fixtures, fixture_id)?.clone();
        fixture.fixture_type_id = Some(fixture_type_id);
        self.put_fixture(stage_id, fixture, new_id)
    }

    /// The copies keep their formation and stand beside the originals. Each gets the lowest free
    /// number and the next free address. If one finds no address, the whole step fails.
    pub(super) fn duplicate_fixtures(
        self,
        copies: &[FixtureCopy],
        new_id: NewId,
    ) -> Result<Self, ShowError> {
        let ids: Vec<Uuid> = copies.iter().map(|copy| copy.id).collect();
        let first = ids.first().ok_or(ShowError::NoFixtures)?;
        let stage_id = self.stage_of_fixture(*first)?.id;
        let around = self.box_around_fixtures(stage_id, &ids)?;
        let shift = shift_beside(self.stage(stage_id)?, &ids, around);
        copies.iter().try_fold(self, |show, copy| {
            show.duplicate_fixture(stage_id, *copy, shift, new_id)
        })
    }

    fn duplicate_fixture(
        self,
        stage_id: Uuid,
        FixtureCopy { id, copy_id }: FixtureCopy,
        shift: StagePoint,
        new_id: NewId,
    ) -> Result<Self, ShowError> {
        new_id_free(
            self.stage_of_fixture(copy_id).is_ok(),
            ObjectKind::Fixture,
            copy_id,
        )?;
        let stage = self.stage(stage_id)?;
        let original = find(&stage.fixtures, id)?;
        let channel_count = stage
            .type_of(original)
            .and_then(|fixture_type| NonZeroUsize::new(fixture_type.channel_count()));
        let start_address = match channel_count {
            Some(channel_count) => stage
                .next_free_address(original.start_address, channel_count)
                .ok_or(ShowError::NoFreeAddress {
                    stage_id,
                    fixture_id: id,
                    channel_count,
                })?,
            // A fixture without channels needs no address of its own.
            None => original.start_address,
        };
        let place = moved(original.place(), shift);
        let copy = Fixture {
            number: self.free_fixture_number(stage_id)?,
            start_address,
            x: place.x,
            y: place.y,
            z: place.z,
            ..original.duplicate(copy_id, new_id)
        };
        self.put_fixture(stage_id, copy, new_id)
    }

    pub(super) fn duplicate_fixture_type(
        mut self,
        type_id: Uuid,
        copy_id: Uuid,
        new_id: NewId,
    ) -> Result<Self, ShowError> {
        let taken = self.fixture_type(copy_id).is_ok();
        new_id_free(taken, ObjectKind::FixtureType, copy_id)?;
        let stage_id = self.stage_of_fixture_type(type_id)?.id;
        let fixture_types = &mut self.stage_mut(stage_id)?.fixture_types;
        let index = position(fixture_types, type_id)?;
        let original = find(fixture_types, type_id)?.clone();
        fixture_types.insert(index + 1, original.with_fresh_ids(copy_id, new_id));
        Ok(self)
    }

    pub(super) fn remove_fixture_type(mut self, type_id: Uuid) -> Result<Self, ShowError> {
        let in_use = self.fixture_type_removal_blocker(type_id).is_some();
        let stage_id = self.stage_of_fixture_type(type_id)?.id;
        let fixture_types = &mut self.stage_mut(stage_id)?.fixture_types;
        remove(fixture_types, type_id, in_use)?;
        Ok(self)
    }

    /// One unknown id refuses the whole step.
    pub(super) fn remove_fixtures(self, fixture_ids: &[Uuid]) -> Result<Self, ShowError> {
        check_fixture_ids(fixture_ids)?;
        fixture_ids
            .iter()
            .try_fold(self, |show, id| show.remove_fixture(*id))
    }

    /// Its cells become empty. A grid without any capability goes.
    pub(super) fn remove_fixture(mut self, fixture_id: Uuid) -> Result<Self, ShowError> {
        let stage = self.stage_of_fixture(fixture_id)?;
        let removed: HashSet<Uuid> = find(&stage.fixtures, fixture_id)?.instance_ids().collect();
        let mut stage = stage.clone().without_instances(&removed);
        remove(&mut stage.fixtures, fixture_id, false)?;
        upsert(&mut self.stages, stage);
        Ok(self)
    }
}

/// A fixture to copy and the id of the copy.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct FixtureCopy {
    pub id: Uuid,
    pub copy_id: Uuid,
}

/// The gap between the originals and their copies, in meters.
const BESIDE_M: f64 = 1.0;
/// The grid of the stage view, in meters.
const GRID_M: f64 = 0.25;
/// Fixtures closer than this count as one place, in meters.
const ONE_PLACE_M: f64 = 0.5;

/// How far to move the copies so they stand beside the originals: to the right, else to the left,
/// behind or in front, wherever no fixture stands. Without room they stay on top of the originals.
/// `around` is the box of the originals.
fn shift_beside(stage: &Stage, fixture_ids: &[Uuid], around: StageBox) -> StagePoint {
    let step = |axis| {
        // A hair less, so rounding does not add a step.
        let length = (around.length(axis) / GRID_M - 1e-6).ceil().max(0.0) * GRID_M;
        length + BESIDE_M
    };
    let (across, deep) = (step(ZoneAxis::Width), step(ZoneAxis::Depth));
    let originals: Vec<StagePoint> = stage
        .fixtures
        .iter()
        .filter(|fixture| fixture_ids.contains(&fixture.id))
        .map(Fixture::place)
        .collect();
    let room = stage.cuboid();
    let is_free = |place: StagePoint| {
        stage.fixtures.iter().map(Fixture::place).all(|other| {
            let (x, y, z) = (place.x - other.x, place.y - other.y, place.z - other.z);
            (x * x + y * y + z * z).sqrt() >= ONE_PLACE_M
        })
    };
    [(across, 0.0), (-across, 0.0), (0.0, deep), (0.0, -deep)]
        .into_iter()
        .flat_map(|(x, y)| {
            (1..)
                .map(move |steps| StagePoint::new(x * f64::from(steps), y * f64::from(steps), 0.0))
                .take_while(|shift| {
                    originals
                        .iter()
                        .all(|place| room.holds(moved(*place, *shift)))
                })
        })
        .find(|shift| originals.iter().all(|place| is_free(moved(*place, *shift))))
        .unwrap_or(StagePoint::new(0.0, 0.0, 0.0))
}

/// Rounded to the millimeter, because sums of meters leave stray digits.
fn moved(place: StagePoint, by: StagePoint) -> StagePoint {
    let to_millimeter = |meters: f64| (meters * 1000.0).round() / 1000.0;
    StagePoint::new(
        to_millimeter(place.x + by.x),
        to_millimeter(place.y + by.y),
        to_millimeter(place.z + by.z),
    )
}

/// One instance per capability of its type; existing ids are kept. A fixture whose type is missing
/// stays as it is, so `check` reports it.
fn aligned_fixture(
    fixture_types: &Vector<FixtureType>,
    mut fixture: Fixture,
    new_id: NewId,
) -> Fixture {
    let capability_ids = match fixture.fixture_type_id {
        None => Vec::new(),
        Some(type_id) => match fixture_types.iter().find(|item| item.id == type_id) {
            Some(fixture_type) => fixture_type.capability_ids(),
            None => return fixture,
        },
    };
    fixture.capability_instances =
        aligned_instances(&fixture.capability_instances, capability_ids, new_id);
    fixture
}

/// The capability instances that `after` lacks.
fn dropped_instance_ids(before: &Fixture, after: &Fixture) -> HashSet<Uuid> {
    let kept: HashSet<Uuid> = after.instance_ids().collect();
    before
        .instance_ids()
        .filter(|id| !kept.contains(id))
        .collect()
}

/// In the order of the type. Existing instances keep their id.
fn aligned_instances(
    existing: &Vector<CapabilityInstance>,
    capability_ids: Vec<Uuid>,
    new_id: NewId,
) -> Vector<CapabilityInstance> {
    // Reversed, so the first of several instances for one capability wins.
    let mut by_capability: HashMap<Uuid, Uuid> = existing
        .iter()
        .rev()
        .map(|instance| (instance.capability_id, instance.id))
        .collect();
    capability_ids
        .into_iter()
        .map(|capability_id| CapabilityInstance {
            id: by_capability
                .remove(&capability_id)
                .unwrap_or_else(&mut *new_id),
            capability_id,
        })
        .collect()
}

/// At least one, and each only once.
pub(super) fn check_fixture_ids(fixture_ids: &[Uuid]) -> Result<(), ShowError> {
    if fixture_ids.is_empty() {
        return Err(ShowError::NoFixtures);
    }
    let mut seen = HashSet::new();
    match fixture_ids.iter().find(|id| !seen.insert(**id)) {
        Some(id) => Err(ShowError::FixtureTwice(*id)),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::test_shows::*;
    use std::num::NonZeroUsize;

    #[test]
    fn a_fixture_can_always_go_and_leaves_its_cells_empty() {
        let (show, _, dims) = show_with_dimmers_on_two_stages();
        let spots = Uuid::from_u128(3);
        let pair = Uuid::from_u128(4);
        let grid_of = |group_id, cells: [Option<Uuid>; 4]| {
            GroupAssignment::Grid(GroupGrid::new(group_id, 2, 2, cells).expect("grid"))
        };
        let [first, second] = [dims[0][0], dims[0][1]];
        let show = show
            .edited(ShowEdit::PutGroup(group(spots)))
            .and_then(|show| show.edited(ShowEdit::PutGroup(group(pair))))
            .expect("groups");
        let mut stage = show.stage(STAGE).expect("stage").clone();
        stage.put_group_assignment(grid_of(spots, [Some(first), Some(second), None, None]));
        stage.put_group_assignment(grid_of(pair, [None, Some(second), None, None]));
        let all_dim = all_group(&show, GroupType::Dim).id;
        stage.put_group_assignment(GroupAssignment::Zone(ZoneGroupAssignment {
            group_id: all_dim,
            excluded: Vector::unit(second),
            invert: None,
        }));
        let show = show.edited(ShowEdit::PutStage(stage)).expect("grids");
        assert!(
            show.removal_blocks()
                .iter()
                .all(|block| { show.all_fixtures().all(|fixture| fixture.id != block.id) })
        );
        // The first cell empties and the second fixture keeps its cell.
        let without_first = show
            .clone()
            .edited(ShowEdit::RemoveFixtures {
                ids: vec![Uuid::from_u128(41)],
            })
            .expect("the first fixture goes");
        let stage = without_first.stage(STAGE).expect("stage");
        assert_eq!(stage.fixtures.len(), 1);
        assert_eq!(
            stage.group_assignment(spots),
            Some(&grid_of(spots, [None, Some(second), None, None]))
        );
        // The grid keeps its two columns. A grid without any capability goes, and so does an
        // exclusion of what is gone.
        let without_second = show
            .edited(ShowEdit::RemoveFixtures {
                ids: vec![Uuid::from_u128(42)],
            })
            .expect("the second fixture goes");
        let stage = without_second.stage(STAGE).expect("stage");
        assert_eq!(
            stage.group_assignment(spots),
            Some(&grid_of(spots, [Some(first), None, None, None]))
        );
        assert_eq!(stage.group_assignment(pair), None);
        assert_eq!(stage.group_assignment(all_dim), None);
    }

    #[test]
    fn putting_a_fixture_type_adds_and_removes_capability_instances() {
        let type_id = Uuid::from_u128(6);
        let dim_type = dim_of(type_id);
        let color_type = color_of(type_id);
        let fixture_id = Uuid::from_u128(9);
        let dim_instance = Uuid::from_u128(8);
        let group_id = Uuid::from_u128(3);
        let show = show()
            .with_type(STAGE, dimmer_type(type_id))
            .with_fixture(STAGE, fixture(fixture_id, type_id, dim_instance, dim_type))
            .edited(ShowEdit::PutGroup(group(group_id)))
            .expect("group")
            .put_grid(group_id, vec![dim_instance])
            .expect("grid");

        let mut with_color = dimmer_type(type_id);
        add_color(&mut with_color);
        let show = show.with_type(STAGE, with_color);
        let instances = &fixtures_of(&show)[0].capability_instances;
        let types: Vec<Uuid> = instances
            .iter()
            .map(|instance| instance.capability_id)
            .collect();
        assert_eq!(types, [dim_type, color_type]);
        assert_eq!(instances[0].id, dim_instance);
        assert_eq!(
            grids_of(&show)[0].cells(),
            &Vector::from(vec![Some(dim_instance)])
        );

        let show = show.with_type(STAGE, dimmer_type(type_id));
        let instances = &fixtures_of(&show)[0].capability_instances;
        assert_eq!(instances.len(), 1);
        assert_eq!(
            instances[0],
            CapabilityInstance {
                id: dim_instance,
                capability_id: dim_type
            }
        );
    }

    #[test]
    fn a_duplicated_fixture_type_stands_after_its_original_and_leaves_every_fixture_with_it() {
        let (show, _, _) = show_with_dimmers_on_two_stages();
        let (original, copy_id) = (Uuid::from_u128(6), Uuid::from_u128(902));
        let show = show
            .edited(ShowEdit::DuplicateFixtureType {
                id: original,
                copy_id,
            })
            .expect("copy");
        let stage = show.stage_of_fixture_type(copy_id).expect("stage");
        let ids: Vec<Uuid> = stage.fixture_types.iter().map(|item| item.id).collect();
        let at = ids.iter().position(|id| *id == original).expect("original");
        assert_eq!(ids[at + 1], copy_id);
        assert!(
            stage
                .fixtures
                .iter()
                .all(|item| item.fixture_type_id != Some(copy_id))
        );
        let (held, copy) = (&stage.fixture_types[at], &stage.fixture_types[at + 1]);
        assert_eq!(copy.name, held.name);
        assert!(copy.same_definition(held));
        assert_ne!(copy.capabilities[0].id, held.capabilities[0].id);
    }

    #[test]
    fn an_edited_fixture_type_keeps_the_cells_of_what_stays_and_empties_those_of_what_goes() {
        let type_id = Uuid::from_u128(6);
        let (dim_type, color_type) = (dim_of(type_id), color_of(type_id));
        let (dim_group, color_group) = (Uuid::from_u128(3), Uuid::from_u128(4));
        let mut typed = dimmer_and_gobo_type(type_id);
        add_color(&mut typed);
        let placed = fixture(Uuid::from_u128(9), type_id, Uuid::from_u128(8), dim_type);
        let show = show()
            .edited(ShowEdit::PutFixtureType {
                stage_id: STAGE,
                fixture_type: typed,
            })
            .and_then(|show| {
                show.edited(ShowEdit::PatchFixture {
                    stage_id: STAGE,
                    imported_type: None,
                    fixture: placed,
                })
            })
            .expect("fixture");
        let instance_of = |show: &Show, capability_id: Uuid| {
            let mut instances = fixtures_of(show)[0].capability_instances.iter();
            instances
                .find(|instance| instance.capability_id == capability_id)
                .map(|instance| instance.id)
        };
        let dim = instance_of(&show, dim_type).expect("dim");
        let color = instance_of(&show, color_type).expect("color");
        let show = show
            .edited(ShowEdit::PutGroup(group(dim_group)))
            .and_then(|show| show.put_grid(dim_group, vec![dim]))
            .and_then(|show| {
                show.edited(ShowEdit::PutGroup(Group {
                    content: GroupContent::Color {
                        mix: GroupMix::NEUTRAL,
                    },
                    ..group(color_group)
                }))
            })
            .and_then(|show| show.put_grid(color_group, vec![color]))
            .expect("grids");
        let scene_group_id = Uuid::from_u128(5);
        let gobo = capability_instance_of(&show, GOBO_WHEEL);
        let show = show
            .edited(ShowEdit::PutGroup(scene_group(scene_group_id, &[])))
            .and_then(|show| show.put_grid(scene_group_id, vec![gobo]))
            .expect("scene grid");
        let cells = |show: &Show| -> Vec<Vector<Option<Uuid>>> {
            let grids = grids_of(show);
            grids.into_iter().map(|grid| grid.cells().clone()).collect()
        };
        let before = cells(&show);

        // A new channel changes nothing a group holds.
        let mut with_channel = show.fixture_type(type_id).expect("type").clone();
        test_types::add_channel(&mut with_channel);
        let show = show.with_type(STAGE, with_channel);
        assert_eq!(cells(&show), before);
        assert_eq!(fixtures_of(&show)[0].capability_instances.len(), 3);
        // The grid goes with the Color it held, the Dim stays.
        let show = show
            .edited(ShowEdit::EditFixtureType {
                fixture_type_id: type_id,
                edit: FixtureTypeEdit::RemoveCapability(color_type),
            })
            .expect("without color");
        assert_eq!(grids_of(&show).len(), 2);
        assert_eq!(instance_of(&show, color_type), None);
        assert_eq!(instance_of(&show, dim_type), Some(dim));
        assert_eq!(fixtures_of(&show)[0].capability_instances.len(), 2);
        let show = show
            .edited(ShowEdit::EditFixtureType {
                fixture_type_id: type_id,
                edit: FixtureTypeEdit::RemoveCapability(dim_type),
            })
            .expect("without dim");
        assert_eq!(grids_of(&show).len(), 1);
        let show = show
            .edited(ShowEdit::EditFixtureType {
                fixture_type_id: type_id,
                edit: FixtureTypeEdit::RemoveCapability(GOBO_WHEEL),
            })
            .expect("without gobo");
        assert!(grids_of(&show).is_empty());
    }

    #[test]
    fn a_placed_fixture_gets_its_capabilities_and_a_stored_one_must_have_them() {
        let type_id = Uuid::from_u128(6);
        let dim_type = dim_of(type_id);
        let color_type = color_of(type_id);
        let mut typed = dimmer_type(type_id);
        add_color(&mut typed);
        let show = show().with_type(STAGE, typed);
        let placed = fixture(Uuid::from_u128(9), type_id, Uuid::from_u128(8), dim_type);

        let aligned = show.clone().with_fixture(STAGE, placed.clone());
        let instances = &fixtures_of(&aligned)[0].capability_instances;
        assert_eq!(instances.len(), 2);
        assert_eq!(instances[0].id, Uuid::from_u128(8));

        // A stored show is checked as it is, without aligning.
        let mut stored = show;
        stored.stages[0].fixtures.push_back(placed);
        assert_eq!(
            stored.check(),
            Err(ShowError::MissingCapability {
                fixture_id: Uuid::from_u128(9),
                capability_id: color_type,
            })
        );
        let fixture_id = Uuid::from_u128(9);
        let stored_with = |change: &dyn Fn(&mut Fixture)| {
            let mut stored = aligned.clone();
            change(&mut stored.stages[0].fixtures[0]);
            stored.check()
        };
        let foreign = Uuid::from_u128(77);
        let instance = |capability_id: Uuid| CapabilityInstance {
            id: Uuid::from_u128(78),
            capability_id,
        };
        for (change, error) in [
            (
                &(|fixture: &mut Fixture| {
                    fixture.capability_instances.push_back(instance(dim_type));
                }) as &dyn Fn(&mut Fixture),
                ShowError::CapabilityTwice {
                    fixture_id,
                    capability_id: dim_type,
                },
            ),
            (
                &|fixture: &mut Fixture| {
                    fixture.capability_instances.push_back(instance(foreign));
                },
                ShowError::ForeignCapability {
                    fixture_id,
                    capability_id: foreign,
                },
            ),
            (
                &|fixture: &mut Fixture| fixture.fixture_type_id = None,
                ShowError::InstancesWithoutType(fixture_id),
            ),
        ] {
            assert_eq!(stored_with(change), Err(error));
        }
    }

    /// A stage of 6 by 4 m with universes 1 and 3 and three-channel dimmers, given as x, y,
    /// universe and address. The ids count from 1.
    fn show_with_wide_dimmers(at: &[(f64, f64, i32, i32)]) -> Show {
        let type_id = Uuid::from_u128(600);
        let mut dimmer = dimmer_type(type_id);
        test_types::add_channel(&mut dimmer);
        test_types::add_channel(&mut dimmer);
        assert_eq!(dimmer.channel_count(), 3);
        let mut stage = show().stage(STAGE).expect("stage").clone();
        stage.fixture_types.push_back(dimmer);
        let universe = |number| UniverseNumber::try_from(number).expect("universe");
        stage.universes = vec![universe(1), universe(3)].try_into().expect("list");
        for (index, (x, y, universe_number, address)) in (1..).zip(at) {
            stage.fixtures.push_back(Fixture {
                number: FixtureNumber::try_from(index).expect("number"),
                x: *x,
                y: *y,
                start_address: PatchAddress {
                    universe: universe(*universe_number),
                    address: DmxAddress::try_from(*address).expect("address"),
                },
                capability_instances: Vector::new(),
                ..fixture(
                    Uuid::from_u128(index as u128),
                    type_id,
                    Uuid::nil(),
                    Uuid::nil(),
                )
            });
        }
        show().edited(ShowEdit::PutStage(stage)).expect("rig")
    }

    /// The copies as x, y, universe and address.
    fn copies_of(show: Show, ids: &[u128]) -> Result<Vec<(f64, f64, u16, u16)>, ShowError> {
        let copies = ids
            .iter()
            .map(|id| FixtureCopy {
                id: Uuid::from_u128(*id),
                copy_id: Uuid::from_u128(1000 + id),
            })
            .collect();
        let show = show.edited(ShowEdit::DuplicateFixtures { copies })?;
        let stage = show.stage(STAGE).expect("stage");
        let copies = ids.iter().map(|id| {
            let copy = stage.fixture(Uuid::from_u128(1000 + id)).expect("copy");
            let PatchAddress { universe, address } = copy.start_address;
            (copy.x, copy.y, universe.value(), address.value())
        });
        Ok(copies.collect())
    }

    #[test]
    fn copies_stand_beside_their_originals_in_the_same_formation_where_no_fixture_stands() {
        for (rig, ids, copies, why) in [
            (
                &[(0.0, 0.0), (1.0, 0.5)][..],
                &[1, 2][..],
                &[(2.0, 0.0), (3.0, 0.5)][..],
                "to the right",
            ),
            (&[(3.0, 0.0)], &[1], &[(2.0, 0.0)], "left at the edge"),
            (
                &[(2.0, 0.0), (3.0, 0.0)],
                &[1],
                &[(1.0, 0.0)],
                "past the edge a neighbour stands at",
            ),
            (
                &[(-3.0, 0.0), (3.0, 0.0)],
                &[1, 2],
                &[(-3.0, 1.0), (3.0, 1.0)],
                "behind a row as wide as the stage",
            ),
            (
                &[(-3.0, -2.0), (3.0, 2.0)],
                &[1, 2],
                &[(-3.0, -2.0), (3.0, 2.0)],
                "nowhere else to go",
            ),
        ] {
            let at: Vec<_> = (0..)
                .zip(rig)
                .map(|(index, (x, y))| (*x, *y, 1, 1 + 3 * index))
                .collect();
            let placed: Vec<(f64, f64)> = copies_of(show_with_wide_dimmers(&at), ids)
                .expect("copies")
                .iter()
                .map(|(x, y, ..)| (*x, *y))
                .collect();
            assert_eq!(placed, copies, "{why}");
        }
    }

    #[test]
    fn a_copy_takes_the_next_addresses_after_its_original_that_no_fixture_listens_on() {
        let addresses = |at: &[(i32, i32)], ids: &[u128]| {
            let at: Vec<_> = at.iter().map(|(u, a)| (0.0, 0.0, *u, *a)).collect();
            copies_of(show_with_wide_dimmers(&at), ids).map(|copies| {
                let addresses = copies
                    .iter()
                    .map(|(_, _, universe, address)| (*universe, *address));
                addresses.collect::<Vec<_>>()
            })
        };
        // The two addresses between 1.4 and 1.6 are too few.
        assert_eq!(addresses(&[(1, 1), (1, 6)], &[1]), Ok(vec![(1, 9)]));
        assert_eq!(
            addresses(&[(1, 1), (1, 4)], &[1, 2]),
            Ok(vec![(1, 7), (1, 10)])
        );
        // The next universe follows, and after the last one the first.
        assert_eq!(addresses(&[(1, 508)], &[1]), Ok(vec![(3, 1)]));
        assert_eq!(addresses(&[(3, 510)], &[1]), Ok(vec![(1, 1)]));

        let full: Vec<(i32, i32)> = [1, 3]
            .into_iter()
            .flat_map(|universe| (0..170).map(move |index| (universe, 1 + 3 * index)))
            .collect();
        assert_eq!(
            addresses(&full, &[1]),
            Err(ShowError::NoFreeAddress {
                stage_id: STAGE,
                fixture_id: Uuid::from_u128(1),
                channel_count: NonZeroUsize::new(3).expect("three"),
            })
        );
    }

    #[test]
    fn a_new_fixture_finds_room_behind_the_last_one_of_its_universe_then_in_the_next_gap() {
        let free = |at: &[(i32, i32)], universe: i32| {
            let rig: Vec<_> = at
                .iter()
                .map(|(universe, address)| (0.0, 0.0, *universe, *address))
                .collect();
            let show = show_with_wide_dimmers(&rig);
            let universe = UniverseNumber::try_from(universe).expect("universe");
            show.stage(STAGE)
                .expect("stage")
                .free_address_after_last(universe, NonZeroUsize::new(3).expect("three"))
                .map(|found| (found.universe.value(), found.address.value()))
        };
        // Not in the gap before the last fixture, where a device may be planned.
        assert_eq!(free(&[(1, 1), (1, 20)], 1), Some((1, 23)));
        assert_eq!(free(&[(1, 1), (1, 20)], 3), Some((3, 1)));
        assert_eq!(free(&[(1, 1), (1, 508)], 1), Some((3, 1)));
        assert_eq!(free(&[(1, 1), (3, 508)], 3), Some((1, 4)));
        let full: Vec<(i32, i32)> = [1, 3]
            .into_iter()
            .flat_map(|universe| (0..170).map(move |index| (universe, 1 + 3 * index)))
            .collect();
        assert_eq!(free(&full, 1), None);
    }

    #[test]
    fn a_copied_stage_has_its_name_new_ids_the_same_numbers_and_grids_that_hold_its_own_capabilities()
     {
        let type_id = Uuid::from_u128(6);
        let capability_id = dim_of(type_id);
        let group_id = Uuid::from_u128(3);
        let copy_id = Uuid::from_u128(901);
        let floor = Uuid::from_u128(70);
        let show = show()
            .with_type(STAGE, dimmer_type(type_id))
            .with_fixture(
                STAGE,
                fixture(
                    Uuid::from_u128(9),
                    type_id,
                    Uuid::from_u128(8),
                    capability_id,
                ),
            )
            .edited(ShowEdit::PutGroup(group(group_id)))
            .expect("group")
            .put_grid(group_id, vec![Uuid::from_u128(8)])
            .expect("grid")
            .edited(ShowEdit::PutGroup(group_of_all(Uuid::from_u128(4))))
            .expect("zone group")
            .edited(ShowEdit::AddZone {
                zone: zone(floor),
                group_id: Some(Uuid::from_u128(4)),
                stage_id: STAGE,
                around: vec![ZoneBoxItem::Fixture {
                    fixture_id: Uuid::from_u128(9),
                }],
            })
            .expect("zone");
        let all_dim = all_group(&show, GroupType::Dim).id;
        let show = show
            .on_stage(|stage| {
                stage.put_group_assignment(GroupAssignment::Zone(ZoneGroupAssignment {
                    group_id: all_dim,
                    excluded: Vector::unit(Uuid::from_u128(8)),
                    invert: None,
                }));
                stage.show_setup.groups_left_out.push_back(group_id);
            })
            .expect("show setup")
            .edited(ShowEdit::AddStage(Stage::blank(Uuid::from_u128(902))))
            .expect("third stage")
            .edited(ShowEdit::DuplicateStage { id: STAGE, copy_id })
            .expect("copy");
        let ids: Vec<Uuid> = show.stages().iter().map(|stage| stage.id).collect();
        assert_eq!(ids, [STAGE, copy_id, Uuid::from_u128(902)]);
        let copy = show.stage(copy_id).expect("copy");
        assert_eq!(copy.name, "Stage");
        let fixture = &copy.fixtures[0];
        assert_ne!(fixture.id, Uuid::from_u128(9));
        assert_eq!(fixture.number, FixtureNumber::FIRST);
        let capability = fixture.capability_instances[0].id;
        assert_ne!(capability, Uuid::from_u128(8));
        assert_eq!(
            copy.group_grid(group_id).expect("grid").cells()[0],
            Some(capability)
        );
        // The zone boxes stay, and the copy excludes its own capabilities.
        assert_eq!(
            copy.zone_box(floor),
            show.stage(STAGE).expect("stage").zone_box(floor)
        );
        assert!(copy.zone_box(floor).is_some());
        let all_dim = all_group(&show, GroupType::Dim).id;
        let excluded = &copy
            .zone_group_assignment(all_dim)
            .expect("excluded")
            .excluded;
        assert_eq!(excluded.iter().copied().collect::<Vec<_>>(), [capability]);
        assert!(copy.show_setup.groups_left_out.contains(&group_id));
        let blank = show.stage(Uuid::from_u128(902)).expect("blank");
        assert_eq!(blank.show_setup, crate::model::ShowSetup::blank());
    }

    #[test]
    fn the_last_stage_stays() {
        assert_eq!(
            show().edited(ShowEdit::RemoveStage { id: STAGE }),
            Err(ShowError::NoStage)
        );
        let second = Uuid::from_u128(901);
        let show = show()
            .edited(ShowEdit::AddStage(Stage::blank(second)))
            .expect("second")
            .edited(ShowEdit::RemoveStage { id: STAGE })
            .expect("removed");
        let ids: Vec<Uuid> = show.stages().iter().map(|stage| stage.id).collect();
        assert_eq!(ids, [second]);
    }

    #[test]
    fn a_put_stage_replaces_only_a_stage_of_the_show() {
        let unknown = Uuid::from_u128(903);
        assert_eq!(
            show().edited(ShowEdit::PutStage(Stage::blank(unknown))),
            Err(ShowError::NotFound {
                kind: ObjectKind::Stage,
                id: unknown,
            })
        );
    }

    #[test]
    fn a_put_stage_rejects_a_grid_without_a_capability() {
        let group_id = Uuid::from_u128(3);
        let show = show()
            .edited(ShowEdit::PutGroup(group(group_id)))
            .expect("group");
        let mut stage = show.stage(STAGE).expect("stage").clone();
        let empty = GroupGrid::new(group_id, 2, 1, [None, None]).expect("grid");
        stage.put_group_assignment(GroupAssignment::Grid(empty));
        assert_eq!(
            show.edited(ShowEdit::PutStage(stage)),
            Err(ShowError::EmptyGrid {
                stage_id: STAGE,
                group_id,
            })
        );
    }

    #[test]
    fn fixture_numbers_repeat_across_stages_and_grids_hold_only_their_stage() {
        let type_id = Uuid::from_u128(6);
        let capability_id = dim_of(type_id);
        let group_id = Uuid::from_u128(3);
        let second = Uuid::from_u128(901);
        let second_type = Uuid::from_u128(16);
        let show = show()
            .with_type(STAGE, dimmer_type(type_id))
            .with_fixture(
                STAGE,
                fixture(
                    Uuid::from_u128(9),
                    type_id,
                    Uuid::from_u128(8),
                    capability_id,
                ),
            )
            .edited(ShowEdit::AddStage(Stage::blank(second)))
            .expect("second stage")
            .with_type(second, dimmer_type(second_type))
            .with_fixture(
                second,
                fixture(
                    Uuid::from_u128(19),
                    second_type,
                    Uuid::from_u128(18),
                    dim_of(second_type),
                ),
            )
            .edited(ShowEdit::PutGroup(group(group_id)))
            .expect("group");
        assert_eq!(
            show.clone().put_grid(group_id, vec![Uuid::from_u128(18)]),
            Err(ShowError::NotOnStage {
                stage_id: STAGE,
                group_id,
                instance_id: Uuid::from_u128(18),
            })
        );
        let placed = show
            .edited(ShowEdit::PlaceInGroup {
                stage_id: second,
                group_id,
                cell: 0,
                instance_ids: vec![Uuid::from_u128(18)],
            })
            .expect("placed on the second stage");
        assert!(
            placed
                .stage(STAGE)
                .expect("stage")
                .group_grid(group_id)
                .is_none()
        );
        assert_eq!(
            placed
                .stage(second)
                .expect("stage")
                .group_grid(group_id)
                .map(GroupGrid::cells),
            Some(&Vector::from(vec![Some(Uuid::from_u128(18))]))
        );
    }
}
