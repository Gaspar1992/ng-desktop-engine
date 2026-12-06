# `@ng-desktop/grid`

Virtualized enterprise native data grid (`<ng-data-grid>`) and **TanStack Table** (`@tanstack/angular-table`) adapter for `@ng-desktop/*` Angular desktop applications.

## Features

- **O(log n) row virtualization** powered by `FenwickOffsetTree` and `computeVariableVirtualSliceRange` from `@ng-desktop/platform`.
- **Multi-column sorting** (`asc` / `desc` / none, single or multi-sort, client-side or `externalSorting`).
- **Column pinning & resizing** (`left` / `center` / `right` pinning, clamped `minWidth` / `maxWidth`, `Alt+Arrow` keyboard resize).
- **Inline cell editing & keyboard navigation** (`ArrowUp`/`Down`/`Left`/`Right`, `PageUp`/`PageDown`, `Home`/`End`, `Enter` to edit/commit, `Escape` to cancel).
- **Zero-dependency TanStack Table adapter** (`createTanStackTableAdapter()`) bridging `@tanstack/angular-table` instances directly to `<ng-data-grid>`.

## Usage

```ts
import { Component, signal } from '@angular/core';
import {
  NativeDataGridComponent,
  type NativeGridColumnDef,
  type NativeGridCellEditEvent,
} from '@ng-desktop/grid';

interface OrderRow {
  id: number;
  customer: string;
  total: number;
}

@Component({
  selector: 'app-orders-grid',
  imports: [NativeDataGridComponent],
  template: `
    <ng-data-grid
      [rows]="rows()"
      [columns]="columns"
      [viewportHeight]="480"
      (cellEdit)="onCellEdit($event)"
    />
  `,
})
export class OrdersGridComponent {
  readonly rows = signal<OrderRow[]>([
    { id: 1, customer: 'Ada Lovelace', total: 420 },
    { id: 2, customer: 'Alan Turing', total: 980 },
  ]);

  readonly columns: NativeGridColumnDef<OrderRow>[] = [
    { id: 'id', header: 'ID', accessorKey: 'id', width: 80, pinned: 'left', sortable: true },
    {
      id: 'customer',
      header: 'Customer',
      accessorKey: 'customer',
      width: 220,
      editable: true,
      sortable: true,
    },
    {
      id: 'total',
      header: 'Total',
      accessorKey: 'total',
      width: 120,
      sortable: true,
      resizable: true,
    },
  ];

  onCellEdit(event: NativeGridCellEditEvent<OrderRow>): void {
    this.rows.update((items) =>
      items.map((item, idx) =>
        idx === event.rowIndex ? { ...item, [event.columnId]: event.nextValue } : item,
      ),
    );
  }
}
```
