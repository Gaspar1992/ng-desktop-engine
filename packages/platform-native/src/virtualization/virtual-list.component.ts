import { NgTemplateOutlet } from '@angular/common';
import {
  Component,
  computed,
  contentChild,
  effect,
  ElementRef,
  inject,
  input,
  output,
  Renderer2,
  signal,
  TemplateRef,
  viewChild,
} from '@angular/core';
import {
  NativeContainerDirective,
  NativeElementDirective,
  NativeListDirective,
  NativeTextWidgetDirective,
} from '../directives/native-directives';
import { NativeElementNode } from '../renderer/native-element';
import {
  computeVariableVirtualSliceRange,
  computeVirtualSliceRange,
  VirtualHeightStore,
  type VirtualSliceRange,
} from './virtual-layout';

export { computeVirtualSliceRange, type VirtualSliceRange } from './virtual-layout';

/** Template context provided to each rendered item row in `<ng-virtual-list>`. */
export interface NativeVirtualItemContext<T> {
  $implicit: T;
  index: number;
}

/** Internal materialized slice entry paired with its stable tracking key. */
export interface NativeVirtualListEntry<T> {
  item: T;
  index: number;
  key: unknown;
}

/** Payload emitted when a row inside `<ng-virtual-list>` is activated natively. */
export interface NativeVirtualRowActivatedEvent<T> {
  index: number;
  item: T;
}

/**
 * Virtualized native desktop list component rendering only the visible viewport slice + overscan
 * inside an `<ng-scroll>` + `<ng-list>` hierarchy to keep native widget counts bounded at scale.
 * Supports fixed row heights as well as O(log n) Fenwick-tree variable/measured row heights.
 */
@Component({
  selector: 'ng-virtual-list',
  imports: [
    NgTemplateOutlet,
    NativeElementDirective,
    NativeContainerDirective,
    NativeListDirective,
    NativeTextWidgetDirective,
  ],
  template: `
    <ng-scroll
      #scrollHost
      [hexpand]="true"
      [vexpand]="true"
      [min-height]="viewportHeight()"
      [scroll-to]="scrollToAttr()"
      (scroll)="onNativeScroll($event)"
      (scrollBottom)="scrollBottom.emit()"
    >
      <ng-box orientation="vertical" [spacing]="0" [hexpand]="true">
        @if (range().topSpacerHeight > 0) {
          <ng-box [height]="range().topSpacerHeight"></ng-box>
        }
        @if (items().length === 0) {
          <ng-content select="[ngVirtualEmpty]"></ng-content>
        } @else {
          <ng-list
            [selection-mode]="selectionMode()"
            [show-separators]="showSeparators()"
            (rowActivated)="onRowActivated($event)"
          >
            @for (entry of visibleEntries(); track entry.key) {
              @if (resolvedTemplate(); as tpl) {
                <ng-container
                  [ngTemplateOutlet]="tpl"
                  [ngTemplateOutletContext]="{ $implicit: entry.item, index: entry.index }"
                ></ng-container>
              } @else {
                <ng-label [text]="'' + entry.item"></ng-label>
              }
            }
          </ng-list>
        }
        @if (range().bottomSpacerHeight > 0) {
          <ng-box [height]="range().bottomSpacerHeight"></ng-box>
        }
      </ng-box>
    </ng-scroll>
  `,
})
export class NativeVirtualListComponent<T = unknown> {
  readonly items = input<readonly T[]>([]);
  readonly itemHeight = input<number>(48);
  readonly itemHeightResolver = input<((index: number, item: T) => number) | null>(null);
  readonly viewportHeight = input<number>(480);
  readonly overscan = input<number>(4);
  readonly selectionMode = input<'none' | 'single' | 'browse' | 'multiple'>('single');
  readonly showSeparators = input<boolean>(false);
  readonly trackBy = input<(index: number, item: T) => unknown>((index, _item) => index);
  readonly itemTemplateInput = input<TemplateRef<NativeVirtualItemContext<T>> | null>(null, {
    alias: 'itemTemplate',
  });
  readonly projectedTemplate = contentChild<TemplateRef<NativeVirtualItemContext<T>>>(TemplateRef);

  readonly rangeChange = output<VirtualSliceRange>();
  readonly rowActivated = output<NativeVirtualRowActivatedEvent<T>>();
  readonly scrollBottom = output<void>();

  private readonly renderer = inject(Renderer2);
  private readonly scrollHost = viewChild<ElementRef<NativeElementNode>>('scrollHost');

  readonly scrollTop = signal(0);
  readonly measuredHeight = signal<number | null>(null);
  readonly scrollToAttr = signal<string | undefined>(undefined);

  private readonly heightStore = new VirtualHeightStore<T>({
    defaultHeight: 48,
    lazyTree: true,
  });
  private readonly heightRevision = signal(0);

  readonly resolvedTemplate = computed(
    () => this.itemTemplateInput() ?? this.projectedTemplate() ?? null,
  );
  readonly effectiveHeight = computed(() => this.measuredHeight() ?? this.viewportHeight());

  /** Synchronizes structural list inputs without running on point height measurements. */
  private readonly structuralSync = computed(() => {
    const source = this.items();
    const resolver = this.itemHeightResolver();
    const defaultHeight = Math.max(1, this.itemHeight());
    this.heightStore.sync({
      count: source.length,
      defaultHeight,
      items: source,
      resolver,
    });
    return this.heightStore.revision;
  });

  readonly isVariableHeight = computed(() => {
    this.structuralSync();
    this.heightRevision();
    return this.heightStore.isVariable;
  });

  readonly range = computed<VirtualSliceRange>(() => {
    this.structuralSync();
    this.heightRevision();
    const source = this.items();
    const tree = this.heightStore.tree;
    const effHeight = this.effectiveHeight();

    if (tree === null) {
      return computeVirtualSliceRange(
        source.length,
        this.scrollTop(),
        effHeight,
        this.heightStore.defaultHeight,
        this.overscan(),
      );
    }

    return computeVariableVirtualSliceRange(tree, this.scrollTop(), effHeight, this.overscan());
  });

  readonly visibleEntries = computed<readonly NativeVirtualListEntry<T>[]>(() => {
    const source = this.items();
    const { startIndex, endIndex } = this.range();
    const trackFn = this.trackBy();
    const entries: NativeVirtualListEntry<T>[] = [];
    for (let idx = startIndex; idx < endIndex; idx += 1) {
      const item = source[idx]!;
      entries.push({ item, index: idx, key: trackFn(idx, item) });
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

  /** Records a dynamic measured pixel height for row `index` and updates viewport offsets. */
  measureItemHeight(index: number, height: number): void {
    this.structuralSync();
    if (this.heightStore.measure(index, height)) {
      this.heightRevision.set(this.heightStore.revision);
    }
  }

  /** Clears all dynamically measured height overrides. */
  resetMeasuredHeights(): void {
    this.structuralSync();
    if (this.heightStore.resetMeasurements()) {
      this.heightRevision.set(this.heightStore.revision);
    }
  }

  /** Returns the cumulative Y offset for row `index`. */
  offsetForIndex(index: number): number {
    this.structuralSync();
    this.heightRevision();
    return Math.round(this.heightStore.offsetOf(index));
  }

  /** Scrolls the native viewport to bring row `index` into view. */
  scrollToIndex(index: number): void {
    const y = this.offsetForIndex(index);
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

  onRowActivated(event: unknown): void {
    if (!event || typeof event !== 'object') {
      return;
    }
    const obj = event as Record<string, unknown>;
    const rawIdx =
      typeof obj['value'] === 'number'
        ? obj['value']
        : typeof obj['index'] === 'number'
          ? obj['index']
          : -1;
    const localIdx = Math.floor(rawIdx);
    const entry = this.visibleEntries()[localIdx];
    if (entry) {
      this.rowActivated.emit({ index: entry.index, item: entry.item });
    }
  }
}
