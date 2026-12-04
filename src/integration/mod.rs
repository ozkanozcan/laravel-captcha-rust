//! The Laravel Rust integration, behind the `laravel` feature.
//!
//! Everything that touches the framework's API lives in this module so beta changes stay local.
//! The core ([`crate::CaptchaClient`], [`crate::Settings`]) never depends on it.

mod config;
#[cfg(feature = "image")]
mod image_config;
#[cfg(feature = "image")]
mod image_helpers;
#[cfg(feature = "image")]
pub mod image_routes;
#[cfg(feature = "image")]
mod image_rule;
#[cfg(feature = "image")]
mod image_store;
#[cfg(all(feature = "image", feature = "minijinja"))]
mod image_templates;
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

#[cfg(feature = "image")]
pub use image_config::ImageCaptchaConfig;
#[cfg(feature = "image")]
pub use image_helpers::{RememberSession, captcha_api_check, captcha_check, captcha_img, captcha_src};
#[cfg(feature = "image")]
pub use image_rule::{CaptchaImage, CaptchaImageApi};
