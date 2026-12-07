//! Driver selection and client settings.

use std::fmt;
use std::str::FromStr;
use std::time::Duration;

/// Which provider verifies the tokens.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Driver {
    /// Google reCAPTCHA v2 (checkbox or invisible). Config value `recaptcha`.
    #[default]
    Recaptcha,
    /// Google reCAPTCHA v3 (score based). Config value `recaptcha_v3`.
    RecaptchaV3,
    /// Cloudflare Turnstile. Config value `turnstile`.
    Turnstile,
    /// hCaptcha. Config value `hcaptcha`.
    Hcaptcha,
}

impl Driver {
    /// The config value, such as `recaptcha_v3`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Recaptcha => "recaptcha",
            Self::RecaptchaV3 => "recaptcha_v3",
            Self::Turnstile => "turnstile",
            Self::Hcaptcha => "hcaptcha",
        }
    }

    /// The provider's official siteverify endpoint.
    #[must_use]
    pub const fn verify_url(self) -> &'static str {
        match self {
            Self::Recaptcha | Self::RecaptchaV3 => "https://www.google.com/recaptcha/api/siteverify",
            Self::Turnstile => "https://challenges.cloudflare.com/turnstile/v0/siteverify",
            Self::Hcaptcha => "https://api.hcaptcha.com/siteverify",
        }
    }

    /// The form field the provider's widget submits the token in.
    #[must_use]
    pub const fn response_field(self) -> &'static str {
        match self {
            Self::Recaptcha | Self::RecaptchaV3 => "g-recaptcha-response",
            Self::Turnstile => "cf-turnstile-response",
            Self::Hcaptcha => "h-captcha-response",
        }
    }

    /// Whether answers carry a score that is compared with a threshold.
    #[must_use]
    pub const fn is_score_based(self) -> bool {
        matches!(self, Self::RecaptchaV3)
    }
}

impl fmt::Display for Driver {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// The driver name is not one of `recaptcha`, `recaptcha_v3`, `turnstile`, `hcaptcha`.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("Unknown captcha driver [{0}]. Use recaptcha, recaptcha_v3, turnstile or hcaptcha.")]
pub struct UnknownDriver(pub String);

impl FromStr for Driver {
    type Err = UnknownDriver;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value.trim().to_ascii_lowercase().replace(['-', ' '], "_").as_str() {
            "recaptcha" | "recaptcha_v2" | "google" => Ok(Self::Recaptcha),
            "recaptcha_v3" | "v3" => Ok(Self::RecaptchaV3),
            "turnstile" | "cloudflare" => Ok(Self::Turnstile),
            "hcaptcha" => Ok(Self::Hcaptcha),
            _ => Err(UnknownDriver(value.to_owned())),
        }
    }
}

/// Settings of a [`CaptchaClient`](crate::CaptchaClient); the equivalent of `config/captcha.php`.
#[derive(Clone)]
pub struct Settings {
    /// The provider (`CAPTCHA_DRIVER`).
    pub driver: Driver,
    /// Public site key used by the widget (`CAPTCHA_SITE_KEY`).
    pub site_key: String,
    /// Secret key used to verify tokens (`CAPTCHA_SECRET`). Never logged.
    pub secret: String,
    /// Minimum reCAPTCHA v3 score, 0.0 to 1.0 (`CAPTCHA_SCORE_THRESHOLD`).
    pub score_threshold: f32,
    /// Action every token must carry, when set (`CAPTCHA_EXPECTED_ACTION`).
    pub expected_action: Option<String>,
    /// Hostname every token must have been solved on, when set (`CAPTCHA_HOSTNAME`).
    pub hostname: Option<String>,
    /// More hostnames a token may have been solved on (`CAPTCHA_HOSTNAMES`, comma separated). Together with
    /// `hostname` this is the allow list: the answer's hostname must match one of them.
    pub hostnames: Vec<String>,
    /// Send the visitor's IP to the provider (`CAPTCHA_SEND_IP`).
    pub send_ip: bool,
    /// Siteverify URL override for proxies, the Turnstile China endpoint and tests (`CAPTCHA_VERIFY_URL`).
    pub verify_url: Option<String>,
    /// Total request timeout (`CAPTCHA_TIMEOUT`).
    pub timeout: Duration,
    /// Connect timeout (`CAPTCHA_CONNECT_TIMEOUT`).
    pub connect_timeout: Duration,
    /// Widget language code (`CAPTCHA_LANGUAGE`).
    pub language: Option<String>,
    /// Widget theme, such as `light` or `dark` (`CAPTCHA_THEME`).
    pub theme: Option<String>,
    /// Widget size, such as `normal`, `compact` or `invisible` (`CAPTCHA_SIZE`).
    pub size: Option<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            driver: Driver::default(),
            site_key: String::new(),
            secret: String::new(),
            score_threshold: 0.5,
            expected_action: None,
            hostname: None,
            hostnames: Vec::new(),
            send_ip: true,
            verify_url: None,
            timeout: Duration::from_secs(10),
            connect_timeout: Duration::from_secs(5),
            language: None,
            theme: None,
            size: None,
        }
    }
}

impl fmt::Debug for Settings {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Settings")
            .field("driver", &self.driver)
            .field("site_key", &self.site_key)
            .field(
                "secret",
                &if self.secret.is_empty() {
                    "<unset>"
                } else {
                    "<redacted>"
                },
            )
            .field("score_threshold", &self.score_threshold)
            .field("expected_action", &self.expected_action)
            .field("hostname", &self.hostname)
            .field("hostnames", &self.hostnames)
            .field("send_ip", &self.send_ip)
            .field("verify_url", &self.verify_url)
            .field("timeout", &self.timeout)
            .finish_non_exhaustive()
    }
}

impl Settings {
    /// Settings for a driver with its site key and secret.
    #[must_use]
    pub fn new(driver: Driver, site_key: impl Into<String>, secret: impl Into<String>) -> Self {
        Self {
            driver,
            site_key: site_key.into(),
            secret: secret.into(),
            ..Self::default()
        }
    }

    /// Set the minimum reCAPTCHA v3 score.
    #[must_use]
    pub fn score_threshold(mut self, threshold: f32) -> Self {
        self.score_threshold = threshold;
        self
    }

    /// Require every token to carry this action.
    #[must_use]
    pub fn expected_action(mut self, action: impl Into<String>) -> Self {
        self.expected_action = Some(action.into());
        self
    }

    /// Require every token to have been solved on this hostname. Use [`hostnames`](Self::hostnames) for several.
    #[must_use]
    pub fn hostname(mut self, hostname: impl Into<String>) -> Self {
        self.hostname = Some(hostname.into());
        self
    }

    /// Allow tokens solved on any of these hostnames, in addition to [`hostname`](Self::hostname) if set.
    ///
    /// Matching ignores case and a trailing dot. A token solved on any other hostname is rejected with
    /// [`Error::HostnameMismatch`](crate::Error::HostnameMismatch).
    #[must_use]
    pub fn hostnames<I, S>(mut self, hostnames: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.hostnames = hostnames.into_iter().map(Into::into).collect();
        self
    }

    /// Send the visitor's IP to the provider or not.
    #[must_use]
    pub fn send_ip(mut self, send: bool) -> Self {
        self.send_ip = send;
        self
    }

    /// Override the siteverify URL.
    #[must_use]
    pub fn verify_url(mut self, url: impl Into<String>) -> Self {
        self.verify_url = Some(url.into());
        self
    }

    /// Set the total and connect timeouts.
    #[must_use]
    pub fn timeouts(mut self, timeout: Duration, connect_timeout: Duration) -> Self {
        self.timeout = timeout;
        self.connect_timeout = connect_timeout;
        self
    }
}
