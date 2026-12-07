import { Component, signal, viewChild } from '@angular/core';
import { createNativeTestHarness, provideNativeTesting } from '@ng-desktop/testing';
import { NativeVirtualGridComponent } from '../index';

describe('NativeVirtualGridComponent coverage', () => {
  it('virtualizes 2D items, handles scroll events, and scrolls to index', () => {
    @Component({
      imports: [NativeVirtualGridComponent],
      template: `
        <ng-virtual-grid
          [items]="items()"
          [rowHeight]="40"
          [minColumnWidth]="120"
          [viewportHeight]="200"
          [viewportWidth]="480"
        />
      `,
    })
    class VirtualGridHostComponent {
      readonly grid = viewChild.required<NativeVirtualGridComponent<string>>(
        NativeVirtualGridComponent,
      );
      readonly items = signal(Array.from({ length: 200 }, (_, i) => `Card ${i}`));
    }

    const harness = createNativeTestHarness(VirtualGridHostComponent, {
      providers: [provideNativeTesting()],
    });
    harness.detectChanges();

    const grid = harness.fixture.componentInstance.grid();
    expect(grid.range().totalItems).toBe(200);
    expect(grid.visibleEntries().length).toBeGreaterThan(0);

    grid.onNativeScroll({ scrollTop: 320, clientHeight: 240, clientWidth: 600 });
    harness.detectChanges();
    expect(grid.scrollTop()).toBe(320);

    grid.scrollToIndex(50);
    harness.detectChanges();
    expect(grid.range().startIndex).toBeGreaterThan(0);
  });
});
