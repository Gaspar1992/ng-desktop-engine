import {
  DestroyRef,
  EnvironmentProviders,
  inject,
  Injectable,
  makeEnvironmentProviders,
  provideEnvironmentInitializer,
  signal,
  WritableSignal,
} from '@angular/core';
import {
  ensureNgNativeBridge,
  type NativeConfirmDialogOptions,
  type NativeMenuItem,
  type NativeShortcutBinding,
  type NativeTrayState,
  type NativeWindowGeometry,
} from '@ng-desktop/platform';
import { NativeComputeService } from './compute-service';
import { NativeFileSystemService } from './fs-service';
import { NativeNetworkService } from './network-service';
import { NativeSqliteService } from './sqlite-service';

export type NativeThemeMode = 'dark' | 'light';

export type {
  NativeMenuItem,
  NativeShortcutBinding,
  NativeTrayState,
  NativeWindowGeometry,
} from '@ng-desktop/platform';

const WINDOW_STATE_FILE = 'window-state.json';
const DEFAULT_WINDOW_GEOMETRY: NativeWindowGeometry = {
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

function parseBridgePayloadObject(raw: unknown): Record<string, unknown> {
  const tryParse = (candidate: unknown): Record<string, unknown> | null => {
    if (typeof candidate !== 'string') return null;
    const trimmed = candidate.trim();
    if (!trimmed.startsWith('{') || !trimmed.endsWith('}')) return null;
    try {
      const parsed = JSON.parse(trimmed) as unknown;
      return parsed && typeof parsed === 'object' && !Array.isArray(parsed)
        ? (parsed as Record<string, unknown>)
        : null;
    } catch {
      return null;
    }
  };
  const direct = tryParse(raw);
  if (direct) return direct;
  if (raw && typeof raw === 'object' && !Array.isArray(raw)) {
    const obj = raw as Record<string, unknown>;
    const nested = tryParse(obj['value']);
    return nested ? { ...obj, ...nested } : obj;
  }
  return {};
}

const BARE_MODIFIER_KEYS = new Set([
  'control',
  'control_l',
  'control_r',
  'shift',
  'shift_l',
  'shift_r',
  'alt',
  'alt_l',
  'alt_r',
  'super',
  'super_l',
  'super_r',
  'meta',
  'meta_l',
  'meta_r',
]);

function formatKeyEventAccelerator(raw: unknown): string | null {
  const parsed = parseBridgePayloadObject(raw);
  const rawKey = typeof parsed['key'] === 'string' ? parsed['key'].trim() : '';
  if (!rawKey || BARE_MODIFIER_KEYS.has(rawKey.toLowerCase())) {
    return null;
  }
  let mods = '';
  if (Boolean(parsed['ctrlKey'])) mods += '<Control>';
  if (Boolean(parsed['shiftKey'])) mods += '<Shift>';
  if (Boolean(parsed['altKey'])) mods += '<Alt>';
  if (Boolean(parsed['metaKey'])) mods += '<Super>';
  const normalizedKey = rawKey.length === 1 ? rawKey.toLowerCase() : rawKey;
  return `${mods}${normalizedKey}`;
}

/**
 * Injectable Angular service providing reactive access to native Desktop OS capabilities:
 * - System Dark/Light theme (`theme` signal synchronized with `GtkSettings` / `AdwStyleManager`)
 * - Native Clipboard (`GdkClipboard`)
 * - Desktop Notifications (`GNotification`)
 * - Native File Dialogs (`GtkFileDialog` open/save)
 */
@Injectable({ providedIn: 'root' })
export class NativeDesktopService {
  private readonly bridge = ensureNgNativeBridge();
  private readonly actionHandlers = new Map<string, () => void>();
  private readonly windowEventMasks = new Map<string, Set<string>>();
  private readonly themeListeners = new Set<(theme: NativeThemeMode) => void>();
  private readonly clipboardListeners = new Set<(text: string) => void>();
  private readonly displayListeners = new Set<(event: NativeDisplayEvent) => void>();
  private readonly menuActionListeners = new Set<(actionId: string) => void>();
  private readonly trayActionListeners = new Set<(actionId: string) => void>();
  readonly theme: WritableSignal<NativeThemeMode>;
  readonly clipboardText: WritableSignal<string>;
  readonly displayScaleFactor: WritableSignal<number> = signal(1);
  readonly windowGeometry: WritableSignal<NativeWindowGeometry>;
  readonly appMenu: WritableSignal<readonly NativeMenuItem[]>;
  readonly trayState: WritableSignal<NativeTrayState>;
  readonly shortcuts: WritableSignal<readonly NativeShortcutBinding[]>;
  readonly windowFocused: WritableSignal<boolean> = signal(true);

  constructor() {
    this.theme = signal<NativeThemeMode>(this.bridge.getSystemTheme());
    this.clipboardText = signal<string>(this.bridge.getClipboard());
    this.windowGeometry = signal<NativeWindowGeometry>(
      this.bridge.getWindowGeometry?.() ?? { ...DEFAULT_WINDOW_GEOMETRY },
    );
    this.appMenu = signal<readonly NativeMenuItem[]>(this.bridge.getAppMenu?.() ?? []);
    this.trayState = signal<NativeTrayState>(
      this.bridge.getTrayState?.() ?? {
        visible: false,
        icon: '',
        tooltip: '',
        menuItems: [],
      },
    );
    this.shortcuts = signal<readonly NativeShortcutBinding[]>(
      this.bridge.getRegisteredShortcuts?.() ?? [],
    );

    this.bridge.listen?.('win', 'resize', (raw) => {
      const parsed = parseBridgePayloadObject(raw);
      const current = this.windowGeometry();
      this.windowGeometry.set({
        ...current,
        width: Number(parsed['width'] ?? current.width),
        height: Number(parsed['height'] ?? current.height),
        maximized: Boolean(parsed['maximized'] ?? current.maximized),
      });
    });
    this.bridge.listen?.('win', 'focus', () => {
      this.windowFocused.set(true);
    });
    this.bridge.listen?.('win', 'blur', () => {
      this.windowFocused.set(false);
    });
    this.bridge.listen?.('win', 'keydown', (raw) => {
      if (this.shortcuts().length === 0) {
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
      this.theme.set(next);
      for (const handler of Array.from(this.themeListeners)) {
        handler(next);
      }
    });
    this.bridge.listen?.('__host__', 'clipboard-changed', (raw) => {
      const parsed = parseBridgePayloadObject(raw);
      const text = typeof parsed['text'] === 'string' ? parsed['text'] : '';
      this.clipboardText.set(text);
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
    this.bridge.listen?.('win', 'display-changed', (raw) => {
      const parsed = parseBridgePayloadObject(raw);
      const scaleFactor = Number(parsed['scaleFactor'] ?? this.displayScaleFactor()) || 1;
      const current = this.windowGeometry();
      const event: NativeDisplayEvent = {
        scaleFactor,
        width: Number(parsed['width'] ?? current.width),
        height: Number(parsed['height'] ?? current.height),
      };
      this.displayScaleFactor.set(scaleFactor);
      for (const handler of Array.from(this.displayListeners)) {
        handler(event);
      }
    });
  }

  onThemeChange(handler: (theme: NativeThemeMode) => void): () => void {
    this.themeListeners.add(handler);
    return () => {
      this.themeListeners.delete(handler);
    };
  }

  onClipboardChange(handler: (text: string) => void): () => void {
    if (this.clipboardListeners.size === 0) {
      this.bridge.watchClipboard?.(true);
    }
    this.clipboardListeners.add(handler);
    return () => {
      this.clipboardListeners.delete(handler);
      if (this.clipboardListeners.size === 0) {
        this.bridge.watchClipboard?.(false);
      }
    };
  }

  onDisplayChange(handler: (event: NativeDisplayEvent) => void): () => void {
    this.displayListeners.add(handler);
    return () => {
      this.displayListeners.delete(handler);
    };
  }

  onMenuAction(handler: (actionId: string) => void): () => void {
    this.menuActionListeners.add(handler);
    return () => {
      this.menuActionListeners.delete(handler);
    };
  }

  onTrayAction(handler: (actionId: string) => void): () => void {
    this.trayActionListeners.add(handler);
    return () => {
      this.trayActionListeners.delete(handler);
    };
  }

  setTheme(mode: NativeThemeMode): void {
    this.bridge.setSystemTheme(mode);
    this.theme.set(mode);
  }

  toggleTheme(): NativeThemeMode {
    const next: NativeThemeMode = this.theme() === 'dark' ? 'light' : 'dark';
    this.setTheme(next);
    return next;
  }

  getClipboardText(): string {
    return this.bridge.getClipboard();
  }

  setClipboardText(text: string): void {
    this.bridge.setClipboard(text);
    this.clipboardText.set(text);
  }

  notify(title: string, body: string, icon?: string): void {
    this.bridge.sendNotification(title, body, icon);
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
    this.windowGeometry.set(geometry);
    return geometry;
  }

  saveWindowGeometry(patch: Partial<NativeWindowGeometry>): NativeWindowGeometry {
    const next = this.bridge.setWindowGeometry?.(patch) ?? {
      ...this.windowGeometry(),
      ...patch,
    };
    this.windowGeometry.set(next);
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
    this.appMenu.set(updated);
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
    const menuItem = this.appMenu().find((item) => item.id === actionId);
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
      ...this.trayState(),
      ...patch,
    };
    this.trayState.set(next);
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
      ...this.shortcuts().filter((item) => item.accelerator !== accelerator.trim()),
      { accelerator: accelerator.trim(), actionId: actionId.trim() },
    ];
    this.shortcuts.set(next);
    return next;
  }

  unregisterShortcut(accelerator: string): readonly NativeShortcutBinding[] {
    const next =
      this.bridge.unregisterShortcut?.(accelerator) ??
      this.shortcuts().filter((item) => item.accelerator !== accelerator.trim());
    this.shortcuts.set(next);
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
    let disposed = false;
    const dispose = () => {
      if (disposed) {
        return;
      }
      disposed = true;
      this.unregisterShortcut(accelerator);
    };
    let resolvedDestroyRef = destroyRef ?? null;
    if (!resolvedDestroyRef) {
      try {
        resolvedDestroyRef = inject(DestroyRef, { optional: true });
      } catch {
        resolvedDestroyRef = null;
      }
    }
    resolvedDestroyRef?.onDestroy(dispose);
    return dispose;
  }

  triggerShortcut(accelerator: string): boolean {
    const normalized = accelerator.trim().toLowerCase();
    const binding = this.shortcuts().find(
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

  onWindowResize(handler: (event: NativeResizeEvent) => void, windowNodeId = 'win'): () => void {
    return this.bridge.listen(windowNodeId, 'resize', (raw) => {
      const parsed = parseBridgePayloadObject(raw);
      const current = this.windowGeometry();
      const event: NativeResizeEvent = {
        width: Number(parsed['width'] ?? current.width),
        height: Number(parsed['height'] ?? current.height),
        maximized: Boolean(parsed['maximized'] ?? current.maximized),
      };
      this.windowGeometry.set({ ...current, ...event });
      handler(event);
    });
  }

  onWindowFocusChange(handler: (focused: boolean) => void, windowNodeId = 'win'): () => void {
    const unFocus = this.bridge.listen(windowNodeId, 'focus', () => {
      this.windowFocused.set(true);
      handler(true);
    });
    const unBlur = this.bridge.listen(windowNodeId, 'blur', () => {
      this.windowFocused.set(false);
      handler(false);
    });
    return () => {
      unFocus();
      unBlur();
    };
  }

  onScroll(scrollNodeId: string, handler: (event: NativeScrollEvent) => void): () => void {
    return this.bridge.listen(scrollNodeId, 'scroll', (raw) => {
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
  }

  onScrollBottom(scrollNodeId: string, handler: () => void): () => void {
    return this.bridge.listen(scrollNodeId, 'scroll-bottom', () => {
      handler();
    });
  }

  setPreventClose(prevent: boolean, windowNodeId = 'win'): void {
    this.bridge.setAttribute(windowNodeId, 'prevent-close', prevent ? 'true' : 'false');
  }

  closeWindow(windowNodeId = 'win'): void {
    this.bridge.setAttribute(windowNodeId, 'close-window', 'true');
  }

  onWindowCloseRequest(
    handler: (event: NativeCloseRequestEvent) => void,
    options?: { preventClose?: boolean; windowNodeId?: string },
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
    return () => {
      if (options?.preventClose) {
        this.setPreventClose(false, windowNodeId);
      }
      unlisten();
    };
  }
}

export interface ProvideNativeDesktopOptions {
  /** Automatically restore window geometry at startup and save it on `beforeunload`. */
  persistWindowGeometry?: boolean;
}

export function provideNativeDesktop(options?: ProvideNativeDesktopOptions): EnvironmentProviders {
  const providers = [
    NativeDesktopService,
    NativeSqliteService,
    NativeNetworkService,
    NativeComputeService,
    NativeFileSystemService,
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
