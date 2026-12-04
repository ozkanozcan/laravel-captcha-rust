//! Where the expected answer waits for the visitor: the session for the page flow, the cache for the API flow.

use ::laravel::cache;
use ::laravel::session::Session;
use ::laravel::time::ToSpan;
use serde::{Deserialize, Serialize};

use crate::image_captcha::{Answer, Generated, ImageError, random_string};

const SESSION_KEY: &str = "captcha";
const CACHE_PREFIX: &str = "captcha_api_";

/// An answer and the second it stops being valid.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Stored {
    answer: Answer,
    expires_at: i64,
}

impl Stored {
    fn new(generated: &Generated) -> Self {
        Self {
            answer: generated.answer().clone(),
            expires_at: ::laravel::now().timestamp().as_second() + i64::from(generated.expires_in()),
        }
    }

    fn accepts(&self, input: &str) -> bool {
        self.expires_at >= ::laravel::now().timestamp().as_second() && self.answer.verify(input)
    }
}

/// Remember the answer in the visitor's session, replacing an earlier one.
pub(super) fn put_session(session: &Session, generated: &Generated) {
    session.put(SESSION_KEY, Stored::new(generated));
}

/// Check the visitor's answer against the session. The answer is consumed, so every image can be tried once.
pub(super) fn check_session(session: &Session, input: &str) -> bool {
    session
        .pull::<Stored>(SESSION_KEY)
        .is_some_and(|stored| stored.accepts(input))
}

/// Remember the answer in the cache and return the key the client sends back.
pub(super) async fn put_api(generated: &Generated) -> Result<String, ImageError> {
    let key = random_string(&mut rand::rng(), 40);

    cache::put(
        &format!("{CACHE_PREFIX}{key}"),
        Stored::new(generated),
        i64::from(generated.expires_in()).seconds(),
    )
    .await
    .map_err(|error| ImageError::Store(error.to_string()))?;

    Ok(key)
}

/// Check an API answer. The key is consumed whether the answer is right or not.
pub(super) async fn check_api(key: &str, input: &str) -> Result<bool, ImageError> {
    if key.is_empty() || key.len() > 128 {
        return Ok(false);
    }

    let stored = cache::pull::<Stored>(&format!("{CACHE_PREFIX}{key}"))
        .await
        .map_err(|error| ImageError::Store(error.to_string()))?;

    Ok(stored.is_some_and(|stored| stored.accepts(input)))
}

tokio::task_local! {
    /// The request's session, for validation rules, which do not see the request.
    static SESSION: Session;
}

/// Run `future` with `session` as the one validation rules reach.
pub(super) async fn with_session<F: std::future::Future>(session: Session, future: F) -> F::Output {
    SESSION.scope(session, future).await
}

pub(super) fn recall_session() -> Option<Session> {
    SESSION.try_with(Session::clone).ok()
}
