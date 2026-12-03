/// Capability gate checked centrally before dispatching a [`HostAction`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum HostCapability {
    Sqlite,
    FilesystemXdg,
    Clipboard,
    SecureStorage,
    Notifications,
}

/// Typed command enum replacing raw string switching in [`super::HostBridge::handle_service_call`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum HostAction {
    HttpAsync,
    HttpCancel,
    HttpStreamStart,
    HttpStreamCancel,
    HttpSync,
    HttpBatchAsync,
    DownloadImageAsync,
    WsConnect,
    WsSend,
    WsClose,
    ServerResolve,
    SqliteExecute,
    SqliteQuery,
    SqliteOpen,
    FsResolvePath,
    FsReadText,
    FsWriteText,
    FsWatchFile,
    FsPollChangedFiles,
    ComputeFuzzyFilter,
    ComputeHash,
    SystemEnv,
    LogError,
    WindowGetGeometry,
    WindowSetGeometry,
    MenuGetItems,
    MenuSetItems,
    TrayGetState,
    TraySetState,
    ShortcutRegister,
    ShortcutUnregister,
    ShortcutList,
    DialogConfirm,
    DialogConfirmSetNext,
    ClipboardGet,
    ClipboardSet,
    ClipboardWatch,
    ClipboardReadImage,
    ClipboardWriteImage,
    ClipboardReadFiles,
    ClipboardWriteFiles,
    DragStart,
    MenuTriggerAction,
    TrayTriggerAction,
    SecretGet,
    SecretSet,
    SecretDelete,
    PowerGetStatus,
    MonitorsList,
    WakeLockAcquire,
    WakeLockRelease,
    WakeLockStatus,
    GlobalShortcutRegister,
    GlobalShortcutUnregister,
    GlobalShortcutList,
    NotificationSend,
    NotificationDismiss,
    NotificationTriggerAction,
}

impl HostAction {
    pub(super) fn parse(action: &str) -> Option<Self> {
        match action {
            "httpAsync" => Some(Self::HttpAsync),
            "httpCancel" => Some(Self::HttpCancel),
            "httpStreamStart" => Some(Self::HttpStreamStart),
            "httpStreamCancel" => Some(Self::HttpStreamCancel),
            "httpSync" => Some(Self::HttpSync),
            "httpBatchAsync" => Some(Self::HttpBatchAsync),
            "downloadImageAsync" => Some(Self::DownloadImageAsync),
            "wsConnect" => Some(Self::WsConnect),
            "wsSend" => Some(Self::WsSend),
            "wsClose" => Some(Self::WsClose),
            "serverResolve" => Some(Self::ServerResolve),
            "sqliteExecute" => Some(Self::SqliteExecute),
            "sqliteQuery" => Some(Self::SqliteQuery),
            "sqliteOpen" => Some(Self::SqliteOpen),
            "fsResolvePath" => Some(Self::FsResolvePath),
            "fsReadText" => Some(Self::FsReadText),
            "fsWriteText" => Some(Self::FsWriteText),
            "fsWatchFile" => Some(Self::FsWatchFile),
            "fsPollChangedFiles" => Some(Self::FsPollChangedFiles),
            "computeFuzzyFilter" => Some(Self::ComputeFuzzyFilter),
            "computeHash" => Some(Self::ComputeHash),
            "systemEnv" => Some(Self::SystemEnv),
            "logError" => Some(Self::LogError),
            "windowGetGeometry" => Some(Self::WindowGetGeometry),
            "windowSetGeometry" => Some(Self::WindowSetGeometry),
            "menuGetItems" => Some(Self::MenuGetItems),
            "menuSetItems" => Some(Self::MenuSetItems),
            "trayGetState" => Some(Self::TrayGetState),
            "traySetState" => Some(Self::TraySetState),
            "shortcutRegister" => Some(Self::ShortcutRegister),
            "shortcutUnregister" => Some(Self::ShortcutUnregister),
            "shortcutList" => Some(Self::ShortcutList),
            "dialogConfirm" => Some(Self::DialogConfirm),
            "dialogConfirmSetNext" => Some(Self::DialogConfirmSetNext),
            "clipboardGet" => Some(Self::ClipboardGet),
            "clipboardSet" => Some(Self::ClipboardSet),
            "clipboardWatch" => Some(Self::ClipboardWatch),
            "clipboardReadImage" => Some(Self::ClipboardReadImage),
            "clipboardWriteImage" => Some(Self::ClipboardWriteImage),
            "clipboardReadFiles" => Some(Self::ClipboardReadFiles),
            "clipboardWriteFiles" => Some(Self::ClipboardWriteFiles),
            "dragStart" => Some(Self::DragStart),
            "menuTriggerAction" => Some(Self::MenuTriggerAction),
            "trayTriggerAction" => Some(Self::TrayTriggerAction),
            "secretGet" => Some(Self::SecretGet),
            "secretSet" => Some(Self::SecretSet),
            "secretDelete" => Some(Self::SecretDelete),
            "powerGetStatus" => Some(Self::PowerGetStatus),
            "monitorsList" => Some(Self::MonitorsList),
            "wakeLockAcquire" => Some(Self::WakeLockAcquire),
            "wakeLockRelease" => Some(Self::WakeLockRelease),
            "wakeLockStatus" => Some(Self::WakeLockStatus),
            "globalShortcutRegister" => Some(Self::GlobalShortcutRegister),
            "globalShortcutUnregister" => Some(Self::GlobalShortcutUnregister),
            "globalShortcutList" => Some(Self::GlobalShortcutList),
            "notificationSend" => Some(Self::NotificationSend),
            "notificationDismiss" => Some(Self::NotificationDismiss),
            "notificationTriggerAction" => Some(Self::NotificationTriggerAction),
            _ => None,
        }
    }

    pub(super) const fn required_capability(self) -> Option<HostCapability> {
        match self {
            Self::SqliteExecute | Self::SqliteQuery | Self::SqliteOpen => {
                Some(HostCapability::Sqlite)
            }
            Self::FsResolvePath
            | Self::FsReadText
            | Self::FsWriteText
            | Self::FsWatchFile
            | Self::FsPollChangedFiles => Some(HostCapability::FilesystemXdg),
            Self::ClipboardGet
            | Self::ClipboardSet
            | Self::ClipboardWatch
            | Self::ClipboardReadImage
            | Self::ClipboardWriteImage
            | Self::ClipboardReadFiles
            | Self::ClipboardWriteFiles => Some(HostCapability::Clipboard),
            Self::SecretGet | Self::SecretSet | Self::SecretDelete => {
                Some(HostCapability::SecureStorage)
            }
            Self::NotificationSend
            | Self::NotificationDismiss
            | Self::NotificationTriggerAction => Some(HostCapability::Notifications),
            _ => None,
        }
    }

    pub(super) const fn denied_message(cap: HostCapability) -> &'static str {
        match cap {
            HostCapability::Sqlite => "Permission denied: sqlite",
            HostCapability::FilesystemXdg => "Permission denied: filesystem_xdg",
            HostCapability::Clipboard => "Permission denied: clipboard",
            HostCapability::SecureStorage => "Permission denied: secure-storage",
            HostCapability::Notifications => "Permission denied: notifications",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_sensitive_actions_to_required_capabilities() {
        assert_eq!(
            HostAction::parse("secretSet").and_then(HostAction::required_capability),
            Some(HostCapability::SecureStorage)
        );
        assert_eq!(
            HostAction::parse("sqliteExecute").and_then(HostAction::required_capability),
            Some(HostCapability::Sqlite)
        );
        assert_eq!(
            HostAction::parse("fsWriteText").and_then(HostAction::required_capability),
            Some(HostCapability::FilesystemXdg)
        );
        assert_eq!(
            HostAction::parse("clipboardSet").and_then(HostAction::required_capability),
            Some(HostCapability::Clipboard)
        );
        assert_eq!(
            HostAction::parse("powerGetStatus").and_then(HostAction::required_capability),
            None
        );
        assert_eq!(HostAction::parse("unknownAction"), None);
    }
}
