use super::fixture_type::AxisLengths;
use super::rotation::{AxisDegrees, Rotation};
use super::zone::StagePoint;
use crate::dmx::PatchAddress;
use crate::model::NewId;
use crate::value::OutOfRange;
use imbl::Vector;
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

/// A capability of one fixture on a stage. Groups hold it by this id.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CapabilityInstance {
    pub id: Uuid,
    /// The capability in the fixture type.
    pub capability_id: Uuid,
}

/// The instances under new ids. `copies` collects the new id for each old one.
pub(crate) fn copied_instances(
    instances: &Vector<CapabilityInstance>,
    new_capability_id: impl Fn(Uuid) -> Uuid,
    copies: &mut std::collections::HashMap<Uuid, Uuid>,
    new_id: NewId,
) -> Vector<CapabilityInstance> {
    instances
        .iter()
        .map(|instance| {
            let copy = CapabilityInstance {
                id: new_id(),
                capability_id: new_capability_id(instance.capability_id),
            };
            copies.insert(instance.id, copy.id);
            copy
        })
        .collect()
}

/// The number a fixture is called by, unique on its stage. It is not the DMX address, so repatching
/// keeps it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[serde(try_from = "i32", into = "u32")]
#[ts(as = "u32")]
pub struct FixtureNumber(u32);

impl FixtureNumber {
    pub const FIRST: Self = Self(1);
    pub const LAST: Self = Self(99_999);

    pub fn value(self) -> u32 {
        self.0
    }

    pub fn all() -> impl Iterator<Item = Self> {
        (Self::FIRST.0..=Self::LAST.0).map(Self)
    }
}

impl TryFrom<i32> for FixtureNumber {
    type Error = OutOfRange;

    fn try_from(value: i32) -> Result<Self, OutOfRange> {
        let value = OutOfRange::check(
            "Fixture number",
            value,
            Self::FIRST.0 as i32,
            Self::LAST.0 as i32,
        )?;
        Ok(Self(value as u32))
    }
}

impl From<FixtureNumber> for u32 {
    fn from(number: FixtureNumber) -> Self {
        number.0
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Fixture {
    pub id: Uuid,
    pub number: FixtureNumber,
    /// A type of its stage. A fixture without one sends nothing.
    pub fixture_type_id: Option<Uuid>,
    pub start_address: PatchAddress,
    /// Position in meters, in the stage coordinates of MVR: +X to the right as the audience sees
    /// it, +Y upstage, +Z up from the floor.
    pub x: f64,
    pub y: f64,
    pub z: f64,
    /// Mounting in degrees, as in MVR and GDTF: unrotated, the body hangs and its beam points
    /// straight down. It turns about the stage axes first by X, then Y, then Z, each
    /// counterclockwise seen from the positive axis.
    pub rotation_x_deg: f64,
    pub rotation_y_deg: f64,
    pub rotation_z_deg: f64,
    #[ts(as = "Vec<CapabilityInstance>")]
    pub capability_instances: Vector<CapabilityInstance>,
}

impl Fixture {
    /// A new fixture, hanging unrotated at `place`. The capabilities follow when it goes into the
    /// show.
    pub(crate) fn new(
        id: Uuid,
        fixture_type_id: Uuid,
        number: FixtureNumber,
        start_address: PatchAddress,
        place: StagePoint,
    ) -> Self {
        Self {
            id,
            number,
            fixture_type_id: Some(fixture_type_id),
            start_address,
            x: place.x,
            y: place.y,
            z: place.z,
            rotation_x_deg: 0.0,
            rotation_y_deg: 0.0,
            rotation_z_deg: 0.0,
            capability_instances: Vector::new(),
        }
    }

    pub(crate) fn place(&self) -> StagePoint {
        StagePoint::new(self.x, self.y, self.z)
    }

    /// Where a part of the fixture sits on the stage.
    pub(crate) fn part_place(&self, offset: AxisLengths) -> StagePoint {
        let mounting = Rotation::from_degrees(AxisDegrees::new(
            self.rotation_x_deg,
            self.rotation_y_deg,
            self.rotation_z_deg,
        ));
        let [x, y, z] = mounting.to_outer([offset.x, offset.y, offset.z]);
        StagePoint::new(self.x + x, self.y + y, self.z + z)
    }

    /// A copy with new ids that keeps number, place and address.
    pub(crate) fn duplicate(&self, id: Uuid, new_id: NewId) -> Self {
        let mut copies = std::collections::HashMap::new();
        Self {
            id,
            capability_instances: copied_instances(
                &self.capability_instances,
                |id| id,
                &mut copies,
                new_id,
            ),
            ..self.clone()
        }
    }

    pub(crate) fn instance_ids(&self) -> impl Iterator<Item = Uuid> + '_ {
        self.capability_instances.iter().map(|instance| instance.id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mounted(x_deg: f64, y_deg: f64, z_deg: f64) -> Fixture {
        let mut fixture = Fixture::new(
            Uuid::new_v4(),
            Uuid::from_u128(1),
            FixtureNumber::try_from(1).unwrap(),
            PatchAddress::FIRST,
            StagePoint::new(1.0, 2.0, 3.0),
        );
        fixture.rotation_x_deg = x_deg;
        fixture.rotation_y_deg = y_deg;
        fixture.rotation_z_deg = z_deg;
        fixture
    }

    fn rounded(place: StagePoint) -> (f64, f64, f64) {
        let round = |value: f64| (value * 1e9).round() / 1e9;
        (round(place.x), round(place.y), round(place.z))
    }

    #[test]
    fn a_part_sits_at_its_offset_turned_by_the_mounting() {
        let cell = AxisLengths::new(0.5, 0.0, 0.0);
        assert_eq!(
            rounded(mounted(0.0, 0.0, 0.0).part_place(cell)),
            (1.5, 2.0, 3.0)
        );
        // A bar turned a quarter about Z runs from downstage to upstage.
        assert_eq!(
            rounded(mounted(0.0, 0.0, 90.0).part_place(cell)),
            (1.0, 2.5, 3.0)
        );
        // Facing the audience, the upstage edge of a matrix ends up on top.
        let top_row = AxisLengths::new(0.0, -0.25, 0.0);
        assert_eq!(
            rounded(mounted(-90.0, 0.0, 0.0).part_place(top_row)),
            (1.0, 2.0, 3.25)
        );
        // X turns first, then Z, so the row stays on top.
        assert_eq!(
            rounded(mounted(-90.0, 0.0, 90.0).part_place(top_row)),
            (1.0, 2.0, 3.25)
        );
    }
}
