use super::layout_solver::{
    LayoutRect, compute_parent_relative_bounds, is_layout_impacting_attribute, solve_scene_layout,
};
use super::scene_state::NativeSceneState;
use crate::engine::{EventMask, NativeEvent, NodeId, RenderCommand, coalesce_frame_events};
use std::cell::Cell;
use std::collections::HashMap;

/// Returns `true` when applying `cmd` to `state` can change solved layout geometry.
///
/// Must be evaluated **before** `state.apply_command(cmd, ...)` so attribute value diffs
/// and active theme comparisons observe the pre-mutation state.
#[allow(clippy::redundant_pub_crate)]
pub(crate) fn command_affects_layout(cmd: &RenderCommand, state: &NativeSceneState) -> bool {
    match cmd {
        RenderCommand::CreateWidget { .. }
        | RenderCommand::AppendChild { .. }
        | RenderCommand::InsertBefore { .. }
        | RenderCommand::RemoveChild { .. }
        | RenderCommand::DestroyWidget { .. }
        | RenderCommand::ApplyStyleClass { .. }
        | RenderCommand::RemoveStyleClass { .. } => true,
        RenderCommand::RegisterStyle { rule, .. } => rule.pseudo_class.is_none(),
        RenderCommand::SetTheme { theme } => *theme != state.active_theme(),
        RenderCommand::SetAttribute { node, key, value } => {
            is_layout_impacting_attribute(key)
                && state.get_node(*node).is_some_and(|n| {
                    n.attributes.get(key).map(String::as_str) != Some(value.as_str())
                })
        }
        RenderCommand::CreateComment { .. }
        | RenderCommand::SetText { .. }
        | RenderCommand::SetWindowIcon { .. } => false,
    }
}

/// Diffs `next` parent-relative bounds against `cached`, updating `cached` in place and
/// returning only entries whose `LayoutRect` is new or changed.
#[allow(clippy::redundant_pub_crate)]
pub(crate) fn diff_parent_relative_bounds(
    cached: &mut HashMap<NodeId, LayoutRect>,
    next: &HashMap<NodeId, LayoutRect>,
) -> HashMap<NodeId, LayoutRect> {
    cached.retain(|id, _| next.contains_key(id));
    let mut changed = HashMap::new();
    for (&id, &rect) in next {
        if cached.get(&id).copied() != Some(rect) {
            cached.insert(id, rect);
            changed.insert(id, rect);
        }
    }
    changed
}

/// Platform-specific native driver plugged into [`RetainedSceneBackend`].
///
/// Separates OS handle realization, live event pumping, and layout/attribute application
/// (`WinUiFfiDriver`, `AppKitFfiDriver`) from the shared retained scene-graph lifecycle.
#[allow(clippy::redundant_pub_crate)]
pub(crate) trait RetainedNativeDriver {
    fn is_native_display_active(&self) -> bool;
    fn is_ffi_loaded(&self) -> bool;
    fn open_window_count(&self) -> u32;
    fn live_handle_count(&self) -> usize;
    fn root_default_sizes(&self) -> Vec<(NodeId, i32, i32)>;
    fn flip_y_for_cocoa(&self) -> bool {
        false
    }
    fn register_node(&mut self, id: NodeId, mapped_tag: &'static str);
    fn update_event_mask(&mut self, id: NodeId, mask: EventMask);
    fn unregister_node(&mut self, id: NodeId);
    fn pump_live_events(&self) -> Vec<NativeEvent>;
    fn apply_live_command(&mut self, cmd: &RenderCommand, state: &NativeSceneState);
    fn apply_live_layout(
        &mut self,
        state: &NativeSceneState,
        changed_parent_rects: &HashMap<NodeId, LayoutRect>,
    );
    fn shutdown(&mut self);
}

/// Shared Bridge/Template-Method engine for retained native OS backends (`Windows WinUI`, `macOS AppKit`).
#[allow(clippy::redundant_pub_crate)]
pub(crate) struct RetainedSceneBackend<D: RetainedNativeDriver> {
    pub flushed_frames: u64,
    pub(crate) state: NativeSceneState,
    pub(crate) layout_rects: HashMap<NodeId, LayoutRect>,
    last_parent_bounds: HashMap<NodeId, LayoutRect>,
    pub(crate) layout_dirty: Cell<bool>,
    pub(crate) driver: D,
}

impl<D: RetainedNativeDriver> RetainedSceneBackend<D> {
    pub(crate) fn new(driver: D) -> Self {
        Self {
            flushed_frames: 0,
            state: NativeSceneState::default(),
            layout_rects: HashMap::new(),
            last_parent_bounds: HashMap::new(),
            layout_dirty: Cell::new(false),
            driver,
        }
    }

    pub(crate) fn is_ffi_loaded(&self) -> bool {
        self.driver.is_ffi_loaded()
    }

    pub(crate) fn open_window_count(&self) -> u32 {
        self.driver.open_window_count()
    }

    pub(crate) fn recompute_layout(&mut self) {
        self.layout_rects.clear();
        for (root_id, default_w, default_h) in self.driver.root_default_sizes() {
            let (win_w, win_h) = self.state.window_size_or(root_id, default_w, default_h);
            let solved = solve_scene_layout(&self.state, root_id, win_w, win_h);
            self.layout_rects.extend(solved);
        }
    }

    fn invalidate_subtree_bounds(&mut self, root: NodeId) {
        let mut stack = vec![root];
        while let Some(id) = stack.pop() {
            self.last_parent_bounds.remove(&id);
            if let Some(node) = self.state.get_node(id) {
                stack.extend(node.children.iter().copied());
            }
        }
    }

    pub(crate) fn step_native_events(&self) -> Vec<NativeEvent> {
        let mut merged = self.driver.pump_live_events();
        merged.retain(|ev| self.state.get_node(ev.node).is_some());
        merged.extend(self.state.drain_events());
        let coalesced = coalesce_frame_events(merged);
        self.state.record_window_resize_events(&coalesced);
        if coalesced.iter().any(|ev| ev.event_name == "resize") {
            self.layout_dirty.set(true);
        }
        coalesced
    }

    pub(crate) fn flush_commands(
        &mut self,
        backend_name: &str,
        commands: &[RenderCommand],
        anchor_tag: &'static str,
        map_tag: fn(&str) -> &'static str,
    ) {
        let mut layout_dirty = self.layout_dirty.replace(false);
        if commands.is_empty() && !layout_dirty {
            return;
        }
        if !commands.is_empty() {
            self.flushed_frames += 1;
            crate::platforms::trace_flush_commands(
                backend_name,
                self.flushed_frames,
                commands,
                map_tag,
            );
            for cmd in commands {
                if !layout_dirty && command_affects_layout(cmd, &self.state) {
                    layout_dirty = true;
                }
                self.state.apply_command(cmd, anchor_tag, map_tag);
                match cmd {
                    RenderCommand::CreateWidget { id, tag } => {
                        self.last_parent_bounds.remove(id);
                        self.driver.register_node(*id, map_tag(tag));
                    }
                    RenderCommand::AppendChild { child, .. }
                    | RenderCommand::InsertBefore { child, .. } => {
                        self.invalidate_subtree_bounds(*child);
                    }
                    RenderCommand::SetAttribute { node, key, value } if key == "event-mask" => {
                        self.driver
                            .update_event_mask(*node, EventMask::parse_attr(value));
                    }
                    RenderCommand::SetAttribute { node, key, value }
                        if key == "prevent-close" && NativeSceneState::parse_truthy_attr(value) =>
                    {
                        self.driver
                            .update_event_mask(*node, EventMask::CLOSE_REQUEST);
                    }
                    RenderCommand::DestroyWidget { id } => {
                        self.last_parent_bounds.remove(id);
                        self.driver.unregister_node(*id);
                    }
                    _ => {}
                }
                self.driver.apply_live_command(cmd, &self.state);
            }
        }
        if layout_dirty {
            self.recompute_layout();
            let parent_rel = compute_parent_relative_bounds(
                &self.state,
                &self.layout_rects,
                self.driver.flip_y_for_cocoa(),
            );
            let changed_rects =
                diff_parent_relative_bounds(&mut self.last_parent_bounds, &parent_rel);
            if !changed_rects.is_empty() {
                self.driver.apply_live_layout(&self.state, &changed_rects);
            }
        }
    }
}

impl<D: RetainedNativeDriver> Drop for RetainedSceneBackend<D> {
    fn drop(&mut self) {
        self.driver.shutdown();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::desktop::DesktopTheme;
    use crate::engine::{EventPayload, StyleId, StyleRule, WindowIconAsset};

    const fn nid(index: usize) -> NodeId {
        NodeId {
            index,
            generation: 1,
        }
    }

    fn map_test_tag(tag: &str) -> &'static str {
        match tag {
            "ng-window" => "Microsoft.UI.Xaml.Window",
            "ng-box" => "Microsoft.UI.Xaml.Controls.StackPanel",
            "ng-button" => "Microsoft.UI.Xaml.Controls.Button",
            "ng-canvas" => "Microsoft.UI.Xaml.Controls.Canvas",
            "ng-popover" => "Microsoft.UI.Xaml.Controls.Flyout",
            _ => "Microsoft.UI.Xaml.Controls.TextBlock",
        }
    }

    #[derive(Default)]
    struct MockDriver {
        roots: Vec<(NodeId, i32, i32)>,
        applied_batches: Vec<HashMap<NodeId, LayoutRect>>,
        live_commands: usize,
    }

    impl RetainedNativeDriver for MockDriver {
        fn is_native_display_active(&self) -> bool {
            true
        }

        fn is_ffi_loaded(&self) -> bool {
            true
        }

        fn open_window_count(&self) -> u32 {
            u32::try_from(self.roots.len()).unwrap_or(u32::MAX)
        }

        fn live_handle_count(&self) -> usize {
            self.roots.len()
        }

        fn root_default_sizes(&self) -> Vec<(NodeId, i32, i32)> {
            self.roots.clone()
        }

        fn register_node(&mut self, id: NodeId, mapped_tag: &'static str) {
            if mapped_tag == "Microsoft.UI.Xaml.Window" {
                self.roots.push((id, 800, 600));
            }
        }

        fn update_event_mask(&mut self, _id: NodeId, _mask: EventMask) {}

        fn unregister_node(&mut self, id: NodeId) {
            self.roots.retain(|(root_id, _, _)| *root_id != id);
        }

        fn pump_live_events(&self) -> Vec<NativeEvent> {
            Vec::new()
        }

        fn apply_live_command(&mut self, _cmd: &RenderCommand, _state: &NativeSceneState) {
            self.live_commands += 1;
        }

        fn apply_live_layout(
            &mut self,
            _state: &NativeSceneState,
            changed_parent_rects: &HashMap<NodeId, LayoutRect>,
        ) {
            self.applied_batches.push(changed_parent_rects.clone());
        }

        fn shutdown(&mut self) {}
    }

    fn flush(backend: &mut RetainedSceneBackend<MockDriver>, cmds: &[RenderCommand]) {
        backend.flush_commands(
            "Mock",
            cmds,
            "Microsoft.UI.Xaml.AnchorComment",
            map_test_tag,
        );
    }

    fn attr(node: NodeId, key: &str, value: &str) -> RenderCommand {
        RenderCommand::SetAttribute {
            node,
            key: String::from(key),
            value: String::from(value),
        }
    }

    #[test]
    fn paint_only_flushes_skip_layout_solve_and_apply_live_layout() {
        let mut backend = RetainedSceneBackend::new(MockDriver::default());
        let (win, root_box, label, canvas, comment) = (nid(1), nid(2), nid(3), nid(4), nid(5));

        flush(
            &mut backend,
            &[
                RenderCommand::CreateWidget {
                    id: win,
                    tag: String::from("ng-window"),
                },
                RenderCommand::CreateWidget {
                    id: root_box,
                    tag: String::from("ng-box"),
                },
                RenderCommand::CreateWidget {
                    id: label,
                    tag: String::from("ng-label"),
                },
                RenderCommand::CreateWidget {
                    id: canvas,
                    tag: String::from("ng-canvas"),
                },
                RenderCommand::AppendChild {
                    parent: win,
                    child: root_box,
                },
                RenderCommand::AppendChild {
                    parent: root_box,
                    child: label,
                },
                RenderCommand::AppendChild {
                    parent: root_box,
                    child: canvas,
                },
            ],
        );
        assert_eq!(backend.driver.applied_batches.len(), 1);
        let baseline_rects = backend.layout_rects.clone();
        backend.driver.applied_batches.clear();

        let non_layout_attrs = [
            "commands",
            "gpu-commands",
            "render-mode",
            "event-mask",
            "title",
            "label",
            "value",
            "text",
            "sensitive",
            "prevent-close",
            "style",
            "backdrop",
            "window-backdrop",
            "theme",
            "dark-mode",
            "drop-target",
            "modal",
            "transient-for",
            "scroll-to",
            "scroll-anchor",
        ];
        let mut paint_batch = vec![
            RenderCommand::CreateComment {
                id: comment,
                text: String::from("@if"),
            },
            RenderCommand::SetText {
                id: label,
                text: String::from("Frame 42"),
            },
            RenderCommand::SetWindowIcon {
                node: win,
                icon: WindowIconAsset::default_embedded("com.test.retained")
                    .expect("default embedded icon"),
            },
            RenderCommand::RegisterStyle {
                style_id: StyleId(99),
                rule: StyleRule {
                    class_name: String::from("btn"),
                    pseudo_class: Some(String::from("hover")),
                    background: Some(String::from("#2563eb")),
                    ..StyleRule::default()
                },
            },
            RenderCommand::SetTheme {
                theme: DesktopTheme::Dark,
            },
        ];
        for key in non_layout_attrs {
            paint_batch.push(attr(canvas, key, "1"));
        }

        flush(&mut backend, &paint_batch);
        assert!(
            backend.driver.applied_batches.is_empty(),
            "paint-only flush must call apply_live_layout zero times"
        );
        assert_eq!(backend.layout_rects, baseline_rects);
    }

    fn setup_two_button_scene() -> (
        RetainedSceneBackend<MockDriver>,
        NodeId,
        NodeId,
        NodeId,
        NodeId,
    ) {
        let mut backend = RetainedSceneBackend::new(MockDriver::default());
        let (win, root_box, btn1, btn2) = (nid(1), nid(2), nid(3), nid(4));
        flush(
            &mut backend,
            &[
                RenderCommand::CreateWidget {
                    id: win,
                    tag: String::from("ng-window"),
                },
                RenderCommand::CreateWidget {
                    id: root_box,
                    tag: String::from("ng-box"),
                },
                RenderCommand::CreateWidget {
                    id: btn1,
                    tag: String::from("ng-button"),
                },
                RenderCommand::CreateWidget {
                    id: btn2,
                    tag: String::from("ng-button"),
                },
                attr(root_box, "orientation", "vertical"),
                attr(btn1, "halign", "start"),
                attr(btn1, "width", "100"),
                attr(btn1, "height", "36"),
                attr(btn2, "halign", "start"),
                attr(btn2, "width", "100"),
                attr(btn2, "height", "36"),
                RenderCommand::AppendChild {
                    parent: win,
                    child: root_box,
                },
                RenderCommand::AppendChild {
                    parent: root_box,
                    child: btn1,
                },
                RenderCommand::AppendChild {
                    parent: root_box,
                    child: btn2,
                },
            ],
        );
        (backend, win, root_box, btn1, btn2)
    }

    #[test]
    fn layout_mutations_recompute_and_diff_only_changed_rects() {
        let (mut backend, win, root_box, btn1, btn2) = setup_two_button_scene();
        let btn3 = nid(5);
        assert_eq!(backend.driver.applied_batches.len(), 1);
        assert_eq!(backend.driver.applied_batches[0].len(), 4);
        backend.driver.applied_batches.clear();

        // 1. Layout attribute change on btn2 only changes btn2's parent-relative rect.
        flush(&mut backend, &[attr(btn2, "width", "180")]);
        assert_eq!(backend.driver.applied_batches.len(), 1);
        assert_eq!(backend.driver.applied_batches[0].len(), 1);
        assert_eq!(backend.driver.applied_batches[0][&btn2].width, 180);
        backend.driver.applied_batches.clear();

        // Re-setting the same value is a no-op.
        flush(&mut backend, &[attr(btn2, "width", "180")]);
        assert_eq!(backend.driver.applied_batches.len(), 0);

        // 2. Structural child addition only emits the newly added child's rect.
        flush(
            &mut backend,
            &[
                RenderCommand::CreateWidget {
                    id: btn3,
                    tag: String::from("ng-button"),
                },
                attr(btn3, "halign", "start"),
                attr(btn3, "width", "90"),
                attr(btn3, "height", "36"),
                RenderCommand::AppendChild {
                    parent: root_box,
                    child: btn3,
                },
            ],
        );
        assert_eq!(backend.driver.applied_batches.len(), 1);
        assert_eq!(backend.driver.applied_batches[0].len(), 1);
        assert!(backend.driver.applied_batches[0].contains_key(&btn3));
        backend.driver.applied_batches.clear();

        // 3. SetTheme change with a theme-scoped style rule only emits affected btn1.
        flush(
            &mut backend,
            &[
                RenderCommand::RegisterStyle {
                    style_id: StyleId(1),
                    rule: StyleRule {
                        class_name: String::from("themed"),
                        ..StyleRule::default()
                    },
                },
                RenderCommand::RegisterStyle {
                    style_id: StyleId(2),
                    rule: StyleRule {
                        class_name: String::from("themed"),
                        media_theme: Some(String::from("light")),
                        min_width: Some(260),
                        ..StyleRule::default()
                    },
                },
                RenderCommand::ApplyStyleClass {
                    node: btn1,
                    style_id: StyleId(1),
                },
            ],
        );
        backend.driver.applied_batches.clear();

        flush(
            &mut backend,
            &[RenderCommand::SetTheme {
                theme: DesktopTheme::Light,
            }],
        );
        assert_eq!(backend.driver.applied_batches.len(), 1);
        assert_eq!(backend.driver.applied_batches[0].len(), 1);
        assert_eq!(backend.driver.applied_batches[0][&btn1].width, 260);
        backend.driver.applied_batches.clear();

        // 4. Resize event recomputes layout and emits only resized containers (not fixed children).
        backend.state.push_event(NativeEvent {
            node: win,
            event_name: String::from("resize"),
            payload: EventPayload::Text(String::from(r#"{"width":1200,"height":900}"#)),
        });
        let _ = backend.step_native_events();
        flush(&mut backend, &[]);
        assert_eq!(backend.driver.applied_batches.len(), 1);
        let resized = &backend.driver.applied_batches[0];
        assert!(resized.contains_key(&win));
        assert!(resized.contains_key(&root_box));
        assert!(!resized.contains_key(&btn1));
        assert!(!resized.contains_key(&btn2));
        assert!(!resized.contains_key(&btn3));
    }

    #[test]
    fn regression_dirty_gate_and_rect_diff_guards() {
        let mut backend = RetainedSceneBackend::new(MockDriver::default());
        let (win, btn) = (nid(10), nid(11));
        flush(
            &mut backend,
            &[
                RenderCommand::CreateWidget {
                    id: win,
                    tag: String::from("ng-window"),
                },
                RenderCommand::CreateWidget {
                    id: btn,
                    tag: String::from("ng-button"),
                },
                RenderCommand::AppendChild {
                    parent: win,
                    child: btn,
                },
            ],
        );
        backend.driver.applied_batches.clear();

        // Regression guard 1: dirty gate prevents recompute_layout on SetText.
        backend.layout_rects.clear();
        flush(
            &mut backend,
            &[RenderCommand::SetText {
                id: btn,
                text: String::from("unchanged layout"),
            }],
        );
        assert!(
            backend.layout_rects.is_empty(),
            "recompute_layout must not run when layout_dirty is false"
        );
        assert_eq!(backend.driver.applied_batches.len(), 0);

        // Regression guard 2: diff_parent_relative_bounds omits unchanged rects and re-emits after invalidation.
        let mut cache = HashMap::new();
        let rect_a = LayoutRect {
            x: 12,
            y: 12,
            width: 120,
            height: 36,
        };
        let next = HashMap::from([(btn, rect_a)]);
        assert_eq!(diff_parent_relative_bounds(&mut cache, &next).len(), 1);
        assert_eq!(diff_parent_relative_bounds(&mut cache, &next).len(), 0);
        cache.remove(&btn);
        assert_eq!(diff_parent_relative_bounds(&mut cache, &next).len(), 1);
    }
}
