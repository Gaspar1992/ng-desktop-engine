import { computed, Directive, input } from '@angular/core';
import {
  serializeCanvasCommands,
  type CanvasCommandsInput,
  type CanvasRenderMode,
} from '../canvas/canvas-2d';
import { serializeGpuCommands, type GpuCommandsInput } from '../canvas/canvas-gpu';
import {
  bindSignalInputs,
  type NativeAttrInput,
  type NativeBoolInput,
  type NativeNumberInput,
} from './directive-binding';
import { NATIVE_ELEMENT_HOST_DIRECTIVE } from './element-inputs.directive';

/** Granular standalone directive for `<ng-window>` and `<adw-window>`. */
@Directive({
  selector: 'ng-window,adw-window',
  hostDirectives: [NATIVE_ELEMENT_HOST_DIRECTIVE],
})
export class NgWindow {
  readonly title = input<NativeAttrInput>();
  readonly subtitle = input<NativeAttrInput>();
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

/** Granular standalone directive for `<ng-dialog>`, `<gtk-dialog>`, and `<adw-dialog>`. */
@Directive({
  selector: 'ng-dialog,gtk-dialog,adw-dialog',
  hostDirectives: [NATIVE_ELEMENT_HOST_DIRECTIVE],
})
export class NgDialog {
  readonly title = input<NativeAttrInput>();
  readonly subtitle = input<NativeAttrInput>();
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

/** Granular standalone directive for `<ng-header-bar>`, `<adw-header-bar>`, and `<gtk-header-bar>`. */
@Directive({
  selector: 'ng-header-bar,adw-header-bar,gtk-header-bar',
  hostDirectives: [NATIVE_ELEMENT_HOST_DIRECTIVE],
})
export class NgHeaderBar {
  readonly title = input<NativeAttrInput>();
  readonly subtitle = input<NativeAttrInput>();
  readonly showTitleButtons = input<NativeBoolInput>(undefined, { alias: 'show-title-buttons' });

  constructor() {
    bindSignalInputs([
      ['title', this.title, true],
      ['subtitle', this.subtitle],
      ['show-title-buttons', this.showTitleButtons],
    ]);
  }
}

/** Granular standalone directive for `<ng-box>` and `<gtk-box>`. */
@Directive({
  selector: 'ng-box,gtk-box',
  hostDirectives: [NATIVE_ELEMENT_HOST_DIRECTIVE],
})
export class NgBox {
  readonly orientation = input<NativeAttrInput>();
  readonly spacing = input<NativeNumberInput>();
  readonly gap = input<NativeNumberInput>();
  readonly homogeneous = input<NativeBoolInput>();

  constructor() {
    bindSignalInputs([
      ['orientation', this.orientation],
      ['spacing', this.spacing],
      ['gap', this.gap],
      ['homogeneous', this.homogeneous],
    ]);
  }
}

/** Granular standalone directive for `<ng-grid>` and `<gtk-grid>`. */
@Directive({
  selector: 'ng-grid,gtk-grid',
  hostDirectives: [NATIVE_ELEMENT_HOST_DIRECTIVE],
})
export class NgGrid {
  readonly columns = input<NativeNumberInput>();
  readonly rowSpacing = input<NativeNumberInput>(undefined, { alias: 'row-spacing' });
  readonly columnSpacing = input<NativeNumberInput>(undefined, { alias: 'column-spacing' });
  readonly spacing = input<NativeNumberInput>();
  readonly gap = input<NativeNumberInput>();
  readonly homogeneous = input<NativeBoolInput>();

  constructor() {
    bindSignalInputs([
      ['columns', this.columns],
      ['row-spacing', this.rowSpacing],
      ['column-spacing', this.columnSpacing],
      ['spacing', this.spacing],
      ['gap', this.gap],
      ['homogeneous', this.homogeneous],
    ]);
  }
}

/** Granular standalone directive for `<ng-flow>`, `<ng-flow-box>`, and `<gtk-flow-box>`. */
@Directive({
  selector: 'ng-flow,ng-flow-box,gtk-flow-box',
  hostDirectives: [NATIVE_ELEMENT_HOST_DIRECTIVE],
})
export class NgFlow {
  readonly orientation = input<NativeAttrInput>();
  readonly rowSpacing = input<NativeNumberInput>(undefined, { alias: 'row-spacing' });
  readonly columnSpacing = input<NativeNumberInput>(undefined, { alias: 'column-spacing' });
  readonly spacing = input<NativeNumberInput>();
  readonly gap = input<NativeNumberInput>();
  readonly minChildren = input<NativeNumberInput>(undefined, { alias: 'min-children' });
  readonly maxChildren = input<NativeNumberInput>(undefined, { alias: 'max-children' });
  readonly minPerRow = input<NativeNumberInput>(undefined, { alias: 'min-per-row' });
  readonly maxPerRow = input<NativeNumberInput>(undefined, { alias: 'max-per-row' });
  readonly homogeneous = input<NativeBoolInput>();

  constructor() {
    bindSignalInputs([
      ['orientation', this.orientation],
      ['row-spacing', this.rowSpacing],
      ['column-spacing', this.columnSpacing],
      ['spacing', this.spacing],
      ['gap', this.gap],
      ['min-children', this.minChildren],
      ['max-children', this.maxChildren],
      ['min-per-row', this.minPerRow],
      ['max-per-row', this.maxPerRow],
      ['homogeneous', this.homogeneous],
    ]);
  }
}

/** Granular standalone directive for `<ng-paned>` and `<gtk-paned>`. */
@Directive({
  selector: 'ng-paned,gtk-paned',
  hostDirectives: [NATIVE_ELEMENT_HOST_DIRECTIVE],
})
export class NgPaned {
  readonly orientation = input<NativeAttrInput>();
  readonly position = input<NativeNumberInput>();

  constructor() {
    bindSignalInputs([
      ['orientation', this.orientation],
      ['position', this.position],
    ]);
  }
}

/** Granular standalone directive for `<ng-scroll>` and `<gtk-scrolled-window>`. */
@Directive({
  selector: 'ng-scroll,gtk-scrolled-window',
  hostDirectives: [NATIVE_ELEMENT_HOST_DIRECTIVE],
})
export class NgScroll {
  readonly scrollTo = input<NativeAttrInput>(undefined, { alias: 'scroll-to' });
  readonly scrollAnchor = input<NativeAttrInput>(undefined, { alias: 'scroll-anchor' });

  constructor() {
    bindSignalInputs([
      ['scroll-to', this.scrollTo],
      ['scroll-anchor', this.scrollAnchor],
    ]);
  }
}

/** Granular standalone directive for `<ng-stack>`, `<gtk-stack>`, and `<adw-navigation-view>`. */
@Directive({
  selector: 'ng-stack,gtk-stack,adw-navigation-view',
  hostDirectives: [NATIVE_ELEMENT_HOST_DIRECTIVE],
})
export class NgStack {
  readonly visibleChild = input<NativeAttrInput>(undefined, { alias: 'visible-child' });
  readonly activePage = input<NativeAttrInput>(undefined, { alias: 'active-page' });
  readonly transition = input<NativeAttrInput>();
  readonly transitionType = input<NativeAttrInput>(undefined, { alias: 'transition-type' });

  constructor() {
    bindSignalInputs([
      ['visible-child', this.visibleChild],
      ['active-page', this.activePage],
      ['transition', this.transition],
      ['transition-type', this.transitionType],
    ]);
  }
}

/** Granular standalone directive for `<ng-expander>` and `<gtk-expander>`. */
@Directive({
  selector: 'ng-expander,gtk-expander',
  hostDirectives: [NATIVE_ELEMENT_HOST_DIRECTIVE],
})
export class NgExpander {
  readonly label = input<NativeAttrInput>();
  readonly title = input<NativeAttrInput>();
  readonly expanded = input<NativeBoolInput>();
  readonly open = input<NativeBoolInput>();

  constructor() {
    bindSignalInputs([
      ['label', this.label],
      ['title', this.title],
      ['expanded', this.expanded],
      ['open', this.open],
    ]);
  }
}

/** Granular standalone directive for `<ng-clamp>` and `<adw-clamp>`. */
@Directive({
  selector: 'ng-clamp,adw-clamp',
  hostDirectives: [NATIVE_ELEMENT_HOST_DIRECTIVE],
})
export class NgClamp {
  readonly maxSize = input<NativeNumberInput>(undefined, { alias: 'max-size' });
  readonly maximumSize = input<NativeNumberInput>(undefined, { alias: 'maximum-size' });

  constructor() {
    bindSignalInputs([
      ['max-size', this.maxSize],
      ['maximum-size', this.maximumSize],
    ]);
  }
}

/** Granular standalone directive for `<ng-separator>` and `<gtk-separator>`. */
@Directive({
  selector: 'ng-separator,gtk-separator',
  hostDirectives: [NATIVE_ELEMENT_HOST_DIRECTIVE],
})
export class NgSeparator {
  readonly orientation = input<NativeAttrInput>();

  constructor() {
    bindSignalInputs([['orientation', this.orientation]]);
  }
}

/** Granular standalone directive for `<ng-list>`, `<ng-table>`, `<gtk-list-box>`, and `<gtk-list-view>`. */
@Directive({
  selector: 'ng-list,ng-table,gtk-list-box,gtk-list-view',
  hostDirectives: [NATIVE_ELEMENT_HOST_DIRECTIVE],
})
export class NgList {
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

/** Granular standalone directive for `<ng-popover>` and `<gtk-popover>`. */
@Directive({
  selector: 'ng-popover,gtk-popover',
  hostDirectives: [NATIVE_ELEMENT_HOST_DIRECTIVE],
})
export class NgPopover {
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

/** Granular standalone directive for `<ng-menu>`. */
@Directive({
  selector: 'ng-menu',
  hostDirectives: [NATIVE_ELEMENT_HOST_DIRECTIVE],
})
export class NgMenu {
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

/** Granular standalone directive for `<ng-button>` and `<gtk-button>`. */
@Directive({
  selector: 'ng-button,gtk-button',
  hostDirectives: [NATIVE_ELEMENT_HOST_DIRECTIVE],
})
export class NgButton {
  readonly label = input<NativeAttrInput>();
  readonly text = input<NativeAttrInput>();

  constructor() {
    bindSignalInputs([
      ['label', this.label, true],
      ['text', this.text, true],
    ]);
  }
}

/** Granular standalone directive for `<ng-label>` and `<gtk-label>`. */
@Directive({
  selector: 'ng-label,gtk-label',
  hostDirectives: [NATIVE_ELEMENT_HOST_DIRECTIVE],
})
export class NgLabel {
  readonly label = input<NativeAttrInput>();
  readonly text = input<NativeAttrInput>();
  readonly wrap = input<NativeBoolInput>();
  readonly selectable = input<NativeBoolInput>();
  readonly ellipsize = input<NativeAttrInput>();

  constructor() {
    bindSignalInputs([
      ['label', this.label, true],
      ['text', this.text, true],
      ['wrap', this.wrap],
      ['selectable', this.selectable],
      ['ellipsize', this.ellipsize],
    ]);
  }
}

/** Granular standalone directive for `<ng-image>`, `<adw-image>`, `<gtk-picture>`, and `<ng-picture>`. */
@Directive({
  selector: 'ng-image,adw-image,gtk-picture,ng-picture',
  hostDirectives: [NATIVE_ELEMENT_HOST_DIRECTIVE],
})
export class NgImage {
  readonly src = input<NativeAttrInput>();
  readonly ngSrc = input<NativeAttrInput>();
  readonly alt = input<NativeAttrInput>();

  constructor() {
    bindSignalInputs([
      ['src', this.src, true],
      ['ngSrc', this.ngSrc, true],
      ['alt', this.alt],
    ]);
  }
}

/** Granular standalone directive for `<ng-level-bar>` and `<gtk-level-bar>`. */
@Directive({
  selector: 'ng-level-bar,gtk-level-bar',
  hostDirectives: [NATIVE_ELEMENT_HOST_DIRECTIVE],
})
export class NgLevelBar {
  readonly value = input<NativeNumberInput>();
  readonly min = input<NativeNumberInput>();
  readonly max = input<NativeNumberInput>();

  constructor() {
    bindSignalInputs([
      ['value', this.value],
      ['min', this.min],
      ['max', this.max],
    ]);
  }
}

/** Granular standalone directive for `<ng-progress-bar>` and `<gtk-progress-bar>`. */
@Directive({
  selector: 'ng-progress-bar,gtk-progress-bar',
  hostDirectives: [NATIVE_ELEMENT_HOST_DIRECTIVE],
})
export class NgProgressBar {
  readonly value = input<NativeNumberInput>();
  readonly min = input<NativeNumberInput>();
  readonly max = input<NativeNumberInput>();
  readonly indeterminate = input<NativeBoolInput>();

  constructor() {
    bindSignalInputs([
      ['value', this.value],
      ['min', this.min],
      ['max', this.max],
      ['indeterminate', this.indeterminate],
    ]);
  }
}

/** Granular standalone directive for `<ng-spinner>` and `<gtk-spinner>`. */
@Directive({
  selector: 'ng-spinner,gtk-spinner',
  hostDirectives: [NATIVE_ELEMENT_HOST_DIRECTIVE],
})
export class NgSpinner {
  readonly active = input<NativeBoolInput>();
  readonly spinning = input<NativeBoolInput>();

  constructor() {
    bindSignalInputs([
      ['active', this.active],
      ['spinning', this.spinning],
    ]);
  }
}

/** Granular standalone directive for `<ng-entry>`, `<gtk-entry>`, and `<adw-entry-row>`. */
@Directive({
  selector: 'ng-entry,gtk-entry,adw-entry-row',
  hostDirectives: [NATIVE_ELEMENT_HOST_DIRECTIVE],
})
export class NgEntry {
  readonly placeholder = input<NativeAttrInput>();
  readonly value = input<NativeAttrInput>();
  readonly text = input<NativeAttrInput>();
  readonly editable = input<NativeBoolInput>();
  readonly monospace = input<NativeBoolInput>();
  readonly label = input<NativeAttrInput>();

  constructor() {
    bindSignalInputs([
      ['placeholder', this.placeholder],
      ['value', this.value],
      ['text', this.text],
      ['editable', this.editable],
      ['monospace', this.monospace],
      ['label', this.label],
    ]);
  }
}

/** Granular standalone directive for `<ng-search-entry>` and `<gtk-search-entry>`. */
@Directive({
  selector: 'ng-search-entry,gtk-search-entry',
  hostDirectives: [NATIVE_ELEMENT_HOST_DIRECTIVE],
})
export class NgSearchEntry {
  readonly placeholder = input<NativeAttrInput>();
  readonly value = input<NativeAttrInput>();
  readonly text = input<NativeAttrInput>();
  readonly editable = input<NativeBoolInput>();

  constructor() {
    bindSignalInputs([
      ['placeholder', this.placeholder],
      ['value', this.value],
      ['text', this.text],
      ['editable', this.editable],
    ]);
  }
}

/** Granular standalone directive for `<ng-password-entry>`, `<gtk-password-entry>`, and `<adw-password-entry-row>`. */
@Directive({
  selector: 'ng-password-entry,gtk-password-entry,adw-password-entry-row',
  hostDirectives: [NATIVE_ELEMENT_HOST_DIRECTIVE],
})
export class NgPasswordEntry {
  readonly placeholder = input<NativeAttrInput>();
  readonly value = input<NativeAttrInput>();
  readonly text = input<NativeAttrInput>();
  readonly editable = input<NativeBoolInput>();
  readonly showPeekIcon = input<NativeBoolInput>(undefined, { alias: 'show-peek-icon' });
  readonly peek = input<NativeBoolInput>();
  readonly label = input<NativeAttrInput>();

  constructor() {
    bindSignalInputs([
      ['placeholder', this.placeholder],
      ['value', this.value],
      ['text', this.text],
      ['editable', this.editable],
      ['show-peek-icon', this.showPeekIcon],
      ['peek', this.peek],
      ['label', this.label],
    ]);
  }
}

/** Granular standalone directive for `<ng-text-view>` and `<gtk-text-view>`. */
@Directive({
  selector: 'ng-text-view,gtk-text-view',
  hostDirectives: [NATIVE_ELEMENT_HOST_DIRECTIVE],
})
export class NgTextView {
  readonly placeholder = input<NativeAttrInput>();
  readonly value = input<NativeAttrInput>();
  readonly text = input<NativeAttrInput>();
  readonly editable = input<NativeBoolInput>();
  readonly monospace = input<NativeBoolInput>();

  constructor() {
    bindSignalInputs([
      ['placeholder', this.placeholder],
      ['value', this.value],
      ['text', this.text],
      ['editable', this.editable],
      ['monospace', this.monospace],
    ]);
  }
}

/** Granular standalone directive for `<ng-switch>`, `<gtk-switch>`, and `<adw-switch-row>`. */
@Directive({
  selector: 'ng-switch,gtk-switch,adw-switch-row',
  hostDirectives: [NATIVE_ELEMENT_HOST_DIRECTIVE],
})
export class NgSwitch {
  readonly active = input<NativeBoolInput>();
  readonly checked = input<NativeBoolInput>();
  readonly label = input<NativeAttrInput>();

  constructor() {
    bindSignalInputs([
      ['active', this.active],
      ['checked', this.checked],
      ['label', this.label],
    ]);
  }
}

/** Granular standalone directive for `<ng-checkbox>`, `<ng-check>`, `<ng-check-button>`, and `<gtk-check-button>`. */
@Directive({
  selector: 'ng-checkbox,ng-check,ng-check-button,gtk-check-button',
  hostDirectives: [NATIVE_ELEMENT_HOST_DIRECTIVE],
})
export class NgCheckbox {
  readonly active = input<NativeBoolInput>();
  readonly checked = input<NativeBoolInput>();
  readonly label = input<NativeAttrInput>();

  constructor() {
    bindSignalInputs([
      ['active', this.active],
      ['checked', this.checked],
      ['label', this.label],
    ]);
  }
}

/** Granular standalone directive for `<ng-select>`, `<ng-dropdown>`, `<gtk-dropdown>`, `<gtk-drop-down>`, and `<adw-combo-row>`. */
@Directive({
  selector: 'ng-select,ng-dropdown,gtk-dropdown,gtk-drop-down,adw-combo-row',
  hostDirectives: [NATIVE_ELEMENT_HOST_DIRECTIVE],
})
export class NgSelect {
  readonly options = input<NativeAttrInput>();
  readonly selected = input<NativeNumberInput>();
  readonly value = input<NativeAttrInput>();
  readonly label = input<NativeAttrInput>();

  constructor() {
    bindSignalInputs([
      ['options', this.options],
      ['selected', this.selected],
      ['value', this.value],
      ['label', this.label],
    ]);
  }
}

/** Granular standalone directive for `<ng-slider>`, `<ng-scale>`, and `<gtk-scale>`. */
@Directive({
  selector: 'ng-slider,ng-scale,gtk-scale',
  hostDirectives: [NATIVE_ELEMENT_HOST_DIRECTIVE],
})
export class NgSlider {
  readonly value = input<NativeNumberInput>();
  readonly min = input<NativeNumberInput>();
  readonly max = input<NativeNumberInput>();
  readonly step = input<NativeNumberInput>();
  readonly label = input<NativeAttrInput>();

  constructor() {
    bindSignalInputs([
      ['value', this.value],
      ['min', this.min],
      ['max', this.max],
      ['step', this.step],
      ['label', this.label],
    ]);
  }
}

/** Granular standalone directive for `<ng-spin-button>`, `<gtk-spin-button>`, and `<adw-spin-row>`. */
@Directive({
  selector: 'ng-spin-button,gtk-spin-button,adw-spin-row',
  hostDirectives: [NATIVE_ELEMENT_HOST_DIRECTIVE],
})
export class NgSpinButton {
  readonly value = input<NativeNumberInput>();
  readonly min = input<NativeNumberInput>();
  readonly max = input<NativeNumberInput>();
  readonly step = input<NativeNumberInput>();
  readonly label = input<NativeAttrInput>();

  constructor() {
    bindSignalInputs([
      ['value', this.value],
      ['min', this.min],
      ['max', this.max],
      ['step', this.step],
      ['label', this.label],
    ]);
  }
}

/** Granular standalone directive for `<ng-canvas>` and `<gtk-drawing-area>`. */
@Directive({
  selector: 'ng-canvas,gtk-drawing-area',
  hostDirectives: [NATIVE_ELEMENT_HOST_DIRECTIVE],
})
export class NgCanvas {
  readonly commands = input<CanvasCommandsInput>();
  readonly gpuCommands = input<GpuCommandsInput>();
  readonly gpuCommandsAttr = input<GpuCommandsInput>(undefined, { alias: 'gpu-commands' });
  readonly fps = input<NativeNumberInput>();
  readonly renderMode = input<CanvasRenderMode>();
  readonly renderModeAttr = input<CanvasRenderMode>(undefined, { alias: 'render-mode' });

  private readonly serializedCommands = computed(() => {
    const val = this.commands();
    return val === undefined ? undefined : serializeCanvasCommands(val);
  });
  private readonly serializedGpuCommands = computed(() => {
    const val = this.gpuCommands() ?? this.gpuCommandsAttr();
    return val === undefined ? undefined : serializeGpuCommands(val);
  });
  private readonly resolvedRenderMode = computed(() => this.renderMode() ?? this.renderModeAttr());

  constructor() {
    bindSignalInputs([
      ['commands', this.serializedCommands],
      ['gpu-commands', this.serializedGpuCommands],
      ['fps', this.fps],
      ['render-mode', this.resolvedRenderMode],
    ]);
  }
}
