# Changelog

All notable changes to this project are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project follows
[Semantic Versioning](https://semver.org/) (0.x releases may change the API between minor versions).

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
