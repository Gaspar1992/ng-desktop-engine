#[cfg(target_os = "linux")]
use gtk4::gdk;
#[cfg(target_os = "linux")]
use gtk4::glib;
#[cfg(target_os = "linux")]
use gtk4::prelude::*;
#[cfg(target_os = "linux")]
use std::sync::OnceLock;

/// Safe handle wrapping a live `gtk4::Widget` (or unit stub off Linux).
#[cfg(target_os = "linux")]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GtkHandle(pub(super) gtk4::Widget);

#[cfg(target_os = "linux")]
impl GtkHandle {
    pub(super) fn from_widget<W: IsA<gtk4::Widget>>(widget: &W) -> Self {
        Self(widget.clone().upcast())
    }

    pub(super) const fn as_widget(&self) -> &gtk4::Widget {
        &self.0
    }

    pub(super) fn downcast_ref<T: IsA<glib::Object>>(&self) -> Option<&T> {
        self.0.dynamic_cast_ref::<T>()
    }
}

/// Non-Linux stub handle preserving cross-platform compilation.
#[cfg(not(target_os = "linux"))]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GtkHandle;

#[cfg(target_os = "linux")]
static TOOLKIT_INIT_OK: OnceLock<bool> = OnceLock::new();

/// Safe GTK4 + Libadwaita display/CSS/icon-theme coordinator for Linux.
#[cfg(target_os = "linux")]
pub struct Gtk4Sys {
    pub(super) display: gdk::Display,
    pub(super) css_provider: gtk4::CssProvider,
    pub(super) icon_theme: gtk4::IconTheme,
    pub(super) adw_initialized: bool,
}

#[cfg(not(target_os = "linux"))]
pub struct Gtk4Sys;

#[cfg(target_os = "linux")]
impl Drop for Gtk4Sys {
    fn drop(&mut self) {
        gtk4::style_context_remove_provider_for_display(&self.display, &self.css_provider);
    }
}

impl Gtk4Sys {
    #[cfg(target_os = "linux")]
    #[must_use]
    pub fn try_load() -> Option<Self> {
        Self::try_load_with_app_id("ng-desktop-app")
    }

    #[cfg(target_os = "linux")]
    #[must_use]
    pub fn try_load_with_app_id(app_id: &str) -> Option<Self> {
        glib::set_prgname(Some(app_id));

        // Libadwaita's `init()` aborts if called concurrently/twice on the same display.
        let toolkit_ready = *TOOLKIT_INIT_OK.get_or_init(|| {
            if std::env::var_os("GSK_RENDERER").is_none()
                && let Some(gsk) =
                    crate::platforms::GpuRendererPreference::from_env().gsk_renderer_value()
            {
                #[allow(unsafe_code)]
                // SAFETY: Called once inside `OnceLock::get_or_init` before GTK spawns threads.
                unsafe {
                    std::env::set_var("GSK_RENDERER", gsk);
                }
            }
            if libadwaita::init().is_ok() {
                return true;
            }
            gtk4::init().is_ok()
        });
        if !toolkit_ready || !gtk4::is_initialized_main_thread() {
            return None;
        }

        let display = gdk::Display::default()?;
        let css_provider = gtk4::CssProvider::new();
        gtk4::style_context_add_provider_for_display(
            &display,
            &css_provider,
            gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
        let icon_theme = gtk4::IconTheme::for_display(&display);

        Some(Self {
            display,
            css_provider,
            icon_theme,
            adw_initialized: libadwaita::is_initialized(),
        })
    }

    #[cfg(not(target_os = "linux"))]
    #[must_use]
    pub const fn try_load() -> Option<Self> {
        None
    }

    #[cfg(not(target_os = "linux"))]
    #[must_use]
    pub const fn try_load_with_app_id(_app_id: &str) -> Option<Self> {
        None
    }
}
