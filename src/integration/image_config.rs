use std::fmt;

use ::laravel::config::Section;

use crate::image_captcha::{ImageCaptcha, ImageError, ImageFormat};

/// The image captcha settings, read from the environment (the top level of `config/captcha.php` of `mews/captcha`).
///
/// The presets themselves (`default`, `flat`, `mini`, `inverse`, `math`) live in code: see
/// [`ImageCaptcha::preset`] and the README for registering your own.
#[derive(Clone, Section)]
pub struct ImageCaptchaConfig {
    /// Turns the image captcha off: no routes are registered and the validation rules pass (`CAPTCHA_DISABLE`
    /// of `mews/captcha`).
    #[env("CAPTCHA_IMAGE_DISABLE", default = false)]
    pub disable: bool,
    /// URI prefix of the image routes: `/{route}/{preset?}` and `/{route}/api/{preset?}`.
    #[env("CAPTCHA_IMAGE_ROUTE", default = "captcha")]
    pub route: String,
    /// Characters the text is drawn from, for every preset. Empty keeps each preset's own.
    #[env("CAPTCHA_IMAGE_CHARACTERS")]
    pub characters: Option<String>,
    /// A directory of `.ttf` or `.otf` fonts used instead of the builtin ones (`fontsDirectory`).
    #[env("CAPTCHA_IMAGE_FONTS_DIRECTORY")]
    pub fonts_directory: Option<String>,
    /// A directory of `.png` or `.jpg` pictures drawn behind the text instead of the generated background
    /// (`bgsDirectory`).
    #[env("CAPTCHA_IMAGE_BACKGROUNDS_DIRECTORY")]
    pub backgrounds_directory: Option<String>,
    /// `jpeg` (the default, like `mews/captcha`) or `png`.
    #[env("CAPTCHA_IMAGE_FORMAT", default = "jpeg")]
    pub format: String,
    /// Seconds a captcha stays valid, for every preset. Unset keeps each preset's own (60).
    #[env("CAPTCHA_IMAGE_EXPIRE")]
    pub expire: Option<u32>,
}

impl fmt::Debug for ImageCaptchaConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ImageCaptchaConfig")
            .field("disable", &self.disable)
            .field("route", &self.route)
            .field("format", &self.format)
            .finish_non_exhaustive()
    }
}

impl ImageCaptchaConfig {
    /// The route prefix without surrounding slashes.
    #[must_use]
    pub fn prefix(&self) -> &str {
        self.route.trim_matches('/')
    }

    /// Build the generator these settings describe: builtin presets with the configured characters, expiry, format,
    /// fonts and backgrounds.
    ///
    /// # Errors
    ///
    /// [`ImageError`] when a configured directory cannot be read or the format is unknown.
    pub fn build(&self) -> Result<ImageCaptcha, ImageError> {
        let format = match self.format.trim().to_ascii_lowercase().as_str() {
            "" | "jpeg" | "jpg" => ImageFormat::Jpeg,
            "png" => ImageFormat::Png,
            other => {
                return Err(ImageError::Encode(format!(
                    "CAPTCHA_IMAGE_FORMAT `{other}` is not `jpeg` or `png`"
                )));
            }
        };
        let mut captcha = ImageCaptcha::new();

        captcha.presets_mut().for_each(|options| {
            options.format = format;

            if let Some(expire) = self.expire {
                options.expire = expire;
            }
        });

        if let Some(characters) = non_empty(self.characters.as_deref()) {
            captcha = captcha.with_characters(characters);
        }
        if let Some(directory) = non_empty(self.fonts_directory.as_deref()) {
            captcha = captcha.with_fonts_dir(directory)?;
        }
        if let Some(directory) = non_empty(self.backgrounds_directory.as_deref()) {
            captcha = captcha.with_backgrounds_dir(directory)?;
        }

        Ok(captcha)
    }
}

fn non_empty(value: Option<&str>) -> Option<&str> {
    value.map(str::trim).filter(|value| !value.is_empty())
}
