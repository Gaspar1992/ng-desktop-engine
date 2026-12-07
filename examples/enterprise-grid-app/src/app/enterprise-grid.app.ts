import { Component, computed, DestroyRef, inject, signal, viewChild } from '@angular/core';
import {
  connectTanStackQueryToNative,
  createNativeSqliteStateStore,
  NativeDesktopService,
  NativeNetworkService,
  NativeSecureStorageService,
  NativeSqliteService,
} from '@ng-desktop/desktop';
import {
  NativeDataGridComponent,
  type NativeGridCellEditEvent,
  type NativeGridColumnPin,
  type NativeGridSortState,
} from '@ng-desktop/grid';
import { NATIVE_UI_DIRECTIVES } from '@ng-desktop/platform';
import {
  createSampleOrders,
  ENTERPRISE_GRID_COLUMNS,
  parseDeepLinkOrderId,
  type EnterpriseOrderRow,
} from './enterprise-grid.data';

interface GridPreferencesSnapshot {
  searchQuery: string;
  amountPin: NativeGridColumnPin;
}

const API_TOKEN_SECRET_KEY = 'enterprise_grid_api_token';

@Component({
  selector: 'app-root',
  imports: [NATIVE_UI_DIRECTIVES, NativeDataGridComponent],
  templateUrl: './enterprise-grid.app.html',
})
export class EnterpriseGridApp {
  private readonly desktop = inject(NativeDesktopService);
  private readonly network = inject(NativeNetworkService);
  private readonly sqlite = inject(NativeSqliteService);
  private readonly secureStorage = inject(NativeSecureStorageService);
  private readonly destroyRef = inject(DestroyRef);

  readonly gridRef =
    viewChild.required<NativeDataGridComponent<EnterpriseOrderRow>>(NativeDataGridComponent);

  readonly columns = ENTERPRISE_GRID_COLUMNS;
  readonly rows = signal<EnterpriseOrderRow[]>(createSampleOrders(2500));
  readonly searchQuery = signal('');
  readonly amountPin = signal<NativeGridColumnPin>(null);
  readonly queryOnline = signal(true);
  readonly queryFocused = signal(true);
  readonly apiTokenStatus = signal<string | null>(null);
  readonly lastActionText = signal('Ready');
  readonly activeSorting = signal<readonly NativeGridSortState[]>([]);

  readonly filteredRows = computed(() => {
    const q = this.searchQuery().trim().toLowerCase();
    const list = this.rows();
    if (!q) {
      return list;
    }
    return list.filter(
      (row) =>
        row.account.toLowerCase().includes(q) ||
        row.region.toLowerCase().includes(q) ||
        row.owner.toLowerCase().includes(q) ||
        row.status.toLowerCase().includes(q),
    );
  });

  private readonly stateStore = createNativeSqliteStateStore<GridPreferencesSnapshot>(
    {
      execute: (sql) => this.sqlite.execute(sql),
      query: (sql) => this.sqlite.query(sql) as never,
    },
    { key: 'enterprise_grid_prefs' },
  );

  constructor() {
    const disconnectQuery = connectTanStackQueryToNative({
      network: {
        isOnline: () => this.network.isOnline(),
        onNetworkChange: (cb) => this.network.onNetworkChange((ev) => cb({ online: ev.online })),
      },
      desktop: {
        windowFocused: () => this.desktop.windowFocused(),
        onWindowFocusChange: (cb) => this.desktop.onWindowFocusChange(cb),
      },
      onlineManager: {
        setOnline: (online) => this.queryOnline.set(online),
      },
      focusManager: {
        setFocused: (focused) => this.queryFocused.set(Boolean(focused)),
      },
    });

    const unsubShortcut = this.desktop.registerGlobalShortcut(
      'Ctrl+Shift+G',
      'jump-order-100',
      () => {
        this.focusOrderById(100);
        this.lastActionText.set('Global shortcut Ctrl+Shift+G -> Order #100');
      },
    );

    const unsubNotif = this.desktop.onNotificationAction((ev) => {
      this.lastActionText.set(`Notification action: ${ev.actionId}`);
      if (ev.actionId === 'jump-top') {
        this.focusOrderById(1);
      }
    });

    const unsubDeepLink = this.desktop.onOpenUrl((url) => {
      const orderId = parseDeepLinkOrderId(url);
      if (orderId !== null) {
        this.focusOrderById(orderId);
        this.lastActionText.set(`Deep link -> Order #${orderId}`);
      }
    });

    this.loadApiToken();

    this.destroyRef.onDestroy(() => {
      disconnectQuery();
      unsubShortcut();
      unsubNotif();
      unsubDeepLink();
    });
  }

  onSearchChanged(value: unknown): void {
    if (typeof value === 'string') {
      this.searchQuery.set(value);
    } else if (value && typeof value === 'object') {
      const obj = value as Record<string, unknown>;
      this.searchQuery.set(String(obj['value'] ?? obj['text'] ?? ''));
    }
  }

  onCellEdit(event: NativeGridCellEditEvent<EnterpriseOrderRow>): void {
    const targetRow = this.filteredRows()[event.rowIndex];
    if (!targetRow) {
      return;
    }
    this.rows.update((list) =>
      list.map((row) =>
        row.id === targetRow.id ? { ...row, [event.columnId]: event.nextValue } : row,
      ),
    );
    this.lastActionText.set(`Edited #${targetRow.id} ${event.columnId}`);
  }

  onSortChange(sorting: readonly NativeGridSortState[]): void {
    this.activeSorting.set(sorting);
  }

  toggleAmountPin(): void {
    const next: NativeGridColumnPin = this.amountPin() === 'left' ? null : 'left';
    this.amountPin.set(next);
    this.gridRef().pinColumn('amount', next);
    this.lastActionText.set(`Pinned amount: ${next ?? 'center'}`);
  }

  focusOrderById(orderId: number): boolean {
    const idx = this.filteredRows().findIndex((row) => row.id === orderId);
    if (idx < 0) {
      return false;
    }
    this.gridRef().scrollToRow(idx);
    this.gridRef().selectCell(idx, 0);
    return true;
  }

  async savePreferences(): Promise<void> {
    await this.stateStore.save({
      searchQuery: this.searchQuery(),
      amountPin: this.amountPin(),
    });
    this.lastActionText.set('Saved preferences to SQLite');
  }

  async restorePreferences(): Promise<void> {
    const loaded = await this.stateStore.load();
    if (!loaded) {
      this.lastActionText.set('No saved SQLite preferences');
      return;
    }
    this.searchQuery.set(loaded.searchQuery);
    this.amountPin.set(loaded.amountPin);
    this.gridRef().pinColumn('amount', loaded.amountPin);
    this.lastActionText.set('Restored preferences from SQLite');
  }

  saveApiToken(token: string): boolean {
    const ok = this.secureStorage.setSecret(API_TOKEN_SECRET_KEY, token);
    this.apiTokenStatus.set(ok ? 'stored' : 'unavailable');
    return ok;
  }

  loadApiToken(): string | null {
    const token = this.secureStorage.getSecret(API_TOKEN_SECRET_KEY);
    this.apiTokenStatus.set(token ? 'stored' : 'none');
    return token;
  }

  clearApiToken(): boolean {
    const ok = this.secureStorage.deleteSecret(API_TOKEN_SECRET_KEY);
    this.apiTokenStatus.set('none');
    return ok;
  }

  sendSummaryNotification(): void {
    this.desktop.sendRichNotification({
      title: 'Enterprise Grid Ready',
      body: `Showing ${this.filteredRows().length} orders`,
      actions: [{ id: 'jump-top', label: 'Jump to #1' }],
    });
    this.lastActionText.set('Notification dispatched');
  }
}
