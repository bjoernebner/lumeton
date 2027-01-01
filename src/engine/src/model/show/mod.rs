//! The show and the only way to change it. `Show::apply` (`edit`) hands back a new show that passed
//! `Show::check`; the session keeps the old one for undo. Faders, knobs and switches come as
//! console messages and go through `mixer` and `edit/clip`.

use super::clip::Clip;
use super::effect::Effect;
use super::fixture::{Fixture, FixtureNumber};
use super::fixture_type::FixtureType;
use super::group::{Group, GroupType};
use super::group_assignment::GroupGrid;
use super::mixer::MixerMaster;
use super::program::Program;
use super::stage::{Stage, StageSize};
use super::track::Track;
use super::zone::Zone;
use crate::dmx::DmxAddress;
use crate::model::NewId;
use imbl::Vector;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use ts_rs::TS;
use uuid::Uuid;

mod check;
mod edit;
mod error;
mod mixer;
mod stage_file;
#[cfg(test)]
pub(super) mod test_shows;
mod zones;

pub(crate) use edit::ShowEdit;
#[cfg(test)]
pub(crate) use edit::{AddedClip, ClipPlace, NewClipContent};
pub(crate) use error::{ObjectKind, ShowError, WrongContent};
pub(crate) use stage_file::StageFile;
pub(crate) use zones::GroupsOnStage;

/// What a show accepts, published in the catalog for the UI.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ShowRules {
    pub min_stage_size: f64,
    pub first_address: DmxAddress,
    pub last_address: DmxAddress,
    pub first_fixture_number: FixtureNumber,
    pub last_fixture_number: FixtureNumber,
    pub max_group_cells: usize,
}

impl ShowRules {
    pub(crate) fn allowed() -> Self {
        Self {
            min_stage_size: StageSize::MIN_METERS,
            first_address: DmxAddress::FIRST,
            last_address: DmxAddress::LAST,
            first_fixture_number: FixtureNumber::FIRST,
            last_fixture_number: FixtureNumber::LAST,
            max_group_cells: GroupGrid::MAX_CELLS,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", try_from = "StoredShow")]
pub struct Show {
    id: Uuid,
    #[ts(as = "Vec<Program>")]
    programs: Vector<Program>,
    #[ts(as = "Vec<Effect>")]
    effects: Vector<Effect>,
    /// Every group but the Scene groups. Their order is the order of the tracks, the first at the
    /// bottom.
    #[ts(as = "Vec<Group>")]
    groups: Vector<Group>,
    /// The Scene groups are the top tracks. They have a list of their own, so they can never mix
    /// with the others.
    #[ts(as = "Vec<Group>")]
    scene_groups: Vector<Group>,
    /// The zone `All` is not among them.
    #[ts(as = "Vec<Zone>")]
    zones: Vector<Zone>,
    #[ts(as = "Vec<Stage>")]
    stages: Vector<Stage>,
    master: MixerMaster,
}

/// The stored form, before the references between its parts are checked.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct StoredShow {
    id: Uuid,
    programs: Vector<Program>,
    effects: Vector<Effect>,
    groups: Vector<Group>,
    scene_groups: Vector<Group>,
    zones: Vector<Zone>,
    stages: Vector<Stage>,
    master: MixerMaster,
}

impl TryFrom<StoredShow> for Show {
    type Error = ShowError;

    fn try_from(stored: StoredShow) -> Result<Self, ShowError> {
        Self {
            id: stored.id,
            programs: stored.programs,
            effects: stored.effects,
            groups: stored.groups,
            scene_groups: stored.scene_groups,
            zones: stored.zones,
            stages: stored.stages,
            master: stored.master,
        }
        .checked()
    }
}

/// A show as its file holds it, with the stage it plays on. That choice stays out of the undo
/// history, so an undo never takes it back.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", try_from = "StoredShowFile")]
pub(crate) struct ShowFile {
    pub active_stage_id: Uuid,
    /// The way from the folder of this file to the audio file, by program. It still leads there
    /// when the folder has moved and the full path in the program is out of date.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub relative_audio_paths: BTreeMap<Uuid, String>,
    pub show: Show,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct StoredShowFile {
    active_stage_id: Uuid,
    #[serde(default)]
    relative_audio_paths: BTreeMap<Uuid, String>,
    show: Show,
}

impl TryFrom<StoredShowFile> for ShowFile {
    type Error = ShowError;

    fn try_from(stored: StoredShowFile) -> Result<Self, ShowError> {
        stored.show.stage(stored.active_stage_id)?;
        for program_id in stored.relative_audio_paths.keys() {
            stored.show.program(*program_id)?;
        }
        Ok(Self {
            active_stage_id: stored.active_stage_id,
            relative_audio_paths: stored.relative_audio_paths,
            show: stored.show,
        })
    }
}

impl Show {
    /// One program, one stage and the groups `All Dim`, `All Color` and `All Motion`.
    pub(crate) fn blank(id: Uuid, program_id: Uuid, stage_id: Uuid, new_id: NewId) -> Self {
        let groups: Vector<Group> = Group::all_of_a_new_show(new_id).into_iter().collect();
        let program = Program::blank(program_id, groups.iter().map(|group| group.id), new_id);
        Self {
            id,
            programs: Vector::from(vec![program]),
            effects: Vector::new(),
            groups,
            scene_groups: Vector::new(),
            zones: Vector::new(),
            stages: Vector::unit(Stage::blank(stage_id)),
            master: MixerMaster::NEUTRAL,
        }
    }

    pub(crate) fn master(&self) -> MixerMaster {
        self.master
    }

    pub(crate) fn programs(&self) -> &Vector<Program> {
        &self.programs
    }

    pub(crate) fn effects(&self) -> &Vector<Effect> {
        &self.effects
    }

    pub(crate) fn all_fixture_types(&self) -> impl Iterator<Item = &FixtureType> {
        self.stages
            .iter()
            .flat_map(|stage| stage.fixture_types.iter())
    }

    pub(crate) fn stages(&self) -> &Vector<Stage> {
        &self.stages
    }

    pub(crate) fn all_fixtures(&self) -> impl Iterator<Item = &Fixture> {
        self.stages.iter().flat_map(|stage| stage.fixtures.iter())
    }

    /// Without the Scene groups.
    #[cfg(test)]
    pub(crate) fn groups(&self) -> &Vector<Group> {
        &self.groups
    }

    pub(crate) fn scene_groups(&self) -> &Vector<Group> {
        &self.scene_groups
    }

    /// In the order of the tracks.
    pub(crate) fn all_groups(&self) -> impl Iterator<Item = &Group> + Clone {
        self.groups.iter().chain(self.scene_groups.iter())
    }

    /// The list for groups of this type, and the index of its first track.
    pub(super) fn groups_of_type(&self, group_type: GroupType) -> (&Vector<Group>, usize) {
        match group_type {
            GroupType::Scene => (&self.scene_groups, self.groups.len()),
            _ => (&self.groups, 0),
        }
    }

    pub(super) fn groups_of_type_mut(&mut self, group_type: GroupType) -> &mut Vector<Group> {
        match group_type {
            GroupType::Scene => &mut self.scene_groups,
            _ => &mut self.groups,
        }
    }

    pub(crate) fn zones(&self) -> &Vector<Zone> {
        &self.zones
    }

    pub(crate) fn zone(&self, zone_id: Uuid) -> Result<&Zone, ShowError> {
        find(&self.zones, zone_id)
    }

    pub(crate) fn has_track(&self, track_id: Uuid) -> bool {
        self.track(track_id).is_ok()
    }

    pub(crate) fn tracks(&self) -> impl Iterator<Item = &Track> {
        self.programs
            .iter()
            .flat_map(|program| program.tracks.iter())
    }

    pub(super) fn tracks_mut(&mut self) -> impl Iterator<Item = &mut Track> {
        self.programs
            .iter_mut()
            .flat_map(|program| program.tracks.iter_mut())
    }

    pub(crate) fn track(&self, track_id: Uuid) -> Result<&Track, ShowError> {
        self.tracks()
            .find(|track| track.id == track_id)
            .ok_or(ShowError::NotFound {
                kind: ObjectKind::Track,
                id: track_id,
            })
    }

    /// In the arrangements and the perform rows.
    pub(crate) fn clips(&self) -> impl Iterator<Item = &Clip> {
        self.tracks().flat_map(Track::clips)
    }

    pub(super) fn clip_mut(
        &mut self,
        track_id: Uuid,
        clip_id: Uuid,
    ) -> Result<&mut Clip, ShowError> {
        self.track_mut(track_id)?
            .clips_mut()
            .find(|clip| clip.id == clip_id)
            .ok_or(ShowError::NotFound {
                kind: ObjectKind::Clip,
                id: clip_id,
            })
    }

    pub(crate) fn program(&self, program_id: Uuid) -> Result<&Program, ShowError> {
        find(&self.programs, program_id)
    }

    pub(crate) fn effect(&self, effect_id: Uuid) -> Result<&Effect, ShowError> {
        find(&self.effects, effect_id)
    }

    /// On any stage.
    pub(crate) fn fixture_type(&self, type_id: Uuid) -> Result<&FixtureType, ShowError> {
        self.all_fixture_types()
            .find(|fixture_type| fixture_type.id == type_id)
            .ok_or(ShowError::NotFound {
                kind: ObjectKind::FixtureType,
                id: type_id,
            })
    }

    pub(crate) fn stage_of_fixture_type(&self, type_id: Uuid) -> Result<&Stage, ShowError> {
        self.stages
            .iter()
            .find(|stage| stage.fixture_type(type_id).is_some())
            .ok_or(ShowError::NotFound {
                kind: ObjectKind::FixtureType,
                id: type_id,
            })
    }

    pub(crate) fn stage(&self, stage_id: Uuid) -> Result<&Stage, ShowError> {
        find(&self.stages, stage_id)
    }

    pub(super) fn stage_mut(&mut self, stage_id: Uuid) -> Result<&mut Stage, ShowError> {
        find_mut(&mut self.stages, stage_id)
    }

    pub(crate) fn stage_of_fixture(&self, fixture_id: Uuid) -> Result<&Stage, ShowError> {
        self.stages
            .iter()
            .find(|stage| {
                stage
                    .fixtures
                    .iter()
                    .any(|fixture| fixture.id == fixture_id)
            })
            .ok_or(ShowError::NotFound {
                kind: ObjectKind::Fixture,
                id: fixture_id,
            })
    }

    /// The lowest number no fixture of the stage has.
    pub(crate) fn free_fixture_number(&self, stage_id: Uuid) -> Result<FixtureNumber, ShowError> {
        let taken: HashSet<FixtureNumber> = self
            .stage(stage_id)?
            .fixtures
            .iter()
            .map(|fixture| fixture.number)
            .collect();
        FixtureNumber::all()
            .find(|number| !taken.contains(number))
            .ok_or(ShowError::NoFreeFixtureNumber)
    }

    pub(crate) fn group(&self, group_id: Uuid) -> Result<&Group, ShowError> {
        find(&self.groups, group_id).or_else(|_| find(&self.scene_groups, group_id))
    }

    pub(super) fn track_mut(&mut self, track_id: Uuid) -> Result<&mut Track, ShowError> {
        let program = self
            .programs
            .iter()
            .position(|program| program.tracks.iter().any(|track| track.id == track_id))
            .and_then(|index| self.programs.get_mut(index))
            .ok_or(ShowError::NotFound {
                kind: ObjectKind::Track,
                id: track_id,
            })?;
        find_mut(&mut program.tracks, track_id)
    }
}
/// An object the show keeps in a list and finds by id.
pub(super) trait ShowObject: Clone {
    const KIND: ObjectKind;
    fn object_id(&self) -> Uuid;
}

impl ShowObject for Program {
    const KIND: ObjectKind = ObjectKind::Program;
    fn object_id(&self) -> Uuid {
        self.id
    }
}

impl ShowObject for Track {
    const KIND: ObjectKind = ObjectKind::Track;
    fn object_id(&self) -> Uuid {
        self.id
    }
}

impl ShowObject for Effect {
    const KIND: ObjectKind = ObjectKind::Effect;
    fn object_id(&self) -> Uuid {
        self.id
    }
}

impl ShowObject for FixtureType {
    const KIND: ObjectKind = ObjectKind::FixtureType;
    fn object_id(&self) -> Uuid {
        self.id
    }
}

impl ShowObject for Fixture {
    const KIND: ObjectKind = ObjectKind::Fixture;
    fn object_id(&self) -> Uuid {
        self.id
    }
}

impl ShowObject for Group {
    const KIND: ObjectKind = ObjectKind::Group;
    fn object_id(&self) -> Uuid {
        self.id
    }
}

impl ShowObject for Zone {
    const KIND: ObjectKind = ObjectKind::Zone;
    fn object_id(&self) -> Uuid {
        self.id
    }
}

impl ShowObject for Stage {
    const KIND: ObjectKind = ObjectKind::Stage;
    fn object_id(&self) -> Uuid {
        self.id
    }
}

pub(super) fn position<T: ShowObject>(items: &Vector<T>, id: Uuid) -> Result<usize, ShowError> {
    items
        .iter()
        .position(|item| item.object_id() == id)
        .ok_or(ShowError::NotFound { kind: T::KIND, id })
}

pub(super) fn find<T: ShowObject>(items: &Vector<T>, id: Uuid) -> Result<&T, ShowError> {
    let index = position(items, id)?;
    items
        .get(index)
        .ok_or(ShowError::NotFound { kind: T::KIND, id })
}

/// Looks before it borrows mutably, so only the needed part of the list is copied.
pub(super) fn find_mut<T: ShowObject>(
    items: &mut Vector<T>,
    id: Uuid,
) -> Result<&mut T, ShowError> {
    let index = position(items, id)?;
    items
        .get_mut(index)
        .ok_or(ShowError::NotFound { kind: T::KIND, id })
}

/// Replaces the object with the same id, or adds it at the end.
pub(super) fn upsert<T: ShowObject>(items: &mut Vector<T>, item: T) {
    match position(items, item.object_id()) {
        Ok(index) => {
            items.set(index, item);
        }
        Err(_) => items.push_back(item),
    }
}

/// Refused while something still uses it.
pub(super) fn remove<T: ShowObject>(
    items: &mut Vector<T>,
    id: Uuid,
    in_use: bool,
) -> Result<(), ShowError> {
    let index = position(items, id)?;
    if in_use {
        return Err(ShowError::InUse { kind: T::KIND, id });
    }
    items.remove(index);
    Ok(())
}

/// Only spaces count as empty.
pub(super) fn require_name(kind: ObjectKind, id: Uuid, name: &str) -> Result<(), ShowError> {
    if name.trim().is_empty() {
        Err(ShowError::EmptyName { kind, id })
    } else {
        Ok(())
    }
}

pub(super) fn all_finite(
    kind: ObjectKind,
    id: Uuid,
    values: impl IntoIterator<Item = f64>,
) -> Result<(), ShowError> {
    if values.into_iter().all(f64::is_finite) {
        Ok(())
    } else {
        Err(ShowError::NotFinite { kind, id })
    }
}

pub(super) fn unique(kind: ObjectKind, ids: impl Iterator<Item = Uuid>) -> Result<(), ShowError> {
    let mut seen = std::collections::HashSet::new();
    for id in ids {
        if !seen.insert(id) {
            return Err(ShowError::Duplicate { kind, id });
        }
    }
    Ok(())
}
