import {
  DEFAULT_HTML_TAG_RULES,
  defaultHtmlTagResolver,
  HTML_CONTAINER_TAGS,
  HTML_TO_NATIVE_TAG,
  type HtmlElementDescriptor,
  type HtmlTagRule,
  HtmlTagResolver,
  resolveHtmlInputNativeTag,
} from './html-resolution';
import { NativeElementNode } from './native-element';
import {
  defaultRichTextFormatter,
  escapePangoText,
  extractInlineRichTree,
  formatRichTextNode,
  INLINE_RICH_TEXT_TAGS,
  type InlineRichNode,
  PangoMarkupFormatter,
  PlainTextFormatter,
  type RichTextFormatter,
  type RichTextStyleKind,
} from '../text/rich-text';

export {
  DEFAULT_HTML_TAG_RULES,
  defaultHtmlTagResolver,
  defaultRichTextFormatter,
  escapePangoText,
  extractInlineRichTree,
  formatRichTextNode,
  HTML_CONTAINER_TAGS,
  HTML_TO_NATIVE_TAG,
  type HtmlElementDescriptor,
  type HtmlTagRule,
  HtmlTagResolver,
  INLINE_RICH_TEXT_TAGS,
  type InlineRichNode,
  PangoMarkupFormatter,
  PlainTextFormatter,
  resolveHtmlInputNativeTag,
  type RichTextFormatter,
  type RichTextStyleKind,
};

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
    case 'compositionstart':
      return ['compositionstart'];
    case 'compositionupdate':
      return ['compositionupdate'];
    case 'compositionend':
      return ['compositionend'];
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
    if (parsed) {
      normalized = { type: eventName, ...parsed };
    } else if (eventName === 'canvas-resize') {
      const match = /^(\d+)x(\d+)$/.exec(rawPayload.trim());
      if (match) {
        const width = Number(match[1]);
        const height = Number(match[2]);
        normalized = {
          type: eventName,
          width,
          height,
          detail: { width, height },
          value: rawPayload,
        };
      } else {
        normalized = { type: eventName, value: rawPayload };
      }
    } else {
      normalized = { type: eventName, value: rawPayload };
    }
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
  htmlTagResolver?: HtmlTagResolver;
  richTextFormatter?: RichTextFormatter;
}

export interface VirtualListenerRegistration {
  nativeEvents: string[];
  eventName: string;
  callback: (event: unknown) => boolean | void;
  attachedRealIds: Set<string>;
  activeUnsubs: Set<() => void>;
  disposed: boolean;
}
