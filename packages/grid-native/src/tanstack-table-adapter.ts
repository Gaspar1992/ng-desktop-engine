import type { NativeGridColumnDef, NativeGridColumnPin, NativeGridSortState } from './grid-model';

/** Structural representation of a TanStack Table sorting entry. */
export interface TanStackSortingEntry {
  id: string;
  desc: boolean;
}

/** Structural representation of a TanStack Table column instance. */
export interface TanStackColumnLike<T = unknown> {
  id: string;
  columnDef: {
    header?: unknown;
    accessorKey?: keyof T & string;
    minSize?: number;
    maxSize?: number;
  };
  getSize?: () => number;
  getCanSort?: () => boolean;
  getCanResize?: () => boolean;
  getIsPinned?: () => false | 'left' | 'right';
  toggleSorting?: (desc?: boolean, isMulti?: boolean) => void;
  pin?: (position: false | 'left' | 'right') => void;
}

/** Structural representation of a TanStack Table row instance. */
export interface TanStackRowLike<T = unknown> {
  id: string;
  original: T;
  getValue?: (columnId: string) => unknown;
}

/** Structural representation of a TanStack Table state snapshot. */
export interface TanStackTableStateLike {
  sorting?: readonly TanStackSortingEntry[];
  columnSizing?: Record<string, number>;
}

/** Structural representation of a TanStack Table instance (`@tanstack/angular-table`). */
export interface TanStackTableLike<T = unknown> {
  getVisibleLeafColumns: () => readonly TanStackColumnLike<T>[];
  getRowModel: () => { rows: readonly TanStackRowLike<T>[] };
  getState: () => TanStackTableStateLike;
  getColumn?: (columnId: string) => TanStackColumnLike<T> | undefined;
  setColumnSizing?: (
    updater: Record<string, number> | ((prev: Record<string, number>) => Record<string, number>),
  ) => void;
}

/** Per-column overrides layered on top of TanStack Table metadata. */
export interface TanStackTableAdapterOptions<T = unknown> {
  columnOverrides?: Record<
    string,
    Partial<
      Pick<
        NativeGridColumnDef<T>,
        'editable' | 'formatter' | 'parseValue' | 'minWidth' | 'maxWidth' | 'comparator'
      >
    >
  >;
}

/** Bridge returned by `createTanStackTableAdapter()` for binding `<ng-data-grid>`. */
export interface NativeTanStackGridBridge<T = unknown> {
  columns(): NativeGridColumnDef<T>[];
  rows(): T[];
  sorting(): NativeGridSortState[];
  toggleSort(columnId: string, multi?: boolean): void;
  setColumnWidth(columnId: string, width: number): void;
  setColumnPin(columnId: string, pinned: NativeGridColumnPin): void;
}

function resolveTanStackHeader<T>(col: TanStackColumnLike<T>): string {
  const raw = col.columnDef.header;
  if (typeof raw === 'string') {
    return raw;
  }
  if (typeof raw === 'number' || typeof raw === 'boolean') {
    return String(raw);
  }
  return col.id;
}

/**
 * Adapts a `@tanstack/angular-table` instance into `<ng-data-grid>` inputs and callbacks
 * without taking a runtime dependency on `@tanstack/table-core`.
 */
export function createTanStackTableAdapter<T>(
  table: TanStackTableLike<T>,
  options: TanStackTableAdapterOptions<T> = {},
): NativeTanStackGridBridge<T> {
  return {
    columns(): NativeGridColumnDef<T>[] {
      const stateSizing = table.getState().columnSizing;
      return table.getVisibleLeafColumns().map((col) => {
        const override = options.columnOverrides?.[col.id];
        const pinnedRaw = col.getIsPinned?.() ?? false;
        const pinned: NativeGridColumnPin =
          pinnedRaw === 'left' || pinnedRaw === 'right' ? pinnedRaw : null;
        const width = stateSizing?.[col.id] ?? col.getSize?.() ?? 140;

        return {
          id: col.id,
          header: resolveTanStackHeader(col),
          accessorKey: col.columnDef.accessorKey,
          width,
          minWidth: override?.minWidth ?? col.columnDef.minSize,
          maxWidth: override?.maxWidth ?? col.columnDef.maxSize,
          sortable: col.getCanSort ? col.getCanSort() : true,
          resizable: col.getCanResize ? col.getCanResize() : true,
          pinned,
          editable: override?.editable,
          formatter: override?.formatter,
          parseValue: override?.parseValue,
          comparator: override?.comparator,
        };
      });
    },

    rows(): T[] {
      return table.getRowModel().rows.map((row) => row.original);
    },

    sorting(): NativeGridSortState[] {
      const sorting = table.getState().sorting ?? [];
      return sorting.map((entry) => ({
        columnId: entry.id,
        direction: entry.desc ? 'desc' : 'asc',
      }));
    },

    toggleSort(columnId: string, multi = false): void {
      const col =
        table.getColumn?.(columnId) ??
        table.getVisibleLeafColumns().find((candidate) => candidate.id === columnId);
      col?.toggleSorting?.(undefined, multi);
    },

    setColumnWidth(columnId: string, width: number): void {
      if (!table.setColumnSizing) {
        return;
      }
      table.setColumnSizing((prev) => ({ ...prev, [columnId]: width }));
    },

    setColumnPin(columnId: string, pinned: NativeGridColumnPin): void {
      const col =
        table.getColumn?.(columnId) ??
        table.getVisibleLeafColumns().find((candidate) => candidate.id === columnId);
      col?.pin?.(pinned ?? false);
    },
  };
}
