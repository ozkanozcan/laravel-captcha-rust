use ::laravel::context::Context;
use ::laravel::http::{Middleware, Next, Request, Response};

use crate::image_captcha::{img_tag, with_cache_buster};
use crate::integration::image_config::ImageCaptchaConfig;
use crate::integration::image_routes::infrastructure;
use crate::integration::image_store;

/// Web middleware that lets validation rules reach the request's session. The service provider adds it.
#[derive(Debug, Clone, Copy, Default)]
pub struct RememberSession;

impl Middleware for RememberSession {
    async fn handle(&self, request: Request, next: Next) -> ::laravel::Result<Response> {
        let Ok(session) = request.session().cloned() else {
            return Ok(next.run(request).await);
        };

        Ok(image_store::with_session(session, next.run(request)).await)
    }
}

/// Check the visitor's answer against the session of the current request, `mews/captcha`'s `captcha_check()`.
///
/// Returns `false` without a session or when the image is expired or was already tried. Passes when the image captcha
/// is disabled with `CAPTCHA_IMAGE_DISABLE`. Needs the `web` group, like the rule.
#[must_use]
pub fn captcha_check(value: &str) -> bool {
    if Context::current().is_some() && ::laravel::config().section::<ImageCaptchaConfig>().disable {
        return true;
    }

    !value.is_empty()
        && image_store::recall_session().is_some_and(|session| image_store::check_session(&session, value))
}

/// Check an API answer, `mews/captcha`'s `captcha_api_check()`. The key works once.
///
/// # Errors
///
/// A `500` error when the cache fails.
pub async fn captcha_api_check(value: &str, key: &str) -> ::laravel::Result<bool> {
    if ::laravel::config().section::<ImageCaptchaConfig>().disable {
        return Ok(true);
    }

    image_store::check_api(key, value).await.map_err(infrastructure)
}

/// The URL of the image route for a preset with a random query string against caching, `mews/captcha`'s
/// `captcha_src()`.
#[must_use]
pub fn captcha_src(preset: Option<&str>) -> String {
    let prefix = Context::current().map_or_else(
        || "captcha".to_owned(),
        |_| ::laravel::config().section::<ImageCaptchaConfig>().prefix().to_owned(),
    );

    src_for(&prefix, preset)
}

/// An `<img>` tag for the image route, `mews/captcha`'s `captcha_img()`. Attribute values are escaped.
#[must_use]
pub fn captcha_img<'a>(preset: Option<&str>, attributes: impl IntoIterator<Item = (&'a str, &'a str)>) -> String {
    img_tag(&captcha_src(preset), attributes)
}

pub(super) fn src_for(prefix: &str, preset: Option<&str>) -> String {
    let path = match preset.filter(|preset| !preset.is_empty()) {
        Some(preset) => format!("/{prefix}/{preset}"),
        None => format!("/{prefix}/default"),
    };
    let url = if Context::current().is_some() {
        ::laravel::url::to(&path)
    } else {
        path
    };

    with_cache_buster(&url)
}
