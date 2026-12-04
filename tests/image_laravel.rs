//! The image captcha through the Laravel Rust integration: routes, session and cache storage, rules, helpers.
#![cfg(all(feature = "laravel", feature = "image"))]

use base64::Engine as _;
use laravel::foundation::ApplicationBuilder;
use laravel::prelude::*;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel_captcha::image::{ImageCaptcha, Options};
use laravel_captcha::{
    CaptchaImage, CaptchaImageApi, CaptchaServiceProvider, ImageCaptchaConfig, captcha_api_check, captcha_check,
};
use serde_json::{Value, json};

const ANSWER: &str = "x7k2";

#[laravel::input]
#[validate(anyone)]
struct Register {
    #[validate(required, email)]
    email: String,
    #[validate(CaptchaImage::new())]
    captcha: String,
}

#[laravel::input]
#[validate(anyone)]
struct Custom {
    #[validate(CaptchaImage::new().message("Type the picture."))]
    captcha: String,
}

#[laravel::input]
#[validate(anyone)]
struct ApiRegister {
    #[validate(CaptchaImageApi::key_field("captcha_key"))]
    captcha: String,
    captcha_key: String,
}

async fn register(Valid(form): Valid<Register>) -> String {
    format!("welcome {}", form.email)
}

async fn custom(Valid(_form): Valid<Custom>) -> &'static str {
    "ok"
}

async fn api_register(Valid(_form): Valid<ApiRegister>) -> &'static str {
    "api ok"
}

async fn session_rule_without_session(Valid(_form): Valid<Custom>) -> &'static str {
    "unreachable"
}

#[laravel::query]
struct Value1 {
    captcha: String,
}

async fn manual_check(Query(query): Query<Value1>) -> &'static str {
    if captcha_check(&query.captcha) { "yes" } else { "no" }
}

#[laravel::query]
struct ApiPair {
    captcha: String,
    key: String,
}

async fn manual_api_check(Query(query): Query<ApiPair>) -> laravel::Result<&'static str> {
    Ok(if captcha_api_check(&query.captcha, &query.key).await? {
        "yes"
    } else {
        "no"
    })
}

fn configure() -> ApplicationBuilder {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_providers(|providers| {
            providers.add(CaptchaServiceProvider);
        })
        .with_services(|app| {
            app.singleton(async |_| {
                Ok(ImageCaptcha::new()
                    .preset("default", Options::preset_default().fixed_answer(ANSWER))
                    .preset("cs", Options::preset_mini().sensitive(true).fixed_answer("AbC")))
            });
        })
        .with_views(|views, _| {
            views.namespace("captcha_tests", "tests/views");
        })
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.post("/register", register);
                route.post("/custom", custom);
                route.get("/check", manual_check);
                route.get("/check-api", manual_api_check);
                route.get("/form", async || view("captcha_tests::image", data! {}));
            });
            routing.api(|route| {
                route.post("/register", api_register);
                route.post("/no-session", session_rule_without_session);
            });
        })
}

fn app() -> Application {
    configure().create()
}

async fn solve(app: &Application, preset: &str) -> TestResponse {
    app.get(format!("/captcha/{preset}")).await
}

#[laravel::test(app = app)]
async fn the_image_route_sends_a_jpeg_and_starts_the_session(app: Application) {
    let response = solve(&app, "default").await;

    response
        .assert_ok()
        .assert_header("content-type", "image/jpeg")
        .assert_header("content-disposition", "inline; filename=\"image.jpg\"")
        .assert_header_contains("cache-control", "no-store")
        .assert_session_present("captcha")
        .assert_cookie_present("laravel_session");

    // The body is a JPEG: its first bytes are not valid text, so they come back replaced.
    assert!(response.text().starts_with('\u{fffd}'));
    assert!(response.text().len() > 1000);
}

fn decode(data_uri: &str) -> image::DynamicImage {
    let encoded = data_uri.strip_prefix("data:image/jpeg;base64,").unwrap();

    image::load_from_memory(&base64::engine::general_purpose::STANDARD.decode(encoded).unwrap()).unwrap()
}

#[laravel::test(app = app)]
async fn the_route_without_a_preset_uses_the_default(app: Application) {
    let response = app.get("/captcha").await;

    response.assert_ok().assert_header("content-type", "image/jpeg");
}

#[laravel::test(app = app)]
async fn presets_have_their_own_size_and_unknown_ones_are_404(app: Application) {
    let mini: Value = app.get("/captcha/api/cs").await.json();
    let default: Value = app.get("/captcha/api/default").await.json();

    assert_eq!(decode(mini["img"].as_str().unwrap()).width(), 60);
    assert_eq!(decode(default["img"].as_str().unwrap()).width(), 345);
    solve(&app, "nope").await.assert_status(404);
    app.get("/captcha/api/nope").await.assert_status(404);
}

#[laravel::test(app = app)]
async fn the_page_flow_accepts_the_right_answer_once(app: Application) {
    let image = solve(&app, "default").await;

    app.post("/register")
        .with_cookies_from(&image)
        .form([("email", "a@example.com"), ("captcha", "X7K2")])
        .await
        .assert_ok()
        .assert_see("welcome a@example.com");
}

#[laravel::test(app = app)]
async fn a_wrong_answer_is_a_field_error_and_burns_the_image(app: Application) {
    let image = solve(&app, "default").await;

    app.post("/register")
        .with_cookies_from(&image)
        .form([("email", "a@example.com"), ("captcha", "wrong")])
        .await
        .assert_invalid_messages(&[("captcha", "The captcha is incorrect.")]);

    // Even the right answer fails now: every image can be tried once.
    app.post("/register")
        .with_cookies_from(&image)
        .form([("email", "a@example.com"), ("captcha", ANSWER)])
        .await
        .assert_invalid(&["captcha"]);
}

#[laravel::test(app = app)]
async fn a_missing_image_or_answer_fails(app: Application) {
    app.post("/register")
        .form([("email", "a@example.com"), ("captcha", ANSWER)])
        .await
        .assert_invalid(&["captcha"]);

    let image = solve(&app, "default").await;

    app.post("/register")
        .with_cookies_from(&image)
        .form([("email", "a@example.com"), ("captcha", "")])
        .await
        .assert_invalid(&["captcha"]);
}

#[laravel::test(app = app)]
async fn case_sensitive_presets_keep_the_case(app: Application) {
    let image = solve(&app, "cs").await;

    app.post("/custom")
        .with_cookies_from(&image)
        .form([("captcha", "abc")])
        .await
        .assert_invalid_messages(&[("captcha", "Type the picture.")]);

    let image = solve(&app, "cs").await;

    app.post("/custom")
        .with_cookies_from(&image)
        .form([("captcha", "AbC")])
        .await
        .assert_ok();
}

#[laravel::test(app = app)]
async fn another_visitors_session_does_not_pass(app: Application) {
    let mine = solve(&app, "default").await;
    let theirs = solve(&app, "default").await;

    app.post("/register")
        .with_cookies_from(&mine)
        .form([("email", "a@example.com"), ("captcha", ANSWER)])
        .await
        .assert_ok();
    app.post("/register")
        .with_cookies_from(&mine)
        .form([("email", "a@example.com"), ("captcha", ANSWER)])
        .await
        .assert_invalid(&["captcha"]);
    app.post("/register")
        .with_cookies_from(&theirs)
        .form([("email", "a@example.com"), ("captcha", ANSWER)])
        .await
        .assert_ok();
}

#[laravel::test(app = app)]
async fn the_answer_expires(app: Application) {
    let image = solve(&app, "default").await;

    app.travel(61.seconds());

    app.post("/register")
        .with_cookies_from(&image)
        .form([("email", "a@example.com"), ("captcha", ANSWER)])
        .await
        .assert_invalid(&["captcha"]);
}

#[laravel::test(app = app)]
async fn the_check_function_works_in_a_handler(app: Application) {
    let image = solve(&app, "default").await;

    app.get("/check?captcha=nope")
        .with_cookies_from(&image)
        .await
        .assert_see("no");

    let image = solve(&app, "default").await;
    app.get("/check?captcha=x7k2")
        .with_cookies_from(&image)
        .await
        .assert_see("yes");
    app.get("/check?captcha=")
        .with_cookies_from(&image)
        .await
        .assert_see("no");
}

#[laravel::test(app = app)]
async fn the_api_route_returns_the_key_and_a_data_uri(app: Application) {
    let response = app.get("/captcha/api/cs").await;

    response.assert_ok().assert_header_contains("cache-control", "no-store");

    let body: Value = response.json();

    assert_eq!(body["sensitive"], json!(true));
    assert_eq!(body["key"].as_str().unwrap().len(), 40);
    assert!(body["img"].as_str().unwrap().starts_with("data:image/jpeg;base64,"));

    let default: Value = app.get("/captcha/api").await.json();

    assert_eq!(default["sensitive"], json!(false));
}

#[laravel::test(app = app)]
async fn the_api_rule_accepts_the_key_with_the_right_answer_once(app: Application) {
    let body: Value = app.get("/captcha/api").await.json();
    let key = body["key"].as_str().unwrap();

    app.post("/api/register")
        .json(json!({"captcha": "X7K2", "captcha_key": key}))
        .await
        .assert_ok()
        .assert_see("api ok");
    app.post("/api/register")
        .json(json!({"captcha": ANSWER, "captcha_key": key}))
        .await
        .assert_invalid(&["captcha"]);
}

#[laravel::test(app = app)]
async fn the_api_rule_rejects_wrong_answers_and_keys(app: Application) {
    let body: Value = app.get("/captcha/api").await.json();
    let key = body["key"].as_str().unwrap();

    app.post("/api/register")
        .json(json!({"captcha": "wrong", "captcha_key": key}))
        .await
        .assert_invalid_messages(&[("captcha", "The captcha is incorrect.")]);
    app.post("/api/register")
        .json(json!({"captcha": ANSWER, "captcha_key": key}))
        .await
        .assert_invalid(&["captcha"]);
    app.post("/api/register")
        .json(json!({"captcha": ANSWER, "captcha_key": "made-up"}))
        .await
        .assert_invalid(&["captcha"]);
    app.post("/api/register")
        .json(json!({"captcha": ANSWER, "captcha_key": ""}))
        .await
        .assert_invalid(&["captcha"]);
    app.post("/api/register")
        .json(json!({"captcha": "", "captcha_key": key}))
        .await
        .assert_invalid(&["captcha"]);
}

#[laravel::test(app = app)]
async fn the_api_answer_expires(app: Application) {
    let body: Value = app.get("/captcha/api").await.json();
    let key = body["key"].as_str().unwrap();

    app.travel(61.seconds());

    app.post("/api/register")
        .json(json!({"captcha": ANSWER, "captcha_key": key}))
        .await
        .assert_invalid(&["captcha"]);
}

#[laravel::test(app = app)]
async fn the_api_check_function_works_in_a_handler(app: Application) {
    let body: Value = app.get("/captcha/api").await.json();
    let key = body["key"].as_str().unwrap();

    app.get(format!("/check-api?captcha=x7k2&key={key}"))
        .await
        .assert_see("yes");
    app.get(format!("/check-api?captcha=x7k2&key={key}"))
        .await
        .assert_see("no");
}

#[laravel::test(app = app)]
async fn the_session_rule_on_a_route_without_a_session_is_a_server_error(app: Application) {
    app.post("/api/no-session")
        .json(json!({"captcha": ANSWER}))
        .await
        .assert_status(500);
}

#[laravel::test(app = app)]
async fn templates_get_the_src_and_img_helpers(app: Application) {
    let page = app.get("/form").await;

    page.assert_ok();

    let html = page.text();

    assert!(html.contains("<img src=\"http://localhost/captcha/flat?"), "{html}");
    assert!(html.contains("class=\"captcha\""), "{html}");
    assert!(html.contains("alt=\"a &quot;b&quot;\""), "{html}");
    assert!(html.contains("<img src=\"http://localhost/captcha/default?"), "{html}");
    assert!(html.contains("|http://localhost/captcha/mini?"), "{html}");
}

#[laravel::test]
async fn the_config_section_reads_the_environment() {
    let app = configure()
        .with_envs([
            ("CAPTCHA_IMAGE_ROUTE", "/verify/"),
            ("CAPTCHA_IMAGE_CHARACTERS", "abc"),
            ("CAPTCHA_IMAGE_FORMAT", "png"),
            ("CAPTCHA_IMAGE_EXPIRE", "30"),
        ])
        .create();
    let section = app.config().section::<ImageCaptchaConfig>().clone();

    assert!(!section.disable);
    assert_eq!(section.prefix(), "verify");
    assert_eq!(section.characters.as_deref(), Some("abc"));
    assert_eq!(section.expire, Some(30));

    let built = section.build().unwrap();
    let generated = built.generate("default").unwrap();

    assert_eq!(generated.mime(), "image/png");
    assert_eq!(generated.expires_in(), 30);
    assert!(generated.solution().chars().all(|character| "abc".contains(character)));
}

#[laravel::test]
async fn the_config_section_has_defaults() {
    let app = Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_providers(|providers| {
            providers.add(CaptchaServiceProvider);
        })
        .create();
    let section = app.config().section::<ImageCaptchaConfig>().clone();

    assert!(!section.disable);
    assert_eq!(section.prefix(), "captcha");
    assert_eq!(section.format, "jpeg");
    assert!(section.expire.is_none());
    assert!(!format!("{section:?}").is_empty());

    let captcha = app.resolve::<ImageCaptcha>().await;

    assert_eq!(captcha.presets().names().count(), 5);
}

#[laravel::test]
async fn a_bad_format_is_a_configuration_error() {
    let app = configure().with_env("CAPTCHA_IMAGE_FORMAT", "gif").create();

    assert!(app.config().section::<ImageCaptchaConfig>().build().is_err());
}

#[laravel::test]
async fn the_route_prefix_is_configurable() {
    let app = configure()
        .with_env("CAPTCHA_IMAGE_ROUTE", "verify")
        .with_env("CAPTCHA_IMAGE_FORMAT", "png")
        .create();

    // The test application replaces the generator, so the format applies to the preset it builds.
    app.get("/verify/cs").await.assert_ok();
    app.get("/verify/api/cs").await.assert_ok();
    app.get("/captcha/cs").await.assert_status(404);
}

#[laravel::test]
async fn disabling_the_image_captcha_removes_the_routes_and_passes_the_rules() {
    let app = configure().with_env("CAPTCHA_IMAGE_DISABLE", "true").create();

    app.get("/captcha/default").await.assert_status(404);
    app.get("/captcha/api/default").await.assert_status(404);
    app.post("/register")
        .form([("email", "a@example.com"), ("captcha", "anything")])
        .await
        .assert_ok();
    app.post("/api/register")
        .json(json!({"captcha": "anything", "captcha_key": "x"}))
        .await
        .assert_ok();
    app.get("/check?captcha=x").await.assert_see("yes");
}
