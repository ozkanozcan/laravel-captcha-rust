use ::laravel::container::Registrar;
use ::laravel::view::minijinja::Value;

use crate::image_captcha::img_tag;
use crate::integration::image_helpers::src_for;

/// Registers `captcha_src(config=none)` and `captcha_img(config=none, attrs=none)` for templates.
///
/// ```html
/// {{ captcha_img("flat", {"class": "captcha", "alt": "captcha"}) }}
/// <input name="captcha" autocomplete="off">
/// ```
pub fn register(app: &mut Registrar, prefix: String) {
    let for_img = prefix.clone();

    app.views().minijinja(move |environment| {
        let src_prefix = prefix.clone();
        let img_prefix = for_img.clone();

        environment.add_function("captcha_src", move |preset: Option<String>| {
            src_for(&src_prefix, preset.as_deref())
        });
        environment.add_function(
            "captcha_img",
            move |preset: Option<String>, attributes: Option<Value>| {
                let attributes = attribute_pairs(attributes.as_ref());
                let tag = img_tag(
                    &src_for(&img_prefix, preset.as_deref()),
                    attributes.iter().map(|(name, value)| (name.as_str(), value.as_str())),
                );

                Value::from_safe_string(tag)
            },
        );
    });
}

/// The name and value pairs of a template map such as `{"class": "captcha"}`.
fn attribute_pairs(attributes: Option<&Value>) -> Vec<(String, String)> {
    let Some(attributes) = attributes else {
        return Vec::new();
    };
    let Ok(keys) = attributes.try_iter() else {
        return Vec::new();
    };

    keys.filter_map(|key| {
        let value = attributes.get_item(&key).ok()?;

        Some((key.to_string(), value.to_string()))
    })
    .collect()
}
