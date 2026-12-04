//! Generate image captchas without the framework and write them to the temp directory.
//!
//! ```shell
//! cargo run --example image --no-default-features --features image
//! ```

use laravel_captcha::image::{ImageCaptcha, ImageFormat, MemoryStore, Options};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // The builtin presets are `default`, `flat`, `mini`, `inverse` and `math`. Add your own next to them.
    let captcha = ImageCaptcha::new().preset(
        "login",
        Options::preset_mini().length(5).size(150, 48).format(ImageFormat::Png),
    );
    let store = MemoryStore::new();

    for preset in ["default", "flat", "mini", "inverse", "math", "login"] {
        let issued = store.issue(&captcha, preset)?;
        let path = std::env::temp_dir().join(format!("captcha-{preset}.{}", issued.format.extension()));

        std::fs::write(&path, &issued.image)?;
        println!("{preset}: key {} written to {}", issued.key, path.display());

        // The visitor would type what they read. A wrong answer is rejected and the key is gone.
        assert!(!store.check(&issued.key, "definitely wrong"));
    }

    Ok(())
}
