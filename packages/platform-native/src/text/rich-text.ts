import { type NativeElementNode } from '../renderer/native-element';

export type RichTextStyleKind =
  | 'bold'
  | 'italic'
  | 'code'
  | 'underline'
  | 'strike'
  | 'small'
  | 'link'
  | 'span';

/** Backend-neutral inline rich-text IR node extracted from HTML children of a label. */
export type InlineRichNode =
  | { readonly kind: 'text'; readonly value: string }
  | {
      readonly kind: 'styled';
      readonly style: RichTextStyleKind;
      readonly children: readonly InlineRichNode[];
    };

/** Strategy interface formatting neutral [`InlineRichNode`] trees for a target toolkit. */
export interface RichTextFormatter {
  readonly name: string;
  format(nodes: readonly InlineRichNode[]): { text: string; isMarkup: boolean };
}

export const INLINE_RICH_TEXT_TAGS: ReadonlySet<string> = new Set([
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

/** Escapes XML/Pango special characters so dynamic text never corrupts `gtk_label_set_markup`. */
export function escapePangoText(raw: string): string {
  return raw
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;');
}

function mapTagToRichStyle(tag: string): RichTextStyleKind {
  switch (tag) {
    case 'strong':
    case 'b':
      return 'bold';
    case 'em':
    case 'i':
      return 'italic';
    case 'code':
      return 'code';
    case 'u':
      return 'underline';
    case 's':
    case 'del':
      return 'strike';
    case 'small':
      return 'small';
    case 'a':
      return 'link';
    default:
      return 'span';
  }
}

function extractNode(node: NativeElementNode): InlineRichNode | null {
  if (node.isText) {
    return { kind: 'text', value: node.textContent };
  }
  if (node.isComment) {
    return null;
  }
  const children: InlineRichNode[] = [];
  if (node.children.length === 0 && node.textContent) {
    children.push({ kind: 'text', value: node.textContent });
  } else {
    for (const child of node.children) {
      const extracted = extractNode(child);
      if (extracted) {
        children.push(extracted);
      }
    }
  }
  return {
    kind: 'styled',
    style: mapTagToRichStyle(node.sourceTag),
    children,
  };
}

/** Extracts a backend-neutral [`InlineRichNode[]`] IR from a label element's logical children. */
export function extractInlineRichTree(root: NativeElementNode): InlineRichNode[] {
  const nodes: InlineRichNode[] = [];
  for (const child of root.children) {
    const extracted = extractNode(child);
    if (extracted) {
      nodes.push(extracted);
    }
  }
  return nodes;
}

/** Formats neutral [`InlineRichNode`] trees as escaped GTK4/Pango markup. */
export class PangoMarkupFormatter implements RichTextFormatter {
  readonly name = 'pango';

  format(nodes: readonly InlineRichNode[]): { text: string; isMarkup: boolean } {
    const hasMarkup = this.containsStyledMarkup(nodes);
    if (!hasMarkup) {
      return { text: this.collectPlain(nodes), isMarkup: false };
    }
    return { text: this.renderNodes(nodes), isMarkup: true };
  }

  private containsStyledMarkup(nodes: readonly InlineRichNode[]): boolean {
    for (const node of nodes) {
      if (node.kind === 'styled') {
        if (node.style !== 'span' || this.containsStyledMarkup(node.children)) {
          return true;
        }
      }
    }
    return false;
  }

  private collectPlain(nodes: readonly InlineRichNode[]): string {
    return nodes
      .map((node) => (node.kind === 'text' ? node.value : this.collectPlain(node.children)))
      .join('');
  }

  private renderNodes(nodes: readonly InlineRichNode[]): string {
    return nodes
      .map((node) => {
        if (node.kind === 'text') {
          return escapePangoText(node.value);
        }
        const inner = this.renderNodes(node.children);
        switch (node.style) {
          case 'bold':
            return `<b>${inner}</b>`;
          case 'italic':
            return `<i>${inner}</i>`;
          case 'code':
            return `<tt>${inner}</tt>`;
          case 'underline':
            return `<u>${inner}</u>`;
          case 'strike':
            return `<s>${inner}</s>`;
          case 'small':
            return `<small>${inner}</small>`;
          case 'link':
            return `<span underline="single">${inner}</span>`;
          case 'span':
            return inner;
        }
      })
      .join('');
  }
}

/** Formats neutral [`InlineRichNode`] trees as plain text (useful for toolkits without markup). */
export class PlainTextFormatter implements RichTextFormatter {
  readonly name = 'plain';

  format(nodes: readonly InlineRichNode[]): { text: string; isMarkup: boolean } {
    const collect = (list: readonly InlineRichNode[]): string =>
      list.map((node) => (node.kind === 'text' ? node.value : collect(node.children))).join('');
    return { text: collect(nodes), isMarkup: false };
  }
}

export const defaultRichTextFormatter: RichTextFormatter = new PangoMarkupFormatter();

/** Extracts and formats a label element's inline rich-text tree using the active strategy. */
export function formatRichTextNode(
  root: NativeElementNode,
  formatter: RichTextFormatter = defaultRichTextFormatter,
): { text: string; isMarkup: boolean } {
  return formatter.format(extractInlineRichTree(root));
}
