import { computed, inject, Injectable, signal } from '@angular/core';
import {
  NativeComputeService,
  NativeDesktopService,
  NativeFileSystemService,
  type NativeMonitorInfo,
  NativeSecureStorageService,
  type NativeWatchedFileRef,
} from '@ng-desktop/desktop';
import {
  type NativeWebSocketConnection,
  NativeWebSocketService,
  type NativeWebSocketState,
  streamHttp,
} from '@ng-desktop/http';
import type { Subscription } from 'rxjs';
import {
  createSeedFiles,
  createSeedLogs,
  type LogEntry,
  type WorkbenchFile,
  type WorkbenchPreferences,
  type WorkbenchTab,
} from './workbench.models';

const KEYCHAIN_TOKEN_KEY = 'telemetry_api_token';

/**
 * Central reactive state container for the NgDesktop Workbench showcase app.
 * Coordinates multi-window visibility, dirty close-guard dialogs, drag-and-drop file
 * ingestion, kernel file watchers, 10k variable-height log filtering, Keychain secrets,
 * live OS power telemetry, HTTP/SSE streaming, and WebSockets.
 */
@Injectable({ providedIn: 'root' })
export class WorkbenchService {
  private readonly fs = inject(NativeFileSystemService);
  private readonly compute = inject(NativeComputeService);
  private readonly desktop = inject(NativeDesktopService);
  private readonly secureStorage = inject(NativeSecureStorageService);
  private readonly ws = inject(NativeWebSocketService);
  private readonly watchedRefs = new Map<string, NativeWatchedFileRef<string>>();
  private streamSub: Subscription | null = null;
  private wsConn: NativeWebSocketConnection | null = null;
  private wsSub: Subscription | null = null;
  private wsEventsSub: Subscription | null = null;
  private releaseWakeLockFn: (() => void) | null = null;
  private nextUntitledIndex = 1;

  readonly powerStatus = this.desktop.powerStatus;
  readonly monitors = signal<NativeMonitorInfo[]>(this.desktop.listMonitors());
  readonly wakeLockActive = computed<boolean>(() => this.desktop.wakeLockCount() > 0);
  readonly streamStatus = signal<'idle' | 'streaming' | 'completed' | 'cancelled' | 'error'>(
    'idle',
  );
  readonly streamChunks = signal<string[]>([]);
  readonly wsState = signal<NativeWebSocketState>('closed');
  readonly wsMessages = signal<string[]>([]);

  readonly files = signal<WorkbenchFile[]>(createSeedFiles());
  readonly activeFileId = signal<string>('readme');
  readonly activeTab = signal<WorkbenchTab>('editor');
  readonly statusMessage = signal<string>('Ready — workspace synced');
  readonly watchedEvents = signal<string[]>(['Initialized workspace with 2 seed documents']);

  readonly allLogs = signal<readonly LogEntry[]>(createSeedLogs(10_000));
  readonly logQuery = signal<string>('');
  readonly selectedLog = signal<LogEntry | null>(null);

  readonly preferences = signal<WorkbenchPreferences>({
    fontSize: 14,
    backdrop: 'mica',
    theme: 'dark',
    wordWrap: true,
    apiToken: '',
    syncProgress: 0.65,
  });

  readonly closeDialogOpen = signal<boolean>(false);
  readonly inspectorOpen = signal<boolean>(false);
  readonly popoverOpen = signal<boolean>(false);

  readonly activeFile = computed<WorkbenchFile>(() => {
    const list = this.files();
    return list.find((f) => f.id === this.activeFileId()) ?? list[0];
  });

  readonly dirty = computed<boolean>(() => {
    return this.files().some((f) => f.content !== f.savedContent);
  });

  readonly contentHash = computed<string>(() => {
    return this.compute.hash(this.activeFile().content);
  });

  readonly filteredLogs = computed<readonly LogEntry[]>(() => {
    const logs = this.allLogs();
    const query = this.logQuery().trim();
    if (!query) {
      return logs;
    }
    return this.compute
      .fuzzyFilter(
        logs,
        (entry) => `${entry.level} ${entry.subsystem} ${entry.message}`,
        query,
        200,
      )
      .map((match) => match.item);
  });

  constructor() {
    this.initWorkspaceFiles();
    this.hydrateTokenFromKeychain();
    this.fs.onFilesChanged((paths) => {
      this.applyExternalFileChanges(paths);
    });
  }

  private hydrateTokenFromKeychain(): void {
    try {
      const saved = this.secureStorage.getSecret(KEYCHAIN_TOKEN_KEY);
      if (saved) {
        this.updatePreference('apiToken', saved);
        this.recordEvent('Hydrated telemetry token from OS Keychain');
      }
    } catch {
      // Skip when secure-storage permission is disabled
    }
  }

  private initWorkspaceFiles(): void {
    const hydrated = this.files().map((file) => {
      let realPath = file.path;
      let content = file.content;
      try {
        realPath = this.fs.resolveXdgPath('data', file.path);
        const existing = this.fs.readText(realPath);
        if (existing !== null) {
          content = existing;
        } else {
          this.fs.writeText(realPath, content);
        }
        const ref = this.fs.watchFile(realPath, content);
        this.watchedRefs.set(realPath, ref);
      } catch {
        // Fallback to in-memory seed when filesystem sandbox restricts XDG access
      }
      return { ...file, path: realPath, content, savedContent: content };
    });
    this.files.set(hydrated);
    this.recordEvent(`Synced ${hydrated.length} workspace file(s) with disk`);
  }

  createNewFile(): WorkbenchFile {
    const index = this.nextUntitledIndex++;
    const name = `untitled-${index}.md`;
    const id = `untitled-${index}`;
    const initialContent = `# ${name}\n\n`;
    let realPath = `workspace/${name}`;
    try {
      realPath = this.fs.resolveXdgPath('data', realPath);
      this.fs.writeText(realPath, initialContent);
      const ref = this.fs.watchFile(realPath, initialContent);
      this.watchedRefs.set(realPath, ref);
    } catch {
      // Keep relative fallback path when XDG storage is unavailable
    }

    const entry: WorkbenchFile = {
      id,
      name,
      path: realPath,
      content: initialContent,
      savedContent: initialContent,
      updatedAt: new Date().toTimeString().slice(0, 8),
      source: 'workspace',
    };
    this.files.update((list) => [...list, entry]);
    this.activeFileId.set(id);
    this.activeTab.set('editor');
    this.statusMessage.set(`Created ${name}`);
    this.recordEvent(`Created ${realPath}`);
    return entry;
  }

  openFileFromDialog(): void {
    const selected = this.desktop.openFileDialog({ title: 'Open File in Workbench' }).trim();
    if (selected) {
      this.handleFileDrop([selected]);
    }
  }

  saveActiveFileAs(): boolean {
    const current = this.activeFile();
    const targetPath = this.desktop
      .saveFileDialog({ title: 'Save File As', suggestedName: current.name })
      .trim();
    if (!targetPath) {
      return false;
    }

    const persisted = this.fs.writeText(targetPath, current.content);
    try {
      const ref = this.fs.watchFile(targetPath, current.content);
      this.watchedRefs.set(targetPath, ref);
    } catch {
      // Watch registration is best-effort
    }

    const name = targetPath.split(/[\\/]/).pop() || current.name;
    this.files.update((list) =>
      list.map((file) =>
        file.id === current.id
          ? {
              ...file,
              name,
              path: targetPath,
              savedContent: file.content,
              updatedAt: new Date().toTimeString().slice(0, 8),
            }
          : file,
      ),
    );
    this.statusMessage.set(persisted ? `Saved as ${name}` : `Updated ${name} in memory`);
    this.recordEvent(`Saved as ${targetPath} (${this.contentHash()})`);
    return true;
  }

  selectFile(id: string): void {
    if (this.files().some((f) => f.id === id)) {
      this.activeFileId.set(id);
      this.activeTab.set('editor');
      this.statusMessage.set(`Opened ${this.activeFile().name}`);
    }
  }

  setTab(tab: WorkbenchTab): void {
    this.activeTab.set(tab);
  }

  updateActiveContent(content: string): void {
    const id = this.activeFile().id;
    this.files.update((list) =>
      list.map((file) =>
        file.id === id
          ? { ...file, content, updatedAt: new Date().toTimeString().slice(0, 8) }
          : file,
      ),
    );
  }

  saveActiveFile(): boolean {
    const current = this.activeFile();
    let persisted = true;
    try {
      const targetPath = current.path.startsWith('/')
        ? current.path
        : this.fs.resolveXdgPath('data', current.path);
      persisted = this.fs.writeText(targetPath, current.content);
    } catch {
      persisted = false;
    }

    this.files.update((list) =>
      list.map((file) => (file.id === current.id ? { ...file, savedContent: file.content } : file)),
    );
    this.statusMessage.set(
      persisted ? `Saved ${current.name}` : `Updated ${current.name} in memory`,
    );
    this.recordEvent(`Saved ${current.name} (${this.contentHash()})`);
    return true;
  }

  discardActiveChanges(): void {
    const current = this.activeFile();
    this.files.update((list) =>
      list.map((file) => (file.id === current.id ? { ...file, content: file.savedContent } : file)),
    );
    this.statusMessage.set(`Reverted ${current.name}`);
    this.recordEvent(`Discarded unsaved edits in ${current.name}`);
  }

  handleFileDrop(paths: readonly string[]): void {
    if (paths.length === 0) {
      return;
    }

    let firstAddedId: string | null = null;
    for (const rawPath of paths) {
      const path = rawPath.trim();
      if (!path) {
        continue;
      }
      const name = path.split(/[\\/]/).pop() || path;
      const id = `drop-${this.compute.hash(path)}`;
      let content = '';
      try {
        content = this.fs.readText(path) ?? `// Dropped file: ${path}\n`;
      } catch {
        content = `// Dropped file: ${path}\n`;
      }

      try {
        const ref = this.fs.watchFile(path, content);
        this.watchedRefs.set(path, ref);
      } catch {
        // Watch registration is best-effort when running without native FS sandbox
      }

      const existing = this.files().find((f) => f.path === path);
      if (existing) {
        this.files.update((list) =>
          list.map((file) =>
            file.id === existing.id
              ? { ...file, content, savedContent: content, source: 'watched' }
              : file,
          ),
        );
        firstAddedId ??= existing.id;
      } else {
        const entry: WorkbenchFile = {
          id,
          name,
          path,
          content,
          savedContent: content,
          updatedAt: new Date().toTimeString().slice(0, 8),
          source: 'dropped',
        };
        this.files.update((list) => [...list, entry]);
        firstAddedId ??= id;
      }
      this.recordEvent(`Dropped & watching ${path}`);
    }

    if (firstAddedId) {
      this.activeFileId.set(firstAddedId);
      this.activeTab.set('editor');
      this.statusMessage.set(`Loaded ${paths.length} dropped file(s)`);
    }
  }

  pollWatchedFiles(): string[] {
    const changed = this.fs.refreshWatchedFiles();
    if (changed.length === 0) {
      this.statusMessage.set('Watcher poll: no external changes');
      return [];
    }
    return changed;
  }

  private applyExternalFileChanges(changed: readonly string[]): void {
    let syncedCount = 0;
    let lastSyncedName = '';

    for (const path of changed) {
      const ref = this.watchedRefs.get(path);
      const latest = ref ? ref.value() : (this.fs.readText(path) ?? null);
      if (latest === null) {
        continue;
      }

      const existing = this.files().find((file) => file.path === path);
      if (existing && latest === existing.content && latest === existing.savedContent) {
        continue;
      }

      if (existing && existing.content !== existing.savedContent) {
        this.files.update((list) =>
          list.map((file) =>
            file.path === path
              ? {
                  ...file,
                  savedContent: latest,
                  source: 'watched',
                }
              : file,
          ),
        );
        this.recordEvent(`External change detected (local unsaved edits kept): ${path}`);
        this.statusMessage.set(`External change on ${existing.name} (local unsaved edits kept)`);
        continue;
      }

      this.files.update((list) =>
        list.map((file) =>
          file.path === path
            ? {
                ...file,
                content: latest,
                savedContent: latest,
                source: 'watched',
                updatedAt: new Date().toTimeString().slice(0, 8),
              }
            : file,
        ),
      );
      syncedCount += 1;
      lastSyncedName = existing?.name ?? path;
      this.recordEvent(`Auto-synced external change: ${path}`);
    }

    if (syncedCount > 0) {
      this.statusMessage.set(
        syncedCount === 1
          ? `Auto-synced ${lastSyncedName} from disk`
          : `Synced ${syncedCount} watched file(s)`,
      );
    }
  }

  requestClose(): void {
    if (this.dirty()) {
      this.closeDialogOpen.set(true);
      this.statusMessage.set('Close blocked — unsaved changes pending');
      return;
    }
    this.desktop.closeWindow('win');
  }

  saveAndClose(): void {
    this.saveActiveFile();
    this.closeDialogOpen.set(false);
    this.desktop.setPreventClose(false, 'win');
    this.desktop.closeWindow('win');
  }

  discardAndClose(): void {
    this.files.update((list) => list.map((file) => ({ ...file, content: file.savedContent })));
    this.closeDialogOpen.set(false);
    this.desktop.setPreventClose(false, 'win');
    this.desktop.closeWindow('win');
  }

  cancelClose(): void {
    this.closeDialogOpen.set(false);
    this.statusMessage.set('Close cancelled');
  }

  toggleInspector(): void {
    this.inspectorOpen.update((open) => !open);
  }

  closeInspector(): void {
    this.inspectorOpen.set(false);
  }

  togglePopover(): void {
    this.popoverOpen.update((open) => !open);
  }

  closePopover(): void {
    this.popoverOpen.set(false);
  }

  formatActiveDocument(): void {
    const current = this.activeFile();
    const trimmed = current.content
      .split('\n')
      .map((line) => line.trimEnd())
      .join('\n')
      .trimEnd()
      .concat('\n');
    this.updateActiveContent(trimmed);
    this.popoverOpen.set(false);
    this.statusMessage.set(`Formatted ${current.name}`);
  }

  selectLog(entry: LogEntry): void {
    this.selectedLog.set(entry);
    this.inspectorOpen.set(true);
    this.statusMessage.set(`Inspecting log #${entry.seq} (${entry.level})`);
  }

  updatePreference<K extends keyof WorkbenchPreferences>(
    key: K,
    value: WorkbenchPreferences[K],
  ): void {
    this.preferences.update((prev) => ({ ...prev, [key]: value }));
  }

  saveApiTokenToKeychain(): boolean {
    const token = this.preferences().apiToken;
    const saved = this.secureStorage.setSecret(KEYCHAIN_TOKEN_KEY, token);
    if (saved) {
      this.statusMessage.set('Saved telemetry token to OS Keychain');
      this.recordEvent('Saved telemetry token to OS Keychain');
    } else {
      this.statusMessage.set('Failed to save telemetry token to OS Keychain');
    }
    return saved;
  }

  clearApiTokenFromKeychain(): boolean {
    const deleted = this.secureStorage.deleteSecret(KEYCHAIN_TOKEN_KEY);
    this.updatePreference('apiToken', '');
    this.statusMessage.set('Cleared telemetry token from OS Keychain');
    this.recordEvent('Cleared telemetry token from OS Keychain');
    return deleted;
  }

  startLogStream(url: string, sse = false): void {
    this.cancelLogStream();
    this.streamChunks.set([]);
    this.streamStatus.set('streaming');
    this.streamSub = streamHttp(url, { sse }).subscribe({
      next: (ev) => {
        if (ev.kind === 'chunk' && typeof ev.data === 'string') {
          this.streamChunks.update((chunks) => [...chunks, ev.data!]);
        } else if (ev.kind === 'cancelled') {
          this.streamStatus.set('cancelled');
        }
      },
      error: (err) => {
        this.streamStatus.set('error');
        this.recordEvent(`Stream error: ${String(err)}`);
      },
      complete: () => {
        if (this.streamStatus() === 'streaming') {
          this.streamStatus.set('completed');
        }
      },
    });
  }

  cancelLogStream(): void {
    if (this.streamSub) {
      this.streamSub.unsubscribe();
      this.streamSub = null;
      if (this.streamStatus() === 'streaming') {
        this.streamStatus.set('cancelled');
      }
    }
  }

  connectTelemetrySocket(url: string): void {
    this.disconnectTelemetrySocket();
    const conn = this.ws.connect(url);
    this.wsConn = conn;
    this.wsState.set(conn.state());
    this.wsEventsSub = conn.events$.subscribe((ev) => {
      if (ev.kind === 'open') {
        this.wsState.set('open');
      } else if (ev.kind === 'close') {
        this.wsState.set('closed');
      }
    });
    this.wsSub = conn.messages$.subscribe((msg) => {
      this.wsMessages.update((list) => [...list, msg]);
    });
  }

  sendTelemetryMessage(data: string): boolean {
    return this.wsConn?.send(data) ?? false;
  }

  disconnectTelemetrySocket(): void {
    this.wsSub?.unsubscribe();
    this.wsSub = null;
    this.wsEventsSub?.unsubscribe();
    this.wsEventsSub = null;
    if (this.wsConn) {
      this.wsConn.close(1000, 'workbench-disconnect');
      this.wsConn = null;
    }
    this.wsState.set('closed');
  }

  toggleWakeLock(): boolean {
    if (this.releaseWakeLockFn) {
      this.releaseWakeLockFn();
      this.releaseWakeLockFn = null;
      this.statusMessage.set('Released display wake lock');
      this.recordEvent('Released display wake lock');
      return false;
    }
    this.releaseWakeLockFn = this.desktop.acquireWakeLock('display', 'Workbench active session');
    this.statusMessage.set('Acquired display wake lock');
    this.recordEvent('Acquired display wake lock');
    return true;
  }

  private recordEvent(message: string): void {
    const stamp = new Date().toTimeString().slice(0, 8);
    this.watchedEvents.update((events) => [`[${stamp}] ${message}`, ...events].slice(0, 30));
  }
}
