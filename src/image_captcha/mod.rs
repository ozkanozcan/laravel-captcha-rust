//! Image captchas in the style of [`mews/captcha`](https://github.com/mewebstudio/captcha): a random text (or a small
//! sum) drawn on a noisy picture that the visitor types back.
//!
//! This module does not depend on the framework. [`ImageCaptcha`] renders images from named [`Options`] presets
//! (`default`, `flat`, `mini`, `inverse` and `math` like the original), [`Answer`] keeps the expected answer as a salted
//! hash and [`MemoryStore`] plays the API mode for plain Rust programs. With the `laravel` feature the
//! [`integration`](crate::integration) module adds the routes, the session storage, the validation rules and the
//! view helpers.
//!
//! ```
//! use laravel_captcha::image::{ImageCaptcha, MemoryStore};
//!
//! # fn main() -> Result<(), laravel_captcha::image::ImageError> {
//! let captcha = ImageCaptcha::new();
//! let store = MemoryStore::new();
//!
//! // Send `issued.image` (or `issued.data_uri()`) and `issued.key` to the visitor...
//! let issued = store.issue(&captcha, "mini")?;
//! assert!(issued.image.starts_with(&[0xff, 0xd8]));
//!
//! // ...and check what comes back.
//! assert!(!store.check(&issued.key, "not the text"));
//! # Ok(())
//! # }
//! ```
//!
//! The answer is generated with the operating system's random number generator through `rand`, stored only as a
//! salted SHA-256 digest and compared in constant time. A captcha can be checked once.

mod answer;
mod color;
mod error;
mod html;
mod memory;
mod options;
mod render;
mod text;

use std::fmt;
use std::path::Path;

use ab_glyph::FontArc;
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use image::RgbImage;
use rand::Rng;

pub use answer::Answer;
pub use color::Color;
pub use error::{ImageError, Result};
pub use html::{img_tag, with_cache_buster};
pub use memory::{Issued, MemoryStore};
pub use options::{ImageFormat, Options, Presets, default_characters};

#[cfg(feature = "laravel")]
pub(crate) use answer::random_string;

const FONTS: [&[u8]; 2] = [
    include_bytes!("../../assets/fonts/ABeeZee-Regular.ttf"),
    include_bytes!("../../assets/fonts/Asap-Bold.ttf"),
];

/// The image captcha generator.
///
/// It holds the presets, the fonts (two OFL fonts are built in) and optional background pictures. It is cheap to share
/// behind an `Arc`, which is how the service provider registers it.
#[derive(Clone)]
pub struct ImageCaptcha {
    presets: Presets,
    fonts: Vec<FontArc>,
    backgrounds: Vec<RgbImage>,
}

impl Default for ImageCaptcha {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Debug for ImageCaptcha {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ImageCaptcha")
            .field("presets", &self.presets.names().collect::<Vec<_>>())
            .field("fonts", &self.fonts.len())
            .field("backgrounds", &self.backgrounds.len())
            .finish()
    }
}

impl ImageCaptcha {
    /// The five builtin presets, the builtin fonts and generated backgrounds.
    #[must_use]
    pub fn new() -> Self {
        Self {
            presets: Presets::default(),
            fonts: FONTS
                .iter()
                .filter_map(|bytes| FontArc::try_from_slice(bytes).ok())
                .collect(),
            backgrounds: Vec::new(),
        }
    }

    /// Replace all presets.
    #[must_use]
    pub fn with_presets(mut self, presets: Presets) -> Self {
        self.presets = presets;
        self
    }

    /// Add or replace one preset.
    #[must_use]
    pub fn preset(mut self, name: impl Into<String>, options: Options) -> Self {
        self.presets.insert(name, options);
        self
    }

    /// The presets.
    #[must_use]
    pub fn presets(&self) -> &Presets {
        &self.presets
    }

    /// Mutable access to the presets.
    pub fn presets_mut(&mut self) -> &mut Presets {
        &mut self.presets
    }

    /// Use these characters in every preset, like the global `characters` setting of `mews/captcha`.
    #[must_use]
    pub fn with_characters(mut self, characters: &str) -> Self {
        let characters: Vec<char> = characters.chars().collect();

        self.presets.for_each(|options| options.characters = characters.clone());
        self
    }

    /// Use the fonts (`.ttf` and `.otf` files) of a directory instead of the builtin ones.
    ///
    /// # Errors
    ///
    /// [`ImageError::Directory`] when the directory cannot be read, [`ImageError::Font`] when it holds no usable font.
    pub fn with_fonts_dir(mut self, directory: impl AsRef<Path>) -> Result<Self> {
        let mut fonts = Vec::new();

        for path in files(directory.as_ref(), &["ttf", "otf"])? {
            let bytes = std::fs::read(&path).map_err(|error| directory_error(&path, &error))?;

            if let Ok(font) = FontArc::try_from_vec(bytes) {
                fonts.push(font);
            }
        }

        if fonts.is_empty() {
            return Err(ImageError::Font(format!(
                "`{}` holds no usable .ttf or .otf font",
                directory.as_ref().display()
            )));
        }

        self.fonts = fonts;

        Ok(self)
    }

    /// Use one more font, given as the bytes of a `.ttf` or `.otf` file.
    ///
    /// # Errors
    ///
    /// [`ImageError::Font`] when the bytes are not a font.
    pub fn with_font(mut self, bytes: Vec<u8>) -> Result<Self> {
        let font = FontArc::try_from_vec(bytes).map_err(|error| ImageError::Font(error.to_string()))?;

        self.fonts.push(font);

        Ok(self)
    }

    /// Draw on the pictures (`.png`, `.jpg`, `.jpeg`) of a directory instead of the generated background, like the
    /// `bgsDirectory` of `mews/captcha`. They are scaled to the image size.
    ///
    /// # Errors
    ///
    /// [`ImageError::Directory`] when the directory cannot be read, [`ImageError::Background`] for a file that does not
    /// decode.
    pub fn with_backgrounds_dir(mut self, directory: impl AsRef<Path>) -> Result<Self> {
        let mut backgrounds = Vec::new();

        for path in files(directory.as_ref(), &["png", "jpg", "jpeg"])? {
            let picture = image::open(&path).map_err(|error| ImageError::Background {
                path: path.display().to_string(),
                message: error.to_string(),
            })?;

            backgrounds.push(picture.to_rgb8());
        }

        self.backgrounds = backgrounds;

        Ok(self)
    }

    /// Generate an image with the options of a preset.
    ///
    /// # Errors
    ///
    /// [`ImageError::UnknownPreset`] and any rendering error.
    pub fn generate(&self, preset: &str) -> Result<Generated> {
        self.generate_with(&mut rand::rng(), preset)
    }

    /// Like [`generate`](Self::generate) with your own random number generator. A seeded generator makes the output
    /// reproducible, which is useful in tests. Do not seed it in production.
    ///
    /// # Errors
    ///
    /// [`ImageError::UnknownPreset`] and any rendering error.
    pub fn generate_with(&self, rng: &mut impl Rng, preset: &str) -> Result<Generated> {
        let options = self
            .presets
            .get(preset)
            .ok_or_else(|| ImageError::UnknownPreset(preset.to_owned()))?;

        self.generate_options(rng, options)
    }

    /// Generate an image with options that are not a registered preset.
    ///
    /// # Errors
    ///
    /// Any rendering error.
    pub fn generate_options(&self, rng: &mut impl Rng, options: &Options) -> Result<Generated> {
        let text = text::generate(options, rng)?;
        let picture = render::render(options, &text.shown, &self.fonts, &self.backgrounds, rng)?;
        let image = render::encode(&picture, options.format, options.quality)?;

        Ok(Generated {
            image,
            format: options.format,
            answer: Answer::new(&text.answer, options.sensitive),
            solution: text.answer,
            expires_in: options.expire,
        })
    }
}

/// A rendered captcha: the image and the hashed answer to store.
///
/// The plain answer is available through [`solution`](Self::solution) for tests. It is never part of `Debug` output.
#[derive(Clone)]
pub struct Generated {
    image: Vec<u8>,
    format: ImageFormat,
    answer: Answer,
    solution: String,
    expires_in: u32,
}

impl Generated {
    /// The encoded image.
    #[must_use]
    pub fn image(&self) -> &[u8] {
        &self.image
    }

    /// The encoded image, by value.
    #[must_use]
    pub fn into_image(self) -> Vec<u8> {
        self.image
    }

    /// The encoding of the image.
    #[must_use]
    pub const fn format(&self) -> ImageFormat {
        self.format
    }

    /// The MIME type of the image.
    #[must_use]
    pub const fn mime(&self) -> &'static str {
        self.format.mime()
    }

    /// The hashed answer to store.
    #[must_use]
    pub fn answer(&self) -> &Answer {
        &self.answer
    }

    /// Seconds the captcha stays valid.
    #[must_use]
    pub const fn expires_in(&self) -> u32 {
        self.expires_in
    }

    /// The image as a `data:` URI.
    #[must_use]
    pub fn data_uri(&self) -> String {
        data_uri(self.format, &self.image)
    }

    /// The plain answer. Keep it server side: showing it defeats the captcha. It exists so tests can solve what they
    /// generated.
    #[must_use]
    pub fn solution(&self) -> &str {
        &self.solution
    }
}

impl fmt::Debug for Generated {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Generated")
            .field("format", &self.format)
            .field("bytes", &self.image.len())
            .field("expires_in", &self.expires_in)
            .finish_non_exhaustive()
    }
}

pub(crate) fn data_uri(format: ImageFormat, image: &[u8]) -> String {
    format!("data:{};base64,{}", format.mime(), STANDARD.encode(image))
}

fn files(directory: &Path, extensions: &[&str]) -> Result<Vec<std::path::PathBuf>> {
    let entries = std::fs::read_dir(directory).map_err(|error| directory_error(directory, &error))?;
    let mut paths: Vec<_> = entries
        .filter_map(std::result::Result::ok)
        .map(|entry| entry.path())
        .filter(|path| {
            path.is_file()
                && path
                    .extension()
                    .and_then(|extension| extension.to_str())
                    .is_some_and(|extension| extensions.iter().any(|wanted| extension.eq_ignore_ascii_case(wanted)))
        })
        .collect();

    paths.sort();

    Ok(paths)
}

fn directory_error(path: &Path, error: &std::io::Error) -> ImageError {
    ImageError::Directory {
        path: path.display().to_string(),
        message: error.to_string(),
    }
}
