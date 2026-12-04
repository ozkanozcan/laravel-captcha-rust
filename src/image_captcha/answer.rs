use std::fmt;

use rand::Rng;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;

const KEY_CHARS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";

/// The stored form of a captcha answer: a salted SHA-256 digest, never the answer itself.
///
/// It is what the session or cache holds between issuing an image and checking the visitor's answer.
/// The comparison runs in constant time.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Answer {
    salt: String,
    hash: String,
    sensitive: bool,
}

impl Answer {
    /// Hash `answer`. A case insensitive answer is lowercased first.
    #[must_use]
    pub fn new(answer: &str, sensitive: bool) -> Self {
        let salt = random_string(&mut rand::rng(), 16);
        let hash = digest(&salt, &normalize(answer, sensitive));

        Self { salt, hash, sensitive }
    }

    /// Whether the visitor's input matches. Surrounding spaces are ignored, and so is the case unless the
    /// answer is [`sensitive`](Self::sensitive).
    #[must_use]
    pub fn verify(&self, input: &str) -> bool {
        let candidate = digest(&self.salt, &normalize(input, self.sensitive));

        candidate.as_bytes().ct_eq(self.hash.as_bytes()).into()
    }

    /// Whether the case of the answer matters.
    #[must_use]
    pub const fn sensitive(&self) -> bool {
        self.sensitive
    }
}

impl fmt::Debug for Answer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Answer")
            .field("sensitive", &self.sensitive)
            .finish_non_exhaustive()
    }
}

fn normalize(text: &str, sensitive: bool) -> String {
    let text = text.trim();

    if sensitive {
        text.to_owned()
    } else {
        text.to_lowercase()
    }
}

fn digest(salt: &str, text: &str) -> String {
    let mut hasher = Sha256::new();

    hasher.update(salt.as_bytes());
    hasher.update([0]);
    hasher.update(text.as_bytes());

    hasher.finalize().iter().map(|byte| format!("{byte:02x}")).collect()
}

/// A random alphanumeric string, for keys and salts.
pub(crate) fn random_string(rng: &mut impl Rng, length: usize) -> String {
    (0..length)
        .map(|_| char::from(KEY_CHARS[rng.random_range(0..KEY_CHARS.len())]))
        .collect()
}
