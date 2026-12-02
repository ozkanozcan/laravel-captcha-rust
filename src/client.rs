//! The siteverify client (`CaptchaClient`).

use std::net::IpAddr;
use std::sync::Once;

use serde::Deserialize;

use crate::error::{Error, ErrorCode, Result};
use crate::settings::{Driver, Settings};
use crate::widget;

/// What a successful siteverify call returned.
#[derive(Debug, Clone, PartialEq)]
pub struct Verification {
    /// The score, for reCAPTCHA v3.
    pub score: Option<f32>,
    /// The action the token was issued for (reCAPTCHA v3, Turnstile).
    pub action: Option<String>,
    /// The hostname the challenge was solved on.
    pub hostname: Option<String>,
    /// When the challenge was loaded or solved, as the provider formats it.
    pub challenge_ts: Option<String>,
}

/// One verification, with per-call overrides of the configured expectations.
#[derive(Debug, Clone, Default)]
pub struct Check<'a> {
    token: &'a str,
    remote_ip: Option<IpAddr>,
    action: Option<&'a str>,
    min_score: Option<f32>,
    hostname: Option<&'a str>,
}

impl<'a> Check<'a> {
    /// Verify this token.
    #[must_use]
    pub fn new(token: &'a str) -> Self {
        Self {
            token,
            ..Self::default()
        }
    }

    /// The visitor's IP address, sent as `remoteip` when `send_ip` is on.
    #[must_use]
    pub fn remote_ip(mut self, ip: IpAddr) -> Self {
        self.remote_ip = Some(ip);
        self
    }

    /// The action the token must carry, instead of the configured one.
    #[must_use]
    pub fn action(mut self, action: &'a str) -> Self {
        self.action = Some(action);
        self
    }

    /// The minimum reCAPTCHA v3 score, instead of the configured one.
    #[must_use]
    pub fn min_score(mut self, score: f32) -> Self {
        self.min_score = Some(score);
        self
    }

    /// The hostname the token must have been solved on, instead of the configured one.
    #[must_use]
    pub fn hostname(mut self, hostname: &'a str) -> Self {
        self.hostname = Some(hostname);
        self
    }
}

#[derive(Debug, Deserialize)]
struct SiteVerifyResponse {
    #[serde(default)]
    success: bool,
    #[serde(default)]
    score: Option<f32>,
    #[serde(default)]
    action: Option<String>,
    #[serde(default)]
    hostname: Option<String>,
    #[serde(default)]
    challenge_ts: Option<String>,
    #[serde(default, rename = "error-codes")]
    error_codes: Vec<String>,
}

/// Verifies captcha tokens against the configured provider.
///
/// Cheap to clone; clones share one connection pool. The secret is never logged, never part of an
/// error and redacted in `Debug` output.
#[derive(Clone, Debug)]
pub struct CaptchaClient {
    settings: Settings,
    http: reqwest::Client,
}

impl CaptchaClient {
    /// Build a client from settings.
    ///
    /// # Errors
    ///
    /// [`Error::Config`] when the HTTP client cannot be built.
    pub fn new(settings: Settings) -> Result<Self> {
        install_tls_provider();

        let http = reqwest::Client::builder()
            .timeout(settings.timeout)
            .connect_timeout(settings.connect_timeout)
            .build()
            .map_err(|error| Error::Config(error.without_url().to_string()))?;

        Ok(Self { settings, http })
    }

    /// The settings this client was built with.
    #[must_use]
    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    /// The configured driver.
    #[must_use]
    pub fn driver(&self) -> Driver {
        self.settings.driver
    }

    /// The `<script>` tag that loads the provider's JavaScript.
    #[must_use]
    pub fn script_tag(&self) -> String {
        widget::script_tag(&self.settings)
    }

    /// The widget markup: a `div` for v2, Turnstile and hCaptcha, a hidden input plus a script that
    /// fills it for reCAPTCHA v3. `action` names the v3 or Turnstile action.
    #[must_use]
    pub fn widget(&self, action: Option<&str>) -> String {
        widget::render(&self.settings, action)
    }

    /// Verify a token with the configured expectations.
    ///
    /// # Errors
    ///
    /// See [`Error`]; use [`Error::is_verification_failure`] to tell a failed visitor from a broken setup.
    pub async fn verify(&self, token: &str, remote_ip: Option<IpAddr>) -> Result<Verification> {
        let mut check = Check::new(token);
        check.remote_ip = remote_ip;

        self.check(check).await
    }

    /// Verify a token with per-call overrides.
    ///
    /// # Errors
    ///
    /// [`Error::MissingToken`] for an empty token, [`Error::Config`] without a secret,
    /// [`Error::Timeout`] / [`Error::Http`] / [`Error::InvalidResponse`] when the provider cannot
    /// be reached or answers nonsense, and the verification failures documented on [`Error`].
    pub async fn check(&self, check: Check<'_>) -> Result<Verification> {
        let token = check.token.trim();

        if token.is_empty() {
            return Err(Error::MissingToken);
        }

        if self.settings.secret.is_empty() {
            return Err(Error::Config("CAPTCHA_SECRET is not set.".to_owned()));
        }

        let response = self.siteverify(token, check.remote_ip).await?;
        let outcome = self.evaluate(response, &check);

        if let Err(error) = &outcome {
            tracing::debug!(driver = %self.settings.driver, %error, "captcha verification failed");
        }

        outcome
    }

    async fn siteverify(&self, token: &str, remote_ip: Option<IpAddr>) -> Result<SiteVerifyResponse> {
        let url = self
            .settings
            .verify_url
            .as_deref()
            .filter(|url| !url.is_empty())
            .unwrap_or_else(|| self.settings.driver.verify_url());

        let mut form: Vec<(&str, String)> =
            vec![("secret", self.settings.secret.clone()), ("response", token.to_owned())];

        if let (true, Some(ip)) = (self.settings.send_ip, remote_ip) {
            form.push(("remoteip", ip.to_string()));
        }

        if self.settings.driver == Driver::Hcaptcha && !self.settings.site_key.is_empty() {
            form.push(("sitekey", self.settings.site_key.clone()));
        }

        let response = self.http.post(url).form(&form).send().await?;
        let status = response.status();
        let body = response.bytes().await?;

        let parsed: SiteVerifyResponse = serde_json::from_slice(&body)
            .map_err(|_| Error::InvalidResponse(format!("HTTP {status} without a siteverify JSON body")))?;

        if !status.is_success() && parsed.success {
            return Err(Error::InvalidResponse(format!("HTTP {status} with success: true")));
        }

        Ok(parsed)
    }

    fn evaluate(&self, response: SiteVerifyResponse, check: &Check<'_>) -> Result<Verification> {
        if !response.success {
            return Err(Error::Rejected {
                codes: response
                    .error_codes
                    .iter()
                    .map(|code| ErrorCode::from_code(code))
                    .collect(),
            });
        }

        let driver = self.settings.driver;

        let expected_hostname = check
            .hostname
            .or(self.settings.hostname.as_deref())
            .filter(|hostname| !hostname.is_empty());

        if let Some(expected) = expected_hostname {
            let matches = response.hostname.as_deref().is_some_and(|actual| {
                actual
                    .trim_end_matches('.')
                    .eq_ignore_ascii_case(expected.trim_end_matches('.'))
            });

            if !matches {
                return Err(Error::HostnameMismatch {
                    expected: expected.to_owned(),
                    actual: response.hostname,
                });
            }
        }

        // Only reCAPTCHA v3 and Turnstile echo an action back.
        if matches!(driver, Driver::RecaptchaV3 | Driver::Turnstile) {
            let expected_action = check
                .action
                .or(self.settings.expected_action.as_deref())
                .filter(|action| !action.is_empty());

            if let Some(expected) = expected_action
                && response.action.as_deref() != Some(expected)
            {
                return Err(Error::ActionMismatch {
                    expected: expected.to_owned(),
                    actual: response.action,
                });
            }
        }

        if driver.is_score_based() {
            let threshold = check.min_score.unwrap_or(self.settings.score_threshold);
            let score = response.score.ok_or(Error::MissingScore)?;

            if score < threshold {
                return Err(Error::LowScore { score, threshold });
            }
        }

        Ok(Verification {
            score: response.score,
            action: response.action,
            hostname: response.hostname,
            challenge_ts: response.challenge_ts,
        })
    }
}

fn install_tls_provider() {
    static INSTALL: Once = Once::new();

    // reqwest is built without a crypto provider and panics building any client without one.
    INSTALL.call_once(|| {
        if rustls::crypto::CryptoProvider::get_default().is_none() {
            let _ = rustls::crypto::ring::default_provider().install_default();
        }
    });
}
