use super::{Show, ShowError, find};
use crate::dmx::StageUniverses;
use crate::model::NewId;
use crate::model::fixture::Fixture;
use crate::model::fixture_type::FixtureType;
use crate::model::stage::{ShowSetup, Stage, StageSize};
use imbl::Vector;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// The content of a stage file (`.lumstage`): size, fixture types and fixtures. The show setup stays
/// in the show. It has neither id nor name, because the place and the name of the file say both.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", try_from = "StoredStageFile")]
pub(crate) struct StageFile {
    pub width: StageSize,
    pub depth: StageSize,
    pub height: StageSize,
    pub universes: StageUniverses,
    pub fixture_types: Vector<FixtureType>,
    pub fixtures: Vector<Fixture>,
}

/// The stored form, before it is checked.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct StoredStageFile {
    width: StageSize,
    depth: StageSize,
    height: StageSize,
    universes: StageUniverses,
    fixture_types: Vector<FixtureType>,
    fixtures: Vector<Fixture>,
}

impl TryFrom<StoredStageFile> for StageFile {
    type Error = ShowError;

    fn try_from(stored: StoredStageFile) -> Result<Self, ShowError> {
        let stage_file = Self {
            width: stored.width,
            depth: stored.depth,
            height: stored.height,
            universes: stored.universes,
            fixture_types: stored.fixture_types,
            fixtures: stored.fixtures,
        };
        stage_file.check()?;
        Ok(stage_file)
    }
}

impl StageFile {
    /// Applies the rules of a stage in a show.
    pub(crate) fn check(&self) -> Result<(), ShowError> {
        let mut counter = 0u128;
        let mut counted = || {
            counter += 1;
            Uuid::from_u128(counter)
        };
        let mut show = Show::blank(Uuid::nil(), Uuid::nil(), Uuid::nil(), &mut counted);
        // A show wants a name for its stage, and the name of the file is not known here.
        let name = "Stage".to_owned();
        show.stages = Vector::unit(self.stage(Uuid::nil(), name));
        show.check()
    }

    /// A copy with new ids and an empty show setup, so it shares nothing with a second import.
    pub(crate) fn as_new_stage(&self, stage_id: Uuid, name: String, new_id: NewId) -> Stage {
        self.stage(stage_id, name).copy(stage_id, new_id)
    }

    fn of(stage: &Stage) -> Self {
        Self {
            width: stage.width,
            depth: stage.depth,
            height: stage.height,
            universes: stage.universes.clone(),
            fixture_types: stage.fixture_types.clone(),
            fixtures: stage.fixtures.clone(),
        }
    }

    /// With an empty show setup.
    pub(crate) fn stage(&self, id: Uuid, name: String) -> Stage {
        Stage {
            id,
            name,
            width: self.width,
            depth: self.depth,
            height: self.height,
            universes: self.universes.clone(),
            fixture_types: self.fixture_types.clone(),
            fixtures: self.fixtures.clone(),
            show_setup: ShowSetup::blank(),
        }
    }
}

impl Show {
    pub(crate) fn stage_file(&self, stage_id: Uuid) -> Result<StageFile, ShowError> {
        Ok(StageFile::of(find(&self.stages, stage_id)?))
    }
}
