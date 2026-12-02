# laravel-captcha

> Part of **OzSuite**, open-source packages for Laravel Rust by Özkan Özcan. A community package, not an official Laravel package. See [all OzSuite packages](https://github.com/ozkanozcan/laravel-rust-packages).

Captcha verification for [Laravel Rust](https://laravel.com/rust): Google reCAPTCHA v2 and v3, Cloudflare Turnstile and
hCaptcha behind one config switch, with a validation rule, a middleware and a template helper. It is the Rust
counterpart of [`anhskohbo/no-captcha`](https://github.com/anhskohbo/no-captcha) and
[`ryangjchandler/laravel-cloudflare-turnstile`](https://github.com/ryangjchandler/laravel-cloudflare-turnstile).

> **Beta notice.** Laravel Rust (`laravel-rust` 0.1.x) is pre-1.0 and its API may change. All framework code lives in
> the `integration` module behind the `laravel` feature, so a framework change only touches that layer. The verification
> client does not depend on the framework.

## Installation

```shell
cargo add laravel-captcha
```

Without the framework (client only):

```shell
cargo add laravel-captcha --no-default-features
```

## Register the provider

Laravel Rust has no package auto-discovery. Add the provider in `src/app.rs`:

```rust
use laravel::Application;
use laravel_captcha::CaptchaServiceProvider;

Application::configure().with_providers(|providers| {
    providers.add(CaptchaServiceProvider);
})
```

It registers the `captcha` config section, a `CaptchaClient` singleton, the template functions, and a small global
middleware that remembers the visitor's IP so validation rules can send it to the provider (turn off with
`CAPTCHA_SEND_IP=false`).

## Configuration

| Variable | Default | Meaning |
| --- | --- | --- |
| `CAPTCHA_DRIVER` | `recaptcha` | `recaptcha` (v2), `recaptcha_v3`, `turnstile` or `hcaptcha`. |
| `CAPTCHA_SITE_KEY` | empty | Public site key for the widget. |
| `CAPTCHA_SECRET` | empty | Secret key for verification. Never logged. Verification fails with `Error::NotConfigured` (a `500`) while it is empty. |
| `CAPTCHA_SCORE_THRESHOLD` | `0.5` | Minimum reCAPTCHA v3 score. |
| `CAPTCHA_EXPECTED_ACTION` | none | Action every token must carry (v3, Turnstile). |
| `CAPTCHA_HOSTNAME` | none | Hostname every token must have been solved on. |
| `CAPTCHA_SEND_IP` | `true` | Send the visitor's IP (`remoteip`). |
| `CAPTCHA_VERIFY_URL` | provider default | Siteverify override (proxy, Turnstile China endpoint, tests). |
| `CAPTCHA_TIMEOUT` | `10` | Request timeout in seconds. |
| `CAPTCHA_CONNECT_TIMEOUT` | `5` | Connect timeout in seconds. |
| `CAPTCHA_LANGUAGE`, `CAPTCHA_THEME`, `CAPTCHA_SIZE` | none | Widget options. |

Siteverify endpoints used, from the official docs:
[reCAPTCHA](https://developers.google.com/recaptcha/docs/verify) (`https://www.google.com/recaptcha/api/siteverify`),
[Turnstile](https://developers.cloudflare.com/turnstile/get-started/server-side-validation/)
(`https://challenges.cloudflare.com/turnstile/v0/siteverify`) and
[hCaptcha](https://docs.hcaptcha.com/#verify-the-user-response-server-side) (`https://api.hcaptcha.com/siteverify`).

## Validation rule

`Captcha` is a custom `ValidationRule`. Put it on the field that carries the token (the widget submits
`g-recaptcha-response`, `cf-turnstile-response` or `h-captcha-response`):

```rust
use laravel_captcha::Captcha;

#[laravel::input]
#[validate(anyone)]
pub struct Login {
    #[validate(required, email)]
    email: String,
    #[serde(rename = "cf-turnstile-response")]
    #[validate(Captcha::new())]
    captcha: String,
}
```

Variants: `Captcha::action("login")`, `.min_score(0.7)`, `.hostname("example.com")` and the framework's
`.message("...")`. The rule also runs on a missing token. A failed check is a field error (422). A broken setup (wrong
secret, provider down, timeout) is a 500 or 503 instead of blaming the visitor.

## Middleware

```rust
use laravel_captcha::RequireCaptcha;

route.post("/contact", contact::send).middleware(RequireCaptcha::new().action("contact"));
```

The token is read from the `X-Captcha-Token` header or the body fields above (`captcha_token` also works). A request
without a valid token gets a 422 before the handler runs.

## Widget in templates

```html
<form method="post">
    {{ captcha_widget() }}      {# or captcha_widget("login") for an action #}
    <button>Send</button>
</form>
{{ captcha_script() }}
```

Both return trusted HTML. From Rust: `client.script_tag()` and `client.widget(Some("login"))`. For v3 the widget is a hidden
`g-recaptcha-response` input that a small script fills and refreshes every 100 seconds.

## Without the framework

```rust
use laravel_captcha::{CaptchaClient, Check, Driver, Error, Settings};

let client = CaptchaClient::new(Settings::new(Driver::RecaptchaV3, "site-key", "secret").score_threshold(0.7))?;

match client.check(Check::new(&token).remote_ip(ip).action("login")).await {
    Ok(verification) => println!("score {:?}", verification.score),
    Err(error) if error.is_verification_failure() => println!("rejected: {error}"),
    Err(error) => println!("setup or provider problem: {error}"),
}
```

`Error` variants: `MissingToken`, `Rejected { codes }` (with typed `ErrorCode`), `LowScore`, `MissingScore`,
`ActionMismatch`, `HostnameMismatch`, `Timeout`, `Http`, `Transport`, `InvalidResponse`, `NotConfigured`, `Config`.

Without any secret configured nothing is verified: `check` returns `Error::NotConfigured` instead of calling a
provider with empty keys. Use `CaptchaClient::with_transport(settings, transport)` to plug in your own HTTP stack
(`Transport` trait); the core defaults to `reqwest`.

## Feature flags

| Feature | Default | Enables |
| --- | --- | --- |
| `laravel` | yes | Config section, provider, `Captcha` rule, `RequireCaptcha` middleware. |
| `minijinja` | yes | `captcha_script()` and `captcha_widget()` template functions (needs `laravel`). |

## Testing

```shell
cargo test
cargo test --no-default-features
```

The crate's own tests use a local mock server and never call a provider.

With the `laravel` feature, siteverify goes through the framework's HTTP client, so your application tests can fake it
with `laravel::http::client::fake()`:

```rust
app.scope(async || {
    let http = client::fake().with(
        "challenges.cloudflare.com/turnstile/v0/siteverify",
        client::response().json(json!({"success": true})),
    );

    app.post("/signup").json(json!({"cf-turnstile-response": "any"})).await.assert_ok();
    http.assert_sent_count(1);
})
.await;
```

### Test mode

For local development and end-to-end tests without fakes, use Cloudflare Turnstile's official test keys
([documentation](https://developers.cloudflare.com/turnstile/troubleshooting/testing/)). The widget issues a dummy
token and the real siteverify endpoint accepts it:

```dotenv
CAPTCHA_DRIVER=turnstile
CAPTCHA_SITE_KEY=1x00000000000000000000AA
CAPTCHA_SECRET=1x0000000000000000000000000000000AA
```

`2x00000000000000000000AB` / `2x0000000000000000000000000000000AA` always fail, which exercises the error path. Never
ship test keys to production.

## OzSuite packages

OzSuite is a family of open-source packages for Laravel Rust, maintained by Özkan Özcan. The full, up-to-date list lives at [ozkanozcan/laravel-rust-packages](https://github.com/ozkanozcan/laravel-rust-packages).

## License

MIT. See [LICENSE](LICENSE).
