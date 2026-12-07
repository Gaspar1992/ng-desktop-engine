/**
 * Zero-dependency ecosystem adapters for `@ngrx/signals`, `@ngrx/store`, and
 * `@tanstack/angular-query` backed by `@ng-desktop/desktop` native services.
 */

export interface SqliteExecutorLike {
  execute(sql: string): boolean | Promise<boolean>;
  query<R = Record<string, string>>(sql: string): R[] | Promise<R[]>;
}

export interface NativeStateStoreOptions<T> {
  readonly key: string;
  readonly tableName?: string;
  readonly serialize?: (state: T) => string;
  readonly deserialize?: (raw: string) => T;
  readonly migrate?: (parsed: unknown) => T;
}

export interface NativeSqliteStateStore<T> {
  load(): Promise<T | null>;
  save(state: T): Promise<void>;
  clear(): Promise<void>;
}

const VALID_SQL_IDENT = /^[a-zA-Z_][a-zA-Z0-9_]*$/;

function assertValidTableName(tableName: string): string {
  if (!VALID_SQL_IDENT.test(tableName)) {
    throw new Error(`Invalid SQLite state table name: "${tableName}"`);
  }
  return tableName;
}

function sqlStringLiteral(value: string): string {
  return `'${value.replaceAll("'", "''")}'`;
}

/**
 * Creates a persistent SQLite-backed state store for `@ngrx/signals` `signalStore` hooks
 * (`withHooks({ onInit, onDestroy })`) or `effect()` persistence without browser `localStorage`.
 */
export function createNativeSqliteStateStore<T>(
  db: SqliteExecutorLike,
  options: NativeStateStoreOptions<T>,
): NativeSqliteStateStore<T> {
  const table = assertValidTableName(options.tableName ?? 'ng_native_state');
  const keyLit = sqlStringLiteral(options.key);
  let tableReady = false;

  const ensureTable = async (): Promise<void> => {
    if (tableReady) return;
    await db.execute(
      `CREATE TABLE IF NOT EXISTS ${table} (state_key TEXT PRIMARY KEY, payload_json TEXT NOT NULL, updated_at INTEGER NOT NULL)`,
    );
    tableReady = true;
  };

  return {
    async load(): Promise<T | null> {
      await ensureTable();
      const rows = await db.query<{ payload_json?: string }>(
        `SELECT payload_json FROM ${table} WHERE state_key = ${keyLit} LIMIT 1`,
      );
      const raw = rows[0]?.payload_json;
      if (typeof raw !== 'string' || raw.length === 0) {
        return null;
      }
      if (options.deserialize) {
        return options.deserialize(raw);
      }
      const parsed: unknown = JSON.parse(raw);
      return options.migrate ? options.migrate(parsed) : (parsed as T);
    },

    async save(state: T): Promise<void> {
      await ensureTable();
      const json = options.serialize ? options.serialize(state) : JSON.stringify(state);
      const payloadLit = sqlStringLiteral(json);
      const nowMs = Date.now();
      await db.execute(
        `INSERT OR REPLACE INTO ${table} (state_key, payload_json, updated_at) VALUES (${keyLit}, ${payloadLit}, ${nowMs})`,
      );
    },

    async clear(): Promise<void> {
      await ensureTable();
      await db.execute(`DELETE FROM ${table} WHERE state_key = ${keyLit}`);
    },
  };
}

export interface NativeStorageLike {
  getItem(key: string): string | null;
  setItem(key: string, value: string): void;
}

export interface NativeStoreMetaReducerOptions<S> {
  readonly storage: NativeStorageLike;
  readonly key: string;
  readonly select?: (state: S) => unknown;
  readonly merge?: (initial: S, hydrated: unknown) => S;
}

export type StoreActionReducer<S, A extends { type: string }> = (
  state: S | undefined,
  action: A,
) => S;

/**
 * `@ngrx/store`-compatible persistence meta-reducer backed by `NativeStorage` (`NATIVE_STORAGE`)
 * instead of browser `localStorage`.
 */
export function createNativeStoreMetaReducer<S, A extends { type: string } = { type: string }>(
  options: NativeStoreMetaReducerOptions<S>,
): (reducer: StoreActionReducer<S, A>) => StoreActionReducer<S, A> {
  return (reducer) => (state, action) => {
    const nextState = reducer(state, action);

    if (action.type === '@ngrx/store/init' || action.type === '@@INIT') {
      const raw = options.storage.getItem(options.key);
      if (raw !== null) {
        try {
          const parsed: unknown = JSON.parse(raw);
          if (options.merge) {
            return options.merge(nextState, parsed);
          }
          if (
            nextState &&
            typeof nextState === 'object' &&
            parsed &&
            typeof parsed === 'object' &&
            !Array.isArray(parsed)
          ) {
            return { ...nextState, ...(parsed as Partial<S>) };
          }
          return parsed as S;
        } catch {
          return nextState;
        }
      }
      return nextState;
    }

    const slice = options.select ? options.select(nextState) : nextState;
    options.storage.setItem(options.key, JSON.stringify(slice));
    return nextState;
  };
}

export interface TanStackOnlineManagerLike {
  setOnline(online: boolean): void;
}

export interface TanStackFocusManagerLike {
  setFocused(focused?: boolean): void;
}

export interface NativeOnlineSourceLike {
  readonly isOnline: () => boolean;
  onNetworkChange(handler: (status: { readonly online: boolean }) => void): () => void;
}

export interface NativeWindowFocusSourceLike {
  readonly windowFocused?: () => boolean;
  onWindowFocusChange(handler: (focused: boolean) => void): () => void;
}

/**
 * Synchronizes `@tanstack/angular-query`'s `onlineManager` with `NativeNetworkService`.
 */
export function wireNativeOnlineManager(
  network: NativeOnlineSourceLike,
  onlineManager: TanStackOnlineManagerLike,
): () => void {
  onlineManager.setOnline(network.isOnline());
  return network.onNetworkChange((status) => {
    onlineManager.setOnline(status.online);
  });
}

/**
 * Synchronizes `@tanstack/angular-query`'s `focusManager` with `NativeDesktopService`.
 */
export function wireNativeFocusManager(
  desktop: NativeWindowFocusSourceLike,
  focusManager: TanStackFocusManagerLike,
): () => void {
  if (desktop.windowFocused) {
    focusManager.setFocused(desktop.windowFocused());
  }
  return desktop.onWindowFocusChange((focused) => {
    focusManager.setFocused(focused);
  });
}

export interface TanStackQueryNativeOptions {
  readonly network?: NativeOnlineSourceLike;
  readonly desktop?: NativeWindowFocusSourceLike;
  readonly onlineManager?: TanStackOnlineManagerLike;
  readonly focusManager?: TanStackFocusManagerLike;
}

/**
 * Connects both `@tanstack/angular-query` `onlineManager` and `focusManager` to native desktop
 * OS events and returns a single teardown callback.
 */
export function connectTanStackQueryToNative(options: TanStackQueryNativeOptions): () => void {
  const cleanups: Array<() => void> = [];
  if (options.network && options.onlineManager) {
    cleanups.push(wireNativeOnlineManager(options.network, options.onlineManager));
  }
  if (options.desktop && options.focusManager) {
    cleanups.push(wireNativeFocusManager(options.desktop, options.focusManager));
  }
  return () => {
    for (const cleanup of cleanups) {
      cleanup();
    }
  };
}
