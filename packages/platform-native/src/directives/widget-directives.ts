import { Directive, input } from '@angular/core';
import {
  bindSignalInputs,
  type NativeAttrInput,
  type NativeBoolInput,
  type NativeNumberInput,
} from './directive-binding';

/**
 * Typed directive for native labels and action buttons (`<ng-label>`, `<ng-button>`).
 */
@Directive({
  selector: 'ng-button,gtk-button,ng-label,gtk-label',
})
export class NativeTextWidgetDirective {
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

/**
 * Typed directive for native images, level bars, progress bars, and spinners.
 */
@Directive({
  selector:
    'ng-image,adw-image,gtk-picture,ng-picture,ng-level-bar,gtk-level-bar,ng-progress-bar,gtk-progress-bar,ng-spinner,gtk-spinner',
})
export class NativeMediaAndMeterDirective {
  readonly src = input<NativeAttrInput>();
  readonly ngSrc = input<NativeAttrInput>();
  readonly alt = input<NativeAttrInput>();
  readonly value = input<NativeNumberInput>();
  readonly min = input<NativeNumberInput>();
  readonly max = input<NativeNumberInput>();
  readonly indeterminate = input<NativeBoolInput>();
  readonly active = input<NativeBoolInput>();
  readonly spinning = input<NativeBoolInput>();

  constructor() {
    bindSignalInputs([
      ['src', this.src, true],
      ['ngSrc', this.ngSrc, true],
      ['alt', this.alt],
      ['value', this.value],
      ['min', this.min],
      ['max', this.max],
      ['indeterminate', this.indeterminate],
      ['active', this.active],
      ['spinning', this.spinning],
    ]);
  }
}

/**
 * Typed directive for native text inputs, switches, checkboxes, sliders, dropdowns, and spin buttons.
 */
@Directive({
  selector:
    'ng-entry,gtk-entry,ng-search-entry,gtk-search-entry,ng-password-entry,gtk-password-entry,ng-text-view,gtk-text-view,ng-switch,gtk-switch,ng-checkbox,ng-check,ng-check-button,gtk-check-button,ng-slider,ng-scale,gtk-scale,ng-spin-button,gtk-spin-button,ng-select,ng-dropdown,gtk-dropdown,gtk-drop-down,adw-entry-row,adw-password-entry-row,adw-switch-row,adw-combo-row,adw-spin-row',
})
export class NativeInputWidgetDirective {
  readonly placeholder = input<NativeAttrInput>();
  readonly value = input<NativeAttrInput>();
  readonly text = input<NativeAttrInput>();
  readonly active = input<NativeBoolInput>();
  readonly checked = input<NativeBoolInput>();
  readonly label = input<NativeAttrInput>();
  readonly options = input<NativeAttrInput>();
  readonly selected = input<NativeNumberInput>();
  readonly editable = input<NativeBoolInput>();
  readonly monospace = input<NativeBoolInput>();
  readonly showPeekIcon = input<NativeBoolInput>(undefined, { alias: 'show-peek-icon' });
  readonly peek = input<NativeBoolInput>();

  constructor() {
    bindSignalInputs([
      ['placeholder', this.placeholder],
      ['value', this.value],
      ['text', this.text],
      ['active', this.active],
      ['checked', this.checked],
      ['label', this.label],
      ['options', this.options],
      ['selected', this.selected],
      ['editable', this.editable],
      ['monospace', this.monospace],
      ['show-peek-icon', this.showPeekIcon],
      ['peek', this.peek],
    ]);
  }
}

/**
 * Typed directive for native numeric range & stepper inputs (`<ng-slider>`, `<ng-spin-button>`),
 * isolating `min`/`max`/`step` away from boolean toggles for Signal Forms type safety.
 */
@Directive({
  selector: 'ng-slider,ng-scale,gtk-scale,ng-spin-button,gtk-spin-button,adw-spin-row',
})
export class NativeNumericRangeDirective {
  readonly min = input<NativeNumberInput>();
  readonly max = input<NativeNumberInput>();
  readonly step = input<NativeNumberInput>();

  constructor() {
    bindSignalInputs([
      ['min', this.min],
      ['max', this.max],
      ['step', this.step],
    ]);
  }
}
