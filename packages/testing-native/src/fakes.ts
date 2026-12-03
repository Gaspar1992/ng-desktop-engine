import { signal, type Signal } from '@angular/core';

export interface FakeNotificationRecord {
  readonly id?: string;
  readonly title: string;
  readonly body: string;
  readonly actions?: readonly string[];
}

export interface FakeHttpExpectation {
  readonly method: string;
  readonly url: string;
  readonly status: number;
  readonly body: unknown;
  matched: boolean;
}

export interface FakeHttpRequestRecord {
  readonly method: string;
  readonly url: string;
  readonly body?: unknown;
}

/**
 * In-memory filesystem fake mirroring `@ng-desktop/desktop`'s `NativeFsService` for unit tests.
 */
export class FakeNativeFsService {
  private readonly files = new Map<string, string>();
  readonly writtenFiles: string[] = [];

  seedFile(path: string, content: string): void {
    this.files.set(path, content);
  }

  async readFile(path: string): Promise<string> {
    const content = this.files.get(path);
    if (content === undefined) {
      throw new Error(`FakeNativeFsService: file not found: ${path}`);
    }
    return content;
  }

  async writeFile(path: string, content: string): Promise<void> {
    this.files.set(path, content);
    this.writtenFiles.push(path);
  }

  async exists(path: string): Promise<boolean> {
    return this.files.has(path);
  }

  async removeFile(path: string): Promise<void> {
    this.files.delete(path);
  }

  async listDir(prefix: string): Promise<string[]> {
    return Array.from(this.files.keys()).filter((p) => p.startsWith(prefix));
  }

  reset(): void {
    this.files.clear();
    this.writtenFiles.length = 0;
  }
}

/**
 * In-memory keychain fake mirroring `@ng-desktop/desktop`'s `NativeSecureStorageService`.
 */
export class FakeNativeSecureStorageService {
  private readonly store = new Map<string, string>();

  async getSecret(service: string, account: string): Promise<string | null> {
    return this.store.get(`${service}:${account}`) ?? null;
  }

  async setSecret(service: string, account: string, value: string): Promise<void> {
    this.store.set(`${service}:${account}`, value);
  }

  async deleteSecret(service: string, account: string): Promise<void> {
    this.store.delete(`${service}:${account}`);
  }

  async hasSecret(service: string, account: string): Promise<boolean> {
    return this.store.has(`${service}:${account}`);
  }

  clear(): void {
    this.store.clear();
  }
}

/**
 * In-memory desktop OS fake covering dialogs, notifications, global shortcuts, and deep links.
 */
export class FakeNativeDesktopService {
  private readonly themeSig = signal<'dark' | 'light'>('dark');
  private readonly clipboardSig = signal<string>('');
  private nextOpenFile: string | null = null;
  private nextSaveFile: string | null = null;
  private nextConfirm = true;
  private readonly shortcutHandlers = new Map<string, () => void>();
  private readonly notificationActionHandlers = new Set<
    (ev: { notificationId: string; actionId: string; replyText?: string }) => void
  >();
  private readonly openUrlHandlers = new Set<(url: string) => void>();
  private readonly openFileHandlers = new Set<(path: string) => void>();
  private readonly secondInstanceHandlers = new Set<(args: readonly string[]) => void>();
  readonly sentNotifications: FakeNotificationRecord[] = [];

  get theme(): Signal<'dark' | 'light'> {
    return this.themeSig.asReadonly();
  }

  get clipboardText(): Signal<string> {
    return this.clipboardSig.asReadonly();
  }

  setTheme(theme: 'dark' | 'light'): void {
    this.themeSig.set(theme);
  }

  setClipboard(text: string): void {
    this.clipboardSig.set(text);
  }

  setNextOpenFileResult(path: string | null): void {
    this.nextOpenFile = path;
  }

  setNextSaveFileResult(path: string | null): void {
    this.nextSaveFile = path;
  }

  setNextConfirmResult(confirmed: boolean): void {
    this.nextConfirm = confirmed;
  }

  async openFileDialog(): Promise<string | null> {
    return this.nextOpenFile;
  }

  async saveFileDialog(): Promise<string | null> {
    return this.nextSaveFile;
  }

  async confirmDialog(): Promise<boolean> {
    return this.nextConfirm;
  }

  sendNotification(title: string, body: string): void {
    this.sentNotifications.push({ title, body });
  }

  sendRichNotification(options: FakeNotificationRecord): void {
    this.sentNotifications.push(options);
  }

  onNotificationAction(
    handler: (ev: { notificationId: string; actionId: string; replyText?: string }) => void,
  ): () => void {
    this.notificationActionHandlers.add(handler);
    return () => this.notificationActionHandlers.delete(handler);
  }

  triggerNotificationAction(notificationId: string, actionId: string, replyText?: string): void {
    for (const handler of this.notificationActionHandlers) {
      handler({ notificationId, actionId, replyText });
    }
  }

  registerGlobalShortcut(accelerator: string, handler: () => void): () => void {
    this.shortcutHandlers.set(accelerator, handler);
    return () => this.shortcutHandlers.delete(accelerator);
  }

  unregisterGlobalShortcut(accelerator: string): void {
    this.shortcutHandlers.delete(accelerator);
  }

  triggerGlobalShortcut(accelerator: string): boolean {
    const handler = this.shortcutHandlers.get(accelerator);
    if (!handler) return false;
    handler();
    return true;
  }

  onOpenUrl(handler: (url: string) => void): () => void {
    this.openUrlHandlers.add(handler);
    return () => this.openUrlHandlers.delete(handler);
  }

  triggerOpenUrl(url: string): void {
    for (const handler of this.openUrlHandlers) {
      handler(url);
    }
  }

  onOpenFile(handler: (path: string) => void): () => void {
    this.openFileHandlers.add(handler);
    return () => this.openFileHandlers.delete(handler);
  }

  triggerOpenFile(path: string): void {
    for (const handler of this.openFileHandlers) {
      handler(path);
    }
  }

  onSecondInstance(handler: (args: readonly string[]) => void): () => void {
    this.secondInstanceHandlers.add(handler);
    return () => this.secondInstanceHandlers.delete(handler);
  }

  triggerSecondInstance(args: readonly string[]): void {
    for (const handler of this.secondInstanceHandlers) {
      handler(args);
    }
  }
}

/**
 * Deterministic HTTP mock controller for `@ng-desktop/http` unit tests without network I/O.
 */
export class FakeNativeHttpController {
  private readonly expectations: FakeHttpExpectation[] = [];
  readonly requests: FakeHttpRequestRecord[] = [];

  when(method: string, url: string, body: unknown, status = 200): this {
    this.expectations.push({
      method: method.toUpperCase(),
      url,
      status,
      body,
      matched: false,
    });
    return this;
  }

  async handle(
    method: string,
    url: string,
    body?: unknown,
  ): Promise<{ status: number; body: unknown }> {
    const upper = method.toUpperCase();
    this.requests.push({ method: upper, url, body });
    const match = this.expectations.find(
      (exp) => !exp.matched && exp.method === upper && exp.url === url,
    );
    if (!match) {
      throw new Error(`Unexpected native HTTP request: ${upper} ${url}`);
    }
    match.matched = true;
    return { status: match.status, body: match.body };
  }

  verifyAllMatched(): void {
    const unmatched = this.expectations.filter((e) => !e.matched);
    if (unmatched.length > 0) {
      const summary = unmatched.map((e) => `${e.method} ${e.url}`).join(', ');
      throw new Error(`Unmatched FakeNativeHttpController expectations: ${summary}`);
    }
  }

  reset(): void {
    this.expectations.length = 0;
    this.requests.length = 0;
  }
}
