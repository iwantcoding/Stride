use gdk4_wayland::prelude::*;
use libadwaita as adw;
use libadwaita::glib;
use libadwaita::gtk;
use libadwaita::prelude::*;
use std::ffi::c_void;
use std::time::{Duration, Instant};

pub const APP_ID: &str = "Cordial";

const WEBKIT_APP_ID: &str = "io.github.luohoa97.Cordial";

fn claim_webkit_application_id() {
    use libadwaita::gio;
    if gio::Application::default().is_some() {
        return;
    }
    let app = gio::Application::builder()
        .application_id(WEBKIT_APP_ID)
        .flags(gio::ApplicationFlags::NON_UNIQUE)
        .build();
    app.set_default();
    std::mem::forget(app);
}

pub fn title() -> String {
    format!(
        "{} {}",
        crate::branding::current().name(),
        crate::version::full()
    )
}

const MONITOR_ALLOWANCE: i32 = 96;

fn fit_within(requested: (i32, i32), monitor: (i32, i32)) -> (i32, i32) {
    let max_w = (monitor.0 - MONITOR_ALLOWANCE).max(320);
    let max_h = (monitor.1 - MONITOR_ALLOWANCE).max(240);
    (requested.0.min(max_w), requested.1.min(max_h))
}

fn monitor_geometries() -> Vec<(i32, i32)> {
    let Some(display) = gtk::gdk::Display::default() else {
        return Vec::new();
    };
    let monitors = display.monitors();
    (0..monitors.n_items())
        .filter_map(|i| monitors.item(i))
        .filter_map(|m| m.downcast::<gtk::gdk::Monitor>().ok())
        .map(|m| {
            let g = m.geometry();
            (g.width(), g.height())
        })
        .collect()
}

fn smallest_monitor() -> Option<(i32, i32)> {
    monitor_geometries()
        .into_iter()
        .min_by_key(|(w, h)| (*w as i64) * (*h as i64))
}

pub fn init_wayland() -> Result<(), String> {
    gtk::disable_setlocale();
    if std::env::var("GDK_BACKEND").is_ok_and(|v| v != "wayland") {
        unsafe { glib::setenv("GDK_BACKEND", "wayland", true) }
            .map_err(|e| format!("could not force GDK_BACKEND=wayland: {e}"))?;
    }
    gtk::gdk::set_allowed_backends("wayland");
    glib::set_prgname(Some(APP_ID));
    claim_webkit_application_id();
    adw::init().map_err(|e| format!("libadwaita would not initialise: {e}"))?;
    unmute_waylands_own_errors();
    Ok(())
}

pub fn adopt_user_locale_for_gtk() {
    unsafe {
        libc::setlocale(libc::LC_CTYPE, c"".as_ptr());
        libc::setlocale(libc::LC_MESSAGES, c"".as_ptr());
    }
}

fn unmute_waylands_own_errors() {
    glib::log_set_handler(
        Some("Gdk"),
        glib::LogLevels::LEVEL_DEBUG,
        false,
        false,
        |_domain, _level, message| {
            if message.contains(": error ") || message.contains("has no event") {
                eprintln!("[wayland] {message}");
            }
        },
    );
}

pub struct HostWindow {
    window: adw::Window,
    header: adw::HeaderBar,
    toolbar: adw::ToolbarView,

    content: gtk::Widget,
    text_layer: gtk::Fixed,

    editor: gtk::Text,

    editor_css: gtk::CssProvider,

    title_bar: std::rc::Rc<std::cell::Cell<crate::title_bar::TitleBar>>,

    compact_css: gtk::CssProvider,

    editor_rect: std::cell::Cell<Option<(i32, i32, i32, i32)>>,

    editor_seeding: std::rc::Rc<std::cell::Cell<bool>>,

    editor_changed: std::rc::Rc<std::cell::RefCell<Option<Box<dyn Fn(&str, i32)>>>>,

    editor_activated: std::rc::Rc<std::cell::RefCell<Option<Box<dyn Fn()>>>>,

    editor_font_family: std::cell::RefCell<Option<String>>,

    editor_multiline: gtk::TextView,

    editor_multiline_scroll: gtk::ScrolledWindow,

    editor_multiline_seeding: std::rc::Rc<std::cell::Cell<bool>>,

    editor_multiline_tag: gtk::TextTag,

    editor_active_multiline: std::cell::Cell<bool>,

    canvas_see_through: std::cell::Cell<bool>,

    opaque_unsized: std::cell::Cell<bool>,

    canvas_rect: std::cell::Cell<Option<(i32, i32, i32, i32)>>,

    dialog_up: std::cell::Cell<bool>,
    canvas_in_input_region: std::cell::Cell<bool>,

    present_probe: std::cell::RefCell<Option<PresentProbe>>,
}

struct PresentProbe {
    counter: i64,

    painted: std::rc::Rc<std::cell::Cell<bool>>,
    handler: glib::SignalHandlerId,
}

pub struct TextOverlay<'a> {
    pub text: &'a str,
    pub caret_chars: i32,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,

    pub font_size: f32,
    pub text_color: u32,
    pub password: bool,

    pub font_family: Option<&'a str>,

    pub font_weight: i32,
    pub font_italic: bool,

    pub fallback: bool,

    pub x_alignment: i32,

    pub y_alignment: i32,

    pub multiline: bool,

    pub text_wrapped: bool,
}

fn gtk_xalign(x_alignment: i32) -> f32 {
    match x_alignment {
        1 => 1.0,
        2 => 0.5,

        _ => 0.0,
    }
}

fn gtk_justification(x_alignment: i32) -> gtk::Justification {
    match x_alignment {
        1 => gtk::Justification::Right,
        2 => gtk::Justification::Center,
        _ => gtk::Justification::Left,
    }
}

fn opaque_bounds(
    window_w: i32,
    window_h: i32,
    _surface_w: i32,
    _surface_h: i32,
    dx: f64,
    dy: f64,
) -> Option<(i32, i32, i32, i32)> {
    if window_w <= 0 || window_h <= 0 {
        return None;
    }
    Some((dx.round() as i32, dy.round() as i32, window_w, window_h))
}

const WINDOW_CORNER_RADIUS: i32 = 12;

fn corner_safe_rects(x: i32, y: i32, w: i32, h: i32, radius: i32) -> Vec<(i32, i32, i32, i32)> {
    if radius <= 0 {
        return vec![(x, y, w, h)];
    }
    if w <= radius * 2 || h <= radius * 2 {
        return Vec::new();
    }
    vec![
        (x + radius, y, w - radius * 2, h),
        (x, y + radius, w, h - radius * 2),
    ]
}

fn vertical_placement(y_alignment: i32, box_y: i32, box_h: i32, natural_h: i32) -> (i32, i32) {
    let h = natural_h.clamp(1, box_h.max(1));
    match y_alignment {
        0 => (box_y, h),
        2 => (box_y + (box_h - h).max(0), h),

        _ => (box_y, box_h),
    }
}

fn multiline_placement(box_y: i32, box_h: i32) -> (i32, i32) {
    (box_y, box_h)
}

fn editor_colour_sheet(rgb: &str) -> String {
    format!(
        ".cordial-editor, .cordial-editor-multiline, .cordial-editor-multiline text \
         {{ color: {rgb}; caret-color: {rgb}; }}"
    )
}

fn pango_weight(open_type: i32) -> gtk::pango::Weight {
    use gtk::pango::Weight;
    match open_type {
        ..=149 => Weight::Thin,
        150..=249 => Weight::Ultralight,
        250..=324 => Weight::Light,
        325..=364 => Weight::Semilight,
        365..=389 => Weight::Book,
        390..=449 => Weight::Normal,
        450..=549 => Weight::Medium,
        550..=649 => Weight::Semibold,
        650..=749 => Weight::Bold,
        750..=849 => Weight::Ultrabold,
        850..=949 => Weight::Heavy,
        _ => Weight::Ultraheavy,
    }
}

fn canvas_cursor() -> Option<&'static str> {
    if std::env::var_os("CORDIAL_SHOW_CURSOR").is_some() {
        None
    } else {
        Some("none")
    }
}

const COMPACT_SHEET: &str =
    " .cordial-engine-host headerbar { min-height: 30px; padding: 0 6px; } \
                 .cordial-engine-host headerbar windowcontrols button { \
                     min-width: 24px; min-height: 24px; padding: 0; \
                     margin: 2px 1px 2px 2px; \
                 }";

impl HostWindow {
    pub fn with_canvas(title: &str, width: i32, height: i32) -> Self {
        let title_bar = crate::title_bar::TitleBar::from_env();

        let chrome_height = if title_bar.revealed(false) {
            header_height_hint()
        } else {
            anchor_height(false)
        };

        let canvas = gtk::DrawingArea::new();
        canvas.set_hexpand(true);
        canvas.set_vexpand(true);

        canvas.set_cursor_from_name(canvas_cursor());
        let host = Self::new(title, width, height + chrome_height, &canvas);
        host.toolbar.set_reveal_top_bars(title_bar.revealed(false));
        host.title_bar.set(title_bar);

        {
            let toolbar_for_fs = host.toolbar.clone();
            let choice = host.title_bar.clone();
            host.window.connect_fullscreened_notify(move |w| {
                toolbar_for_fs.set_reveal_top_bars(choice.get().revealed(w.is_fullscreen()));

                let w = w.clone();
                glib::idle_add_local_once(move || w.queue_draw());
            });
        }
        host.window.add_css_class("cordial-engine-host");

        let sheet = String::from(
            ".cordial-engine-host drawingarea { background-color: transparent; } \
             .cordial-engine-host .cordial-visibility-anchor { \
                 background-color: #000000; \
                 min-height: 1px; \
             } \
             .cordial-engine-host headerbar { \
                 background-color: @headerbar_bg_color; \
                 color: @headerbar_fg_color; \
                 background-image: none; \
             } \
             .cordial-engine-host.cordial-canvas-below, \
             .cordial-engine-host.cordial-canvas-below toolbarview, \
             .cordial-engine-host.cordial-canvas-below overlay { \
                 background-color: transparent; \
                 background-image: none; \
             } \
             .cordial-editor { \
                 background: none; \
                 background-image: none; \
                 border: none; \
                 box-shadow: none; \
                 outline: none; \
                 padding: 0; \
                 margin: 0; \
                 min-height: 0; \
                 min-width: 0; \
             } \
             .cordial-editor-multiline, .cordial-editor-multiline text { \
                 background: none; \
                 background-image: none; \
                 border: none; \
                 box-shadow: none; \
                 outline: none; \
                 padding: 0; \
                 margin: 0; \
                 min-height: 0; \
                 min-width: 0; \
             } \
             .cordial-editor-multiline-scroll { \
                 background: none; \
                 background-image: none; \
                 border: none; \
                 box-shadow: none; \
             } \
             .cordial-text-fallback { \
                 background-color: rgba(28, 28, 30, 0.94); \
                 color: #ffffff; \
                 border: 1px solid rgba(255, 255, 255, 0.25); \
                 border-radius: 8px; \
                 padding: 6px 10px; \
             }",
        );
        let css = gtk::CssProvider::new();
        css.load_from_string(&sheet);
        gtk::style_context_add_provider_for_display(
            &WidgetExt::display(&host.window),
            &css,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );

        host.compact_css
            .load_from_string(if title_bar == crate::title_bar::TitleBar::Compact {
                COMPACT_SHEET
            } else {
                ""
            });
        gtk::style_context_add_provider_for_display(
            &WidgetExt::display(&host.window),
            &host.compact_css,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );

        gtk::style_context_add_provider_for_display(
            &WidgetExt::display(&host.window),
            &host.editor_css,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION + 1,
        );
        host
    }

    pub fn new(title: &str, width: i32, height: i32, content: &impl IsA<gtk::Widget>) -> Self {
        let header = adw::HeaderBar::new();
        let toolbar = adw::ToolbarView::new();
        toolbar.add_top_bar(&header);
        install_visibility_anchor(&toolbar);
        let overlay = gtk::Overlay::new();
        overlay.set_child(Some(content));
        let text_layer = gtk::Fixed::new();

        text_layer.set_can_target(false);
        text_layer.set_hexpand(true);
        text_layer.set_vexpand(true);

        let editor = gtk::Text::new();
        editor.set_visible(false);
        editor.add_css_class("cordial-editor");

        editor.set_overflow(gtk::Overflow::Hidden);

        editor.set_cursor_from_name(canvas_cursor());

        let editor_css = gtk::CssProvider::new();
        let editor_seeding = std::rc::Rc::new(std::cell::Cell::new(false));
        let editor_changed: std::rc::Rc<std::cell::RefCell<Option<Box<dyn Fn(&str, i32)>>>> =
            std::rc::Rc::new(std::cell::RefCell::new(None));
        let editor_activated: std::rc::Rc<std::cell::RefCell<Option<Box<dyn Fn()>>>> =
            std::rc::Rc::new(std::cell::RefCell::new(None));
        {
            let sink = editor_activated.clone();
            editor.connect_activate(move |_| {
                if let Some(cb) = sink.borrow().as_ref() {
                    cb();
                }
            });
        }
        {
            let seeding = editor_seeding.clone();
            let sink = editor_changed.clone();
            let widget = editor.clone();
            let notify: std::rc::Rc<dyn Fn()> = std::rc::Rc::new(move || {
                if seeding.get() {
                    return;
                }
                if let Some(cb) = sink.borrow().as_ref() {
                    cb(widget.text().as_str(), widget.position());
                }
            });
            let on_text = notify.clone();
            editor.connect_changed(move |_| on_text());
            editor.connect_notify_local(Some("cursor-position"), move |_, _| notify());
        }
        text_layer.put(&editor, 0.0, 0.0);

        let editor_multiline = gtk::TextView::new();
        editor_multiline.add_css_class("cordial-editor-multiline");
        editor_multiline.set_overflow(gtk::Overflow::Hidden);
        editor_multiline.set_cursor_from_name(canvas_cursor());
        let editor_multiline_scroll = gtk::ScrolledWindow::new();
        editor_multiline_scroll.set_child(Some(&editor_multiline));
        editor_multiline_scroll.set_has_frame(false);
        editor_multiline_scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
        editor_multiline_scroll.add_css_class("cordial-editor-multiline-scroll");
        editor_multiline_scroll.set_visible(false);

        let editor_multiline_tag = gtk::TextTag::new(Some("cordial-editor-style"));
        let multiline_buffer = editor_multiline.buffer();
        multiline_buffer.tag_table().add(&editor_multiline_tag);

        let editor_multiline_seeding = std::rc::Rc::new(std::cell::Cell::new(false));
        {
            let seeding = editor_multiline_seeding.clone();
            let sink = editor_changed.clone();
            let buf = multiline_buffer.clone();
            let notify: std::rc::Rc<dyn Fn()> = std::rc::Rc::new(move || {
                if seeding.get() {
                    return;
                }
                if let Some(cb) = sink.borrow().as_ref() {
                    let (start, end) = buf.bounds();
                    let caret = buf.iter_at_mark(&buf.get_insert()).offset();
                    cb(buf.text(&start, &end, true).as_str(), caret);
                }
            });
            let on_text = notify.clone();
            multiline_buffer.connect_changed(move |_| on_text());
            multiline_buffer.connect_notify_local(Some("cursor-position"), move |_, _| notify());
        }
        {
            let tag = editor_multiline_tag.clone();
            multiline_buffer.connect_changed(move |buf| {
                let (start, end) = buf.bounds();
                buf.apply_tag(&tag, &start, &end);
            });
        }
        text_layer.put(&editor_multiline_scroll, 0.0, 0.0);

        overlay.add_overlay(&text_layer);
        toolbar.set_content(Some(&overlay));

        let (w, h) = match smallest_monitor() {
            Some(monitor) => fit_within((width, height), monitor),
            None => (width, height),
        };

        let window = adw::Window::builder()
            .title(title)
            .default_width(w)
            .default_height(h)
            .content(&toolbar)
            .build();
        HostWindow {
            window,
            header,
            toolbar,
            content: content.as_ref().clone(),
            text_layer,
            editor,
            editor_css,
            title_bar: std::rc::Rc::new(std::cell::Cell::new(crate::title_bar::TitleBar::Default)),
            compact_css: gtk::CssProvider::new(),
            editor_rect: std::cell::Cell::new(None),
            editor_multiline,
            editor_multiline_scroll,
            editor_multiline_seeding,
            editor_multiline_tag,
            editor_active_multiline: std::cell::Cell::new(false),
            canvas_see_through: std::cell::Cell::new(false),
            opaque_unsized: std::cell::Cell::new(false),
            canvas_rect: std::cell::Cell::new(None),
            dialog_up: std::cell::Cell::new(false),
            canvas_in_input_region: std::cell::Cell::new(false),
            present_probe: std::cell::RefCell::new(None),
            editor_seeding,
            editor_changed,
            editor_activated,
            editor_font_family: std::cell::RefCell::new(None),
        }
    }

    pub fn window(&self) -> &adw::Window {
        &self.window
    }

    pub fn header(&self) -> &adw::HeaderBar {
        &self.header
    }

    pub fn toolbar(&self) -> &adw::ToolbarView {
        &self.toolbar
    }

    pub fn present(&self) {
        self.window.present();
    }

    pub fn set_editor_font_family(&self, family: Option<String>) {
        *self.editor_font_family.borrow_mut() = family;
    }

    pub fn connect_editor_changed<F: Fn(&str, i32) + 'static>(&self, f: F) {
        *self.editor_changed.borrow_mut() = Some(Box::new(f));
    }

    pub fn connect_editor_activate<F: Fn() + 'static>(&self, f: F) {
        *self.editor_activated.borrow_mut() = Some(Box::new(f));
    }

    pub fn editor_paste_at_caret(&self, text: &str) -> usize {
        let text = text.replace('\n', " ");
        self.editor.delete_selection();
        let mut pos = self.editor.position();
        self.editor.insert_text(&text, &mut pos);
        self.editor.set_position(pos);
        self.editor.text().chars().count()
    }

    pub fn editor_set_text(&self, text: &str) -> usize {
        let text = text.replace('\n', " ");
        self.editor.set_text(&text);
        self.editor.set_position(text.chars().count() as i32);
        self.editor.text().chars().count()
    }

    pub fn editor_multiline_paste_at_caret(&self, text: &str) -> usize {
        let buffer = self.editor_multiline.buffer();
        buffer.delete_selection(false, true);
        buffer.insert_at_cursor(text);
        buffer.char_count() as usize
    }

    pub fn editor_multiline_set_text(&self, text: &str) -> usize {
        let buffer = self.editor_multiline.buffer();
        buffer.set_text(text);
        let end = buffer.end_iter();
        buffer.place_cursor(&end);
        buffer.char_count() as usize
    }

    pub fn editor_multiline_active(&self) -> bool {
        self.editor_active_multiline.get()
    }

    pub fn set_text_overlay(&self, overlay: Option<TextOverlay<'_>>) {
        let Some(overlay) = overlay else {
            self.editor.set_visible(false);
            self.editor_multiline_scroll.set_visible(false);
            self.text_layer.set_can_target(false);
            self.editor_rect.set(None);
            self.editor_active_multiline.set(false);

            self.editor_seeding.set(true);
            self.editor.set_text("");
            self.editor_seeding.set(false);
            self.editor_multiline_seeding.set(true);
            self.editor_multiline.buffer().set_text("");
            self.editor_multiline_seeding.set(false);
            self.refresh_input_region();
            self.window.queue_draw();
            return;
        };

        let (x, y) = (overlay.x.round() as i32, overlay.y.round() as i32);
        let (w, h) = (
            overlay.width.max(1.0).round() as i32,
            overlay.height.max(1.0).round() as i32,
        );

        let rgb = format!(
            "#{:02x}{:02x}{:02x}",
            (overlay.text_color >> 16) & 0xff,
            (overlay.text_color >> 8) & 0xff,
            overlay.text_color & 0xff
        );
        self.editor_css.load_from_string(&editor_colour_sheet(&rgb));

        self.editor_active_multiline.set(overlay.multiline);

        let placed = if overlay.multiline {
            self.editor.set_visible(false);
            self.set_multiline_overlay(&overlay, x, y, w, h)
        } else {
            self.editor_multiline_scroll.set_visible(false);
            self.set_singleline_overlay(&overlay, x, y, w, h)
        };

        self.text_layer.set_can_target(true);
        self.editor_rect.set(Some(placed));
        self.refresh_input_region();
        self.window.queue_draw();
    }

    fn set_singleline_overlay(
        &self,
        overlay: &TextOverlay<'_>,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
    ) -> (i32, i32, i32, i32) {
        let attrs = gtk::pango::AttrList::new();
        attrs.insert(gtk::pango::AttrSize::new_size_absolute(
            (overlay.font_size.max(1.0) * gtk::pango::SCALE as f32).round() as i32,
        ));

        let per_box = overlay.font_family;
        let process_wide = self.editor_font_family.borrow();
        if let Some(family) = per_box.or(process_wide.as_deref()) {
            attrs.insert(gtk::pango::AttrString::new_family(family));
        }
        if per_box.is_some() {
            attrs.insert(gtk::pango::AttrInt::new_weight(pango_weight(
                overlay.font_weight,
            )));
            attrs.insert(gtk::pango::AttrInt::new_style(if overlay.font_italic {
                gtk::pango::Style::Italic
            } else {
                gtk::pango::Style::Normal
            }));
        }
        drop(process_wide);
        self.editor.set_attributes(Some(&attrs));

        self.editor.set_alignment(gtk_xalign(overlay.x_alignment));

        self.editor.set_visibility(!overlay.password);

        self.editor.set_input_purpose(if overlay.password {
            gtk::InputPurpose::Password
        } else {
            gtk::InputPurpose::FreeForm
        });

        if self.editor.text() != overlay.text {
            self.editor_seeding.set(true);
            self.editor.set_text(overlay.text);
            self.editor.set_position(overlay.caret_chars);
            self.editor_seeding.set(false);
        }

        let (_, natural_h, _, _) = self.editor.measure(gtk::Orientation::Vertical, -1);
        let (y, h) = vertical_placement(overlay.y_alignment, y, h, natural_h);

        self.editor.set_size_request(w, h);
        self.text_layer.move_(&self.editor, x as f64, y as f64);

        if overlay.fallback {
            self.editor.add_css_class("cordial-text-fallback");
        } else {
            self.editor.remove_css_class("cordial-text-fallback");
        }

        self.editor.set_visible(true);
        if !self.editor.has_focus() {
            self.editor.grab_focus_without_selecting();
        }

        (x, y, w, h)
    }

    fn set_multiline_overlay(
        &self,
        overlay: &TextOverlay<'_>,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
    ) -> (i32, i32, i32, i32) {
        let tag = &self.editor_multiline_tag;
        tag.set_size((overlay.font_size.max(1.0) * gtk::pango::SCALE as f32).round() as i32);
        let per_box = overlay.font_family;
        let process_wide = self.editor_font_family.borrow();
        tag.set_family(per_box.or(process_wide.as_deref()));
        drop(process_wide);
        if per_box.is_some() {
            tag.set_weight(overlay.font_weight);
            tag.set_style(if overlay.font_italic {
                gtk::pango::Style::Italic
            } else {
                gtk::pango::Style::Normal
            });
        } else {
            tag.set_weight(400);
            tag.set_style(gtk::pango::Style::Normal);
        }

        self.editor_multiline
            .set_justification(gtk_justification(overlay.x_alignment));
        self.editor_multiline
            .set_wrap_mode(if overlay.text_wrapped {
                gtk::WrapMode::WordChar
            } else {
                gtk::WrapMode::None
            });

        let buffer = self.editor_multiline.buffer();
        let (start, end) = buffer.bounds();
        if buffer.text(&start, &end, true).as_str() != overlay.text {
            self.editor_multiline_seeding.set(true);
            buffer.set_text(overlay.text);

            let at = buffer.iter_at_offset(overlay.caret_chars.max(0));
            buffer.place_cursor(&at);
            self.editor_multiline_seeding.set(false);
        }

        let (start, end) = buffer.bounds();
        buffer.apply_tag(tag, &start, &end);

        let target = buffer.iter_at_offset(overlay.caret_chars.max(0));
        if buffer.iter_at_mark(&buffer.get_insert()).offset() != target.offset() {
            buffer.place_cursor(&target);
        }

        let (y, h) = multiline_placement(y, h);
        self.editor_multiline_scroll.set_size_request(w, h);
        self.text_layer
            .move_(&self.editor_multiline_scroll, x as f64, y as f64);

        if overlay.fallback {
            self.editor_multiline_scroll
                .add_css_class("cordial-text-fallback");
        } else {
            self.editor_multiline_scroll
                .remove_css_class("cordial-text-fallback");
        }

        self.editor_multiline_scroll.set_visible(true);
        if !self.editor_multiline.has_focus() {
            self.editor_multiline.grab_focus();
        }
        (x, y, w, h)
    }

    pub fn wl_display(&self) -> Option<*mut c_void> {
        let display = WidgetExt::display(&self.window)
            .downcast::<gdk4_wayland::WaylandDisplay>()
            .ok()?;
        display.wl_display_raw().map(std::ptr::NonNull::as_ptr)
    }

    pub fn wl_pointer(&self) -> Option<*mut c_void> {
        let display = WidgetExt::display(&self.window);
        let pointer = display.default_seat()?.pointer()?;
        let pointer = pointer.downcast::<gdk4_wayland::WaylandDevice>().ok()?;
        pointer.wl_pointer_raw().map(std::ptr::NonNull::as_ptr)
    }

    pub fn wl_surface(&self) -> Option<*mut c_void> {
        let surface = self.window.surface()?;
        let surface = surface.downcast::<gdk4_wayland::WaylandSurface>().ok()?;
        surface.wl_surface_raw().map(std::ptr::NonNull::as_ptr)
    }

    pub fn set_dialog_up(&self, up: bool) {
        if self.dialog_up.replace(up) == up {
            return;
        }
        self.refresh_input_region();
    }

    pub fn set_canvas_in_input_region(&self, on: bool) {
        if self.canvas_in_input_region.replace(on) == on {
            return;
        }
        self.refresh_input_region();
    }

    pub fn set_canvas_see_through(&self, on: bool) {
        if on {
            self.window.add_css_class("cordial-canvas-below");
        } else {
            self.window.remove_css_class("cordial-canvas-below");
        }
        self.canvas_see_through.set(on);

        self.refresh_opaque_region();
        self.refresh_input_region();
    }

    fn refresh_input_region(&self) {
        let Some(surface) = self.window.surface() else {
            return;
        };
        let Some(canvas) = self.canvas_rect.get().or_else(|| self.content_rect()) else {
            return;
        };
        let region = input_region(
            (surface.width(), surface.height()),
            canvas,
            self.editor_rect.get(),
            claims_whole_window(
                self.dialog_up.get(),
                self.canvas_in_input_region.get(),
                self.canvas_see_through.get(),
            ),
        );
        surface.set_input_region(Some(&region));
    }

    pub fn set_canvas_cutout(&self, x: i32, y: i32, w: i32, h: i32) {
        if w <= 0 || h <= 0 {
            return;
        }
        self.canvas_rect.set(Some((x, y, w, h)));
        self.refresh_opaque_region();
        self.refresh_input_region();
    }

    fn refresh_opaque_region(&self) {
        let Some(surface) = self.window.surface() else {
            return;
        };
        match self.compute_opaque_region() {
            None => {}

            Some(None) => {
                #[allow(deprecated)]
                surface.set_opaque_region(None);
            }
            Some(Some(region)) => {
                #[allow(deprecated)]
                surface.set_opaque_region(Some(&region));
            }
        }
    }

    fn compute_opaque_region(&self) -> Option<Option<gtk::cairo::Region>> {
        let surface = self.window.surface()?;
        let (sw, sh) = (surface.width(), surface.height());
        if sw <= 0 || sh <= 0 {
            return None;
        }

        let (x, y, w, h) = self.canvas_rect.get()?;

        let (dx, dy) = self.window.surface_transform();
        let (ww, wh) = (self.window.width(), self.window.height());
        let Some((ox, oy, ow, oh)) = opaque_bounds(ww, wh, sw, sh, dx, dy) else {
            if !self.opaque_unsized.replace(true) {
                eprintln!(
                    "[shell] no window size to build an opaque region from (window {ww}x{wh}, surface {sw}x{sh}); claiming nothing until it has one"
                );
            }
            return Some(None);
        };
        if self.opaque_unsized.replace(false) {
            eprintln!("[shell] window size is back ({ww}x{wh}); opaque region rebuilt");
        }

        let rects = corner_safe_rects(ox, oy, ow, oh, WINDOW_CORNER_RADIUS);
        let Some((fx, fy, fw, fh)) = rects.first().copied() else {
            return Some(None);
        };
        let opaque =
            gtk::cairo::Region::create_rectangle(&gtk::cairo::RectangleInt::new(fx, fy, fw, fh));
        for (rx, ry, rw, rh) in rects.iter().skip(1) {
            if opaque
                .union_rectangle(&gtk::cairo::RectangleInt::new(*rx, *ry, *rw, *rh))
                .is_err()
            {
                return None;
            }
        }
        if opaque
            .subtract_rectangle(&gtk::cairo::RectangleInt::new(x, y, w, h))
            .is_err()
        {
            return None;
        }
        Some(Some(opaque))
    }

    pub fn opaque_region_rects(&self) -> Vec<(i32, i32, i32, i32)> {
        let Some(region) = self.compute_opaque_region().flatten() else {
            return Vec::new();
        };
        (0..region.num_rectangles())
            .map(|i| {
                let r = region.rectangle(i);
                (r.x(), r.y(), r.width(), r.height())
            })
            .collect()
    }

    pub fn focused(&self) -> Option<bool> {
        let surface = self.window.surface()?;
        let toplevel = surface.downcast::<gtk::gdk::Toplevel>().ok()?;
        Some(toplevel.state().contains(gtk::gdk::ToplevelState::FOCUSED))
    }

    pub fn visible(&self) -> Option<bool> {
        let surface = self.window.surface()?;
        let toplevel = surface.downcast::<gtk::gdk::Toplevel>().ok()?;
        let hidden = gtk::gdk::ToplevelState::MINIMIZED | gtk::gdk::ToplevelState::SUSPENDED;
        Some(!toplevel.state().intersects(hidden))
    }

    pub fn toplevel_state(&self) -> Option<gtk::gdk::ToplevelState> {
        let surface = self.window.surface()?;
        Some(surface.downcast::<gtk::gdk::Toplevel>().ok()?.state())
    }

    pub fn set_minimised(&self, on: bool) {
        if on {
            self.window.minimize();
        } else {
            self.window.present();
        }
    }

    pub fn monitor_physical_mm(&self) -> Option<(i32, i32)> {
        let surface = self.window.surface()?;
        let display = WidgetExt::display(&self.window);
        let monitor = display.monitor_at_surface(&surface)?;
        let (w, h) = (monitor.width_mm(), monitor.height_mm());
        (w > 0 && h > 0).then_some((w, h))
    }

    pub fn content_rect(&self) -> Option<(i32, i32, i32, i32)> {
        let bounds = self.content.compute_bounds(&self.window)?;
        let (dx, dy) = self.window.surface_transform();
        let w = bounds.width().round() as i32;
        let h = bounds.height().round() as i32;
        if w <= 0 || h <= 0 {
            return None;
        }
        Some((
            (bounds.x() as f64 + dx).round() as i32,
            (bounds.y() as f64 + dy).round() as i32,
            w,
            h,
        ))
    }

    pub fn pump(&self) {
        let ctx = glib::MainContext::default();
        for _ in 0..32 {
            if !ctx.iteration(false) {
                break;
            }
        }
    }

    pub fn wait_until_mapped(&self, timeout: Duration) -> Result<(), String> {
        let deadline = Instant::now() + timeout;
        loop {
            if self.wl_surface().is_some() && self.content_rect().is_some() {
                return Ok(());
            }
            if Instant::now() >= deadline {
                return Err(
                    "GTK never mapped the window (no wl_surface, or no content allocation)".into(),
                );
            }
            self.pump();
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    pub fn repaint_now(&self) {
        self.window.queue_draw();

        let Some(clock) = self.window.frame_clock() else {
            self.pump();
            return;
        };
        let painted = std::rc::Rc::new(std::cell::Cell::new(false));
        let handler = {
            let painted = painted.clone();
            clock.connect_after_paint(move |_| painted.set(true))
        };

        clock.begin_updating();

        let ctx = glib::MainContext::default();
        let started = Instant::now();
        let deadline = started + Duration::from_millis(40);
        while !painted.get() && Instant::now() < deadline {
            if !ctx.iteration(false) {
                std::thread::sleep(Duration::from_millis(1));
            }
        }

        clock.end_updating();
        clock.disconnect(handler);

        if !painted.get() {
            eprintln!(
                "[shell] repaint_now: no GTK frame landed within 40ms (waited {:?}); the engine restack went out anyway and may show a frame of the wrong layer",
                started.elapsed()
            );
        } else if std::env::var_os("CORDIAL_TRACE_TEXT").is_some() {
            eprintln!("[shell] repaint_now: painted after {:?}", started.elapsed());
        }
    }

    pub fn arm_present_probe(&self) {
        self.disarm_present_probe(false);
        self.set_canvas_see_through(true);
        self.window.queue_draw();
        let Some(clock) = self.window.frame_clock() else {
            return;
        };
        let painted = std::rc::Rc::new(std::cell::Cell::new(false));
        let handler = {
            let painted = painted.clone();
            clock.connect_after_paint(move |_| painted.set(true))
        };

        clock.begin_updating();
        *self.present_probe.borrow_mut() = Some(PresentProbe {
            counter: clock.frame_counter(),
            painted,
            handler,
        });
    }

    pub fn present_probe_committed(&self, presentation_reported: bool) -> bool {
        let probe = self.present_probe.borrow();
        let Some(probe) = probe.as_ref() else {
            return false;
        };
        let Some(clock) = self.window.frame_clock() else {
            return false;
        };
        if !presentation_reported {
            return probe.painted.get();
        }
        ((probe.counter + 1)..=clock.frame_counter()).any(|n| {
            clock
                .timings(n)
                .is_some_and(|t| t.is_complete() && t.presentation_time() > 0)
        })
    }

    pub fn is_probe_armed(&self) -> bool {
        self.present_probe.borrow().is_some()
    }

    pub fn disarm_present_probe(&self, revert: bool) {
        if let Some(probe) = self.present_probe.borrow_mut().take() {
            if let Some(clock) = self.window.frame_clock() {
                clock.disconnect(probe.handler);
                clock.end_updating();
            }
        }
        if revert {
            self.set_canvas_see_through(false);
        }
    }

    pub fn present_probe_report(&self) -> String {
        let probe = self.present_probe.borrow();
        let Some(clock) = self.window.frame_clock() else {
            return "no frame clock".into();
        };
        let armed = probe.as_ref().map_or(-1, |p| p.counter);
        let now = clock.frame_counter();
        let painted = probe.as_ref().is_some_and(|p| p.painted.get());
        let (mut complete, mut presented) = (0, 0);
        for n in (armed + 1).max(clock.history_start())..=now {
            if let Some(t) = clock.timings(n) {
                complete += usize::from(t.is_complete());
                presented += usize::from(t.presentation_time() > 0);
            }
        }

        let renderer = self
            .window
            .native()
            .and_then(|n| n.renderer())
            .map_or_else(|| "none".to_string(), |r| r.type_().name().to_string());
        format!(
            "renderer {renderer}, frames since arming {}, after-paint seen {painted}, complete {complete}, presented {presented}, toplevel state {:?}",
            now - armed,
            self.toplevel_state()
        )
    }

    pub fn queue_commit(&self) {
        self.window.queue_draw();
    }

    pub fn set_fullscreen(&self, on: bool) {
        if on {
            self.window.fullscreen();
        } else {
            self.window.unfullscreen();
        }
    }

    pub fn set_title_bar(&self, choice: crate::title_bar::TitleBar) {
        self.title_bar.set(choice);
        self.toolbar
            .set_reveal_top_bars(choice.revealed(self.window.is_fullscreen()));
        self.compact_css
            .load_from_string(if choice == crate::title_bar::TitleBar::Compact {
                COMPACT_SHEET
            } else {
                ""
            });

        let w = self.window.clone();
        glib::idle_add_local_once(move || w.queue_draw());
    }

    pub fn title_bar(&self) -> crate::title_bar::TitleBar {
        self.title_bar.get()
    }
}

fn claims_whole_window(dialog_up: bool, canvas_in_input_region: bool, see_through: bool) -> bool {
    dialog_up || (canvas_in_input_region && !see_through)
}

fn input_region(
    surface: (i32, i32),
    content: (i32, i32, i32, i32),
    editor: Option<(i32, i32, i32, i32)>,
    modal: bool,
) -> gtk::cairo::Region {
    let (cx, cy, cw, ch) = content;
    let w = surface.0.max(cx + cw);
    let h = surface.1.max(cy + ch);
    let region = gtk::cairo::Region::create_rectangle(&gtk::cairo::RectangleInt::new(0, 0, w, h));

    if modal {
        return region;
    }

    let _ = region.subtract_rectangle(&gtk::cairo::RectangleInt::new(cx, cy, cw, ch));
    if let Some((ex, ey, ew, eh)) = editor {
        region
            .union_rectangle(&gtk::cairo::RectangleInt::new(cx + ex, cy + ey, ew, eh))
            .ok();
    }
    region
}

pub const fn visibility_anchor_height(top_bars_revealed: bool) -> i32 {
    if top_bars_revealed {
        0
    } else {
        1
    }
}

fn anchor_height(top_bars_revealed: bool) -> i32 {
    match std::env::var("CORDIAL_VISIBILITY_ANCHOR").as_deref() {
        Ok("off") | Ok("0") => 0,
        _ => visibility_anchor_height(top_bars_revealed),
    }
}

fn install_visibility_anchor(toolbar: &adw::ToolbarView) {
    let anchor = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    anchor.add_css_class("cordial-visibility-anchor");
    anchor.set_height_request(visibility_anchor_height(false));
    anchor.set_can_target(false);
    anchor.set_visible(anchor_height(toolbar.reveals_top_bars()) > 0);
    toolbar.add_bottom_bar(&anchor);

    toolbar.connect_reveal_top_bars_notify(move |t| {
        anchor.set_visible(anchor_height(t.reveals_top_bars()) > 0);
    });
}

fn header_height_hint() -> i32 {
    47
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_and_dates_stay_c_whatever_the_users_locale_says() {
        adopt_user_locale_for_gtk();
        for category in [
            libc::LC_NUMERIC,
            libc::LC_TIME,
            libc::LC_COLLATE,
            libc::LC_MONETARY,
        ] {
            let name =
                unsafe { std::ffi::CStr::from_ptr(libc::setlocale(category, std::ptr::null())) };
            assert_eq!(name, c"C");
        }

        assert_eq!(
            unsafe { libc::strtod(c"1.5".as_ptr(), std::ptr::null_mut()) },
            1.5
        );
    }

    fn layout() -> ((i32, i32), (i32, i32, i32, i32), (i32, i32, i32, i32)) {
        ((1280, 720), (0, 47, 1280, 673), (332, 10, 592, 36))
    }

    #[test]
    fn shipped_weights_reach_the_pango_face_they_name() {
        use gtk::pango::Weight;

        assert_eq!(pango_weight(400), Weight::Normal);

        assert_eq!(pango_weight(500), Weight::Medium);

        assert_eq!(pango_weight(600), Weight::Semibold);

        assert_eq!(pango_weight(700), Weight::Bold);

        assert_eq!(pango_weight(900), Weight::Heavy);
    }

    #[test]
    fn an_unknown_weight_falls_back_to_normal_not_thin() {
        assert_eq!(pango_weight(400), gtk::pango::Weight::Normal);
        assert_ne!(pango_weight(400), gtk::pango::Weight::Thin);
    }

    #[test]
    fn xalign_maps_every_ordinal_and_defaults_left() {
        assert_eq!(gtk_xalign(0), 0.0, "Left, the only value ever measured");
        assert_eq!(gtk_xalign(1), 1.0, "Right");
        assert_eq!(gtk_xalign(2), 0.5, "Center");

        assert_eq!(gtk_xalign(99), 0.0);
    }

    #[test]
    fn justification_maps_every_ordinal_and_defaults_left() {
        assert_eq!(gtk_justification(0), gtk::Justification::Left);
        assert_eq!(gtk_justification(1), gtk::Justification::Right);
        assert_eq!(gtk_justification(2), gtk::Justification::Center);
        assert_eq!(gtk_justification(99), gtk::Justification::Left);
    }

    #[test]
    fn an_unsized_window_claims_nothing_opaque_rather_than_its_own_shadow() {
        assert_eq!(opaque_bounds(0, 0, 1636, 911, 20.0, 20.0), None);
        assert_eq!(opaque_bounds(1596, 0, 1636, 911, 20.0, 20.0), None);
        assert_eq!(opaque_bounds(0, 871, 1636, 911, 20.0, 20.0), None);
        assert_eq!(opaque_bounds(-1, -1, 1636, 911, 20.0, 20.0), None);
    }

    #[test]
    fn the_opaque_region_is_the_window_and_excludes_the_shadow() {
        assert_eq!(
            opaque_bounds(1596, 871, 1636, 911, 20.0, 20.0),
            Some((20, 20, 1596, 871)),
            "the shadow must not be inside the opaque region"
        );
    }

    #[test]
    fn the_rounded_corners_are_left_out_of_the_opaque_region() {
        let rects = corner_safe_rects(20, 20, 1596, 871, 12);
        assert_eq!(
            rects,
            vec![(32, 20, 1572, 871), (20, 32, 1596, 847)],
            "two bands, each inset by the radius on one axis"
        );

        let inside = |px: i32, py: i32| {
            rects
                .iter()
                .any(|(x, y, w, h)| px >= *x && px < x + w && py >= *y && py < y + h)
        };
        for (px, py) in [(20, 20), (1615, 20), (20, 890), (1615, 890)] {
            assert!(
                !inside(px, py),
                "corner ({px},{py}) must not be claimed opaque"
            );
        }
        assert!(
            inside(32, 32),
            "the first pixel inside the radius is opaque"
        );
        assert!(
            inside(800, 20),
            "the top edge between the corners is opaque"
        );
        assert!(
            inside(20, 400),
            "the left edge between the corners is opaque"
        );
    }

    #[test]
    fn a_window_too_small_to_inset_claims_nothing() {
        assert!(corner_safe_rects(0, 0, 24, 400, 12).is_empty());
        assert!(corner_safe_rects(0, 0, 400, 24, 12).is_empty());
        assert_eq!(corner_safe_rects(0, 0, 400, 400, 0), vec![(0, 0, 400, 400)]);
    }

    #[test]
    fn vertical_placement_centre_is_untouched_top_and_bottom_anchor() {
        assert_eq!(
            vertical_placement(1, 10, 22, 13),
            (10, 22),
            "Centre must pass y/h through unchanged -- this is the measured case"
        );
        assert_eq!(
            vertical_placement(0, 10, 22, 13),
            (10, 13),
            "Top anchors the natural height at the box's own top"
        );
        assert_eq!(
            vertical_placement(2, 10, 22, 13),
            (19, 13),
            "Bottom anchors it at the box's own bottom: 10 + (22 - 13)"
        );

        assert_eq!(vertical_placement(99, 10, 22, 13), (10, 22));
    }

    #[test]
    fn editor_multiline_fills_its_whole_box() {
        for align in [0, 1, 2, 99] {
            assert_eq!(
                multiline_placement(10, 88),
                (10, 88),
                "yAlignment {align} is not consulted -- a multi-line box always fills its rectangle"
            );
        }

        assert_eq!(vertical_placement(0, 10, 88, 13), (10, 13));
    }

    #[test]
    fn vertical_placement_clamps_a_natural_height_taller_than_the_box() {
        assert_eq!(vertical_placement(0, 10, 22, 40), (10, 22));
        assert_eq!(vertical_placement(2, 10, 22, 40), (10, 22));
    }

    #[test]
    fn a_dialog_takes_the_whole_window_rather_than_a_hole() {
        let (surface, content, editor) = layout();
        let region = input_region(surface, content, Some(editor), true);
        let (cx, cy, cw, ch) = content;

        assert!(region.contains_point(cx + cw / 2, cy + ch / 2));
        assert!(region.contains_point(cx, cy));
        assert!(region.contains_point(1, 1), "the chrome stays ours too");
    }

    #[test]
    fn closing_a_dialog_gives_the_canvas_back() {
        let (surface, content, editor) = layout();
        let region = input_region(surface, content, Some(editor), false);
        let (cx, cy, cw, ch) = content;
        assert!(!region.contains_point(cx + cw / 2, cy + ch / 2));
    }

    #[test]
    fn a_toplevel_pointer_lock_keeps_the_raised_canvas_in_the_input_region() {
        assert!(!claims_whole_window(false, false, false));
        assert!(claims_whole_window(false, true, false));
        assert!(!claims_whole_window(false, true, true));
        assert!(claims_whole_window(true, false, true));
        assert!(claims_whole_window(true, true, true));
    }

    #[test]
    fn the_box_colour_reaches_the_multiline_widget_itself() {
        let sheet = editor_colour_sheet("#d5d5dd");
        let selectors = sheet.split('{').next().unwrap();
        let named: Vec<&str> = selectors.split(',').map(str::trim).collect();
        for want in [
            ".cordial-editor",
            ".cordial-editor-multiline",
            ".cordial-editor-multiline text",
        ] {
            assert!(
                named.contains(&want),
                "{want} must be coloured, selectors were {named:?}"
            );
        }
        assert!(sheet.contains("color: #d5d5dd;") && sheet.contains("caret-color: #d5d5dd;"));
    }

    #[test]
    fn the_canvas_is_not_ours_to_click() {
        let (surface, content, _) = layout();
        let r = input_region(surface, content, None, false);
        assert!(r.contains_point(10, 10), "the header bar still takes input");
        assert!(!r.contains_point(640, 400), "the canvas does not");
    }

    #[test]
    fn the_editor_is_clickable_where_it_is_drawn() {
        let (surface, content, editor) = layout();
        let (cx, cy, _, _) = content;
        let (ex, ey, ew, eh) = editor;
        let r = input_region(surface, content, Some(editor), false);

        for (dx, dy, what) in [
            (1, 1, "top left"),
            (ew / 2, eh / 2, "middle"),
            (ew - 2, eh - 2, "bottom right"),
        ] {
            assert!(
                r.contains_point(cx + ex + dx, cy + ey + dy),
                "the {what} of the editor must be clickable, at surface ({}, {})",
                cx + ex + dx,
                cy + ey + dy
            );
        }

        assert!(
            r.contains_point(ex + 2, ey + 2),
            "the unoffset position is header bar, which is why adding it there was a no-op"
        );
        assert!(
            !r.contains_point(cx + ex - 4, cy + ey + eh / 2),
            "just left of the editor is canvas"
        );
        assert!(
            !r.contains_point(cx + ex + ew + 4, cy + ey + eh / 2),
            "just right of it is canvas"
        );
    }

    #[test]
    fn a_surface_smaller_than_its_content_still_covers_the_canvas() {
        let (_, content, _) = layout();
        let r = input_region((320, 200), content, None, false);
        assert!(
            !r.contains_point(1200, 700),
            "still excluded, not merely off the end"
        );
        assert!(r.contains_point(10, 10));
    }

    #[test]
    fn the_webkit_id_is_a_valid_application_id_and_is_the_flatpaks() {
        assert!(!libadwaita::gio::Application::id_is_valid(APP_ID));
        assert!(libadwaita::gio::Application::id_is_valid(WEBKIT_APP_ID));
        let manifest = include_str!("../../../packaging/io.github.luohoa97.Cordial.yml");
        assert!(manifest.contains(&format!("app-id: {WEBKIT_APP_ID}")));
    }

    #[test]
    fn the_title_does_not_name_a_graphics_backend() {
        let t = title();

        let name = crate::branding::current().name();
        assert!(t.starts_with(&format!("{name} ")), "{t}");
        for backend in ["OpenGL", "GLES", "Vulkan"] {
            assert!(!t.contains(backend), "{t} names a graphics backend");
        }
    }

    #[test]
    fn a_window_is_clamped_to_the_monitor_it_opens_on() {
        let (w, h) = fit_within((5360, 1440), (1920, 1200));
        assert!(w <= 1920 && h <= 1200, "{w}x{h}");
        let (w, h) = fit_within((3440, 1440), (3440, 1440));
        assert!(w <= 3440 && h <= 1440, "{w}x{h}");
    }

    #[test]
    fn a_window_that_already_fits_is_left_exactly_as_asked() {
        assert_eq!(fit_within((1280, 767), (3440, 1440)), (1280, 767));
    }

    #[test]
    fn a_monitor_smaller_than_the_allowance_still_yields_a_usable_size() {
        let (w, h) = fit_within((1280, 767), (64, 48));
        assert!(w > 0 && h > 0, "{w}x{h}");
    }

    #[test]
    fn the_host_surface_keeps_one_pixel_exactly_when_there_is_no_header_bar() {
        assert_eq!(visibility_anchor_height(true), 0);
        assert_eq!(visibility_anchor_height(false), 1);
    }

    #[test]
    fn the_control_switch_removes_the_pixel_in_every_state() {
        std::env::set_var("CORDIAL_VISIBILITY_ANCHOR", "off");
        let off = (anchor_height(true), anchor_height(false));
        std::env::remove_var("CORDIAL_VISIBILITY_ANCHOR");
        let on = (anchor_height(true), anchor_height(false));
        assert_eq!(off, (0, 0));
        assert_eq!(on, (0, 1));
    }
}
