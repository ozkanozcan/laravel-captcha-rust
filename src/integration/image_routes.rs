use ::laravel::container::Inject;
use ::laravel::http::{Json, Response};
use ::laravel::routing::Params;
use ::laravel::session::Session;
use serde::{Deserialize, Serialize};

use crate::image_captcha::{Generated, ImageCaptcha, ImageError};
use crate::integration::image_store;

/// The optional `{config?}` segment of the image routes.
#[derive(Debug, Deserialize)]
pub struct PresetParam {
    config: Option<String>,
}

/// The body of the API route, the same fields as `mews/captcha`'s API response.
#[derive(Debug, Serialize)]
pub struct ApiBody {
    /// Whether the visitor's answer is compared case sensitively.
    pub sensitive: bool,
    /// The key to send back with the answer.
    pub key: String,
    /// The image as a `data:` URI.
    pub img: String,
}

/// `GET /captcha/{config?}`: the image, JPEG by default. The answer is stored in the visitor's session.
///
/// An unknown preset answers `404`.
pub async fn show(
    session: Session,
    captcha: Inject<ImageCaptcha>,
    Params(param): Params<PresetParam>,
) -> ::laravel::Result<Response> {
    let generated = generate(&captcha, param.config.as_deref())?;

    image_store::put_session(&session, &generated);

    let disposition = format!("inline; filename=\"image.{}\"", generated.format().extension());

    Ok(Response::new(generated.image().to_vec()).with_headers([
        ("content-type", generated.mime().to_owned()),
        ("content-disposition", disposition),
        ("cache-control", "no-store".to_owned()),
    ]))
}

/// `GET /captcha/api/{config?}`: `{"sensitive": .., "key": .., "img": "data:image/jpeg;base64,.."}`. The answer is
/// stored in the cache under the key. An unknown preset answers `404`.
pub async fn api(captcha: Inject<ImageCaptcha>, Params(param): Params<PresetParam>) -> ::laravel::Result<Response> {
    let generated = generate(&captcha, param.config.as_deref())?;
    let key = image_store::put_api(&generated).await.map_err(infrastructure)?;

    Ok(Response::new(Json(ApiBody {
        sensitive: generated.answer().sensitive(),
        key,
        img: generated.data_uri(),
    }))
    .with_header("cache-control", "no-store"))
}

fn generate(captcha: &ImageCaptcha, preset: Option<&str>) -> ::laravel::Result<Generated> {
    let preset = preset.filter(|preset| !preset.is_empty()).unwrap_or("default");

    captcha.generate(preset).map_err(|error| match error {
        ImageError::UnknownPreset(_) => ::laravel::abort_with(404, "Unknown captcha preset."),
        other => infrastructure(other),
    })
}

pub(super) fn infrastructure(error: ImageError) -> ::laravel::Error {
    ::laravel::Error::new(500, error)
}
