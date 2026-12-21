#[cfg(target_os = "linux")]
use super::gtk4_callbacks::{
    enqueue_event, enqueue_event_with_payload, enqueue_if_not_suppressed,
    handle_window_close_request, mark_window_destroyed, push_key_event,
    with_suppressed_programmatic_input,
};
#[cfg(target_os = "linux")]
use super::gtk4_sys::{Gtk4Sys, GtkHandle};
#[cfg(target_os = "linux")]
use crate::engine::EventPayload;
#[cfg(target_os = "linux")]
use gtk4::glib;
#[cfg(target_os = "linux")]
use gtk4::glib::translate::IntoGlib;
#[cfg(target_os = "linux")]
use gtk4::prelude::*;

#[cfg(target_os = "linux")]
impl Gtk4Sys {
    pub fn set_label_text(&self, lbl: &GtkHandle, text: &str) {
        if let Some(l) = lbl.downcast_ref::<gtk4::Label>() {
            l.set_text(text);
        }
    }

    pub fn set_label_markup(&self, lbl: &GtkHandle, markup: &str) {
        if let Some(l) = lbl.downcast_ref::<gtk4::Label>() {
            l.set_markup(markup);
        }
    }

    pub fn set_button_label(&self, btn: &GtkHandle, text: &str) {
        if let Some(b) = btn.downcast_ref::<gtk4::Button>() {
            b.set_label(text);
        }
    }

    pub fn set_entry_text(&self, entry: &GtkHandle, text: &str) {
        if self.get_entry_text(entry) == text {
            return;
        }
        if let Some(ed) = entry.downcast_ref::<gtk4::Editable>() {
            with_suppressed_programmatic_input(|| {
                ed.set_text(text);
            });
        }
    }

    pub fn get_entry_text(&self, entry: &GtkHandle) -> String {
        entry
            .downcast_ref::<gtk4::Editable>()
            .map_or_else(String::new, |ed| ed.text().to_string())
    }

    pub fn set_entry_placeholder(&self, entry: &GtkHandle, placeholder: &str) {
        if let Some(e) = entry.downcast_ref::<gtk4::Entry>() {
            e.set_placeholder_text(Some(placeholder));
        }
    }

    pub fn set_switch_active(&self, sw: &GtkHandle, active: bool) {
        if let Some(s) = sw.downcast_ref::<gtk4::Switch>() {
            with_suppressed_programmatic_input(|| {
                s.set_active(active);
            });
        }
    }

    pub fn get_switch_active(&self, sw: &GtkHandle) -> bool {
        sw.downcast_ref::<gtk4::Switch>()
            .is_some_and(gtk4::Switch::is_active)
    }

    pub fn set_check_button_label(&self, chk: &GtkHandle, text: &str) {
        if let Some(c) = chk.downcast_ref::<gtk4::CheckButton>() {
            c.set_label(Some(text));
        }
    }

    pub fn set_check_button_active(&self, chk: &GtkHandle, active: bool) {
        if let Some(c) = chk.downcast_ref::<gtk4::CheckButton>() {
            with_suppressed_programmatic_input(|| {
                c.set_active(active);
            });
        }
    }

    pub fn get_check_button_active(&self, chk: &GtkHandle) -> bool {
        chk.downcast_ref::<gtk4::CheckButton>()
            .is_some_and(gtk4::CheckButton::is_active)
    }

    pub fn set_slider_value(&self, scale: &GtkHandle, val: f64) {
        if let Some(r) = scale.downcast_ref::<gtk4::Range>() {
            with_suppressed_programmatic_input(|| {
                r.set_value(val);
            });
        }
    }

    #[allow(clippy::cast_possible_truncation)]
    pub fn get_slider_value(&self, scale: &GtkHandle) -> i64 {
        scale
            .downcast_ref::<gtk4::Range>()
            .map_or(0, |r| r.value().round() as i64)
    }

    pub fn set_drop_down_options(&self, dd: &GtkHandle, raw_csv: &str) {
        let items: Vec<&str> = raw_csv
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .collect();
        if let Some(d) = dd.downcast_ref::<gtk4::DropDown>() {
            let model = gtk4::StringList::new(&items);
            d.set_model(Some(&model));
        }
    }

    pub fn set_drop_down_selected(&self, dd: &GtkHandle, idx: u32) {
        if let Some(d) = dd.downcast_ref::<gtk4::DropDown>() {
            with_suppressed_programmatic_input(|| {
                d.set_selected(idx);
            });
        }
    }

    pub fn get_drop_down_selected(&self, dd: &GtkHandle) -> i64 {
        dd.downcast_ref::<gtk4::DropDown>()
            .map_or(0, |d| i64::from(d.selected()))
    }

    pub fn add_css_class(&self, widget: &GtkHandle, class_name: &str) {
        widget.as_widget().add_css_class(class_name);
    }

    pub fn remove_css_class(&self, widget: &GtkHandle, class_name: &str) {
        widget.as_widget().remove_css_class(class_name);
    }

    pub fn set_window_child(&self, win: &GtkHandle, child: &GtkHandle) {
        if let Some(w) = win.downcast_ref::<gtk4::Window>() {
            w.set_child(Some(child.as_widget()));
            w.present();
        }
    }

    pub fn clear_window_child(&self, win: &GtkHandle) {
        if let Some(w) = win.downcast_ref::<gtk4::Window>() {
            w.set_child(gtk4::Widget::NONE);
        }
    }

    pub fn box_append(&self, bx: &GtkHandle, child: &GtkHandle) {
        if let Some(b) = bx.downcast_ref::<gtk4::Box>() {
            b.append(child.as_widget());
        }
    }

    pub fn box_insert_after(&self, bx: &GtkHandle, child: &GtkHandle, sibling: Option<&GtkHandle>) {
        if let Some(b) = bx.downcast_ref::<gtk4::Box>() {
            b.insert_child_after(child.as_widget(), sibling.map(GtkHandle::as_widget));
        }
    }

    pub fn box_reorder_after(
        &self,
        bx: &GtkHandle,
        child: &GtkHandle,
        sibling: Option<&GtkHandle>,
    ) {
        if let Some(b) = bx.downcast_ref::<gtk4::Box>() {
            b.reorder_child_after(child.as_widget(), sibling.map(GtkHandle::as_widget));
        }
    }

    pub fn box_remove(&self, bx: &GtkHandle, child: &GtkHandle) {
        if let Some(b) = bx.downcast_ref::<gtk4::Box>() {
            b.remove(child.as_widget());
        }
    }

    pub fn destroy_window(&self, win: &GtkHandle) {
        if let Some(w) = win.downcast_ref::<gtk4::Window>() {
            w.destroy();
        }
    }

    pub fn connect_clicked(&self, btn: &GtkHandle, packed: usize) {
        if let Some(b) = btn.downcast_ref::<gtk4::Button>() {
            b.connect_clicked(move |_| enqueue_event(packed, "clicked"));
        }
    }

    pub fn connect_editable_changed(&self, widget: &GtkHandle, packed: usize) {
        if let Some(ed) = widget.downcast_ref::<gtk4::Editable>() {
            ed.connect_changed(move |_| enqueue_if_not_suppressed(packed, "input"));
        }
    }

    pub fn connect_entry_activate(&self, widget: &GtkHandle, packed: usize) {
        if let Some(e) = widget.downcast_ref::<gtk4::Entry>() {
            e.connect_activate(move |_| enqueue_event(packed, "activate"));
        }
    }

    pub fn connect_search_entry_signals(&self, widget: &GtkHandle, packed: usize) {
        if let Some(se) = widget.downcast_ref::<gtk4::SearchEntry>() {
            se.connect_search_changed(move |_| enqueue_if_not_suppressed(packed, "input"));
            se.connect_activate(move |_| enqueue_event(packed, "activate"));
            se.connect_stop_search(move |_| enqueue_event(packed, "cancel"));
        }
    }

    pub fn connect_text_view_changed(&self, widget: &GtkHandle, packed: usize) {
        if let Some(tv) = widget.downcast_ref::<gtk4::TextView>() {
            tv.buffer()
                .connect_changed(move |_| enqueue_if_not_suppressed(packed, "input"));
        }
    }

    pub fn connect_check_toggled(&self, widget: &GtkHandle, packed: usize) {
        if let Some(c) = widget.downcast_ref::<gtk4::CheckButton>() {
            c.connect_toggled(move |_| enqueue_if_not_suppressed(packed, "toggled"));
        }
    }

    pub fn connect_switch_active_notify(&self, widget: &GtkHandle, packed: usize) {
        if let Some(s) = widget.downcast_ref::<gtk4::Switch>() {
            s.connect_active_notify(move |_| enqueue_if_not_suppressed(packed, "toggled"));
        }
    }

    pub fn connect_range_value_changed(&self, widget: &GtkHandle, packed: usize) {
        if let Some(r) = widget.downcast_ref::<gtk4::Range>() {
            r.connect_value_changed(move |_| enqueue_if_not_suppressed(packed, "value-changed"));
        }
    }

    pub fn connect_spin_value_changed(&self, widget: &GtkHandle, packed: usize) {
        if let Some(sb) = widget.downcast_ref::<gtk4::SpinButton>() {
            sb.connect_value_changed(move |_| enqueue_if_not_suppressed(packed, "value-changed"));
        }
    }

    pub fn connect_drop_down_selected_notify(&self, widget: &GtkHandle, packed: usize) {
        if let Some(d) = widget.downcast_ref::<gtk4::DropDown>() {
            d.connect_selected_notify(move |_| enqueue_if_not_suppressed(packed, "value-changed"));
        }
    }

    pub fn connect_expander_expanded_notify(&self, widget: &GtkHandle, packed: usize) {
        if let Some(e) = widget.downcast_ref::<gtk4::Expander>() {
            e.connect_expanded_notify(move |_| enqueue_if_not_suppressed(packed, "toggled"));
        }
    }

    pub fn connect_popover_closed(&self, widget: &GtkHandle, packed: usize) {
        if let Some(p) = widget.downcast_ref::<gtk4::Popover>() {
            p.connect_closed(move |_| enqueue_event(packed, "closed"));
        }
    }

    pub fn connect_edge_reached(&self, scroll: &GtkHandle, packed: usize) {
        if let Some(sw) = scroll.downcast_ref::<gtk4::ScrolledWindow>() {
            sw.connect_edge_reached(move |_, pos| {
                let edge = match pos {
                    gtk4::PositionType::Left => "left",
                    gtk4::PositionType::Right => "right",
                    gtk4::PositionType::Top => "top",
                    _ => "bottom",
                };
                enqueue_event_with_payload(
                    packed,
                    "scroll-edge",
                    EventPayload::Text(format!(r#"{{"edge":"{edge}"}}"#)),
                );
                if pos == gtk4::PositionType::Top {
                    enqueue_event(packed, "scroll-top");
                } else if pos == gtk4::PositionType::Bottom {
                    enqueue_event(packed, "scroll-bottom");
                    enqueue_event(packed, "viewport-reached");
                }
            });
        }
    }

    pub fn connect_scroll_adjustment(&self, scroll: &GtkHandle, packed: usize) {
        if let Some(sw) = scroll.downcast_ref::<gtk4::ScrolledWindow>() {
            sw.vadjustment()
                .connect_value_changed(move |_| enqueue_if_not_suppressed(packed, "scroll"));
        }
    }

    pub fn connect_window_close_request(&self, win: &GtkHandle, packed: usize) {
        if let Some(w) = win.downcast_ref::<gtk4::Window>() {
            w.connect_close_request(move |_| {
                if handle_window_close_request(packed) {
                    glib::Propagation::Stop
                } else {
                    glib::Propagation::Proceed
                }
            });
        }
    }

    pub fn connect_window_destroy(&self, win: &GtkHandle, packed: usize) {
        if let Some(w) = win.downcast_ref::<gtk4::Window>() {
            w.connect_destroy(move |_| mark_window_destroyed(packed));
        }
    }

    pub fn connect_list_box_row_activated(&self, list_box: &GtkHandle, packed: usize) {
        if let Some(lb) = list_box.downcast_ref::<gtk4::ListBox>() {
            lb.connect_row_activated(move |_, row| {
                enqueue_event_with_payload(
                    packed,
                    "row-activated",
                    EventPayload::Int(i64::from(row.index())),
                );
            });
        }
    }

    #[must_use]
    pub fn scroll_metrics_json(&self, scroll: &GtkHandle) -> Option<String> {
        let sw = scroll.downcast_ref::<gtk4::ScrolledWindow>()?;
        let vadj = sw.vadjustment();
        let top = vadj.value();
        let height = vadj.upper();
        let client = vadj.page_size();
        let max_scroll = (height - client).max(0.0);
        let at_top = top <= 1.0;
        let at_bottom = max_scroll <= 1.0 || top + client >= height - 2.0;
        let progress = if max_scroll > 0.0 {
            (top / max_scroll).clamp(0.0, 1.0)
        } else {
            1.0
        };
        let (client_width, _) = self.widget_size(scroll);
        Some(format!(
            r#"{{"scrollTop":{top:.1},"scrollHeight":{height:.1},"clientHeight":{client:.1},"clientWidth":{client_width},"atTop":{at_top},"atBottom":{at_bottom},"progress":{progress:.4}}}"#
        ))
    }

    #[must_use]
    pub fn widget_size(&self, widget: &GtkHandle) -> (i32, i32) {
        let w = widget.as_widget();
        (w.width(), w.height())
    }

    #[must_use]
    pub fn widget_scale_factor(&self, widget: &GtkHandle) -> i32 {
        widget.as_widget().scale_factor().max(1)
    }

    #[must_use]
    pub fn window_flags(&self, win: &GtkHandle) -> (bool, bool) {
        win.downcast_ref::<gtk4::Window>()
            .map_or((false, false), |w| (w.is_maximized(), w.is_active()))
    }

    pub fn attach_click_gesture(
        &self,
        widget: &GtkHandle,
        packed: usize,
        _include_single_click: bool,
    ) {
        let g = gtk4::GestureClick::new();
        g.set_button(1);
        g.connect_pressed(move |_, n_press, x, y| {
            enqueue_event_with_payload(
                packed,
                "mousedown",
                EventPayload::Text(format!(r#"{{"x":{x:.1},"y":{y:.1},"clicks":{n_press}}}"#)),
            );
        });
        g.connect_released(move |_, n_press, x, y| {
            let payload =
                EventPayload::Text(format!(r#"{{"x":{x:.1},"y":{y:.1},"clicks":{n_press}}}"#));
            enqueue_event_with_payload(packed, "mouseup", payload.clone());
            if n_press == 1 {
                enqueue_event_with_payload(packed, "clicked", payload);
            } else if n_press >= 2 {
                enqueue_event_with_payload(packed, "dblclick", payload);
            }
        });
        widget.as_widget().add_controller(g);
    }

    pub fn attach_context_menu_gesture(&self, widget: &GtkHandle, packed: usize) {
        let g = gtk4::GestureClick::new();
        g.set_button(3);
        g.connect_released(move |_, _, x, y| {
            enqueue_event_with_payload(
                packed,
                "contextmenu",
                EventPayload::Text(format!(r#"{{"x":{x:.1},"y":{y:.1},"button":2}}"#)),
            );
        });
        widget.as_widget().add_controller(g);
    }

    pub fn attach_motion_controller(&self, widget: &GtkHandle, packed: usize) {
        let m = gtk4::EventControllerMotion::new();
        m.connect_enter(move |_, x, y| {
            enqueue_event_with_payload(
                packed,
                "mouseenter",
                EventPayload::Text(format!(r#"{{"x":{x:.1},"y":{y:.1}}}"#)),
            );
        });
        m.connect_motion(move |_, x, y| {
            enqueue_event_with_payload(
                packed,
                "mousemove",
                EventPayload::Text(format!(r#"{{"x":{x:.1},"y":{y:.1}}}"#)),
            );
        });
        m.connect_leave(move |_| enqueue_event(packed, "mouseleave"));
        widget.as_widget().add_controller(m);
    }

    pub fn attach_focus_controller(&self, widget: &GtkHandle, packed: usize) {
        let f = gtk4::EventControllerFocus::new();
        f.connect_enter(move |_| {
            enqueue_event_with_payload(packed, "focus", EventPayload::Bool(true));
        });
        f.connect_leave(move |_| {
            enqueue_event_with_payload(packed, "blur", EventPayload::Bool(false));
        });
        widget.as_widget().add_controller(f);
    }

    pub fn attach_key_controller(&self, widget: &GtkHandle, packed: usize) {
        let k = gtk4::EventControllerKey::new();
        k.connect_key_pressed(move |_, keyval, keycode, state| {
            push_key_event("keydown", keyval.into_glib(), keycode, state.bits(), packed);
            glib::Propagation::Proceed
        });
        k.connect_key_released(move |_, keyval, keycode, state| {
            push_key_event("keyup", keyval.into_glib(), keycode, state.bits(), packed);
        });
        widget.as_widget().add_controller(k);
    }

    pub fn attach_wheel_controller(&self, widget: &GtkHandle, packed: usize) {
        let s = gtk4::EventControllerScroll::new(gtk4::EventControllerScrollFlags::BOTH_AXES);
        s.connect_scroll(move |_, dx, dy| {
            enqueue_event_with_payload(
                packed,
                "wheel",
                EventPayload::Text(format!(r#"{{"deltaX":{dx:.2},"deltaY":{dy:.2}}}"#)),
            );
            glib::Propagation::Proceed
        });
        widget.as_widget().add_controller(s);
    }

    pub fn open_window_count(&self) -> u32 {
        gtk4::Window::toplevels().n_items()
    }

    pub fn step_main_context(&self, may_block: bool) {
        let ctx = glib::MainContext::default();
        if may_block {
            ctx.iteration(true);
        }
        while ctx.iteration(false) {}
    }
}

#[cfg(not(target_os = "linux"))]
use super::gtk4_sys::{Gtk4Sys, GtkHandle};

#[cfg(not(target_os = "linux"))]
#[allow(clippy::unused_self, dead_code)]
impl Gtk4Sys {
    pub const fn set_label_text(&self, _lbl: &GtkHandle, _text: &str) {}
    pub const fn set_label_markup(&self, _lbl: &GtkHandle, _markup: &str) {}
    pub const fn set_button_label(&self, _btn: &GtkHandle, _text: &str) {}
    pub const fn set_entry_text(&self, _entry: &GtkHandle, _text: &str) {}
    #[must_use]
    pub const fn get_entry_text(&self, _entry: &GtkHandle) -> String {
        String::new()
    }
    pub const fn set_entry_placeholder(&self, _entry: &GtkHandle, _placeholder: &str) {}
    pub const fn set_switch_active(&self, _sw: &GtkHandle, _active: bool) {}
    #[must_use]
    pub const fn get_switch_active(&self, _sw: &GtkHandle) -> bool {
        false
    }
    pub const fn set_check_button_label(&self, _chk: &GtkHandle, _text: &str) {}
    pub const fn set_check_button_active(&self, _chk: &GtkHandle, _active: bool) {}
    #[must_use]
    pub const fn get_check_button_active(&self, _chk: &GtkHandle) -> bool {
        false
    }
    pub const fn set_slider_value(&self, _scale: &GtkHandle, _val: f64) {}
    #[must_use]
    pub const fn get_slider_value(&self, _scale: &GtkHandle) -> i64 {
        0
    }
    pub const fn set_drop_down_options(&self, _dd: &GtkHandle, _raw_csv: &str) {}
    pub const fn set_drop_down_selected(&self, _dd: &GtkHandle, _idx: u32) {}
    #[must_use]
    pub const fn get_drop_down_selected(&self, _dd: &GtkHandle) -> i64 {
        0
    }
    pub const fn add_css_class(&self, _widget: &GtkHandle, _class_name: &str) {}
    pub const fn remove_css_class(&self, _widget: &GtkHandle, _class_name: &str) {}
    pub const fn set_window_child(&self, _win: &GtkHandle, _child: &GtkHandle) {}
    pub const fn clear_window_child(&self, _win: &GtkHandle) {}
    pub const fn box_append(&self, _bx: &GtkHandle, _child: &GtkHandle) {}
    pub const fn box_insert_after(
        &self,
        _bx: &GtkHandle,
        _child: &GtkHandle,
        _sibling: Option<&GtkHandle>,
    ) {
    }
    pub const fn box_reorder_after(
        &self,
        _bx: &GtkHandle,
        _child: &GtkHandle,
        _sibling: Option<&GtkHandle>,
    ) {
    }
    pub const fn box_remove(&self, _bx: &GtkHandle, _child: &GtkHandle) {}
    pub const fn destroy_window(&self, _win: &GtkHandle) {}
    pub const fn connect_clicked(&self, _btn: &GtkHandle, _packed: usize) {}
    pub const fn connect_editable_changed(&self, _widget: &GtkHandle, _packed: usize) {}
    pub const fn connect_entry_activate(&self, _widget: &GtkHandle, _packed: usize) {}
    pub const fn connect_search_entry_signals(&self, _widget: &GtkHandle, _packed: usize) {}
    pub const fn connect_text_view_changed(&self, _widget: &GtkHandle, _packed: usize) {}
    pub const fn connect_check_toggled(&self, _widget: &GtkHandle, _packed: usize) {}
    pub const fn connect_switch_active_notify(&self, _widget: &GtkHandle, _packed: usize) {}
    pub const fn connect_range_value_changed(&self, _widget: &GtkHandle, _packed: usize) {}
    pub const fn connect_spin_value_changed(&self, _widget: &GtkHandle, _packed: usize) {}
    pub const fn connect_drop_down_selected_notify(&self, _widget: &GtkHandle, _packed: usize) {}
    pub const fn connect_expander_expanded_notify(&self, _widget: &GtkHandle, _packed: usize) {}
    pub const fn connect_popover_closed(&self, _widget: &GtkHandle, _packed: usize) {}
    pub const fn connect_edge_reached(&self, _scroll: &GtkHandle, _packed: usize) {}
    pub const fn connect_scroll_adjustment(&self, _scroll: &GtkHandle, _packed: usize) {}
    pub const fn connect_window_close_request(&self, _win: &GtkHandle, _packed: usize) {}
    pub const fn connect_window_destroy(&self, _win: &GtkHandle, _packed: usize) {}
    pub const fn connect_list_box_row_activated(&self, _list_box: &GtkHandle, _packed: usize) {}
    #[must_use]
    pub const fn scroll_metrics_json(&self, _scroll: &GtkHandle) -> Option<String> {
        None
    }
    #[must_use]
    pub const fn widget_size(&self, _widget: &GtkHandle) -> (i32, i32) {
        (0, 0)
    }
    #[must_use]
    pub const fn widget_scale_factor(&self, _widget: &GtkHandle) -> i32 {
        1
    }
    #[must_use]
    pub const fn window_flags(&self, _win: &GtkHandle) -> (bool, bool) {
        (false, false)
    }
    pub const fn attach_click_gesture(
        &self,
        _widget: &GtkHandle,
        _packed: usize,
        _include_single_click: bool,
    ) {
    }
    pub const fn attach_context_menu_gesture(&self, _widget: &GtkHandle, _packed: usize) {}
    pub const fn attach_motion_controller(&self, _widget: &GtkHandle, _packed: usize) {}
    pub const fn attach_focus_controller(&self, _widget: &GtkHandle, _packed: usize) {}
    pub const fn attach_key_controller(&self, _widget: &GtkHandle, _packed: usize) {}
    pub const fn attach_wheel_controller(&self, _widget: &GtkHandle, _packed: usize) {}
    #[must_use]
    pub const fn open_window_count(&self) -> u32 {
        0
    }
    pub const fn step_main_context(&self, _may_block: bool) {}
}
