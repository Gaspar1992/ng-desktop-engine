use super::super::gtk4_callbacks::{
    clear_window_destroyed, is_window_destroyed, pack_node_id, set_window_prevent_close,
};
use super::super::gtk4_canvas::clear_canvas_buffer;
use super::super::gtk4_sys::Gtk4Sys;
use super::{
    DialogConfig, GtkLinuxBackend, GtkWidgetType, LabelTextMode, NativeGtkWidget, PopoverConfig,
    WidgetVisibility,
};
use crate::desktop::DesktopTheme;
use crate::engine::{EventMask, NodeId, RenderCommand, StyleId, StyleRule};
use crate::platforms::core::class_style_index::ClassStyleIndex;
use std::collections::HashMap;

struct StyleLayoutContext<'a> {
    gtk: Option<&'a Gtk4Sys>,
    styles: &'a HashMap<StyleId, StyleRule>,
    class_style_index: &'a ClassStyleIndex,
    active_theme: DesktopTheme,
    viewport_width: i32,
}

impl StyleLayoutContext<'_> {
    fn apply_for_node_class(
        &self,
        widgets: &mut HashMap<NodeId, NativeGtkWidget>,
        node: NodeId,
        class_name: &str,
    ) {
        for &style_id in self.class_style_index.ids_for_class(class_name) {
            let Some(rule) = self.styles.get(&style_id) else {
                continue;
            };
            if rule.pseudo_class.is_none()
                && rule.matches_context(self.active_theme, self.viewport_width)
            {
                GtkLinuxBackend::apply_style_rule_layout_to_widget(self.gtk, widgets, node, rule);
            }
        }
    }
}

impl GtkLinuxBackend {
    pub(super) fn apply_gtk_set_text(&mut self, id: NodeId, text: &str) {
        let (Some(gtk), Some(widget)) = (&self.gtk, self.widgets.get(&id)) else {
            return;
        };
        let Some(ref handle) = widget.handle else {
            return;
        };
        if widget.kind.is_toplevel() && is_window_destroyed(pack_node_id(id)) {
            return;
        }
        match widget.kind {
            GtkWidgetType::Window | GtkWidgetType::Dialog => gtk.set_window_title(handle, text),
            GtkWidgetType::HeaderBar => {
                let entry = self.header_titles.entry(id).or_default();
                entry.0 = text.to_string();
                let (t, s) = (entry.0.clone(), entry.1.clone());
                gtk.set_header_bar_title(handle, &t, &s);
            }
            GtkWidgetType::Label => {
                if widget.text_mode == LabelTextMode::PangoMarkup {
                    gtk.set_label_markup(handle, text);
                } else {
                    gtk.set_label_text(handle, text);
                }
            }
            GtkWidgetType::Button => gtk.set_button_label(handle, text),
            GtkWidgetType::Entry | GtkWidgetType::SearchEntry | GtkWidgetType::PasswordEntry => {
                gtk.set_entry_text(handle, text);
            }
            GtkWidgetType::TextView => gtk.set_text_view_text(handle, text),
            GtkWidgetType::CheckButton => gtk.set_check_button_label(handle, text),
            GtkWidgetType::Expander => gtk.set_expander_label(handle, text),
            GtkWidgetType::Image => gtk.set_image_file(handle, text),
            _ => {}
        }
    }

    pub(super) fn apply_command_to_gtk(&mut self, cmd: &RenderCommand) {
        match cmd {
            RenderCommand::RegisterStyle { style_id, rule } => {
                if self.styles.get(style_id) != Some(rule) {
                    let prev_class = self
                        .styles
                        .insert(*style_id, rule.clone())
                        .map(|prev| prev.class_name);
                    self.class_style_index.upsert(
                        *style_id,
                        prev_class.as_deref(),
                        &rule.class_name,
                        &self.styles,
                    );
                    self.css_dirty = true;
                }
            }
            RenderCommand::CreateWidget { id, tag } => self.create_native_widget(*id, tag),
            RenderCommand::CreateComment { id, .. } => {
                self.widgets.insert(
                    *id,
                    NativeGtkWidget {
                        handle: None,
                        kind: GtkWidgetType::Anchor,
                        children: Vec::new(),
                        pulsing: false,
                        size_request: (-1, -1),
                        drop_target: false,
                        scroll_position: None,
                        scroll_anchor: None,
                        attached_events: EventMask::NONE,
                        prevent_close: false,
                        dialog: DialogConfig::default(),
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
            RenderCommand::SetText { id, text } => self.apply_gtk_set_text(*id, text),
            RenderCommand::SetAttribute { node, key, value } => {
                self.apply_gtk_set_attribute(*node, key, value);
            }
            RenderCommand::SetWindowIcon { node, icon } => {
                let (Some(gtk), Some(widget)) = (&self.gtk, self.widgets.get(node)) else {
                    return;
                };
                if widget.kind.is_toplevel()
                    && let Some(ref handle) = widget.handle
                {
                    gtk.configure_window_icon(handle, &icon.app_id, &self.icon_search_dir);
                }
            }
            RenderCommand::ApplyStyleClass { node, style_id } => {
                self.apply_style_class_command(*node, *style_id, true);
            }
            RenderCommand::RemoveStyleClass { node, style_id } => {
                self.apply_style_class_command(*node, *style_id, false);
            }
            RenderCommand::SetTheme { theme } => {
                if self.active_theme != *theme {
                    self.active_theme = *theme;
                    self.css_dirty = true;
                    if let Some(gtk) = &self.gtk {
                        gtk.set_color_scheme(*theme == DesktopTheme::Dark);
                    }
                    self.reapply_all_node_style_layouts();
                } else if let Some(gtk) = &self.gtk {
                    gtk.set_color_scheme(*theme == DesktopTheme::Dark);
                }
            }
            RenderCommand::AppendChild { parent, child } => {
                self.apply_append_child(*parent, *child);
            }
            RenderCommand::InsertBefore {
                parent,
                child,
                ref_child,
            } => {
                self.apply_insert_before(*parent, *child, *ref_child);
            }
            RenderCommand::RemoveChild { parent, child } => {
                self.apply_remove_child(*parent, *child);
            }
            RenderCommand::DestroyWidget { id } => {
                self.apply_gtk_destroy_widget(*id);
            }
        }
    }

    pub(in super::super) fn apply_gtk_set_attribute(
        &mut self,
        node: NodeId,
        key: &str,
        value: &str,
    ) {
        if key == "markup"
            && let Some(widget) = self.widgets.get_mut(&node)
        {
            widget.text_mode = if value.eq_ignore_ascii_case("true") {
                LabelTextMode::PangoMarkup
            } else {
                LabelTextMode::Plain
            };
        }
        if key == "width"
            && self
                .widgets
                .get(&node)
                .is_some_and(|w| w.kind.is_toplevel())
            && let Some(px) = Self::parse_px_i32(value)
            && px > 0
            && px != self.viewport_width
        {
            self.set_viewport_width(px);
        }
        self.apply_native_attribute(node, key, value);
    }

    pub(in super::super) fn apply_style_class_command(
        &mut self,
        node: NodeId,
        style_id: StyleId,
        add: bool,
    ) {
        let class_name_opt = self.styles.get(&style_id).map(|r| r.class_name.clone());
        let Some(class_name) = class_name_opt else {
            return;
        };
        if let (Some(gtk), Some(widget)) = (&self.gtk, self.widgets.get(&node))
            && let Some(ref handle) = widget.handle
        {
            if add {
                gtk.add_css_class(handle, &class_name);
            } else {
                gtk.remove_css_class(handle, &class_name);
            }
        }
        if add {
            let entry = self.node_classes.entry(node).or_default();
            if !entry.contains(&class_name) {
                entry.push(class_name.clone());
            }
            self.reapply_node_class_layouts(node, &class_name);
        } else if let Some(classes) = self.node_classes.get_mut(&node) {
            classes.retain(|c| c != &class_name);
        }
    }

    pub(super) fn set_viewport_width(&mut self, width: i32) {
        if width > 0 && width != self.viewport_width {
            self.viewport_width = width;
            if self
                .styles
                .values()
                .any(|r| r.media_min_width.is_some() || r.media_max_width.is_some())
            {
                self.css_dirty = true;
            }
            self.reapply_all_node_style_layouts();
        }
    }

    pub(in super::super) fn reapply_node_class_layouts(&mut self, node: NodeId, class_name: &str) {
        let ctx = StyleLayoutContext {
            gtk: self.gtk.as_ref(),
            styles: &self.styles,
            class_style_index: &self.class_style_index,
            active_theme: self.active_theme,
            viewport_width: self.viewport_width,
        };
        ctx.apply_for_node_class(&mut self.widgets, node, class_name);
    }

    pub(super) fn reapply_all_node_style_layouts(&mut self) {
        let ctx = StyleLayoutContext {
            gtk: self.gtk.as_ref(),
            styles: &self.styles,
            class_style_index: &self.class_style_index,
            active_theme: self.active_theme,
            viewport_width: self.viewport_width,
        };
        for (&node, classes) in &self.node_classes {
            for class_name in classes {
                ctx.apply_for_node_class(&mut self.widgets, node, class_name);
            }
        }
    }

    pub(super) fn apply_gtk_destroy_widget(&mut self, id: NodeId) {
        self.header_titles.remove(&id);
        self.window_states.borrow_mut().remove(&id);
        self.parent_of.remove(&id);
        self.node_classes.remove(&id);
        if let Some(dom_ids) = self.node_dom_ids.remove(&id) {
            for dom_id in dom_ids {
                if self.dom_id_to_node.get(&dom_id) == Some(&id) {
                    self.dom_id_to_node.remove(&dom_id);
                }
            }
        }
        let packed = pack_node_id(id);
        set_window_prevent_close(packed, false);
        clear_canvas_buffer(packed);
        if let Some(widget) = self.widgets.remove(&id)
            && let (Some(gtk), Some(ref handle)) = (&self.gtk, widget.handle)
        {
            if widget.kind == GtkWidgetType::Popover {
                gtk.popover_detach(handle);
            }
            if widget.kind.is_toplevel() && !is_window_destroyed(packed) {
                gtk.destroy_window(handle);
            }
        }
        clear_window_destroyed(packed);
    }
}
