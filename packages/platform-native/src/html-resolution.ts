/**
 * Declarative Rule-Table / Registry for mapping standard HTML elements, `<input type="...">`
 * variants, and CSS container traits (`display: grid`, `overflow: auto`) into native desktop
 * widget primitives.
 */
export interface HtmlElementDescriptor {
  tag: string;
  type?: string | null;
  style?: string | null;
  display?: string | null;
  overflow?: string | null;
}

export interface HtmlTagRule {
  readonly name: string;
  resolve(desc: HtmlElementDescriptor): string | null;
}

export const HTML_CONTAINER_TAGS: ReadonlySet<string> = new Set([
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

/**
 * 1:1 mapping from standard HTML elements to native desktop widget primitives.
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

export const DEFAULT_HTML_TAG_RULES: readonly HtmlTagRule[] = [
  {
    name: 'input-type',
    resolve(desc) {
      if (desc.tag.trim().toLowerCase() !== 'input') {
        return null;
      }
      if (desc.type === undefined || desc.type === null) {
        return null;
      }
      return resolveHtmlInputNativeTag(desc.type);
    },
  },
  {
    name: 'css-container-promotion',
    resolve(desc) {
      const lower = desc.tag.trim().toLowerCase();
      if (!HTML_CONTAINER_TAGS.has(lower)) {
        return null;
      }
      const display = desc.display?.trim().toLowerCase();
      if (display === 'grid' || display === 'inline-grid') {
        return 'ng-grid';
      }
      const overflow = desc.overflow?.trim().toLowerCase();
      if (overflow === 'auto' || overflow === 'scroll') {
        return 'ng-scroll';
      }
      if (typeof desc.style === 'string') {
        if (/display\s*:\s*(inline-)?grid/i.test(desc.style)) {
          return 'ng-grid';
        }
        if (/overflow(-[xy])?\s*:\s*(auto|scroll)/i.test(desc.style)) {
          return 'ng-scroll';
        }
      }
      return null;
    },
  },
  {
    name: 'static-html-map',
    resolve(desc) {
      return HTML_TO_NATIVE_TAG[desc.tag.trim().toLowerCase()] ?? null;
    },
  },
];

/**
 * Ordered rule registry resolving HTML descriptors to native widget tags.
 * Custom rules registered via `register()` take precedence over built-in defaults.
 */
export class HtmlTagResolver {
  private readonly rules: HtmlTagRule[];

  constructor(rules: readonly HtmlTagRule[] = DEFAULT_HTML_TAG_RULES) {
    this.rules = [...rules];
  }

  register(rule: HtmlTagRule): this {
    this.rules.unshift(rule);
    return this;
  }

  resolve(desc: HtmlElementDescriptor): string | null {
    for (const rule of this.rules) {
      const resolved = rule.resolve(desc);
      if (resolved !== null) {
        return resolved;
      }
    }
    return null;
  }
}

export const defaultHtmlTagResolver = new HtmlTagResolver();
