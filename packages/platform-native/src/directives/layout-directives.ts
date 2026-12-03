import { computed, Directive, input } from '@angular/core';
import {
  bindSignalInputs,
  isTruthyDisabledInput,
  type NativeAttrInput,
  type NativeBoolInput,
  type NativeNumberInput,
} from './directive-binding';

/**
 * Common layout, visibility, accessibility, and interaction directive covering all native desktop
 * widget elements (`<ng-*>`, `<gtk-*>`, `<adw-*>`).
 */
@Directive({
  selector:
    'ng-window,adw-window,ng-dialog,gtk-dialog,adw-dialog,ng-header-bar,adw-header-bar,gtk-header-bar,ng-scroll,gtk-scrolled-window,ng-box,gtk-box,ng-grid,gtk-grid,ng-separator,gtk-separator,ng-button,gtk-button,ng-label,gtk-label,ng-entry,gtk-entry,ng-switch,gtk-switch,ng-checkbox,ng-check,ng-check-button,gtk-check-button,ng-slider,ng-scale,gtk-scale,ng-select,ng-dropdown,gtk-dropdown,gtk-drop-down,ng-image,adw-image,gtk-picture,ng-picture,ng-level-bar,gtk-level-bar,ng-flow,ng-flow-box,gtk-flow-box,ng-spinner,gtk-spinner,ng-progress-bar,gtk-progress-bar,ng-paned,gtk-paned,ng-stack,gtk-stack,adw-navigation-view,ng-expander,gtk-expander,ng-text-view,gtk-text-view,ng-password-entry,gtk-password-entry,ng-spin-button,gtk-spin-button,ng-search-entry,gtk-search-entry,ng-clamp,adw-clamp,ng-list,ng-table,gtk-list-box,gtk-list-view,ng-popover,gtk-popover,ng-menu,ng-canvas,gtk-drawing-area,adw-entry-row,adw-password-entry-row,adw-switch-row,adw-combo-row,adw-spin-row',
})
export class NativeElementDirective {
  readonly hexpand = input<NativeBoolInput>();
  readonly vexpand = input<NativeBoolInput>();
  readonly halign = input<NativeAttrInput>();
  readonly valign = input<NativeAttrInput>();
  readonly width = input<NativeNumberInput>();
  readonly height = input<NativeNumberInput>();
  readonly minWidth = input<NativeNumberInput>(undefined, { alias: 'min-width' });
  readonly minHeight = input<NativeNumberInput>(undefined, { alias: 'min-height' });
  readonly margin = input<NativeNumberInput>();
  readonly marginTop = input<NativeNumberInput>(undefined, { alias: 'margin-top' });
  readonly marginBottom = input<NativeNumberInput>(undefined, { alias: 'margin-bottom' });
  readonly marginStart = input<NativeNumberInput>(undefined, { alias: 'margin-start' });
  readonly marginEnd = input<NativeNumberInput>(undefined, { alias: 'margin-end' });
  readonly visible = input<NativeBoolInput>();
  readonly sensitive = input<NativeBoolInput>();
  readonly disabled = input<NativeBoolInput>();
  readonly tooltip = input<NativeAttrInput>();
  readonly eventMask = input<NativeAttrInput>(undefined, { alias: 'event-mask' });
  readonly dropTarget = input<NativeBoolInput>(undefined, { alias: 'drop-target' });
  readonly col = input<NativeNumberInput>();
  readonly row = input<NativeNumberInput>();

  private readonly resolvedSensitive = computed<NativeBoolInput>(() => {
    const disabled = this.disabled();
    if (disabled !== undefined) {
      return isTruthyDisabledInput(disabled) ? 'false' : 'true';
    }
    return this.sensitive();
  });

  constructor() {
    bindSignalInputs([
      ['hexpand', this.hexpand],
      ['vexpand', this.vexpand],
      ['halign', this.halign],
      ['valign', this.valign],
      ['width', this.width],
      ['height', this.height],
      ['min-width', this.minWidth],
      ['min-height', this.minHeight],
      ['margin', this.margin],
      ['margin-top', this.marginTop],
      ['margin-bottom', this.marginBottom],
      ['margin-start', this.marginStart],
      ['margin-end', this.marginEnd],
      ['visible', this.visible],
      ['sensitive', this.resolvedSensitive],
      ['tooltip', this.tooltip],
      ['event-mask', this.eventMask],
      ['drop-target', this.dropTarget],
      ['col', this.col],
      ['row', this.row],
    ]);
  }
}

/**
 * Typed directive for top-level native windows, dialogs, and header bars (`<ng-window>`,
 * `<ng-dialog>`, `<ng-header-bar>`).
 */
@Directive({
  selector:
    'ng-window,adw-window,ng-dialog,gtk-dialog,adw-dialog,ng-header-bar,adw-header-bar,gtk-header-bar',
})
export class NativeWindowDirective {
  readonly title = input<NativeAttrInput>();
  readonly subtitle = input<NativeAttrInput>();
  readonly showTitleButtons = input<NativeBoolInput>(undefined, { alias: 'show-title-buttons' });
  readonly icon = input<NativeAttrInput>();
  readonly resizable = input<NativeBoolInput>();
  readonly decorated = input<NativeBoolInput>();
  readonly modal = input<NativeBoolInput>();
  readonly transientForAttr = input<NativeAttrInput>(undefined, { alias: 'transient-for' });
  readonly transientFor = input<NativeAttrInput>();
  readonly preventClose = input<NativeBoolInput>();
  readonly preventCloseAttr = input<NativeBoolInput>(undefined, { alias: 'prevent-close' });
  readonly backdrop = input<NativeAttrInput>();
  readonly theme = input<NativeAttrInput>();

  private readonly resolvedTransientFor = computed(
    () => this.transientFor() ?? this.transientForAttr(),
  );
  private readonly resolvedPreventClose = computed(
    () => this.preventClose() ?? this.preventCloseAttr(),
  );

  constructor() {
    bindSignalInputs([
      ['title', this.title, true],
      ['subtitle', this.subtitle],
      ['show-title-buttons', this.showTitleButtons],
      ['icon', this.icon],
      ['resizable', this.resizable],
      ['decorated', this.decorated],
      ['modal', this.modal],
      ['transient-for', this.resolvedTransientFor],
      ['prevent-close', this.resolvedPreventClose],
      ['backdrop', this.backdrop],
      ['theme', this.theme],
    ]);
  }
}

/**
 * Typed directive for native layout containers, grids, flow boxes, split panes, stacks, clamps,
 * scroll viewports, separators, and expanders.
 */
@Directive({
  selector:
    'ng-box,gtk-box,ng-grid,gtk-grid,ng-flow,ng-flow-box,gtk-flow-box,ng-paned,gtk-paned,ng-scroll,gtk-scrolled-window,ng-stack,gtk-stack,adw-navigation-view,ng-expander,gtk-expander,ng-clamp,adw-clamp,ng-separator,gtk-separator',
})
export class NativeContainerDirective {
  readonly orientation = input<NativeAttrInput>();
  readonly spacing = input<NativeNumberInput>();
  readonly gap = input<NativeNumberInput>();
  readonly rowSpacing = input<NativeNumberInput>(undefined, { alias: 'row-spacing' });
  readonly columnSpacing = input<NativeNumberInput>(undefined, { alias: 'column-spacing' });
  readonly minChildren = input<NativeNumberInput>(undefined, { alias: 'min-children' });
  readonly maxChildren = input<NativeNumberInput>(undefined, { alias: 'max-children' });
  readonly minPerRow = input<NativeNumberInput>(undefined, { alias: 'min-per-row' });
  readonly maxPerRow = input<NativeNumberInput>(undefined, { alias: 'max-per-row' });
  readonly columns = input<NativeNumberInput>();
  readonly homogeneous = input<NativeBoolInput>();
  readonly position = input<NativeNumberInput>();
  readonly visibleChild = input<NativeAttrInput>(undefined, { alias: 'visible-child' });
  readonly activePage = input<NativeAttrInput>(undefined, { alias: 'active-page' });
  readonly transition = input<NativeAttrInput>();
  readonly transitionType = input<NativeAttrInput>(undefined, { alias: 'transition-type' });
  readonly label = input<NativeAttrInput>();
  readonly title = input<NativeAttrInput>();
  readonly expanded = input<NativeBoolInput>();
  readonly open = input<NativeBoolInput>();
  readonly maxSize = input<NativeNumberInput>(undefined, { alias: 'max-size' });
  readonly maximumSize = input<NativeNumberInput>(undefined, { alias: 'maximum-size' });
  readonly scrollTo = input<NativeAttrInput>(undefined, { alias: 'scroll-to' });
  readonly scrollAnchor = input<NativeAttrInput>(undefined, { alias: 'scroll-anchor' });

  constructor() {
    bindSignalInputs([
      ['orientation', this.orientation],
      ['spacing', this.spacing],
      ['gap', this.gap],
      ['row-spacing', this.rowSpacing],
      ['column-spacing', this.columnSpacing],
      ['min-children', this.minChildren],
      ['max-children', this.maxChildren],
      ['min-per-row', this.minPerRow],
      ['max-per-row', this.maxPerRow],
      ['columns', this.columns],
      ['homogeneous', this.homogeneous],
      ['position', this.position],
      ['visible-child', this.visibleChild],
      ['active-page', this.activePage],
      ['transition', this.transition],
      ['transition-type', this.transitionType],
      ['label', this.label],
      ['title', this.title],
      ['expanded', this.expanded],
      ['open', this.open],
      ['max-size', this.maxSize],
      ['maximum-size', this.maximumSize],
      ['scroll-to', this.scrollTo],
      ['scroll-anchor', this.scrollAnchor],
    ]);
  }
}

/**
 * Typed directive for native virtualized lists and tables (`<ng-list>`, `<ng-table>`).
 */
@Directive({
  selector: 'ng-list,ng-table,gtk-list-box,gtk-list-view',
})
export class NativeListDirective {
  readonly selectionModeAttr = input<NativeAttrInput>(undefined, { alias: 'selection-mode' });
  readonly selectionMode = input<NativeAttrInput>();
  readonly showSeparatorsAttr = input<NativeBoolInput>(undefined, { alias: 'show-separators' });
  readonly showSeparators = input<NativeBoolInput>();
  readonly separators = input<NativeBoolInput>();

  private readonly resolvedSelectionMode = computed(
    () => this.selectionMode() ?? this.selectionModeAttr(),
  );
  private readonly resolvedShowSeparators = computed(
    () => this.showSeparators() ?? this.showSeparatorsAttr(),
  );

  constructor() {
    bindSignalInputs([
      ['selection-mode', this.resolvedSelectionMode],
      ['show-separators', this.resolvedShowSeparators],
      ['separators', this.separators],
    ]);
  }
}

/**
 * Typed directive for native anchored popovers and context menus (`<ng-popover>`, `<ng-menu>`).
 */
@Directive({
  selector: 'ng-popover,gtk-popover,ng-menu',
})
export class NativePopoverDirective {
  readonly open = input<NativeBoolInput>();
  readonly position = input<NativeAttrInput>();
  readonly placement = input<NativeAttrInput>();
  readonly autohide = input<NativeBoolInput>();
  readonly hasArrowAttr = input<NativeBoolInput>(undefined, { alias: 'has-arrow' });
  readonly hasArrow = input<NativeBoolInput>();
  readonly anchor = input<NativeAttrInput>();

  private readonly resolvedHasArrow = computed(() => this.hasArrow() ?? this.hasArrowAttr());

  constructor() {
    bindSignalInputs([
      ['open', this.open],
      ['position', this.position],
      ['placement', this.placement],
      ['autohide', this.autohide],
      ['has-arrow', this.resolvedHasArrow],
      ['anchor', this.anchor],
    ]);
  }
}
