//! Typed errors, including the error codes the providers return.

use std::fmt;

/// Result type used across the crate.
pub type Result<T, E = Error> = std::result::Result<T, E>;

/// An error code from a provider's `error-codes` array.
///
/// Codes come from the official documentation of reCAPTCHA, Turnstile and hCaptcha. A code that is
/// not listed is kept as [`ErrorCode::Other`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ErrorCode {
    /// `missing-input-secret`: the secret was not sent.
    MissingInputSecret,
    /// `invalid-input-secret`: the secret is invalid or malformed.
    InvalidInputSecret,
    /// `missing-input-response`: the token was not sent.
    MissingInputResponse,
    /// `invalid-input-response`: the token is invalid, malformed or expired.
    InvalidInputResponse,
    /// `bad-request`: the request is invalid or malformed.
    BadRequest,
    /// `timeout-or-duplicate`: the token is too old or was already used.
    TimeoutOrDuplicate,
    /// `internal-error`: the provider failed, retry later (Turnstile).
    InternalError,
    /// `expired-input-response`: the token expired (hCaptcha).
    ExpiredInputResponse,
    /// `already-seen-response`: the token was already verified (hCaptcha).
    AlreadySeenResponse,
    /// `missing-remoteip`: the remote IP was not sent (hCaptcha).
    MissingRemoteIp,
    /// `invalid-remoteip`: the remote IP is not valid (hCaptcha).
    InvalidRemoteIp,
    /// `not-using-dummy-passcode`: a test site key was used without its test secret (hCaptcha).
    NotUsingDummyPasscode,
    /// `sitekey-secret-mismatch`: the site key does not belong to the secret (hCaptcha).
    SitekeySecretMismatch,
    /// Any other code, as the provider sent it.
    Other(String),
}

impl ErrorCode {
    /// Parse a provider code.
    #[must_use]
    pub fn from_code(code: &str) -> Self {
        match code {
            "missing-input-secret" => Self::MissingInputSecret,
            "invalid-input-secret" => Self::InvalidInputSecret,
            "missing-input-response" => Self::MissingInputResponse,
            "invalid-input-response" => Self::InvalidInputResponse,
            "bad-request" => Self::BadRequest,
            "timeout-or-duplicate" => Self::TimeoutOrDuplicate,
            "internal-error" => Self::InternalError,
            "expired-input-response" => Self::ExpiredInputResponse,
            "already-seen-response" => Self::AlreadySeenResponse,
            "missing-remoteip" => Self::MissingRemoteIp,
            "invalid-remoteip" => Self::InvalidRemoteIp,
            "not-using-dummy-passcode" => Self::NotUsingDummyPasscode,
            "sitekey-secret-mismatch" => Self::SitekeySecretMismatch,
            other => Self::Other(other.to_owned()),
        }
    }

    /// The code as the provider spells it.
    #[must_use]
    pub fn as_str(&self) -> &str {
        match self {
            Self::MissingInputSecret => "missing-input-secret",
            Self::InvalidInputSecret => "invalid-input-secret",
            Self::MissingInputResponse => "missing-input-response",
            Self::InvalidInputResponse => "invalid-input-response",
            Self::BadRequest => "bad-request",
            Self::TimeoutOrDuplicate => "timeout-or-duplicate",
            Self::InternalError => "internal-error",
            Self::ExpiredInputResponse => "expired-input-response",
            Self::AlreadySeenResponse => "already-seen-response",
            Self::MissingRemoteIp => "missing-remoteip",
            Self::InvalidRemoteIp => "invalid-remoteip",
            Self::NotUsingDummyPasscode => "not-using-dummy-passcode",
            Self::SitekeySecretMismatch => "sitekey-secret-mismatch",
            Self::Other(code) => code,
        }
    }

    /// Whether the code points at the site's own setup (secret, site key, request shape) rather
    /// than at the visitor's token.
    #[must_use]
    pub fn is_configuration_error(&self) -> bool {
        matches!(
            self,
            Self::MissingInputSecret
                | Self::InvalidInputSecret
                | Self::BadRequest
                | Self::NotUsingDummyPasscode
                | Self::SitekeySecretMismatch
        )
    }
}

impl fmt::Display for ErrorCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Everything that can go wrong while verifying a captcha token.
///
/// No variant ever contains the secret.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The request carried no captcha token.
    #[error("The captcha token is missing.")]
    MissingToken,
    /// The provider answered `success: false`.
    #[error("Captcha verification failed: {}", join_codes(.codes))]
    Rejected {
        /// The provider's `error-codes`, possibly empty.
        codes: Vec<ErrorCode>,
    },
    /// reCAPTCHA v3 score below the configured threshold.
    #[error("Captcha score {score} is below the threshold {threshold}.")]
    LowScore {
        /// The score Google returned.
        score: f32,
        /// The minimum score that was required.
        threshold: f32,
    },
    /// The provider's answer had no score although one is required (reCAPTCHA v3).
    #[error("The captcha response has no score.")]
    MissingScore,
    /// The token was issued for another action than the expected one.
    #[error("Captcha action mismatch: expected {expected:?}, got {actual:?}.")]
    ActionMismatch {
        /// The action the site expected.
        expected: String,
        /// The action in the provider's answer.
        actual: Option<String>,
    },
    /// The token was solved on another hostname than the expected one.
    #[error("Captcha hostname mismatch: expected {expected:?}, got {actual:?}.")]
    HostnameMismatch {
        /// The hostname the site expected.
        expected: String,
        /// The hostname in the provider's answer.
        actual: Option<String>,
    },
    /// The provider did not answer in time.
    #[error("The captcha provider timed out.")]
    Timeout,
    /// The request never produced a usable answer (connection, TLS, HTTP status, invalid body).
    ///
    /// The URL is stripped from the underlying error.
    #[error("Captcha request failed: {0}")]
    Http(#[source] reqwest::Error),
    /// The provider answered with something that is not a siteverify response.
    #[error("Unexpected captcha response: {0}")]
    InvalidResponse(String),
    /// The request failed in a transport other than `reqwest` (for example the framework's HTTP client).
    ///
    /// The message never contains the request body or the secret.
    #[error("Captcha request failed: {0}")]
    Transport(String),
    /// No secret is configured, so nothing can be verified. Set `CAPTCHA_DRIVER`, `CAPTCHA_SITE_KEY` and
    /// `CAPTCHA_SECRET` (Cloudflare Turnstile's test keys work for local development and tests).
    #[error(
        "Captcha is not configured: set CAPTCHA_DRIVER, CAPTCHA_SITE_KEY and CAPTCHA_SECRET (Cloudflare Turnstile publishes always-pass test keys for development)."
    )]
    NotConfigured,
    /// The client is not configured correctly, for example the HTTP client cannot be built.
    #[error("Invalid captcha configuration: {0}")]
    Config(String),
}

impl From<reqwest::Error> for Error {
    fn from(error: reqwest::Error) -> Self {
        if error.is_timeout() {
            Self::Timeout
        } else {
            Self::Http(error.without_url())
        }
    }
}

impl Error {
    /// The provider's error codes when the answer was `success: false`.
    #[must_use]
    pub fn codes(&self) -> &[ErrorCode] {
        match self {
            Self::Rejected { codes } => codes,
            _ => &[],
        }
    }

    /// Whether the visitor failed the check (bad, missing, replayed or low-scoring token), as
    /// opposed to the site or the provider being broken. Reject the request on these.
    #[must_use]
    pub fn is_verification_failure(&self) -> bool {
        match self {
            Self::MissingToken
            | Self::LowScore { .. }
            | Self::MissingScore
            | Self::ActionMismatch { .. }
            | Self::HostnameMismatch { .. } => true,
            Self::Rejected { codes } => !codes
                .iter()
                .any(|code| code.is_configuration_error() || *code == ErrorCode::InternalError),
            _ => false,
        }
    }
}

fn join_codes(codes: &[ErrorCode]) -> String {
    if codes.is_empty() {
        "no error codes".to_owned()
    } else {
        codes.iter().map(ErrorCode::as_str).collect::<Vec<_>>().join(", ")
    }
}
