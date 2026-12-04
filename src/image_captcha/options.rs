use std::collections::BTreeMap;

use super::color::Color;

/// The encoding of the generated image.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ImageFormat {
    /// JPEG, what `mews/captcha` sends (quality from [`Options::quality`]).
    #[default]
    Jpeg,
    /// PNG.
    Png,
}

impl ImageFormat {
    /// The MIME type.
    #[must_use]
    pub const fn mime(self) -> &'static str {
        match self {
            Self::Jpeg => "image/jpeg",
            Self::Png => "image/png",
        }
    }

    /// The file extension.
    #[must_use]
    pub const fn extension(self) -> &'static str {
        match self {
            Self::Jpeg => "jpg",
            Self::Png => "png",
        }
    }
}

/// One captcha preset: the same settings as a `config/captcha.php` entry of `mews/captcha`.
///
/// `Options::default()` holds the defaults of `mews/captcha`'s class. The builtin presets
/// ([`default`](Options::preset_default), [`flat`](Options::preset_flat), [`mini`](Options::preset_mini),
/// [`inverse`](Options::preset_inverse), [`math`](Options::preset_math)) change some of them.
#[derive(Debug, Clone, PartialEq)]
pub struct Options {
    /// Characters the text is drawn from. Ignored in math mode.
    pub characters: Vec<char>,
    /// Number of characters.
    pub length: usize,
    /// Image width in pixels.
    pub width: u32,
    /// Image height in pixels.
    pub height: u32,
    /// Maximum rotation of a character in degrees, in both directions.
    pub angle: i32,
    /// Number of random lines drawn over the text (one more than this is drawn, like `mews/captcha`).
    pub lines: u32,
    /// Thickness of the lines in pixels.
    pub line_width: u32,
    /// Colour of the lines.
    pub line_color: Color,
    /// Text colours to choose from. Empty means a random colour per character.
    pub font_colors: Vec<Color>,
    /// Background colour.
    pub background_color: Color,
    /// Draw a textured background over the colour (a custom background image when backgrounds are loaded).
    pub background_image: bool,
    /// Contrast, from -100 to 100.
    pub contrast: i32,
    /// JPEG quality from 1 to 100.
    pub quality: u8,
    /// Sharpen amount, 0 for none.
    pub sharpen: i32,
    /// Blur amount, 0 for none.
    pub blur: i32,
    /// Invert the colours.
    pub invert: bool,
    /// Compare the answer case sensitively and keep the case of the characters.
    pub sensitive: bool,
    /// Draw a sum such as `12 + 3 = ` and expect its result.
    pub math: bool,
    /// Left padding of the text.
    pub text_left_padding: u32,
    /// Top of the text, 0 centers it.
    pub margin_top: u32,
    /// Seconds an issued captcha stays valid.
    pub expire: u32,
    /// Image encoding.
    pub format: ImageFormat,
    /// Always use this answer instead of a random one. For tests only: a fixed answer defeats the captcha.
    pub fixed_answer: Option<String>,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            characters: default_characters(),
            length: 5,
            width: 120,
            height: 36,
            angle: 15,
            lines: 3,
            line_width: 2,
            line_color: Color::rgb(0xff, 0x00, 0xff),
            font_colors: Vec::new(),
            background_color: Color::WHITE,
            background_image: true,
            contrast: 0,
            quality: 90,
            sharpen: 0,
            blur: 0,
            invert: false,
            sensitive: false,
            math: false,
            text_left_padding: 4,
            margin_top: 0,
            expire: 60,
            format: ImageFormat::Jpeg,
            fixed_answer: None,
        }
    }
}

/// The character set of `mews/captcha`'s config: letters of both cases and digits.
#[must_use]
pub fn default_characters() -> Vec<char> {
    ('A'..='Z').chain('a'..='z').chain('0'..='9').collect()
}

impl Options {
    /// The `default` preset: 6 characters, 345x65.
    #[must_use]
    pub fn preset_default() -> Self {
        Self {
            length: 6,
            width: 345,
            height: 65,
            quality: 90,
            math: false,
            expire: 60,
            ..Self::default()
        }
    }

    /// The `flat` preset: coloured characters, 6 lines, a cyan background.
    #[must_use]
    pub fn preset_flat() -> Self {
        let colors = [
            "#2c3e50", "#c0392b", "#16a085", "#c0392b", "#8e44ad", "#303f9f", "#f57c00", "#795548",
        ];

        Self {
            length: 6,
            font_colors: colors.iter().filter_map(|color| Color::parse(color).ok()).collect(),
            width: 345,
            height: 65,
            math: false,
            quality: 100,
            lines: 6,
            background_image: true,
            background_color: Color::rgb(0x28, 0xfa, 0xef),
            contrast: 0,
            ..Self::default()
        }
    }

    /// The `mini` preset: 3 characters, 60x32.
    #[must_use]
    pub fn preset_mini() -> Self {
        Self {
            length: 3,
            width: 60,
            height: 32,
            ..Self::default()
        }
    }

    /// The `inverse` preset: case sensitive, sharpened and blurred.
    #[must_use]
    pub fn preset_inverse() -> Self {
        Self {
            length: 5,
            width: 120,
            height: 36,
            quality: 90,
            sensitive: true,
            angle: 12,
            sharpen: 10,
            blur: 2,
            invert: false,
            contrast: -5,
            ..Self::default()
        }
    }

    /// The `math` preset: a sum such as `12 + 3 = `.
    #[must_use]
    pub fn preset_math() -> Self {
        Self {
            length: 9,
            width: 120,
            height: 36,
            quality: 90,
            math: true,
            ..Self::default()
        }
    }

    /// Number of characters.
    #[must_use]
    pub fn length(mut self, length: usize) -> Self {
        self.length = length;
        self
    }

    /// Image size in pixels.
    #[must_use]
    pub fn size(mut self, width: u32, height: u32) -> Self {
        self.width = width;
        self.height = height;
        self
    }

    /// The characters the text is drawn from.
    #[must_use]
    pub fn characters(mut self, characters: &str) -> Self {
        self.characters = characters.chars().collect();
        self
    }

    /// Compare case sensitively.
    #[must_use]
    pub fn sensitive(mut self, sensitive: bool) -> Self {
        self.sensitive = sensitive;
        self
    }

    /// Use a sum instead of random characters.
    #[must_use]
    pub fn math(mut self, math: bool) -> Self {
        self.math = math;
        self
    }

    /// Seconds an issued captcha stays valid.
    #[must_use]
    pub fn expire(mut self, seconds: u32) -> Self {
        self.expire = seconds;
        self
    }

    /// Number of random lines.
    #[must_use]
    pub fn lines(mut self, lines: u32) -> Self {
        self.lines = lines;
        self
    }

    /// Image encoding.
    #[must_use]
    pub fn format(mut self, format: ImageFormat) -> Self {
        self.format = format;
        self
    }

    /// Always answer `answer`. For tests only: it defeats the captcha.
    #[must_use]
    pub fn fixed_answer(mut self, answer: impl Into<String>) -> Self {
        self.fixed_answer = Some(answer.into());
        self
    }
}

/// The named presets, `default`, `flat`, `mini`, `inverse` and `math` of `mews/captcha` unless replaced.
#[derive(Debug, Clone, PartialEq)]
pub struct Presets(BTreeMap<String, Options>);

impl Default for Presets {
    fn default() -> Self {
        let mut presets = BTreeMap::new();

        presets.insert("default".to_owned(), Options::preset_default());
        presets.insert("flat".to_owned(), Options::preset_flat());
        presets.insert("mini".to_owned(), Options::preset_mini());
        presets.insert("inverse".to_owned(), Options::preset_inverse());
        presets.insert("math".to_owned(), Options::preset_math());

        Self(presets)
    }
}

impl Presets {
    /// Add or replace a preset.
    pub fn insert(&mut self, name: impl Into<String>, options: Options) -> &mut Self {
        self.0.insert(name.into(), options);
        self
    }

    /// The preset with this name.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&Options> {
        self.0.get(name)
    }

    /// Mutable access to a preset.
    pub fn get_mut(&mut self, name: &str) -> Option<&mut Options> {
        self.0.get_mut(name)
    }

    /// The preset names in order.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.0.keys().map(String::as_str)
    }

    /// Apply a change to every preset, such as a longer expiry.
    pub fn for_each(&mut self, mut change: impl FnMut(&mut Options)) -> &mut Self {
        self.0.values_mut().for_each(&mut change);
        self
    }
}
