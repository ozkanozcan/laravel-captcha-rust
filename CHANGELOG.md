# Changelog

All notable changes to this project are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project follows
[Semantic Versioning](https://semver.org/) (0.x releases may change the API between minor versions).

## [0.3.5] - 2026-12-25

### Changed

- Accept Laravel Rust 0.5 as well as 0.1 to 0.4 (`laravel-rust = ">=0.1, <0.6"`). No code changes; the package builds
  and its tests pass on 0.5.

## [0.3.4] - 2026-12-18

### Changed

- The `laravel` feature now accepts Laravel Rust 0.4 as well as 0.1 to 0.3 (`laravel-rust = ">=0.1, <0.5"`). No
  code changes; the package builds and its tests pass on 0.4.

## [0.3.3] - 2026-12-09

### Changed

- The `laravel` feature now accepts Laravel Rust 0.3 as well as 0.1 and 0.2 (`laravel-rust = ">=0.1, <0.4"`). No
  code changes; the package builds and its tests pass on 0.3.

## [0.3.2] - 2026-12-07

### Added

- Several expected hostnames. `Settings::hostnames(["example.com", "www.example.com"])`, `Check::hostnames(..)` and
  `Captcha::hostnames(..)` take an allow list; the hostname in the provider's answer must match one entry (still
  case-insensitive, trailing dot ignored), otherwise `Error::HostnameMismatch` (its `expected` lists them joined by
  `, `). `Settings::hostname` and `Check::hostname` keep working and count as one entry; set together with the list,
  the configured single hostname and the list combine, and a per-call value replaces the configured ones.
- `CAPTCHA_HOSTNAMES` (`CaptchaConfig::hostnames`, `Settings::hostnames`): comma separated allow list, whitespace and
  empty entries ignored.

### Changed

- Behavior change: the siteverify answer must be HTTP 200 to count. Before, any 2xx status with `success: true` was
  accepted; now 201, 204 and every other non-200 status with `success: true` is `Error::InvalidResponse` (a failure
  that is not the visitor's fault, a `503` through the validation rule), so verification fails closed. The providers
  answer verification with 200, so nothing changes for them. A non-200 answer with `success: false` still yields
  `Error::Rejected` with its error codes.
- `Settings` and `CaptchaConfig` have a new public field `hostnames`; code that builds them with a struct literal
  without `..Default::default()` must add it.

## [0.3.1] - 2026-12-05

### Changed

- The `laravel` feature now accepts Laravel Rust 0.2 as well as 0.1 (`laravel-rust = ">=0.1, <0.3"`). No code
  changes; the package builds and its tests pass on both lines.

## [0.3.0] - 2026-12-02

### Added

- Image captcha, the Laravel Rust counterpart of `mews/captcha` (feature `image`, on by default):
  - `ImageCaptcha` generator with the presets `default`, `flat`, `mini`, `inverse` and `math`, all their options, custom
    presets, fonts and background directories, JPEG and PNG output, two bundled OFL fonts.
  - `Answer` (salted SHA-256, constant-time comparison) and `MemoryStore` for use without the framework.
  - With `laravel`: `ImageCaptchaConfig` (`CAPTCHA_IMAGE_*`), the routes `GET /captcha/{config?}` (session) and
    `GET /captcha/api/{config?}` (key, img, sensitive; cache), the `CaptchaImage` and `CaptchaImageApi` validation
    rules, `captcha_check()`, `captcha_api_check()`, `captcha_src()`, `captcha_img()` and the matching template
    functions.
- `NOTICE` with the mews/captcha license and the font licenses.
- Examples `image` and `laravel_image`.

### Changed

- The `laravel` feature now depends on `tokio` (feature `rt`), used to hand the request's session to validation rules.
- The default feature set includes `image`. Use `default-features = false, features = ["laravel", "minijinja"]` for the
  previous footprint.

## [0.2.0] - 2026-12-02

### Added

- `Transport` trait and `CaptchaClient::with_transport`. The core still sends with `reqwest`.
- `LaravelTransport` (feature `laravel`): the service provider now sends siteverify through the framework's HTTP
  client, so `laravel::http::client::fake()` intercepts it in application tests.
- `Error::Transport` for failures of a non-`reqwest` transport.
- README documents a test mode with Cloudflare Turnstile's official test keys.

### Changed

- Verifying without a secret now returns the typed `Error::NotConfigured` (naming `CAPTCHA_DRIVER`,
  `CAPTCHA_SITE_KEY` and `CAPTCHA_SECRET`) instead of the generic `Error::Config(String)`, and the validation rule and
  middleware answer `500`. Nothing is sent to a provider with empty keys. `Error` is not `#[non_exhaustive]`, so code
  that matches it exhaustively needs the two new arms.
- With the `laravel` feature the connect timeout (`CAPTCHA_CONNECT_TIMEOUT`) no longer applies to siteverify; the
  request timeout does.

## [0.1.1] - 2026-12-02

### Changed

- README states that this is a community package, not an official Laravel package, and links to the full list of OzSuite packages.

## [0.1.0] - 2026-12-02

First release, the Laravel Rust counterpart of `anhskohbo/no-captcha` and
`ryangjchandler/laravel-cloudflare-turnstile`.

### Added

- `CaptchaClient`: server-side verification against the official siteverify endpoints of Google reCAPTCHA (v2 and v3),
  Cloudflare Turnstile and hCaptcha, with remote IP, hostname check, expected action, v3 score threshold, timeouts and
  a siteverify URL override.
- Typed errors (`Error`, `ErrorCode`) carrying the providers' error codes. The secret never appears in errors, logs or
  `Debug` output.
- Widget helpers: `script_tag()` and `widget()` for every driver, with a self-refreshing hidden input for v3.
- `laravel` feature (default): `CaptchaConfig` section (`CAPTCHA_*` variables), `CaptchaServiceProvider`, the `Captcha`
  validation rule, the `RequireCaptcha` middleware and, with the `minijinja` feature (default), the `captcha_script()`
  and `captcha_widget()` template functions.

Examples are in [`examples/`](examples).
