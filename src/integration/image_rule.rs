use ::laravel::validation::{Field, RuleError, ValidationRule};

use crate::integration::image_config::ImageCaptchaConfig;
use crate::integration::image_routes::infrastructure;
use crate::integration::image_store;

const MESSAGE: &str = "The :attribute is incorrect.";

fn disabled() -> bool {
    ::laravel::config().section::<ImageCaptchaConfig>().disable
}

/// The validation rule for the page flow, `mews/captcha`'s `captcha` rule: the field holds the text the visitor read
/// from the image, checked against the answer in the session.
///
/// ```ignore
/// #[laravel::input]
/// pub struct Register {
///     #[validate(required, email)]
///     email: String,
///     #[validate(CaptchaImage::new())]
///     captcha: String,
/// }
/// ```
///
/// The route must be in the `web` group, where the session lives. The answer works once: a wrong attempt needs a
/// new image. With `CAPTCHA_IMAGE_DISABLE=true` the rule passes. Change the message with
/// `CaptchaImage::new().message("...")`.
#[derive(Debug, Clone, Copy, Default)]
pub struct CaptchaImage;

impl CaptchaImage {
    /// The rule.
    #[must_use]
    pub const fn new() -> Self {
        Self
    }
}

impl ValidationRule for CaptchaImage {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        if disabled() {
            return Ok(());
        }

        let value = field.value.and_then(|value| value.as_str()).unwrap_or_default();
        let Some(session) = image_store::recall_session() else {
            return Err(RuleError::Failed(::laravel::abort_with(
                500,
                "The captcha rule needs a session: use it on a route in the `web` group.",
            )));
        };

        if !value.is_empty() && image_store::check_session(&session, value) {
            Ok(())
        } else {
            Err(field.reject(MESSAGE))
        }
    }

    fn implicit(&self) -> bool {
        true
    }
}

/// The validation rule for the API flow, `mews/captcha`'s `captcha_api` rule: the answer is the field's value and the
/// key from the API route comes in another field.
///
/// ```ignore
/// #[laravel::input]
/// pub struct Register {
///     #[validate(CaptchaImageApi::key_field("captcha_key"))]
///     captcha: String,
///     captcha_key: String,
/// }
/// ```
///
/// It needs no session, so it works on `api` routes. The key works once.
#[derive(Debug, Clone)]
pub struct CaptchaImageApi {
    key_field: String,
}

impl CaptchaImageApi {
    /// The rule, reading the key from the sibling field `key_field`.
    #[must_use]
    pub fn key_field(key_field: impl Into<String>) -> Self {
        Self {
            key_field: key_field.into(),
        }
    }
}

impl ValidationRule for CaptchaImageApi {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        if disabled() {
            return Ok(());
        }

        let value = field.value.and_then(|value| value.as_str()).unwrap_or_default();
        let key = field
            .get(&self.key_field)
            .and_then(|value| value.as_str())
            .unwrap_or_default();

        if value.is_empty() || key.is_empty() {
            return Err(field.reject(MESSAGE));
        }

        match image_store::check_api(key, value).await {
            Ok(true) => Ok(()),
            Ok(false) => Err(field.reject(MESSAGE)),
            Err(error) => Err(RuleError::Failed(infrastructure(error))),
        }
    }

    fn implicit(&self) -> bool {
        true
    }
}
