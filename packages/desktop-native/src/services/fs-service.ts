import { DestroyRef, Injectable, Signal, signal, WritableSignal } from '@angular/core';
import { ensureNgNativeBridge, type NativeXdgDirKind } from '@ng-desktop/platform';
import { bindDestroyRefCleanup } from '../core/bridge-events';

/** Reactive file-watch handle backed by OS kernel notifications and an Angular `Signal`. */
export interface NativeWatchedFileRef<T> {
  readonly path: string;
  readonly value: Signal<T>;
  reload(): void;
}

interface WatchedEntry {
  path: string;
  reload: () => void;
}

function parseChangedPathsPayload(raw: unknown): string[] {
  const tryParseArray = (candidate: unknown): string[] | null => {
    if (Array.isArray(candidate)) {
      return candidate.filter(
        (item): item is string => typeof item === 'string' && item.length > 0,
      );
    }
    if (typeof candidate !== 'string') {
      return null;
    }
    const trimmed = candidate.trim();
    if (!trimmed.startsWith('[')) {
      return null;
    }
    try {
      const parsed = JSON.parse(trimmed) as unknown;
      return Array.isArray(parsed)
        ? parsed.filter((item): item is string => typeof item === 'string' && item.length > 0)
        : null;
    } catch {
      return null;
    }
  };
  const direct = tryParseArray(raw);
  if (direct) {
    return direct;
  }
  if (raw && typeof raw === 'object' && !Array.isArray(raw)) {
    const obj = raw as Record<string, unknown>;
    return tryParseArray(obj['value']) ?? [];
  }
  return [];
}

/**
 * Injectable Angular service for XDG Base Directory resolution (`config`, `data`, `cache`),
 * atomic file writes, and reactive file watching backed by OS kernel notifications (`inotify` / `FSEvents` / `ReadDirectoryChangesW`).
 */
@Injectable({ providedIn: 'root' })
export class NativeFileSystemService {
  private readonly bridge = ensureNgNativeBridge();
  private readonly watchedEntries = new Map<string, WatchedEntry>();
  private readonly changeListeners = new Set<(paths: readonly string[]) => void>();

  constructor() {
    this.bridge.listen?.('__host__', 'fs-changed', (raw) => {
      this.applyChangedPaths(parseChangedPathsPayload(raw));
    });
  }

  resolveXdgPath(kind: NativeXdgDirKind, relPath: string): string {
    return this.bridge.fsResolvePath(kind, relPath);
  }

  readText(path: string): string | null {
    return this.bridge.fsReadText(path);
  }

  writeText(path: string, content: string): boolean {
    const ok = this.bridge.fsWriteText(path, content);
    if (ok) {
      this.refreshWatchedFiles();
    }
    return ok;
  }

  readJson<T>(path: string, fallback: T): T {
    const raw = this.readText(path);
    if (raw === null || raw.trim().length === 0) {
      return fallback;
    }
    try {
      return JSON.parse(raw) as T;
    } catch {
      return fallback;
    }
  }

  writeJson(path: string, data: unknown): boolean {
    return this.writeText(path, JSON.stringify(data, null, 2));
  }

  watchFile(path: string, initialContent = ''): NativeWatchedFileRef<string> {
    this.bridge.fsWatchFile(path);
    const sig: WritableSignal<string> = signal(this.readText(path) ?? initialContent);
    const reload = (): void => {
      const latest = this.readText(path);
      if (latest !== null) {
        sig.set(latest);
      }
    };
    this.watchedEntries.set(path, { path, reload });
    return {
      path,
      value: sig.asReadonly(),
      reload,
    };
  }

  watchJson<T>(path: string, fallback: T): NativeWatchedFileRef<T> {
    this.bridge.fsWatchFile(path);
    const sig: WritableSignal<T> = signal(this.readJson(path, fallback));
    const reload = (): void => {
      sig.set(this.readJson(path, fallback));
    };
    this.watchedEntries.set(path, { path, reload });
    return {
      path,
      value: sig.asReadonly(),
      reload,
    };
  }

  /** Subscribes to automatic kernel-pushed or polled file change batches. */
  onFilesChanged(handler: (paths: readonly string[]) => void, destroyRef?: DestroyRef): () => void {
    this.changeListeners.add(handler);
    return bindDestroyRefCleanup(() => {
      this.changeListeners.delete(handler);
    }, destroyRef);
  }

  refreshWatchedFiles(): string[] {
    const changed = this.bridge.fsPollChangedFiles();
    this.applyChangedPaths(changed);
    return changed;
  }

  private applyChangedPaths(paths: readonly string[]): void {
    const unique = Array.from(new Set(paths.map((p) => p.trim()).filter((p) => p.length > 0)));
    if (unique.length === 0) {
      return;
    }
    for (const path of unique) {
      this.watchedEntries.get(path)?.reload();
    }
    for (const listener of Array.from(this.changeListeners)) {
      listener(unique);
    }
  }
}
