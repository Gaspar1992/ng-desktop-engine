import {
  Component,
  computed,
  effect,
  ElementRef,
  inject,
  input,
  output,
  Renderer2,
  signal,
  viewChild,
} from '@angular/core';
import {
  computeVariableVirtualSliceRange,
  FenwickOffsetTree,
  NativeContainerDirective,
  NativeElementDirective,
  NativeElementNode,
  NativeInputWidgetDirective,
  NativeTextWidgetDirective,
  NgBox,
  NgButton,
  NgEntry,
  NgLabel,
  NgScroll,
  type VirtualSliceRange,
} from '@ng-desktop/platform';
import {
  clampColumnWidth,
  computeNextCellCoord,
  formatGridCellValue,
  partitionPinnedColumns,
  resolveGridCellValue,
  sortGridRows,
  type NativeGridCellCoord,
  type NativeGridCellEditEvent,
  type NativeGridColumnDef,
  type NativeGridColumnPin,
  type NativeGridColumnPinEvent,
  type NativeGridColumnResizeEvent,
  type NativeGridKeyboardNavAction,
  type NativeGridRowActivatedEvent,
  type NativeGridSortState,
  type PartitionedGridColumns,
} from './grid-model';

/** Materialized visible row entry inside `<ng-data-grid>`. */
export interface NativeDataGridVisibleRow<T = unknown> {
  row: T;
  index: number;
  key: unknown;
  height: number;
}

/** Active inline cell edit session state. */
export interface NativeGridEditingCell {
  rowIndex: number;
  columnId: string;
}

/** Minimal keyboard event shape accepted by `NativeDataGridComponent.handleKeyDown()`. */
export interface NativeGridKeyboardEventLike {
  key?: string;
  shiftKey?: boolean;
  altKey?: boolean;
  ctrlKey?: boolean;
  metaKey?: boolean;
  preventDefault?: () => void;
}

const DEFAULT_COLUMN_WIDTH = 140;
const KEYBOARD_COLUMN_RESIZE_STEP = 16;

/**
 * Virtualized enterprise native data grid (`<ng-data-grid>`) backed by `FenwickOffsetTree`.
 * Supports O(log n) variable row height virtualization, left/right column pinning,
 * single/multi-column sorting, clamped column resizing, inline cell editing, and keyboard navigation.
 */
@Component({
  selector: 'ng-data-grid',
  imports: [
    NativeElementDirective,
    NativeContainerDirective,
    NativeInputWidgetDirective,
    NativeTextWidgetDirective,
    NgBox,
    NgButton,
    NgEntry,
    NgLabel,
    NgScroll,
  ],
  host: {
    '(keydown)': 'handleKeyDown($event)',
  },
  template: `
    <ng-box orientation="vertical" [spacing]="0" [hexpand]="true" [vexpand]="true">
      <ng-box orientation="horizontal" [spacing]="4" [hexpand]="true">
        @for (col of partitionedColumns().left; track col.id) {
          <ng-button
            [label]="headerLabel(col)"
            [width]="getColumnWidth(col.id)"
            (clicked)="onHeaderClick(col)"
          ></ng-button>
        }
        @for (col of partitionedColumns().center; track col.id) {
          <ng-button
            [label]="headerLabel(col)"
            [width]="getColumnWidth(col.id)"
            (clicked)="onHeaderClick(col)"
          ></ng-button>
        }
        @for (col of partitionedColumns().right; track col.id) {
          <ng-button
            [label]="headerLabel(col)"
            [width]="getColumnWidth(col.id)"
            (clicked)="onHeaderClick(col)"
          ></ng-button>
        }
      </ng-box>

      <ng-scroll
        #scrollHost
        [hexpand]="true"
        [vexpand]="true"
        [min-height]="viewportHeight()"
        [scroll-to]="scrollToAttr()"
        (scroll)="onNativeScroll($event)"
      >
        <ng-box orientation="vertical" [spacing]="0" [hexpand]="true">
          @if (range().topSpacerHeight > 0) {
            <ng-box [height]="range().topSpacerHeight"></ng-box>
          }

          @for (entry of visibleRows(); track entry.key) {
            <ng-box orientation="horizontal" [spacing]="4" [height]="entry.height" [hexpand]="true">
              @for (col of partitionedColumns().ordered; track col.id; let colIdx = $index) {
                @if (isCellEditing(entry.index, col.id)) {
                  <ng-entry
                    [text]="editDraft()"
                    [width]="getColumnWidth(col.id)"
                    (changed)="updateEditDraft($event)"
                    (activate)="commitEdit()"
                  ></ng-entry>
                } @else {
                  <ng-label
                    [text]="formatCell(entry.row, col)"
                    [width]="getColumnWidth(col.id)"
                    (clicked)="onCellClicked(entry.index, colIdx, col)"
                  ></ng-label>
                }
              }
            </ng-box>
          }

          @if (range().bottomSpacerHeight > 0) {
            <ng-box [height]="range().bottomSpacerHeight"></ng-box>
          }
        </ng-box>
      </ng-scroll>
    </ng-box>
  `,
})
export class NativeDataGridComponent<T = unknown> {
  readonly rows = input<readonly T[]>([]);
  readonly columns = input<readonly NativeGridColumnDef<T>[]>([]);
  readonly rowHeight = input<number>(36);
  readonly rowHeightResolver = input<((index: number, row: T) => number) | null>(null);
  readonly viewportHeight = input<number>(420);
  readonly overscan = input<number>(4);
  readonly trackBy = input<(index: number, row: T) => unknown>((index, _row) => index);
  readonly multiSort = input<boolean>(false);
  readonly externalSorting = input<boolean>(false);
  readonly sorting = input<readonly NativeGridSortState[] | null>(null);

  readonly sortChange = output<readonly NativeGridSortState[]>();
  readonly columnResize = output<NativeGridColumnResizeEvent>();
  readonly columnPinChange = output<NativeGridColumnPinEvent>();
  readonly cellEdit = output<NativeGridCellEditEvent<T>>();
  readonly activeCellChange = output<NativeGridCellCoord | null>();
  readonly rowActivated = output<NativeGridRowActivatedEvent<T>>();
  readonly rangeChange = output<VirtualSliceRange>();

  private readonly renderer = inject(Renderer2);
  private readonly scrollHost = viewChild<ElementRef<NativeElementNode>>('scrollHost');

  readonly scrollTop = signal(0);
  readonly measuredHeight = signal<number | null>(null);
  readonly scrollToAttr = signal<string | undefined>(undefined);
  readonly activeCell = signal<NativeGridCellCoord | null>(null);
  readonly editingCell = signal<NativeGridEditingCell | null>(null);
  readonly editDraft = signal<string>('');

  private readonly internalSorting = signal<readonly NativeGridSortState[]>([]);
  private readonly widthOverrides = signal<ReadonlyMap<string, number>>(new Map());
  private readonly pinOverrides = signal<ReadonlyMap<string, NativeGridColumnPin>>(new Map());
  private readonly measuredRowHeights = new Map<number, number>();
  private readonly measureRevision = signal(0);
  private readonly heightTree = new FenwickOffsetTree(0, 36);

  readonly effectiveHeight = computed(() => this.measuredHeight() ?? this.viewportHeight());

  readonly effectiveSorting = computed<readonly NativeGridSortState[]>(() => {
    const controlled = this.sorting();
    return controlled !== null ? controlled : this.internalSorting();
  });

  readonly partitionedColumns = computed<PartitionedGridColumns<T>>(() =>
    partitionPinnedColumns(this.columns(), this.pinOverrides()),
  );

  readonly orderedColumns = computed<readonly NativeGridColumnDef<T>[]>(
    () => this.partitionedColumns().ordered,
  );

  readonly displayRows = computed<readonly T[]>(() => {
    const source = this.rows();
    if (this.externalSorting()) {
      return source;
    }
    const activeSorting = this.effectiveSorting();
    if (activeSorting.length === 0) {
      return source;
    }
    return sortGridRows(source, this.columns(), activeSorting);
  });

  private readonly heightTreeState = computed(() => {
    const source = this.displayRows();
    const resolver = this.rowHeightResolver();
    this.measureRevision();
    const defaultHeight = Math.max(1, this.rowHeight());

    const overrides = new Map<number, number>();
    if (resolver !== null) {
      for (let i = 0; i < source.length; i += 1) {
        overrides.set(i, resolver(i, source[i]!));
      }
    }
    for (const [idx, height] of this.measuredRowHeights) {
      if (idx >= 0 && idx < source.length) {
        overrides.set(idx, height);
      }
    }
    this.heightTree.reset(source.length, defaultHeight, overrides);
    return this.heightTree;
  });

  readonly range = computed<VirtualSliceRange>(() => {
    const tree = this.heightTreeState();
    return computeVariableVirtualSliceRange(
      tree,
      this.scrollTop(),
      this.effectiveHeight(),
      this.overscan(),
    );
  });

  readonly visibleRows = computed<readonly NativeDataGridVisibleRow<T>[]>(() => {
    const source = this.displayRows();
    const tree = this.heightTreeState();
    const { startIndex, endIndex } = this.range();
    const trackFn = this.trackBy();
    const entries: NativeDataGridVisibleRow<T>[] = [];
    for (let idx = startIndex; idx < endIndex; idx += 1) {
      const row = source[idx]!;
      entries.push({
        row,
        index: idx,
        key: trackFn(idx, row),
        height: tree.sizeOf(idx),
      });
    }
    return entries;
  });

  private lastEmittedRangeKey = '';

  constructor() {
    effect(() => {
      const next = this.range();
      const key = `${next.startIndex}:${next.endIndex}:${next.totalItems}:${next.topSpacerHeight}:${next.bottomSpacerHeight}`;
      if (key !== this.lastEmittedRangeKey) {
        this.lastEmittedRangeKey = key;
        this.rangeChange.emit(next);
      }
    });
  }

  /** Records a dynamic measured height for `rowIndex` in O(log n) and updates viewport offsets. */
  measureRowHeight(rowIndex: number, height: number): boolean {
    const idx = Math.floor(rowIndex);
    if (!Number.isFinite(rowIndex) || idx < 0 || !Number.isFinite(height)) {
      return false;
    }
    const clamped = Math.max(1, height);
    if (this.measuredRowHeights.get(idx) === clamped) {
      return false;
    }
    this.measuredRowHeights.set(idx, clamped);
    this.measureRevision.update((rev) => rev + 1);
    return true;
  }

  /** Returns the cumulative Y offset for `rowIndex`. */
  offsetForRow(rowIndex: number): number {
    const source = this.displayRows();
    const idx = Math.max(0, Math.min(source.length, Math.floor(rowIndex)));
    const tree = this.heightTreeState();
    return Math.round(tree.offsetOf(idx));
  }

  /** Scrolls the native viewport to bring `rowIndex` into view. */
  scrollToRow(rowIndex: number): void {
    const y = this.offsetForRow(rowIndex);
    const coords = `0,${y}`;
    const sameCoords = this.scrollToAttr() === coords;
    this.scrollTop.set(y);
    this.scrollToAttr.set(coords);
    if (sameCoords) {
      const hostEl = this.scrollHost()?.nativeElement;
      if (hostEl) {
        this.renderer.setAttribute(hostEl, 'scroll-to', coords);
      }
    }
  }

  /** Returns the resolved pixel width for `columnId`. */
  getColumnWidth(columnId: string): number {
    const override = this.widthOverrides().get(columnId);
    const column = this.columns().find((col) => col.id === columnId);
    if (override !== undefined) {
      return column ? clampColumnWidth(override, column) : override;
    }
    if (column) {
      return clampColumnWidth(column.width ?? DEFAULT_COLUMN_WIDTH, column);
    }
    return DEFAULT_COLUMN_WIDTH;
  }

  /** Returns the effective pin state (`'left' | 'right' | null`) for `columnId`. */
  getColumnPin(columnId: string): NativeGridColumnPin {
    const overrides = this.pinOverrides();
    if (overrides.has(columnId)) {
      return overrides.get(columnId) ?? null;
    }
    return this.columns().find((col) => col.id === columnId)?.pinned ?? null;
  }

  /** Toggles sort state (`asc` -> `desc` -> `none`) for `columnId`. */
  toggleSort(columnId: string, multi = this.multiSort()): void {
    const column = this.columns().find((col) => col.id === columnId);
    if (!column || column.sortable === false) {
      return;
    }

    const current = this.effectiveSorting();
    const existing = current.find((entry) => entry.columnId === columnId);
    let next: NativeGridSortState[];

    if (!existing) {
      const added: NativeGridSortState = { columnId, direction: 'asc' };
      next = multi ? [...current, added] : [added];
    } else if (existing.direction === 'asc') {
      next = current.map((entry) =>
        entry.columnId === columnId ? { columnId, direction: 'desc' as const } : entry,
      );
      if (!multi) {
        next = [{ columnId, direction: 'desc' }];
      }
    } else {
      next = multi ? current.filter((entry) => entry.columnId !== columnId) : [];
    }

    if (this.sorting() === null) {
      this.internalSorting.set(next);
    }
    this.sortChange.emit(next);
  }

  /** Resizes `columnId` to `width` clamped to its `minWidth` / `maxWidth` bounds. */
  resizeColumn(columnId: string, width: number): number {
    const column = this.columns().find((col) => col.id === columnId);
    if (!column || column.resizable === false) {
      return this.getColumnWidth(columnId);
    }
    const clamped = clampColumnWidth(width, column);
    const next = new Map(this.widthOverrides());
    next.set(columnId, clamped);
    this.widthOverrides.set(next);
    this.columnResize.emit({ columnId, width: clamped });
    return clamped;
  }

  /** Adjusts `columnId` width by `delta` pixels. */
  nudgeColumnWidth(columnId: string, delta: number): number {
    return this.resizeColumn(columnId, this.getColumnWidth(columnId) + delta);
  }

  /** Pins or unpins `columnId` (`'left'`, `'right'`, or `null`). */
  pinColumn(columnId: string, pinned: NativeGridColumnPin): void {
    const column = this.columns().find((col) => col.id === columnId);
    if (!column) {
      return;
    }
    const next = new Map(this.pinOverrides());
    next.set(columnId, pinned);
    this.pinOverrides.set(next);
    this.columnPinChange.emit({ columnId, pinned });
  }

  /** Selects a cell coordinate and emits `activeCellChange`. */
  selectCell(rowIndex: number, columnIndex: number): void {
    const rowCount = this.displayRows().length;
    const colCount = this.orderedColumns().length;
    if (rowCount === 0 || colCount === 0) {
      this.activeCell.set(null);
      this.activeCellChange.emit(null);
      return;
    }
    const next: NativeGridCellCoord = {
      rowIndex: Math.min(rowCount - 1, Math.max(0, Math.floor(rowIndex))),
      columnIndex: Math.min(colCount - 1, Math.max(0, Math.floor(columnIndex))),
    };
    this.activeCell.set(next);
    this.activeCellChange.emit(next);
  }

  /** Begins inline editing for `(rowIndex, columnId)` when the column is editable. */
  startEdit(rowIndex: number, columnId: string): boolean {
    const rows = this.displayRows();
    const ordered = this.orderedColumns();
    const colIndex = ordered.findIndex((col) => col.id === columnId);
    if (rowIndex < 0 || rowIndex >= rows.length || colIndex < 0) {
      return false;
    }
    const column = ordered[colIndex]!;
    if (!column.editable) {
      return false;
    }
    const row = rows[rowIndex]!;
    this.selectCell(rowIndex, colIndex);
    this.editingCell.set({ rowIndex, columnId });
    this.editDraft.set(formatGridCellValue(row, column));
    return true;
  }

  /** Updates the current inline edit draft string. */
  updateEditDraft(value: unknown): void {
    if (typeof value === 'string') {
      this.editDraft.set(value);
      return;
    }
    if (value && typeof value === 'object') {
      const obj = value as Record<string, unknown>;
      if (typeof obj['value'] === 'string') {
        this.editDraft.set(obj['value']);
      } else if (typeof obj['text'] === 'string') {
        this.editDraft.set(obj['text']);
      }
    }
  }

  /** Commits the active inline cell edit and emits `cellEdit`. */
  commitEdit(): boolean {
    const session = this.editingCell();
    if (!session) {
      return false;
    }
    const rows = this.displayRows();
    const column = this.columns().find((col) => col.id === session.columnId);
    const row = rows[session.rowIndex];
    this.editingCell.set(null);
    if (!column || row === undefined) {
      return false;
    }
    const previousValue = resolveGridCellValue(row, column);
    const raw = this.editDraft();
    const nextValue = column.parseValue ? column.parseValue(raw, previousValue, row) : raw;
    this.cellEdit.emit({
      rowIndex: session.rowIndex,
      columnId: column.id,
      row,
      previousValue,
      nextValue,
    });
    return true;
  }

  /** Cancels any active inline cell edit without emitting `cellEdit`. */
  cancelEdit(): void {
    this.editingCell.set(null);
    this.editDraft.set('');
  }

  /** Handles keyboard navigation, `Alt+ArrowLeft/Right` column resize, and `Enter`/`Escape` editing. */
  handleKeyDown(event: NativeGridKeyboardEventLike | null | undefined): void {
    if (!event?.key) {
      return;
    }

    const ordered = this.orderedColumns();
    const rows = this.displayRows();
    if (ordered.length === 0 || rows.length === 0) {
      return;
    }

    if (event.altKey && (event.key === 'ArrowLeft' || event.key === 'ArrowRight')) {
      const current = this.activeCell() ?? { rowIndex: 0, columnIndex: 0 };
      const col = ordered[current.columnIndex];
      if (col) {
        const delta =
          event.key === 'ArrowRight' ? KEYBOARD_COLUMN_RESIZE_STEP : -KEYBOARD_COLUMN_RESIZE_STEP;
        this.nudgeColumnWidth(col.id, delta);
        event.preventDefault?.();
      }
      return;
    }

    const editing = this.editingCell();
    if (event.key === 'Escape' && editing) {
      this.cancelEdit();
      event.preventDefault?.();
      return;
    }
    if (event.key === 'Enter' && editing) {
      this.commitEdit();
      event.preventDefault?.();
      return;
    }

    const actionMap: Record<string, NativeGridKeyboardNavAction> = {
      ArrowUp: 'move-up',
      ArrowDown: 'move-down',
      ArrowLeft: 'move-left',
      ArrowRight: 'move-right',
      PageUp: 'page-up',
      PageDown: 'page-down',
      Home: 'home',
      End: 'end',
      Enter: 'start-edit',
    };

    const action = actionMap[event.key];
    if (!action) {
      return;
    }

    if (action === 'start-edit') {
      const coord = this.activeCell() ?? { rowIndex: 0, columnIndex: 0 };
      const col = ordered[coord.columnIndex];
      if (col?.editable) {
        this.startEdit(coord.rowIndex, col.id);
      } else {
        const row = rows[coord.rowIndex];
        if (row !== undefined) {
          this.rowActivated.emit({ rowIndex: coord.rowIndex, row });
        }
      }
      event.preventDefault?.();
      return;
    }

    const pageSize = Math.max(
      1,
      Math.floor(this.effectiveHeight() / Math.max(1, this.rowHeight())),
    );
    const nextCoord = computeNextCellCoord(
      this.activeCell(),
      action,
      rows.length,
      ordered.length,
      pageSize,
    );
    if (nextCoord) {
      this.activeCell.set(nextCoord);
      this.activeCellChange.emit(nextCoord);
      if (
        nextCoord.rowIndex < this.range().startIndex ||
        nextCoord.rowIndex >= this.range().endIndex
      ) {
        this.scrollToRow(nextCoord.rowIndex);
      }
      event.preventDefault?.();
    }
  }

  onNativeScroll(event: unknown): void {
    if (!event || typeof event !== 'object') {
      return;
    }
    const obj = event as Record<string, unknown>;
    const target =
      obj['target'] && typeof obj['target'] === 'object'
        ? (obj['target'] as Record<string, unknown>)
        : undefined;
    const top = typeof obj['scrollTop'] === 'number' ? obj['scrollTop'] : target?.['scrollTop'];
    if (typeof top === 'number' && Number.isFinite(top)) {
      this.scrollTop.set(Math.max(0, top));
    }
    const height =
      typeof obj['clientHeight'] === 'number' ? obj['clientHeight'] : target?.['clientHeight'];
    if (typeof height === 'number' && Number.isFinite(height) && height > 0) {
      this.measuredHeight.set(height);
    }
  }

  headerLabel(column: NativeGridColumnDef<T>): string {
    const sortEntry = this.effectiveSorting().find((entry) => entry.columnId === column.id);
    if (!sortEntry) {
      return column.header;
    }
    return `${column.header} ${sortEntry.direction === 'asc' ? '↑' : '↓'}`;
  }

  formatCell(row: T, column: NativeGridColumnDef<T>): string {
    return formatGridCellValue(row, column);
  }

  isCellEditing(rowIndex: number, columnId: string): boolean {
    const current = this.editingCell();
    return current !== null && current.rowIndex === rowIndex && current.columnId === columnId;
  }

  onHeaderClick(column: NativeGridColumnDef<T>): void {
    this.toggleSort(column.id);
  }

  onCellClicked(rowIndex: number, columnIndex: number, column: NativeGridColumnDef<T>): void {
    this.selectCell(rowIndex, columnIndex);
    if (column.editable) {
      this.startEdit(rowIndex, column.id);
    }
  }
}

/** Directive tuple for standalone imports of `<ng-data-grid>`. */
export const NATIVE_GRID_DIRECTIVES = [NativeDataGridComponent] as const;
