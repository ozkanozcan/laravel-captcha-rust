//! HTML for the provider's script and widget.

use crate::settings::{Driver, Settings};

/// The `<script>` tag that loads the provider's JavaScript.
#[must_use]
pub fn script_tag(settings: &Settings) -> String {
    let language = settings.language.as_deref().filter(|language| !language.is_empty());

    let url = match settings.driver {
        Driver::Recaptcha => with_query("https://www.google.com/recaptcha/api.js", &[("hl", language)]),
        Driver::RecaptchaV3 => with_query(
            "https://www.google.com/recaptcha/api.js",
            &[("render", Some(settings.site_key.as_str())), ("hl", language)],
        ),
        Driver::Turnstile => "https://challenges.cloudflare.com/turnstile/v0/api.js".to_owned(),
        Driver::Hcaptcha => with_query("https://js.hcaptcha.com/1/api.js", &[("hl", language)]),
    };

    format!(r#"<script src="{}" async defer></script>"#, escape(&url))
}

/// The widget markup. `action` names the reCAPTCHA v3 or Turnstile action.
#[must_use]
pub fn render(settings: &Settings, action: Option<&str>) -> String {
    let key = escape(&settings.site_key);
    let theme = attribute("data-theme", settings.theme.as_deref());
    let size = attribute("data-size", settings.size.as_deref());

    match settings.driver {
        Driver::Recaptcha => format!(r#"<div class="g-recaptcha" data-sitekey="{key}"{theme}{size}></div>"#),
        Driver::Hcaptcha => format!(r#"<div class="h-captcha" data-sitekey="{key}"{theme}{size}></div>"#),
        Driver::Turnstile => {
            let language = attribute("data-language", settings.language.as_deref());
            let action = attribute("data-action", action.or(settings.expected_action.as_deref()));

            format!(r#"<div class="cf-turnstile" data-sitekey="{key}"{theme}{size}{language}{action}></div>"#)
        }
        Driver::RecaptchaV3 => {
            let action = action
                .or(settings.expected_action.as_deref())
                .map(|action| js_safe(action, |c| c.is_ascii_alphanumeric() || c == '/' || c == '_'))
                .unwrap_or_default();
            let site_key = js_safe(&settings.site_key, |c| {
                c.is_ascii_alphanumeric() || c == '-' || c == '_'
            });

            // The token expires after two minutes, so refresh it before.
            format!(
                concat!(
                    r#"<input type="hidden" name="g-recaptcha-response" class="captcha-response">"#,
                    "<script>(function(){{var i=document.currentScript.previousElementSibling;",
                    "function run(){{grecaptcha.execute('{site_key}',{{action:'{action}'}}).then(function(t){{i.value=t;}});}}",
                    "grecaptcha.ready(run);setInterval(function(){{grecaptcha.ready(run);}},100000);}})();</script>"
                ),
                site_key = site_key,
                action = action,
            )
        }
    }
}

fn attribute(name: &str, value: Option<&str>) -> String {
    match value.filter(|value| !value.is_empty()) {
        Some(value) => format!(r#" {name}="{}""#, escape(value)),
        None => String::new(),
    }
}

fn with_query(base: &str, pairs: &[(&str, Option<&str>)]) -> String {
    let query: Vec<String> = pairs
        .iter()
        .filter_map(|(name, value)| {
            value
                .filter(|value| !value.is_empty())
                .map(|value| format!("{name}={}", percent_encode(value)))
        })
        .collect();

    if query.is_empty() {
        base.to_owned()
    } else {
        format!("{base}?{}", query.join("&"))
    }
}

fn percent_encode(value: &str) -> String {
    value
        .bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => char::from(byte).to_string(),
            other => format!("%{other:02X}"),
        })
        .collect()
}

fn js_safe(value: &str, allowed: impl Fn(char) -> bool) -> String {
    value.chars().filter(|c| allowed(*c)).collect()
}

fn escape(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());

    for c in text.chars() {
        match c {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&#039;"),
            _ => escaped.push(c),
        }
    }

    escaped
}
