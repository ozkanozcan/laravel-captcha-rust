//! A registration form protected by the image captcha: the image route comes from the provider, the rule checks the
//! answer stored in the session.
//!
//! ```shell
//! cargo run --example laravel_image
//! ```

use laravel::Application;
use laravel::prelude::*;
use laravel_captcha::{CaptchaImage, CaptchaServiceProvider};

#[laravel::input]
#[validate(anyone)]
struct Register {
    #[validate(required, email)]
    email: String,
    #[validate(CaptchaImage::new())]
    captcha: String,
}

async fn register(Valid(form): Valid<Register>) -> String {
    format!("Welcome {}", form.email)
}

#[tokio::main]
async fn main() -> laravel::Result<()> {
    let app = Application::configure()
        .with_providers(|providers| {
            providers.add(CaptchaServiceProvider);
        })
        .with_routing(|routing, _| {
            // The provider adds GET /captcha/{preset?} and GET /captcha/api/{preset?}.
            routing.web(|route| {
                route.post("/register", register);
            });
        })
        .create();

    app.boot().await?;
    println!("Application booted with the image captcha routes.");

    Ok(())
}
