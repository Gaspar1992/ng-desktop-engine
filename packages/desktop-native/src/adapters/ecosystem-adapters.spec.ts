import {
  connectTanStackQueryToNative,
  createNativeSqliteStateStore,
  createNativeStoreMetaReducer,
  wireNativeFocusManager,
  wireNativeOnlineManager,
  type NativeOnlineSourceLike,
  type NativeStorageLike,
  type NativeWindowFocusSourceLike,
  type SqliteExecutorLike,
} from './ecosystem-adapters';

describe('Phase 23 ecosystem adapters (NgRx & TanStack Query)', () => {
  it('persists, loads, migrates, and clears state via createNativeSqliteStateStore', async () => {
    const table = new Map<string, string>();
    const executed: string[] = [];
    const db: SqliteExecutorLike = {
      execute(sql) {
        executed.push(sql);
        const upsert = /VALUES \('([^']+)', '([\s\S]+)', \d+\)$/.exec(sql);
        if (upsert) {
          table.set(upsert[1]!, upsert[2]!.replaceAll("''", "'"));
        }
        const del = /DELETE FROM \w+ WHERE state_key = '([^']+)'$/.exec(sql);
        if (del) {
          table.delete(del[1]!);
        }
        return true;
      },
      query<R>(sql: string): R[] {
        const match = /WHERE state_key = '([^']+)'/.exec(sql);
        const key = match?.[1];
        const raw = key ? table.get(key) : undefined;
        return raw ? ([{ payload_json: raw }] as unknown as R[]) : [];
      },
    };

    const store = createNativeSqliteStateStore<{ count: number; label: string }>(db, {
      key: 'prefs',
      tableName: 'app_state',
      migrate: (raw) => {
        const obj = raw as { count?: number; label?: string };
        return { count: obj.count ?? 0, label: obj.label ?? 'migrated' };
      },
    });

    expect(await store.load()).toBeNull();
    await store.save({ count: 7, label: "it's ok" });
    expect(await store.load()).toEqual({ count: 7, label: "it's ok" });

    table.set('prefs', '{"count":42}');
    expect(await store.load()).toEqual({ count: 42, label: 'migrated' });

    await store.clear();
    expect(await store.load()).toBeNull();
    expect(executed[0]).toContain('CREATE TABLE IF NOT EXISTS app_state');

    expect(() =>
      createNativeSqliteStateStore(db, { key: 'x', tableName: 'bad; DROP TABLE' }),
    ).toThrow();
  });

  it('hydrates and persists @ngrx/store slices via createNativeStoreMetaReducer', () => {
    const backing = new Map<string, string>([['app', JSON.stringify({ theme: 'light' })]]);
    const storage: NativeStorageLike = {
      getItem: (k) => backing.get(k) ?? null,
      setItem: (k, v) => {
        backing.set(k, v);
      },
    };

    interface AppState {
      theme: string;
      count: number;
    }

    const baseReducer = (
      state: AppState = { theme: 'dark', count: 0 },
      action: { type: string },
    ): AppState => {
      if (action.type === '[Counter] Increment') {
        return { ...state, count: state.count + 1 };
      }
      return state;
    };

    const meta = createNativeStoreMetaReducer<AppState>({
      storage,
      key: 'app',
      select: (s) => ({ theme: s.theme, count: s.count }),
    })(baseReducer);

    const hydrated = meta(undefined, { type: '@ngrx/store/init' });
    expect(hydrated).toEqual({ theme: 'light', count: 0 });

    const incremented = meta(hydrated, { type: '[Counter] Increment' });
    expect(incremented).toEqual({ theme: 'light', count: 1 });
    expect(JSON.parse(backing.get('app')!)).toEqual({ theme: 'light', count: 1 });
  });

  it('syncs @tanstack/angular-query onlineManager and focusManager with native OS events', () => {
    let online = true;
    const netListeners = new Set<(s: { online: boolean }) => void>();
    const network: NativeOnlineSourceLike = {
      isOnline: () => online,
      onNetworkChange: (cb) => {
        netListeners.add(cb);
        return () => netListeners.delete(cb);
      },
    };

    let focused = true;
    const focusListeners = new Set<(f: boolean) => void>();
    const desktop: NativeWindowFocusSourceLike = {
      windowFocused: () => focused,
      onWindowFocusChange: (cb) => {
        focusListeners.add(cb);
        return () => focusListeners.delete(cb);
      },
    };

    const onlineStates: boolean[] = [];
    const focusStates: Array<boolean | undefined> = [];
    const teardown = connectTanStackQueryToNative({
      network,
      desktop,
      onlineManager: { setOnline: (v) => onlineStates.push(v) },
      focusManager: { setFocused: (v) => focusStates.push(v) },
    });

    expect(onlineStates).toEqual([true]);
    expect(focusStates).toEqual([true]);

    online = false;
    for (const cb of netListeners) cb({ online: false });
    focused = false;
    for (const cb of focusListeners) cb(false);

    expect(onlineStates).toEqual([true, false]);
    expect(focusStates).toEqual([true, false]);

    teardown();
    for (const cb of netListeners) cb({ online: true });
    for (const cb of focusListeners) cb(true);
    expect(onlineStates).toEqual([true, false]);
    expect(focusStates).toEqual([true, false]);

    const soloOnline = wireNativeOnlineManager(network, {
      setOnline: (v) => onlineStates.push(v),
    });
    const soloFocus = wireNativeFocusManager(desktop, {
      setFocused: (v) => focusStates.push(v),
    });
    expect(onlineStates).toEqual([true, false, false]);
    expect(focusStates).toEqual([true, false, false]);
    soloOnline();
    soloFocus();
  });
});
