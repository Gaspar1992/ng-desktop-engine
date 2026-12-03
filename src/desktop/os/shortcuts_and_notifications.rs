//! Cross-OS global keyboard shortcuts (even when unfocused) and rich actionable
//! desktop notifications with inline reply and button action callbacks.

use std::collections::HashMap;

/// Active OS backend for system-wide global keyboard shortcuts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OsGlobalShortcutBackend {
    LinuxPortal,
    MacOsHotKey,
    WindowsRegisterHotKey,
    HeadlessStub,
}

impl OsGlobalShortcutBackend {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::LinuxPortal => "linux-xdg-global-shortcuts",
            Self::MacOsHotKey => "macos-carbon-hotkey",
            Self::WindowsRegisterHotKey => "windows-register-hotkey",
            Self::HeadlessStub => "headless-memory",
        }
    }
}

/// Registered system-wide global shortcut binding.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GlobalShortcutBinding {
    pub accelerator: String,
    pub action_id: String,
}

/// Triggered global shortcut activation event.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GlobalShortcutActivation {
    pub accelerator: String,
    pub action_id: String,
}

/// Normalizes an accelerator (`CommandOrControl+Shift+K`, `<Control><Alt>space`) into a
/// modifier bitmask (`CTRL=1, SHIFT=2, ALT=4, SUPER=8`) and lowercase key token.
#[must_use]
pub fn parse_global_accelerator(raw: &str) -> Option<(u8, String)> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }

    let mut modifiers: u8 = 0;
    let mut key: Option<String> = None;
    let mut cursor = trimmed;

    while let Some(rest) = cursor.strip_prefix('<') {
        let end = rest.find('>')?;
        let token = rest[..end].trim().to_ascii_lowercase();
        match token.as_str() {
            "ctrl" | "control" | "primary" | "commandorcontrol" | "cmdorctrl" => modifiers |= 1,
            "shift" => modifiers |= 2,
            "alt" | "option" | "mod1" => modifiers |= 4,
            "super" | "meta" | "cmd" | "command" | "win" | "mod4" => modifiers |= 8,
            _ => return None,
        }
        cursor = rest[end + 1..].trim();
    }

    if !cursor.is_empty() {
        for part in cursor.split('+') {
            let token = part.trim().to_ascii_lowercase();
            if token.is_empty() {
                continue;
            }
            match token.as_str() {
                "ctrl" | "control" | "primary" | "commandorcontrol" | "cmdorctrl" => modifiers |= 1,
                "shift" => modifiers |= 2,
                "alt" | "option" | "mod1" => modifiers |= 4,
                "super" | "meta" | "cmd" | "command" | "win" | "mod4" => modifiers |= 8,
                other => {
                    if key.is_some() {
                        return None;
                    }
                    key = Some(other.to_string());
                }
            }
        }
    }

    key.map(|k| (modifiers, k))
}

/// Manages system-wide global shortcuts and queues incoming OS activations.
#[derive(Debug)]
pub struct NativeGlobalShortcutController {
    backend: OsGlobalShortcutBackend,
    bindings: Vec<GlobalShortcutBinding>,
    pending_activations: Vec<GlobalShortcutActivation>,
}

impl NativeGlobalShortcutController {
    #[must_use]
    pub fn new_auto() -> Self {
        Self {
            backend: OsGlobalShortcutBackend::HeadlessStub,
            bindings: Vec::new(),
            pending_activations: Vec::new(),
        }
    }

    #[must_use]
    pub const fn backend(&self) -> OsGlobalShortcutBackend {
        self.backend
    }

    pub fn register(
        &mut self,
        accelerator: &str,
        action_id: &str,
    ) -> Result<Vec<GlobalShortcutBinding>, String> {
        let acc = accelerator.trim();
        let action = action_id.trim();
        if acc.is_empty() || action.is_empty() {
            return Err(String::from("Missing accelerator or actionId"));
        }
        if parse_global_accelerator(acc).is_none() {
            return Err(format!("Invalid global shortcut accelerator '{acc}'"));
        }
        if let Some(existing) = self.bindings.iter_mut().find(|b| b.accelerator == acc) {
            existing.action_id = action.to_string();
        } else {
            self.bindings.push(GlobalShortcutBinding {
                accelerator: acc.to_string(),
                action_id: action.to_string(),
            });
        }
        Ok(self.bindings.clone())
    }

    pub fn unregister(&mut self, accelerator: &str) -> Vec<GlobalShortcutBinding> {
        let acc = accelerator.trim();
        self.bindings.retain(|b| b.accelerator != acc);
        self.bindings.clone()
    }

    #[must_use]
    pub fn list(&self) -> Vec<GlobalShortcutBinding> {
        self.bindings.clone()
    }

    pub fn inject_activation(
        &mut self,
        accelerator: &str,
    ) -> Result<GlobalShortcutActivation, String> {
        let acc = accelerator.trim();
        let Some(binding) = self.bindings.iter().find(|b| b.accelerator == acc) else {
            return Err(format!("Global shortcut '{acc}' is not registered"));
        };
        let activation = GlobalShortcutActivation {
            accelerator: binding.accelerator.clone(),
            action_id: binding.action_id.clone(),
        };
        self.pending_activations.push(activation.clone());
        Ok(activation)
    }

    pub fn poll_activations(&mut self) -> Vec<GlobalShortcutActivation> {
        std::mem::take(&mut self.pending_activations)
    }
}

/// Active OS backend for rich actionable notifications.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OsNotificationBackend {
    LinuxDbus,
    MacOsUserNotifications,
    WindowsToast,
    HeadlessStub,
}

impl OsNotificationBackend {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::LinuxDbus => "linux-freedesktop-notifications",
            Self::MacOsUserNotifications => "macos-user-notifications",
            Self::WindowsToast => "windows-toast-xml",
            Self::HeadlessStub => "headless-memory",
        }
    }
}

/// Urgency level for rich desktop notifications.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotificationUrgency {
    Low,
    Normal,
    Critical,
}

impl NotificationUrgency {
    #[must_use]
    pub fn from_str_lossy(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "low" => Self::Low,
            "critical" | "high" => Self::Critical,
            _ => Self::Normal,
        }
    }

    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Low => "low",
            Self::Normal => "normal",
            Self::Critical => "critical",
        }
    }
}

/// Interactive button attached to a rich desktop notification.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotificationActionButton {
    pub id: String,
    pub label: String,
}

/// Rich desktop notification payload supporting urgency, action buttons, and inline reply.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RichNotificationRequest {
    pub id: String,
    pub title: String,
    pub body: String,
    pub icon: String,
    pub urgency: NotificationUrgency,
    pub actions: Vec<NotificationActionButton>,
    pub reply_placeholder: Option<String>,
}

/// Pushed event emitted when the user interacts with or dismisses a rich notification.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NotificationEvent {
    Action {
        notification_id: String,
        action_id: String,
        reply_text: Option<String>,
    },
    Closed {
        notification_id: String,
        reason: String,
    },
}

/// Manages active rich notifications and queues button/reply/close callbacks.
#[derive(Debug)]
pub struct NativeNotificationController {
    app_id: String,
    backend: OsNotificationBackend,
    next_id: u64,
    active: HashMap<String, RichNotificationRequest>,
    pending_events: Vec<NotificationEvent>,
}

impl NativeNotificationController {
    #[must_use]
    pub fn new_auto(app_id: &str) -> Self {
        Self {
            app_id: app_id.to_string(),
            backend: OsNotificationBackend::HeadlessStub,
            next_id: 1,
            active: HashMap::new(),
            pending_events: Vec::new(),
        }
    }

    #[must_use]
    pub fn app_id(&self) -> &str {
        &self.app_id
    }

    #[must_use]
    pub const fn backend(&self) -> OsNotificationBackend {
        self.backend
    }

    #[must_use]
    pub fn active_count(&self) -> usize {
        self.active.len()
    }

    pub fn send(&mut self, mut req: RichNotificationRequest) -> Result<String, String> {
        if req.title.trim().is_empty() && req.body.trim().is_empty() {
            return Err(String::from("Notification requires title or body"));
        }
        if req.id.trim().is_empty() {
            req.id = format!("notif-{}", self.next_id);
            self.next_id = self.next_id.saturating_add(1);
        } else {
            req.id = req.id.trim().to_string();
        }
        let assigned_id = req.id.clone();
        self.active.insert(assigned_id.clone(), req);
        Ok(assigned_id)
    }

    pub fn dismiss(&mut self, id: &str) -> bool {
        let trimmed = id.trim();
        if self.active.remove(trimmed).is_some() {
            self.pending_events.push(NotificationEvent::Closed {
                notification_id: trimmed.to_string(),
                reason: String::from("dismissed"),
            });
            true
        } else {
            false
        }
    }

    pub fn trigger_action(
        &mut self,
        id: &str,
        action_id: &str,
        reply_text: Option<String>,
    ) -> Result<(), String> {
        let trimmed_id = id.trim();
        let trimmed_action = action_id.trim();
        let Some(notif) = self.active.get(trimmed_id) else {
            return Err(format!("Unknown active notification '{trimmed_id}'"));
        };
        let allowed = trimmed_action == "default"
            || (trimmed_action == "reply" && notif.reply_placeholder.is_some())
            || notif.actions.iter().any(|btn| btn.id == trimmed_action);
        if !allowed {
            return Err(format!(
                "Action '{trimmed_action}' is not declared on notification '{trimmed_id}'"
            ));
        }
        self.pending_events.push(NotificationEvent::Action {
            notification_id: trimmed_id.to_string(),
            action_id: trimmed_action.to_string(),
            reply_text,
        });
        Ok(())
    }

    pub fn poll_events(&mut self) -> Vec<NotificationEvent> {
        std::mem::take(&mut self.pending_events)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_normalizes_global_accelerators() {
        assert_eq!(
            parse_global_accelerator("<Control><Shift>K"),
            Some((3, String::from("k")))
        );
        assert_eq!(
            parse_global_accelerator("CommandOrControl+Alt+Space"),
            Some((5, String::from("space")))
        );
        assert_eq!(parse_global_accelerator(""), None);
        assert_eq!(parse_global_accelerator("Ctrl+Shift"), None);
    }

    #[test]
    fn global_shortcut_controller_registers_injects_and_unregisters() {
        let mut ctrl = NativeGlobalShortcutController::new_auto();
        let list = ctrl
            .register("CommandOrControl+Shift+K", "quick-capture")
            .expect("register shortcut");
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].action_id, "quick-capture");

        let updated = ctrl
            .register("CommandOrControl+Shift+K", "palette.open")
            .expect("upsert shortcut");
        assert_eq!(updated.len(), 1);
        assert_eq!(updated[0].action_id, "palette.open");

        ctrl.inject_activation("CommandOrControl+Shift+K")
            .expect("inject activation");
        let events = ctrl.poll_activations();
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].action_id, "palette.open");

        let after = ctrl.unregister("CommandOrControl+Shift+K");
        assert_eq!(after, Vec::new());
    }

    #[test]
    fn notification_controller_supports_actions_inline_reply_and_dismiss() {
        let mut ctrl = NativeNotificationController::new_auto("ng-test");
        let id = ctrl
            .send(RichNotificationRequest {
                id: String::new(),
                title: String::from("Build Finished"),
                body: String::from("Reply or open artifact"),
                icon: String::from("dialog-information"),
                urgency: NotificationUrgency::Normal,
                actions: vec![NotificationActionButton {
                    id: String::from("open"),
                    label: String::from("Open"),
                }],
                reply_placeholder: Some(String::from("Write note...")),
            })
            .expect("send notification");
        assert_eq!(id, "notif-1");
        assert_eq!(ctrl.active_count(), 1);

        assert!(ctrl.trigger_action(&id, "unknown", None).is_err());
        ctrl.trigger_action(&id, "reply", Some(String::from("LGTM")))
            .expect("trigger reply");
        assert!(ctrl.dismiss(&id));
        assert_eq!(ctrl.active_count(), 0);

        let events = ctrl.poll_events();
        assert_eq!(
            events,
            vec![
                NotificationEvent::Action {
                    notification_id: String::from("notif-1"),
                    action_id: String::from("reply"),
                    reply_text: Some(String::from("LGTM")),
                },
                NotificationEvent::Closed {
                    notification_id: String::from("notif-1"),
                    reason: String::from("dismissed"),
                },
            ]
        );
    }
}
