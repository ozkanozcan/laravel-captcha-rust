use ::laravel::validation::{Field, RuleError, ValidationRule};

use crate::client::{CaptchaClient, Check};
use crate::error::Error;
use crate::integration::ip;

/// The validation rule: the field's value is the captcha token.
///
/// Use it in `#[validate(...)]` like any custom rule. It also runs on a missing or blank token, so
/// `required` is optional:
///
/// ```ignore
/// #[laravel::input]
/// #[validate(anyone)]
/// pub struct Login {
///     #[validate(required, email)]
///     email: String,
///     #[serde(rename = "g-recaptcha-response")]
///     #[validate(Captcha::new())]
///     captcha: String,
/// }
/// ```
///
/// Replace the message like any rule's with `Captcha::new().message("...")`. A failed check is a field error. A broken setup (wrong secret, provider down, timeout) is a
/// `500` or `503` that reaches the error handler instead of blaming the visitor.
#[derive(Debug, Clone, Default)]
pub struct Captcha {
    action: Option<String>,
    min_score: Option<f32>,
    hostname: Option<String>,
    hostnames: Vec<String>,
}

impl Captcha {
    /// The rule with the configured expectations.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The rule, requiring this reCAPTCHA v3 or Turnstile action.
    #[must_use]
    pub fn action(action: impl Into<String>) -> Self {
        Self::new().with_action(action)
    }

    /// Require this action.
    #[must_use]
    pub fn with_action(mut self, action: impl Into<String>) -> Self {
        self.action = Some(action.into());
        self
    }

    /// Require this minimum reCAPTCHA v3 score for this field.
    #[must_use]
    pub fn min_score(mut self, score: f32) -> Self {
        self.min_score = Some(score);
        self
    }

    /// Require this hostname for this field.
    #[must_use]
    pub fn hostname(mut self, hostname: impl Into<String>) -> Self {
        self.hostname = Some(hostname.into());
        self
    }

    /// Allow these hostnames for this field, instead of the configured ones.
    #[must_use]
    pub fn hostnames<I, S>(mut self, hostnames: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.hostnames = hostnames.into_iter().map(Into::into).collect();
        self
    }
}

impl ValidationRule for Captcha {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let token = field.value.and_then(|value| value.as_str()).unwrap_or_default();
        let client = ::laravel::resolve::<CaptchaClient>().await?;

        let mut check = Check::new(token);
        let remote_ip = ip::recall();

        if let Some(remote_ip) = remote_ip {
            check = check.remote_ip(remote_ip);
        }
        if let Some(action) = &self.action {
            check = check.action(action);
        }
        if let Some(score) = self.min_score {
            check = check.min_score(score);
        }
        if let Some(hostname) = &self.hostname {
            check = check.hostname(hostname);
        }
        if !self.hostnames.is_empty() {
            check = check.hostnames(self.hostnames.iter().map(String::as_str));
        }

        match client.check(check).await {
            Ok(_) => Ok(()),
            Err(error) if error.is_verification_failure() => {
                Err(field.reject("The captcha verification failed. Please try again."))
            }
            Err(error) => Err(RuleError::Failed(infrastructure(error))),
        }
    }

    fn implicit(&self) -> bool {
        true
    }
}

/// Map a non-visitor failure to a framework error: `503` when the provider is unreachable, `500`
/// when the site is misconfigured.
pub(super) fn infrastructure(error: Error) -> ::laravel::Error {
    let status = match error {
        Error::Timeout | Error::Http(_) | Error::InvalidResponse(_) | Error::Rejected { .. } => 503_u16,
        _ => 500,
    };

    ::laravel::Error::new(status, error)
}
