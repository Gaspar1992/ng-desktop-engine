import { signal } from '@angular/core';
import { TestBed } from '@angular/core/testing';
import {
  NativeDesktopService,
  NativeNetworkService,
  NativeSecureStorageService,
  NativeSqliteService,
} from '@ng-desktop/desktop';
import { EnterpriseGridApp } from './enterprise-grid.app';
import { parseDeepLinkOrderId } from './enterprise-grid.data';

describe('ng-enterprise-grid showcase app', () => {
  it('parses nggrid://order/<id> deep links', () => {
    expect(parseDeepLinkOrderId('nggrid://order/42')).toBe(42);
    expect(parseDeepLinkOrderId('nggrid://order/0')).toBeNull();
    expect(parseDeepLinkOrderId('https://example.com/order/42')).toBeNull();
  });

  it('virtualizes 2,500 orders, filters, edits inline, pins, and persists to SQLite & Keychain', async () => {
    const sqliteStore = new Map<string, string>();
    const secretStore = new Map<string, string>();

    let shortcutCb: (() => void) | undefined;
    let notifCb: ((ev: { actionId: string }) => void) | undefined;
    let openUrlCb: ((url: string) => void) | undefined;
    let focusCb: ((focused: boolean) => void) | undefined;
    let networkCb: ((ev: { online: boolean }) => void) | undefined;
    const sentNotifications: Array<{ title: string; body: string }> = [];

    const sqliteMock: Partial<NativeSqliteService> = {
      execute: (sql: string): boolean => {
        if (sql.startsWith('INSERT OR REPLACE')) {
          const match = /VALUES\s*\('([^']+)',\s*'((?:[^']|'')*)',\s*\d+\)/.exec(sql);
          if (match) {
            sqliteStore.set(match[1], match[2].replace(/''/g, "'"));
          }
        } else if (sql.startsWith('DELETE')) {
          sqliteStore.clear();
        }
        return true;
      },
      query: <T>(sql: string): T[] => {
        const match = /WHERE state_key = '([^']+)'/.exec(sql);
        const val = match ? sqliteStore.get(match[1]) : undefined;
        return val !== undefined ? ([{ payload_json: val }] as unknown as T[]) : [];
      },
    };

    const secureStorageMock: Partial<NativeSecureStorageService> = {
      setSecret: (k: string, v: string): boolean => {
        secretStore.set(k, v);
        return true;
      },
      getSecret: (k: string): string | null => secretStore.get(k) ?? null,
      deleteSecret: (k: string): boolean => secretStore.delete(k),
    };

    const desktopMock: Partial<NativeDesktopService> = {
      windowFocused: signal(true).asReadonly(),
      onWindowFocusChange: (cb) => {
        focusCb = cb;
        return () => undefined;
      },
      registerGlobalShortcut: (_accel, _id, cb) => {
        shortcutCb = cb;
        return () => undefined;
      },
      onNotificationAction: (cb) => {
        notifCb = cb as (ev: { actionId: string }) => void;
        return () => undefined;
      },
      onOpenUrl: (cb) => {
        openUrlCb = cb;
        return () => undefined;
      },
      sendRichNotification: (opts) => {
        sentNotifications.push({ title: opts.title, body: opts.body });
        return { id: 'notif-1' };
      },
    };

    const networkMock: Partial<NativeNetworkService> = {
      isOnline: signal(true).asReadonly(),
      onNetworkChange: (cb) => {
        networkCb = cb as (ev: { online: boolean }) => void;
        return () => undefined;
      },
    };

    await TestBed.configureTestingModule({
      imports: [EnterpriseGridApp],
      providers: [
        { provide: NativeSqliteService, useValue: sqliteMock },
        { provide: NativeSecureStorageService, useValue: secureStorageMock },
        { provide: NativeDesktopService, useValue: desktopMock },
        { provide: NativeNetworkService, useValue: networkMock },
      ],
    }).compileComponents();

    const fixture = TestBed.createComponent(EnterpriseGridApp);
    fixture.detectChanges();
    const app = fixture.componentInstance;

    expect(app.rows().length).toBe(2500);
    await app.restorePreferences();
    expect(app.lastActionText()).toBe('No saved SQLite preferences');

    app.onSearchChanged('LATAM');
    expect(app.filteredRows().length).toBeGreaterThan(0);
    expect(app.filteredRows().every((r) => r.region === 'LATAM')).toBe(true);

    const firstRow = app.filteredRows()[0];
    app.onCellEdit({
      rowIndex: 0,
      columnId: 'account',
      row: firstRow,
      previousValue: firstRow.account,
      nextValue: 'Acme Corp',
    });
    expect(app.filteredRows()[0].account).toBe('Acme Corp');
    app.onCellEdit({
      rowIndex: 99999,
      columnId: 'account',
      row: firstRow,
      previousValue: '',
      nextValue: 'Ignored',
    });

    app.onSortChange([{ columnId: 'amount', direction: 'desc' }]);
    expect(app.activeSorting()).toEqual([{ columnId: 'amount', direction: 'desc' }]);

    app.toggleAmountPin();
    expect(app.amountPin()).toBe('left');
    await app.savePreferences();

    app.onSearchChanged({ value: '' });
    app.toggleAmountPin();
    expect(app.amountPin()).toBeNull();

    await app.restorePreferences();
    expect(app.searchQuery()).toBe('LATAM');
    expect(app.amountPin()).toBe('left');

    app.onSearchChanged('');
    expect(app.focusOrderById(100)).toBe(true);
    expect(app.focusOrderById(999999)).toBe(false);

    shortcutCb?.();
    expect(app.lastActionText()).toBe('Global shortcut Ctrl+Shift+G -> Order #100');

    notifCb?.({ actionId: 'jump-top' });
    expect(app.lastActionText()).toBe('Notification action: jump-top');

    openUrlCb?.('nggrid://order/25');
    expect(app.lastActionText()).toBe('Deep link -> Order #25');

    focusCb?.(false);
    expect(app.queryFocused()).toBe(false);
    networkCb?.({ online: false });
    expect(app.queryOnline()).toBe(false);

    expect(app.saveApiToken('secret-token-123')).toBe(true);
    expect(app.loadApiToken()).toBe('secret-token-123');
    expect(app.apiTokenStatus()).toBe('stored');
    expect(app.clearApiToken()).toBe(true);
    expect(app.apiTokenStatus()).toBe('none');

    app.sendSummaryNotification();
    expect(sentNotifications.length).toBe(1);

    fixture.destroy();
  });
});
