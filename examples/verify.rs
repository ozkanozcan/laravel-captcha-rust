//! Verifies a token without the framework.
//!
//! ```shell
//! CAPTCHA_SECRET=... cargo run --example verify --no-default-features -- <token>
//! ```

use laravel_captcha::{CaptchaClient, Driver, Error, Settings};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let secret = std::env::var("CAPTCHA_SECRET").unwrap_or_default();
    let token = std::env::args().nth(1).unwrap_or_default();

    let client = CaptchaClient::new(Settings::new(Driver::RecaptchaV3, "site-key", secret).score_threshold(0.7))?;

    println!("{}", client.script_tag());
    println!("{}", client.widget(Some("login")));

    match client.verify(&token, None).await {
        Ok(verification) => println!("Human, score {:?}", verification.score),
        Err(error @ Error::LowScore { .. }) => println!("Probably a bot: {error}"),
        Err(error) => println!("Not verified: {error}"),
    }

    Ok(())
}
