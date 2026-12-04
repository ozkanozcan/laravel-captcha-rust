//! The image captcha core: generation, answers and the in-memory store. No framework involved.
#![cfg(feature = "image")]

use std::time::Duration;

use laravel_captcha::image::{
    Answer, Color, ImageCaptcha, ImageError, ImageFormat, MemoryStore, Options, img_tag, with_cache_buster,
};
use rand::SeedableRng;
use rand::rngs::StdRng;

const PRESETS: [(&str, u32, u32); 5] = [
    ("default", 345, 65),
    ("flat", 345, 65),
    ("mini", 60, 32),
    ("inverse", 120, 36),
    ("math", 120, 36),
];

fn scratch(name: &str) -> std::path::PathBuf {
    let directory = std::env::temp_dir().join(format!("laravel-captcha-{name}-{}", std::process::id()));

    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).unwrap();

    directory
}

#[test]
fn every_builtin_preset_renders_a_jpeg_of_its_size() {
    let captcha = ImageCaptcha::new();

    for (name, width, height) in PRESETS {
        let generated = captcha.generate(name).unwrap();
        let decoded = image::load_from_memory(generated.image()).unwrap();

        assert_eq!(generated.mime(), "image/jpeg", "{name}");
        assert_eq!((decoded.width(), decoded.height()), (width, height), "{name}");
        assert_eq!(generated.expires_in(), 60, "{name}");
    }
}

#[test]
fn png_output_is_a_png() {
    let captcha = ImageCaptcha::new().preset("png", Options::preset_mini().format(ImageFormat::Png));
    let generated = captcha.generate("png").unwrap();

    assert_eq!(generated.mime(), "image/png");
    assert!(generated.image().starts_with(&[0x89, b'P', b'N', b'G']));
    assert!(generated.data_uri().starts_with("data:image/png;base64,"));
}

#[test]
fn the_text_follows_the_preset() {
    let captcha = ImageCaptcha::new();

    let default = captcha.generate("default").unwrap();
    assert_eq!(default.solution().chars().count(), 6);
    assert_eq!(
        default.solution(),
        default.solution().to_lowercase(),
        "case insensitive presets lowercase"
    );

    let mini = captcha.generate("mini").unwrap();
    assert_eq!(mini.solution().chars().count(), 3);

    // The inverse preset is case sensitive, so over many draws an uppercase letter shows up.
    let sensitive = (0..40).any(|_| {
        captcha
            .generate("inverse")
            .unwrap()
            .solution()
            .chars()
            .any(|character| character.is_ascii_uppercase())
    });
    assert!(sensitive);
}

#[test]
fn the_math_preset_expects_the_sum() {
    let captcha = ImageCaptcha::new();

    for _ in 0..30 {
        let generated = captcha.generate("math").unwrap();
        let sum: u32 = generated.solution().parse().unwrap();

        // 10..=30 plus 1..=9.
        assert!((11..=39).contains(&sum), "{sum}");
        assert!(generated.answer().verify(&sum.to_string()));
    }
}

#[test]
fn a_seeded_generator_is_reproducible_and_different_seeds_differ() {
    let captcha = ImageCaptcha::new();
    let draw = |seed: u64| {
        captcha
            .generate_with(&mut StdRng::seed_from_u64(seed), "default")
            .unwrap()
    };

    let (first, again, other) = (draw(1), draw(1), draw(2));

    assert_eq!(first.solution(), again.solution());
    assert_eq!(first.image(), again.image());
    assert_ne!(first.image(), other.image());
}

#[test]
fn custom_characters_length_and_fixed_answers_apply() {
    let captcha = ImageCaptcha::new()
        .preset("digits", Options::default().characters("7").length(4))
        .preset("fixed", Options::default().fixed_answer("Abc12").sensitive(true));

    assert_eq!(captcha.generate("digits").unwrap().solution(), "7777");

    let fixed = captcha.generate("fixed").unwrap();
    assert_eq!(fixed.solution(), "Abc12");
    assert!(fixed.answer().verify("Abc12"));
    assert!(!fixed.answer().verify("abc12"));
}

#[test]
fn global_characters_replace_every_presets() {
    let captcha = ImageCaptcha::new().with_characters("x");

    assert_eq!(captcha.generate("mini").unwrap().solution(), "xxx");
}

#[test]
fn answers_are_salted_case_aware_and_never_printed() {
    let insensitive = Answer::new("AbC", false);
    let sensitive = Answer::new("AbC", true);

    assert!(insensitive.verify("abc"));
    assert!(insensitive.verify("  ABC "));
    assert!(!insensitive.verify("abd"));
    assert!(sensitive.verify("AbC"));
    assert!(!sensitive.verify("abc"));
    assert!(!sensitive.verify(""));
    assert!(sensitive.sensitive());
    assert_ne!(
        serde_json::to_string(&Answer::new("same", false)).unwrap(),
        serde_json::to_string(&Answer::new("same", false)).unwrap(),
        "a random salt gives each stored answer its own digest"
    );

    let stored = serde_json::to_string(&sensitive).unwrap();
    assert!(!stored.contains("AbC"));
    assert!(!format!("{sensitive:?}").contains("hash"));

    let restored: Answer = serde_json::from_str(&stored).unwrap();
    assert!(restored.verify("AbC"));
}

#[test]
fn generated_debug_output_hides_the_solution() {
    let captcha = ImageCaptcha::new().preset("fixed", Options::default().fixed_answer("SeCrEt9"));
    let generated = captcha.generate("fixed").unwrap();

    assert!(!format!("{generated:?}").to_lowercase().contains("secret9"));
    assert!(!format!("{captcha:?}").to_lowercase().contains("secret9"));
}

#[test]
fn the_memory_store_checks_once_and_rejects_wrong_keys() {
    let captcha = ImageCaptcha::new().preset("fixed", Options::default().fixed_answer("k3y"));
    let store = MemoryStore::new();

    let issued = store.issue(&captcha, "fixed").unwrap();
    assert!(!issued.sensitive);
    assert_eq!(issued.key.len(), 40);
    assert!(issued.data_uri().starts_with("data:image/jpeg;base64,"));
    assert!(store.check(&issued.key, "K3Y"));
    assert!(!store.check(&issued.key, "k3y"), "a key works once");

    let second = store.issue(&captcha, "fixed").unwrap();
    assert!(!store.check(&second.key, "nope"));
    assert!(!store.check(&second.key, "k3y"), "a wrong attempt consumes the key");
    assert!(!store.check("unknown", "k3y"));
    assert!(store.is_empty());
}

#[test]
fn the_memory_store_expires_and_drops_old_entries() {
    let captcha = ImageCaptcha::new().preset("short", Options::default().fixed_answer("a1").expire(0));
    let store = MemoryStore::new();

    let issued = store.issue(&captcha, "short").unwrap();
    std::thread::sleep(Duration::from_millis(5));
    assert!(!store.check(&issued.key, "a1"));

    store.issue(&captcha, "short").unwrap();
    std::thread::sleep(Duration::from_millis(5));
    store.issue(&captcha, "short").unwrap();
    assert_eq!(store.len(), 1, "expired entries are dropped when a new one arrives");
}

#[test]
fn errors_are_typed() {
    let captcha = ImageCaptcha::new();

    assert!(matches!(captcha.generate("nope"), Err(ImageError::UnknownPreset(name)) if name == "nope"));

    let empty = ImageCaptcha::new().preset("empty", Options::default().characters(""));
    assert!(matches!(empty.generate("empty"), Err(ImageError::NoCharacters)));

    let huge = ImageCaptcha::new().preset("huge", Options::default().size(10_000, 10));
    assert!(matches!(huge.generate("huge"), Err(ImageError::Size { .. })));

    let flat = ImageCaptcha::new().preset("zero", Options::default().size(0, 10));
    assert!(matches!(flat.generate("zero"), Err(ImageError::Size { .. })));
}

#[test]
fn colours_parse_in_both_hex_forms() {
    assert_eq!(Color::parse("#28faef").unwrap(), Color::rgb(0x28, 0xfa, 0xef));
    assert_eq!(Color::parse("ff00ff").unwrap(), Color::rgb(255, 0, 255));
    assert_eq!(Color::parse("#f0a").unwrap(), Color::rgb(255, 0, 170));
    assert_eq!("#2c3e50".parse::<Color>().unwrap().to_hex(), "#2c3e50");
    assert!(Color::parse("blue").is_err());
    assert!(Color::parse("#12345").is_err());
    assert!(Color::parse("#12é456").is_err());
}

#[test]
fn custom_fonts_and_backgrounds_come_from_directories() {
    let fonts = scratch("fonts");
    std::fs::copy(
        concat!(env!("CARGO_MANIFEST_DIR"), "/assets/fonts/Asap-Bold.ttf"),
        fonts.join("only.ttf"),
    )
    .unwrap();
    std::fs::write(fonts.join("notes.txt"), "ignored").unwrap();

    let backgrounds = scratch("backgrounds");
    image::RgbImage::from_pixel(40, 20, image::Rgb([10, 200, 10]))
        .save(backgrounds.join("green.png"))
        .unwrap();

    let captcha = ImageCaptcha::new()
        .with_fonts_dir(&fonts)
        .unwrap()
        .with_backgrounds_dir(&backgrounds)
        .unwrap()
        .preset(
            "plain",
            Options::default().lines(0).format(ImageFormat::Png).fixed_answer("."),
        );
    let generated = captcha.generate("plain").unwrap();
    let decoded = image::load_from_memory(generated.image()).unwrap().to_rgb8();

    // The text is a single dot, so almost every pixel shows the green picture scaled up.
    assert_eq!(decoded.get_pixel(2, 2).0, [10, 200, 10]);

    std::fs::remove_dir_all(&fonts).unwrap();
    std::fs::remove_dir_all(&backgrounds).unwrap();
}

#[test]
fn bad_directories_are_reported() {
    let missing = std::env::temp_dir().join("laravel-captcha-does-not-exist");

    assert!(matches!(
        ImageCaptcha::new().with_fonts_dir(&missing),
        Err(ImageError::Directory { .. })
    ));
    assert!(matches!(
        ImageCaptcha::new().with_backgrounds_dir(&missing),
        Err(ImageError::Directory { .. })
    ));

    let empty = scratch("empty");
    assert!(matches!(
        ImageCaptcha::new().with_fonts_dir(&empty),
        Err(ImageError::Font(_))
    ));

    std::fs::write(empty.join("broken.png"), "not a png").unwrap();
    assert!(matches!(
        ImageCaptcha::new().with_backgrounds_dir(&empty),
        Err(ImageError::Background { .. })
    ));
    assert!(ImageCaptcha::new().with_font(b"nope".to_vec()).is_err());

    std::fs::remove_dir_all(&empty).unwrap();
}

#[test]
fn the_image_tag_escapes_and_ignores_src() {
    let tag = img_tag(
        "https://example.com/captcha/flat?abc",
        [
            ("class", "captcha \"big\""),
            ("src", "evil"),
            ("alt", "<x>"),
            ("on click", "x"),
        ],
    );

    assert_eq!(
        tag,
        "<img src=\"https://example.com/captcha/flat?abc\" class=\"captcha &quot;big&quot;\" alt=\"&lt;x&gt;\">"
    );
}

#[test]
fn the_cache_buster_keeps_an_existing_query() {
    let plain = with_cache_buster("/captcha/default");
    let query = with_cache_buster("/captcha/default?theme=dark");

    assert!(plain.starts_with("/captcha/default?") && plain.len() == "/captcha/default?".len() + 8);
    assert!(
        query.starts_with("/captcha/default?theme=dark&") && query.len() == "/captcha/default?theme=dark&".len() + 8
    );
    assert_ne!(with_cache_buster("/a"), with_cache_buster("/a"));
}
