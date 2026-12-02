use ::laravel::http::{Middleware, Next, Request, Response};

use crate::client::{CaptchaClient, Check};
use crate::integration::rule::infrastructure;

/// Token fields the middleware looks at, in the form or JSON body.
#[::laravel::input]
#[validate(anyone)]
struct TokenInput {
    #[serde(rename = "g-recaptcha-response")]
    recaptcha: Option<String>,
    #[serde(rename = "cf-turnstile-response")]
    turnstile: Option<String>,
    #[serde(rename = "h-captcha-response")]
    hcaptcha: Option<String>,
    #[serde(rename = "captcha_token")]
    generic: Option<String>,
}

/// Middleware that rejects a request without a valid captcha token before it reaches the handler.
///
/// The token is read from the `X-Captcha-Token` header, then from the body fields
/// `g-recaptcha-response`, `cf-turnstile-response`, `h-captcha-response` or `captcha_token`.
/// A request that fails the check gets a `422` (a missing token, a bad token, a low score). A
/// broken setup gets a `500` or `503`.
///
/// ```ignore
/// route.post("/contact", contact::send).middleware(RequireCaptcha::new().action("contact"));
/// ```
///
/// For HTML forms that should show a field error, use the [`Captcha`](crate::Captcha) validation
/// rule instead.
#[derive(Debug, Clone, Default)]
pub struct RequireCaptcha {
    action: Option<String>,
    min_score: Option<f32>,
}

impl RequireCaptcha {
    /// Require a valid token with the configured expectations.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Require this reCAPTCHA v3 or Turnstile action.
    #[must_use]
    pub fn action(mut self, action: impl Into<String>) -> Self {
        self.action = Some(action.into());
        self
    }

    /// Require this minimum reCAPTCHA v3 score.
    #[must_use]
    pub fn min_score(mut self, score: f32) -> Self {
        self.min_score = Some(score);
        self
    }
}

impl Middleware for RequireCaptcha {
    async fn handle(&self, mut request: Request, next: Next) -> ::laravel::Result<Response> {
        let client = ::laravel::resolve::<CaptchaClient>().await?;

        let mut token = request
            .header("x-captcha-token")
            .map(str::to_owned)
            .filter(|token| !token.trim().is_empty());

        if token.is_none() {
            request.load_input().await?;

            let tokens: TokenInput = request.parse().unwrap_or(TokenInput {
                recaptcha: None,
                turnstile: None,
                hcaptcha: None,
                generic: None,
            });
            let field = match client.driver() {
                crate::Driver::Recaptcha | crate::Driver::RecaptchaV3 => tokens.recaptcha,
                crate::Driver::Turnstile => tokens.turnstile,
                crate::Driver::Hcaptcha => tokens.hcaptcha,
            };

            token = field.or(tokens.generic);
        }

        let token = token.unwrap_or_default();
        let remote_ip = request.ip();

        let mut check = Check::new(&token).remote_ip(remote_ip);

        if let Some(action) = &self.action {
            check = check.action(action);
        }
        if let Some(score) = self.min_score {
            check = check.min_score(score);
        }

        match client.check(check).await {
            Ok(_) => Ok(next.run(request).await),
            Err(error) if error.is_verification_failure() => Err(::laravel::abort_with(
                422,
                "The captcha verification failed. Please try again.",
            )),
            Err(error) => Err(infrastructure(error)),
        }
    }
}
