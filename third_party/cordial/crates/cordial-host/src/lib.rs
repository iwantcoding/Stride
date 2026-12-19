#![allow(unsafe_code)]

pub mod branding;
pub mod editor;
pub mod gamescope;
pub mod gtk_renderer;
pub mod host_window;
pub mod nvidia;
pub mod refresh_watch;
pub mod runtime_session;
pub mod secrets;
pub mod stacking_gate;
pub mod title_bar;
pub mod version;
pub mod vulkan_probe;
pub mod webview_captcha;
pub mod webview_policy;
pub mod window_state;
pub mod x11_editor;

#[cfg(feature = "webview")]
pub mod webview;

pub fn prefers_dark() -> bool {
    use gtk4::gio;
    use gtk4::prelude::SettingsExt;

    const SCHEMA: &str = "org.gnome.desktop.interface";
    let Some(source) = gio::SettingsSchemaSource::default() else {
        return false;
    };
    if source.lookup(SCHEMA, true).is_none() {
        return false;
    }
    gio::Settings::new(SCHEMA).string("color-scheme") == "prefer-dark"
}
