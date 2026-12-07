# laravel-captcha

> Part of **OzSuite**, open-source packages for Laravel Rust by Özkan Özcan. A community package, not an official Laravel package. See [all OzSuite packages](https://github.com/ozkanozcan/laravel-rust-packages).

Captcha for [Laravel Rust](https://laravel.com/rust): self-hosted **image captchas** (the five presets of
`mews/captcha`) and server-side verification of Google reCAPTCHA v2 and v3, Cloudflare Turnstile and hCaptcha behind one
config switch, with validation rules, a middleware, routes and template helpers.

Laravel Rust counterpart of [`mews/captcha`](https://github.com/mewebstudio/captcha) (Muharrem ERIN, MIT), of
[`anhskohbo/no-captcha`](https://github.com/anhskohbo/no-captcha) and of
[`ryangjchandler/laravel-cloudflare-turnstile`](https://github.com/ryangjchandler/laravel-cloudflare-turnstile).

> **Beta notice.** Laravel Rust (`laravel-rust` 0.1.x and 0.2.x) is pre-1.0 and its API may change. All framework code lives in
> the `integration` module behind the `laravel` feature, so a framework change only touches that layer. The verification
> client does not depend on the framework.

## Installation

```shell
cargo add laravel-captcha
```

Without the framework (the verification client only, or the image generator with `--features image`):

```shell
cargo add laravel-captcha --no-default-features
cargo add laravel-captcha --no-default-features --features image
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

It registers the `captcha` config sections, a `CaptchaClient` singleton, an `ImageCaptcha` singleton, the image routes,
the template functions, and a small global middleware that remembers the visitor's IP so validation rules can send it
to the provider (turn off with `CAPTCHA_SEND_IP=false`).

## Image captcha

A random text (or a small sum) drawn on a noisy picture that the visitor types back. Nothing leaves your server and no
account is needed. This is the counterpart of `mews/captcha`; the builtin presets are `default`, `flat`, `mini`,
`inverse` and `math` with the original sizes and settings.

Routes (registered in the `web` group by the provider):

| Route | Answer |
| --- | --- |
| `GET /captcha/{config?}` | The image (JPEG), the answer is stored in the visitor's session. |
| `GET /captcha/api/{config?}` | `{"sensitive": false, "key": "...", "img": "data:image/jpeg;base64,..."}`, the answer is stored in the cache under `key`. |

An unknown preset answers `404` (the original silently falls back to its defaults). Rate limit the routes in your
application, each request renders an image and stores an answer until it expires.

In a template (needs `minijinja`):

```html
<form method="post">
    {{ captcha_img("flat", {"class": "captcha", "alt": "captcha"}) }}   {# or captcha_src("flat") #}
    <input name="captcha" autocomplete="off">
    <button>Send</button>
</form>
```

Validate with the rules, for the page flow (session) and for the API flow (key from the API route):

```rust
use laravel_captcha::{CaptchaImage, CaptchaImageApi};

#[laravel::input]
#[validate(anyone)]
pub struct Register {
    #[validate(required, email)]
    email: String,
    #[validate(CaptchaImage::new())]   // web route: checks the answer in the session
    captcha: String,
}

#[laravel::input]
#[validate(anyone)]
pub struct ApiRegister {
    #[validate(CaptchaImageApi::key_field("captcha_key"))]   // any route: checks the answer under the key
    captcha: String,
    captcha_key: String,
}
```

Or in a handler: `captcha_check(&value)` (session) and `captcha_api_check(&value, &key).await?` (cache), plus the Rust
counterparts of the view helpers `captcha_src(Some("flat"))` and `captcha_img(Some("flat"), [("class", "captcha")])`.

An image can be tried once: a wrong answer burns it, so the visitor needs a new image (the client should reload the
`<img>`). An answer expires after the preset's `expire` (60 seconds). The expected answer is never stored in clear text,
only as a salted SHA-256 digest, and is compared in constant time. With `CAPTCHA_IMAGE_DISABLE=true` the routes are not
registered and the rules pass (the `captcha.disable` setting).

### Image settings

| Variable | Default | Meaning |
| --- | --- | --- |
| `CAPTCHA_IMAGE_DISABLE` | `false` | Remove the routes and let the rules pass. |
| `CAPTCHA_IMAGE_ROUTE` | `captcha` | Route prefix. |
| `CAPTCHA_IMAGE_CHARACTERS` | letters and digits | Characters for every preset. |
| `CAPTCHA_IMAGE_FONTS_DIRECTORY` | builtin fonts | A directory of `.ttf` / `.otf` fonts (`fontsDirectory`). |
| `CAPTCHA_IMAGE_BACKGROUNDS_DIRECTORY` | generated texture | A directory of `.png` / `.jpg` backgrounds (`bgsDirectory`). |
| `CAPTCHA_IMAGE_FORMAT` | `jpeg` | `jpeg` or `png`. |
| `CAPTCHA_IMAGE_EXPIRE` | `60` | Seconds an image stays valid, for every preset. |

### Presets

Every preset has the options of a `mews/captcha` config entry: `length`, `width`, `height`, `angle`, `lines`,
`line_width`, `line_color`, `font_colors`, `background_color`, `background_image`, `contrast`, `quality`, `sharpen`,
`blur`, `invert`, `sensitive`, `math`, `text_left_padding`, `margin_top`, `expire`. Add or change presets by replacing the
`ImageCaptcha` singleton in `src/app.rs`:

```rust
use laravel_captcha::image::{ImageCaptcha, Options};

Application::configure().with_services(|app| {
    app.singleton(async |app| {
        let config = app.config().section::<laravel_captcha::ImageCaptchaConfig>().clone();

        Ok(config
            .build()
            .map_err(|error| laravel::Error::new(500, error))?
            .preset("login", Options::preset_mini().length(5).size(150, 48)))
    });
})
```

Then use `/captcha/login` and `captcha_img("login")`.

### Without the framework

```rust
use laravel_captcha::image::{ImageCaptcha, MemoryStore};

let captcha = ImageCaptcha::new();
let store = MemoryStore::new();

let issued = store.issue(&captcha, "default")?;   // issued.image (JPEG bytes), issued.key, issued.data_uri()
let passed = store.check(&issued.key, &typed_by_visitor);
```

`MemoryStore` lives in one process. Generate your own with `ImageCaptcha::generate(preset)` and store
`generated.answer()` (a serializable `Answer`) wherever you like.

### Fonts, backgrounds and testing

Two fonts are built in, ABeeZee and Asap Bold (SIL Open Font License 1.1, see [NOTICE](NOTICE)). The background is a
generated texture of soft blobs and noise, so no image assets are bundled; point
`CAPTCHA_IMAGE_BACKGROUNDS_DIRECTORY` at your own pictures for the look of the original. In tests, register a preset with
`Options::fixed_answer("abc123")` (never in production) and the rule accepts that answer:

```rust
app.singleton(async |_| Ok(ImageCaptcha::new().preset("default", Options::preset_default().fixed_answer("abc123"))));
```

## Configuration

| Variable | Default | Meaning |
| --- | --- | --- |
| `CAPTCHA_DRIVER` | `recaptcha` | `recaptcha` (v2), `recaptcha_v3`, `turnstile` or `hcaptcha`. |
| `CAPTCHA_SITE_KEY` | empty | Public site key for the widget. |
| `CAPTCHA_SECRET` | empty | Secret key for verification. Never logged. Verification fails with `Error::NotConfigured` (a `500`) while it is empty. |
| `CAPTCHA_SCORE_THRESHOLD` | `0.5` | Minimum reCAPTCHA v3 score. |
| `CAPTCHA_EXPECTED_ACTION` | none | Action every token must carry (v3, Turnstile). |
| `CAPTCHA_HOSTNAME` | none | Hostname every token must have been solved on. |
| `CAPTCHA_HOSTNAMES` | none | Comma separated allow list, such as `example.com,www.example.com`. Combines with `CAPTCHA_HOSTNAME`; the answer's hostname must match one entry (case-insensitive). |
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

Variants: `Captcha::action("login")`, `.min_score(0.7)`, `.hostname("example.com")`,
`.hostnames(["example.com", "www.example.com"])` and the framework's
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

Several hostnames: `Settings::hostnames(["example.com", "www.example.com"])` (or `CAPTCHA_HOSTNAMES`) and
`Check::hostnames(..)` take an allow list. A token solved on a hostname outside it fails with
`HostnameMismatch`. The comparison ignores case and a trailing dot; `hostname(..)` stays a one-entry list.

The siteverify answer must be HTTP 200: a `success: true` body behind any other status (201, 204, ...) is an
`InvalidResponse`, so the check fails closed. This is not configurable; the providers answer with 200.

Without any secret configured nothing is verified: `check` returns `Error::NotConfigured` instead of calling a
provider with empty keys. Use `CaptchaClient::with_transport(settings, transport)` to plug in your own HTTP stack
(`Transport` trait); the core defaults to `reqwest`.

## Feature flags

| Feature | Default | Enables |
| --- | --- | --- |
| `laravel` | yes | Config sections, provider, `Captcha` rule, `RequireCaptcha` middleware, image routes, `CaptchaImage` and `CaptchaImageApi` rules. |
| `minijinja` | yes | `captcha_script()`, `captcha_widget()`, `captcha_src()` and `captcha_img()` template functions (needs `laravel`). |
| `image` | yes | The image captcha: generator, answers, `MemoryStore`. With `laravel` it adds the routes, rules and helpers. Pulls in `image` (jpeg, png), `ab_glyph`, `rand`, `sha2`, `subtle` and `base64`. |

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

## Coverage of `mews/captcha`

| `mews/captcha` feature | Status |
| --- | --- |
| Presets `default`, `flat`, `mini`, `inverse`, `math` and their options | done |
| Random text, `characters`, `length`, `sensitive`, `math` | done |
| Image: fonts, font colours, angle, lines, background, contrast, sharpen, blur, invert, quality | done |
| Custom `fontsDirectory` and `bgsDirectory` | done |
| Session stored answer, `expire`, one try per image | done |
| `GET /captcha/{config?}` and `/captcha/api/{config?}` (key, img, sensitive) | done |
| `captcha_src()`, `captcha_img()` helpers and `captcha_check()`, `captcha_api_check()` | done |
| `captcha` and `captcha_api` validation rules | done (`CaptchaImage`, `CaptchaImageApi`) |
| `captcha.disable` | done (`CAPTCHA_IMAGE_DISABLE`) |
| Config via `config/captcha.php` | done through environment variables and `ImageCaptcha` presets in code |
| `encrypt` option (an encrypted hash as the API key) | not applicable: the API key is a random id, the answer stays in the cache as a salted digest |
| The bundled background images and the six bundled fonts | not bundled (generated texture, two OFL fonts, directories supported) |
| `Captcha` facade, Lumen controller, `vendor:publish` | not applicable in Rust |
| Imagick driver (`captcha.driver`) | not applicable, the rendering is pure Rust |

About 90 percent of the package, including its Laravel integration. The pictures are not identical to the PHP
package's (different rasteriser and generated backgrounds), the behaviour is.

## OzSuite packages

OzSuite is a family of open-source packages for Laravel Rust, maintained by Özkan Özcan. The full, up-to-date list lives at [ozkanozcan/laravel-rust-packages](https://github.com/ozkanozcan/laravel-rust-packages).

## Support and custom work

This package is built and maintained by [Özkan Özcan](https://ozkanozcan.com). See it running in the
[live demo](https://rustdemo.ozkanozcan.com).

Need a fix sooner, a custom feature, a port of another Laravel package, or a project moved to Laravel Rust?
[Hire me](https://ozkanozcan.com/laravel-rust/?utm_source=github&utm_medium=readme&utm_campaign=laravel-captcha-rust): I reply within one working day.

## License

MIT. See [LICENSE](LICENSE). The original packages' notices and the font licenses are in [NOTICE](NOTICE).
