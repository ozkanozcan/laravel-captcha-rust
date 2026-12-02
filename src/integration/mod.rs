//! The Laravel Rust integration, behind the `laravel` feature.
//!
//! Everything that touches the framework's API lives in this module so beta changes stay local.
//! The core ([`crate::CaptchaClient`], [`crate::Settings`]) never depends on it.

mod config;
mod ip;
mod middleware;
mod provider;
mod rule;
#[cfg(feature = "minijinja")]
mod templates;
mod transport;

pub use config::CaptchaConfig;
pub use middleware::RequireCaptcha;
pub use provider::CaptchaServiceProvider;
pub use rule::Captcha;
pub use transport::LaravelTransport;
