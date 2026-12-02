# Changelog

All notable changes to this project are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project follows
[Semantic Versioning](https://semver.org/) (0.x releases may change the API between minor versions).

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
