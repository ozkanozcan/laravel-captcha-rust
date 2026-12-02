use ::laravel::container::Registrar;
use ::laravel::view::minijinja::Value;

use crate::settings::Settings;
use crate::widget;

/// Registers `captcha_script()` and `captcha_widget(action=none)` for templates.
///
/// ```html
/// <form method="post">
///     {{ captcha_widget() }}
///     <button>Send</button>
/// </form>
/// {{ captcha_script() }}
/// ```
pub fn register(app: &mut Registrar, settings: Settings) {
    let for_widget = settings.clone();

    app.views().minijinja(move |environment| {
        let script = settings.clone();
        let widget_settings = for_widget.clone();

        environment.add_function("captcha_script", move || {
            Value::from_safe_string(widget::script_tag(&script))
        });
        environment.add_function("captcha_widget", move |action: Option<String>| {
            Value::from_safe_string(widget::render(&widget_settings, action.as_deref()))
        });
    });
}
