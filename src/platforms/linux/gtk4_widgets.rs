#[cfg(target_os = "linux")]
use super::gtk4_callbacks::with_suppressed_programmatic_input;
#[cfg(target_os = "linux")]
use super::gtk4_canvas::attach_canvas_draw_func;
use super::gtk4_sys::{Gtk4Sys, GtkHandle};
#[cfg(target_os = "linux")]
use gtk4::glib;
#[cfg(target_os = "linux")]
use gtk4::prelude::*;

#[cfg(target_os = "linux")]
impl Gtk4Sys {
    pub fn load_css(&self, css: &str) {
        #[allow(deprecated)]
        self.css_provider.load_from_data(css);
    }

    pub fn set_color_scheme(&self, is_dark: bool) {
        if self.adw_initialized {
            let manager = libadwaita::StyleManager::default();
            let scheme = if is_dark {
                libadwaita::ColorScheme::ForceDark
            } else {
                libadwaita::ColorScheme::ForceLight
            };
            manager.set_color_scheme(scheme);
        }
    }

    pub fn configure_window_icon(&self, win: &GtkHandle, app_id: &str, search_dir: &str) {
        self.icon_theme.add_search_path(search_dir);
        glib::set_prgname(Some(app_id));
        glib::set_application_name(app_id);
        gtk4::Window::set_default_icon_name(app_id);
        if let Some(w) = win.downcast_ref::<gtk4::Window>() {
            w.set_icon_name(Some(app_id));
        }
    }

    pub fn create_window(&self) -> GtkHandle {
        let win = gtk4::Window::new();
        win.set_default_size(1020, 720);
        GtkHandle::from_widget(&win)
    }

    pub fn create_dialog(&self) -> GtkHandle {
        let win = gtk4::Window::new();
        win.set_default_size(460, 280);
        win.set_modal(true);
        GtkHandle::from_widget(&win)
    }

    pub fn set_window_modal(&self, win: &GtkHandle, modal: bool) {
        if let Some(w) = win.downcast_ref::<gtk4::Window>() {
            w.set_modal(modal);
        }
    }

    pub fn set_window_transient_for(&self, win: &GtkHandle, parent: Option<&GtkHandle>) {
        if let Some(w) = win.downcast_ref::<gtk4::Window>() {
            let parent_win = parent.and_then(GtkHandle::downcast_ref::<gtk4::Window>);
            w.set_transient_for(parent_win);
            w.set_destroy_with_parent(parent_win.is_some());
        }
    }

    #[cfg(test)]
    #[allow(clippy::unused_self)]
    pub(super) fn widget_parent(&self, widget: &GtkHandle) -> Option<GtkHandle> {
        widget.as_widget().parent().map(GtkHandle)
    }

    pub fn present_window(&self, win: &GtkHandle) {
        if let Some(w) = win.downcast_ref::<gtk4::Window>() {
            w.present();
        }
    }

    pub fn create_header_bar(&self) -> GtkHandle {
        let hb = gtk4::HeaderBar::new();
        hb.set_show_title_buttons(true);
        GtkHandle::from_widget(&hb)
    }

    pub fn create_scrolled_window(&self) -> GtkHandle {
        let scroll = gtk4::ScrolledWindow::new();
        scroll.set_hexpand(true);
        scroll.set_vexpand(true);
        GtkHandle::from_widget(&scroll)
    }

    pub fn create_box(&self, spacing: i32) -> GtkHandle {
        let bx = gtk4::Box::new(gtk4::Orientation::Vertical, spacing);
        GtkHandle::from_widget(&bx)
    }

    pub fn create_grid(&self) -> GtkHandle {
        GtkHandle::from_widget(&gtk4::Grid::new())
    }

    pub fn create_separator(&self) -> GtkHandle {
        GtkHandle::from_widget(&gtk4::Separator::new(gtk4::Orientation::Horizontal))
    }

    pub fn create_label(&self) -> GtkHandle {
        let lbl = gtk4::Label::new(Some(""));
        lbl.set_wrap(true);
        lbl.set_max_width_chars(60);
        GtkHandle::from_widget(&lbl)
    }

    pub fn create_button(&self) -> GtkHandle {
        GtkHandle::from_widget(&gtk4::Button::with_label(""))
    }

    pub fn create_entry(&self) -> GtkHandle {
        GtkHandle::from_widget(&gtk4::Entry::new())
    }

    pub fn create_switch(&self) -> GtkHandle {
        GtkHandle::from_widget(&gtk4::Switch::new())
    }

    pub fn create_check_button(&self) -> GtkHandle {
        GtkHandle::from_widget(&gtk4::CheckButton::with_label(""))
    }

    pub fn create_slider(&self) -> GtkHandle {
        GtkHandle::from_widget(&gtk4::Scale::with_range(
            gtk4::Orientation::Horizontal,
            0.0,
            100.0,
            1.0,
        ))
    }

    pub fn set_slider_range(&self, slider: &GtkHandle, min: f64, max: f64) {
        if let Some(range) = slider.downcast_ref::<gtk4::Range>() {
            let (lo, hi) = if min <= max { (min, max) } else { (max, min) };
            range.set_range(lo, hi);
        }
    }

    pub fn create_drop_down(&self) -> GtkHandle {
        GtkHandle::from_widget(&gtk4::DropDown::from_strings(&[]))
    }

    pub fn create_image(&self) -> GtkHandle {
        let pic = gtk4::Picture::new();
        pic.set_can_shrink(true);
        #[allow(deprecated)]
        pic.set_keep_aspect_ratio(true);
        pic.set_size_request(120, 120);
        GtkHandle::from_widget(&pic)
    }

    pub fn set_image_file(&self, pic: &GtkHandle, path: &str) {
        if let Some(p) = pic.downcast_ref::<gtk4::Picture>() {
            p.set_filename(Some(path));
        }
    }

    pub fn set_size_request(&self, widget: &GtkHandle, width: i32, height: i32) {
        widget.as_widget().set_size_request(width, height);
    }

    pub fn set_widget_visible(&self, widget: &GtkHandle, visible: bool) {
        widget.as_widget().set_visible(visible);
    }

    #[must_use]
    pub fn widget_is_visible(&self, widget: &GtkHandle) -> bool {
        widget.as_widget().is_visible()
    }

    pub fn create_level_bar(&self) -> GtkHandle {
        let bar = gtk4::LevelBar::new();
        bar.set_max_value(100.0);
        GtkHandle::from_widget(&bar)
    }

    pub fn set_level_bar_value(&self, bar: &GtkHandle, val: f64) {
        if let Some(b) = bar.downcast_ref::<gtk4::LevelBar>() {
            b.set_value(val);
        }
    }

    pub fn set_level_bar_min(&self, bar: &GtkHandle, min: f64) {
        if let Some(b) = bar.downcast_ref::<gtk4::LevelBar>() {
            b.set_min_value(min);
        }
    }

    pub fn set_level_bar_max(&self, bar: &GtkHandle, max: f64) {
        if let Some(b) = bar.downcast_ref::<gtk4::LevelBar>() {
            b.set_max_value(max);
        }
    }

    pub fn create_spinner(&self) -> GtkHandle {
        let spinner = gtk4::Spinner::new();
        spinner.set_spinning(true);
        GtkHandle::from_widget(&spinner)
    }

    pub fn set_spinner_active(&self, spinner: &GtkHandle, active: bool) {
        if let Some(s) = spinner.downcast_ref::<gtk4::Spinner>() {
            s.set_spinning(active);
        }
    }

    pub fn create_progress_bar(&self) -> GtkHandle {
        GtkHandle::from_widget(&gtk4::ProgressBar::new())
    }

    pub fn set_progress_fraction(&self, bar: &GtkHandle, fraction: f64) {
        if let Some(b) = bar.downcast_ref::<gtk4::ProgressBar>() {
            b.set_fraction(fraction);
        }
    }

    pub fn pulse_progress_bar(&self, bar: &GtkHandle) {
        if let Some(b) = bar.downcast_ref::<gtk4::ProgressBar>() {
            b.pulse();
        }
    }

    pub fn create_flow_box(&self) -> GtkHandle {
        let flow = gtk4::FlowBox::new();
        flow.set_selection_mode(gtk4::SelectionMode::None);
        flow.set_homogeneous(false);
        flow.set_hexpand(true);
        GtkHandle::from_widget(&flow)
    }

    pub fn flow_box_append(&self, flow: &GtkHandle, child: &GtkHandle) {
        if let Some(f) = flow.downcast_ref::<gtk4::FlowBox>() {
            f.insert(child.as_widget(), -1);
        }
    }

    pub fn flow_box_insert(&self, flow: &GtkHandle, child: &GtkHandle, position: i32) {
        if let Some(f) = flow.downcast_ref::<gtk4::FlowBox>() {
            f.insert(child.as_widget(), position);
        }
    }

    pub fn flow_box_remove(&self, flow: &GtkHandle, child: &GtkHandle) {
        if let Some(f) = flow.downcast_ref::<gtk4::FlowBox>() {
            f.remove(child.as_widget());
        }
    }

    pub fn flow_box_reorder(
        &self,
        flow: &GtkHandle,
        child: &GtkHandle,
        position: i32,
        has_ref: bool,
    ) {
        if let Some(f) = flow.downcast_ref::<gtk4::FlowBox>() {
            let owned = child.as_widget().clone();
            f.remove(&owned);
            f.insert(&owned, if has_ref { position } else { -1 });
        }
    }

    pub fn set_flow_box_row_spacing(&self, flow: &GtkHandle, spacing: u32) {
        if let Some(f) = flow.downcast_ref::<gtk4::FlowBox>() {
            f.set_row_spacing(spacing);
        }
    }

    pub fn set_flow_box_column_spacing(&self, flow: &GtkHandle, spacing: u32) {
        if let Some(f) = flow.downcast_ref::<gtk4::FlowBox>() {
            f.set_column_spacing(spacing);
        }
    }

    pub fn set_flow_box_min_children_per_line(&self, flow: &GtkHandle, min: u32) {
        if let Some(f) = flow.downcast_ref::<gtk4::FlowBox>() {
            f.set_min_children_per_line(min);
        }
    }

    pub fn set_flow_box_max_children_per_line(&self, flow: &GtkHandle, max: u32) {
        if let Some(f) = flow.downcast_ref::<gtk4::FlowBox>() {
            f.set_max_children_per_line(max);
        }
    }

    pub fn set_flow_box_homogeneous(&self, flow: &GtkHandle, homogeneous: bool) {
        if let Some(f) = flow.downcast_ref::<gtk4::FlowBox>() {
            f.set_homogeneous(homogeneous);
        }
    }

    pub fn create_paned(&self) -> GtkHandle {
        GtkHandle::from_widget(&gtk4::Paned::new(gtk4::Orientation::Horizontal))
    }

    pub fn paned_set_start_child(&self, paned: &GtkHandle, child: Option<&GtkHandle>) {
        if let Some(p) = paned.downcast_ref::<gtk4::Paned>() {
            p.set_start_child(child.map(GtkHandle::as_widget));
        }
    }

    pub fn paned_set_end_child(&self, paned: &GtkHandle, child: Option<&GtkHandle>) {
        if let Some(p) = paned.downcast_ref::<gtk4::Paned>() {
            p.set_end_child(child.map(GtkHandle::as_widget));
        }
    }

    pub fn set_paned_position(&self, paned: &GtkHandle, pos: i32) {
        if let Some(p) = paned.downcast_ref::<gtk4::Paned>() {
            p.set_position(pos);
        }
    }

    pub fn create_stack(&self) -> GtkHandle {
        GtkHandle::from_widget(&gtk4::Stack::new())
    }

    pub fn stack_add_named(&self, stack: &GtkHandle, child: &GtkHandle, name: &str) {
        if let Some(s) = stack.downcast_ref::<gtk4::Stack>() {
            s.add_named(child.as_widget(), Some(name));
        }
    }

    pub fn stack_remove(&self, stack: &GtkHandle, child: &GtkHandle) {
        if let Some(s) = stack.downcast_ref::<gtk4::Stack>() {
            s.remove(child.as_widget());
        }
    }

    pub fn set_stack_visible_child_name(&self, stack: &GtkHandle, name: &str) {
        if let Some(s) = stack.downcast_ref::<gtk4::Stack>() {
            s.set_visible_child_name(name);
        }
    }

    pub fn set_stack_transition(&self, stack: &GtkHandle, transition: &str) {
        let ty = match transition.trim() {
            "none" => gtk4::StackTransitionType::None,
            "slide-right" => gtk4::StackTransitionType::SlideRight,
            "slide-left" => gtk4::StackTransitionType::SlideLeft,
            "slide-up" => gtk4::StackTransitionType::SlideUp,
            "slide-down" => gtk4::StackTransitionType::SlideDown,
            "slide-left-right" => gtk4::StackTransitionType::SlideLeftRight,
            "slide-up-down" => gtk4::StackTransitionType::SlideUpDown,
            _ => gtk4::StackTransitionType::Crossfade,
        };
        if let Some(s) = stack.downcast_ref::<gtk4::Stack>() {
            s.set_transition_type(ty);
        }
    }

    pub fn create_expander(&self) -> GtkHandle {
        GtkHandle::from_widget(&gtk4::Expander::new(Some("")))
    }

    pub fn set_expander_label(&self, exp: &GtkHandle, label: &str) {
        if let Some(e) = exp.downcast_ref::<gtk4::Expander>() {
            e.set_label(Some(label));
        }
    }

    pub fn set_expander_expanded(&self, exp: &GtkHandle, expanded: bool) {
        if let Some(e) = exp.downcast_ref::<gtk4::Expander>() {
            e.set_expanded(expanded);
        }
    }

    pub fn get_expander_expanded(&self, exp: &GtkHandle) -> bool {
        exp.downcast_ref::<gtk4::Expander>()
            .is_some_and(gtk4::Expander::is_expanded)
    }

    pub fn set_expander_child(&self, exp: &GtkHandle, child: Option<&GtkHandle>) {
        if let Some(e) = exp.downcast_ref::<gtk4::Expander>() {
            e.set_child(child.map(GtkHandle::as_widget));
        }
    }

    pub fn set_scroll_position(&self, scroll: &GtkHandle, x: i32, y: i32) {
        if let Some(sw) = scroll.downcast_ref::<gtk4::ScrolledWindow>() {
            with_suppressed_programmatic_input(|| {
                sw.hadjustment().set_value(f64::from(x.max(0)));
                sw.vadjustment().set_value(f64::from(y.max(0)));
            });
        }
    }

    pub fn create_text_view(&self) -> GtkHandle {
        let tv = gtk4::TextView::new();
        tv.set_wrap_mode(gtk4::WrapMode::WordChar);
        GtkHandle::from_widget(&tv)
    }

    pub fn set_text_view_text(&self, tv: &GtkHandle, text: &str) {
        if self.get_text_view_text(tv) == text {
            return;
        }
        if let Some(view) = tv.downcast_ref::<gtk4::TextView>() {
            let buf = view.buffer();
            with_suppressed_programmatic_input(|| {
                buf.set_text(text);
            });
            view.queue_resize();
            view.queue_draw();
            if let Some(parent) = view.parent() {
                parent.queue_draw();
            }
        }
    }

    #[must_use]
    pub fn get_text_view_text(&self, tv: &GtkHandle) -> String {
        tv.downcast_ref::<gtk4::TextView>()
            .map_or_else(String::new, |view| {
                let buf = view.buffer();
                let (start, end) = buf.bounds();
                buf.text(&start, &end, true).to_string()
            })
    }

    pub fn set_text_view_editable(&self, tv: &GtkHandle, editable: bool) {
        if let Some(view) = tv.downcast_ref::<gtk4::TextView>() {
            view.set_editable(editable);
        }
    }

    pub fn set_text_view_monospace(&self, tv: &GtkHandle, monospace: bool) {
        if let Some(view) = tv.downcast_ref::<gtk4::TextView>() {
            view.set_monospace(monospace);
        }
    }

    pub fn create_password_entry(&self) -> GtkHandle {
        let pe = gtk4::PasswordEntry::new();
        pe.set_show_peek_icon(true);
        GtkHandle::from_widget(&pe)
    }

    pub fn set_password_peek_icon(&self, pe: &GtkHandle, show: bool) {
        if let Some(entry) = pe.downcast_ref::<gtk4::PasswordEntry>() {
            entry.set_show_peek_icon(show);
        }
    }

    pub fn create_search_entry(&self) -> GtkHandle {
        GtkHandle::from_widget(&gtk4::SearchEntry::new())
    }

    pub fn set_search_entry_placeholder(&self, se: &GtkHandle, placeholder: &str) {
        if let Some(entry) = se.downcast_ref::<gtk4::SearchEntry>() {
            entry.set_placeholder_text(Some(placeholder));
        }
    }

    pub fn create_spin_button(&self) -> GtkHandle {
        GtkHandle::from_widget(&gtk4::SpinButton::with_range(0.0, 100.0, 1.0))
    }

    pub fn set_spin_button_value(&self, sb: &GtkHandle, val: f64) {
        if let Some(spin) = sb.downcast_ref::<gtk4::SpinButton>() {
            with_suppressed_programmatic_input(|| {
                spin.set_value(val);
            });
        }
    }

    pub fn get_spin_button_value(&self, sb: &GtkHandle) -> i64 {
        sb.downcast_ref::<gtk4::SpinButton>()
            .map_or(0, |spin| i64::from(spin.value_as_int()))
    }

    pub fn set_spin_button_range(&self, sb: &GtkHandle, min: f64, max: f64) {
        if let Some(spin) = sb.downcast_ref::<gtk4::SpinButton>() {
            spin.set_range(min, max);
        }
    }

    pub fn set_spin_button_step(&self, sb: &GtkHandle, step: f64) {
        if let Some(spin) = sb.downcast_ref::<gtk4::SpinButton>() {
            spin.set_increments(step, step * 10.0);
        }
    }

    pub fn create_clamp(&self) -> GtkHandle {
        if self.adw_initialized {
            let clamp = libadwaita::Clamp::new();
            clamp.set_maximum_size(800);
            return GtkHandle::from_widget(&clamp);
        }
        self.create_box(0)
    }

    pub fn set_clamp_max_size(&self, clamp: &GtkHandle, max_size: i32) {
        if let Some(c) = clamp.downcast_ref::<libadwaita::Clamp>() {
            c.set_maximum_size(max_size);
        }
    }

    pub fn set_clamp_child(&self, clamp: &GtkHandle, child: Option<&GtkHandle>) {
        if let Some(c) = clamp.downcast_ref::<libadwaita::Clamp>() {
            c.set_child(child.map(GtkHandle::as_widget));
        } else if let Some(ch) = child {
            self.box_append(clamp, ch);
        }
    }

    pub fn create_list_box(&self) -> GtkHandle {
        let lb = gtk4::ListBox::new();
        lb.set_selection_mode(gtk4::SelectionMode::Single);
        lb.set_hexpand(true);
        GtkHandle::from_widget(&lb)
    }

    pub fn list_box_append(&self, list_box: &GtkHandle, child: &GtkHandle) {
        if let Some(lb) = list_box.downcast_ref::<gtk4::ListBox>() {
            lb.append(child.as_widget());
        }
    }

    pub fn list_box_insert(&self, list_box: &GtkHandle, child: &GtkHandle, position: i32) {
        if let Some(lb) = list_box.downcast_ref::<gtk4::ListBox>() {
            lb.insert(child.as_widget(), position);
        }
    }

    pub fn list_box_remove(&self, list_box: &GtkHandle, child: &GtkHandle) {
        let Some(lb) = list_box.downcast_ref::<gtk4::ListBox>() else {
            return;
        };
        let Some(parent) = child.as_widget().parent() else {
            return;
        };
        if &parent == list_box.as_widget() {
            lb.remove(child.as_widget());
        } else if parent.parent().as_ref() == Some(list_box.as_widget()) {
            if let Some(row) = parent.downcast_ref::<gtk4::ListBoxRow>() {
                row.set_child(gtk4::Widget::NONE);
            }
            lb.remove(&parent);
        }
    }

    pub fn list_box_reorder(
        &self,
        list_box: &GtkHandle,
        child: &GtkHandle,
        position: i32,
        has_ref: bool,
    ) {
        let Some(lb) = list_box.downcast_ref::<gtk4::ListBox>() else {
            return;
        };
        let row_or_child = child
            .as_widget()
            .parent()
            .filter(|parent| {
                parent != list_box.as_widget()
                    && parent.parent().as_ref() == Some(list_box.as_widget())
            })
            .unwrap_or_else(|| child.as_widget().clone());
        lb.remove(&row_or_child);
        if has_ref {
            lb.insert(&row_or_child, position);
        } else {
            lb.append(&row_or_child);
        }
    }

    pub fn set_list_box_selection_mode(&self, list_box: &GtkHandle, mode: &str) {
        let sel = match mode.trim() {
            "none" => gtk4::SelectionMode::None,
            "browse" => gtk4::SelectionMode::Browse,
            "multiple" => gtk4::SelectionMode::Multiple,
            _ => gtk4::SelectionMode::Single,
        };
        if let Some(lb) = list_box.downcast_ref::<gtk4::ListBox>() {
            lb.set_selection_mode(sel);
        }
    }

    pub fn set_list_box_show_separators(&self, list_box: &GtkHandle, show: bool) {
        if let Some(lb) = list_box.downcast_ref::<gtk4::ListBox>() {
            lb.set_show_separators(show);
        }
    }

    pub fn create_popover(&self) -> GtkHandle {
        GtkHandle::from_widget(&gtk4::Popover::new())
    }

    pub fn set_popover_child(&self, popover: &GtkHandle, child: Option<&GtkHandle>) {
        if let Some(p) = popover.downcast_ref::<gtk4::Popover>() {
            p.set_child(child.map(GtkHandle::as_widget));
        }
    }

    pub fn popover_attach(&self, popover: &GtkHandle, anchor: &GtkHandle) {
        let widget = popover.as_widget();
        if widget.parent().is_some() {
            widget.unparent();
        }
        widget.set_parent(anchor.as_widget());
    }

    pub fn popover_detach(&self, popover: &GtkHandle) {
        if let Some(p) = popover.downcast_ref::<gtk4::Popover>()
            && p.parent().is_some()
        {
            p.popdown();
            p.unparent();
        }
    }

    pub fn popover_popup(&self, popover: &GtkHandle) {
        if let Some(p) = popover.downcast_ref::<gtk4::Popover>()
            && p.parent().is_some()
        {
            p.popup();
        }
    }

    pub fn popover_popdown(&self, popover: &GtkHandle) {
        if let Some(p) = popover.downcast_ref::<gtk4::Popover>() {
            p.popdown();
        }
    }

    pub fn set_popover_position(&self, popover: &GtkHandle, pos: &str) {
        let ptype = match pos.trim() {
            "left" => gtk4::PositionType::Left,
            "right" => gtk4::PositionType::Right,
            "top" => gtk4::PositionType::Top,
            _ => gtk4::PositionType::Bottom,
        };
        if let Some(p) = popover.downcast_ref::<gtk4::Popover>() {
            p.set_position(ptype);
        }
    }

    pub fn set_popover_autohide(&self, popover: &GtkHandle, autohide: bool) {
        if let Some(p) = popover.downcast_ref::<gtk4::Popover>() {
            p.set_autohide(autohide);
        }
    }

    pub fn set_popover_has_arrow(&self, popover: &GtkHandle, has_arrow: bool) {
        if let Some(p) = popover.downcast_ref::<gtk4::Popover>() {
            p.set_has_arrow(has_arrow);
        }
    }

    pub fn set_window_title(&self, win: &GtkHandle, title: &str) {
        if let Some(w) = win.downcast_ref::<gtk4::Window>() {
            w.set_title(Some(title));
        }
    }

    pub fn set_window_titlebar(&self, win: &GtkHandle, header_bar: &GtkHandle) {
        if let Some(w) = win.downcast_ref::<gtk4::Window>() {
            let handle = gtk4::WindowHandle::new();
            handle.set_hexpand(true);
            header_bar.as_widget().set_hexpand(true);
            handle.set_child(Some(header_bar.as_widget()));
            w.set_titlebar(Some(&handle));
        }
    }

    pub fn clear_window_titlebar(&self, win: &GtkHandle) {
        if let Some(w) = win.downcast_ref::<gtk4::Window>() {
            w.set_titlebar(gtk4::Widget::NONE);
        }
    }

    pub fn set_header_bar_title(&self, hb: &GtkHandle, title: &str, subtitle: &str) {
        let Some(bar) = hb.downcast_ref::<gtk4::HeaderBar>() else {
            return;
        };
        if self.adw_initialized {
            let win_title = libadwaita::WindowTitle::new(title, subtitle);
            win_title.set_can_target(false);
            bar.set_title_widget(Some(&win_title));
        } else {
            let title_box = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
            title_box.set_halign(gtk4::Align::Center);
            title_box.set_valign(gtk4::Align::Center);
            let title_lbl = gtk4::Label::new(Some(title));
            title_lbl.add_css_class("title");
            title_lbl.set_can_target(false);
            title_box.append(&title_lbl);
            if !subtitle.trim().is_empty() {
                let sub_lbl = gtk4::Label::new(Some(subtitle));
                sub_lbl.add_css_class("subtitle");
                sub_lbl.set_can_target(false);
                title_box.append(&sub_lbl);
            }
            title_box.set_can_target(false);
            bar.set_title_widget(Some(&title_box));
        }
    }

    pub fn set_header_bar_show_title_buttons(&self, hb: &GtkHandle, show: bool) {
        if let Some(bar) = hb.downcast_ref::<gtk4::HeaderBar>() {
            bar.set_show_title_buttons(show);
        }
    }

    pub fn header_bar_pack_end(&self, hb: &GtkHandle, child: &GtkHandle) {
        if let Some(bar) = hb.downcast_ref::<gtk4::HeaderBar>() {
            bar.pack_end(child.as_widget());
        }
    }

    pub fn header_bar_remove(&self, hb: &GtkHandle, child: &GtkHandle) {
        if let Some(bar) = hb.downcast_ref::<gtk4::HeaderBar>() {
            bar.remove(child.as_widget());
        }
    }

    pub fn set_scrolled_child(&self, scroll: &GtkHandle, child: &GtkHandle) {
        if let Some(sw) = scroll.downcast_ref::<gtk4::ScrolledWindow>() {
            sw.set_child(Some(child.as_widget()));
        }
    }

    pub fn clear_scrolled_child(&self, scroll: &GtkHandle) {
        if let Some(sw) = scroll.downcast_ref::<gtk4::ScrolledWindow>() {
            sw.set_child(gtk4::Widget::NONE);
        }
    }

    pub fn set_scrolled_min_height(&self, scroll: &GtkHandle, min_height: i32) {
        if let Some(sw) = scroll.downcast_ref::<gtk4::ScrolledWindow>() {
            sw.set_min_content_height(min_height);
        }
    }

    pub fn set_orientation(&self, widget: &GtkHandle, vertical: bool) {
        let orient = if vertical {
            gtk4::Orientation::Vertical
        } else {
            gtk4::Orientation::Horizontal
        };
        if let Some(o) = widget.downcast_ref::<gtk4::Orientable>() {
            o.set_orientation(orient);
        }
    }

    pub fn set_box_spacing(&self, bx: &GtkHandle, spacing: i32) {
        if let Some(b) = bx.downcast_ref::<gtk4::Box>() {
            b.set_spacing(spacing);
        }
    }

    pub fn set_grid_row_spacing(&self, grid: &GtkHandle, row_spacing: u32) {
        if let Some(g) = grid.downcast_ref::<gtk4::Grid>() {
            g.set_row_spacing(row_spacing);
        }
    }

    pub fn set_grid_column_spacing(&self, grid: &GtkHandle, col_spacing: u32) {
        if let Some(g) = grid.downcast_ref::<gtk4::Grid>() {
            g.set_column_spacing(col_spacing);
        }
    }

    pub fn grid_attach(&self, grid: &GtkHandle, child: &GtkHandle, col: i32, row: i32) {
        if let Some(g) = grid.downcast_ref::<gtk4::Grid>() {
            g.attach(child.as_widget(), col, row, 1, 1);
        }
    }

    pub fn grid_remove(&self, grid: &GtkHandle, child: &GtkHandle) {
        if let Some(g) = grid.downcast_ref::<gtk4::Grid>() {
            g.remove(child.as_widget());
        }
    }

    pub fn set_hexpand(&self, widget: &GtkHandle, expand: bool) {
        widget.as_widget().set_hexpand(expand);
    }

    pub fn set_vexpand(&self, widget: &GtkHandle, expand: bool) {
        widget.as_widget().set_vexpand(expand);
    }

    fn parse_gtk_align(align: &str) -> gtk4::Align {
        match align.trim() {
            "start" => gtk4::Align::Start,
            "end" => gtk4::Align::End,
            "center" => gtk4::Align::Center,
            "baseline" => gtk4::Align::Baseline,
            _ => gtk4::Align::Fill,
        }
    }

    pub fn set_halign(&self, widget: &GtkHandle, align: &str) {
        widget.as_widget().set_halign(Self::parse_gtk_align(align));
    }

    pub fn set_valign(&self, widget: &GtkHandle, align: &str) {
        widget.as_widget().set_valign(Self::parse_gtk_align(align));
    }

    pub fn set_uniform_margin(&self, widget: &GtkHandle, margin: i32) {
        let w = widget.as_widget();
        w.set_margin_top(margin);
        w.set_margin_bottom(margin);
        w.set_margin_start(margin);
        w.set_margin_end(margin);
    }

    pub fn set_margin_side(&self, widget: &GtkHandle, side: &str, margin: i32) {
        let w = widget.as_widget();
        match side {
            "margin-top" => w.set_margin_top(margin),
            "margin-bottom" => w.set_margin_bottom(margin),
            "margin-start" => w.set_margin_start(margin),
            "margin-end" => w.set_margin_end(margin),
            _ => {}
        }
    }

    pub fn create_drawing_area(&self) -> GtkHandle {
        GtkHandle::from_widget(&gtk4::DrawingArea::new())
    }

    pub fn set_drawing_area_content_size(&self, widget: &GtkHandle, width: i32, height: i32) {
        if let Some(area) = widget.downcast_ref::<gtk4::DrawingArea>() {
            if width > 0 {
                area.set_content_width(width);
            }
            if height > 0 {
                area.set_content_height(height);
            }
        }
    }

    pub fn attach_drawing_area_draw_func(&self, widget: &GtkHandle, packed_node_id: usize) {
        if let Some(area) = widget.downcast_ref::<gtk4::DrawingArea>() {
            attach_canvas_draw_func(area, packed_node_id);
        }
    }

    pub fn queue_draw(&self, widget: &GtkHandle) {
        widget.as_widget().queue_draw();
    }
}

#[cfg(not(target_os = "linux"))]
#[allow(clippy::unused_self, dead_code)]
impl Gtk4Sys {
    pub const fn load_css(&self, _css: &str) {}
    pub const fn set_color_scheme(&self, _is_dark: bool) {}
    pub const fn configure_window_icon(&self, _win: &GtkHandle, _app_id: &str, _search_dir: &str) {}
    pub const fn create_window(&self) -> GtkHandle {
        GtkHandle
    }
    pub const fn create_dialog(&self) -> GtkHandle {
        GtkHandle
    }
    pub const fn set_window_modal(&self, _win: &GtkHandle, _modal: bool) {}
    pub const fn set_window_transient_for(&self, _win: &GtkHandle, _parent: Option<&GtkHandle>) {}
    #[cfg(test)]
    pub const fn widget_parent(&self, _widget: &GtkHandle) -> Option<GtkHandle> {
        None
    }
    pub const fn present_window(&self, _win: &GtkHandle) {}
    pub const fn create_header_bar(&self) -> GtkHandle {
        GtkHandle
    }
    pub const fn create_scrolled_window(&self) -> GtkHandle {
        GtkHandle
    }
    pub const fn create_box(&self, _spacing: i32) -> GtkHandle {
        GtkHandle
    }
    pub const fn create_grid(&self) -> GtkHandle {
        GtkHandle
    }
    pub const fn create_separator(&self) -> GtkHandle {
        GtkHandle
    }
    pub const fn create_label(&self) -> GtkHandle {
        GtkHandle
    }
    pub const fn create_button(&self) -> GtkHandle {
        GtkHandle
    }
    pub const fn create_entry(&self) -> GtkHandle {
        GtkHandle
    }
    pub const fn create_switch(&self) -> GtkHandle {
        GtkHandle
    }
    pub const fn create_check_button(&self) -> GtkHandle {
        GtkHandle
    }
    pub const fn create_slider(&self) -> GtkHandle {
        GtkHandle
    }
    pub const fn set_slider_range(&self, _slider: &GtkHandle, _min: f64, _max: f64) {}
    pub const fn create_drop_down(&self) -> GtkHandle {
        GtkHandle
    }
    pub const fn create_image(&self) -> GtkHandle {
        GtkHandle
    }
    pub const fn set_image_file(&self, _pic: &GtkHandle, _path: &str) {}
    pub const fn set_size_request(&self, _widget: &GtkHandle, _width: i32, _height: i32) {}
    pub const fn set_widget_visible(&self, _widget: &GtkHandle, _visible: bool) {}
    #[must_use]
    pub const fn widget_is_visible(&self, _widget: &GtkHandle) -> bool {
        false
    }
    pub const fn create_level_bar(&self) -> GtkHandle {
        GtkHandle
    }
    pub const fn set_level_bar_value(&self, _bar: &GtkHandle, _val: f64) {}
    pub const fn set_level_bar_min(&self, _bar: &GtkHandle, _min: f64) {}
    pub const fn set_level_bar_max(&self, _bar: &GtkHandle, _max: f64) {}
    pub const fn create_spinner(&self) -> GtkHandle {
        GtkHandle
    }
    pub const fn set_spinner_active(&self, _spinner: &GtkHandle, _active: bool) {}
    pub const fn create_progress_bar(&self) -> GtkHandle {
        GtkHandle
    }
    pub const fn set_progress_fraction(&self, _bar: &GtkHandle, _fraction: f64) {}
    pub const fn pulse_progress_bar(&self, _bar: &GtkHandle) {}
    pub const fn create_flow_box(&self) -> GtkHandle {
        GtkHandle
    }
    pub const fn flow_box_append(&self, _flow: &GtkHandle, _child: &GtkHandle) {}
    pub const fn flow_box_insert(&self, _flow: &GtkHandle, _child: &GtkHandle, _position: i32) {}
    pub const fn flow_box_remove(&self, _flow: &GtkHandle, _child: &GtkHandle) {}
    pub const fn flow_box_reorder(
        &self,
        _flow: &GtkHandle,
        _child: &GtkHandle,
        _position: i32,
        _has_ref: bool,
    ) {
    }
    pub const fn set_flow_box_row_spacing(&self, _flow: &GtkHandle, _spacing: u32) {}
    pub const fn set_flow_box_column_spacing(&self, _flow: &GtkHandle, _spacing: u32) {}
    pub const fn set_flow_box_min_children_per_line(&self, _flow: &GtkHandle, _min: u32) {}
    pub const fn set_flow_box_max_children_per_line(&self, _flow: &GtkHandle, _max: u32) {}
    pub const fn set_flow_box_homogeneous(&self, _flow: &GtkHandle, _homogeneous: bool) {}
    pub const fn create_paned(&self) -> GtkHandle {
        GtkHandle
    }
    pub const fn paned_set_start_child(&self, _paned: &GtkHandle, _child: Option<&GtkHandle>) {}
    pub const fn paned_set_end_child(&self, _paned: &GtkHandle, _child: Option<&GtkHandle>) {}
    pub const fn set_paned_position(&self, _paned: &GtkHandle, _pos: i32) {}
    pub const fn create_stack(&self) -> GtkHandle {
        GtkHandle
    }
    pub const fn stack_add_named(&self, _stack: &GtkHandle, _child: &GtkHandle, _name: &str) {}
    pub const fn stack_remove(&self, _stack: &GtkHandle, _child: &GtkHandle) {}
    pub const fn set_stack_visible_child_name(&self, _stack: &GtkHandle, _name: &str) {}
    pub const fn set_stack_transition(&self, _stack: &GtkHandle, _transition: &str) {}
    pub const fn create_expander(&self) -> GtkHandle {
        GtkHandle
    }
    pub const fn set_expander_label(&self, _exp: &GtkHandle, _label: &str) {}
    pub const fn set_expander_expanded(&self, _exp: &GtkHandle, _expanded: bool) {}
    #[must_use]
    pub const fn get_expander_expanded(&self, _exp: &GtkHandle) -> bool {
        false
    }
    pub const fn set_expander_child(&self, _exp: &GtkHandle, _child: Option<&GtkHandle>) {}
    pub const fn set_scroll_position(&self, _scroll: &GtkHandle, _x: i32, _y: i32) {}
    pub const fn create_text_view(&self) -> GtkHandle {
        GtkHandle
    }
    pub const fn set_text_view_text(&self, _tv: &GtkHandle, _text: &str) {}
    #[must_use]
    pub const fn get_text_view_text(&self, _tv: &GtkHandle) -> String {
        String::new()
    }
    pub const fn set_text_view_editable(&self, _tv: &GtkHandle, _editable: bool) {}
    pub const fn set_text_view_monospace(&self, _tv: &GtkHandle, _monospace: bool) {}
    pub const fn create_password_entry(&self) -> GtkHandle {
        GtkHandle
    }
    pub const fn set_password_peek_icon(&self, _pe: &GtkHandle, _show: bool) {}
    pub const fn create_search_entry(&self) -> GtkHandle {
        GtkHandle
    }
    pub const fn set_search_entry_placeholder(&self, _se: &GtkHandle, _placeholder: &str) {}
    pub const fn create_spin_button(&self) -> GtkHandle {
        GtkHandle
    }
    pub const fn set_spin_button_value(&self, _sb: &GtkHandle, _val: f64) {}
    #[must_use]
    pub const fn get_spin_button_value(&self, _sb: &GtkHandle) -> i64 {
        0
    }
    pub const fn set_spin_button_range(&self, _sb: &GtkHandle, _min: f64, _max: f64) {}
    pub const fn set_spin_button_step(&self, _sb: &GtkHandle, _step: f64) {}
    pub const fn create_clamp(&self) -> GtkHandle {
        GtkHandle
    }
    pub const fn set_clamp_max_size(&self, _clamp: &GtkHandle, _max_size: i32) {}
    pub const fn set_clamp_child(&self, _clamp: &GtkHandle, _child: Option<&GtkHandle>) {}
    pub const fn create_list_box(&self) -> GtkHandle {
        GtkHandle
    }
    pub const fn list_box_append(&self, _list_box: &GtkHandle, _child: &GtkHandle) {}
    pub const fn list_box_insert(
        &self,
        _list_box: &GtkHandle,
        _child: &GtkHandle,
        _position: i32,
    ) {
    }
    pub const fn list_box_remove(&self, _list_box: &GtkHandle, _child: &GtkHandle) {}
    pub const fn list_box_reorder(
        &self,
        _list_box: &GtkHandle,
        _child: &GtkHandle,
        _position: i32,
        _has_ref: bool,
    ) {
    }
    pub const fn set_list_box_selection_mode(&self, _list_box: &GtkHandle, _mode: &str) {}
    pub const fn set_list_box_show_separators(&self, _list_box: &GtkHandle, _show: bool) {}
    pub const fn create_popover(&self) -> GtkHandle {
        GtkHandle
    }
    pub const fn set_popover_child(&self, _popover: &GtkHandle, _child: Option<&GtkHandle>) {}
    pub const fn popover_attach(&self, _popover: &GtkHandle, _anchor: &GtkHandle) {}
    pub const fn popover_detach(&self, _popover: &GtkHandle) {}
    pub const fn popover_popup(&self, _popover: &GtkHandle) {}
    pub const fn popover_popdown(&self, _popover: &GtkHandle) {}
    pub const fn set_popover_position(&self, _popover: &GtkHandle, _pos: &str) {}
    pub const fn set_popover_autohide(&self, _popover: &GtkHandle, _autohide: bool) {}
    pub const fn set_popover_has_arrow(&self, _popover: &GtkHandle, _has_arrow: bool) {}
    pub const fn set_window_title(&self, _win: &GtkHandle, _title: &str) {}
    pub const fn set_window_titlebar(&self, _win: &GtkHandle, _header_bar: &GtkHandle) {}
    pub const fn clear_window_titlebar(&self, _win: &GtkHandle) {}
    pub const fn set_header_bar_title(&self, _hb: &GtkHandle, _title: &str, _subtitle: &str) {}
    pub const fn set_header_bar_show_title_buttons(&self, _hb: &GtkHandle, _show: bool) {}
    pub const fn header_bar_pack_end(&self, _hb: &GtkHandle, _child: &GtkHandle) {}
    pub const fn header_bar_remove(&self, _hb: &GtkHandle, _child: &GtkHandle) {}
    pub const fn set_scrolled_child(&self, _scroll: &GtkHandle, _child: &GtkHandle) {}
    pub const fn clear_scrolled_child(&self, _scroll: &GtkHandle) {}
    pub const fn set_scrolled_min_height(&self, _scroll: &GtkHandle, _min_height: i32) {}
    pub const fn set_orientation(&self, _widget: &GtkHandle, _vertical: bool) {}
    pub const fn set_box_spacing(&self, _bx: &GtkHandle, _spacing: i32) {}
    pub const fn set_grid_row_spacing(&self, _grid: &GtkHandle, _row_spacing: u32) {}
    pub const fn set_grid_column_spacing(&self, _grid: &GtkHandle, _col_spacing: u32) {}
    pub const fn grid_attach(&self, _grid: &GtkHandle, _child: &GtkHandle, _col: i32, _row: i32) {}
    pub const fn grid_remove(&self, _grid: &GtkHandle, _child: &GtkHandle) {}
    pub const fn set_hexpand(&self, _widget: &GtkHandle, _expand: bool) {}
    pub const fn set_vexpand(&self, _widget: &GtkHandle, _expand: bool) {}
    pub const fn set_halign(&self, _widget: &GtkHandle, _align: &str) {}
    pub const fn set_valign(&self, _widget: &GtkHandle, _align: &str) {}
    pub const fn set_uniform_margin(&self, _widget: &GtkHandle, _margin: i32) {}
    pub const fn set_margin_side(&self, _widget: &GtkHandle, _side: &str, _margin: i32) {}
    pub const fn create_drawing_area(&self) -> GtkHandle {
        GtkHandle
    }
    pub const fn set_drawing_area_content_size(
        &self,
        _widget: &GtkHandle,
        _width: i32,
        _height: i32,
    ) {
    }
    pub const fn attach_drawing_area_draw_func(
        &self,
        _widget: &GtkHandle,
        _packed_node_id: usize,
    ) {
    }
    pub const fn queue_draw(&self, _widget: &GtkHandle) {}
}
