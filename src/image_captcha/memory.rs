use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use super::answer::{Answer, random_string};
use super::error::Result;
use super::options::ImageFormat;
use super::{Generated, ImageCaptcha};

/// An image issued by a [`MemoryStore`], what an API response carries.
#[derive(Debug, Clone)]
pub struct Issued {
    /// The key the client sends back with its answer.
    pub key: String,
    /// Whether the case of the answer matters.
    pub sensitive: bool,
    /// The encoded image.
    pub image: Vec<u8>,
    /// The encoding of [`image`](Self::image).
    pub format: ImageFormat,
    /// Seconds the key stays valid.
    pub expires_in: u32,
}

impl Issued {
    /// The image as a `data:` URI, the `img` field of `mews/captcha`'s API response.
    #[must_use]
    pub fn data_uri(&self) -> String {
        super::data_uri(self.format, &self.image)
    }
}

/// In-process storage for issued captchas, for applications without the Laravel integration.
///
/// It plays the role of `mews/captcha`'s API mode: [`issue`](Self::issue) returns a key and an image,
/// [`check`](Self::check) takes the key and the visitor's answer. A key works once, whether the answer is right or
/// not, and expires with the preset's `expire`. Expired entries are dropped as new ones arrive. For several
/// processes use a shared store (the Laravel integration uses the framework's cache).
///
/// ```
/// use laravel_captcha::image::{ImageCaptcha, MemoryStore};
///
/// # fn main() -> Result<(), laravel_captcha::image::ImageError> {
/// let captcha = ImageCaptcha::new();
/// let store = MemoryStore::new();
/// let issued = store.issue(&captcha, "default")?;
///
/// assert!(!store.check(&issued.key, "wrong answer"));
/// # Ok(())
/// # }
/// ```
#[derive(Debug, Default)]
pub struct MemoryStore {
    entries: Mutex<HashMap<String, (Answer, Instant)>>,
}

impl MemoryStore {
    /// An empty store.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Generate an image for the preset and remember its answer under a new key.
    ///
    /// # Errors
    ///
    /// Any [`ImageError`](super::ImageError) from rendering.
    pub fn issue(&self, captcha: &ImageCaptcha, preset: &str) -> Result<Issued> {
        self.store(captcha.generate(preset)?)
    }

    /// Remember the answer of an already generated image under a new key.
    ///
    /// # Errors
    ///
    /// Never fails today. The `Result` keeps room for stores that can.
    pub fn store(&self, generated: Generated) -> Result<Issued> {
        let key = random_string(&mut rand::rng(), 40);
        let expires = Instant::now() + Duration::from_secs(u64::from(generated.expires_in()));
        let mut entries = self.entries.lock().unwrap_or_else(PoisonError::into_inner);

        entries.retain(|_, (_, expires)| *expires > Instant::now());
        entries.insert(key.clone(), (generated.answer().clone(), expires));

        Ok(Issued {
            key,
            sensitive: generated.answer().sensitive(),
            expires_in: generated.expires_in(),
            format: generated.format(),
            image: generated.into_image(),
        })
    }

    /// Whether `answer` is right for `key`. The key is consumed either way.
    #[must_use]
    pub fn check(&self, key: &str, answer: &str) -> bool {
        let entry = self.entries.lock().unwrap_or_else(PoisonError::into_inner).remove(key);

        match entry {
            Some((stored, expires)) => expires > Instant::now() && stored.verify(answer),
            None => false,
        }
    }

    /// Number of issued captchas still waiting for an answer, expired ones included until the next `issue`.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.lock().unwrap_or_else(PoisonError::into_inner).len()
    }

    /// Whether no captcha is waiting for an answer.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}
