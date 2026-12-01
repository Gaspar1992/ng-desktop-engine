export type {
  NativeAttrInput,
  NativeBoolInput,
  NativeNumberInput,
} from './directives/directive-binding';
export {
  NativeContainerDirective,
  NativeElementDirective,
  NativeListDirective,
  NativePopoverDirective,
  NativeWindowDirective,
} from './directives/layout-directives';
export {
  NativeInputWidgetDirective,
  NativeMediaAndMeterDirective,
  NativeNumericRangeDirective,
  NativeTextWidgetDirective,
} from './directives/widget-directives';

import {
  NativeContainerDirective,
  NativeElementDirective,
  NativeListDirective,
  NativePopoverDirective,
  NativeWindowDirective,
} from './directives/layout-directives';
import {
  NativeInputWidgetDirective,
  NativeMediaAndMeterDirective,
  NativeNumericRangeDirective,
  NativeTextWidgetDirective,
} from './directives/widget-directives';

/**
 * Convenience directive bundle enabling typed bindings on `<ng-*>`, `<gtk-*>`, and `<adw-*>` tags
 * in standalone Angular components without `CUSTOM_ELEMENTS_SCHEMA`.
 */
export const NATIVE_UI_DIRECTIVES = [
  NativeElementDirective,
  NativeWindowDirective,
  NativeContainerDirective,
  NativeTextWidgetDirective,
  NativeMediaAndMeterDirective,
  NativeInputWidgetDirective,
  NativeNumericRangeDirective,
  NativeListDirective,
  NativePopoverDirective,
] as const;
