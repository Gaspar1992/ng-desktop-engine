import type { NativeConfirmDialogOptions, NativeWindowGeometry } from '@ng-desktop/platform';

export type NativeThemeMode = 'dark' | 'light';

export type {
  NativeDragStartOptions,
  NativeDragStartResult,
  NativeMenuItem,
  NativeMonitorInfo,
  NativePowerStatus,
  NativeShortcutBinding,
  NativeTrayState,
  NativeWakeLockKind,
  NativeWindowGeometry,
} from '@ng-desktop/platform';

export const WINDOW_STATE_FILE = 'window-state.json';

export const DEFAULT_WINDOW_GEOMETRY: NativeWindowGeometry = {
  width: 1020,
  height: 720,
  x: null,
  y: null,
  maximized: false,
};

export type ConfirmDialogOptions = NativeConfirmDialogOptions;

export interface OpenFileDialogOptions {
  title?: string;
  defaultPath?: string;
}

export interface SaveFileDialogOptions {
  title?: string;
  suggestedName?: string;
}

export interface NativeScrollEvent {
  scrollTop: number;
  scrollHeight: number;
  clientHeight: number;
  atTop: boolean;
  atBottom: boolean;
  progress: number;
}

export interface NativeResizeEvent {
  width: number;
  height: number;
  maximized: boolean;
}

export interface NativeCloseRequestEvent {
  preventable: boolean;
}

export interface NativeDisplayEvent {
  scaleFactor: number;
  width: number;
  height: number;
}

export interface ProvideNativeDesktopOptions {
  /** Automatically restore window geometry at startup and save it on `beforeunload`. */
  persistWindowGeometry?: boolean;
}

export interface NativeSecondInstanceEvent {
  readonly args: readonly string[];
  readonly urls: readonly string[];
  readonly files: readonly string[];
  readonly cwd: string;
}

export type NativeNotificationUrgency = 'low' | 'normal' | 'critical';

export interface NativeNotificationAction {
  readonly id: string;
  readonly label: string;
}

export interface NativeRichNotificationOptions {
  readonly id?: string;
  readonly title: string;
  readonly body: string;
  readonly icon?: string;
  readonly urgency?: NativeNotificationUrgency;
  readonly actions?: readonly NativeNotificationAction[];
  readonly replyPlaceholder?: string;
}

export interface NativeNotificationActionEvent {
  readonly notificationId: string;
  readonly actionId: string;
  readonly replyText?: string;
}

export interface NativeNotificationClosedEvent {
  readonly notificationId: string;
  readonly reason: string;
}

export interface NativeGlobalShortcutEvent {
  readonly accelerator: string;
  readonly actionId: string;
}
