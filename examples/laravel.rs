//! A login form protected by the validation rule and a contact endpoint protected by the middleware.
//!
//! ```shell
//! CAPTCHA_DRIVER=turnstile CAPTCHA_SITE_KEY=... CAPTCHA_SECRET=... cargo run --example laravel
//! ```

use laravel::Application;
use laravel::prelude::*;
use laravel_captcha::{Captcha, CaptchaServiceProvider, RequireCaptcha};

#[laravel::input]
#[validate(anyone)]
struct Login {
    #[validate(required, email)]
    email: String,
    #[serde(rename = "cf-turnstile-response")]
    #[validate(Captcha::new())]
    captcha: String,
}

async fn login(Valid(form): Valid<Login>) -> String {
    format!("Welcome {}", form.email)
}

async fn contact() -> &'static str {
    "Thanks"
}

#[tokio::main]
async fn main() -> laravel::Result<()> {
    let app = Application::configure()
        .with_providers(|providers| {
            providers.add(CaptchaServiceProvider);
        })
        .with_routing(|routing, _| {
            routing.api(|route| {
                route.post("/login", login);
                route.post("/contact", contact).middleware(RequireCaptcha::new());
            });
        })
        .create();

    app.boot().await?;
    println!("Application booted with captcha support.");

    Ok(())
}
