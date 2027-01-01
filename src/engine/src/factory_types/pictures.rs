//! The gobo pictures of both sources, drawn the way the stage shows them: a gray square, white
//! where light passes. A picture is named by the SHA-256 of its file.

use super::sources::Origin;
use crate::model::{FixtureSource, GoboImage};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use image::{GrayImage, Luma, Pixel, Rgb};
use resvg::tiny_skia::{Color, Pixmap, Transform};
use resvg::usvg::{Options, Resolvers, Tree};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

pub(super) struct Pictures {
    ofl: PathBuf,
    qlc: PathBuf,
    /// The name of the drawn picture for each picture of a source, or why there is none.
    names: BTreeMap<(Origin, String), Result<String, String>>,
    drawn: BTreeMap<String, Vec<u8>>,
}

impl Pictures {
    /// `folder` holds both sources.
    pub(super) fn new(folder: &Path) -> Self {
        let gobos = |origin: Origin| folder.join(origin.folder()).join("resources/gobos");
        Self {
            ofl: gobos(Origin::Ofl),
            qlc: gobos(Origin::Qlc),
            names: BTreeMap::new(),
            drawn: BTreeMap::new(),
        }
    }

    /// `None` when there is no picture to draw.
    pub(super) fn name_of(&mut self, origin: Origin, image: &str) -> Option<String> {
        let key = (origin, image.to_owned());
        if let Some(known) = self.names.get(&key) {
            return known.clone().ok();
        }
        let drawn = self.path_of(origin, image).and_then(|path| {
            let file = std::fs::read(&path).map_err(|error| error.to_string())?;
            if path.extension().is_some_and(|ending| ending == "svg") {
                svg_of_disc(&file)
            } else {
                png_of_disc(&file)
            }
        });
        let name = drawn.map(|png| {
            let name = FixtureSource::file_hash_of(&png);
            self.drawn.insert(name.clone(), png);
            name
        });
        self.names.insert(key, name.clone());
        name.ok()
    }

    /// A wheel of the OFL names a picture by its place (`gobos/bubbles`) or by an alias from another
    /// collection (`gobos/aliases/qlcplus/Chauvet/gobo00034.svg`), one of QLC+ by its file
    /// (`Chauvet/gobo00034.svg`).
    fn path_of(&self, origin: Origin, image: &str) -> Result<PathBuf, String> {
        let found = match origin {
            Origin::Qlc => [self.qlc.join(bare(image)?)]
                .into_iter()
                .find(|path| path.is_file()),
            Origin::Ofl => {
                let name = image.strip_prefix("gobos/").ok_or(NOT_THERE)?;
                let name = match name.strip_prefix("aliases/") {
                    Some(alias) => self.name_of_alias(alias)?,
                    None => name.to_owned(),
                };
                let name = bare(&name)?;
                ["svg", "png"]
                    .map(|ending| self.ofl.join(format!("{name}.{ending}")))
                    .into_iter()
                    .find(|path| path.is_file())
            }
        };
        found.ok_or_else(|| NOT_THERE.to_owned())
    }

    fn name_of_alias(&self, alias: &str) -> Result<String, String> {
        let (collection, name) = alias.split_once('/').ok_or(NOT_THERE)?;
        let path = (self.ofl.join("aliases")).join(format!("{}.json", bare(collection)?));
        let text = std::fs::read(path).map_err(|error| error.to_string())?;
        let mut aliases: HashMap<String, String> =
            serde_json::from_slice(&text).map_err(|error| error.to_string())?;
        aliases.remove(name).ok_or_else(|| NOT_THERE.to_owned())
    }

    pub(super) fn write(&self, folder: &Path) {
        std::fs::create_dir_all(folder).expect("a folder");
        for (name, png) in &self.drawn {
            std::fs::write(folder.join(format!("{name}.png")), png).expect("a picture");
        }
    }

    pub(super) fn summary(&self) -> String {
        format!("{} gobo pictures.\n", self.drawn.len())
    }

    /// One line for each picture a file names but Lumeton does not get.
    pub(super) fn not_drawn(&self) -> String {
        let missing = self.names.iter().filter_map(|((origin, image), name)| {
            // Without a picture a source names a gobo by its text.
            let is_file = [".svg", ".png"]
                .iter()
                .any(|ending| image.ends_with(ending))
                || image.starts_with("gobos/");
            let reason = name.as_ref().err().filter(|_| is_file)?;
            Some(format!("  {origin} {image}: {reason}\n"))
        });
        format!("Pictures not drawn\n{}", missing.collect::<String>())
    }
}

const NOT_THERE: &str = "it was not found";

/// Refuses a name that leads to another folder, because it comes from a file.
fn bare(name: &str) -> Result<&str, String> {
    if name.contains(['\\', '\0', ':']) || name.starts_with('/') || name.contains("..") {
        return Err("its name leads out of the pictures".to_owned());
    }
    Ok(name)
}

/// A PNG that shows the disc itself: bright or clear places let light through, and around the disc
/// it is dark.
fn png_of_disc(png: &[u8]) -> Result<Vec<u8>, String> {
    let square = GoboImage::square_of_png(png, 255).map_err(|error| error.to_string())?;
    file_of(square)
}

/// [`png_of_disc`] for an SVG.
fn svg_of_disc(svg: &[u8]) -> Result<Vec<u8>, String> {
    let tree = Tree::from_data(svg, &Options::default(), &Resolvers::default())
        .map_err(|error| error.to_string())?;
    let (width, height) = (tree.size().width(), tree.size().height());
    let side = GoboImage::SIDE as f32;
    let scale = side / width.max(height);
    let place = Transform::from_scale(scale, scale)
        .post_translate((side - width * scale) / 2.0, (side - height * scale) / 2.0);
    let mut drawn = Pixmap::new(GoboImage::SIDE, GoboImage::SIDE).ok_or("it could not be drawn")?;
    drawn.fill(Color::WHITE);
    resvg::render(&tree, place, &mut drawn.as_mut());
    file_of(GrayImage::from_fn(
        GoboImage::SIDE,
        GoboImage::SIDE,
        |x, y| {
            let pixel = drawn.pixel(x, y);
            pixel.map_or(Luma([0]), |pixel| {
                Rgb([pixel.red(), pixel.green(), pixel.blue()]).to_luma()
            })
        },
    ))
}

/// Darkens the corners around the disc.
fn file_of(mut square: GrayImage) -> Result<Vec<u8>, String> {
    let radius = GoboImage::SIDE as f32 / 2.0;
    for (x, y, light) in square.enumerate_pixels_mut() {
        let from_center = (x as f32 + 0.5 - radius).hypot(y as f32 + 0.5 - radius);
        if from_center > radius - 1.0 {
            light.0 = [0];
        }
    }
    let image = GoboImage::of_square(&square).map_err(|error| error.to_string())?;
    let png = STANDARD.decode(image.png_base64());
    png.map_err(|error| error.to_string())
}

mod tests {
    use super::*;
    use image::{ImageFormat, Rgba, RgbaImage};
    use std::io::Cursor;

    #[test]
    fn the_picture_of_a_disc_lets_light_through_where_it_is_clear_but_not_around_it() {
        // A black disc with a hole on the left and a white spot on the right.
        let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 8 8">
            <path fill-rule="evenodd" d="M4 0A4 4 0 0 1 4 8A4 4 0 0 1 4 0ZM1 3V5H3V3Z"/>
            <rect x="5" y="3" width="2" height="2" fill="#fff"/></svg>"##;
        let of_disc = RgbaImage::from_fn(8, 8, |x, y| {
            let light = if (3..5).contains(&y) { x } else { 0 };
            match light {
                1 | 2 => Rgba([0, 0, 0, 0]),
                5 | 6 => Rgba([255; 4]),
                _ if [0, 7].contains(&x) && [0, 7].contains(&y) => Rgba([255; 4]),
                _ => Rgba([0, 0, 0, 255]),
            }
        });
        let mut png = Cursor::new(Vec::new());
        of_disc.write_to(&mut png, ImageFormat::Png).expect("a PNG");
        for file in [svg_of_disc(svg), png_of_disc(png.get_ref())] {
            let gobo = image::load_from_memory(&file.expect("a gobo"));
            let gobo = gobo.expect("a PNG").into_luma8();
            let light = |x, y| gobo.get_pixel(x, y).0[0];
            assert_eq!([light(16, 32), light(48, 32)], [255, 255]);
            assert_eq!([light(32, 32), light(0, 0), light(63, 63)], [0, 0, 0]);
        }
    }
}
