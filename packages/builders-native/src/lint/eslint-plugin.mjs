import {
  BROWSER_ONLY_GLOBALS,
  UNSUPPORTED_ANCHOR_TARGET_BLANK,
  UNSUPPORTED_HTML_ATTRS,
  UNSUPPORTED_HTML_TAGS,
  UNSUPPORTED_INPUT_TYPES,
  formatBrowserGlobalMessage,
  formatUnsupportedAttrMessage,
  formatUnsupportedTagMessage,
  scanHtmlTemplateForIssues,
} from './native-lint-rules.mjs';

const BARE_CALL_GLOBALS = new Set(['alert', 'confirm', 'prompt']);
const BARE_IDENT_GLOBALS = new Set(['localStorage', 'sessionStorage']);

function getPropertyName(node) {
  if (!node) return null;
  if (!node.computed && node.property?.type === 'Identifier') {
    return node.property.name;
  }
  if (
    node.computed &&
    node.property?.type === 'Literal' &&
    typeof node.property.value === 'string'
  ) {
    return node.property.value;
  }
  return null;
}

function getDecoratorName(decorator) {
  const expr = decorator?.expression;
  if (!expr) return null;
  if (expr.type === 'CallExpression') {
    if (expr.callee?.type === 'Identifier') return expr.callee.name;
    if (expr.callee?.type === 'MemberExpression' && expr.callee.property?.type === 'Identifier') {
      return expr.callee.property.name;
    }
  }
  return null;
}

function extractInlineTemplateInfo(decorator) {
  if (getDecoratorName(decorator) !== 'Component') return null;
  const arg = decorator.expression?.arguments?.[0];
  if (!arg || arg.type !== 'ObjectExpression') return null;

  for (const prop of arg.properties ?? []) {
    if (prop.type !== 'Property') continue;
    const keyName =
      !prop.computed && prop.key?.type === 'Identifier'
        ? prop.key.name
        : prop.key?.type === 'Literal'
          ? prop.key.value
          : null;
    if (keyName !== 'template') continue;

    const val = prop.value;
    if (!val) return null;
    if (val.type === 'Literal' && typeof val.value === 'string') {
      return { node: val, text: val.value };
    }
    if (val.type === 'TemplateLiteral') {
      const text = (val.quasis ?? []).map((q) => q.value?.raw ?? q.value?.cooked ?? '').join(' ');
      return { node: val, text };
    }
  }
  return null;
}

function isNonReferenceIdentifier(node) {
  const parent = node.parent;
  if (!parent) return false;

  if (parent.type === 'MemberExpression' && parent.property === node && !parent.computed) {
    return true;
  }
  if (parent.type === 'Property' && parent.key === node && !parent.computed) {
    return true;
  }
  if (
    (parent.type === 'MethodDefinition' || parent.type === 'PropertyDefinition') &&
    parent.key === node &&
    !parent.computed
  ) {
    return true;
  }
  if (
    (parent.type === 'VariableDeclarator' ||
      parent.type === 'FunctionDeclaration' ||
      parent.type === 'ClassDeclaration') &&
    parent.id === node
  ) {
    return true;
  }
  if (
    parent.type === 'ImportSpecifier' ||
    parent.type === 'ImportDefaultSpecifier' ||
    parent.type === 'ImportNamespaceSpecifier' ||
    parent.type === 'TSTypeReference' ||
    parent.type === 'TSPropertySignature' ||
    parent.type === 'TSMethodSignature'
  ) {
    return true;
  }
  return false;
}

function createInlineTemplateRule(issueKind) {
  return {
    meta: {
      type: 'problem',
      docs: {
        description:
          issueKind === 'tag'
            ? 'Disallow unsupported HTML tags in native desktop Angular templates.'
            : 'Disallow unsupported HTML attributes and input types in native desktop Angular templates.',
      },
      schema: [],
    },
    create(context) {
      function visitElement(node) {
        const cleanName = String(node.name ?? '').replace(/^:[^:]+:/, '');
        const tagLower = cleanName.toLowerCase();
        if (issueKind === 'tag') {
          const info = UNSUPPORTED_HTML_TAGS[tagLower];
          if (info) {
            context.report({
              node,
              message: formatUnsupportedTagMessage(cleanName, info),
            });
          }
          return;
        }

        for (const attr of node.attributes ?? []) {
          const attrLower = String(attr.name ?? '').toLowerCase();
          const info = UNSUPPORTED_HTML_ATTRS[attrLower];
          if (info) {
            context.report({
              node: attr,
              message: formatUnsupportedAttrMessage(attr.name, info),
            });
          }
        }

        for (const input of node.inputs ?? []) {
          const inputLower = String(input.name ?? '').toLowerCase();
          const info = UNSUPPORTED_HTML_ATTRS[inputLower];
          if (info) {
            context.report({
              node: input,
              message: formatUnsupportedAttrMessage(`[${input.name}]`, info),
            });
          }
        }

        if (tagLower === 'input') {
          const typeAttr = (node.attributes ?? []).find(
            (attr) => String(attr.name ?? '').toLowerCase() === 'type',
          );
          if (typeAttr) {
            const typeVal = String(typeAttr.value ?? '')
              .trim()
              .toLowerCase();
            const inputInfo = UNSUPPORTED_INPUT_TYPES[typeVal];
            if (inputInfo) {
              context.report({
                node: typeAttr,
                message: formatUnsupportedAttrMessage(`type="${typeVal}"`, inputInfo),
              });
            }
          }
        }

        if (tagLower === 'a') {
          const targetAttr = (node.attributes ?? []).find(
            (attr) => String(attr.name ?? '').toLowerCase() === 'target',
          );
          if (
            targetAttr &&
            String(targetAttr.value ?? '')
              .trim()
              .toLowerCase() === '_blank'
          ) {
            context.report({
              node: targetAttr,
              message: formatUnsupportedAttrMessage(
                'target="_blank"',
                UNSUPPORTED_ANCHOR_TARGET_BLANK,
              ),
            });
          }
        }
      }

      return {
        Element: visitElement,
        Element$1: visitElement,
        Decorator(node) {
          const info = extractInlineTemplateInfo(node);
          if (!info) return;
          for (const issue of scanHtmlTemplateForIssues(info.text)) {
            if (issue.kind === issueKind) {
              context.report({
                node: info.node,
                message: issue.message,
              });
            }
          }
        },
      };
    },
  };
}

const noUnsupportedHtmlTagRule = createInlineTemplateRule('tag');
const noUnsupportedHtmlAttrRule = createInlineTemplateRule('attr');

const noBrowserOnlyGlobalsRule = {
  meta: {
    type: 'problem',
    docs: {
      description:
        'Disallow browser-only DOM and storage globals in native desktop TypeScript files.',
    },
    schema: [],
  },
  create(context) {
    return {
      MemberExpression(node) {
        if (node.object?.type !== 'Identifier') return;
        const objName = node.object.name;
        const propName = getPropertyName(node);
        if (!propName) return;

        if (objName === 'window' || objName === 'globalThis') {
          const info = BROWSER_ONLY_GLOBALS.BARE_OR_WINDOW_GLOBALS[propName];
          if (info) {
            context.report({
              node,
              message: formatBrowserGlobalMessage(`${objName}.${propName}`, info),
            });
          }
          return;
        }

        if (objName === 'document') {
          const info = BROWSER_ONLY_GLOBALS.DOCUMENT_PROPERTIES[propName];
          if (info) {
            context.report({
              node,
              message: formatBrowserGlobalMessage(`document.${propName}`, info),
            });
          }
        }
      },
      Identifier(node) {
        if (!BARE_IDENT_GLOBALS.has(node.name)) return;
        if (isNonReferenceIdentifier(node)) return;
        const parent = node.parent;
        if (
          parent?.type === 'MemberExpression' &&
          parent.property === node &&
          parent.object?.type === 'Identifier' &&
          (parent.object.name === 'window' || parent.object.name === 'globalThis')
        ) {
          return;
        }
        const info = BROWSER_ONLY_GLOBALS.BARE_OR_WINDOW_GLOBALS[node.name];
        if (info) {
          context.report({
            node,
            message: formatBrowserGlobalMessage(node.name, info),
          });
        }
      },
      CallExpression(node) {
        if (node.callee?.type !== 'Identifier') return;
        if (!BARE_CALL_GLOBALS.has(node.callee.name)) return;
        const info = BROWSER_ONLY_GLOBALS.BARE_OR_WINDOW_GLOBALS[node.callee.name];
        if (info) {
          context.report({
            node,
            message: formatBrowserGlobalMessage(`${node.callee.name}()`, info),
          });
        }
      },
    };
  },
};

export const ngDesktopEslintPlugin = {
  meta: {
    name: 'ng-desktop',
    version: '0.10.0',
  },
  rules: {
    'no-unsupported-html-tag': noUnsupportedHtmlTagRule,
    'no-unsupported-html-attr': noUnsupportedHtmlAttrRule,
    'no-browser-only-globals': noBrowserOnlyGlobalsRule,
  },
  configs: {},
};

export function createNativeEslintConfig({ tsFiles, htmlFiles } = {}) {
  return [
    {
      files: tsFiles ?? ['**/*.ts'],
      plugins: {
        'ng-desktop': ngDesktopEslintPlugin,
      },
      rules: {
        'ng-desktop/no-browser-only-globals': 'error',
      },
    },
    {
      files: htmlFiles ?? ['**/*.html'],
      plugins: {
        'ng-desktop': ngDesktopEslintPlugin,
      },
      rules: {
        'ng-desktop/no-unsupported-html-tag': 'error',
        'ng-desktop/no-unsupported-html-attr': 'error',
      },
    },
  ];
}

ngDesktopEslintPlugin.configs.recommended = createNativeEslintConfig();

export default ngDesktopEslintPlugin;
