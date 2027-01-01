//! Reads one mode of a fixture file of the Open Fixture Library (OFL) into the parts and channels a
//! fixture type is made from.
//!
//! `definition` parses the JSON, `layout` finds the addresses, `matrix` makes the parts and
//! `functions` the functions; the rest is in `type_proposal`. A mode Lumeton cannot show is left
//! out with its reason. OFL files say less than GDTF files, so three defaults are filled in: home
//! is the middle of a travel, an axis rests at home, and a shutter rests open.

#![deny(
    clippy::indexing_slicing,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "an OFL file comes from outside: no index and no cast may trust it"
)]

mod definition;
mod functions;
mod layout;
mod matrix;
mod measure;
mod values;

use crate::model::{Channels, FixturePart};
#[cfg(test)]
use crate::type_proposal::SourceChannel;
use crate::type_proposal::{
    ContentRejection, LONGEST_TEXT, MOST_ENTRIES, ModeContent, ReadChannel,
};
use definition::{Fixture, ModeSpec};
use functions::{ChannelReader, ModeFacts};
use imbl::Vector;
use layout::DeviceChannels;
use matrix::{Matrix, PixelParts};
use serde_json::Value;
use std::collections::HashSet;
use uuid::Uuid;

/// Why an OFL file cannot be read at all: what is wrong, what the user can do, then the technical
/// reason in parentheses.
#[derive(Debug, thiserror::Error)]
pub enum OflFileError {
    #[error(
        "it is no fixture of the Open Fixture Library, or it is damaged. Download the fixture there again, as Open Fixture Library JSON. ({0})"
    )]
    NoFixture(#[from] serde_json::Error),
    /// Other JSON, such as the list of all manufacturers.
    #[error(
        "it is no fixture of the Open Fixture Library. Download the fixture there, as Open Fixture Library JSON. (it has no name or no modes)"
    )]
    NotOfAFixture,
    #[error("the fixture has another name in the Open Fixture Library. Download {0} there.")]
    Moved(String),
    #[error(
        "it holds a text far longer than any in a real fixture. Download the fixture again, as Open Fixture Library JSON."
    )]
    EndlessText,
}

/// Why Lumeton cannot show a mode, as a [`ModeRejection`](crate::source_file::ModeRejection).
#[derive(Clone, Debug, PartialEq, thiserror::Error)]
pub enum OflModeRejection {
    #[error("it needs more than the 512 channels of a universe")]
    TooManyChannels,
    #[error("its fixture has far more pixels or pixel groups than any real one")]
    TooManyPixels,
    #[error("its channels have far more functions than those of any real fixture")]
    TooManyFunctions,
    #[error("one of its channels is missing in the file (channel \"{0}\")")]
    ChannelNotFound(String),
    #[error("one of its channels has two DMX addresses (channel \"{0}\")")]
    ChannelTwice(String),
    #[error(
        "one of its channels uses more than the {most} DMX addresses Lumeton plays (channel \"{0}\")",
        most = Channels::MAX_BYTES
    )]
    TooManyBytes(String),
    #[error("one of its channels names DMX values it does not have (channel \"{0}\")")]
    ValuesOutOfPlace(String),
    #[error("one of its pixels is missing in the file (pixel \"{0}\")")]
    PixelNotFound(String),
    #[error(
        "the pixel groups \"{first}\" and \"{second}\" share some of their pixels; Lumeton reads groups that lie apart or inside each other"
    )]
    PixelGroupsCross { first: String, second: String },
    #[error(transparent)]
    Content(#[from] ContentRejection),
}

/// A parsed OFL file.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct OflDefinition(Fixture);

impl OflDefinition {
    pub(crate) fn read(file: &[u8]) -> Result<Self, OflFileError> {
        if longest_text(&serde_json::from_slice(file)?) > LONGEST_TEXT {
            return Err(OflFileError::EndlessText);
        }
        let fixture: Fixture = serde_json::from_slice(file)?;
        if let Some(place) = fixture.redirect_to {
            return Err(OflFileError::Moved(place));
        }
        if fixture.name.trim().is_empty() || fixture.modes.is_empty() {
            return Err(OflFileError::NotOfAFixture);
        }
        Ok(Self(fixture))
    }

    /// The key of the manufacturer in the OFL, because the file does not have its name. Empty for a
    /// file without one.
    pub(crate) fn manufacturer(&self) -> &str {
        &self.0.manufacturer_key
    }

    pub(crate) fn device(&self) -> &str {
        &self.0.name
    }

    /// In the order of the file.
    pub(crate) fn mode_names(&self) -> impl Iterator<Item = &str> {
        self.0.modes.iter().map(|mode| mode.name.as_str())
    }

    fn device_channels(&self) -> Result<Device<'_>, OflModeRejection> {
        let fixture = &self.0;
        let matrix = fixture.matrix.as_ref().map(Matrix::of).transpose()?;
        Ok(Device {
            channels: DeviceChannels::of(fixture, matrix.as_ref())?,
            fixture,
            matrix,
        })
    }

    /// The channels of the mode as the file describes them. None for a mode Lumeton cannot show.
    #[cfg(test)]
    pub(crate) fn source_channels(&self, name: &str) -> Vec<SourceChannel> {
        let mut channels = Vec::new();
        if let Some(mode) = self.0.modes.iter().find(|mode| mode.name == name)
            && let Ok(device) = self.device_channels()
            && let Ok((placed, _)) = device.channels.of_mode(mode, device.matrix.as_ref())
        {
            channels.extend(placed.iter().map(functions::source_channel));
        }
        channels
    }

    /// `None` when the file has no mode of this name.
    pub(crate) fn mode(
        &self,
        name: &str,
        new_id: fn() -> Uuid,
    ) -> Option<Result<(Vector<FixturePart>, ModeContent), OflModeRejection>> {
        let mode = self.0.modes.iter().find(|mode| mode.name == name)?;
        let device = self.device_channels();
        Some(device.and_then(|device| device.layout(mode, new_id)?.content(new_id)))
    }
}

/// In bytes, the names of the fields included.
fn longest_text(value: &Value) -> usize {
    let longest = match value {
        Value::String(text) => Some(text.len()),
        Value::Array(values) => values.iter().map(longest_text).max(),
        Value::Object(fields) => {
            let fields = fields.iter();
            let texts = fields.map(|(name, value)| name.len().max(longest_text(value)));
            texts.max()
        }
        Value::Null | Value::Bool(_) | Value::Number(_) => None,
    };
    longest.unwrap_or(0)
}

/// What all modes of a device share.
struct Device<'a> {
    fixture: &'a Fixture,
    matrix: Option<Matrix>,
    channels: DeviceChannels<'a>,
}

struct ModeLayout {
    parts: Vector<FixturePart>,
    channels: Vec<ReadChannel>,
    /// Counts unused addresses at the end too.
    footprint: usize,
}

impl Device<'_> {
    fn layout(
        &self,
        mode: &ModeSpec,
        new_id: fn() -> Uuid,
    ) -> Result<ModeLayout, OflModeRejection> {
        let matrix = self.matrix.as_ref();
        let (placed, footprint) = self.channels.of_mode(mode, matrix)?;
        let functions = placed.iter().map(|one| one.spec.capabilities().count());
        if functions.sum::<usize>() > MOST_ENTRIES {
            return Err(OflModeRejection::TooManyFunctions);
        }
        let mut used: Vec<&str> = Vec::new();
        let mut known = HashSet::new();
        for pixel in placed.iter().filter_map(|channel| channel.pixel.as_deref()) {
            if known.insert(pixel) {
                used.push(pixel);
            }
        }
        let PixelParts { parts, part_of } = match matrix {
            Some(matrix) => {
                let device = &self.fixture.physical;
                PixelParts::of(matrix, &used, device, &mode.physical, new_id)?
            }
            None => PixelParts::default(),
        };
        let reader = ChannelReader {
            wheels: &self.fixture.wheels,
            is_hazer: self.fixture.categories.iter().any(|name| name == "Hazer"),
            facts: &ModeFacts::of(&placed),
            new_id,
        };
        let mut channels = Vec::new();
        for channel in &placed {
            let part_id = channel
                .pixel
                .as_ref()
                .and_then(|pixel| part_of.get(pixel).copied().flatten());
            channels.push(reader.read(channel, part_id)?);
        }
        Ok(ModeLayout {
            parts,
            channels,
            footprint,
        })
    }
}

impl ModeLayout {
    fn content(
        self,
        new_id: fn() -> Uuid,
    ) -> Result<(Vector<FixturePart>, ModeContent), OflModeRejection> {
        let content = ModeContent::of(&self.parts, self.channels, self.footprint, new_id)?;
        Ok((self.parts, content))
    }
}
