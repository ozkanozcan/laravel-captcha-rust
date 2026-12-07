//! The framework-independent client against a mock siteverify endpoint.

use std::net::IpAddr;
use std::time::Duration;

use laravel_captcha::{CaptchaClient, Check, Driver, Error, ErrorCode, Settings};
use serde_json::{Value, json};
use wiremock::matchers::{body_string_contains, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const SECRET: &str = "super-secret-value";

async fn client(driver: Driver, server: &MockServer) -> CaptchaClient {
    let settings = Settings::new(driver, "site-key", SECRET)
        .verify_url(format!("{}/siteverify", server.uri()))
        .timeouts(Duration::from_millis(400), Duration::from_millis(400));

    CaptchaClient::new(settings).expect("client")
}

fn answer(body: Value) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(body)
}

async fn mount(server: &MockServer, body: Value) {
    Mock::given(method("POST"))
        .and(path("/siteverify"))
        .respond_with(answer(body))
        .mount(server)
        .await;
}

#[tokio::test]
async fn recaptcha_v2_success_sends_secret_response_and_ip() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/siteverify"))
        .and(body_string_contains("secret=super-secret-value"))
        .and(body_string_contains("response=tok123"))
        .and(body_string_contains("remoteip=203.0.113.7"))
        .respond_with(answer(
            json!({"success": true, "hostname": "example.com", "challenge_ts": "2026-12-02T10:00:00Z"}),
        ))
        .expect(1)
        .mount(&server)
        .await;

    let ip: IpAddr = "203.0.113.7".parse().unwrap();
    let verification = client(Driver::Recaptcha, &server)
        .await
        .verify("tok123", Some(ip))
        .await
        .unwrap();

    assert_eq!(verification.hostname.as_deref(), Some("example.com"));
    assert_eq!(verification.score, None);
}

#[tokio::test]
async fn the_ip_is_not_sent_when_disabled() {
    let server = MockServer::start().await;
    mount(&server, json!({"success": true})).await;

    let settings = Settings::new(Driver::Recaptcha, "k", SECRET)
        .verify_url(format!("{}/siteverify", server.uri()))
        .send_ip(false);
    let client = CaptchaClient::new(settings).unwrap();
    client.verify("t", Some("203.0.113.7".parse().unwrap())).await.unwrap();

    let requests = server.received_requests().await.unwrap();
    assert!(!String::from_utf8_lossy(&requests[0].body).contains("remoteip"));
}

#[tokio::test]
async fn recaptcha_failure_codes_are_typed() {
    let server = MockServer::start().await;
    mount(
        &server,
        json!({"success": false, "error-codes": ["timeout-or-duplicate", "mystery"]}),
    )
    .await;

    let error = client(Driver::Recaptcha, &server)
        .await
        .verify("t", None)
        .await
        .unwrap_err();

    assert_eq!(
        error.codes(),
        [ErrorCode::TimeoutOrDuplicate, ErrorCode::Other("mystery".into())]
    );
    assert!(error.is_verification_failure());
    assert_eq!(
        error.to_string(),
        "Captcha verification failed: timeout-or-duplicate, mystery"
    );
}

#[tokio::test]
async fn a_bad_secret_is_not_the_visitors_fault() {
    let server = MockServer::start().await;
    mount(
        &server,
        json!({"success": false, "error-codes": ["invalid-input-secret"]}),
    )
    .await;

    let error = client(Driver::Recaptcha, &server)
        .await
        .verify("t", None)
        .await
        .unwrap_err();

    assert_eq!(error.codes(), [ErrorCode::InvalidInputSecret]);
    assert!(!error.is_verification_failure());
}

#[tokio::test]
async fn an_empty_token_never_reaches_the_provider() {
    let server = MockServer::start().await;
    mount(&server, json!({"success": true})).await;

    let error = client(Driver::Recaptcha, &server)
        .await
        .verify("  ", None)
        .await
        .unwrap_err();

    assert!(matches!(error, Error::MissingToken));
    assert!(server.received_requests().await.unwrap().is_empty());
}

#[tokio::test]
async fn a_missing_secret_is_a_config_error() {
    let server = MockServer::start().await;
    let settings = Settings::new(Driver::Recaptcha, "k", "").verify_url(format!("{}/siteverify", server.uri()));

    let error = CaptchaClient::new(settings)
        .unwrap()
        .verify("t", None)
        .await
        .unwrap_err();

    assert!(matches!(error, Error::NotConfigured));
}

#[tokio::test]
async fn v3_high_score_passes_and_low_score_fails() {
    let server = MockServer::start().await;
    mount(
        &server,
        json!({"success": true, "score": 0.9, "action": "login", "hostname": "example.com"}),
    )
    .await;
    let verification = client(Driver::RecaptchaV3, &server)
        .await
        .verify("t", None)
        .await
        .unwrap();
    assert_eq!(verification.score, Some(0.9));
    assert_eq!(verification.action.as_deref(), Some("login"));

    let low = MockServer::start().await;
    mount(&low, json!({"success": true, "score": 0.1, "action": "login"})).await;
    let error = client(Driver::RecaptchaV3, &low)
        .await
        .verify("t", None)
        .await
        .unwrap_err();

    assert!(
        matches!(error, Error::LowScore { score, threshold } if score < 0.2 && (threshold - 0.5).abs() < f32::EPSILON)
    );
    assert!(error.is_verification_failure());
}

#[tokio::test]
async fn v3_threshold_can_be_overridden_per_check() {
    let server = MockServer::start().await;
    mount(&server, json!({"success": true, "score": 0.6})).await;
    let client = client(Driver::RecaptchaV3, &server).await;

    client.verify("t", None).await.unwrap();
    let error = client.check(Check::new("t").min_score(0.8)).await.unwrap_err();

    assert!(matches!(error, Error::LowScore { .. }));
}

#[tokio::test]
async fn v3_without_a_score_is_rejected() {
    let server = MockServer::start().await;
    mount(&server, json!({"success": true})).await;

    let error = client(Driver::RecaptchaV3, &server)
        .await
        .verify("t", None)
        .await
        .unwrap_err();

    assert!(matches!(error, Error::MissingScore));
}

#[tokio::test]
async fn v3_expected_action_is_checked() {
    let server = MockServer::start().await;
    mount(&server, json!({"success": true, "score": 0.9, "action": "signup"})).await;
    let client = client(Driver::RecaptchaV3, &server).await;

    client.check(Check::new("t").action("signup")).await.unwrap();
    let error = client.check(Check::new("t").action("login")).await.unwrap_err();

    assert!(
        matches!(&error, Error::ActionMismatch { expected, actual } if expected == "login" && actual.as_deref() == Some("signup"))
    );
}

#[tokio::test]
async fn the_expected_hostname_is_checked_case_insensitively() {
    let server = MockServer::start().await;
    mount(&server, json!({"success": true, "hostname": "Example.COM"})).await;
    let client = client(Driver::Recaptcha, &server).await;

    client.check(Check::new("t").hostname("example.com")).await.unwrap();
    let error = client.check(Check::new("t").hostname("other.test")).await.unwrap_err();

    assert!(matches!(error, Error::HostnameMismatch { .. }));
}

#[tokio::test]
async fn turnstile_success_and_codes() {
    let server = MockServer::start().await;
    mount(&server, json!({"success": true, "hostname": "example.com", "action": "contact", "challenge_ts": "2026-12-02T10:00:00Z"})).await;
    let client = client(Driver::Turnstile, &server).await;

    let verification = client.check(Check::new("t").action("contact")).await.unwrap();
    assert_eq!(verification.action.as_deref(), Some("contact"));
    assert!(matches!(
        client.check(Check::new("t").action("other")).await,
        Err(Error::ActionMismatch { .. })
    ));

    let failing = MockServer::start().await;
    mount(
        &failing,
        json!({"success": false, "error-codes": ["invalid-input-response"]}),
    )
    .await;
    let error = self::client(Driver::Turnstile, &failing)
        .await
        .verify("t", None)
        .await
        .unwrap_err();
    assert_eq!(error.codes(), [ErrorCode::InvalidInputResponse]);

    let internal = MockServer::start().await;
    mount(&internal, json!({"success": false, "error-codes": ["internal-error"]})).await;
    let error = self::client(Driver::Turnstile, &internal)
        .await
        .verify("t", None)
        .await
        .unwrap_err();
    assert!(!error.is_verification_failure());
}

#[tokio::test]
async fn hcaptcha_sends_the_site_key_and_maps_its_codes() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(body_string_contains("sitekey=site-key"))
        .respond_with(answer(
            json!({"success": false, "error-codes": ["already-seen-response", "sitekey-secret-mismatch"]}),
        ))
        .mount(&server)
        .await;

    let error = client(Driver::Hcaptcha, &server)
        .await
        .verify("t", None)
        .await
        .unwrap_err();

    assert_eq!(
        error.codes(),
        [ErrorCode::AlreadySeenResponse, ErrorCode::SitekeySecretMismatch]
    );
    assert!(!error.is_verification_failure());

    let ok = MockServer::start().await;
    mount(&ok, json!({"success": true, "hostname": "example.com"})).await;
    client(Driver::Hcaptcha, &ok).await.verify("t", None).await.unwrap();
}

async fn client_with(server: &MockServer, configure: impl FnOnce(Settings) -> Settings) -> CaptchaClient {
    let settings = Settings::new(Driver::Turnstile, "site-key", SECRET)
        .verify_url(format!("{}/siteverify", server.uri()))
        .timeouts(Duration::from_millis(400), Duration::from_millis(400));

    CaptchaClient::new(configure(settings)).expect("client")
}

#[tokio::test]
async fn any_hostname_on_the_allow_list_passes() {
    let server = MockServer::start().await;
    let client = client_with(&server, |s| s.hostnames(["example.com", "www.example.com"])).await;

    for host in ["example.com", "WWW.Example.com.", "www.example.com"] {
        server.reset().await;
        mount(&server, json!({"success": true, "hostname": host})).await;
        client.verify("t", None).await.unwrap();
    }
}

#[tokio::test]
async fn a_hostname_outside_the_allow_list_fails() {
    let server = MockServer::start().await;
    let client = client_with(&server, |s| s.hostnames(["example.com", "www.example.com"])).await;

    for body in [
        json!({"success": true, "hostname": "evil.example"}),
        json!({"success": true, "hostname": "notexample.com"}),
        json!({"success": true}),
    ] {
        server.reset().await;
        mount(&server, body).await;
        let error = client.verify("t", None).await.unwrap_err();

        assert!(
            matches!(&error, Error::HostnameMismatch { expected, .. } if expected == "example.com, www.example.com")
        );
        assert!(error.is_verification_failure());
    }
}

#[tokio::test]
async fn the_single_hostname_and_the_list_combine() {
    let server = MockServer::start().await;
    mount(&server, json!({"success": true, "hostname": "www.example.com"})).await;

    let both = client_with(&server, |s| s.hostname("example.com").hostnames(["www.example.com"])).await;
    both.verify("t", None).await.unwrap();

    let single = client_with(&server, |s| s.hostname("example.com")).await;
    assert!(matches!(
        single.verify("t", None).await.unwrap_err(),
        Error::HostnameMismatch { .. }
    ));

    // Blank entries never turn the check into "match anything" or "match nothing".
    let blank = client_with(&server, |s| s.hostnames(["", "  "])).await;
    blank.verify("t", None).await.unwrap();
}

#[tokio::test]
async fn a_check_can_override_the_configured_hostnames() {
    let server = MockServer::start().await;
    mount(&server, json!({"success": true, "hostname": "other.test"})).await;
    let client = client_with(&server, |s| s.hostnames(["example.com"])).await;

    assert!(client.verify("t", None).await.is_err());
    client
        .check(Check::new("t").hostnames(["a.test", "other.test"]))
        .await
        .unwrap();
    assert!(client.check(Check::new("t").hostnames(["a.test"])).await.is_err());
}

#[tokio::test]
async fn only_http_200_counts_as_a_verification() {
    let server = MockServer::start().await;
    let client = client(Driver::Turnstile, &server).await;

    for status in [201_u16, 202, 204, 206] {
        server.reset().await;
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(status).set_body_json(json!({"success": true})))
            .mount(&server)
            .await;

        let error = client.verify("t", None).await.unwrap_err();
        assert!(matches!(error, Error::InvalidResponse(_)), "status {status}");
        assert!(!error.is_verification_failure());
    }

    server.reset().await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(204))
        .mount(&server)
        .await;
    assert!(matches!(
        client.verify("t", None).await.unwrap_err(),
        Error::InvalidResponse(_)
    ));

    server.reset().await;
    mount(&server, json!({"success": true})).await;
    client.verify("t", None).await.unwrap();
}

#[tokio::test]
async fn a_slow_provider_times_out() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(answer(json!({"success": true})).set_delay(Duration::from_secs(3)))
        .mount(&server)
        .await;

    let error = client(Driver::Recaptcha, &server)
        .await
        .verify("t", None)
        .await
        .unwrap_err();

    assert!(matches!(error, Error::Timeout));
    assert!(!error.is_verification_failure());
}

#[tokio::test]
async fn a_non_json_answer_is_an_invalid_response() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(502).set_body_string("<html>bad gateway</html>"))
        .mount(&server)
        .await;

    let error = client(Driver::Recaptcha, &server)
        .await
        .verify("t", None)
        .await
        .unwrap_err();

    assert!(matches!(error, Error::InvalidResponse(_)));
}

#[tokio::test]
async fn a_connection_failure_is_an_http_error_without_the_secret() {
    let settings = Settings::new(Driver::Recaptcha, "k", SECRET).verify_url("http://127.0.0.1:1/siteverify");

    let error = CaptchaClient::new(settings)
        .unwrap()
        .verify("t", None)
        .await
        .unwrap_err();

    assert!(matches!(error, Error::Http(_) | Error::Timeout));
    assert!(!format!("{error} {error:?}").contains(SECRET));
}

#[test]
fn the_secret_is_redacted_from_debug_output() {
    let settings = Settings::new(Driver::Recaptcha, "k", SECRET);
    let client = CaptchaClient::new(settings.clone()).unwrap();

    assert!(!format!("{settings:?}").contains(SECRET));
    assert!(!format!("{client:?}").contains(SECRET));
}

#[test]
fn drivers_parse_from_config_values() {
    assert_eq!("recaptcha_v3".parse::<Driver>().unwrap(), Driver::RecaptchaV3);
    assert_eq!("Turnstile".parse::<Driver>().unwrap(), Driver::Turnstile);
    assert_eq!("hcaptcha".parse::<Driver>().unwrap(), Driver::Hcaptcha);
    assert!("nope".parse::<Driver>().is_err());
    assert_eq!(Driver::Hcaptcha.response_field(), "h-captcha-response");
}

#[test]
fn widgets_render_for_every_driver() {
    let render = |driver, action| {
        let settings = Settings::new(driver, "KEY\"<", "s");
        CaptchaClient::new(settings).unwrap().widget(action)
    };

    assert!(render(Driver::Recaptcha, None).contains(r#"class="g-recaptcha" data-sitekey="KEY&quot;&lt;""#));
    assert!(render(Driver::Hcaptcha, None).contains("h-captcha"));
    assert!(render(Driver::Turnstile, Some("login")).contains(r#"data-action="login""#));
    let v3 = render(Driver::RecaptchaV3, Some("log'in</script>"));
    assert!(v3.contains("name=\"g-recaptcha-response\""));
    assert!(v3.contains("action:'login/script'"));

    let script = |driver| {
        CaptchaClient::new(Settings::new(driver, "K3Y", "s"))
            .unwrap()
            .script_tag()
    };
    assert!(script(Driver::RecaptchaV3).contains("api.js?render=K3Y"));
    assert!(script(Driver::Turnstile).contains("challenges.cloudflare.com/turnstile/v0/api.js"));
    assert!(script(Driver::Hcaptcha).contains("js.hcaptcha.com/1/api.js"));
    assert!(script(Driver::Recaptcha).contains("www.google.com/recaptcha/api.js"));
}
