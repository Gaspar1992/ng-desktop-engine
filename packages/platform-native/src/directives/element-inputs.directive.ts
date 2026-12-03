import { computed, Directive, input } from '@angular/core';
import {
  bindSignalInputs,
  isTruthyDisabledInput,
  type NativeAttrInput,
  type NativeBoolInput,
  type NativeNumberInput,
} from './directive-binding';

/**
 * Selectorless composable host directive providing common layout, visibility, accessibility,
 * and interaction inputs for all granular `Ng*` widget directives via `hostDirectives`.
 */
@Directive()
export class NativeElementInputs {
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

export const NATIVE_ELEMENT_HOST_INPUTS = [
  'hexpand',
  'vexpand',
  'halign',
  'valign',
  'width',
  'height',
  'min-width',
  'min-height',
  'margin',
  'margin-top',
  'margin-bottom',
  'margin-start',
  'margin-end',
  'visible',
  'sensitive',
  'disabled',
  'tooltip',
  'event-mask',
  'drop-target',
  'col',
  'row',
];

export const NATIVE_ELEMENT_HOST_DIRECTIVE = {
  directive: NativeElementInputs,
  inputs: NATIVE_ELEMENT_HOST_INPUTS,
};
