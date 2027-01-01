//! The ZIP archive of a GDTF file. Nothing is unpacked beyond a limit, because a small file can
//! unpack to more than the memory of the computer.

use super::GdtfFileError;
use crate::model::GoboImage;
use std::io::{self, Cursor, Read};
use zip::ZipArchive;
use zip::result::ZipError;

/// The largest real definition has 6 MB.
const MAX_DEFINITION: u64 = 64 << 20;

/// The largest real picture has 1.3 MB.
const MAX_PICTURE: u64 = 16 << 20;

pub(super) struct Archive<'a>(ZipArchive<Cursor<&'a [u8]>>);

#[derive(Debug, thiserror::Error)]
enum UnpackError {
    #[error("the file does not hold it")]
    Missing,
    #[error("it unpacks to more than {} MB", .0 >> 20)]
    TooLarge(u64),
    #[error(transparent)]
    Zip(ZipError),
    #[error(transparent)]
    Io(#[from] io::Error),
}

impl<'a> Archive<'a> {
    pub(super) fn open(file: &'a [u8]) -> Result<Self, GdtfFileError> {
        let archive = ZipArchive::new(Cursor::new(file)).map_err(GdtfFileError::NoArchive)?;
        Ok(Self(archive))
    }

    /// The text of `description.xml`.
    pub(super) fn definition(&mut self) -> Result<String, GdtfFileError> {
        let xml =
            self.unpacked("description.xml", MAX_DEFINITION)
                .map_err(|error| match error {
                    UnpackError::Missing => GdtfFileError::NoDefinition,
                    UnpackError::TooLarge(_) => GdtfFileError::TooLarge,
                    error => GdtfFileError::Damaged(error.to_string()),
                })?;
        String::from_utf8(xml).map_err(|error| GdtfFileError::Damaged(error.to_string()))
    }

    /// The picture a wheel slot names, or why it cannot be shown.
    pub(super) fn wheel_picture(&mut self, name: &str) -> Result<GoboImage, String> {
        let png = self
            .unpacked(&format!("wheels/{name}.png"), MAX_PICTURE)
            .map_err(|error| error.to_string())?;
        GoboImage::from_png(&png).map_err(|error| error.to_string())
    }

    fn unpacked(&mut self, name: &str, most: u64) -> Result<Vec<u8>, UnpackError> {
        let entry = self.0.by_name(name).map_err(|error| match error {
            ZipError::FileNotFound => UnpackError::Missing,
            error => UnpackError::Zip(error),
        })?;
        let mut unpacked = Vec::new();
        // One byte more shows that the limit is passed.
        entry.take(most + 1).read_to_end(&mut unpacked)?;
        if unpacked.len() as u64 > most {
            return Err(UnpackError::TooLarge(most));
        }
        Ok(unpacked)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn nothing_is_unpacked_beyond_its_limit() {
        let mut file = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let options = zip::write::SimpleFileOptions::default();
        file.start_file("long", options).unwrap();
        file.write_all(&[7; 1000]).unwrap();
        let file = file.finish().unwrap().into_inner();
        let mut archive = Archive::open(&file).unwrap();
        assert_eq!(archive.unpacked("long", 1000).unwrap(), [7; 1000]);
        assert!(matches!(
            archive.unpacked("long", 999),
            Err(UnpackError::TooLarge(999))
        ));
    }
}
