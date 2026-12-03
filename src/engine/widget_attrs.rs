use super::widget::WidgetKind;

impl WidgetKind {
    pub fn set_attribute(&mut self, key: &str, value: &str) {
        match self {
            Self::Window { .. } | Self::Dialog { .. } => self.set_toplevel_attribute(key, value),
            Self::HeaderBar {
                title,
                subtitle,
                show_title_buttons,
                ..
            } => match key {
                "title" => *title = value.to_string(),
                "subtitle" => *subtitle = (!value.is_empty()).then(|| value.to_string()),
                "show-title-buttons" => *show_title_buttons = value != "false" && value != "0",
                _ => {}
            },
            Self::Scroll { min_height, .. } if key == "min-height" => {
                if let Ok(parsed) = Self::parse_px(value) {
                    *min_height = parsed;
                }
            }
            Self::Box {
                vertical, spacing, ..
            } => match key {
                "orientation" => *vertical = value != "horizontal",
                "spacing" | "gap" => {
                    if let Ok(parsed) = Self::parse_px(value) {
                        *spacing = parsed;
                    }
                }
                _ => {}
            },
            Self::Grid {
                row_spacing,
                column_spacing,
                ..
            } => match key {
                "spacing" | "gap" => {
                    if let Ok(parsed) = Self::parse_px(value) {
                        *row_spacing = parsed;
                        *column_spacing = parsed;
                    }
                }
                "row-spacing" => {
                    if let Ok(parsed) = Self::parse_px(value) {
                        *row_spacing = parsed;
                    }
                }
                "column-spacing" => {
                    if let Ok(parsed) = Self::parse_px(value) {
                        *column_spacing = parsed;
                    }
                }
                _ => {}
            },
            Self::FlowBox {
                row_spacing,
                column_spacing,
                min_children_per_line,
                max_children_per_line,
                homogeneous,
                ..
            } => match key {
                "spacing" | "gap" => {
                    if let Ok(parsed) = Self::parse_px(value) {
                        *row_spacing = parsed;
                        *column_spacing = parsed;
                    }
                }
                "row-spacing" => {
                    if let Ok(parsed) = Self::parse_px(value) {
                        *row_spacing = parsed;
                    }
                }
                "column-spacing" => {
                    if let Ok(parsed) = Self::parse_px(value) {
                        *column_spacing = parsed;
                    }
                }
                "min-children" | "min-per-row" => {
                    if let Ok(parsed) = value.trim().parse::<u32>() {
                        *min_children_per_line = parsed;
                    }
                }
                "max-children" | "max-per-row" => {
                    if let Ok(parsed) = value.trim().parse::<u32>() {
                        *max_children_per_line = parsed;
                    }
                }
                "homogeneous" => {
                    *homogeneous = value != "false" && value != "0";
                }
                _ => {}
            },
            Self::Separator { vertical } if key == "orientation" => {
                *vertical = value == "vertical";
            }
            _ => self.set_extended_container_attribute(key, value),
        }
    }

    fn set_toplevel_attribute(&mut self, key: &str, value: &str) {
        match self {
            Self::Window { title, .. } if key == "title" => *title = value.to_string(),
            Self::Dialog {
                title,
                modal,
                transient_for,
                ..
            } => match key {
                "title" => *title = value.to_string(),
                "modal" => *modal = value != "false" && value != "0",
                "transient-for" => {
                    let trimmed = value.trim();
                    *transient_for = (!trimmed.is_empty()).then(|| trimmed.to_string());
                }
                _ => {}
            },
            _ => {}
        }
    }

    fn set_extended_container_attribute(&mut self, key: &str, value: &str) {
        match self {
            Self::Paned {
                vertical, position, ..
            } => match key {
                "orientation" => *vertical = value == "vertical",
                "position" => {
                    if let Ok(parsed) = Self::parse_px(value) {
                        *position = parsed;
                    }
                }
                _ => {}
            },
            Self::Stack {
                visible_child,
                transition,
                ..
            } => match key {
                "visible-child" | "active-page" => value.clone_into(visible_child),
                "transition" | "transition-type" => value.clone_into(transition),
                _ => {}
            },
            Self::Expander {
                label, expanded, ..
            } => match key {
                "label" | "title" => value.clone_into(label),
                "expanded" | "open" => *expanded = value == "true" || value == "1",
                _ => {}
            },
            Self::Clamp { max_size, .. } => {
                if matches!(key, "max-size" | "maximum-size")
                    && let Ok(parsed) = Self::parse_px(value)
                {
                    *max_size = parsed;
                }
            }
            Self::ListView {
                selection_mode,
                show_separators,
                ..
            } => match key {
                "selection-mode" => value.clone_into(selection_mode),
                "show-separators" | "separators" => {
                    *show_separators = value == "true" || value == "1";
                }
                _ => {}
            },
            Self::Popover {
                open,
                position,
                autohide,
                has_arrow,
                ..
            } => match key {
                "open" | "visible" => *open = value == "true" || value == "1",
                "position" | "placement" => value.clone_into(position),
                "autohide" => *autohide = value != "false" && value != "0",
                "has-arrow" | "arrow" => *has_arrow = value != "false" && value != "0",
                _ => {}
            },
            Self::Canvas {
                commands,
                fps,
                render_mode,
                gpu_commands,
            } => match key {
                "commands" => value.clone_into(commands),
                "fps" => {
                    if let Ok(parsed) = value.trim().parse::<u32>() {
                        *fps = parsed.clamp(1, 240);
                    }
                }
                "render-mode" => value.clone_into(render_mode),
                "gpu-commands" => value.clone_into(gpu_commands),
                _ => {}
            },
            _ => self.set_interactive_attribute(key, value),
        }
    }

    fn set_interactive_attribute(&mut self, key: &str, value: &str) {
        match self {
            Self::Entry {
                text, placeholder, ..
            } => match key {
                "value" | "text" => value.clone_into(text),
                "placeholder" => value.clone_into(placeholder),
                _ => {}
            },
            Self::Switch { active } => {
                if key == "active" || key == "checked" || key == "value" {
                    *active = value == "true" || value == "1";
                }
            }
            Self::CheckButton { label, active } => match key {
                "label" => value.clone_into(label),
                "active" | "checked" | "value" => *active = value == "true" || value == "1",
                _ => {}
            },
            Self::Slider {
                value: val,
                min,
                max,
            } => match key {
                "value" => {
                    if let Ok(v) = value.trim().parse::<i64>() {
                        let (lo, hi) = if *min <= *max {
                            (*min, *max)
                        } else {
                            (*max, *min)
                        };
                        *val = v.clamp(lo, hi);
                    }
                }
                "min" => {
                    if let Ok(m) = value.trim().parse::<i64>() {
                        *min = m;
                    }
                }
                "max" => {
                    if let Ok(m) = value.trim().parse::<i64>() {
                        *max = m;
                    }
                }
                _ => {}
            },
            Self::DropDown { options, selected } => match key {
                "options" => {
                    *options = value
                        .split(',')
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty())
                        .collect();
                }
                "selected" | "value" => {
                    if let Ok(idx) = value.trim().parse::<usize>() {
                        *selected = idx;
                    }
                }
                _ => {}
            },
            _ => self.set_extended_input_attribute(key, value),
        }
    }

    fn set_extended_input_attribute(&mut self, key: &str, value: &str) {
        match self {
            Self::TextView {
                text,
                editable,
                monospace,
            } => match key {
                "value" | "text" => value.clone_into(text),
                "editable" => *editable = value != "false" && value != "0",
                "monospace" => *monospace = value == "true" || value == "1",
                _ => {}
            },
            Self::PasswordEntry {
                text,
                placeholder,
                show_peek_icon,
            } => match key {
                "value" | "text" => value.clone_into(text),
                "placeholder" => value.clone_into(placeholder),
                "show-peek-icon" | "peek" => *show_peek_icon = value != "false" && value != "0",
                _ => {}
            },
            Self::SearchEntry { text, placeholder } => match key {
                "value" | "text" => value.clone_into(text),
                "placeholder" => value.clone_into(placeholder),
                _ => {}
            },
            Self::SpinButton {
                value: val,
                min,
                max,
                step,
            } => match key {
                "value" => {
                    if let Ok(v) = value.trim().parse::<i64>() {
                        let (lo, hi) = if *min <= *max {
                            (*min, *max)
                        } else {
                            (*max, *min)
                        };
                        *val = v.clamp(lo, hi);
                    }
                }
                "min" => {
                    if let Ok(m) = value.trim().parse::<i64>() {
                        *min = m;
                    }
                }
                "max" => {
                    if let Ok(m) = value.trim().parse::<i64>() {
                        *max = m;
                    }
                }
                "step" => {
                    if let Ok(s) = value.trim().parse::<i64>() {
                        *step = s.max(1);
                    }
                }
                _ => {}
            },
            _ => self.set_display_attribute(key, value),
        }
    }

    fn set_display_attribute(&mut self, key: &str, value: &str) {
        match self {
            Self::Image { src, width, height } => match key {
                "src" => value.clone_into(src),
                "width" => {
                    if let Ok(w) = Self::parse_px(value) {
                        *width = w;
                    }
                }
                "height" => {
                    if let Ok(h) = Self::parse_px(value) {
                        *height = h;
                    }
                }
                _ => {}
            },
            Self::LevelBar {
                value: val,
                min,
                max,
            } => match key {
                "value" => {
                    if let Ok(v) = value.trim().parse::<f64>() {
                        *val = v;
                    }
                }
                "min" => {
                    if let Ok(m) = value.trim().parse::<f64>() {
                        *min = m;
                    }
                }
                "max" => {
                    if let Ok(m) = value.trim().parse::<f64>() {
                        *max = m;
                    }
                }
                _ => {}
            },
            Self::Spinner { active } => {
                if key == "active" || key == "spinning" || key == "visible" {
                    *active = value != "false" && value != "0";
                }
            }
            Self::ProgressBar {
                fraction,
                indeterminate,
            } => match key {
                "value" => {
                    if let Ok(v) = value.trim().parse::<f64>() {
                        *fraction = v.clamp(0.0, 1.0);
                    }
                }
                "indeterminate" => *indeterminate = value != "false" && value != "0",
                _ => {}
            },
            _ => {}
        }
    }

    fn parse_px(raw: &str) -> Result<u32, std::num::ParseIntError> {
        let trimmed = raw.trim().trim_end_matches("px").trim();
        trimmed.parse::<u32>()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slider_and_spin_button_do_not_panic_when_min_temporarily_exceeds_max() {
        let mut slider = WidgetKind::from_tag("ng-slider").unwrap();
        slider.set_attribute("min", "150");
        slider.set_attribute("value", "175");
        assert!(matches!(slider, WidgetKind::Slider { value: 150, .. }));

        let mut spin = WidgetKind::from_tag("ng-spin-button").unwrap();
        spin.set_attribute("min", "200");
        spin.set_attribute("value", "250");
        assert!(matches!(spin, WidgetKind::SpinButton { value: 200, .. }));
    }

    #[test]
    fn parses_layout_toggle_and_popover_attributes_with_fallbacks() {
        let mut bx = WidgetKind::from_tag("ng-box").unwrap();
        bx.set_attribute("orientation", "horizontal");
        bx.set_attribute("spacing", "14px");
        bx.set_attribute("spacing", "not-a-number");
        assert!(matches!(
            bx,
            WidgetKind::Box {
                vertical: false,
                spacing: 14,
                ..
            }
        ));

        let mut spinner = WidgetKind::from_tag("ng-spinner").unwrap();
        spinner.set_attribute("spinning", "true");
        assert!(matches!(spinner, WidgetKind::Spinner { active: true }));
        spinner.set_attribute("visible", "false");
        assert!(matches!(spinner, WidgetKind::Spinner { active: false }));

        let mut popover = WidgetKind::from_tag("ng-popover").unwrap();
        popover.set_attribute("open", "true");
        popover.set_attribute("position", "bottom");
        popover.set_attribute("autohide", "false");
        popover.set_attribute("has-arrow", "false");
        assert!(matches!(
            popover,
            WidgetKind::Popover {
                open: true,
                autohide: false,
                has_arrow: false,
                ..
            }
        ));

        let mut hdr = WidgetKind::from_tag("ng-header-bar").unwrap();
        hdr.set_attribute("title", "AppTitle");
        hdr.set_attribute("subtitle", "AppSub");
        assert_eq!(hdr.primary_text(), Some("AppTitle"));
    }
}
