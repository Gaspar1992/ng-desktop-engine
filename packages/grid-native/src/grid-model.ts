/** Column pinning side for `<ng-data-grid>`. */
export type NativeGridColumnPin = 'left' | 'right' | null;

/** Sort direction for a grid column. */
export type NativeGridSortDirection = 'asc' | 'desc';

/** Active sort entry for a column inside `<ng-data-grid>`. */
export interface NativeGridSortState {
  columnId: string;
  direction: NativeGridSortDirection;
}

/** Column definition for `<ng-data-grid>`. */
export interface NativeGridColumnDef<T = unknown> {
  id: string;
  header: string;
  accessorKey?: keyof T & string;
  accessorFn?: (row: T) => unknown;
  width?: number;
  minWidth?: number;
  maxWidth?: number;
  sortable?: boolean;
  resizable?: boolean;
  editable?: boolean;
  pinned?: NativeGridColumnPin;
  comparator?: (a: unknown, b: unknown, rowA: T, rowB: T) => number;
  formatter?: (value: unknown, row: T) => string;
  parseValue?: (rawInput: string, previousValue: unknown, row: T) => unknown;
}

/** Zero-based row and column coordinates for keyboard focus and editing. */
export interface NativeGridCellCoord {
  rowIndex: number;
  columnIndex: number;
}

/** Event emitted when an inline cell edit is committed. */
export interface NativeGridCellEditEvent<T = unknown> {
  rowIndex: number;
  columnId: string;
  row: T;
  previousValue: unknown;
  nextValue: unknown;
}

/** Event emitted when a column width changes via resize or keyboard nudge. */
export interface NativeGridColumnResizeEvent {
  columnId: string;
  width: number;
}

/** Event emitted when a column pin state changes. */
export interface NativeGridColumnPinEvent {
  columnId: string;
  pinned: NativeGridColumnPin;
}

/** Event emitted when a grid row is activated. */
export interface NativeGridRowActivatedEvent<T = unknown> {
  rowIndex: number;
  row: T;
}

/** Supported keyboard navigation and editing actions inside `<ng-data-grid>`. */
export type NativeGridKeyboardNavAction =
  | 'move-up'
  | 'move-down'
  | 'move-left'
  | 'move-right'
  | 'page-up'
  | 'page-down'
  | 'home'
  | 'end'
  | 'start-edit'
  | 'commit-edit'
  | 'cancel-edit';

/** Columns partitioned into left-pinned, center, and right-pinned groups plus combined visual order. */
export interface PartitionedGridColumns<T = unknown> {
  left: NativeGridColumnDef<T>[];
  center: NativeGridColumnDef<T>[];
  right: NativeGridColumnDef<T>[];
  ordered: NativeGridColumnDef<T>[];
}

const DEFAULT_MIN_COLUMN_WIDTH = 64;
const DEFAULT_MAX_COLUMN_WIDTH = 960;

/** Extracts the raw cell value for `row` using `accessorFn`, `accessorKey`, or `column.id`. */
export function resolveGridCellValue<T>(row: T, column: NativeGridColumnDef<T>): unknown {
  if (column.accessorFn) {
    return column.accessorFn(row);
  }
  if (row !== null && typeof row === 'object') {
    const key = column.accessorKey ?? column.id;
    return (row as Record<string, unknown>)[key];
  }
  return undefined;
}

/** Formats a cell value for display using `column.formatter` or safe string coercion. */
export function formatGridCellValue<T>(row: T, column: NativeGridColumnDef<T>): string {
  const value = resolveGridCellValue(row, column);
  if (column.formatter) {
    return column.formatter(value, row);
  }
  if (value === null || value === undefined) {
    return '';
  }
  if (value instanceof Date) {
    return value.toISOString();
  }
  return String(value);
}

/** Clamps a proposed column width to the column's `[minWidth, maxWidth]` bounds. */
export function clampColumnWidth(
  width: number,
  column: Pick<NativeGridColumnDef<unknown>, 'minWidth' | 'maxWidth'>,
): number {
  const min = Math.max(
    16,
    Number.isFinite(column.minWidth) ? (column.minWidth as number) : DEFAULT_MIN_COLUMN_WIDTH,
  );
  const rawMax = Number.isFinite(column.maxWidth)
    ? (column.maxWidth as number)
    : DEFAULT_MAX_COLUMN_WIDTH;
  const max = Math.max(min, rawMax);
  const safeWidth = Number.isFinite(width) ? width : min;
  return Math.round(Math.min(max, Math.max(min, safeWidth)));
}

/** Partitions columns into `left`, `center`, and `right` pinned groups preserving relative order. */
export function partitionPinnedColumns<T>(
  columns: readonly NativeGridColumnDef<T>[],
  pinOverrides?: ReadonlyMap<string, NativeGridColumnPin>,
): PartitionedGridColumns<T> {
  const left: NativeGridColumnDef<T>[] = [];
  const center: NativeGridColumnDef<T>[] = [];
  const right: NativeGridColumnDef<T>[] = [];

  for (const col of columns) {
    const pin = pinOverrides?.has(col.id)
      ? (pinOverrides.get(col.id) ?? null)
      : (col.pinned ?? null);
    if (pin === 'left') {
      left.push(col);
    } else if (pin === 'right') {
      right.push(col);
    } else {
      center.push(col);
    }
  }

  return {
    left,
    center,
    right,
    ordered: [...left, ...center, ...right],
  };
}

function compareUnknownValues(a: unknown, b: unknown): number {
  const aNull = a === null || a === undefined;
  const bNull = b === null || b === undefined;
  if (aNull && bNull) return 0;
  if (aNull) return 1;
  if (bNull) return -1;

  if (typeof a === 'number' && typeof b === 'number') {
    if (Number.isNaN(a) && Number.isNaN(b)) return 0;
    if (Number.isNaN(a)) return 1;
    if (Number.isNaN(b)) return -1;
    return a - b;
  }

  if (a instanceof Date && b instanceof Date) {
    return a.getTime() - b.getTime();
  }

  if (typeof a === 'boolean' && typeof b === 'boolean') {
    return Number(a) - Number(b);
  }

  return String(a).localeCompare(String(b), undefined, { numeric: true, sensitivity: 'base' });
}

/** Returns a stably sorted copy of `rows` according to `sorting` descriptors. */
export function sortGridRows<T>(
  rows: readonly T[],
  columns: readonly NativeGridColumnDef<T>[],
  sorting: readonly NativeGridSortState[],
): T[] {
  if (sorting.length === 0 || rows.length <= 1) {
    return [...rows];
  }

  const colMap = new Map<string, NativeGridColumnDef<T>>();
  for (const col of columns) {
    colMap.set(col.id, col);
  }

  const activeSpecs = sorting
    .map((entry) => ({ entry, column: colMap.get(entry.columnId) }))
    .filter((item): item is { entry: NativeGridSortState; column: NativeGridColumnDef<T> } =>
      Boolean(item.column),
    );

  if (activeSpecs.length === 0) {
    return [...rows];
  }

  return rows
    .map((row, index) => ({ row, index }))
    .sort((a, b) => {
      for (const { entry, column } of activeSpecs) {
        const valA = resolveGridCellValue(a.row, column);
        const valB = resolveGridCellValue(b.row, column);
        const rawCmp = column.comparator
          ? column.comparator(valA, valB, a.row, b.row)
          : compareUnknownValues(valA, valB);
        if (rawCmp !== 0) {
          return entry.direction === 'desc' ? -rawCmp : rawCmp;
        }
      }
      return a.index - b.index;
    })
    .map((item) => item.row);
}

/** Computes the next clamped cell coordinate for keyboard navigation actions. */
export function computeNextCellCoord(
  current: NativeGridCellCoord | null,
  action: NativeGridKeyboardNavAction,
  rowCount: number,
  columnCount: number,
  pageSize = 10,
): NativeGridCellCoord | null {
  if (rowCount <= 0 || columnCount <= 0) {
    return null;
  }

  const maxRow = rowCount - 1;
  const maxCol = columnCount - 1;
  const base: NativeGridCellCoord = current
    ? {
        rowIndex: Math.min(maxRow, Math.max(0, current.rowIndex)),
        columnIndex: Math.min(maxCol, Math.max(0, current.columnIndex)),
      }
    : { rowIndex: 0, columnIndex: 0 };

  const step = Math.max(1, Math.floor(pageSize));

  switch (action) {
    case 'move-up':
      return { rowIndex: Math.max(0, base.rowIndex - 1), columnIndex: base.columnIndex };
    case 'move-down':
      return { rowIndex: Math.min(maxRow, base.rowIndex + 1), columnIndex: base.columnIndex };
    case 'move-left':
      return { rowIndex: base.rowIndex, columnIndex: Math.max(0, base.columnIndex - 1) };
    case 'move-right':
      return { rowIndex: base.rowIndex, columnIndex: Math.min(maxCol, base.columnIndex + 1) };
    case 'page-up':
      return { rowIndex: Math.max(0, base.rowIndex - step), columnIndex: base.columnIndex };
    case 'page-down':
      return { rowIndex: Math.min(maxRow, base.rowIndex + step), columnIndex: base.columnIndex };
    case 'home':
      return { rowIndex: base.rowIndex, columnIndex: 0 };
    case 'end':
      return { rowIndex: base.rowIndex, columnIndex: maxCol };
    case 'start-edit':
    case 'commit-edit':
    case 'cancel-edit':
      return base;
  }
}
