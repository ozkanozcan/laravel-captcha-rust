use std::fmt;
use std::str::FromStr;

use super::error::ImageError;

/// An RGB colour, written as `#rrggbb`, `rrggbb`, `#rgb` or `rgb`.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Color(pub [u8; 3]);

impl Color {
    /// White.
    pub const WHITE: Self = Self([255, 255, 255]);

    /// Build a colour from its channels.
    #[must_use]
    pub const fn rgb(red: u8, green: u8, blue: u8) -> Self {
        Self([red, green, blue])
    }

    /// Parse `#rrggbb`, `rrggbb`, `#rgb` or `rgb`.
    ///
    /// # Errors
    ///
    /// [`ImageError::Color`] when the text is not a hex colour.
    pub fn parse(text: &str) -> Result<Self, ImageError> {
        let bad = || ImageError::Color(text.to_owned());
        let hex = text.trim().trim_start_matches('#');

        if !hex.is_ascii() {
            return Err(bad());
        }

        let channel = |digits: &str| u8::from_str_radix(digits, 16).map_err(|_| bad());

        match hex.len() {
            6 => Ok(Self([channel(&hex[0..2])?, channel(&hex[2..4])?, channel(&hex[4..6])?])),
            3 => {
                let double = |index: usize| channel(&hex[index..=index]).map(|value| value * 17);

                Ok(Self([double(0)?, double(1)?, double(2)?]))
            }
            _ => Err(bad()),
        }
    }

    /// The colour as `#rrggbb`.
    #[must_use]
    pub fn to_hex(self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.0[0], self.0[1], self.0[2])
    }
}

impl FromStr for Color {
    type Err = ImageError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Self::parse(text)
    }
}

impl fmt::Debug for Color {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_hex())
    }
}
