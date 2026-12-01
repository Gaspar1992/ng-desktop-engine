import { effect, ElementRef, inject, Renderer2, Signal } from '@angular/core';

export type NativeAttrInput = string | number | boolean | null | undefined;
export type NativeBoolInput = boolean | string | number | null | undefined;
export type NativeNumberInput = number | string | null | undefined;

interface AttributeStorage {
  attributes?: Map<string, string> | { getNamedItem?: (name: string) => { value: string } | null };
}

function getElementAttribute(el: unknown, name: string): string | undefined {
  if (!el || typeof el !== 'object') {
    return undefined;
  }
  const attrs = (el as AttributeStorage).attributes;
  if (attrs instanceof Map) {
    return attrs.get(name);
  }
  if (attrs && typeof attrs.getNamedItem === 'function') {
    return attrs.getNamedItem(name)?.value;
  }
  return undefined;
}

function setCachedAttribute(el: unknown, name: string, value: string): void {
  if (!el || typeof el !== 'object') {
    return;
  }
  const attrs = (el as AttributeStorage).attributes;
  if (attrs instanceof Map) {
    attrs.set(name, value);
  }
}

function hasElementAttribute(el: unknown, name: string): boolean {
  if (!el || typeof el !== 'object') {
    return false;
  }
  const attrs = (el as AttributeStorage).attributes;
  if (attrs instanceof Map) {
    return attrs.has(name);
  }
  if (attrs && typeof attrs.getNamedItem === 'function') {
    return attrs.getNamedItem(name) !== null;
  }
  return false;
}

function syncNativeAttr(
  renderer: Renderer2,
  el: unknown,
  name: string,
  value: NativeAttrInput,
): void {
  if (value === undefined) {
    return;
  }
  if (value === null) {
    if (hasElementAttribute(el, name)) {
      renderer.removeAttribute(el, name);
    }
    return;
  }
  const strVal = String(value);
  if (getElementAttribute(el, name) === strVal) {
    return;
  }
  renderer.setAttribute(el, name, strVal);
}

function syncNativeProp(
  renderer: Renderer2,
  el: unknown,
  name: string,
  value: NativeAttrInput,
): void {
  if (value === undefined) {
    return;
  }
  const strVal = value === null ? '' : String(value);
  if (getElementAttribute(el, name) === strVal) {
    return;
  }
  setCachedAttribute(el, name, strVal);
  renderer.setProperty(el, name, strVal);
}

export function isTruthyDisabledInput(value: NativeBoolInput): boolean {
  if (value === undefined || value === null || value === false || value === 0) {
    return false;
  }
  if (typeof value === 'string') {
    const lower = value.trim().toLowerCase();
    return lower !== 'false' && lower !== '0' && lower !== 'null' && lower !== 'undefined';
  }
  return Boolean(value);
}

export type SignalBinding = readonly [
  attr: string,
  source: Signal<NativeAttrInput>,
  asProp?: boolean,
];

/**
 * Synchronizes Signal `input()` values to the native renderer without clobbering attributes
 * managed by static template attributes, text interpolation, or `[formField]` directives.
 */
export function bindSignalInputs(bindings: readonly SignalBinding[]): void {
  const renderer = inject(Renderer2);
  const el = inject<ElementRef<unknown>>(ElementRef).nativeElement;
  const boundKeys = new Set<string>();

  effect(() => {
    for (const [name, source, asProp] of bindings) {
      const value = source();
      if (value === undefined) {
        if (boundKeys.has(name)) {
          if (asProp) {
            syncNativeProp(renderer, el, name, null);
          } else {
            syncNativeAttr(renderer, el, name, null);
          }
        }
        continue;
      }
      boundKeys.add(name);
      if (asProp) {
        syncNativeProp(renderer, el, name, value);
      } else {
        syncNativeAttr(renderer, el, name, value);
      }
    }
  });
}
