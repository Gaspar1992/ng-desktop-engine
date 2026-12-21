use super::canvas_commands::parse_canvas_commands;
use super::canvas_gpu::parse_gpu_commands;
use super::canvas_surface::{CanvasRenderMode, CanvasSurfaceRegistry};
use super::class_style_index::{ClassStyleIndex, ClassStyleOrder};
use super::widget_tag::WidgetTag;
use crate::desktop::DesktopTheme;
use crate::engine::{
    EventMask, NativeEvent, NodeId, RenderCommand, StyleId, StyleRule, WindowIconAsset,
    coalesce_frame_events,
};
use std::cell::RefCell;
use std::collections::HashMap;

/// Platform-agnostic native control/view state node shared by WinUI 3 and macOS AppKit backends.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NativeSceneNode {
    pub source_tag: String,
    pub native_class: &'static str,
    pub text: String,
    pub attributes: HashMap<String, String>,
    pub style_classes: Vec<StyleId>,
    pub children: Vec<NodeId>,
    pub event_mask: EventMask,
    pub drop_target: bool,
    pub prevent_close: bool,
    pub modal: bool,
    pub transient_for: Option<String>,
    pub scroll_position: Option<(i32, i32)>,
    pub scroll_anchor: Option<String>,
}

/// Shared retaining state machine for cross-platform native scene trees (WinUI 3, AppKit).
#[derive(Debug, Clone)]
pub struct NativeSceneState {
    nodes: HashMap<NodeId, NativeSceneNode>,
    styles: HashMap<StyleId, StyleRule>,
    class_index: ClassStyleIndex,
    window_icons: HashMap<NodeId, WindowIconAsset>,
    window_sizes: RefCell<HashMap<NodeId, (i32, i32)>>,
    pending_events: RefCell<Vec<NativeEvent>>,
    canvas_surfaces: CanvasSurfaceRegistry,
    active_theme: DesktopTheme,
}

const fn canvas_key(id: NodeId) -> usize {
    (id.index << 32) | (id.generation as usize)
}

impl Default for NativeSceneState {
    fn default() -> Self {
        Self {
            nodes: HashMap::new(),
            styles: HashMap::new(),
            class_index: ClassStyleIndex::new(ClassStyleOrder::MediaThenId),
            window_icons: HashMap::new(),
            window_sizes: RefCell::new(HashMap::new()),
            pending_events: RefCell::new(Vec::new()),
            canvas_surfaces: CanvasSurfaceRegistry::new(),
            active_theme: DesktopTheme::Dark,
        }
    }
}

impl NativeSceneState {
    pub fn new() -> Self {
        Self::default()
    }

    #[must_use]
    pub const fn active_theme(&self) -> DesktopTheme {
        self.active_theme
    }

    #[must_use]
    pub const fn canvas_surfaces(&self) -> &CanvasSurfaceRegistry {
        &self.canvas_surfaces
    }

    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }

    pub fn style_count(&self) -> usize {
        self.styles.len()
    }

    pub fn get_node(&self, id: NodeId) -> Option<&NativeSceneNode> {
        self.nodes.get(&id)
    }

    pub fn get_style(&self, id: StyleId) -> Option<&StyleRule> {
        self.styles.get(&id)
    }

    pub fn iter_styles_for_class<'a>(
        &'a self,
        class_name: &str,
    ) -> impl Iterator<Item = (StyleId, &'a StyleRule)> + 'a {
        self.class_index
            .ids_for_class(class_name)
            .iter()
            .filter_map(|&id| self.styles.get(&id).map(|rule| (id, rule)))
    }

    pub fn styles_for_class(&self, class_name: &str) -> Vec<(StyleId, &StyleRule)> {
        self.iter_styles_for_class(class_name).collect()
    }

    pub fn get_window_icon(&self, window: NodeId) -> Option<&WindowIconAsset> {
        self.window_icons.get(&window)
    }

    #[must_use]
    pub fn toplevel_count(&self) -> usize {
        self.nodes
            .values()
            .filter(|n| {
                n.native_class.contains("Window")
                    || n.native_class.contains("Dialog")
                    || n.native_class == "NSPanel"
            })
            .count()
    }

    pub fn push_event(&self, event: NativeEvent) {
        self.pending_events.borrow_mut().push(event);
    }

    pub fn drain_events(&self) -> Vec<NativeEvent> {
        let events = coalesce_frame_events(std::mem::take(&mut *self.pending_events.borrow_mut()));
        self.record_window_resize_events(&events);
        events
    }

    pub fn record_window_resize_events(&self, events: &[NativeEvent]) {
        for ev in events {
            if ev.event_name == "resize"
                && let crate::engine::EventPayload::Text(payload) = &ev.payload
                && let (Some(w), Some(h)) = (
                    Self::extract_positive_json_i32(payload, "width"),
                    Self::extract_positive_json_i32(payload, "height"),
                )
            {
                self.window_sizes.borrow_mut().insert(ev.node, (w, h));
            }
        }
    }

    #[must_use]
    pub fn window_size_or(&self, id: NodeId, default_w: i32, default_h: i32) -> (i32, i32) {
        if let Some(&dims) = self.window_sizes.borrow().get(&id) {
            return dims;
        }
        let Some(node) = self.nodes.get(&id) else {
            return (default_w, default_h);
        };
        let w = node
            .attributes
            .get("width")
            .and_then(|v| v.trim().trim_end_matches("px").parse::<i32>().ok())
            .filter(|&v| v > 0)
            .unwrap_or(default_w);
        let h = node
            .attributes
            .get("height")
            .and_then(|v| v.trim().trim_end_matches("px").parse::<i32>().ok())
            .filter(|&v| v > 0)
            .unwrap_or(default_h);
        (w, h)
    }

    fn extract_positive_json_i32(json: &str, key: &str) -> Option<i32> {
        let pattern = format!("\"{key}\"");
        let after_key = json.find(&pattern)? + pattern.len();
        let after_colon = json[after_key..].find(':')? + 1;
        let digits: String = json[after_key + after_colon..]
            .trim_start()
            .chars()
            .take_while(char::is_ascii_digit)
            .collect();
        digits.parse::<i32>().ok().filter(|&v| v > 0)
    }

    pub fn parse_scroll_coords(raw: &str) -> Option<(i32, i32)> {
        let mut parts = raw.split(',');
        let x = parts.next()?.trim().parse::<i32>().ok()?;
        let y = parts.next()?.trim().parse::<i32>().ok()?;
        Some((x, y))
    }

    #[must_use]
    pub fn parse_truthy_attr(raw: &str) -> bool {
        let trimmed = raw.trim();
        !trimmed.is_empty() && !trimmed.eq_ignore_ascii_case("false") && trimmed != "0"
    }

    fn apply_scene_attribute(node: &mut NativeSceneNode, key: &str, value: &str) {
        match key {
            "event-mask" => {
                node.event_mask = node.event_mask.union(EventMask::parse_attr(value));
            }
            "drop-target" => {
                let trimmed = value.trim();
                node.drop_target = !trimmed.eq_ignore_ascii_case("false") && trimmed != "0";
            }
            "prevent-close" => {
                node.prevent_close = Self::parse_truthy_attr(value);
            }
            "close-window" => {
                if Self::parse_truthy_attr(value) {
                    node.prevent_close = false;
                }
            }
            "modal" => {
                node.modal = Self::parse_truthy_attr(value);
            }
            "transient-for" => {
                let trimmed = value.trim();
                node.transient_for = (!trimmed.is_empty()).then(|| trimmed.to_string());
            }
            "scroll-to" => {
                node.scroll_position = Self::parse_scroll_coords(value);
            }
            "scroll-anchor" => {
                node.scroll_anchor = Some(value.to_string());
            }
            _ => {}
        }
        node.attributes.insert(key.to_string(), value.to_string());
    }

    fn insert_child_before(&mut self, parent: NodeId, child: NodeId, ref_child: Option<NodeId>) {
        let Some(p) = self.nodes.get_mut(&parent) else {
            return;
        };
        p.children.retain(|c| *c != child);
        if let Some(r) = ref_child
            && let Some(pos) = p.children.iter().position(|c| *c == r)
        {
            p.children.insert(pos, child);
        } else {
            p.children.push(child);
        }
    }

    fn apply_canvas_attribute(&mut self, node: NodeId, key: &str, value: &str) {
        let c_key = canvas_key(node);
        if self.canvas_surfaces.get(c_key).is_none() {
            return;
        }
        if key == "commands"
            && let Ok(cmds) = parse_canvas_commands(value)
        {
            self.canvas_surfaces.set_commands(c_key, cmds);
        } else if key == "gpu-commands"
            && let Ok(gpu_cmds) = parse_gpu_commands(value)
        {
            self.canvas_surfaces.set_gpu_commands(c_key, gpu_cmds);
        } else if key == "render-mode" {
            self.canvas_surfaces
                .set_render_mode(c_key, CanvasRenderMode::parse(value));
        }
    }

    fn register_style(&mut self, style_id: StyleId, rule: &StyleRule) {
        let prev_class = self
            .styles
            .insert(style_id, rule.clone())
            .map(|prev| prev.class_name);
        self.class_index.upsert(
            style_id,
            prev_class.as_deref(),
            &rule.class_name,
            &self.styles,
        );
    }

    pub fn apply_command<F>(&mut self, cmd: &RenderCommand, comment_class: &'static str, map_tag: F)
    where
        F: Fn(&str) -> &'static str,
    {
        match cmd {
            RenderCommand::RegisterStyle { style_id, rule } => {
                self.register_style(*style_id, rule);
            }
            RenderCommand::CreateWidget { id, tag } => {
                if WidgetTag::from_tag(tag) == WidgetTag::Canvas {
                    self.canvas_surfaces.register(canvas_key(*id));
                }
                self.nodes.insert(
                    *id,
                    NativeSceneNode {
                        source_tag: tag.clone(),
                        native_class: map_tag(tag),
                        text: String::new(),
                        attributes: HashMap::new(),
                        style_classes: Vec::new(),
                        children: Vec::new(),
                        event_mask: EventMask::NONE,
                        drop_target: false,
                        prevent_close: false,
                        modal: matches!(tag.as_str(), "ng-dialog" | "gtk-dialog" | "adw-dialog"),
                        transient_for: None,
                        scroll_position: None,
                        scroll_anchor: None,
                    },
                );
            }
            RenderCommand::CreateComment { id, text } => {
                self.nodes.insert(
                    *id,
                    NativeSceneNode {
                        source_tag: String::from("#comment"),
                        native_class: comment_class,
                        text: text.clone(),
                        attributes: HashMap::new(),
                        style_classes: Vec::new(),
                        children: Vec::new(),
                        event_mask: EventMask::NONE,
                        drop_target: false,
                        prevent_close: false,
                        modal: false,
                        transient_for: None,
                        scroll_position: None,
                        scroll_anchor: None,
                    },
                );
            }
            RenderCommand::SetText { id, text } => {
                if let Some(node) = self.nodes.get_mut(id) {
                    text.clone_into(&mut node.text);
                }
            }
            RenderCommand::SetAttribute { node, key, value } => {
                if let Some(n) = self.nodes.get_mut(node) {
                    Self::apply_scene_attribute(n, key, value);
                }
                self.apply_canvas_attribute(*node, key, value);
            }
            RenderCommand::SetWindowIcon { node, icon } => {
                self.window_icons.insert(*node, icon.clone());
            }
            RenderCommand::ApplyStyleClass { node, style_id } => {
                if let Some(n) = self.nodes.get_mut(node)
                    && !n.style_classes.contains(style_id)
                {
                    n.style_classes.push(*style_id);
                }
            }
            RenderCommand::RemoveStyleClass { node, style_id } => {
                if let Some(n) = self.nodes.get_mut(node) {
                    n.style_classes.retain(|id| *id != *style_id);
                }
            }
            RenderCommand::SetTheme { theme } => {
                self.active_theme = *theme;
            }
            RenderCommand::AppendChild { parent, child } => {
                if let Some(p) = self.nodes.get_mut(parent) {
                    p.children.push(*child);
                }
            }
            RenderCommand::InsertBefore {
                parent,
                child,
                ref_child,
            } => self.insert_child_before(*parent, *child, *ref_child),
            RenderCommand::RemoveChild { parent, child } => {
                if let Some(p) = self.nodes.get_mut(parent) {
                    p.children.retain(|c| *c != *child);
                }
            }
            RenderCommand::DestroyWidget { id } => {
                self.nodes.remove(id);
                self.window_icons.remove(id);
                self.window_sizes.borrow_mut().remove(id);
                self.canvas_surfaces.remove(canvas_key(*id));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retains_hierarchy_styles_and_comment_anchor_insertions() {
        let mut state = NativeSceneState::new();
        let win = NodeId {
            index: 0,
            generation: 1,
        };
        let anchor = NodeId {
            index: 1,
            generation: 1,
        };
        let lbl = NodeId {
            index: 2,
            generation: 1,
        };
        let style = StyleId(1);

        state.apply_command(
            &RenderCommand::RegisterStyle {
                style_id: style,
                rule: StyleRule {
                    class_name: String::from("hero"),
                    background: None,
                    foreground: Some(String::from("#ffffff")),
                    padding: 8,
                    spacing: 4,
                    ..StyleRule::default()
                },
            },
            "AnchorComment",
            |_| "NativeWindow",
        );
        state.apply_command(
            &RenderCommand::CreateWidget {
                id: win,
                tag: String::from("ng-window"),
            },
            "AnchorComment",
            |_| "NativeWindow",
        );
        state.apply_command(
            &RenderCommand::CreateComment {
                id: anchor,
                text: String::from("@if"),
            },
            "AnchorComment",
            |_| "NativeWidget",
        );
        state.apply_command(
            &RenderCommand::AppendChild {
                parent: win,
                child: anchor,
            },
            "AnchorComment",
            |_| "NativeWidget",
        );
        state.apply_command(
            &RenderCommand::CreateWidget {
                id: lbl,
                tag: String::from("ng-label"),
            },
            "AnchorComment",
            |_| "NativeLabel",
        );
        state.apply_command(
            &RenderCommand::ApplyStyleClass {
                node: lbl,
                style_id: style,
            },
            "AnchorComment",
            |_| "NativeLabel",
        );
        state.apply_command(
            &RenderCommand::InsertBefore {
                parent: win,
                child: lbl,
                ref_child: Some(anchor),
            },
            "AnchorComment",
            |_| "NativeLabel",
        );

        assert_eq!(state.node_count(), 3);
        assert_eq!(state.style_count(), 1);
        assert_eq!(state.get_node(win).unwrap().children, vec![lbl, anchor]);
        assert_eq!(state.get_node(lbl).unwrap().style_classes, vec![style]);

        state.push_event(NativeEvent {
            node: win,
            event_name: String::from("resize"),
            payload: crate::engine::EventPayload::Text(String::from(
                r#"{"width":1440,"height":900,"maximized":false}"#,
            )),
        });
        let drained = state.drain_events();
        assert_eq!(drained.len(), 1);
        assert_eq!(state.window_size_or(win, 1020, 720), (1440, 900));
    }

    #[test]
    fn updates_active_theme_via_set_theme_command() {
        let mut state = NativeSceneState::new();
        assert_eq!(state.active_theme(), DesktopTheme::Dark);
        state.apply_command(
            &RenderCommand::SetTheme {
                theme: DesktopTheme::Light,
            },
            "AnchorComment",
            |_| "NativeLabel",
        );
        assert_eq!(state.active_theme(), DesktopTheme::Light);
    }

    #[test]
    fn styles_for_class_handles_media_order_duplicates_and_overwrites() {
        let mut state = NativeSceneState::new();
        let register = |state: &mut NativeSceneState, id: u32, rule: StyleRule| {
            state.apply_command(
                &RenderCommand::RegisterStyle {
                    style_id: StyleId(id),
                    rule,
                },
                "AnchorComment",
                |_| "NativeBox",
            );
        };

        register(
            &mut state,
            10,
            StyleRule {
                class_name: String::from("panel"),
                media_theme: Some(String::from("dark")),
                padding: 16,
                ..StyleRule::default()
            },
        );
        register(
            &mut state,
            30,
            StyleRule {
                class_name: String::from("panel"),
                padding: 8,
                ..StyleRule::default()
            },
        );
        register(
            &mut state,
            5,
            StyleRule {
                class_name: String::from("panel"),
                media_min_width: Some(800),
                padding: 20,
                ..StyleRule::default()
            },
        );
        register(
            &mut state,
            20,
            StyleRule {
                class_name: String::from("legacy"),
                padding: 4,
                ..StyleRule::default()
            },
        );

        let ids = |state: &NativeSceneState, cls: &str| -> Vec<StyleId> {
            state
                .styles_for_class(cls)
                .into_iter()
                .map(|(id, _)| id)
                .collect()
        };
        assert_eq!(
            ids(&state, "panel"),
            vec![StyleId(30), StyleId(5), StyleId(10)]
        );
        assert_eq!(ids(&state, "legacy"), vec![StyleId(20)]);

        // Overwrite StyleId(20) from "legacy" -> "panel" (base rule)
        register(
            &mut state,
            20,
            StyleRule {
                class_name: String::from("panel"),
                padding: 10,
                ..StyleRule::default()
            },
        );
        assert_eq!(ids(&state, "legacy"), Vec::<StyleId>::new());
        assert_eq!(
            ids(&state, "panel"),
            vec![StyleId(20), StyleId(30), StyleId(5), StyleId(10)]
        );

        // Overwrite StyleId(20) in-place to add a @media constraint -> re-sorts into media tier
        register(
            &mut state,
            20,
            StyleRule {
                class_name: String::from("panel"),
                media_max_width: Some(600),
                padding: 6,
                ..StyleRule::default()
            },
        );
        assert_eq!(
            ids(&state, "panel"),
            vec![StyleId(30), StyleId(5), StyleId(10), StyleId(20)]
        );
        assert_eq!(
            state
                .iter_styles_for_class("panel")
                .map(|(id, _)| id)
                .collect::<Vec<_>>(),
            vec![StyleId(30), StyleId(5), StyleId(10), StyleId(20)]
        );
    }

    #[test]
    fn target_class_lookup_scales_independently_of_unrelated_rules() {
        let mut small = NativeSceneState::new();
        let mut large = NativeSceneState::new();
        for state in [&mut small, &mut large] {
            for id in 1..=3u32 {
                state.apply_command(
                    &RenderCommand::RegisterStyle {
                        style_id: StyleId(id),
                        rule: StyleRule {
                            class_name: String::from("target"),
                            padding: u16::try_from(id * 4).unwrap_or(0),
                            media_theme: (id == 3).then(|| String::from("dark")),
                            ..StyleRule::default()
                        },
                    },
                    "AnchorComment",
                    |_| "NativeBox",
                );
            }
        }
        for id in 4..=5_003u32 {
            large.apply_command(
                &RenderCommand::RegisterStyle {
                    style_id: StyleId(id),
                    rule: StyleRule {
                        class_name: format!("unrelated-{id}"),
                        padding: 4,
                        ..StyleRule::default()
                    },
                },
                "AnchorComment",
                |_| "NativeBox",
            );
        }

        let measure = |state: &NativeSceneState| {
            let start = std::time::Instant::now();
            let mut acc = 0usize;
            for _ in 0..20_000 {
                for (_, rule) in state.iter_styles_for_class("target") {
                    acc += usize::from(rule.padding);
                }
            }
            std::hint::black_box(acc);
            start.elapsed()
        };

        let small_dur = measure(&small);
        let large_dur = measure(&large);
        assert_eq!(
            small.styles_for_class("target"),
            large.styles_for_class("target")
        );
        // O(1) bucket lookup + O(k) iteration: adding 5,000 unrelated rules must not cause linear slowdown.
        assert!(
            large_dur <= small_dur.mul_f64(5.0) + std::time::Duration::from_millis(5),
            "target lookup degraded with 5,000 unrelated rules: small={small_dur:?}, large={large_dur:?}"
        );
    }
}
