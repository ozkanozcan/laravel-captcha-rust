//! Image captchas (like `mews/captcha`), reCAPTCHA v2/v3, Cloudflare Turnstile and hCaptcha for [Laravel Rust](https://laravel.com/rust).
//!
//! The crate has two layers:
//!
//! - The **core** ([`CaptchaClient`], [`Settings`], [`Error`], [`widget`]) does not depend on any
//!   framework and compiles with `--no-default-features`.
//! - The **`laravel` feature** (on by default) adds the integration in [`integration`]: a config
//!   section, the [`CaptchaServiceProvider`], the [`Captcha`] validation rule, the
//!   [`RequireCaptcha`] middleware and the `captcha_script()` / `captcha_widget()` template
//!   functions (with the `minijinja` feature).
//! - The **`image` feature** (on by default) adds the self-hosted image captcha in [`image`]: the
//!   generator, answers and an in-memory store, plus the routes, rules and helpers with `laravel`.
//!
//! The secret is never logged, never part of an error and redacted from `Debug` output.

mod client;
mod error;
mod settings;
pub mod widget;

#[cfg(feature = "image")]
pub mod image_captcha;
/// The image captcha, also reachable as `laravel_captcha::image`.
#[cfg(feature = "image")]
pub use image_captcha as image;

#[cfg(feature = "laravel")]
pub mod integration;

pub use client::{CaptchaClient, Check, Transport, TransportFuture, TransportResponse, Verification};
pub use error::{Error, ErrorCode, Result};
pub use settings::{Driver, Settings, UnknownDriver};

#[cfg(feature = "laravel")]
pub use integration::{Captcha, CaptchaConfig, CaptchaServiceProvider, LaravelTransport, RequireCaptcha};

#[cfg(all(feature = "laravel", feature = "image"))]
pub use integration::{
    CaptchaImage, CaptchaImageApi, ImageCaptchaConfig, RememberSession, captcha_api_check, captcha_check, captcha_img,
    captcha_src,
};
