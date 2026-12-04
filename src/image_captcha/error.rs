//! Errors of the image captcha.

/// Result type of the image captcha.
pub type Result<T, E = ImageError> = std::result::Result<T, E>;

/// A failure while building options, rendering an image or storing an answer.
///
/// Nothing in these errors carries a captcha answer.
#[derive(Debug, thiserror::Error)]
pub enum ImageError {
    /// The preset name is not registered.
    #[error("the captcha preset `{0}` does not exist")]
    UnknownPreset(String),
    /// The character set is empty, so no text can be generated.
    #[error("the captcha character set is empty")]
    NoCharacters,
    /// No usable font is available.
    #[error("no usable captcha font: {0}")]
    Font(String),
    /// A colour is not `#rgb` or `#rrggbb`.
    #[error("`{0}` is not a colour, use `#rgb` or `#rrggbb`")]
    Color(String),
    /// The image size is zero or too large.
    #[error("the captcha image size {width}x{height} is not supported")]
    Size {
        /// Requested width.
        width: u32,
        /// Requested height.
        height: u32,
    },
    /// A background or font directory could not be read.
    #[error("cannot read `{path}`: {message}")]
    Directory {
        /// The directory or file.
        path: String,
        /// The reason.
        message: String,
    },
    /// A background image could not be decoded.
    #[error("cannot decode the background `{path}`: {message}")]
    Background {
        /// The file.
        path: String,
        /// The reason.
        message: String,
    },
    /// The image could not be encoded.
    #[error("cannot encode the captcha image: {0}")]
    Encode(String),
    /// A stored answer could not be read or written (session or cache).
    #[error("the captcha answer store failed: {0}")]
    Store(String),
}
