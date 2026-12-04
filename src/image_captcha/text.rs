use rand::Rng;

use super::error::{ImageError, Result};
use super::options::Options;

/// The text to draw and the answer to expect.
pub(crate) struct Text {
    pub shown: String,
    pub answer: String,
}

pub(crate) fn generate(options: &Options, rng: &mut impl Rng) -> Result<Text> {
    if options.math {
        let x: u32 = rng.random_range(10..=30);
        let y: u32 = rng.random_range(1..=9);

        return Ok(Text {
            shown: format!("{x} + {y} = "),
            answer: (x + y).to_string(),
        });
    }

    if let Some(fixed) = &options.fixed_answer {
        return Ok(Text {
            shown: fixed.clone(),
            answer: fixed.clone(),
        });
    }

    if options.characters.is_empty() || options.length == 0 {
        return Err(ImageError::NoCharacters);
    }

    let text: String = (0..options.length)
        .map(|_| {
            let character = options.characters[rng.random_range(0..options.characters.len())];

            if options.sensitive {
                character
            } else {
                character.to_lowercase().next().unwrap_or(character)
            }
        })
        .collect();

    Ok(Text {
        shown: text.clone(),
        answer: text,
    })
}
