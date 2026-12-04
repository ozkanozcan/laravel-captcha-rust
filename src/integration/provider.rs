use ::laravel::config::{Config, Env};
use ::laravel::container::Registrar;
use ::laravel::foundation::ServiceProvider;

use crate::client::CaptchaClient;
use crate::integration::config::CaptchaConfig;
use crate::integration::ip::RememberClientIp;
use crate::integration::transport::LaravelTransport;

/// Registers the `captcha` config section, the [`CaptchaClient`] singleton (it sends through the framework's HTTP
/// client, so `laravel::http::client::fake()` fakes siteverify in tests), the middleware that
/// remembers the visitor's IP for the validation rule and the template functions.
///
/// ```ignore
/// Application::configure().with_providers(|providers| {
///     providers.add(laravel_captcha::CaptchaServiceProvider);
/// })
/// ```
///
/// Resolve the client anywhere with `laravel::resolve::<CaptchaClient>().await?` or
/// `Inject<CaptchaClient>`.
#[derive(Debug, Clone, Copy, Default)]
pub struct CaptchaServiceProvider;

impl ServiceProvider for CaptchaServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        config.discover(env!("CARGO_CRATE_NAME"), env);
    }

    fn register(&self, app: &mut Registrar) {
        let settings = app.config().section::<CaptchaConfig>().settings();

        if settings.send_ip {
            app.middleware().append(RememberClientIp);
        }

        #[cfg(feature = "minijinja")]
        crate::integration::templates::register(app, settings.clone());

        app.singleton(async |app| {
            let settings = app.config().section::<CaptchaConfig>().settings();

            Ok(CaptchaClient::with_transport(settings, LaravelTransport))
        });

        #[cfg(feature = "image")]
        register_image(app);

        app.discover(env!("CARGO_CRATE_NAME"));
    }
}

/// The image captcha: the generator service, the routes, the middleware that gives rules the session and the
/// template functions. Nothing is registered but the service when `CAPTCHA_IMAGE_DISABLE` is on.
#[cfg(feature = "image")]
fn register_image(app: &mut Registrar) {
    use crate::image_captcha::ImageCaptcha;
    use crate::integration::image_config::ImageCaptchaConfig;
    use crate::integration::image_helpers::RememberSession;
    use crate::integration::image_routes;

    let config = app.config().section::<ImageCaptchaConfig>().clone();

    app.singleton(async |app| -> ::laravel::Result<ImageCaptcha> {
        app.config()
            .section::<ImageCaptchaConfig>()
            .build()
            .map_err(image_routes::infrastructure)
    });

    if config.disable {
        return;
    }

    let prefix = config.prefix().to_owned();

    app.middleware().web(|web| {
        web.append(RememberSession);
    });
    let routes = prefix.clone();

    app.routing().web(move |route| {
        route.get(&format!("/{routes}/api/{{config?}}"), image_routes::api);
        route.get(&format!("/{routes}/{{config?}}"), image_routes::show);
    });

    #[cfg(feature = "minijinja")]
    crate::integration::image_templates::register(app, prefix);
}
