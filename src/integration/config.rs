use std::fmt;

use ::laravel::config::Section;
use ::laravel::time::ExactDuration;

use crate::settings::{Driver, Settings};

/// The `captcha` configuration section, read from the environment (`config/captcha.php`).
///
/// Override single fields in `src/app.rs` with
/// `config.section_mut::<CaptchaConfig>().score_threshold = 0.7`.
#[derive(Clone, Section)]
pub struct CaptchaConfig {
    /// `recaptcha` (v2), `recaptcha_v3`, `turnstile` or `hcaptcha`.
    #[env("CAPTCHA_DRIVER", default = Driver::Recaptcha)]
    pub driver: Driver,
    /// Public site key used by the widget.
    #[env("CAPTCHA_SITE_KEY")]
    pub site_key: String,
    /// Secret key used to verify tokens.
    #[env("CAPTCHA_SECRET")]
    pub secret: String,
    /// Minimum reCAPTCHA v3 score from 0.0 to 1.0.
    #[env("CAPTCHA_SCORE_THRESHOLD", default = 0.5)]
    pub score_threshold: f32,
    /// Action every token must carry (reCAPTCHA v3, Turnstile).
    #[env("CAPTCHA_EXPECTED_ACTION")]
    pub expected_action: Option<String>,
    /// Hostname every token must have been solved on.
    #[env("CAPTCHA_HOSTNAME")]
    pub hostname: Option<String>,
    /// More allowed hostnames, comma separated: `example.com,www.example.com`. Together with
    /// `CAPTCHA_HOSTNAME` this is the allow list.
    #[env("CAPTCHA_HOSTNAMES")]
    pub hostnames: Option<String>,
    /// Send the visitor's IP address to the provider.
    #[env("CAPTCHA_SEND_IP", default = true)]
    pub send_ip: bool,
    /// Siteverify URL override, for proxies, Turnstile's China endpoint and tests.
    #[env("CAPTCHA_VERIFY_URL")]
    pub verify_url: Option<String>,
    /// Request timeout.
    #[env("CAPTCHA_TIMEOUT", seconds, default = 10)]
    pub timeout: ExactDuration,
    /// Connect timeout.
    #[env("CAPTCHA_CONNECT_TIMEOUT", seconds, default = 5)]
    pub connect_timeout: ExactDuration,
    /// Widget language code.
    #[env("CAPTCHA_LANGUAGE")]
    pub language: Option<String>,
    /// Widget theme, such as `light` or `dark`.
    #[env("CAPTCHA_THEME")]
    pub theme: Option<String>,
    /// Widget size, such as `normal`, `compact` or `invisible`.
    #[env("CAPTCHA_SIZE")]
    pub size: Option<String>,
}

impl fmt::Debug for CaptchaConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CaptchaConfig")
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
            .finish_non_exhaustive()
    }
}

impl CaptchaConfig {
    /// The framework-independent client settings for this section.
    #[must_use]
    pub fn settings(&self) -> Settings {
        let non_empty = |value: &Option<String>| value.clone().filter(|value| !value.is_empty());

        Settings {
            driver: self.driver,
            site_key: self.site_key.clone(),
            secret: self.secret.clone(),
            score_threshold: self.score_threshold,
            expected_action: non_empty(&self.expected_action),
            hostname: non_empty(&self.hostname),
            hostnames: self
                .hostnames
                .as_deref()
                .unwrap_or_default()
                .split(',')
                .map(str::trim)
                .filter(|name| !name.is_empty())
                .map(str::to_owned)
                .collect(),
            send_ip: self.send_ip,
            verify_url: non_empty(&self.verify_url),
            timeout: self.timeout.into(),
            connect_timeout: self.connect_timeout.into(),
            language: non_empty(&self.language),
            theme: non_empty(&self.theme),
            size: non_empty(&self.size),
        }
    }
}
