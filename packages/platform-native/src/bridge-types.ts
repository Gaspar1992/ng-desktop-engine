import type { NativeComputeMatch, NativeXdgDirKind } from './bridge-fs-compute';

export type { NativeComputeMatch, NativeXdgDirKind } from './bridge-fs-compute';

/** Logical transport category reported to Rust `NativeHttpEngine` and telemetry. */
export type NativeHttpCallKind = 'json' | 'graphql' | 'asset' | 'batch' | 'text';

/** OS network reachability classification exposed by `NativeNetworkService`. */
export type NativeConnectivity = 'full' | 'limited' | 'offline';

/** Snapshot of OS connectivity and metered network status. */
export interface NativeNetworkStatus {
  online: boolean;
  metered: boolean;
  connectivity: NativeConnectivity;
}

/** Per-request headers and options passed across `bridge.httpRequest`. */
export interface NativeHttpRequestOptions {
  headers?: Record<string, string>;
  responseType?: string;
  callKind?: NativeHttpCallKind;
  withCredentials?: boolean;
  signal?: AbortSignal;
}

/** Options for chunked HTTP, SSE, or file-backed streaming via `bridge.httpStreamStart`. */
export interface NativeHttpStreamOptions {
  method?: string;
  headers?: Record<string, string>;
  body?: string;
  sse?: boolean;
  destPath?: string;
}

/** Event emitted on `__host__` (`http-stream-event`) during an active HTTP/SSE/file stream. */
export interface NativeHttpStreamEvent {
  streamId: number;
  kind: 'headers' | 'chunk' | 'progress' | 'end' | 'cancelled' | 'error';
  status?: number;
  headers?: Record<string, string>;
  data?: string;
  event?: string;
  id?: string;
  bytesReceived?: number;
  totalBytes?: number | null;
  path?: string;
  error?: string;
}

/** Event emitted on `__host__` (`ws-event`) for a native WebSocket connection. */
export interface NativeWsEvent {
  socketId: number;
  kind: 'open' | 'message' | 'error' | 'close';
  url?: string;
  data?: string;
  code?: number;
  reason?: string;
  error?: string;
}

/** Global configuration shared with Rust `NativeHttpEngine` (HTTP/2, XSRF, caching). */
export interface NativeHttpConfig {
  platform?: string;
  useFetchTransport?: boolean;
  interceptorsEnabled?: boolean;
  xsrfEnabled?: boolean;
  xsrfCookieName?: string;
  xsrfHeaderName?: string;
  xsrfTokenValue?: string;
  jsonpEnabled?: boolean;
  requestsViaParent?: boolean;
  maxParallelConnections?: number;
  cacheEnabled?: boolean;
  timeoutMs?: number;
}

export interface NativeHttpBridgeResponse {
  status: number;
  statusText: string;
  body: string;
  headers?: Record<string, string>;
  transport?: string;
  callKind?: NativeHttpCallKind;
  cached?: boolean;
}

export interface NativeWindowGeometry {
  width: number;
  height: number;
  x?: number | null;
  y?: number | null;
  maximized: boolean;
}

export interface NativeMenuItem {
  id: string;
  label: string;
  accelerator?: string | null;
  enabled?: boolean;
}

export interface NativeTrayState {
  visible: boolean;
  icon: string;
  tooltip: string;
  menuItems?: readonly NativeMenuItem[];
  driver?: string;
  attached?: boolean;
}

export interface NativeDragStartOptions {
  kind?: 'text' | 'files';
  text?: string;
  files?: readonly string[];
  mimeType?: string;
  dragIcon?: string;
}

export interface NativeDragStartResult {
  started: boolean;
  itemCount: number;
  driver: string;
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

export interface NativeShortcutBinding {
  accelerator: string;
  actionId: string;
}

export interface NativeConfirmDialogOptions {
  title?: string;
  message?: string;
  confirmLabel?: string;
  cancelLabel?: string;
  defaultConfirmed?: boolean;
}

export interface NativePowerStatus {
  onBattery: boolean;
  batteryPercent: number | null;
  charging: boolean;
}

export type NativeWakeLockKind = 'display' | 'system';

export interface NativeMonitorInfo {
  id: string;
  name: string;
  x: number;
  y: number;
  width: number;
  height: number;
  workX: number;
  workY: number;
  workWidth: number;
  workHeight: number;
  scaleFactor: number;
  primary: boolean;
}

/**
 * Host FFI bridge contract injected at `globalThis.__NG_NATIVE__` by the Rust `JsEngineBackend`
 * (`JscEngine` or `QuickJsEngine`).
 */
export interface NgNativeBridge {
  registerStyle(
    cls: string,
    bg?: string,
    fg?: string,
    pad?: number,
    space?: number,
    extras?: string,
  ): void;
  declareSignal(name: string, initial?: number): void;
  createElement(id: string, tag: string): string;
  createComment(id: string, text?: string): string;
  setText(id: string, text: string): void;
  setAttribute(id: string, key: string, value: string): void;
  setWindowIcon(id: string, appId: string, icoPath: string): void;
  appendChild(parent: string, child: string): void;
  insertBefore(parent: string, child: string, refChild?: string): void;
  removeChild(parent: string, child: string): void;
  addClass(id: string, className: string): void;
  removeClass(id: string, className: string): void;
  bindText(id: string, signalName: string, template: string): void;
  bindAttr(id: string, attrKey: string, signalName: string, template?: string): void;
  bindVisible(id: string, signalName: string, op?: string, rhs?: number): void;
  onAdd(id: string, eventName: string, signalName: string, delta?: number): void;
  onSet(id: string, eventName: string, signalName: string, value?: number): void;
  listen(id: string, eventName: string, callback: (event?: unknown) => void): () => void;
  destroyNode(id: string): void;
  getSystemTheme(): 'dark' | 'light';
  setSystemTheme(theme: 'dark' | 'light'): void;
  getClipboard(): string;
  setClipboard(text: string): void;
  watchClipboard?(enabled: boolean): boolean;
  secretGet?(key: string): string | null;
  secretSet?(key: string, value: string): boolean;
  secretDelete?(key: string): boolean;
  getPowerStatus?(): NativePowerStatus;
  listMonitors?(): NativeMonitorInfo[];
  acquireWakeLock?(kind?: NativeWakeLockKind, reason?: string): number;
  releaseWakeLock?(lockId: number): boolean;
  getWakeLockCount?(): number;
  sendNotification(title: string, body: string, icon?: string): void;
  openFileDialog(title?: string, defaultPath?: string): string;
  saveFileDialog(title?: string, suggestedName?: string): string;
  confirmDialog?(options?: NativeConfirmDialogOptions): boolean;
  setNextConfirmDialogResponse?(confirmed: boolean): void;
  configureHttp(config: NativeHttpConfig): NativeHttpConfig;
  getHttpConfig(): NativeHttpConfig;
  registerHttpEndpoint(method: string, url: string, status: number, body: string): void;
  httpRequest(
    method: string,
    url: string,
    body?: string,
    options?: NativeHttpRequestOptions,
  ): NativeHttpBridgeResponse;
  httpBatchRequest?(
    requests: Array<{
      method: string;
      url: string;
      body?: string;
      options?: NativeHttpRequestOptions;
    }>,
  ): NativeHttpBridgeResponse[];
  httpRequestAsync?(
    method: string,
    url: string,
    body?: string,
    options?: NativeHttpRequestOptions,
  ): Promise<NativeHttpBridgeResponse>;
  httpBatchRequestAsync?(
    requests: Array<{
      method: string;
      url: string;
      body?: string;
      options?: NativeHttpRequestOptions;
    }>,
  ): Promise<NativeHttpBridgeResponse[]>;
  downloadImageAsync?(
    url: string,
    width?: number,
  ): Promise<{ ok: boolean; cached?: boolean; path: string; error?: string }>;
  httpStreamStart?(
    url: string,
    options?: NativeHttpStreamOptions,
  ): { ok: boolean; streamId: number; error?: string };
  httpStreamCancel?(streamId: number): boolean;
  wsConnect?(
    url: string,
    protocols?: readonly string[],
  ): { ok: boolean; socketId: number; error?: string };
  wsSend?(socketId: number, data: string): boolean;
  wsClose?(socketId: number, code?: number, reason?: string): boolean;
  sqliteExecute(sql: string): boolean;
  sqliteQuery(sql: string): Array<Record<string, string>>;
  getNetworkStatus(): NativeNetworkStatus;
  setNetworkStatus(online: boolean, metered?: boolean): void;
  getSystemLocale(): string;
  getSystemTimezone(): string;
  resolveImageAsset(src: string, width?: number): string;
  logSystemError(message: string): void;
  getSystemErrors(): string[];
  computeFuzzyFilter(items: readonly string[], query: string, limit?: number): NativeComputeMatch[];
  computeHash(input: string): string;
  fsResolvePath(kind: NativeXdgDirKind, relPath: string): string;
  fsReadText(path: string): string | null;
  fsWriteText(path: string, content: string): boolean;
  fsWatchFile(path: string): boolean;
  fsPollChangedFiles(): string[];
  getWindowGeometry?(): NativeWindowGeometry;
  setWindowGeometry?(geometry: Partial<NativeWindowGeometry>): NativeWindowGeometry;
  getAppMenu?(): NativeMenuItem[];
  setAppMenu?(items: readonly NativeMenuItem[]): NativeMenuItem[];
  getTrayState?(): NativeTrayState;
  setTrayState?(state: Partial<NativeTrayState>): NativeTrayState;
  getClipboardImage?(): string | null;
  setClipboardImage?(pngBase64: string): boolean;
  getClipboardFiles?(): string[];
  setClipboardFiles?(files: readonly string[]): boolean;
  startDrag?(options: NativeDragStartOptions): NativeDragStartResult;
  registerShortcut?(accelerator: string, actionId: string): NativeShortcutBinding[];
  unregisterShortcut?(accelerator: string): NativeShortcutBinding[];
  getRegisteredShortcuts?(): NativeShortcutBinding[];
  registerGlobalShortcut?(accelerator: string, actionId: string): NativeShortcutBinding[];
  unregisterGlobalShortcut?(accelerator: string): NativeShortcutBinding[];
  getGlobalShortcuts?(): NativeShortcutBinding[];
  sendRichNotification?(options: NativeRichNotificationOptions): { id: string; driver?: string };
  dismissNotification?(id: string): boolean;
  __dispatchEvent(id: string, eventName: string, eventPayload?: unknown): void;
  __dispatchAndDrain?(id: string, eventName: string, eventPayload?: unknown): string;
  __flushTimers(): void;
  __tickTimers?(nowMs?: number): void;
  __tickAndDrain?(nowMs?: number, completions?: Array<[number, unknown]>): string;
  __resolveHostCallback?(id: number, payload: unknown): void;
  beginBatch?(): void;
  endBatch?(): void;
  __drainQueue(): string;
}
