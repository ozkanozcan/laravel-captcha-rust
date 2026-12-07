//! The Laravel Rust integration: config, provider, validation rule, middleware and templates.
#![cfg(feature = "laravel")]

use laravel::foundation::ApplicationBuilder;
use laravel::prelude::*;
use laravel::testing::prelude::*;
use laravel_captcha::{Captcha, CaptchaClient, CaptchaConfig, CaptchaServiceProvider, Driver, RequireCaptcha};
use serde_json::{Value, json};
use wiremock::matchers::{body_string_contains, method};
use wiremock::{Mock, MockServer, ResponseTemplate};

const SECRET: &str = "super-secret-value";

#[laravel::input]
#[validate(anyone)]
struct Login {
    #[validate(required, email)]
    email: String,
    #[serde(rename = "g-recaptcha-response")]
    #[validate(Captcha::new())]
    captcha: String,
}

#[laravel::input]
#[validate(anyone)]
struct Signup {
    #[serde(rename = "cf-turnstile-response")]
    #[validate(Captcha::action("signup").message("Prove you are human."))]
    captcha: String,
}

async fn login(Valid(form): Valid<Login>) -> String {
    format!("welcome {}", form.email)
}

async fn signup(Valid(_form): Valid<Signup>) -> &'static str {
    "signed up"
}

async fn contact() -> &'static str {
    "thanks"
}

fn configure(driver: &str, server: &MockServer) -> ApplicationBuilder {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_providers(|providers| {
            providers.add(CaptchaServiceProvider);
        })
        .with_routing(|routing, _| {
            routing.api(|route| {
                route.post("/login", login);
                route.post("/signup", signup);
                route
                    .post("/contact", contact)
                    .middleware(RequireCaptcha::new().action("contact"));
            });
        })
        .with_envs([
            ("CAPTCHA_DRIVER", driver.to_owned()),
            ("CAPTCHA_SITE_KEY", "site-key".to_owned()),
            ("CAPTCHA_SECRET", SECRET.to_owned()),
            ("CAPTCHA_VERIFY_URL", format!("{}/siteverify", server.uri())),
            ("CAPTCHA_TIMEOUT", "1".to_owned()),
        ])
}

async fn provider_says(server: &MockServer, body: Value) {
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(200).set_body_json(body))
        .mount(server)
        .await;
}

#[laravel::test]
async fn the_config_section_reads_the_environment() {
    let server = MockServer::start().await;
    let app = configure("recaptcha_v3", &server)
        .with_envs([
            ("CAPTCHA_SCORE_THRESHOLD", "0.8"),
            ("CAPTCHA_EXPECTED_ACTION", "login"),
            ("CAPTCHA_HOSTNAME", "example.com"),
            ("CAPTCHA_HOSTNAMES", " www.example.com, ,api.example.com "),
            ("CAPTCHA_SEND_IP", "false"),
            ("CAPTCHA_LANGUAGE", "tr"),
        ])
        .create();

    let section = app.config().section::<CaptchaConfig>().clone();
    let settings = section.settings();

    assert_eq!(settings.driver, Driver::RecaptchaV3);
    assert_eq!(settings.site_key, "site-key");
    assert!((settings.score_threshold - 0.8).abs() < f32::EPSILON);
    assert_eq!(settings.expected_action.as_deref(), Some("login"));
    assert_eq!(settings.hostname.as_deref(), Some("example.com"));
    assert_eq!(settings.hostnames, ["www.example.com", "api.example.com"]);
    assert!(!settings.send_ip);
    assert_eq!(settings.language.as_deref(), Some("tr"));
    assert_eq!(settings.timeout.as_secs(), 1);
    assert!(!format!("{section:?}").contains(SECRET));
}

#[laravel::test]
async fn the_config_section_has_defaults() {
    let app = Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_providers(|providers| {
            providers.add(CaptchaServiceProvider);
        })
        .create();

    let settings = app.config().section::<CaptchaConfig>().settings();

    assert_eq!(settings.driver, Driver::Recaptcha);
    assert!((settings.score_threshold - 0.5).abs() < f32::EPSILON);
    assert!(settings.send_ip);
    assert_eq!(settings.timeout.as_secs(), 10);
    assert!(settings.verify_url.is_none());
}

#[laravel::test]
async fn the_client_is_a_container_singleton() {
    let server = MockServer::start().await;
    let app = configure("turnstile", &server).create();

    let client = app.resolve::<CaptchaClient>().await;

    assert_eq!(client.driver(), Driver::Turnstile);
    assert!(!format!("{client:?}").contains(SECRET));
}

#[laravel::test]
async fn the_rule_accepts_a_valid_token_and_sends_the_remote_ip() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(body_string_contains("response=good"))
        .and(body_string_contains("remoteip="))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"success": true})))
        .expect(1)
        .mount(&server)
        .await;
    let app = configure("recaptcha", &server).create();

    app.post("/api/login")
        .json(json!({"email": "a@example.com", "g-recaptcha-response": "good"}))
        .await
        .assert_ok();
}

#[laravel::test]
async fn the_rule_rejects_a_failed_token_as_a_field_error() {
    let server = MockServer::start().await;
    provider_says(
        &server,
        json!({"success": false, "error-codes": ["invalid-input-response"]}),
    )
    .await;
    let app = configure("recaptcha", &server).create();

    app.post("/api/login")
        .json(json!({"email": "a@example.com", "g-recaptcha-response": "bad"}))
        .await
        .assert_status(422)
        .assert_invalid_messages(&[("g-recaptcha-response", "captcha verification failed")]);
}

#[laravel::test]
async fn the_configured_hostname_list_applies_to_the_rule() {
    for (host, status) in [("example.com", 200), ("www.example.com", 200), ("evil.example", 422)] {
        let server = MockServer::start().await;
        provider_says(&server, json!({"success": true, "hostname": host})).await;
        let app = configure("recaptcha", &server)
            .with_env("CAPTCHA_HOSTNAMES", "example.com,www.example.com")
            .create();

        app.post("/api/login")
            .json(json!({"email": "a@example.com", "g-recaptcha-response": "t"}))
            .await
            .assert_status(status);
    }
}

#[laravel::test]
async fn a_non_200_success_answer_is_a_provider_failure_not_a_pass() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(201).set_body_json(json!({"success": true})))
        .mount(&server)
        .await;
    let app = configure("recaptcha", &server).create();

    app.post("/api/login")
        .json(json!({"email": "a@example.com", "g-recaptcha-response": "t"}))
        .await
        .assert_status(503);
}

#[laravel::test]
async fn the_rule_rejects_a_missing_token_without_calling_the_provider() {
    let server = MockServer::start().await;
    provider_says(&server, json!({"success": true})).await;
    let app = configure("recaptcha", &server).create();

    app.post("/api/login")
        .json(json!({"email": "a@example.com", "g-recaptcha-response": ""}))
        .await
        .assert_status(422)
        .assert_invalid(&["g-recaptcha-response"]);

    assert!(server.received_requests().await.unwrap().is_empty());
}

#[laravel::test]
async fn the_rule_checks_the_action_and_uses_a_custom_message() {
    let server = MockServer::start().await;
    provider_says(&server, json!({"success": true, "action": "other"})).await;
    let app = configure("turnstile", &server).create();

    app.post("/api/signup")
        .json(json!({"cf-turnstile-response": "t"}))
        .await
        .assert_status(422)
        .assert_invalid_messages(&[("cf-turnstile-response", "Prove you are human.")]);

    let server = MockServer::start().await;
    provider_says(&server, json!({"success": true, "action": "signup"})).await;
    configure("turnstile", &server)
        .create()
        .post("/api/signup")
        .json(json!({"cf-turnstile-response": "t"}))
        .await
        .assert_ok();
}

#[laravel::test]
async fn a_wrong_secret_is_a_server_error_not_a_field_error() {
    let server = MockServer::start().await;
    provider_says(
        &server,
        json!({"success": false, "error-codes": ["invalid-input-secret"]}),
    )
    .await;
    let app = configure("recaptcha", &server).create();

    let response = app
        .post("/api/login")
        .json(json!({"email": "a@example.com", "g-recaptcha-response": "t"}))
        .await;

    response.assert_status(503);
    assert!(!response.text().contains(SECRET));
}

#[laravel::test]
async fn the_middleware_lets_a_valid_token_through_from_the_header() {
    let server = MockServer::start().await;
    provider_says(&server, json!({"success": true, "action": "contact"})).await;
    let app = configure("turnstile", &server).create();

    app.post("/api/contact")
        .header("x-captcha-token", "good")
        .json(json!({}))
        .await
        .assert_ok();
}

#[laravel::test]
async fn the_middleware_reads_the_providers_body_field() {
    let server = MockServer::start().await;
    provider_says(&server, json!({"success": true, "action": "contact"})).await;
    let app = configure("turnstile", &server).create();

    app.post("/api/contact")
        .json(json!({"cf-turnstile-response": "good"}))
        .await
        .assert_ok();

    let requests = server.received_requests().await.unwrap();
    assert!(String::from_utf8_lossy(&requests[0].body).contains("response=good"));
}

#[laravel::test]
async fn the_middleware_rejects_a_missing_token() {
    let server = MockServer::start().await;
    provider_says(&server, json!({"success": true})).await;
    let app = configure("turnstile", &server).create();

    app.post("/api/contact").json(json!({})).await.assert_status(422);

    assert!(server.received_requests().await.unwrap().is_empty());
}

#[laravel::test]
async fn the_middleware_rejects_a_low_v3_score() {
    let server = MockServer::start().await;
    provider_says(&server, json!({"success": true, "score": 0.2, "action": "contact"})).await;
    let app = configure("recaptcha_v3", &server).create();

    app.post("/api/contact")
        .json(json!({"g-recaptcha-response": "t"}))
        .await
        .assert_status(422);
}

#[laravel::test]
async fn the_middleware_rejects_a_failed_token_and_hides_the_secret() {
    let server = MockServer::start().await;
    provider_says(
        &server,
        json!({"success": false, "error-codes": ["timeout-or-duplicate"]}),
    )
    .await;
    let app = configure("turnstile", &server).create();

    let response = app
        .post("/api/contact")
        .header("x-captcha-token", "old")
        .json(json!({}))
        .await;

    response.assert_status(422);
    assert!(!response.text().contains(SECRET));
}

#[cfg(feature = "minijinja")]
#[laravel::test]
async fn templates_get_the_widget_and_script_functions() {
    let server = MockServer::start().await;
    let app = configure("hcaptcha", &server)
        .with_views(|views, _| {
            views.namespace("captcha_tests", "tests/views");
        })
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.get("/form", async || view("captcha_tests::form", data! {}));
            });
        })
        .create();

    app.get("/form")
        .await
        .assert_ok()
        .assert_see_html(r#"<div class="h-captcha" data-sitekey="site-key"></div>"#)
        .assert_see("https://js.hcaptcha.com/1/api.js");
}

#[laravel::test]
async fn the_frameworks_http_fake_intercepts_siteverify() {
    // No `CAPTCHA_VERIFY_URL`: the real Turnstile endpoint is what the fake must answer.
    let app = Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_providers(|providers| {
            providers.add(CaptchaServiceProvider);
        })
        .with_routing(|routing, _| {
            routing.api(|route| {
                route.post("/signup", signup);
            });
        })
        .with_envs([
            ("CAPTCHA_DRIVER", "turnstile"),
            ("CAPTCHA_SITE_KEY", "1x00000000000000000000AA"),
            ("CAPTCHA_SECRET", SECRET),
        ])
        .create();

    app.scope(async || {
        let http = laravel::http::client::fake().with(
            "challenges.cloudflare.com/turnstile/v0/siteverify",
            laravel::http::client::response().json(json!({"success": true, "action": "signup"})),
        );

        app.post("/api/signup")
            .json(json!({"cf-turnstile-response": "faked-token"}))
            .await
            .assert_ok();

        http.assert_sent_count(1);
        http.assert_sent(|request| {
            let body = String::from_utf8_lossy(request.body()).into_owned();

            body.contains("response=faked-token") && body.contains(&format!("secret={SECRET}"))
        });
    })
    .await;
}

#[laravel::test]
async fn a_faked_rejection_is_a_field_error() {
    let app = Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_providers(|providers| {
            providers.add(CaptchaServiceProvider);
        })
        .with_routing(|routing, _| {
            routing.api(|route| {
                route.post("/signup", signup);
            });
        })
        .with_envs([
            ("CAPTCHA_DRIVER", "turnstile"),
            ("CAPTCHA_SITE_KEY", "site"),
            ("CAPTCHA_SECRET", SECRET),
        ])
        .create();

    app.scope(async || {
        let _http = laravel::http::client::fake().with(
            "challenges.cloudflare.com/turnstile/v0/siteverify",
            laravel::http::client::response()
                .json(json!({"success": false, "error-codes": ["invalid-input-response"]})),
        );

        app.post("/api/signup")
            .json(json!({"cf-turnstile-response": "bad"}))
            .await
            .assert_status(422);
    })
    .await;
}

#[laravel::test]
async fn without_keys_verification_fails_with_a_clear_server_error() {
    let app = Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_providers(|providers| {
            providers.add(CaptchaServiceProvider);
        })
        .with_routing(|routing, _| {
            routing.api(|route| {
                route.post("/signup", signup);
            });
        })
        .create();

    app.scope(async || {
        let http = laravel::http::client::fake();

        app.post("/api/signup")
            .json(json!({"cf-turnstile-response": "anything"}))
            .await
            .assert_status(500);
        http.assert_nothing_sent();
    })
    .await;

    let client = app.resolve::<CaptchaClient>().await;
    let error = client.verify("anything", None).await.unwrap_err();

    assert!(matches!(error, laravel_captcha::Error::NotConfigured));
    assert!(error.to_string().contains("CAPTCHA_SECRET"));
    assert!(!error.is_verification_failure());
}
