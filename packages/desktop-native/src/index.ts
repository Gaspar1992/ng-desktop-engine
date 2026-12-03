export { NativeComputeService, type NativeScoredItem } from './compute-service';
export {
  NativeDesktopService,
  provideNativeDesktop,
  type ConfirmDialogOptions,
  type NativeCloseRequestEvent,
  type NativeDisplayEvent,
  type NativeDragStartOptions,
  type NativeDragStartResult,
  type NativeGlobalShortcutEvent,
  type NativeMenuItem,
  type NativeMonitorInfo,
  type NativeNotificationAction,
  type NativeNotificationActionEvent,
  type NativeNotificationClosedEvent,
  type NativeNotificationUrgency,
  type NativePowerStatus,
  type NativeResizeEvent,
  type NativeRichNotificationOptions,
  type NativeScrollEvent,
  type NativeShortcutBinding,
  type NativeSecondInstanceEvent,
  type NativeThemeMode,
  type NativeTrayState,
  type NativeWakeLockKind,
  type NativeWindowGeometry,
  type OpenFileDialogOptions,
  type SaveFileDialogOptions,
} from './desktop-service';
export { NativeDragSourceDirective } from './drag-source.directive';
export { NativeDropTargetDirective, type NativeFileDropPayload } from './drop-target.directive';
export { NativeDisplayService } from './display-service';
export { NativeFileSystemService, type NativeWatchedFileRef } from './fs-service';
export { NativeNetworkService, type NativeNetworkStatusEvent } from './network-service';
export { NativePowerService } from './power-service';
export { NativeSecureStorageService } from './secure-storage-service';
export { NativeSqliteService, type NativeLiveQueryRef } from './sqlite-service';
