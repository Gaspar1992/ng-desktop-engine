mod commands;
mod hierarchy;
mod widget_factory;

use super::gtk4_callbacks::{
    clear_window_destroyed, drain_pending_events, is_window_destroyed, pack_node_id,
    set_window_prevent_close,
};
use super::gtk4_sys::{Gtk4Sys, GtkHandle};
use crate::desktop::DesktopTheme;
use crate::engine::{
    EventMask, EventPayload, NativeEvent, NodeId, RenderCommand, StyleId, StyleRule,
};
use crate::platforms::PlatformBackend;
use crate::platforms::core::class_style_index::{ClassStyleIndex, ClassStyleOrder};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum GtkWidgetType {
    Window,
    Dialog,
    HeaderBar,
    Scroll,
    Box,
    Grid,
    Separator,
    Label,
    Button,
    Entry,
    Switch,
    CheckButton,
    Slider,
    DropDown,
    Image,
    LevelBar,
    Spinner,
    ProgressBar,
    FlowBox,
    Paned,
    Stack,
    Expander,
    TextView,
    PasswordEntry,
    SearchEntry,
    SpinButton,
    Clamp,
    ListView,
    Popover,
    Canvas,
    Anchor,
}

impl GtkWidgetType {
    pub(super) const fn is_toplevel(self) -> bool {
        matches!(self, Self::Window | Self::Dialog)
    }

    fn from_tag(tag: &str) -> Option<Self> {
        match crate::platforms::WidgetTag::from_tag(tag) {
            crate::platforms::WidgetTag::Window => Some(Self::Window),
            crate::platforms::WidgetTag::Dialog => Some(Self::Dialog),
            crate::platforms::WidgetTag::HeaderBar => Some(Self::HeaderBar),
            crate::platforms::WidgetTag::Scroll => Some(Self::Scroll),
            crate::platforms::WidgetTag::Box => Some(Self::Box),
            crate::platforms::WidgetTag::Grid => Some(Self::Grid),
            crate::platforms::WidgetTag::Separator => Some(Self::Separator),
            crate::platforms::WidgetTag::Label => Some(Self::Label),
            crate::platforms::WidgetTag::Button => Some(Self::Button),
            crate::platforms::WidgetTag::Entry => Some(Self::Entry),
            crate::platforms::WidgetTag::Switch => Some(Self::Switch),
            crate::platforms::WidgetTag::CheckButton => Some(Self::CheckButton),
            crate::platforms::WidgetTag::Slider => Some(Self::Slider),
            crate::platforms::WidgetTag::DropDown => Some(Self::DropDown),
            crate::platforms::WidgetTag::Image => Some(Self::Image),
            crate::platforms::WidgetTag::LevelBar => Some(Self::LevelBar),
            crate::platforms::WidgetTag::Spinner => Some(Self::Spinner),
            crate::platforms::WidgetTag::ProgressBar => Some(Self::ProgressBar),
            crate::platforms::WidgetTag::FlowBox => Some(Self::FlowBox),
            crate::platforms::WidgetTag::Paned => Some(Self::Paned),
            crate::platforms::WidgetTag::Stack => Some(Self::Stack),
            crate::platforms::WidgetTag::Expander => Some(Self::Expander),
            crate::platforms::WidgetTag::TextView => Some(Self::TextView),
            crate::platforms::WidgetTag::PasswordEntry => Some(Self::PasswordEntry),
            crate::platforms::WidgetTag::SearchEntry => Some(Self::SearchEntry),
            crate::platforms::WidgetTag::SpinButton => Some(Self::SpinButton),
            crate::platforms::WidgetTag::Clamp => Some(Self::Clamp),
            crate::platforms::WidgetTag::ListView => Some(Self::ListView),
            crate::platforms::WidgetTag::Popover => Some(Self::Popover),
            crate::platforms::WidgetTag::Canvas => Some(Self::Canvas),
            crate::platforms::WidgetTag::Anchor => Some(Self::Anchor),
            crate::platforms::WidgetTag::Unknown => None,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub(super) struct DialogConfig {
    pub(super) modal: bool,
    pub(super) transient_for: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub(super) struct PopoverConfig {
    pub(super) open: bool,
    pub(super) anchor: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum WidgetVisibility {
    Visible,
    Hidden,
}

impl WidgetVisibility {
    pub(super) const fn from_bool(visible: bool) -> Self {
        if visible { Self::Visible } else { Self::Hidden }
    }

    pub(super) const fn is_visible(self) -> bool {
        matches!(self, Self::Visible)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum LabelTextMode {
    Plain,
    PangoMarkup,
}

pub(super) struct NativeGtkWidget {
    pub(super) handle: Option<GtkHandle>,
    pub(super) kind: GtkWidgetType,
    pub(super) children: Vec<NodeId>,
    /// Indeterminate progress bars are pulsed from the event pump (GTK has no auto-pulse).
    pub(super) pulsing: bool,
    /// Tracks explicit width/height requests so updating one dimension preserves the other.
    pub(super) size_request: (i32, i32),
    /// Tracks whether native OS drag-and-drop (`GtkDropTarget`) is enabled on this widget.
    pub(super) drop_target: bool,
    /// Tracks programmatic scroll offset (`scroll-to="x,y"`) and anchor (`scroll-anchor="id"`).
    pub(super) scroll_position: Option<(i32, i32)>,
    pub(super) scroll_anchor: Option<String>,
    /// Tracks which optional GTK4 `EventControllers` are currently attached to this widget.
    pub(super) attached_events: EventMask,
    /// When true on a toplevel (`Window`/`Dialog`), `close-request` notifies JS and prevents OS destruction until `close-window`.
    pub(super) prevent_close: bool,
    /// Dialog modality and transient parent metadata.
    pub(super) dialog: DialogConfig,
    /// Explicit column count for `GtkGrid` parents (`columns` / `max-children`), and optional child cell (`col`/`row`).
    pub(super) grid_columns: i32,
    pub(super) grid_col: Option<i32>,
    pub(super) grid_row: Option<i32>,
    /// Popover open state and optional anchor ID metadata.
    pub(super) popover: PopoverConfig,
    /// Tracks explicit visibility flag (notably to defer presenting hidden dialogs until visible=true).
    pub(super) visibility: WidgetVisibility,
    /// Tracks `(min, max)` numeric bounds for `Slider`, `SpinButton`, and `LevelBar`.
    pub(super) value_range: (f64, f64),
    /// Cached DOM `id` / `name` attribute (used for named `GtkStack` pages).
    pub(super) dom_id: Option<String>,
    /// Active page name requested on a `GtkStack` container.
    pub(super) active_stack_page: Option<String>,
    /// Whether `GtkLabel` text should be parsed as Pango markup (`gtk_label_set_markup`).
    pub(super) text_mode: LabelTextMode,
}

type WindowStateSnapshot = (i32, i32, bool, bool, i32);

/// Concrete Linux GTK4 + Libadwaita platform adapter backed by `libgtk-4.so.1`.
pub struct GtkLinuxBackend {
    pub flushed_frames: u64,
    app_id: String,
    icon_search_dir: String,
    pub(super) gtk: Option<Gtk4Sys>,
    pub(super) widgets: HashMap<NodeId, NativeGtkWidget>,
    pub(super) styles: HashMap<StyleId, StyleRule>,
    pub(super) class_style_index: ClassStyleIndex,
    pub(super) node_classes: HashMap<NodeId, Vec<String>>,
    pub(super) header_titles: HashMap<NodeId, (String, String)>,
    pub(super) dom_id_to_node: HashMap<String, NodeId>,
    pub(super) node_dom_ids: HashMap<NodeId, Vec<String>>,
    pub(super) parent_of: HashMap<NodeId, NodeId>,
    pub(super) css_dirty: bool,
    last_css_hash: u64,
    css_reload_count: u64,
    pub(super) active_theme: DesktopTheme,
    pub(super) viewport_width: i32,
    pending_viewport_width: std::cell::Cell<Option<i32>>,
    pulse_tick: std::cell::Cell<u32>,
    window_states: std::cell::RefCell<HashMap<NodeId, WindowStateSnapshot>>,
    pub(super) pending_scroll_nodes: std::cell::RefCell<std::collections::HashSet<NodeId>>,
}

impl Drop for GtkLinuxBackend {
    fn drop(&mut self) {
        let drained: Vec<(NodeId, NativeGtkWidget)> = self.widgets.drain().collect();
        for &(id, ref widget) in &drained {
            if widget.kind.is_toplevel() {
                set_window_prevent_close(pack_node_id(id), false);
            }
        }
        let Some(gtk) = &self.gtk else {
            return;
        };
        let has_open_windows = gtk.open_window_count() > 0;
        if has_open_windows {
            for (_, widget) in &drained {
                if widget.kind == GtkWidgetType::Popover
                    && let Some(ref handle) = widget.handle
                {
                    gtk.popover_detach(handle);
                }
            }
        }
        for &(id, ref widget) in &drained {
            if widget.kind.is_toplevel() {
                let packed = pack_node_id(id);
                if has_open_windows
                    && !is_window_destroyed(packed)
                    && let Some(ref handle) = widget.handle
                {
                    gtk.destroy_window(handle);
                }
                clear_window_destroyed(packed);
            }
        }
    }
}

impl Default for GtkLinuxBackend {
    fn default() -> Self {
        Self::new()
    }
}

impl GtkLinuxBackend {
    pub fn new() -> Self {
        Self::with_app_config("ng-desktop-app", "icons")
    }

    /// Initializes the GTK4 backend binding `g_set_prgname` and custom icon theme search paths
    /// from the resolved application configuration rather than hardcoded literals.
    pub fn with_app_config(app_id: &str, icon_search_dir: &str) -> Self {
        Self {
            flushed_frames: 0,
            app_id: String::from(app_id),
            icon_search_dir: String::from(icon_search_dir),
            gtk: Gtk4Sys::try_load_with_app_id(app_id),
            widgets: HashMap::new(),
            styles: HashMap::new(),
            class_style_index: ClassStyleIndex::new(ClassStyleOrder::IdOnly),
            node_classes: HashMap::new(),
            header_titles: HashMap::new(),
            dom_id_to_node: HashMap::new(),
            node_dom_ids: HashMap::new(),
            parent_of: HashMap::new(),
            css_dirty: false,
            last_css_hash: 0,
            css_reload_count: 0,
            active_theme: DesktopTheme::Dark,
            viewport_width: 1020,
            pending_viewport_width: std::cell::Cell::new(None),
            pulse_tick: std::cell::Cell::new(0),
            window_states: std::cell::RefCell::new(HashMap::new()),
            pending_scroll_nodes: std::cell::RefCell::new(std::collections::HashSet::new()),
        }
    }

    pub fn new_headless() -> Self {
        Self {
            flushed_frames: 0,
            app_id: String::from("ng-desktop-app"),
            icon_search_dir: String::from("icons"),
            gtk: None,
            widgets: HashMap::new(),
            styles: HashMap::new(),
            class_style_index: ClassStyleIndex::new(ClassStyleOrder::IdOnly),
            node_classes: HashMap::new(),
            header_titles: HashMap::new(),
            dom_id_to_node: HashMap::new(),
            node_dom_ids: HashMap::new(),
            parent_of: HashMap::new(),
            css_dirty: false,
            last_css_hash: 0,
            css_reload_count: 0,
            active_theme: DesktopTheme::Dark,
            viewport_width: 1020,
            pending_viewport_width: std::cell::Cell::new(None),
            pulse_tick: std::cell::Cell::new(0),
            window_states: std::cell::RefCell::new(HashMap::new()),
            pending_scroll_nodes: std::cell::RefCell::new(std::collections::HashSet::new()),
        }
    }

    #[must_use]
    pub const fn active_theme(&self) -> DesktopTheme {
        self.active_theme
    }

    #[must_use]
    pub fn app_id(&self) -> &str {
        &self.app_id
    }

    #[must_use]
    pub fn icon_search_dir(&self) -> &str {
        &self.icon_search_dir
    }

    pub fn is_native_display_active(&self) -> bool {
        self.gtk.is_some()
    }

    pub fn open_window_count(&self) -> u32 {
        let Some(gtk) = &self.gtk else {
            return 0;
        };
        let raw_count = gtk.open_window_count();
        if raw_count == 0 {
            return 0;
        }
        let has_tracked_toplevels = self.widgets.values().any(|w| w.kind.is_toplevel());
        if !has_tracked_toplevels {
            return raw_count;
        }
        let visible_count = self
            .widgets
            .iter()
            .filter(|(id, widget)| {
                widget.kind.is_toplevel()
                    && widget.handle.as_ref().is_some_and(|handle| {
                        !is_window_destroyed(pack_node_id(**id)) && gtk.widget_is_visible(handle)
                    })
            })
            .count();
        u32::try_from(visible_count).unwrap_or(u32::MAX)
    }

    pub fn widget_count(&self) -> usize {
        self.widgets.len()
    }

    /// Returns the ordered child `NodeId` slice tracked for a container widget.
    #[must_use]
    pub fn widget_children(&self, id: NodeId) -> Option<&[NodeId]> {
        self.widgets.get(&id).map(|w| w.children.as_slice())
    }

    /// Returns how many times the GTK CSS stylesheet has been rebuilt and reloaded.
    #[must_use]
    pub const fn css_reload_count(&self) -> u64 {
        self.css_reload_count
    }

    pub fn is_drop_target(&self, node: NodeId) -> bool {
        self.widgets.get(&node).is_some_and(|w| w.drop_target)
    }

    pub fn scroll_position(&self, node: NodeId) -> Option<(i32, i32)> {
        self.widgets.get(&node).and_then(|w| w.scroll_position)
    }

    pub fn scroll_anchor(&self, node: NodeId) -> Option<&str> {
        self.widgets
            .get(&node)
            .and_then(|w| w.scroll_anchor.as_deref())
    }

    #[must_use]
    pub fn attached_event_mask(&self, node: NodeId) -> EventMask {
        self.widgets
            .get(&node)
            .map_or(EventMask::NONE, |w| w.attached_events)
    }

    #[must_use]
    pub fn is_prevent_close(&self, node: NodeId) -> bool {
        self.widgets.get(&node).is_some_and(|w| w.prevent_close)
    }

    #[must_use]
    pub fn is_modal(&self, node: NodeId) -> bool {
        self.widgets.get(&node).is_some_and(|w| w.dialog.modal)
    }

    #[must_use]
    pub fn transient_for(&self, node: NodeId) -> Option<&str> {
        self.widgets
            .get(&node)
            .and_then(|w| w.dialog.transient_for.as_deref())
    }

    #[must_use]
    pub fn is_popover_open(&self, node: NodeId) -> bool {
        self.widgets.get(&node).is_some_and(|w| w.popover.open)
    }

    #[must_use]
    pub fn popover_anchor(&self, node: NodeId) -> Option<&str> {
        self.widgets
            .get(&node)
            .and_then(|w| w.popover.anchor.as_deref())
    }

    #[must_use]
    pub fn toplevel_count(&self) -> usize {
        self.widgets
            .values()
            .filter(|w| w.kind.is_toplevel())
            .count()
    }

    pub fn step_event_loop(&self, may_block: bool) -> Vec<NodeId> {
        self.step_native_events(may_block)
            .into_iter()
            .map(|ev| ev.node)
            .collect()
    }

    pub fn step_native_events(&self, may_block: bool) -> Vec<NativeEvent> {
        if let Some(gtk) = &self.gtk {
            gtk.step_main_context(may_block);
            let pending_scrolls: Vec<NodeId> =
                self.pending_scroll_nodes.borrow_mut().drain().collect();
            for node_id in pending_scrolls {
                if let Some(w) = self.widgets.get(&node_id)
                    && w.kind == GtkWidgetType::Scroll
                    && let (Some(h), Some((x, y))) = (&w.handle, w.scroll_position)
                {
                    gtk.set_scroll_position(h, x, y);
                }
            }
        } else {
            self.pending_scroll_nodes.borrow_mut().clear();
        }
        let mut events = drain_pending_events();
        events.retain(|ev| self.widgets.contains_key(&ev.node));
        // ~60ms cadence at the 16ms pump rate: keeps indeterminate bars animating.
        let tick = self.pulse_tick.get().wrapping_add(1);
        self.pulse_tick.set(tick);
        if tick.is_multiple_of(4)
            && let Some(gtk) = &self.gtk
        {
            for widget in self.widgets.values().filter(|w| w.pulsing) {
                if let Some(ref handle) = widget.handle {
                    gtk.pulse_progress_bar(handle);
                }
            }
        }
        if let Some(gtk) = &self.gtk {
            for ev in &mut events {
                if ev.payload != EventPayload::None {
                    continue;
                }
                if let Some(widget) = self.widgets.get(&ev.node)
                    && let Some(ref handle) = widget.handle
                {
                    ev.payload = match widget.kind {
                        GtkWidgetType::Entry
                        | GtkWidgetType::SearchEntry
                        | GtkWidgetType::PasswordEntry => {
                            EventPayload::Text(gtk.get_entry_text(handle))
                        }
                        GtkWidgetType::TextView => {
                            EventPayload::Text(gtk.get_text_view_text(handle))
                        }
                        GtkWidgetType::Switch => EventPayload::Bool(gtk.get_switch_active(handle)),
                        GtkWidgetType::CheckButton => {
                            EventPayload::Bool(gtk.get_check_button_active(handle))
                        }
                        GtkWidgetType::Slider => EventPayload::Int(gtk.get_slider_value(handle)),
                        GtkWidgetType::SpinButton => {
                            EventPayload::Int(gtk.get_spin_button_value(handle))
                        }
                        GtkWidgetType::DropDown => {
                            EventPayload::Int(gtk.get_drop_down_selected(handle))
                        }
                        GtkWidgetType::Expander => {
                            EventPayload::Bool(gtk.get_expander_expanded(handle))
                        }
                        GtkWidgetType::Scroll if ev.event_name == "scroll" => gtk
                            .scroll_metrics_json(handle)
                            .map_or(EventPayload::None, EventPayload::Text),
                        _ => EventPayload::None,
                    };
                }
            }
        }
        self.poll_window_lifecycle_events(&mut events);
        events
    }

    fn poll_window_lifecycle_events(&self, events: &mut Vec<NativeEvent>) {
        let Some(gtk) = &self.gtk else { return };
        if gtk.open_window_count() == 0 {
            self.window_states.borrow_mut().clear();
            return;
        }
        let mut prev_states = self.window_states.borrow_mut();
        for (&id, widget) in &self.widgets {
            if !widget.kind.is_toplevel() {
                continue;
            }
            if is_window_destroyed(pack_node_id(id)) {
                prev_states.remove(&id);
                continue;
            }
            let Some(ref handle) = widget.handle else {
                continue;
            };
            let (w, h) = gtk.widget_size(handle);
            if w <= 0 || h <= 0 {
                continue;
            }
            let (maximized, active) = gtk.window_flags(handle);
            let scale_factor = gtk.widget_scale_factor(handle);
            let prev = prev_states.get(&id).copied();
            if prev.is_none_or(|(pw, ph, pm, _, _)| pw != w || ph != h || pm != maximized) {
                self.pending_viewport_width.set(Some(w));
                events.push(NativeEvent {
                    node: id,
                    event_name: String::from("resize"),
                    payload: EventPayload::Text(format!(
                        r#"{{"width":{w},"height":{h},"maximized":{maximized}}}"#
                    )),
                });
            }
            if prev.is_some_and(|(_, _, pm, _, _)| pm != maximized) {
                events.push(NativeEvent {
                    node: id,
                    event_name: String::from("maximize"),
                    payload: EventPayload::Bool(maximized),
                });
            }
            if prev.is_some_and(|(_, _, _, pa, _)| pa != active) {
                events.push(NativeEvent {
                    node: id,
                    event_name: String::from(if active { "focus" } else { "blur" }),
                    payload: EventPayload::Bool(active),
                });
            }
            if prev.is_none_or(|(_, _, _, _, ps)| ps != scale_factor) {
                events.push(NativeEvent {
                    node: id,
                    event_name: String::from("display-changed"),
                    payload: EventPayload::Text(format!(
                        r#"{{"scaleFactor":{scale_factor},"width":{w},"height":{h}}}"#
                    )),
                });
            }
            prev_states.insert(id, (w, h, maximized, active, scale_factor));
        }
    }
}

impl PlatformBackend for GtkLinuxBackend {
    fn backend_name(&self) -> &str {
        if self.gtk.is_some() {
            "Linux GTK4 Native (libgtk-4.so.1)"
        } else {
            "Linux GTK4 + Libadwaita"
        }
    }

    fn map_native_widget(&self, tag: &str) -> &'static str {
        match crate::platforms::WidgetTag::from_tag(tag) {
            crate::platforms::WidgetTag::Window => "AdwApplicationWindow",
            crate::platforms::WidgetTag::Dialog => "AdwDialog",
            crate::platforms::WidgetTag::HeaderBar => "AdwHeaderBar",
            crate::platforms::WidgetTag::Scroll => "GtkScrolledWindow",
            crate::platforms::WidgetTag::Box => "GtkBox",
            crate::platforms::WidgetTag::Grid => "GtkGrid",
            crate::platforms::WidgetTag::Separator => "GtkSeparator",
            crate::platforms::WidgetTag::Label => "GtkLabel",
            crate::platforms::WidgetTag::Button => "GtkButton",
            crate::platforms::WidgetTag::Entry => "GtkEntry",
            crate::platforms::WidgetTag::Switch => "GtkSwitch",
            crate::platforms::WidgetTag::CheckButton => "GtkCheckButton",
            crate::platforms::WidgetTag::Slider => "GtkScale",
            crate::platforms::WidgetTag::DropDown => "GtkDropDown",
            crate::platforms::WidgetTag::Image => "GtkPicture",
            crate::platforms::WidgetTag::LevelBar => "GtkLevelBar",
            crate::platforms::WidgetTag::Spinner => "GtkSpinner",
            crate::platforms::WidgetTag::ProgressBar => "GtkProgressBar",
            crate::platforms::WidgetTag::FlowBox => "GtkFlowBox",
            crate::platforms::WidgetTag::Paned => "GtkPaned",
            crate::platforms::WidgetTag::Stack => "GtkStack",
            crate::platforms::WidgetTag::Expander => "GtkExpander",
            crate::platforms::WidgetTag::TextView => "GtkTextView",
            crate::platforms::WidgetTag::PasswordEntry => "GtkPasswordEntry",
            crate::platforms::WidgetTag::SearchEntry => "GtkSearchEntry",
            crate::platforms::WidgetTag::SpinButton => "GtkSpinButton",
            crate::platforms::WidgetTag::Clamp => "AdwClamp",
            crate::platforms::WidgetTag::ListView => "GtkListBox",
            crate::platforms::WidgetTag::Popover => "GtkPopover",
            crate::platforms::WidgetTag::Canvas => "GtkDrawingArea",
            crate::platforms::WidgetTag::Anchor => "GtkAnchorComment",
            crate::platforms::WidgetTag::Unknown => "GtkWidget",
        }
    }

    fn is_native_display_active(&self) -> bool {
        Self::is_native_display_active(self)
    }

    fn open_window_count(&self) -> u32 {
        Self::open_window_count(self)
    }

    fn is_ffi_driver_loaded(&self) -> bool {
        Self::is_native_display_active(self)
    }

    fn step_native_events(&self, may_block: bool) -> Vec<NativeEvent> {
        Self::step_native_events(self, may_block)
    }

    fn gpu_telemetry_summary(&self) -> String {
        let pref = crate::platforms::GpuRendererPreference::from_env();
        let gsk = pref.gsk_renderer_value().unwrap_or("os-default");
        format!(
            "preference={} gsk_renderer={} hardware_accel={}",
            pref.as_str(),
            gsk,
            pref.prefers_hardware_acceleration()
        )
    }

    fn flush_commands(&mut self, commands: &[RenderCommand]) {
        if let Some(new_w) = self.pending_viewport_width.take() {
            self.set_viewport_width(new_w);
        }
        if commands.is_empty() && !self.css_dirty {
            return;
        }
        if !commands.is_empty() {
            self.flushed_frames += 1;
            crate::platforms::trace_flush_commands(
                self.backend_name(),
                self.flushed_frames,
                commands,
                |tag| self.map_native_widget(tag),
            );
            for cmd in commands {
                self.apply_command_to_gtk(cmd);
            }
        }
        if self.css_dirty {
            let stylesheet = self.rebuild_css_stylesheet();
            let css_hash = fnv1a_64(stylesheet.as_bytes());
            if css_hash != self.last_css_hash {
                if let Some(gtk) = &self.gtk {
                    gtk.load_css(&stylesheet);
                }
                self.last_css_hash = css_hash;
                self.css_reload_count += 1;
            }
            self.css_dirty = false;
        }
    }
}

fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(0x0100_0000_01b3_u64);
    }
    hash
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platforms::PlatformBackend;

    static LIVE_GTK_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    fn lock_live_gtk() -> std::sync::MutexGuard<'static, ()> {
        LIVE_GTK_LOCK
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    #[test]
    fn grid_reflows_cells_cleanly_after_remove_insert_and_columns_change() {
        let _guard = lock_live_gtk();
        let mut backend = GtkLinuxBackend::new();
        let grid = NodeId {
            index: 1,
            generation: 1,
        };
        let cards: Vec<NodeId> = (2..=7)
            .map(|i| NodeId {
                index: i,
                generation: 1,
            })
            .collect();

        let mut cmds = vec![
            RenderCommand::CreateWidget {
                id: grid,
                tag: String::from("ng-grid"),
            },
            RenderCommand::SetAttribute {
                node: grid,
                key: String::from("columns"),
                value: String::from("2"),
            },
        ];
        for &c in &cards {
            cmds.push(RenderCommand::CreateWidget {
                id: c,
                tag: String::from("ng-box"),
            });
            cmds.push(RenderCommand::AppendChild {
                parent: grid,
                child: c,
            });
        }
        backend.flush_commands(&cmds);

        // Remove top row (cards[0], cards[1]) and insert two new cards at the bottom, like virtual grid scrolling down.
        let c8 = NodeId {
            index: 8,
            generation: 1,
        };
        let c9 = NodeId {
            index: 9,
            generation: 1,
        };
        backend.flush_commands(&[
            RenderCommand::RemoveChild {
                parent: grid,
                child: cards[0],
            },
            RenderCommand::RemoveChild {
                parent: grid,
                child: cards[1],
            },
            RenderCommand::CreateWidget {
                id: c8,
                tag: String::from("ng-box"),
            },
            RenderCommand::CreateWidget {
                id: c9,
                tag: String::from("ng-box"),
            },
            RenderCommand::InsertBefore {
                parent: grid,
                child: c8,
                ref_child: None,
            },
            RenderCommand::InsertBefore {
                parent: grid,
                child: c9,
                ref_child: None,
            },
        ]);

        let expected_order = [cards[2], cards[3], cards[4], cards[5], c8, c9];
        assert_eq!(backend.widgets[&grid].children, expected_order);

        let cells_2col: Vec<(i32, i32)> = expected_order
            .iter()
            .enumerate()
            .map(|(idx, &id)| backend.resolve_grid_cell(grid, id, i32::try_from(idx).unwrap()))
            .collect();
        assert_eq!(
            cells_2col,
            vec![(0, 0), (1, 0), (0, 1), (1, 1), (0, 2), (1, 2)]
        );

        // Change columns to 3 -> cells must reflow into 2 rows of 3 without overlap
        backend.flush_commands(&[RenderCommand::SetAttribute {
            node: grid,
            key: String::from("columns"),
            value: String::from("3"),
        }]);
        let cells_3col: Vec<(i32, i32)> = expected_order
            .iter()
            .enumerate()
            .map(|(idx, &id)| backend.resolve_grid_cell(grid, id, i32::try_from(idx).unwrap()))
            .collect();
        assert_eq!(
            cells_3col,
            vec![(0, 0), (1, 0), (2, 0), (0, 1), (1, 1), (2, 1)]
        );
    }

    #[test]
    fn text_view_set_text_updates_and_handles_repeated_values_cleanly() {
        let _guard = lock_live_gtk();
        let mut backend = GtkLinuxBackend::new();
        let tv = NodeId {
            index: 1,
            generation: 0,
        };
        backend.flush_commands(&[
            RenderCommand::CreateWidget {
                id: tv,
                tag: String::from("ng-text-view"),
            },
            RenderCommand::SetText {
                id: tv,
                text: String::from("# README\nLine 1\nLine 2"),
            },
            RenderCommand::SetText {
                id: tv,
                text: String::from("# README\nLine 1\nLine 2"),
            },
            RenderCommand::SetText {
                id: tv,
                text: String::from("{\n  \"ok\": true\n}"),
            },
        ]);
        if let (Some(gtk), Some(handle)) = (&backend.gtk, &backend.widgets[&tv].handle) {
            assert_eq!(gtk.get_text_view_text(handle), "{\n  \"ok\": true\n}");
        }
    }

    #[test]
    fn popover_anchors_to_explicit_dom_id_and_entry_skips_redundant_writes() {
        let _guard = lock_live_gtk();
        let mut backend = GtkLinuxBackend::new();
        let box_id = NodeId {
            index: 1,
            generation: 0,
        };
        let btn_id = NodeId {
            index: 2,
            generation: 0,
        };
        let pop_id = NodeId {
            index: 3,
            generation: 0,
        };
        let entry_id = NodeId {
            index: 4,
            generation: 0,
        };

        backend.flush_commands(&[
            RenderCommand::CreateWidget {
                id: box_id,
                tag: String::from("ng-box"),
            },
            RenderCommand::CreateWidget {
                id: btn_id,
                tag: String::from("ng-button"),
            },
            RenderCommand::SetAttribute {
                node: btn_id,
                key: String::from("id"),
                value: String::from("btn_quick_actions"),
            },
            RenderCommand::CreateWidget {
                id: pop_id,
                tag: String::from("ng-popover"),
            },
            RenderCommand::SetAttribute {
                node: pop_id,
                key: String::from("anchor"),
                value: String::from("btn_quick_actions"),
            },
            RenderCommand::AppendChild {
                parent: box_id,
                child: btn_id,
            },
            RenderCommand::AppendChild {
                parent: box_id,
                child: pop_id,
            },
            RenderCommand::CreateWidget {
                id: entry_id,
                tag: String::from("ng-entry"),
            },
            RenderCommand::SetText {
                id: entry_id,
                text: String::from("workspace/workbench.json"),
            },
            RenderCommand::SetText {
                id: entry_id,
                text: String::from("workspace/workbench.json"),
            },
        ]);

        assert_eq!(backend.popover_anchor(pop_id), Some("btn_quick_actions"));
        assert_eq!(
            backend.dom_id_to_node.get("btn_quick_actions"),
            Some(&btn_id)
        );
        if let (Some(gtk), Some(handle)) = (&backend.gtk, &backend.widgets[&entry_id].handle) {
            assert_eq!(gtk.get_entry_text(handle), "workspace/workbench.json");
        }
    }

    #[test]
    fn box_insert_before_after_anchored_popover_attaches_real_children_cleanly() {
        let _guard = lock_live_gtk();
        let mut backend = GtkLinuxBackend::new();
        let box_id = NodeId {
            index: 1,
            generation: 0,
        };
        let quick_btn = NodeId {
            index: 2,
            generation: 0,
        };
        let popover_id = NodeId {
            index: 3,
            generation: 0,
        };
        let anchor_id = NodeId {
            index: 4,
            generation: 0,
        };
        let file1_id = NodeId {
            index: 5,
            generation: 0,
        };
        let file2_id = NodeId {
            index: 6,
            generation: 0,
        };

        backend.flush_commands(&[
            RenderCommand::CreateWidget {
                id: box_id,
                tag: String::from("ng-box"),
            },
            RenderCommand::CreateWidget {
                id: quick_btn,
                tag: String::from("ng-button"),
            },
            RenderCommand::SetAttribute {
                node: quick_btn,
                key: String::from("id"),
                value: String::from("btn_quick_actions"),
            },
            RenderCommand::CreateWidget {
                id: popover_id,
                tag: String::from("ng-popover"),
            },
            RenderCommand::SetAttribute {
                node: popover_id,
                key: String::from("anchor"),
                value: String::from("btn_quick_actions"),
            },
            RenderCommand::CreateComment {
                id: anchor_id,
                text: String::from("for-anchor"),
            },
            RenderCommand::AppendChild {
                parent: box_id,
                child: quick_btn,
            },
            RenderCommand::AppendChild {
                parent: box_id,
                child: popover_id,
            },
            RenderCommand::AppendChild {
                parent: box_id,
                child: anchor_id,
            },
            RenderCommand::CreateWidget {
                id: file1_id,
                tag: String::from("ng-button"),
            },
            RenderCommand::CreateWidget {
                id: file2_id,
                tag: String::from("ng-button"),
            },
            RenderCommand::InsertBefore {
                parent: box_id,
                child: file1_id,
                ref_child: Some(anchor_id),
            },
            RenderCommand::InsertBefore {
                parent: box_id,
                child: file2_id,
                ref_child: Some(anchor_id),
            },
        ]);

        assert_eq!(
            backend.widgets[&box_id].children,
            vec![quick_btn, popover_id, file1_id, file2_id, anchor_id]
        );
        if let (Some(gtk), Some(box_h), Some(f1_h), Some(f2_h)) = (
            &backend.gtk,
            &backend.widgets[&box_id].handle,
            &backend.widgets[&file1_id].handle,
            &backend.widgets[&file2_id].handle,
        ) {
            assert_eq!(gtk.widget_parent(f1_h).as_ref(), Some(box_h));
            assert_eq!(gtk.widget_parent(f2_h).as_ref(), Some(box_h));
        }
    }

    #[test]
    fn stack_registers_children_by_dom_id_and_switches_visible_page() {
        let _guard = lock_live_gtk();
        let mut backend = GtkLinuxBackend::new();
        let stack_id = NodeId {
            index: 1,
            generation: 0,
        };
        let editor_id = NodeId {
            index: 2,
            generation: 0,
        };
        let logs_id = NodeId {
            index: 3,
            generation: 0,
        };
        let prefs_id = NodeId {
            index: 4,
            generation: 0,
        };

        backend.flush_commands(&[
            RenderCommand::CreateWidget {
                id: stack_id,
                tag: String::from("ng-stack"),
            },
            RenderCommand::SetAttribute {
                node: stack_id,
                key: String::from("active-page"),
                value: String::from("logs"),
            },
            RenderCommand::CreateWidget {
                id: editor_id,
                tag: String::from("ng-box"),
            },
            RenderCommand::SetAttribute {
                node: editor_id,
                key: String::from("id"),
                value: String::from("editor"),
            },
            RenderCommand::CreateWidget {
                id: logs_id,
                tag: String::from("ng-box"),
            },
            RenderCommand::SetAttribute {
                node: logs_id,
                key: String::from("id"),
                value: String::from("logs"),
            },
            RenderCommand::CreateWidget {
                id: prefs_id,
                tag: String::from("ng-box"),
            },
            RenderCommand::SetAttribute {
                node: prefs_id,
                key: String::from("id"),
                value: String::from("preferences"),
            },
            RenderCommand::AppendChild {
                parent: stack_id,
                child: editor_id,
            },
            RenderCommand::AppendChild {
                parent: stack_id,
                child: logs_id,
            },
            RenderCommand::AppendChild {
                parent: stack_id,
                child: prefs_id,
            },
            RenderCommand::SetAttribute {
                node: stack_id,
                key: String::from("active-page"),
                value: String::from("preferences"),
            },
        ]);

        assert_eq!(
            backend.widgets[&editor_id].dom_id.as_deref(),
            Some("editor")
        );
        assert_eq!(backend.widgets[&logs_id].dom_id.as_deref(), Some("logs"));
        assert_eq!(
            backend.widgets[&prefs_id].dom_id.as_deref(),
            Some("preferences")
        );
        assert_eq!(
            backend.widgets[&stack_id].active_stack_page.as_deref(),
            Some("preferences")
        );
    }

    #[test]
    fn scroll_to_attribute_applies_gtk_adjustment_position_and_clears_pending() {
        let _guard = lock_live_gtk();
        let mut backend = GtkLinuxBackend::new();
        let scroll_id = NodeId {
            index: 1,
            generation: 0,
        };
        let box_id = NodeId {
            index: 2,
            generation: 0,
        };
        let spacer_id = NodeId {
            index: 3,
            generation: 0,
        };
        backend.flush_commands(&[
            RenderCommand::CreateWidget {
                id: scroll_id,
                tag: String::from("ng-scroll"),
            },
            RenderCommand::CreateWidget {
                id: box_id,
                tag: String::from("ng-box"),
            },
            RenderCommand::CreateWidget {
                id: spacer_id,
                tag: String::from("ng-box"),
            },
            RenderCommand::SetAttribute {
                node: spacer_id,
                key: String::from("height"),
                value: String::from("2400"),
            },
            RenderCommand::AppendChild {
                parent: box_id,
                child: spacer_id,
            },
            RenderCommand::AppendChild {
                parent: scroll_id,
                child: box_id,
            },
            RenderCommand::SetAttribute {
                node: scroll_id,
                key: String::from("scroll-to"),
                value: String::from("0,120"),
            },
        ]);

        assert_eq!(backend.scroll_position(scroll_id), Some((0, 120)));
        assert!(backend.pending_scroll_nodes.borrow().contains(&scroll_id));
        let events = backend.step_native_events(false);
        assert!(backend.pending_scroll_nodes.borrow().is_empty());
        assert!(
            !events
                .iter()
                .any(|ev| ev.node == scroll_id && ev.event_name == "scroll"),
            "Programmatic scroll-to must not emit spurious scroll event: {events:?}"
        );
    }

    #[test]
    fn skips_css_reload_when_registering_identical_style_rule() {
        let mut backend = GtkLinuxBackend::new_headless();
        let rule = StyleRule {
            class_name: String::from("btn-primary"),
            background: Some(String::from("#2563eb")),
            foreground: Some(String::from("#ffffff")),
            padding: 8,
            spacing: 4,
            border_radius: Some(6),
            font_size: Some(14),
            font_weight: Some(600),
            ..StyleRule::default()
        };
        backend.flush_commands(&[RenderCommand::RegisterStyle {
            style_id: StyleId(1),
            rule: rule.clone(),
        }]);
        assert_eq!(backend.css_reload_count(), 1);

        backend.flush_commands(&[RenderCommand::RegisterStyle {
            style_id: StyleId(1),
            rule,
        }]);
        assert_eq!(backend.css_reload_count(), 1);
    }

    #[test]
    fn close_window_skips_destroyed_toplevel_handle_without_panicking() {
        let mut backend = GtkLinuxBackend::new_headless();
        let win = NodeId {
            index: 41,
            generation: 1,
        };
        backend.flush_commands(&[RenderCommand::CreateWidget {
            id: win,
            tag: String::from("ng-window"),
        }]);
        let packed = pack_node_id(win);
        super::super::gtk4_callbacks::mark_window_destroyed(packed);
        backend.flush_commands(&[RenderCommand::SetAttribute {
            node: win,
            key: String::from("close-window"),
            value: String::from("true"),
        }]);
        assert!(
            backend
                .widgets
                .get(&win)
                .is_some_and(|w| w.handle.is_none())
        );
        clear_window_destroyed(packed);
    }

    #[test]
    fn ng_canvas_parses_commands_and_clears_buffer_on_destroy() {
        let mut backend = GtkLinuxBackend::new_headless();
        let canvas = NodeId {
            index: 55,
            generation: 1,
        };
        backend.flush_commands(&[
            RenderCommand::CreateWidget {
                id: canvas,
                tag: String::from("ng-canvas"),
            },
            RenderCommand::SetAttribute {
                node: canvas,
                key: String::from("commands"),
                value: String::from(
                    r##"[{"op":"clear","color":"#0f172a"},{"op":"circle","cx":60,"cy":60,"radius":20,"fill":"#38bdf8"}]"##,
                ),
            },
        ]);
        let packed = pack_node_id(canvas);
        assert_eq!(backend.widgets[&canvas].kind, GtkWidgetType::Canvas);
        assert_eq!(
            super::super::gtk4_canvas::get_canvas_command_count(packed),
            2
        );

        backend.flush_commands(&[RenderCommand::DestroyWidget { id: canvas }]);
        assert_eq!(
            super::super::gtk4_canvas::get_canvas_command_count(packed),
            0
        );
    }

    #[test]
    fn class_style_index_maintains_style_id_order_and_handles_overwrites_on_gtk() {
        let mut backend = GtkLinuxBackend::new_headless();
        let node = NodeId {
            index: 90,
            generation: 1,
        };
        backend.flush_commands(&[
            RenderCommand::CreateWidget {
                id: node,
                tag: String::from("ng-box"),
            },
            RenderCommand::RegisterStyle {
                style_id: StyleId(30),
                rule: StyleRule {
                    class_name: String::from("panel"),
                    spacing: 12,
                    ..StyleRule::default()
                },
            },
            RenderCommand::RegisterStyle {
                style_id: StyleId(10),
                rule: StyleRule {
                    class_name: String::from("panel"),
                    media_theme: Some(String::from("light")),
                    spacing: 24,
                    ..StyleRule::default()
                },
            },
            RenderCommand::RegisterStyle {
                style_id: StyleId(20),
                rule: StyleRule {
                    class_name: String::from("old-cls"),
                    spacing: 8,
                    ..StyleRule::default()
                },
            },
            RenderCommand::ApplyStyleClass {
                node,
                style_id: StyleId(30),
            },
        ]);

        // GtkLinuxBackend sorts buckets strictly by StyleId (10 before 30 even with @media).
        assert_eq!(
            backend.class_style_index.ids_for_class("panel"),
            &[StyleId(10), StyleId(30)]
        );
        assert_eq!(
            backend.class_style_index.ids_for_class("old-cls"),
            &[StyleId(20)]
        );

        // Overwrite StyleId(20) to move from "old-cls" to "panel"
        backend.flush_commands(&[
            RenderCommand::RegisterStyle {
                style_id: StyleId(20),
                rule: StyleRule {
                    class_name: String::from("panel"),
                    media_min_width: Some(600),
                    spacing: 16,
                    ..StyleRule::default()
                },
            },
            RenderCommand::SetTheme {
                theme: DesktopTheme::Light,
            },
        ]);
        assert_eq!(backend.class_style_index.ids_for_class("old-cls"), &[]);
        assert_eq!(
            backend.class_style_index.ids_for_class("panel"),
            &[StyleId(10), StyleId(20), StyleId(30)]
        );

        backend.set_viewport_width(640);
        assert_eq!(backend.viewport_width, 640);
        assert_eq!(backend.active_theme(), DesktopTheme::Light);
    }

    #[test]
    fn destroy_widget_cleans_all_dom_ids_after_name_overwrite_and_preserves_reassigned() {
        let mut backend = GtkLinuxBackend::new_headless();
        let old_widget = NodeId {
            index: 101,
            generation: 0,
        };
        let live_widget = NodeId {
            index: 102,
            generation: 0,
        };

        backend.flush_commands(&[
            RenderCommand::CreateWidget {
                id: old_widget,
                tag: String::from("ng-box"),
            },
            RenderCommand::SetAttribute {
                node: old_widget,
                key: String::from("id"),
                value: String::from("  first-id  "),
            },
            RenderCommand::SetAttribute {
                node: old_widget,
                key: String::from("id"),
                value: String::from("first-id"),
            },
            RenderCommand::SetAttribute {
                node: old_widget,
                key: String::from("id"),
                value: String::from("second-id"),
            },
            RenderCommand::SetAttribute {
                node: old_widget,
                key: String::from("id"),
                value: String::from("shared-id"),
            },
            RenderCommand::SetAttribute {
                node: old_widget,
                key: String::from("name"),
                value: String::from("stack-page-name"),
            },
            RenderCommand::CreateWidget {
                id: live_widget,
                tag: String::from("ng-box"),
            },
            RenderCommand::SetAttribute {
                node: live_widget,
                key: String::from("id"),
                value: String::from("shared-id"),
            },
        ]);

        assert_eq!(
            backend.widgets[&old_widget].dom_id.as_deref(),
            Some("stack-page-name")
        );
        assert_eq!(
            backend.node_dom_ids.get(&old_widget).map(Vec::len),
            Some(3),
            "duplicate DOM id should not be stored twice"
        );
        assert_eq!(backend.dom_id_to_node.get("shared-id"), Some(&live_widget));

        backend.flush_commands(&[RenderCommand::DestroyWidget { id: old_widget }]);

        assert!(!backend.dom_id_to_node.contains_key("first-id"));
        assert!(!backend.dom_id_to_node.contains_key("second-id"));
        assert_eq!(backend.dom_id_to_node.get("shared-id"), Some(&live_widget));
        assert!(!backend.node_dom_ids.contains_key(&old_widget));

        backend.flush_commands(&[RenderCommand::DestroyWidget { id: live_widget }]);
        assert!(!backend.dom_id_to_node.contains_key("shared-id"));
        assert!(!backend.node_dom_ids.contains_key(&live_widget));
    }
}
