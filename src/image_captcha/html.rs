use super::answer::random_string;

/// Append a random query string so browsers do not cache the image, like `mews/captcha`'s `src()`.
#[must_use]
pub fn with_cache_buster(url: &str) -> String {
    let token = random_string(&mut rand::rng(), 8);

    // Keep an existing query intact.
    let separator = if url.contains('?') { '&' } else { '?' };

    format!("{url}{separator}{token}")
}

/// An `<img>` tag for a captcha URL. Attribute values are escaped and a `src` attribute is ignored, like
/// `mews/captcha`'s `img()`. Attribute names that are not plain names are skipped.
#[must_use]
pub fn img_tag<'a>(src: &str, attributes: impl IntoIterator<Item = (&'a str, &'a str)>) -> String {
    let mut tag = format!("<img src=\"{}\"", escape(src));

    for (name, value) in attributes {
        let plain = !name.is_empty()
            && name
                .chars()
                .all(|character| character.is_ascii_alphanumeric() || matches!(character, '-' | '_' | ':'));

        if !plain || name.eq_ignore_ascii_case("src") {
            continue;
        }

        tag.push_str(&format!(" {name}=\"{}\"", escape(value)));
    }

    tag.push('>');

    tag
}

fn escape(value: &str) -> String {
    let mut escaped = String::with_capacity(value.len());

    for character in value.chars() {
        match character {
            '&' => escaped.push_str("&amp;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&#39;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            other => escaped.push(other),
        }
    }

    escaped
}
