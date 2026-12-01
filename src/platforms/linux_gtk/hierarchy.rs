#![allow(unsafe_code)]

use super::super::gtk4_sys::{Gtk4Sys, GtkHandle};
use super::{GtkLinuxBackend, GtkWidgetType};
use crate::engine::NodeId;

impl GtkLinuxBackend {
    pub(super) fn sync_paned_children(&self, paned_id: NodeId) {
        let (Some(gtk), Some(paned_w)) = (&self.gtk, self.widgets.get(&paned_id)) else {
            return;
        };
        let Some(p_h) = paned_w.handle else { return };
        let mut real_handles = paned_w.children.iter().filter_map(|cid| {
            self.widgets
                .get(cid)
                .filter(|w| !w.kind.is_toplevel() && w.kind != GtkWidgetType::Popover)
                .and_then(|w| w.handle)
        });
        let start = real_handles.next();
        let end = real_handles.next();
        gtk.paned_set_start_child(p_h, None);
        gtk.paned_set_end_child(p_h, None);
        gtk.paned_set_start_child(p_h, start);
        gtk.paned_set_end_child(p_h, end);
    }

    pub(super) fn resolve_grid_cell(
        &self,
        parent: NodeId,
        child: NodeId,
        fallback_idx: i32,
    ) -> (i32, i32) {
        let cols = self
            .widgets
            .get(&parent)
            .map_or(2, |w| w.grid_columns)
            .max(1);
        let child_w = self.widgets.get(&child);
        let col = child_w
            .and_then(|w| w.grid_col)
            .unwrap_or(fallback_idx % cols);
        let row = child_w
            .and_then(|w| w.grid_row)
            .unwrap_or(fallback_idx / cols);
        (col, row)
    }

    pub(in super::super) fn sync_grid_children(
        &self,
        grid_id: NodeId,
        newly_added: Option<NodeId>,
    ) {
        let Some(gtk) = &self.gtk else {
            return;
        };
        let Some(grid_w) = self.widgets.get(&grid_id) else {
            return;
        };
        if grid_w.kind != GtkWidgetType::Grid {
            return;
        }
        let Some(p_h) = grid_w.handle else {
            return;
        };
        let mut placements: Vec<(NodeId, GtkHandle, i32, i32, bool)> = Vec::new();
        let mut real_idx: i32 = 0;
        for &child_id in &grid_w.children {
            let Some(child_w) = self.widgets.get(&child_id) else {
                continue;
            };
            if child_w.kind.is_toplevel() || child_w.kind == GtkWidgetType::Popover {
                continue;
            }
            if let Some(c_h) = child_w.handle {
                let (col, row) = self.resolve_grid_cell(grid_id, child_id, real_idx);
                placements.push((child_id, c_h, col, row, Some(child_id) == newly_added));
                real_idx += 1;
            }
        }
        for &(_, c_h, _, _, is_new) in &placements {
            if !is_new {
                gtk.grid_detach_keeping_ref(p_h, c_h);
            }
        }
        for (_, c_h, col, row, is_new) in placements {
            if is_new {
                gtk.grid_attach(p_h, c_h, col, row);
            } else {
                gtk.grid_attach_releasing_ref(p_h, c_h, col, row);
            }
        }
    }

    pub(super) fn apply_append_child(&mut self, parent: NodeId, child: NodeId) {
        self.parent_of.insert(child, parent);
        let (Some(parent_w), Some(child_w)) = (self.widgets.get(&parent), self.widgets.get(&child))
        else {
            return;
        };
        let parent_kind = parent_w.kind;
        if child_w.kind.is_toplevel() {
            if let Some(pw) = self.widgets.get_mut(&parent)
                && !pw.children.contains(&child)
            {
                pw.children.push(child);
            }
            self.sync_dialog_transient_and_present(child);
            return;
        }
        if child_w.kind == GtkWidgetType::Popover {
            if let Some(pw) = self.widgets.get_mut(&parent)
                && !pw.children.contains(&child)
            {
                pw.children.push(child);
            }
            self.sync_popover_anchor(child, Some(parent));
            return;
        }
        if parent_kind == GtkWidgetType::Paned {
            if let Some(pw) = self.widgets.get_mut(&parent) {
                pw.children.push(child);
            }
            self.sync_paned_children(parent);
            return;
        }
        let real_child_count = parent_w
            .children
            .iter()
            .filter(|cid| {
                self.widgets.get(cid).is_some_and(|w| {
                    w.handle.is_some() && !w.kind.is_toplevel() && w.kind != GtkWidgetType::Popover
                })
            })
            .count();
        let child_index = i32::try_from(real_child_count).unwrap_or(0);
        let grid_cell = if parent_kind == GtkWidgetType::Grid {
            Some(self.resolve_grid_cell(parent, child, child_index))
        } else {
            None
        };
        let (Some(parent_w), Some(child_w)) = (self.widgets.get(&parent), self.widgets.get(&child))
        else {
            return;
        };
        if let (Some(gtk), Some(p_h), Some(c_h)) = (&self.gtk, parent_w.handle, child_w.handle) {
            match parent_kind {
                kind if kind.is_toplevel() => {
                    if child_w.kind == GtkWidgetType::HeaderBar {
                        gtk.set_window_titlebar(p_h, c_h);
                    } else {
                        gtk.set_window_child(p_h, c_h);
                    }
                }
                GtkWidgetType::HeaderBar => gtk.header_bar_pack_end(p_h, c_h),
                GtkWidgetType::Scroll => gtk.set_scrolled_child(p_h, c_h),
                GtkWidgetType::Box => gtk.box_append(p_h, c_h),
                GtkWidgetType::FlowBox => gtk.flow_box_append(p_h, c_h),
                GtkWidgetType::ListView => gtk.list_box_append(p_h, c_h),
                GtkWidgetType::Popover => gtk.set_popover_child(p_h, Some(c_h)),
                GtkWidgetType::Stack => {
                    let fallback = format!("page_{child_index}");
                    let page_name = child_w.dom_id.as_deref().unwrap_or(&fallback);
                    gtk.stack_add_named(p_h, c_h, page_name);
                    if parent_w.active_stack_page.as_deref() == Some(page_name) {
                        gtk.set_stack_visible_child_name(p_h, page_name);
                    }
                }
                GtkWidgetType::Expander => gtk.set_expander_child(p_h, Some(c_h)),
                GtkWidgetType::Clamp => gtk.set_clamp_child(p_h, Some(c_h)),
                GtkWidgetType::Grid => {
                    let (col, row) = grid_cell.unwrap_or((child_index % 2, child_index / 2));
                    gtk.grid_attach(p_h, c_h, col, row);
                }
                _ => {}
            }
        }
        if let Some(pw) = self.widgets.get_mut(&parent) {
            pw.children.push(child);
        }
    }

    fn reorder_logical_child_before(
        children: &mut Vec<NodeId>,
        child: NodeId,
        ref_child: Option<NodeId>,
    ) {
        children.retain(|c| *c != child);
        if let Some(ref_id) = ref_child
            && let Some(pos) = children.iter().position(|c| *c == ref_id)
        {
            children.insert(pos, child);
        } else {
            children.push(child);
        }
    }

    pub(super) fn apply_insert_before(
        &mut self,
        parent: NodeId,
        child: NodeId,
        ref_child: Option<NodeId>,
    ) {
        self.parent_of.insert(child, parent);
        let (Some(parent_w), Some(child_w)) = (self.widgets.get(&parent), self.widgets.get(&child))
        else {
            return;
        };
        let parent_kind = parent_w.kind;
        if child_w.kind.is_toplevel() {
            if let Some(pw) = self.widgets.get_mut(&parent) {
                Self::reorder_logical_child_before(&mut pw.children, child, ref_child);
            }
            self.sync_dialog_transient_and_present(child);
            return;
        }
        if child_w.kind == GtkWidgetType::Popover {
            if let Some(pw) = self.widgets.get_mut(&parent) {
                Self::reorder_logical_child_before(&mut pw.children, child, ref_child);
            }
            self.sync_popover_anchor(child, Some(parent));
            return;
        }

        let mut prev_real_sibling: Option<GtkHandle> = None;
        let mut real_insert_idx: i32 = 0;
        let mut total_real_children: i32 = 0;
        let mut found_ref = false;
        for sibling_id in &parent_w.children {
            if Some(*sibling_id) == ref_child {
                found_ref = true;
            }
            if *sibling_id == child {
                continue;
            }
            if let Some(sib_w) = self.widgets.get(sibling_id)
                && !sib_w.kind.is_toplevel()
                && sib_w.kind != GtkWidgetType::Popover
                && let Some(h) = sib_w.handle
            {
                if !found_ref {
                    prev_real_sibling = Some(h);
                    real_insert_idx += 1;
                }
                total_real_children += 1;
            }
        }
        let target_idx = if ref_child.is_some() && found_ref {
            real_insert_idx
        } else {
            total_real_children
        };

        let (Some(parent_w), Some(child_w)) = (self.widgets.get(&parent), self.widgets.get(&child))
        else {
            return;
        };

        let stack_page_name = child_w.dom_id.clone();
        let active_stack_page = parent_w.active_stack_page.clone();
        let was_existing = parent_w.children.contains(&child);
        if parent_kind != GtkWidgetType::Paned
            && parent_kind != GtkWidgetType::Grid
            && let (Some(gtk), Some(c_h), Some(p_h)) = (&self.gtk, child_w.handle, parent_w.handle)
        {
            Self::attach_gtk_child_at(
                gtk,
                parent_kind,
                child_w.kind,
                p_h,
                c_h,
                ref_child.is_some(),
                prev_real_sibling,
                target_idx,
                None,
                stack_page_name.as_deref(),
                active_stack_page.as_deref(),
                was_existing,
            );
        }

        if let Some(pw) = self.widgets.get_mut(&parent) {
            Self::reorder_logical_child_before(&mut pw.children, child, ref_child);
        }
        if parent_kind == GtkWidgetType::Paned {
            self.sync_paned_children(parent);
        } else if parent_kind == GtkWidgetType::Grid {
            self.sync_grid_children(parent, if was_existing { None } else { Some(child) });
        }
    }

    #[allow(clippy::too_many_arguments, clippy::fn_params_excessive_bools)]
    pub(super) fn attach_gtk_child_at(
        gtk: &Gtk4Sys,
        parent_kind: GtkWidgetType,
        child_kind: GtkWidgetType,
        p_h: GtkHandle,
        c_h: GtkHandle,
        has_ref: bool,
        prev_real_sibling: Option<GtkHandle>,
        target_idx: i32,
        grid_cell: Option<(i32, i32)>,
        stack_page_name: Option<&str>,
        active_stack_page: Option<&str>,
        is_existing_child: bool,
    ) {
        match parent_kind {
            kind if kind.is_toplevel() => {
                if child_kind == GtkWidgetType::HeaderBar {
                    gtk.set_window_titlebar(p_h, c_h);
                } else {
                    gtk.set_window_child(p_h, c_h);
                }
            }
            GtkWidgetType::HeaderBar => gtk.header_bar_pack_end(p_h, c_h),
            GtkWidgetType::Scroll => gtk.set_scrolled_child(p_h, c_h),
            GtkWidgetType::Clamp => gtk.set_clamp_child(p_h, Some(c_h)),
            GtkWidgetType::Expander => gtk.set_expander_child(p_h, Some(c_h)),
            GtkWidgetType::Box => {
                if is_existing_child {
                    gtk.box_reorder_after(p_h, c_h, prev_real_sibling);
                } else if has_ref {
                    gtk.box_insert_after(p_h, c_h, prev_real_sibling);
                } else {
                    gtk.box_append(p_h, c_h);
                }
            }
            GtkWidgetType::FlowBox => {
                if is_existing_child {
                    gtk.flow_box_reorder(p_h, c_h, target_idx, has_ref);
                } else if has_ref {
                    gtk.flow_box_insert(p_h, c_h, target_idx);
                } else {
                    gtk.flow_box_append(p_h, c_h);
                }
            }
            GtkWidgetType::ListView => {
                if is_existing_child {
                    gtk.list_box_reorder(p_h, c_h, target_idx, has_ref);
                } else if has_ref {
                    gtk.list_box_insert(p_h, c_h, target_idx);
                } else {
                    gtk.list_box_append(p_h, c_h);
                }
            }
            GtkWidgetType::Popover => gtk.set_popover_child(p_h, Some(c_h)),
            GtkWidgetType::Grid => {
                let (col, row) = grid_cell.unwrap_or((target_idx % 2, target_idx / 2));
                gtk.grid_attach(p_h, c_h, col, row);
            }
            GtkWidgetType::Stack => {
                let fallback = format!("page_{target_idx}");
                let page_name = stack_page_name.unwrap_or(&fallback);
                gtk.stack_add_named(p_h, c_h, page_name);
                if active_stack_page == Some(page_name) {
                    gtk.set_stack_visible_child_name(p_h, page_name);
                }
            }
            _ => {}
        }
    }

    pub(super) fn apply_remove_child(&mut self, parent: NodeId, child: NodeId) {
        self.parent_of.remove(&child);
        let mut is_paned = false;
        if let (Some(gtk), Some(parent_w), Some(child_w)) = (
            &self.gtk,
            self.widgets.get(&parent),
            self.widgets.get(&child),
        ) && let Some(p_h) = parent_w.handle
        {
            if child_w.kind == GtkWidgetType::Popover {
                if let Some(c_h) = child_w.handle {
                    gtk.popover_detach(c_h);
                }
            } else if parent_w.kind == GtkWidgetType::Paned {
                is_paned = true;
            } else if !child_w.kind.is_toplevel() && child_w.handle.is_some() {
                match parent_w.kind {
                    kind if kind.is_toplevel() => {
                        if child_w.kind == GtkWidgetType::HeaderBar {
                            gtk.clear_window_titlebar(p_h);
                        } else {
                            gtk.clear_window_child(p_h);
                        }
                    }
                    GtkWidgetType::HeaderBar => {
                        if let Some(c_h) = child_w.handle {
                            gtk.header_bar_remove(p_h, c_h);
                        }
                    }
                    GtkWidgetType::Scroll => gtk.clear_scrolled_child(p_h),
                    GtkWidgetType::Box => {
                        if let Some(c_h) = child_w.handle {
                            gtk.box_remove(p_h, c_h);
                        }
                    }
                    GtkWidgetType::Grid => {
                        if let Some(c_h) = child_w.handle {
                            gtk.grid_remove(p_h, c_h);
                        }
                    }
                    GtkWidgetType::FlowBox => {
                        if let Some(c_h) = child_w.handle {
                            gtk.flow_box_remove(p_h, c_h);
                        }
                    }
                    GtkWidgetType::ListView => {
                        if let Some(c_h) = child_w.handle {
                            gtk.list_box_remove(p_h, c_h);
                        }
                    }
                    GtkWidgetType::Popover => gtk.set_popover_child(p_h, None),
                    GtkWidgetType::Stack => {
                        if let Some(c_h) = child_w.handle {
                            gtk.stack_remove(p_h, c_h);
                        }
                    }
                    GtkWidgetType::Expander => gtk.set_expander_child(p_h, None),
                    GtkWidgetType::Clamp => gtk.set_clamp_child(p_h, None),
                    _ => {}
                }
            }
        }
        let is_grid = self.widgets.get_mut(&parent).is_some_and(|pw| {
            pw.children.retain(|c| *c != child);
            pw.kind == GtkWidgetType::Grid
        });
        if is_paned {
            self.sync_paned_children(parent);
        } else if is_grid {
            self.sync_grid_children(parent, None);
        }
    }
}
