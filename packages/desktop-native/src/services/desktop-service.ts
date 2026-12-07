import {
  DestroyRef,
  EnvironmentProviders,
  inject,
  Injectable,
  makeEnvironmentProviders,
  provideEnvironmentInitializer,
  type ProviderToken,
  Signal,
  signal,
  WritableSignal,
} from '@angular/core';
import {
  ensureNgNativeBridge,
  type NativeDragStartOptions,
  type NativeDragStartResult,
  type NativeMenuItem,
  type NativeMonitorInfo,
  type NativePowerStatus,
  type NativeShortcutBinding,
  type NativeTrayState,
  type NativeWakeLockKind,
  type NativeWindowGeometry,
} from '@ng-desktop/platform';
import {
  bindDestroyRefCleanup,
  formatKeyEventAccelerator,
  parseBridgePayloadObject,
} from '../core/bridge-events';
import { NativeComputeService } from './compute-service';
import { NativeDisplayService } from './display-service';
import { NativePowerService } from './power-service';
import {
  type ConfirmDialogOptions,
  DEFAULT_WINDOW_GEOMETRY,
  type NativeCloseRequestEvent,
  type NativeDisplayEvent,
  type NativeGlobalShortcutEvent,
  type NativeNotificationActionEvent,
  type NativeNotificationClosedEvent,
  type NativeResizeEvent,
  type NativeRichNotificationOptions,
  type NativeScrollEvent,
  type NativeSecondInstanceEvent,
  type NativeThemeMode,
  type OpenFileDialogOptions,
  type ProvideNativeDesktopOptions,
  type SaveFileDialogOptions,
  WINDOW_STATE_FILE,
} from '../core/desktop-types';

export type {
  ConfirmDialogOptions,
  NativeCloseRequestEvent,
  NativeDisplayEvent,
  NativeGlobalShortcutEvent,
  NativeMenuItem,
  NativeMonitorInfo,
  NativeNotificationAction,
  NativeNotificationActionEvent,
  NativeNotificationClosedEvent,
  NativeNotificationUrgency,
  NativePowerStatus,
  NativeResizeEvent,
  NativeRichNotificationOptions,
  NativeScrollEvent,
  NativeSecondInstanceEvent,
  NativeShortcutBinding,
  NativeThemeMode,
  NativeTrayState,
  NativeWakeLockKind,
  NativeWindowGeometry,
  OpenFileDialogOptions,
  ProvideNativeDesktopOptions,
  SaveFileDialogOptions,
} from '../core/desktop-types';
import { NativeFileSystemService } from './fs-service';
import { NativeNetworkService } from './network-service';
import { NativeSecureStorageService } from './secure-storage-service';
import { NativeSqliteService } from './sqlite-service';

export * from '../core/desktop-types';

/**
 * Injectable Angular service providing reactive access to native Desktop OS capabilities:
 * - System Dark/Light theme (`theme` signal synchronized with `GtkSettings` / `AdwStyleManager`)
 * - Native Clipboard (`GdkClipboard` / `wl-copy` / `xclip` / `pbcopy`)
 * - Desktop Notifications (`GNotification`)
 * - Native File Dialogs (`GtkFileDialog` open/save)
 * - Window geometry, focus, DPI scale, application menu, tray, and keyboard shortcuts
 */
function resolveInjectedOrNew<T>(token: ProviderToken<T>, create: () => T): T {
  try {
    return inject(token);
  } catch {
    return create();
  }
}

@Injectable({ providedIn: 'root' })
export class NativeDesktopService {
  private readonly bridge = ensureNgNativeBridge();
  private readonly powerService = resolveInjectedOrNew(
    NativePowerService,
    () => new NativePowerService(),
  );
  private readonly displayService = resolveInjectedOrNew(
    NativeDisplayService,
    () => new NativeDisplayService(),
  );
  private readonly actionHandlers = new Map<string, () => void>();
  private readonly windowEventMasks = new Map<string, Set<string>>();
  private readonly themeListeners = new Set<(theme: NativeThemeMode) => void>();
  private readonly clipboardListeners = new Set<(text: string) => void>();
  private readonly menuActionListeners = new Set<(actionId: string) => void>();
  private readonly trayActionListeners = new Set<(actionId: string) => void>();
  private readonly openUrlListeners = new Set<(url: string) => void>();
  private readonly openFileListeners = new Set<(path: string) => void>();
  private readonly secondInstanceListeners = new Set<(event: NativeSecondInstanceEvent) => void>();
  private readonly globalShortcutListeners = new Set<(event: NativeGlobalShortcutEvent) => void>();
  private readonly notificationActionListeners = new Set<
    (event: NativeNotificationActionEvent) => void
  >();
  private readonly notificationClosedListeners = new Set<
    (event: NativeNotificationClosedEvent) => void
  >();

  private readonly _theme: WritableSignal<NativeThemeMode>;
  private readonly _clipboardText: WritableSignal<string>;
  private readonly _windowGeometry: WritableSignal<NativeWindowGeometry>;
  private readonly _appMenu: WritableSignal<readonly NativeMenuItem[]>;
  private readonly _trayState: WritableSignal<NativeTrayState>;
  private readonly _shortcuts: WritableSignal<readonly NativeShortcutBinding[]>;
  private readonly _globalShortcuts: WritableSignal<readonly NativeShortcutBinding[]>;
  private readonly _windowFocused: WritableSignal<boolean> = signal(true);
  private readonly _lastOpenedUrl: WritableSignal<string | null> = signal(null);
  private readonly _lastOpenedFile: WritableSignal<string | null> = signal(null);

  readonly theme: Signal<NativeThemeMode>;
  readonly clipboardText: Signal<string>;
  readonly displayScaleFactor: Signal<number>;
  readonly windowGeometry: Signal<NativeWindowGeometry>;
  readonly appMenu: Signal<readonly NativeMenuItem[]>;
  readonly trayState: Signal<NativeTrayState>;
  readonly shortcuts: Signal<readonly NativeShortcutBinding[]>;
  readonly globalShortcuts: Signal<readonly NativeShortcutBinding[]>;
  readonly windowFocused: Signal<boolean>;
  readonly powerStatus: Signal<NativePowerStatus>;
  readonly wakeLockCount: Signal<number>;
  readonly lastOpenedUrl: Signal<string | null>;
  readonly lastOpenedFile: Signal<string | null>;

  constructor() {
    this._theme = signal<NativeThemeMode>(this.bridge.getSystemTheme());
    this._clipboardText = signal<string>(this.bridge.getClipboard());
    this._windowGeometry = signal<NativeWindowGeometry>(
      this.bridge.getWindowGeometry?.() ?? { ...DEFAULT_WINDOW_GEOMETRY },
    );
    this._appMenu = signal<readonly NativeMenuItem[]>(this.bridge.getAppMenu?.() ?? []);
    this._trayState = signal<NativeTrayState>(
      this.bridge.getTrayState?.() ?? {
        visible: false,
        icon: '',
        tooltip: '',
        menuItems: [],
      },
    );
    this._shortcuts = signal<readonly NativeShortcutBinding[]>(
      this.bridge.getRegisteredShortcuts?.() ?? [],
    );
    this._globalShortcuts = signal<readonly NativeShortcutBinding[]>(
      this.bridge.getGlobalShortcuts?.() ?? [],
    );

    this.theme = this._theme.asReadonly();
    this.clipboardText = this._clipboardText.asReadonly();
    this.displayScaleFactor = this.displayService.displayScaleFactor;
    this.windowGeometry = this._windowGeometry.asReadonly();
    this.appMenu = this._appMenu.asReadonly();
    this.trayState = this._trayState.asReadonly();
    this.shortcuts = this._shortcuts.asReadonly();
    this.globalShortcuts = this._globalShortcuts.asReadonly();
    this.windowFocused = this._windowFocused.asReadonly();
    this.powerStatus = this.powerService.powerStatus;
    this.wakeLockCount = this.powerService.wakeLockCount;
    this.lastOpenedUrl = this._lastOpenedUrl.asReadonly();
    this.lastOpenedFile = this._lastOpenedFile.asReadonly();

    this.bindHostAndWindowListeners();
  }

  private bindHostAndWindowListeners(): void {
    this.bridge.listen?.('win', 'resize', (raw) => {
      const parsed = parseBridgePayloadObject(raw);
      const current = this._windowGeometry();
      this._windowGeometry.set({
        ...current,
        width: Number(parsed['width'] ?? current.width),
        height: Number(parsed['height'] ?? current.height),
        maximized: Boolean(parsed['maximized'] ?? current.maximized),
      });
    });
    this.bridge.listen?.('win', 'focus', () => {
      this._windowFocused.set(true);
    });
    this.bridge.listen?.('win', 'blur', () => {
      this._windowFocused.set(false);
    });
    this.bridge.listen?.('win', 'keydown', (raw) => {
      if (this._shortcuts().length === 0) {
        return;
      }
      const accelerator = formatKeyEventAccelerator(raw);
      if (accelerator) {
        this.triggerShortcut(accelerator);
      }
    });
    this.bridge.listen?.('__host__', 'theme-changed', (raw) => {
      const parsed = parseBridgePayloadObject(raw);
      const next: NativeThemeMode = parsed['theme'] === 'light' ? 'light' : 'dark';
      this._theme.set(next);
      for (const handler of Array.from(this.themeListeners)) {
        handler(next);
      }
    });
    this.bridge.listen?.('__host__', 'clipboard-changed', (raw) => {
      const parsed = parseBridgePayloadObject(raw);
      const text = typeof parsed['text'] === 'string' ? parsed['text'] : '';
      this._clipboardText.set(text);
      for (const handler of Array.from(this.clipboardListeners)) {
        handler(text);
      }
    });
    this.bridge.listen?.('__host__', 'menu-action', (raw) => {
      const parsed = parseBridgePayloadObject(raw);
      const actionId = typeof parsed['actionId'] === 'string' ? parsed['actionId'] : '';
      if (!actionId) return;
      this.triggerMenuAction(actionId);
      for (const handler of Array.from(this.menuActionListeners)) {
        handler(actionId);
      }
    });
    this.bridge.listen?.('__host__', 'tray-action', (raw) => {
      const parsed = parseBridgePayloadObject(raw);
      const actionId = typeof parsed['actionId'] === 'string' ? parsed['actionId'] : '';
      if (!actionId) return;
      this.triggerMenuAction(actionId);
      for (const handler of Array.from(this.trayActionListeners)) {
        handler(actionId);
      }
    });
    this.bridge.listen?.('__host__', 'open-url', (raw) => {
      const parsed = parseBridgePayloadObject(raw);
      const url = typeof parsed['url'] === 'string' ? parsed['url'] : '';
      if (!url) return;
      this._lastOpenedUrl.set(url);
      for (const handler of Array.from(this.openUrlListeners)) {
        handler(url);
      }
    });
    this.bridge.listen?.('__host__', 'open-file', (raw) => {
      const parsed = parseBridgePayloadObject(raw);
      const filePath = typeof parsed['path'] === 'string' ? parsed['path'] : '';
      if (!filePath) return;
      this._lastOpenedFile.set(filePath);
      for (const handler of Array.from(this.openFileListeners)) {
        handler(filePath);
      }
    });
    this.bridge.listen?.('__host__', 'second-instance', (raw) => {
      const parsed = parseBridgePayloadObject(raw);
      const toStringList = (val: unknown): string[] =>
        Array.isArray(val) ? val.filter((item): item is string => typeof item === 'string') : [];
      const event: NativeSecondInstanceEvent = {
        args: toStringList(parsed['args']),
        urls: toStringList(parsed['urls']),
        files: toStringList(parsed['files']),
        cwd: typeof parsed['cwd'] === 'string' ? parsed['cwd'] : '',
      };
      for (const handler of Array.from(this.secondInstanceListeners)) {
        handler(event);
      }
    });
    this.bridge.listen?.('__host__', 'global-shortcut', (raw) => {
      const parsed = parseBridgePayloadObject(raw);
      const accelerator = typeof parsed['accelerator'] === 'string' ? parsed['accelerator'] : '';
      const actionId = typeof parsed['actionId'] === 'string' ? parsed['actionId'] : '';
      if (!accelerator || !actionId) return;
      this.triggerMenuAction(actionId);
      const event: NativeGlobalShortcutEvent = { accelerator, actionId };
      for (const handler of Array.from(this.globalShortcutListeners)) {
        handler(event);
      }
    });
    this.bridge.listen?.('__host__', 'notification-action', (raw) => {
      const parsed = parseBridgePayloadObject(raw);
      const notificationId =
        typeof parsed['notificationId'] === 'string' ? parsed['notificationId'] : '';
      const actionId = typeof parsed['actionId'] === 'string' ? parsed['actionId'] : '';
      if (!notificationId || !actionId) return;
      const replyText = typeof parsed['replyText'] === 'string' ? parsed['replyText'] : undefined;
      const event: NativeNotificationActionEvent = {
        notificationId,
        actionId,
        ...(replyText !== undefined ? { replyText } : {}),
      };
      for (const handler of Array.from(this.notificationActionListeners)) {
        handler(event);
      }
    });
    this.bridge.listen?.('__host__', 'notification-closed', (raw) => {
      const parsed = parseBridgePayloadObject(raw);
      const notificationId =
        typeof parsed['notificationId'] === 'string' ? parsed['notificationId'] : '';
      const reason = typeof parsed['reason'] === 'string' ? parsed['reason'] : 'closed';
      if (!notificationId) return;
      const event: NativeNotificationClosedEvent = { notificationId, reason };
      for (const handler of Array.from(this.notificationClosedListeners)) {
        handler(event);
      }
    });
  }

  onPowerChange(handler: (status: NativePowerStatus) => void, destroyRef?: DestroyRef): () => void {
    return this.powerService.onPowerChange(handler, destroyRef);
  }

  onThemeChange(handler: (theme: NativeThemeMode) => void, destroyRef?: DestroyRef): () => void {
    this.themeListeners.add(handler);
    return bindDestroyRefCleanup(() => {
      this.themeListeners.delete(handler);
    }, destroyRef);
  }

  onClipboardChange(handler: (text: string) => void, destroyRef?: DestroyRef): () => void {
    if (this.clipboardListeners.size === 0) {
      this.bridge.watchClipboard?.(true);
    }
    this.clipboardListeners.add(handler);
    return bindDestroyRefCleanup(() => {
      this.clipboardListeners.delete(handler);
      if (this.clipboardListeners.size === 0) {
        this.bridge.watchClipboard?.(false);
      }
    }, destroyRef);
  }

  onDisplayChange(
    handler: (event: NativeDisplayEvent) => void,
    destroyRef?: DestroyRef,
  ): () => void {
    return this.displayService.onDisplayChange(handler, destroyRef);
  }

  onMenuAction(handler: (actionId: string) => void, destroyRef?: DestroyRef): () => void {
    this.menuActionListeners.add(handler);
    return bindDestroyRefCleanup(() => {
      this.menuActionListeners.delete(handler);
    }, destroyRef);
  }

  onTrayAction(handler: (actionId: string) => void, destroyRef?: DestroyRef): () => void {
    this.trayActionListeners.add(handler);
    return bindDestroyRefCleanup(() => {
      this.trayActionListeners.delete(handler);
    }, destroyRef);
  }

  onOpenUrl(handler: (url: string) => void, destroyRef?: DestroyRef): () => void {
    this.openUrlListeners.add(handler);
    return bindDestroyRefCleanup(() => {
      this.openUrlListeners.delete(handler);
    }, destroyRef);
  }

  onOpenFile(handler: (path: string) => void, destroyRef?: DestroyRef): () => void {
    this.openFileListeners.add(handler);
    return bindDestroyRefCleanup(() => {
      this.openFileListeners.delete(handler);
    }, destroyRef);
  }

  onSecondInstance(
    handler: (event: NativeSecondInstanceEvent) => void,
    destroyRef?: DestroyRef,
  ): () => void {
    this.secondInstanceListeners.add(handler);
    return bindDestroyRefCleanup(() => {
      this.secondInstanceListeners.delete(handler);
    }, destroyRef);
  }

  setTheme(mode: NativeThemeMode): void {
    this.bridge.setSystemTheme(mode);
    this._theme.set(mode);
  }

  toggleTheme(): NativeThemeMode {
    const next: NativeThemeMode = this._theme() === 'dark' ? 'light' : 'dark';
    this.setTheme(next);
    return next;
  }

  getClipboardText(): string {
    return this.bridge.getClipboard();
  }

  setClipboardText(text: string): void {
    this.bridge.setClipboard(text);
    this._clipboardText.set(text);
  }

  getClipboardImage(): string | null {
    return this.bridge.getClipboardImage?.() ?? null;
  }

  setClipboardImage(pngBase64: string): boolean {
    return this.bridge.setClipboardImage?.(pngBase64) ?? false;
  }

  getClipboardFiles(): string[] {
    return this.bridge.getClipboardFiles?.() ?? [];
  }

  setClipboardFiles(files: readonly string[]): boolean {
    return this.bridge.setClipboardFiles?.(files) ?? false;
  }

  startDrag(options: NativeDragStartOptions): NativeDragStartResult {
    return (
      this.bridge.startDrag?.(options) ?? {
        started: false,
        itemCount: 0,
        driver: 'headless-memory',
      }
    );
  }

  notify(title: string, body: string, icon?: string): void {
    this.bridge.sendNotification(title, body, icon);
  }

  sendRichNotification(options: NativeRichNotificationOptions): { id: string; driver?: string } {
    if (this.bridge.sendRichNotification) {
      return this.bridge.sendRichNotification(options);
    }
    this.bridge.sendNotification(options.title, options.body, options.icon);
    return { id: options.id?.trim() || 'notif-fallback', driver: 'legacy-fallback' };
  }

  dismissNotification(id: string): boolean {
    return this.bridge.dismissNotification?.(id) ?? false;
  }

  onNotificationAction(
    handler: (event: NativeNotificationActionEvent) => void,
    destroyRef?: DestroyRef,
  ): () => void {
    this.notificationActionListeners.add(handler);
    return bindDestroyRefCleanup(() => {
      this.notificationActionListeners.delete(handler);
    }, destroyRef);
  }

  onNotificationClosed(
    handler: (event: NativeNotificationClosedEvent) => void,
    destroyRef?: DestroyRef,
  ): () => void {
    this.notificationClosedListeners.add(handler);
    return bindDestroyRefCleanup(() => {
      this.notificationClosedListeners.delete(handler);
    }, destroyRef);
  }

  openFileDialog(options?: OpenFileDialogOptions): string {
    return this.bridge.openFileDialog(options?.title, options?.defaultPath);
  }

  saveFileDialog(options?: SaveFileDialogOptions): string {
    return this.bridge.saveFileDialog(options?.title, options?.suggestedName);
  }

  confirmDialog(options?: ConfirmDialogOptions): boolean {
    if (typeof this.bridge.confirmDialog === 'function') {
      return this.bridge.confirmDialog(options);
    }
    return options?.defaultConfirmed !== false;
  }

  setNextConfirmDialogResponse(confirmed: boolean): void {
    this.bridge.setNextConfirmDialogResponse?.(confirmed);
  }

  loadWindowGeometry(): NativeWindowGeometry {
    let geometry = this.bridge.getWindowGeometry?.() ?? { ...DEFAULT_WINDOW_GEOMETRY };
    try {
      const statePath = this.bridge.fsResolvePath('config', WINDOW_STATE_FILE);
      const raw = this.bridge.fsReadText(statePath);
      if (raw) {
        const parsed = JSON.parse(raw) as Partial<NativeWindowGeometry>;
        geometry = this.bridge.setWindowGeometry?.(parsed) ?? { ...geometry, ...parsed };
      }
    } catch {
      // Keep current bridge geometry when XDG storage is unavailable or invalid
    }
    this._windowGeometry.set(geometry);
    return geometry;
  }

  saveWindowGeometry(patch: Partial<NativeWindowGeometry>): NativeWindowGeometry {
    const next = this.bridge.setWindowGeometry?.(patch) ?? {
      ...this._windowGeometry(),
      ...patch,
    };
    this._windowGeometry.set(next);
    try {
      const statePath = this.bridge.fsResolvePath('config', WINDOW_STATE_FILE);
      this.bridge.fsWriteText(statePath, JSON.stringify(next));
    } catch {
      // Best-effort persistence when XDG filesystem access is restricted
    }
    return next;
  }

  setAppMenu(
    items: readonly NativeMenuItem[],
    handlers?: Record<string, () => void>,
    options?: { registerShortcuts?: boolean },
  ): readonly NativeMenuItem[] {
    if (handlers) {
      for (const [id, handler] of Object.entries(handlers)) {
        this.actionHandlers.set(id, handler);
      }
    }
    const updated =
      this.bridge.setAppMenu?.(items) ??
      items.map((item) => ({ ...item, enabled: item.enabled !== false }));
    this._appMenu.set(updated);
    if (options?.registerShortcuts) {
      for (const item of updated) {
        if (item.accelerator?.trim() && item.enabled !== false) {
          this.registerShortcut(item.accelerator, item.id);
        }
      }
    }
    return updated;
  }

  triggerMenuAction(actionId: string): boolean {
    const menuItem = this._appMenu().find((item) => item.id === actionId);
    if (menuItem?.enabled === false) {
      return false;
    }
    const handler = this.actionHandlers.get(actionId);
    if (!handler) {
      return false;
    }
    handler();
    return true;
  }

  setTray(patch: Partial<NativeTrayState>): NativeTrayState {
    const next = this.bridge.setTrayState?.(patch) ?? {
      ...this._trayState(),
      ...patch,
    };
    this._trayState.set(next);
    return next;
  }

  registerShortcut(
    accelerator: string,
    actionId: string,
    handler?: () => void,
  ): readonly NativeShortcutBinding[] {
    if (handler) {
      this.actionHandlers.set(actionId, handler);
    }
    const next = this.bridge.registerShortcut?.(accelerator, actionId) ?? [
      ...this._shortcuts().filter((item) => item.accelerator !== accelerator.trim()),
      { accelerator: accelerator.trim(), actionId: actionId.trim() },
    ];
    this._shortcuts.set(next);
    return next;
  }

  unregisterShortcut(accelerator: string): readonly NativeShortcutBinding[] {
    const next =
      this.bridge.unregisterShortcut?.(accelerator) ??
      this._shortcuts().filter((item) => item.accelerator !== accelerator.trim());
    this._shortcuts.set(next);
    return next;
  }

  /**
   * Registers a shortcut and returns an idempotent disposer, automatically unbinding on `DestroyRef`
   * when provided or when invoked inside an Angular injection context.
   */
  bindShortcut(
    accelerator: string,
    actionId: string,
    handler: () => void,
    destroyRef?: DestroyRef,
  ): () => void {
    this.registerShortcut(accelerator, actionId, handler);
    return bindDestroyRefCleanup(() => {
      this.unregisterShortcut(accelerator);
    }, destroyRef);
  }

  registerGlobalShortcut(
    accelerator: string,
    actionId: string,
    handler?: () => void,
    destroyRef?: DestroyRef,
  ): () => void {
    if (handler) {
      this.actionHandlers.set(actionId, handler);
    }
    const next = this.bridge.registerGlobalShortcut?.(accelerator, actionId) ?? [
      ...this._globalShortcuts().filter((item) => item.accelerator !== accelerator.trim()),
      { accelerator: accelerator.trim(), actionId: actionId.trim() },
    ];
    this._globalShortcuts.set(next);
    return bindDestroyRefCleanup(() => {
      this.unregisterGlobalShortcut(accelerator);
    }, destroyRef);
  }

  unregisterGlobalShortcut(accelerator: string): readonly NativeShortcutBinding[] {
    const next =
      this.bridge.unregisterGlobalShortcut?.(accelerator) ??
      this._globalShortcuts().filter((item) => item.accelerator !== accelerator.trim());
    this._globalShortcuts.set(next);
    return next;
  }

  onGlobalShortcut(
    handler: (event: NativeGlobalShortcutEvent) => void,
    destroyRef?: DestroyRef,
  ): () => void {
    this.globalShortcutListeners.add(handler);
    return bindDestroyRefCleanup(() => {
      this.globalShortcutListeners.delete(handler);
    }, destroyRef);
  }

  triggerShortcut(accelerator: string): boolean {
    const normalized = accelerator.trim().toLowerCase();
    const binding = this._shortcuts().find(
      (item) => item.accelerator.trim().toLowerCase() === normalized,
    );
    if (!binding) {
      return false;
    }
    const handler = this.actionHandlers.get(binding.actionId);
    if (!handler) {
      return false;
    }
    handler();
    return true;
  }

  onWindowResize(
    handler: (event: NativeResizeEvent) => void,
    windowNodeId = 'win',
    destroyRef?: DestroyRef,
  ): () => void {
    const unlisten = this.bridge.listen(windowNodeId, 'resize', (raw) => {
      const parsed = parseBridgePayloadObject(raw);
      const current = this._windowGeometry();
      const event: NativeResizeEvent = {
        width: Number(parsed['width'] ?? current.width),
        height: Number(parsed['height'] ?? current.height),
        maximized: Boolean(parsed['maximized'] ?? current.maximized),
      };
      this._windowGeometry.set({ ...current, ...event });
      handler(event);
    });
    return bindDestroyRefCleanup(unlisten, destroyRef);
  }

  onWindowFocusChange(
    handler: (focused: boolean) => void,
    windowNodeId = 'win',
    destroyRef?: DestroyRef,
  ): () => void {
    const unFocus = this.bridge.listen(windowNodeId, 'focus', () => {
      this._windowFocused.set(true);
      handler(true);
    });
    const unBlur = this.bridge.listen(windowNodeId, 'blur', () => {
      this._windowFocused.set(false);
      handler(false);
    });
    return bindDestroyRefCleanup(() => {
      unFocus();
      unBlur();
    }, destroyRef);
  }

  onScroll(
    scrollNodeId: string,
    handler: (event: NativeScrollEvent) => void,
    destroyRef?: DestroyRef,
  ): () => void {
    const unlisten = this.bridge.listen(scrollNodeId, 'scroll', (raw) => {
      const parsed = parseBridgePayloadObject(raw);
      handler({
        scrollTop: Number(parsed['scrollTop'] ?? 0),
        scrollHeight: Number(parsed['scrollHeight'] ?? 0),
        clientHeight: Number(parsed['clientHeight'] ?? 0),
        atTop: Boolean(parsed['atTop'] ?? false),
        atBottom: Boolean(parsed['atBottom'] ?? false),
        progress: Number(parsed['progress'] ?? 0),
      });
    });
    return bindDestroyRefCleanup(unlisten, destroyRef);
  }

  onScrollBottom(scrollNodeId: string, handler: () => void, destroyRef?: DestroyRef): () => void {
    const unlisten = this.bridge.listen(scrollNodeId, 'scroll-bottom', () => {
      handler();
    });
    return bindDestroyRefCleanup(unlisten, destroyRef);
  }

  setPreventClose(prevent: boolean, windowNodeId = 'win'): void {
    this.bridge.setAttribute(windowNodeId, 'prevent-close', prevent ? 'true' : 'false');
  }

  closeWindow(windowNodeId = 'win'): void {
    this.bridge.setAttribute(windowNodeId, 'close-window', 'true');
  }

  onWindowCloseRequest(
    handler: (event: NativeCloseRequestEvent) => void,
    options?: { preventClose?: boolean; windowNodeId?: string; destroyRef?: DestroyRef },
  ): () => void {
    const windowNodeId = options?.windowNodeId ?? 'win';
    if (options?.preventClose !== undefined) {
      this.setPreventClose(options.preventClose, windowNodeId);
    } else {
      const masks = this.windowEventMasks.get(windowNodeId) ?? new Set<string>();
      masks.add('close-request');
      this.windowEventMasks.set(windowNodeId, masks);
      this.bridge.setAttribute(windowNodeId, 'event-mask', Array.from(masks).join(','));
    }
    const unlisten = this.bridge.listen(windowNodeId, 'close-request', (raw) => {
      const parsed = parseBridgePayloadObject(raw);
      handler({ preventable: Boolean(parsed['preventable']) });
    });
    return bindDestroyRefCleanup(() => {
      if (options?.preventClose) {
        this.setPreventClose(false, windowNodeId);
      }
      unlisten();
    }, options?.destroyRef);
  }

  /** Enumerates connected OS displays, work areas, and DPI scale factors. */
  listMonitors(): NativeMonitorInfo[] {
    return this.displayService.listMonitors();
  }

  /**
   * Acquires an OS display/system wake lock and returns an idempotent release callback.
   * When `destroyRef` is provided, the wake lock is automatically released on destroy.
   */
  acquireWakeLock(
    kind: NativeWakeLockKind = 'display',
    reason = 'Application activity',
    destroyRef?: DestroyRef,
  ): () => void {
    return this.powerService.acquireWakeLock(kind, reason, destroyRef);
  }
}

export function provideNativeDesktop(options?: ProvideNativeDesktopOptions): EnvironmentProviders {
  const providers = [
    NativeDesktopService,
    NativePowerService,
    NativeDisplayService,
    NativeSqliteService,
    NativeNetworkService,
    NativeComputeService,
    NativeFileSystemService,
    NativeSecureStorageService,
  ];
  if (options?.persistWindowGeometry) {
    return makeEnvironmentProviders([
      ...providers,
      provideEnvironmentInitializer(() => {
        const desktop = inject(NativeDesktopService);
        const bridge = ensureNgNativeBridge();
        desktop.loadWindowGeometry();
        bridge.listen('win', 'beforeunload', () => {
          desktop.saveWindowGeometry(desktop.windowGeometry());
        });
      }),
    ]);
  }
  return makeEnvironmentProviders(providers);
}
