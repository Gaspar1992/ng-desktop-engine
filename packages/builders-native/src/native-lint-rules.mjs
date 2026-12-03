/**
 * Shared native capability contract and inline HTML scanner for @ng-desktop
 * ESLint and Oxlint lint rules.
 */

export const UNSUPPORTED_HTML_TAGS = Object.freeze({
  iframe: {
    reason: 'Native desktop views do not embed a browser iframe.',
    replacement:
      'Use `NativeDesktopService.openExternal(url)` from `@ng-desktop/desktop` or compose native Angular components.',
  },
  svg: {
    reason:
      'Inline `<svg>` DOM nodes are not rendered by native desktop toolkits (GTK4/WinUI 3/AppKit).',
    replacement:
      'Use `<ng-icon name="...">` for system icons, `<img src="...">` / `<ng-image>` for image assets, or `<ng-canvas>` for 2D vector drawing.',
  },
  canvas: {
    reason: 'HTML `<canvas>` requires a browser 2D/WebGL context.',
    replacement:
      'Use `<ng-canvas>` from `@ng-desktop/platform` (backed by Cairo / Direct2D / CoreGraphics).',
  },
  video: {
    reason: 'HTML `<video>` requires a browser media element.',
    replacement: 'Use `NativeDesktopService.openExternal(url)` or a native media integration.',
  },
  audio: {
    reason: 'HTML `<audio>` requires a browser media element.',
    replacement: 'Use `NativeDesktopService.openExternal(url)` or a native audio service.',
  },
  object: {
    reason: 'HTML `<object>` embeds are not supported in native desktop toolkits.',
    replacement: 'Use native Angular components or `<ng-image>`.',
  },
  embed: {
    reason: 'HTML `<embed>` embeds are not supported in native desktop toolkits.',
    replacement: 'Use native Angular components or `<ng-image>`.',
  },
});

export const UNSUPPORTED_HTML_ATTRS = Object.freeze({
  innerhtml: {
    reason: 'Raw HTML injection via `[innerHTML]` is not supported in native desktop widgets.',
    replacement:
      'Use Angular interpolation (`{{ text }}`) or supported inline rich-text tags (`<p>`, `<strong>`, `<b>`, `<em>`, `<i>`, `<u>`, `<code>`, `<s>`, `<del>`, `<span>`).',
  },
  outerhtml: {
    reason: 'Raw HTML replacement via `[outerHTML]` is not supported in native desktop widgets.',
    replacement: 'Use Angular templates and native components.',
  },
  contenteditable: {
    reason: 'Browser `contenteditable` is not supported on native desktop labels or containers.',
    replacement: 'Use `<textarea>` or `<ng-text-view>` for multi-line editable text.',
  },
});

export const UNSUPPORTED_INPUT_TYPES = Object.freeze({
  file: {
    reason: 'Browser `<input type="file">` is not supported in native desktop toolkits.',
    replacement:
      'Use `NativeDesktopService.openFileDialog()` or `saveFileDialog()` from `@ng-desktop/desktop`.',
  },
  date: {
    reason:
      'Browser `<input type="date">` date/time pickers are not mapped to a native widget yet.',
    replacement: 'Use `<input type="text">` with validation or a custom native picker component.',
  },
  'datetime-local': {
    reason:
      'Browser `<input type="datetime-local">` date/time pickers are not mapped to a native widget yet.',
    replacement: 'Use `<input type="text">` with validation or a custom native picker component.',
  },
  time: {
    reason:
      'Browser `<input type="time">` date/time pickers are not mapped to a native widget yet.',
    replacement: 'Use `<input type="text">` with validation or a custom native picker component.',
  },
  month: {
    reason:
      'Browser `<input type="month">` date/time pickers are not mapped to a native widget yet.',
    replacement: 'Use `<input type="text">` with validation or a custom native picker component.',
  },
  week: {
    reason:
      'Browser `<input type="week">` date/time pickers are not mapped to a native widget yet.',
    replacement: 'Use `<input type="text">` with validation or a custom native picker component.',
  },
  color: {
    reason: 'Browser `<input type="color">` picker is not mapped to a native widget yet.',
    replacement:
      'Use `<input type="text">` with hex validation or a custom native picker component.',
  },
});

export const UNSUPPORTED_ANCHOR_TARGET_BLANK = Object.freeze({
  reason:
    '`<a target="_blank">` has no effect in native desktop apps; links open via the OS default handler.',
  replacement:
    'Use `<a href="...">` directly or call `NativeDesktopService.openExternal(url)` from `@ng-desktop/desktop`.',
});

const DOCUMENT_DOM_INFO = Object.freeze({
  reason: 'Browser `document.<prop>` DOM APIs are not available in native desktop apps.',
  replacement:
    'Use Angular template bindings, `viewChild()`, or `@ng-desktop/platform` / `@ng-desktop/desktop` services.',
});

export const BROWSER_ONLY_GLOBALS = Object.freeze({
  BARE_OR_WINDOW_GLOBALS: Object.freeze({
    localStorage: {
      reason: 'Browser `localStorage` is not available in native desktop apps.',
      replacement:
        'Use `NativeSecureStorageService` (secrets/tokens) or `NativeSqliteService` / `NativeFsService` from `@ng-desktop/desktop`.',
    },
    sessionStorage: {
      reason: 'Browser `sessionStorage` is not available in native desktop apps.',
      replacement:
        'Use Angular signals/services in memory or `NativeSqliteService` from `@ng-desktop/desktop`.',
    },
    alert: {
      reason: 'Browser `alert()` blocks a web thread and is not available in native desktop apps.',
      replacement:
        'Use `NativeDesktopService.showNotification(...)` or `NativeDesktopService.confirmDialog(...)` from `@ng-desktop/desktop`.',
    },
    confirm: {
      reason: 'Browser `confirm()` is not available in native desktop apps.',
      replacement: 'Use `NativeDesktopService.confirmDialog(...)` from `@ng-desktop/desktop`.',
    },
    prompt: {
      reason: 'Browser `prompt()` is not available in native desktop apps.',
      replacement: 'Use a native `<ng-dialog>` with `<input>` / `<ng-entry>`.',
    },
  }),
  DOCUMENT_PROPERTIES: Object.freeze({
    querySelector: DOCUMENT_DOM_INFO,
    querySelectorAll: DOCUMENT_DOM_INFO,
    getElementById: DOCUMENT_DOM_INFO,
    getElementsByClassName: DOCUMENT_DOM_INFO,
    getElementsByTagName: DOCUMENT_DOM_INFO,
    createElement: DOCUMENT_DOM_INFO,
    createTextNode: DOCUMENT_DOM_INFO,
    cookie: DOCUMENT_DOM_INFO,
    execCommand: DOCUMENT_DOM_INFO,
  }),
});

export function formatUnsupportedTagMessage(tag, info) {
  return `Unsupported native HTML tag <${tag}>: ${info.reason} Use: ${info.replacement}`;
}

export function formatUnsupportedAttrMessage(label, info) {
  return `Unsupported native HTML attribute ${label}: ${info.reason} Use: ${info.replacement}`;
}

export function formatBrowserGlobalMessage(api, info) {
  return `Unsupported browser-only API '${api}': ${info.reason} Use: ${info.replacement}`;
}

const OPENING_TAG_RE = /<([A-Za-z][A-Za-z0-9:-]*)(\s[^>]*)?\/?>/g;
const ATTR_TOKEN_RE = /(\[?contenteditable\]?|\[?innerHTML\]?|\[?outerHTML\]?)(?=\s|=|\/|$)/gi;
const STATIC_TYPE_RE = /\btype\s*=\s*(?:"([^"]*)"|'([^']*)')/i;
const STATIC_TARGET_RE = /\btarget\s*=\s*(?:"([^"]*)"|'([^']*)')/i;

/**
 * Scan an inline HTML template string for unsupported native tags and attributes.
 * Used when linting TypeScript `@Component({ template })` decorators in Oxlint.
 *
 * @param {string} htmlSource
 * @returns {Array<{ kind: 'tag' | 'attr', tag?: string, attr?: string, message: string }>}
 */
export function scanHtmlTemplateForIssues(htmlSource) {
  if (typeof htmlSource !== 'string' || !htmlSource) {
    return [];
  }

  const stripped = htmlSource.replace(/<!--[\s\S]*?-->/g, ' ');
  const issues = [];

  OPENING_TAG_RE.lastIndex = 0;
  let match;
  while ((match = OPENING_TAG_RE.exec(stripped)) !== null) {
    const rawTag = match[1];
    const tagLower = rawTag.toLowerCase();
    const attrsText = match[2] ?? '';

    const tagInfo = UNSUPPORTED_HTML_TAGS[tagLower];
    if (tagInfo) {
      issues.push({
        kind: 'tag',
        tag: rawTag,
        message: formatUnsupportedTagMessage(rawTag, tagInfo),
      });
    }

    if (attrsText) {
      ATTR_TOKEN_RE.lastIndex = 0;
      let attrMatch;
      while ((attrMatch = ATTR_TOKEN_RE.exec(attrsText)) !== null) {
        const rawAttr = attrMatch[1];
        const normalized = rawAttr.replace(/^\[|\]$/g, '').toLowerCase();
        const attrInfo = UNSUPPORTED_HTML_ATTRS[normalized];
        if (attrInfo) {
          issues.push({
            kind: 'attr',
            attr: rawAttr,
            message: formatUnsupportedAttrMessage(rawAttr, attrInfo),
          });
        }
      }

      if (tagLower === 'input') {
        const typeMatch = STATIC_TYPE_RE.exec(attrsText);
        if (typeMatch) {
          const typeVal = (typeMatch[1] ?? typeMatch[2] ?? '').trim().toLowerCase();
          const inputInfo = UNSUPPORTED_INPUT_TYPES[typeVal];
          if (inputInfo) {
            const label = `type="${typeVal}"`;
            issues.push({
              kind: 'attr',
              attr: label,
              message: formatUnsupportedAttrMessage(label, inputInfo),
            });
          }
        }
      }

      if (tagLower === 'a') {
        const targetMatch = STATIC_TARGET_RE.exec(attrsText);
        if (targetMatch) {
          const targetVal = (targetMatch[1] ?? targetMatch[2] ?? '').trim().toLowerCase();
          if (targetVal === '_blank') {
            issues.push({
              kind: 'attr',
              attr: 'target="_blank"',
              message: formatUnsupportedAttrMessage(
                'target="_blank"',
                UNSUPPORTED_ANCHOR_TARGET_BLANK,
              ),
            });
          }
        }
      }
    }
  }

  return issues;
}
