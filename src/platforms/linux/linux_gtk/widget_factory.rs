use super::super::gtk4_callbacks::{clear_window_destroyed, pack_node_id};
use super::super::gtk4_sys::{Gtk4Sys, GtkHandle};
use super::{
    DialogConfig, GtkLinuxBackend, GtkWidgetType, LabelTextMode, NativeGtkWidget, PopoverConfig,
    WidgetVisibility,
};
use crate::engine::{EventMask, NodeId};

impl GtkLinuxBackend {
    pub(super) fn insert_widget_record(
        &mut self,
        id: NodeId,
        handle: Option<GtkHandle>,
        kind: GtkWidgetType,
    ) {
        let size_request = match kind {
            GtkWidgetType::Image => (120, 120),
            GtkWidgetType::Canvas => (320, 200),
            _ => (-1, -1),
        };
        let attached_events = if handle.is_some() && kind == GtkWidgetType::Window {
            EventMask::KEYBOARD
        } else {
            EventMask::NONE
        };
        self.widgets.insert(
            id,
            NativeGtkWidget {
                handle,
                kind,
                children: Vec::new(),
                pulsing: false,
                size_request,
                drop_target: false,
                scroll_position: None,
                scroll_anchor: None,
                attached_events,
                prevent_close: false,
                dialog: DialogConfig {
                    modal: kind == GtkWidgetType::Dialog,
                    transient_for: None,
                },
                grid_columns: 2,
                grid_col: None,
                grid_row: None,
                popover: PopoverConfig::default(),
                visibility: WidgetVisibility::Visible,
                value_range: (0.0, 100.0),
                dom_id: None,
                active_stack_page: None,
                text_mode: LabelTextMode::Plain,
            },
        );
    }

    pub(super) fn create_native_widget(&mut self, id: NodeId, tag: &str) {
        let Some(gtk) = &self.gtk else {
            if let Some(kind) = GtkWidgetType::from_tag(tag) {
                self.insert_widget_record(id, None, kind);
            }
            return;
        };
        let (handle, kind) = match tag {
            "ng-window" | "adw-window" => {
                let packed = pack_node_id(id);
                clear_window_destroyed(packed);
                let win = gtk.create_window();
                gtk.attach_key_controller(&win, packed);
                gtk.connect_window_destroy(&win, packed);
                (Some(win), GtkWidgetType::Window)
            }
            "ng-header-bar" | "adw-header-bar" | "gtk-header-bar" => {
                (Some(gtk.create_header_bar()), GtkWidgetType::HeaderBar)
            }
            "ng-scroll" | "gtk-scrolled-window" => {
                let scroll = gtk.create_scrolled_window();
                let packed = pack_node_id(id);
                gtk.connect_edge_reached(&scroll, packed);
                gtk.connect_scroll_adjustment(&scroll, packed);
                (Some(scroll), GtkWidgetType::Scroll)
            }
            "ng-box" | "gtk-box" => (Some(gtk.create_box(12)), GtkWidgetType::Box),
            "ng-grid" | "gtk-grid" => (Some(gtk.create_grid()), GtkWidgetType::Grid),
            "ng-separator" | "gtk-separator" => {
                (Some(gtk.create_separator()), GtkWidgetType::Separator)
            }
            "ng-label" | "gtk-label" => (Some(gtk.create_label()), GtkWidgetType::Label),
            "ng-button" | "gtk-button" => {
                let btn = gtk.create_button();
                gtk.connect_clicked(&btn, pack_node_id(id));
                (Some(btn), GtkWidgetType::Button)
            }
            "ng-entry" | "gtk-entry" => {
                let entry = gtk.create_entry();
                let packed = pack_node_id(id);
                gtk.connect_editable_changed(&entry, packed);
                gtk.connect_entry_activate(&entry, packed);
                (Some(entry), GtkWidgetType::Entry)
            }
            "ng-switch" | "gtk-switch" => {
                let sw = gtk.create_switch();
                gtk.connect_switch_active_notify(&sw, pack_node_id(id));
                (Some(sw), GtkWidgetType::Switch)
            }
            "ng-checkbox" | "ng-check" | "gtk-check-button" => {
                let chk = gtk.create_check_button();
                gtk.connect_check_toggled(&chk, pack_node_id(id));
                (Some(chk), GtkWidgetType::CheckButton)
            }
            "ng-slider" | "ng-scale" | "gtk-scale" => {
                let scale = gtk.create_slider();
                gtk.connect_range_value_changed(&scale, pack_node_id(id));
                (Some(scale), GtkWidgetType::Slider)
            }
            "ng-select" | "ng-dropdown" | "gtk-drop-down" => {
                let dd = gtk.create_drop_down();
                gtk.connect_drop_down_selected_notify(&dd, pack_node_id(id));
                (Some(dd), GtkWidgetType::DropDown)
            }
            _ => match Self::create_extended_native_widget(gtk, id, tag) {
                Some(pair) => pair,
                None => return,
            },
        };
        self.insert_widget_record(id, handle, kind);
    }

    pub(super) fn create_extended_native_widget(
        gtk: &Gtk4Sys,
        id: NodeId,
        tag: &str,
    ) -> Option<(Option<GtkHandle>, GtkWidgetType)> {
        let pair = match tag {
            "ng-image" | "gtk-picture" | "ng-picture" => {
                (Some(gtk.create_image()), GtkWidgetType::Image)
            }
            "ng-level-bar" | "gtk-level-bar" => {
                (Some(gtk.create_level_bar()), GtkWidgetType::LevelBar)
            }
            "ng-spinner" | "gtk-spinner" => (Some(gtk.create_spinner()), GtkWidgetType::Spinner),
            "ng-progress-bar" | "gtk-progress-bar" => {
                (Some(gtk.create_progress_bar()), GtkWidgetType::ProgressBar)
            }
            "ng-flow" | "ng-flow-box" | "gtk-flow-box" => {
                (Some(gtk.create_flow_box()), GtkWidgetType::FlowBox)
            }
            "ng-paned" | "gtk-paned" => (Some(gtk.create_paned()), GtkWidgetType::Paned),
            "ng-stack" | "gtk-stack" | "adw-navigation-view" => {
                (Some(gtk.create_stack()), GtkWidgetType::Stack)
            }
            "ng-expander" | "gtk-expander" => {
                let exp = gtk.create_expander();
                gtk.connect_expander_expanded_notify(&exp, pack_node_id(id));
                (Some(exp), GtkWidgetType::Expander)
            }
            "ng-anchor" | "#comment" => (None, GtkWidgetType::Anchor),
            other => return Self::create_phase8_native_widget(gtk, id, other),
        };
        Some(pair)
    }

    pub(super) fn create_phase8_native_widget(
        gtk: &Gtk4Sys,
        id: NodeId,
        tag: &str,
    ) -> Option<(Option<GtkHandle>, GtkWidgetType)> {
        let pair = match tag {
            "ng-text-view" | "gtk-text-view" => {
                let tv = gtk.create_text_view();
                gtk.connect_text_view_changed(&tv, pack_node_id(id));
                (Some(tv), GtkWidgetType::TextView)
            }
            "ng-password-entry" | "gtk-password-entry" => {
                let pe = gtk.create_password_entry();
                let packed = pack_node_id(id);
                gtk.connect_editable_changed(&pe, packed);
                gtk.connect_entry_activate(&pe, packed);
                (Some(pe), GtkWidgetType::PasswordEntry)
            }
            "ng-search-entry" | "gtk-search-entry" => {
                let se = gtk.create_search_entry();
                gtk.connect_search_entry_signals(&se, pack_node_id(id));
                (Some(se), GtkWidgetType::SearchEntry)
            }
            "ng-spin-button" | "gtk-spin-button" => {
                let sb = gtk.create_spin_button();
                gtk.connect_spin_value_changed(&sb, pack_node_id(id));
                (Some(sb), GtkWidgetType::SpinButton)
            }
            "ng-clamp" | "adw-clamp" => (Some(gtk.create_clamp()), GtkWidgetType::Clamp),
            "ng-dialog" | "gtk-dialog" | "adw-dialog" => {
                let packed = pack_node_id(id);
                clear_window_destroyed(packed);
                let dlg = gtk.create_dialog();
                gtk.connect_window_destroy(&dlg, packed);
                (Some(dlg), GtkWidgetType::Dialog)
            }
            "ng-list" | "ng-table" | "gtk-list-box" | "gtk-list-view" => {
                let list_box = gtk.create_list_box();
                gtk.connect_list_box_row_activated(&list_box, pack_node_id(id));
                (Some(list_box), GtkWidgetType::ListView)
            }
            "ng-popover" | "gtk-popover" | "ng-menu" => {
                let pop = gtk.create_popover();
                gtk.connect_popover_closed(&pop, pack_node_id(id));
                (Some(pop), GtkWidgetType::Popover)
            }
            "ng-canvas" | "gtk-drawing-area" | "canvas" => {
                let da = gtk.create_drawing_area();
                gtk.set_drawing_area_content_size(&da, 320, 200);
                gtk.attach_drawing_area_draw_func(&da, pack_node_id(id));
                (Some(da), GtkWidgetType::Canvas)
            }
            _ => return None,
        };
        Some(pair)
    }

    pub(in super::super) fn sync_popover_anchor(
        &self,
        popover_node: NodeId,
        fallback_parent: Option<NodeId>,
    ) {
        let (Some(gtk), Some(pop_w)) = (&self.gtk, self.widgets.get(&popover_node)) else {
            return;
        };
        if pop_w.kind != GtkWidgetType::Popover {
            return;
        }
        let Some(ref pop_h) = pop_w.handle else {
            return;
        };
        let anchor_handle = pop_w
            .popover
            .anchor
            .as_deref()
            .and_then(|dom_id| self.dom_id_to_node.get(dom_id))
            .filter(|&&nid| nid != popover_node)
            .and_then(|nid| self.widgets.get(nid))
            .and_then(|w| w.handle.as_ref())
            .or_else(|| {
                fallback_parent
                    .or_else(|| self.parent_of.get(&popover_node).copied())
                    .filter(|&nid| nid != popover_node)
                    .and_then(|nid| self.widgets.get(&nid))
                    .and_then(|w| w.handle.as_ref())
            });
        if let Some(target_h) = anchor_handle {
            gtk.popover_attach(pop_h, target_h);
            if pop_w.popover.open {
                gtk.popover_popup(pop_h);
            }
        }
    }

    pub(in super::super) fn resolve_transient_window_handle(
        &self,
        dialog_node: NodeId,
        explicit_target: Option<&str>,
    ) -> Option<GtkHandle> {
        if let Some(target_dom) = explicit_target
            && !target_dom.trim().is_empty()
            && let Some(&target_node) = self.dom_id_to_node.get(target_dom.trim())
            && target_node != dialog_node
            && let Some(w) = self.widgets.get(&target_node)
            && w.kind.is_toplevel()
        {
            return w.handle.clone();
        }
        let mut cursor = self.parent_of.get(&dialog_node).copied();
        let mut steps = 0;
        while let Some(curr) = cursor {
            if steps > 64 {
                break;
            }
            steps += 1;
            if curr != dialog_node
                && let Some(w) = self.widgets.get(&curr)
                && w.kind.is_toplevel()
                && let Some(ref h) = w.handle
            {
                return Some(h.clone());
            }
            cursor = self.parent_of.get(&curr).copied();
        }
        None
    }

    pub(super) fn sync_dialog_transient_and_present(&self, dialog_node: NodeId) {
        let (Some(gtk), Some(dialog_w)) = (&self.gtk, self.widgets.get(&dialog_node)) else {
            return;
        };
        if dialog_w.kind != GtkWidgetType::Dialog {
            return;
        }
        let Some(ref d_h) = dialog_w.handle else {
            return;
        };
        if let Some(parent_h) = self
            .resolve_transient_window_handle(dialog_node, dialog_w.dialog.transient_for.as_deref())
        {
            gtk.set_window_transient_for(d_h, Some(&parent_h));
        }
        if dialog_w.visibility.is_visible() {
            gtk.present_window(d_h);
        }
    }
}
