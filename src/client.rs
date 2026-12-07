//! The siteverify client (`CaptchaClient`).

use std::fmt;
use std::future::Future;
use std::net::IpAddr;
use std::pin::Pin;
use std::sync::{Arc, Once};
use std::time::Duration;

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
    hostnames: Vec<&'a str>,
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

    /// The hostname the token must have been solved on, instead of the configured ones.
    #[must_use]
    pub fn hostname(mut self, hostname: &'a str) -> Self {
        self.hostname = Some(hostname);
        self
    }

    /// The hostnames the token may have been solved on, instead of the configured ones. Adds to
    /// [`hostname`](Self::hostname) when both are given.
    #[must_use]
    pub fn hostnames(mut self, hostnames: impl IntoIterator<Item = &'a str>) -> Self {
        self.hostnames = hostnames.into_iter().collect();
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

/// What a [`Transport`] got back from the siteverify endpoint.
#[derive(Debug, Clone)]
pub struct TransportResponse {
    /// The HTTP status code.
    pub status: u16,
    /// The raw response body.
    pub body: Vec<u8>,
}

/// The boxed future a [`Transport`] returns.
pub type TransportFuture<'a> = Pin<Box<dyn Future<Output = Result<TransportResponse>> + Send + 'a>>;

/// Sends the siteverify form. The default transport uses `reqwest`; the `laravel` integration plugs in
/// the framework's HTTP client so `laravel::http::client::fake()` works in application tests.
///
/// Implementations must not put the form (it holds the secret) into logs or errors.
pub trait Transport: Send + Sync + fmt::Debug + 'static {
    /// POST `form` as `application/x-www-form-urlencoded` to `url`.
    ///
    /// # Errors
    ///
    /// [`Error::Timeout`] when `timeout` passes, [`Error::Transport`] or [`Error::Http`] for other failures. An
    /// HTTP error status is not an error here; return it in the response.
    fn post_form<'a>(&'a self, url: &'a str, form: &'a [(&'a str, String)], timeout: Duration) -> TransportFuture<'a>;
}

#[derive(Debug, Clone)]
struct ReqwestTransport {
    http: reqwest::Client,
}

impl Transport for ReqwestTransport {
    fn post_form<'a>(&'a self, url: &'a str, form: &'a [(&'a str, String)], timeout: Duration) -> TransportFuture<'a> {
        Box::pin(async move {
            let response = self.http.post(url).timeout(timeout).form(form).send().await?;
            let status = response.status().as_u16();
            let body = response.bytes().await?.to_vec();

            Ok(TransportResponse { status, body })
        })
    }
}

/// Verifies captcha tokens against the configured provider.
///
/// Cheap to clone; clones share one connection pool. The secret is never logged, never part of an
/// error and redacted in `Debug` output.
#[derive(Clone, Debug)]
pub struct CaptchaClient {
    settings: Settings,
    transport: Arc<dyn Transport>,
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

        Ok(Self {
            settings,
            transport: Arc::new(ReqwestTransport { http }),
        })
    }

    /// Build a client that sends siteverify requests through this transport instead of `reqwest`.
    #[must_use]
    pub fn with_transport(settings: Settings, transport: impl Transport) -> Self {
        Self {
            settings,
            transport: Arc::new(transport),
        }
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
    /// [`Error::MissingToken`] for an empty token, [`Error::NotConfigured`] without a secret,
    /// [`Error::Timeout`] / [`Error::Http`] / [`Error::InvalidResponse`] when the provider cannot
    /// be reached or answers nonsense, and the verification failures documented on [`Error`].
    pub async fn check(&self, check: Check<'_>) -> Result<Verification> {
        let token = check.token.trim();

        if token.is_empty() {
            return Err(Error::MissingToken);
        }

        if self.settings.secret.is_empty() {
            return Err(Error::NotConfigured);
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

        let TransportResponse { status, body } = self.transport.post_form(url, &form, self.settings.timeout).await?;

        let parsed: SiteVerifyResponse = serde_json::from_slice(&body)
            .map_err(|_| Error::InvalidResponse(format!("HTTP {status} without a siteverify JSON body")))?;

        // The providers answer a verification with exactly 200. Any other status that claims success (201, 204
        // behind a proxy, a redirect page) is not a verification result, so it fails closed.
        if status != 200 && parsed.success {
            return Err(Error::InvalidResponse(format!(
                "HTTP {status} with success: true, expected HTTP 200"
            )));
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

        let allowed = self.allowed_hostnames(check);

        if !allowed.is_empty() {
            let matches = response.hostname.as_deref().is_some_and(|actual| {
                allowed.iter().any(|expected| {
                    actual
                        .trim_end_matches('.')
                        .eq_ignore_ascii_case(expected.trim_end_matches('.'))
                })
            });

            if !matches {
                return Err(Error::HostnameMismatch {
                    expected: allowed.join(", "),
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

impl CaptchaClient {
    /// The hostnames a token may carry: the call's own when it names any, else the configured ones. Empty
    /// entries are ignored; an empty list means the hostname is not checked.
    fn allowed_hostnames<'a>(&'a self, check: &'a Check<'_>) -> Vec<&'a str> {
        let per_call = check.hostname.into_iter().chain(check.hostnames.iter().copied());
        let configured = self
            .settings
            .hostname
            .as_deref()
            .into_iter()
            .chain(self.settings.hostnames.iter().map(String::as_str));

        let mut allowed: Vec<&str> = per_call.map(str::trim).filter(|name| !name.is_empty()).collect();

        if allowed.is_empty() {
            allowed = configured.map(str::trim).filter(|name| !name.is_empty()).collect();
        }

        allowed
    }
}

fn install_tls_provider() {
    static INSTALL: Once = Once::new();

    // reqwest is built without a crypto provider and panics building any client without one.
    INSTALL.call_once(|| {
        if rustls::crypto::CryptoProvider::get_default().is_none() {
            // rustls deprecates the ring provider (no post-quantum key exchange), but the
            // alternative compiles aws-lc's C sources, which laravel-rust avoids too.
            #[allow(deprecated)]
            let _ = rustls::crypto::ring::default_provider().install_default();
        }
    });
}
