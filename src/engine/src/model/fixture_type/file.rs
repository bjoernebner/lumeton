use super::{Capability, FixturePart, FixtureSource, FixtureType, FixtureTypeError};
use imbl::Vector;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// The content of a fixture type file. It has neither id nor name, because the place and the name of
/// the file say both.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "StoredFixtureTypeFile", into = "StoredFixtureTypeFile")]
pub(crate) struct FixtureTypeFile(FixtureType);

impl FixtureTypeFile {
    pub(crate) fn of(fixture_type: FixtureType) -> Self {
        Self(FixtureType {
            id: Uuid::nil(),
            name: String::new(),
            ..fixture_type
        })
    }

    pub(crate) fn manufacturer(&self) -> &str {
        &self.0.manufacturer
    }

    pub(crate) fn channel_count(&self) -> usize {
        self.0.channel_count()
    }

    pub(crate) fn into_fixture_type(self, id: Uuid, name: String) -> FixtureType {
        FixtureType { id, name, ..self.0 }
    }
}

/// The stored form, before it is checked.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct StoredFixtureTypeFile {
    manufacturer: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    source: Option<FixtureSource>,
    parts: Vector<FixturePart>,
    defaults: Vec<u8>,
    capabilities: Vector<Capability>,
}

impl TryFrom<StoredFixtureTypeFile> for FixtureTypeFile {
    type Error = FixtureTypeError;

    fn try_from(stored: StoredFixtureTypeFile) -> Result<Self, FixtureTypeError> {
        let fixture_type = FixtureType {
            id: Uuid::nil(),
            manufacturer: stored.manufacturer,
            name: String::new(),
            source: stored.source,
            parts: stored.parts,
            defaults: stored.defaults,
            capabilities: stored.capabilities,
        };
        fixture_type.check()?;
        Ok(Self(fixture_type))
    }
}

impl From<FixtureTypeFile> for StoredFixtureTypeFile {
    fn from(FixtureTypeFile(fixture_type): FixtureTypeFile) -> Self {
        Self {
            manufacturer: fixture_type.manufacturer,
            source: fixture_type.source,
            parts: fixture_type.parts,
            defaults: fixture_type.defaults,
            capabilities: fixture_type.capabilities,
        }
    }
}
