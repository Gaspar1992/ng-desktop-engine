import { Component, signal, viewChild } from '@angular/core';
import { FenwickOffsetTree } from '@ng-desktop/platform';
import { createNativeTestHarness, provideNativeTesting } from '@ng-desktop/testing';
import { vi } from 'vitest';
import {
  clampColumnWidth,
  computeNextCellCoord,
  createTanStackTableAdapter,
  NativeDataGridComponent,
  partitionPinnedColumns,
  sortGridRows,
  type NativeGridCellEditEvent,
  type NativeGridColumnDef,
  type NativeGridSortState,
  type TanStackTableLike,
} from './index';

interface GridSampleRow {
  id: number;
  name: string;
  score: number;
  notes?: string;
}

describe('@ng-desktop/grid', () => {
  const baseColumns: NativeGridColumnDef<GridSampleRow>[] = [
    {
      id: 'id',
      header: 'ID',
      accessorKey: 'id',
      width: 80,
      minWidth: 60,
      maxWidth: 180,
      pinned: 'left',
      sortable: true,
    },
    { id: 'name', header: 'Name', accessorKey: 'name', width: 200, sortable: true, editable: true },
    {
      id: 'score',
      header: 'Score',
      accessorKey: 'score',
      width: 110,
      minWidth: 80,
      maxWidth: 240,
      sortable: true,
      editable: true,
      parseValue: (raw) => Number(raw),
    },
    {
      id: 'actions',
      header: 'Actions',
      accessorFn: () => 'Edit',
      width: 90,
      pinned: 'right',
      sortable: false,
    },
  ];

  it('partitions pinned columns, clamps widths, sorts stably, and computes keyboard coordinates', () => {
    const partitioned = partitionPinnedColumns(baseColumns);
    expect(partitioned.left.map((c) => c.id)).toEqual(['id']);
    expect(partitioned.center.map((c) => c.id)).toEqual(['name', 'score']);
    expect(partitioned.right.map((c) => c.id)).toEqual(['actions']);
    expect(partitioned.ordered.map((c) => c.id)).toEqual(['id', 'name', 'score', 'actions']);

    expect(clampColumnWidth(20, { minWidth: 60, maxWidth: 180 })).toBe(60);
    expect(clampColumnWidth(500, { minWidth: 60, maxWidth: 180 })).toBe(180);

    const rows: GridSampleRow[] = [
      { id: 1, name: 'Beta', score: 20 },
      { id: 2, name: 'Alpha', score: 20 },
      { id: 3, name: 'Gamma', score: 50 },
    ];
    const sorted = sortGridRows(rows, baseColumns, [
      { columnId: 'score', direction: 'desc' },
      { columnId: 'name', direction: 'asc' },
    ]);
    expect(sorted.map((r) => r.id)).toEqual([3, 2, 1]);

    expect(computeNextCellCoord({ rowIndex: 1, columnIndex: 1 }, 'move-down', 5, 4)).toEqual({
      rowIndex: 2,
      columnIndex: 1,
    });
    expect(computeNextCellCoord({ rowIndex: 1, columnIndex: 1 }, 'end', 5, 4)).toEqual({
      rowIndex: 1,
      columnIndex: 3,
    });
    expect(computeNextCellCoord({ rowIndex: 15, columnIndex: 2 }, 'page-up', 30, 4, 10)).toEqual({
      rowIndex: 5,
      columnIndex: 2,
    });
  });

  it('adapts a TanStack Table instance via createTanStackTableAdapter()', () => {
    let sortingState = [{ id: 'score', desc: true }];
    let columnSizing: Record<string, number> = { name: 240 };
    let pinnedSide: false | 'left' | 'right' = 'left';

    const table: TanStackTableLike<GridSampleRow> = {
      getVisibleLeafColumns: () => [
        {
          id: 'name',
          columnDef: { header: 'Player Name', accessorKey: 'name', minSize: 100, maxSize: 320 },
          getSize: () => 180,
          getCanSort: () => true,
          getCanResize: () => true,
          getIsPinned: () => pinnedSide,
          toggleSorting: (_desc, _multi) => {
            sortingState = [{ id: 'name', desc: false }];
          },
          pin: (pos) => {
            pinnedSide = pos;
          },
        },
        {
          id: 'score',
          columnDef: { header: 'Score', accessorKey: 'score' },
          getSize: () => 120,
        },
      ],
      getRowModel: () => ({
        rows: [{ id: '0', original: { id: 1, name: 'Ada', score: 99 } }],
      }),
      getState: () => ({ sorting: sortingState, columnSizing }),
      setColumnSizing: (updater) => {
        columnSizing = typeof updater === 'function' ? updater(columnSizing) : updater;
      },
    };

    const bridge = createTanStackTableAdapter(table, {
      columnOverrides: {
        name: { editable: true },
      },
    });

    expect(bridge.columns()[0]).toMatchObject({
      id: 'name',
      header: 'Player Name',
      width: 240,
      pinned: 'left',
      editable: true,
    });
    expect(bridge.sorting()).toEqual([{ columnId: 'score', direction: 'desc' }]);
    expect(bridge.rows()).toHaveLength(1);

    bridge.toggleSort('name', false);
    expect(bridge.sorting()).toEqual([{ columnId: 'name', direction: 'asc' }]);

    bridge.setColumnWidth('score', 165);
    expect(columnSizing['score']).toBe(165);

    bridge.setColumnPin('name', 'right');
    expect(pinnedSide).toBe('right');
  });

  it('virtualizes 10,000 rows with Fenwick heights, sorts, pins, resizes, edits inline, and navigates by keyboard', () => {
    const edits: NativeGridCellEditEvent<GridSampleRow>[] = [];
    const emittedSorts: (readonly NativeGridSortState[])[] = [];

    @Component({
      imports: [NativeDataGridComponent],
      template: `
        <ng-data-grid
          [rows]="rows()"
          [columns]="columns"
          [rowHeight]="32"
          [viewportHeight]="160"
          [overscan]="2"
          (cellEdit)="onEdit($event)"
          (sortChange)="onSort($event)"
        />
      `,
    })
    class GridHostComponent {
      readonly grid =
        viewChild.required<NativeDataGridComponent<GridSampleRow>>(NativeDataGridComponent);
      readonly rows = signal<GridSampleRow[]>(
        Array.from({ length: 10_000 }, (_, i) => ({
          id: i + 1,
          name: `Row ${10_000 - i}`,
          score: (i * 17) % 1000,
        })),
      );
      readonly columns = baseColumns;

      onEdit(event: NativeGridCellEditEvent<GridSampleRow>): void {
        edits.push(event);
      }

      onSort(event: readonly NativeGridSortState[]): void {
        emittedSorts.push(event);
      }
    }

    const harness = createNativeTestHarness(GridHostComponent, {
      providers: [provideNativeTesting()],
    });
    const grid = harness.fixture.componentInstance.grid();

    expect(grid.range().totalItems).toBe(10_000);
    expect(grid.visibleRows().length).toBeLessThan(20);
    expect(harness.queryAllByTag('ng-button').length).toBe(4);

    // Measure row height via FenwickOffsetTree and scroll to row 500
    expect(grid.measureRowHeight(0, 64)).toBe(true);
    expect(grid.offsetForRow(1)).toBe(64);
    grid.scrollToRow(500);
    harness.detectChanges();
    expect(grid.range().startIndex).toBeGreaterThan(490);

    // Sort asc -> desc -> none
    grid.toggleSort('name');
    harness.detectChanges();
    expect(emittedSorts.at(-1)).toEqual([{ columnId: 'name', direction: 'asc' }]);
    expect(grid.displayRows()[0]!.name).toBe('Row 1');

    grid.toggleSort('name');
    harness.detectChanges();
    expect(emittedSorts.at(-1)).toEqual([{ columnId: 'name', direction: 'desc' }]);

    grid.toggleSort('name');
    harness.detectChanges();
    expect(emittedSorts.at(-1)).toEqual([]);

    // Column resize clamping & pinning
    expect(grid.resizeColumn('id', 300)).toBe(180);
    grid.pinColumn('score', 'left');
    expect(grid.partitionedColumns().left.map((c) => c.id)).toEqual(['id', 'score']);

    // Keyboard navigation + Alt+ArrowRight resize + Enter inline edit + commit
    grid.selectCell(0, 2); // 'name' after pinning 'score' left: left=[id, score], center=[name], right=[actions]
    grid.handleKeyDown({ key: 'ArrowDown' });
    expect(grid.activeCell()).toEqual({ rowIndex: 1, columnIndex: 2 });

    grid.handleKeyDown({ key: 'ArrowLeft', altKey: true });
    expect(grid.getColumnWidth('name')).toBe(184);

    grid.handleKeyDown({ key: 'Enter' });
    expect(grid.editingCell()).toEqual({ rowIndex: 1, columnId: 'name' });
    grid.updateEditDraft('Updated Name');
    grid.handleKeyDown({ key: 'Enter' });
    expect(grid.editingCell()).toBeNull();
    expect(edits).toHaveLength(1);
    expect(edits[0]).toMatchObject({
      rowIndex: 1,
      columnId: 'name',
      nextValue: 'Updated Name',
    });

    // Cancel edit with Escape
    expect(grid.startEdit(0, 'score')).toBe(true);
    grid.updateEditDraft('777');
    grid.handleKeyDown({ key: 'Escape' });
    expect(grid.editingCell()).toBeNull();
    expect(edits).toHaveLength(1);

    // Additional keyboard nav, scroll, header/cell click, and pin edge cases
    grid.handleKeyDown({ key: 'PageDown' });
    grid.handleKeyDown({ key: 'PageUp' });
    grid.handleKeyDown({ key: 'End' });
    grid.handleKeyDown({ key: 'Home' });
    grid.onNativeScroll({ scrollTop: 128, clientHeight: 240 });
    expect(grid.scrollTop()).toBe(128);
    grid.onHeaderClick(baseColumns[1]!);
    grid.onCellClicked(0, 1, baseColumns[1]!);
    expect(grid.editingCell()).toEqual({ rowIndex: 0, columnId: 'name' });
    grid.cancelEdit();
    expect(grid.nudgeColumnWidth('unknown', 10)).toBe(140);
    grid.pinColumn('unknown', 'left');
    expect(grid.getColumnPin('unknown')).toBeNull();
  });

  it('supports multiSort, externalSorting, and rowHeightResolver on NativeDataGridComponent', () => {
    @Component({
      imports: [NativeDataGridComponent],
      template: `
        <ng-data-grid
          [rows]="rows()"
          [columns]="columns"
          [multiSort]="true"
          [externalSorting]="true"
          [sorting]="sorting()"
          [rowHeightResolver]="heightFn"
          (sortChange)="sorting.set($event)"
        />
      `,
    })
    class MultiSortGridHost {
      readonly grid =
        viewChild.required<NativeDataGridComponent<GridSampleRow>>(NativeDataGridComponent);
      readonly rows = signal<GridSampleRow[]>([
        { id: 1, name: 'B', score: 10 },
        { id: 2, name: 'A', score: 20 },
      ]);
      readonly sorting = signal<readonly NativeGridSortState[]>([]);
      readonly columns = baseColumns;
      readonly heightFn = (idx: number) => (idx === 0 ? 48 : 32);
    }

    const harness = createNativeTestHarness(MultiSortGridHost, {
      providers: [provideNativeTesting()],
    });
    harness.detectChanges();
    const grid = harness.fixture.componentInstance.grid();

    expect(grid.offsetForRow(1)).toBe(48);
    grid.toggleSort('name', true);
    harness.detectChanges();
    grid.toggleSort('score', true);
    harness.detectChanges();
    expect(harness.fixture.componentInstance.sorting()).toEqual([
      { columnId: 'name', direction: 'asc' },
      { columnId: 'score', direction: 'asc' },
    ]);
    // externalSorting leaves row order untouched
    expect(grid.displayRows()[0]!.id).toBe(1);
    grid.toggleSort('actions'); // sortable: false
    grid.handleKeyDown({});
    grid.handleKeyDown({ key: 'Enter' });
    expect(grid.measureRowHeight(-1, 50)).toBe(false);
    expect(grid.measureRowHeight(0, 48)).toBe(true);
    expect(grid.measureRowHeight(0, 48)).toBe(false);
    expect(grid.startEdit(-1, 'name')).toBe(false);
    expect(grid.commitEdit()).toBe(false);
    grid.updateEditDraft({ value: 'abc' });
    expect(grid.editDraft()).toBe('abc');
    grid.updateEditDraft({ text: 'def' });
    expect(grid.editDraft()).toBe('def');
    harness.fixture.componentInstance.rows.set([]);
    harness.detectChanges();
    grid.selectCell(0, 0);
    expect(grid.activeCell()).toBeNull();
  });

  it('updates NativeDataGridComponent row heights incrementally via setSize without calling reset', () => {
    @Component({
      imports: [NativeDataGridComponent],
      template: `
        <ng-data-grid
          [rows]="rows()"
          [columns]="columns"
          [rowHeight]="36"
          [viewportHeight]="240"
          [overscan]="2"
        />
      `,
    })
    class IncrementalDataGridHost {
      readonly grid =
        viewChild.required<NativeDataGridComponent<GridSampleRow>>(NativeDataGridComponent);
      readonly rows = signal<GridSampleRow[]>(
        Array.from({ length: 2_000 }, (_, i) => ({
          id: i + 1,
          name: `Row ${i + 1}`,
          score: i % 100,
        })),
      );
      readonly columns = baseColumns;
    }

    const harness = createNativeTestHarness(IncrementalDataGridHost, {
      providers: [provideNativeTesting()],
    });
    harness.detectChanges();
    const grid = harness.fixture.componentInstance.grid();

    const resetSpy = vi.spyOn(FenwickOffsetTree.prototype, 'reset');
    const setSizeSpy = vi.spyOn(FenwickOffsetTree.prototype, 'setSize');
    try {
      // Measuring 20 visible rows must invoke setSize and never reset
      for (let i = 0; i < 20; i += 1) {
        expect(grid.measureRowHeight(i, 48 + i)).toBe(true);
      }
      harness.detectChanges();
      expect(resetSpy).toHaveBeenCalledTimes(0);
      expect(setSizeSpy).toHaveBeenCalledTimes(20);
      expect(grid.offsetForRow(1)).toBe(48);
      expect(grid.offsetForRow(2)).toBe(97);
      expect(grid.visibleRows()[0]!.height).toBe(48);

      // Sorting changes displayRows reference and triggers a single structural reset
      grid.toggleSort('name');
      harness.detectChanges();
      expect(resetSpy).toHaveBeenCalledTimes(1);
    } finally {
      resetSpy.mockRestore();
      setSizeSpy.mockRestore();
    }
  });
});
