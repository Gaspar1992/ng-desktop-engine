import { NativeElementNode } from './native-element';

export const VIRTUAL_ANGULAR_TAGS = new Set([
  'ng-container',
  'ng-template',
  'ng-content',
  'ng-component',
  'ng-virtual-list',
  'ng-virtual-grid',
]);

export const TEXT_BEARING_TAGS = new Set([
  'ng-label',
  'gtk-label',
  'ng-button',
  'gtk-button',
  'ng-window',
  'adw-window',
  'ng-dialog',
  'gtk-dialog',
  'adw-dialog',
  'ng-header-bar',
  'adw-header-bar',
  'gtk-header-bar',
  'ng-check-button',
  'gtk-check-button',
  'ng-expander',
  'gtk-expander',
  'ng-entry',
  'gtk-entry',
  'ng-search-entry',
  'gtk-search-entry',
  'ng-password-entry',
  'gtk-password-entry',
  'ng-text-view',
  'gtk-text-view',
]);

export const TEXT_INPUT_TAGS = new Set([
  'ng-entry',
  'gtk-entry',
  'ng-search-entry',
  'gtk-search-entry',
  'ng-password-entry',
  'gtk-password-entry',
  'ng-text-view',
  'gtk-text-view',
]);

/**
 * 1:1 mapping from standard HTML elements to native desktop widget primitives.
 * Containers map to `ng-box` (1D Flexbox); text elements map to `ng-label`.
 * Angular component selectors (e.g. `app-*`, `router-outlet`, `ng-container`) are omitted
 * so they continue operating as virtual hosts.
 */
export const HTML_TO_NATIVE_TAG: Readonly<Record<string, string>> = {
  div: 'ng-box',
  section: 'ng-box',
  main: 'ng-box',
  article: 'ng-box',
  aside: 'ng-box',
  nav: 'ng-box',
  header: 'ng-box',
  footer: 'ng-box',
  form: 'ng-box',
  ul: 'ng-box',
  ol: 'ng-box',
  li: 'ng-box',
  figure: 'ng-box',
  figcaption: 'ng-box',
  p: 'ng-label',
  span: 'ng-label',
  label: 'ng-label',
  h1: 'ng-label',
  h2: 'ng-label',
  h3: 'ng-label',
  h4: 'ng-label',
  h5: 'ng-label',
  h6: 'ng-label',
  strong: 'ng-label',
  em: 'ng-label',
  small: 'ng-label',
  code: 'ng-label',
  pre: 'ng-label',
  a: 'ng-label',
  button: 'ng-button',
  img: 'ng-image',
  hr: 'ng-separator',
  input: 'ng-entry',
  textarea: 'ng-text-view',
  select: 'ng-select',
  progress: 'ng-progress-bar',
  details: 'ng-expander',
  dialog: 'ng-dialog',
  table: 'ng-list',
  menu: 'ng-popover',
};

/**
 * Resolves an Angular template element tag into a native desktop widget tag (`ng-*`, `gtk-*`,
 * `adw-*`), returning `null` for virtual Angular hosts (`ng-container`, `router-outlet`, `app-*`).
 */
export function resolveNativeTag(tag: string): string | null {
  const lower = tag.trim().toLowerCase();
  if (VIRTUAL_ANGULAR_TAGS.has(lower)) {
    return null;
  }
  if (lower.startsWith('ng-') || lower.startsWith('adw-') || lower.startsWith('gtk-')) {
    return lower;
  }
  return HTML_TO_NATIVE_TAG[lower] ?? null;
}

export function isImageTag(tag: string): boolean {
  return tag === 'ng-image' || tag === 'adw-image' || tag === 'ng-picture' || tag === 'gtk-picture';
}

export function parseHtmlBooleanFlag(value: unknown): boolean {
  if (value === undefined || value === null || value === false || value === 0) {
    return false;
  }
  if (typeof value === 'string') {
    const lower = value.trim().toLowerCase();
    return lower !== 'false' && lower !== '0' && lower !== 'null' && lower !== 'undefined';
  }
  return Boolean(value);
}

export function isInternalAngularAttr(name: string): boolean {
  return name.startsWith('_ngcontent-') || name.startsWith('_nghost-') || name === 'ng-version';
}

export function mapNativeEventNames(eventName: string): string[] {
  switch (eventName) {
    case 'click':
      return ['clicked'];
    case 'dblclick':
    case 'doubleclick':
      return ['dblclick'];
    case 'contextmenu':
    case 'rightclick':
      return ['contextmenu'];
    case 'mousedown':
    case 'pointerdown':
      return ['mousedown'];
    case 'mouseup':
    case 'pointerup':
      return ['mouseup'];
    case 'mouseenter':
    case 'mouseover':
    case 'pointerenter':
      return ['mouseenter'];
    case 'mouseleave':
    case 'mouseout':
    case 'pointerleave':
      return ['mouseleave'];
    case 'mousemove':
    case 'pointermove':
      return ['mousemove'];
    case 'focus':
    case 'focusin':
    case 'windowFocus':
      return ['focus'];
    case 'blur':
    case 'focusout':
    case 'windowBlur':
      return ['blur'];
    case 'keydown':
      return ['keydown'];
    case 'keyup':
      return ['keyup'];
    case 'input':
      return ['input'];
    case 'change':
    case 'valueChange':
      return ['changed', 'value-changed', 'toggled'];
    case 'submit':
    case 'search':
    case 'activate':
      return ['activate'];
    case 'cancel':
    case 'escape':
    case 'stopSearch':
      return ['cancel'];
    case 'scroll':
      return ['scroll'];
    case 'scrollEdge':
    case 'scroll-edge':
      return ['scroll-edge', 'edge-reached'];
    case 'scrollBottom':
    case 'scroll-bottom':
      return ['scroll-bottom'];
    case 'scrollTop':
    case 'scroll-top':
      return ['scroll-top'];
    case 'wheel':
    case 'mousewheel':
      return ['wheel'];
    case 'resize':
    case 'windowResize':
    case 'window-resize':
      return ['resize'];
    case 'maximize':
    case 'windowMaximize':
      return ['maximize'];
    case 'closeRequest':
    case 'close-request':
    case 'beforeunload':
      return ['close-request'];
    case 'rowActivated':
    case 'row-activated':
      return ['row-activated'];
    case 'closed':
    case 'popoverClosed':
    case 'close':
      return ['closed'];
    case 'dragenter':
      return ['dragenter'];
    case 'dragleave':
      return ['dragleave'];
    case 'drop':
    case 'file-drop':
      return ['drop', 'files-dropped'];
    default:
      return [eventName];
  }
}

export function lazyControllerTokenFor(eventName: string): string | null {
  switch (eventName) {
    case 'click':
    case 'dblclick':
    case 'doubleclick':
    case 'mousedown':
    case 'mouseup':
    case 'pointerdown':
    case 'pointerup':
      return 'click';
    case 'contextmenu':
    case 'rightclick':
      return 'contextmenu';
    case 'mouseenter':
    case 'mouseleave':
    case 'mousemove':
    case 'mouseover':
    case 'mouseout':
    case 'pointerenter':
    case 'pointerleave':
    case 'pointermove':
      return 'motion';
    case 'focus':
    case 'blur':
    case 'focusin':
    case 'focusout':
      return 'focus';
    case 'keydown':
    case 'keyup':
      return 'keyboard';
    case 'wheel':
    case 'mousewheel':
      return 'wheel';
    case 'closeRequest':
    case 'close-request':
    case 'beforeunload':
      return 'close-request';
    default:
      return null;
  }
}

function syncTargetFromPayload(
  target: NativeElementNode | undefined,
  parsed: Record<string, unknown>,
): void {
  if (!target) {
    return;
  }
  if (parsed['value'] !== undefined) {
    target.value = String(parsed['value']);
  }
  if (typeof parsed['checked'] === 'boolean') {
    target.checked = parsed['checked'];
  } else if (typeof parsed['active'] === 'boolean') {
    target.checked = parsed['active'];
  }
}

export function normalizeNativeEventPayload(
  eventName: string,
  rawPayload: unknown,
  target?: NativeElementNode,
): unknown {
  const tryParseJson = (raw: unknown): Record<string, unknown> | null => {
    if (typeof raw !== 'string') return null;
    const trimmed = raw.trim();
    if (!trimmed.startsWith('{') || !trimmed.endsWith('}')) return null;
    try {
      const parsed = JSON.parse(trimmed) as unknown;
      return parsed && typeof parsed === 'object' && !Array.isArray(parsed)
        ? (parsed as Record<string, unknown>)
        : null;
    } catch {
      return null;
    }
  };

  let normalized: Record<string, unknown>;
  if (typeof rawPayload === 'string') {
    const parsed = tryParseJson(rawPayload);
    normalized = parsed ? { type: eventName, ...parsed } : { type: eventName, value: rawPayload };
  } else if (typeof rawPayload === 'number' || typeof rawPayload === 'boolean') {
    normalized = { type: eventName, value: rawPayload };
  } else if (rawPayload && typeof rawPayload === 'object' && !Array.isArray(rawPayload)) {
    const obj = rawPayload as Record<string, unknown>;
    const parsed = tryParseJson(obj['value']);
    normalized = parsed ? { type: eventName, ...obj, ...parsed } : { type: eventName, ...obj };
  } else {
    normalized = { type: eventName };
  }

  syncTargetFromPayload(target, normalized);
  if (target && normalized['target'] === undefined) {
    normalized['target'] = target;
  }
  return normalized;
}

export interface NativeRendererHooks {
  onRealElementCreated?: (tag: string, id: string) => void;
  getPrimaryWindowId?: () => string | null;
}

export interface VirtualListenerRegistration {
  nativeEvents: string[];
  eventName: string;
  callback: (event: unknown) => boolean | void;
  attachedRealIds: Set<string>;
  activeUnsubs: Set<() => void>;
  disposed: boolean;
}

export const HTML_CONTAINER_TAGS = new Set([
  'div',
  'section',
  'main',
  'article',
  'aside',
  'nav',
  'header',
  'footer',
  'form',
  'ul',
  'ol',
  'li',
]);

export const INLINE_RICH_TEXT_TAGS = new Set([
  'strong',
  'b',
  'em',
  'i',
  'code',
  'u',
  's',
  'del',
  'small',
  'span',
  'a',
]);

/** Resolves an HTML `<input type="...">` attribute to its native desktop widget primitive. */
export function resolveHtmlInputNativeTag(inputType: string): string {
  switch (inputType.trim().toLowerCase()) {
    case 'checkbox':
      return 'ng-check-button';
    case 'range':
      return 'ng-slider';
    case 'password':
      return 'ng-password-entry';
    case 'search':
      return 'ng-search-entry';
    case 'number':
      return 'ng-spin-button';
    case 'switch':
      return 'ng-switch';
    default:
      return 'ng-entry';
  }
}

/** Escapes XML/Pango special characters so dynamic text never corrupts `gtk_label_set_markup`. */
export function escapePangoText(raw: string): string {
  return raw
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;');
}

function renderInlineRichNode(node: NativeElementNode): { text: string; isMarkup: boolean } {
  if (node.isText) {
    return { text: node.textContent, isMarkup: false };
  }
  if (node.isComment) {
    return { text: '', isMarkup: false };
  }
  let innerText = '';
  let childHasMarkup = false;
  if (node.children.length === 0) {
    innerText = node.textContent;
  } else {
    const parts: string[] = [];
    for (const child of node.children) {
      const rendered = renderInlineRichNode(child);
      if (rendered.isMarkup) {
        childHasMarkup = true;
      }
      parts.push(rendered.text);
    }
    innerText = parts.join('');
  }

  const tag = node.sourceTag;
  const escapedInner = childHasMarkup ? innerText : escapePangoText(innerText);
  switch (tag) {
    case 'strong':
    case 'b':
      return { text: `<b>${escapedInner}</b>`, isMarkup: true };
    case 'em':
    case 'i':
      return { text: `<i>${escapedInner}</i>`, isMarkup: true };
    case 'code':
      return { text: `<tt>${escapedInner}</tt>`, isMarkup: true };
    case 'u':
      return { text: `<u>${escapedInner}</u>`, isMarkup: true };
    case 's':
    case 'del':
      return { text: `<s>${escapedInner}</s>`, isMarkup: true };
    case 'small':
      return { text: `<small>${escapedInner}</small>`, isMarkup: true };
    case 'a':
      return { text: `<span underline="single">${escapedInner}</span>`, isMarkup: true };
    case 'span':
      return { text: childHasMarkup ? innerText : escapedInner, isMarkup: childHasMarkup };
    default:
      return { text: childHasMarkup ? innerText : escapedInner, isMarkup: childHasMarkup };
  }
}

/**
 * Collapses inline rich-text HTML children (`<strong>`, `<em>`, `<code>`, `<a>`, etc.)
 * inside a `ng-label` into Pango markup when formatting tags are present, or plain text otherwise.
 */
export function buildRichTextMarkup(labelNode: NativeElementNode): {
  text: string;
  isMarkup: boolean;
} {
  let hasInlineMarkup = false;
  const rawParts: string[] = [];
  const markupParts: string[] = [];
  for (const child of labelNode.children) {
    if (child.isText) {
      rawParts.push(child.textContent);
      markupParts.push(escapePangoText(child.textContent));
    } else if (!child.isComment) {
      const rendered = renderInlineRichNode(child);
      if (rendered.isMarkup) {
        hasInlineMarkup = true;
        markupParts.push(rendered.text);
      } else {
        rawParts.push(rendered.text);
        markupParts.push(escapePangoText(rendered.text));
      }
    }
  }
  if (!hasInlineMarkup) {
    return { text: rawParts.join(''), isMarkup: false };
  }
  return { text: markupParts.join(''), isMarkup: true };
}
