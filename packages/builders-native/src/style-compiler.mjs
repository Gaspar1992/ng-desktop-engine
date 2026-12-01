import postcss from 'postcss';
import { applyDeclaration } from './style-declarations.mjs';

const SIMPLE_CLASS_SELECTOR = /^\.([a-zA-Z0-9_-]+)$/;
const SUPPORTED_PSEUDOS = new Set(['hover', 'focus', 'focus-visible', 'active', 'disabled']);

function createEmptyRule(className, meta = {}) {
  return {
    className,
    background: 'none',
    color: 'none',
    padding: '0',
    spacing: '0',
    borderRadius: null,
    fontSize: null,
    fontWeight: null,
    minWidth: null,
    minHeight: null,
    orientation: null,
    hexpand: null,
    vexpand: null,
    halign: null,
    valign: null,
    minChildren: null,
    maxChildren: null,
    homogeneous: null,
    pseudoClass: meta.pseudoClass ?? null,
    mediaTheme: meta.mediaTheme ?? null,
    mediaMinWidth: meta.mediaMinWidth ?? null,
    mediaMaxWidth: meta.mediaMaxWidth ?? null,
    opacity: null,
    transitionMs: null,
    transitionProp: null,
  };
}

export function buildStyleRuleKey(rule) {
  return [
    rule.className,
    rule.pseudoClass ?? '',
    rule.mediaTheme ?? '',
    rule.mediaMinWidth ?? '',
    rule.mediaMaxWidth ?? '',
  ].join('::');
}

function parseMediaQuery(params, inherited) {
  const next = {
    mediaTheme: inherited.mediaTheme,
    mediaMinWidth: inherited.mediaMinWidth,
    mediaMaxWidth: inherited.mediaMaxWidth,
    unsupported: inherited.unsupported,
  };
  let recognized = false;
  const lower = String(params).toLowerCase();

  const themeMatch = lower.match(/prefers-color-scheme\s*:\s*(light|dark)/);
  if (themeMatch) {
    const requestedTheme = themeMatch[1];
    if (next.mediaTheme && next.mediaTheme !== requestedTheme) {
      next.unsupported = true;
    } else {
      next.mediaTheme = requestedTheme;
    }
    recognized = true;
  }

  const minMatch = lower.match(/min-width\s*:\s*(\d+)px/);
  if (minMatch) {
    const minPx = Number.parseInt(minMatch[1], 10);
    if (Number.isFinite(minPx)) {
      next.mediaMinWidth =
        next.mediaMinWidth === null ? minPx : Math.max(next.mediaMinWidth, minPx);
      recognized = true;
    }
  }

  const maxMatch = lower.match(/max-width\s*:\s*(\d+)px/);
  if (maxMatch) {
    const maxPx = Number.parseInt(maxMatch[1], 10);
    if (Number.isFinite(maxPx)) {
      next.mediaMaxWidth =
        next.mediaMaxWidth === null ? maxPx : Math.min(next.mediaMaxWidth, maxPx);
      recognized = true;
    }
  }

  if (!recognized) {
    next.unsupported = true;
  }
  return next;
}

function resolveInheritedMedia(cssRule) {
  const chain = [];
  let cur = cssRule.parent;
  while (cur && cur.type !== 'root') {
    if (cur.type !== 'atrule') {
      return { mediaTheme: null, mediaMinWidth: null, mediaMaxWidth: null, unsupported: true };
    }
    if (String(cur.name).toLowerCase() !== 'media') {
      return { mediaTheme: null, mediaMinWidth: null, mediaMaxWidth: null, unsupported: true };
    }
    chain.unshift(cur.params);
    cur = cur.parent;
  }
  let ctx = { mediaTheme: null, mediaMinWidth: null, mediaMaxWidth: null, unsupported: false };
  for (const params of chain) {
    ctx = parseMediaQuery(params, ctx);
  }
  return ctx;
}

function isVariableRootSelector(selector) {
  const trimmed = selector.trim();
  if (/^(?::root|html|body|:host)$/i.test(trimmed)) {
    return true;
  }
  return /^(?::host)?\[_nghost-[a-zA-Z0-9_-]+(?:=[^\]]*)?\]$/i.test(trimmed);
}

function parseSelectorTarget(rawSelector) {
  let trimmed = String(rawSelector).trim();
  if (!trimmed) return null;

  let scopeToken = null;
  const ngMatch = trimmed.match(/\[_ng(?:content|host)-([a-zA-Z0-9_-]+)(?:=[^\]]*)?\]/);
  if (ngMatch) {
    scopeToken = ngMatch[1];
  }
  trimmed = trimmed.replace(/\[_ng(?:content|host)-[^\]]+\]/g, '').trim();

  let pseudoClass = null;
  const pseudoMatch = trimmed.match(/^(.*?):([a-zA-Z-]+)$/);
  if (pseudoMatch) {
    const candidate = pseudoMatch[2].toLowerCase();
    if (!SUPPORTED_PSEUDOS.has(candidate)) {
      return null;
    }
    pseudoClass = candidate === 'focus-visible' ? 'focus' : candidate;
    trimmed = pseudoMatch[1].trim();
  }

  if ((trimmed === '' || trimmed === ':host') && scopeToken) {
    return {
      className: `__host__${scopeToken}`,
      pseudoClass,
    };
  }

  const match = trimmed.match(SIMPLE_CLASS_SELECTOR);
  if (!match) return null;

  const baseClass = match[1];
  return {
    className: scopeToken ? `${baseClass}__${scopeToken}` : baseClass,
    pseudoClass,
  };
}

function findMatchingParen(input, openParenIdx) {
  let depth = 1;
  for (let idx = openParenIdx + 1; idx < input.length; idx += 1) {
    if (input[idx] === '(') depth += 1;
    else if (input[idx] === ')') {
      depth -= 1;
      if (depth === 0) return idx;
    }
  }
  return -1;
}

function splitFirstTopLevelComma(inner) {
  let depth = 0;
  for (let idx = 0; idx < inner.length; idx += 1) {
    const ch = inner[idx];
    if (ch === '(') depth += 1;
    else if (ch === ')') depth -= 1;
    else if (ch === ',' && depth === 0) {
      return [inner.slice(0, idx).trim(), inner.slice(idx + 1).trim()];
    }
  }
  return [inner.trim(), null];
}

function resolveCssVariables(rawValue, vars, depth = 0) {
  const input = String(rawValue);
  if (depth >= 8 || !input.includes('var(')) {
    return input;
  }
  let out = '';
  let cursor = 0;
  while (cursor < input.length) {
    const varIdx = input.indexOf('var(', cursor);
    if (varIdx === -1) {
      out += input.slice(cursor);
      break;
    }
    out += input.slice(cursor, varIdx);
    const openIdx = varIdx + 3;
    const closeIdx = findMatchingParen(input, openIdx);
    if (closeIdx === -1) {
      out += input.slice(varIdx);
      break;
    }
    const inner = input.slice(openIdx + 1, closeIdx);
    const [varName, fallback] = splitFirstTopLevelComma(inner);
    if (vars.has(varName)) {
      out += resolveCssVariables(vars.get(varName), vars, depth + 1);
    } else if (fallback !== null) {
      out += resolveCssVariables(fallback, vars, depth + 1);
    } else {
      out += input.slice(varIdx, closeIdx + 1);
    }
    cursor = closeIdx + 1;
  }
  return out.trim();
}

/**
 * Extracts `--var` custom properties from `:root` / `host` rules and `@media (prefers-color-scheme)` blocks.
 */
export function extractCssVariables(
  cssSource,
  from = 'styles.css',
  target = { baseVars: new Map(), lightVars: new Map(), darkVars: new Map() },
) {
  const baseVars = target?.baseVars ?? new Map();
  const lightVars = target?.lightVars ?? new Map();
  const darkVars = target?.darkVars ?? new Map();
  const root = postcss.parse(cssSource, { from });
  root.walkRules((cssRule) => {
    const media = resolveInheritedMedia(cssRule);
    if (media.unsupported) return;
    if (!cssRule.selectors.some(isVariableRootSelector)) return;
    const targetMap =
      media.mediaTheme === 'light' ? lightVars : media.mediaTheme === 'dark' ? darkVars : baseVars;
    cssRule.walkDecls((decl) => {
      if (decl.prop.startsWith('--')) {
        targetMap.set(decl.prop, decl.value.trim());
      }
    });
  });
  return { baseVars, lightVars, darkVars };
}

/**
 * Parses component CSS with the `postcss` AST into the native Style IR, supporting simple
 * class selectors, interactive pseudo-classes, `@media` queries, `--var`/`var()` tokens
 * with automatic light/dark `@media` variant synthesis, `opacity`, `transition`, and
 * Angular `ViewEncapsulation.Emulated` scoping tokens.
 */
export function parseStylesCss(cssSource, from = 'app.css', sharedVars = null) {
  const root = postcss.parse(cssSource, { from });
  const baseVars = new Map(sharedVars?.baseVars ?? []);
  const lightVars = new Map(sharedVars?.lightVars ?? []);
  const darkVars = new Map(sharedVars?.darkVars ?? []);

  extractCssVariables(cssSource, from, { baseVars, lightVars, darkVars });

  const rulesByKey = new Map();
  const upsertRule = (target, media) => {
    const probe = createEmptyRule(target.className, {
      pseudoClass: target.pseudoClass,
      mediaTheme: media.mediaTheme,
      mediaMinWidth: media.mediaMinWidth,
      mediaMaxWidth: media.mediaMaxWidth,
    });
    const key = buildStyleRuleKey(probe);
    const existing = rulesByKey.get(key);
    if (existing) return existing;
    rulesByKey.set(key, probe);
    return probe;
  };

  root.walkRules((cssRule) => {
    const media = resolveInheritedMedia(cssRule);
    if (media.unsupported) return;

    const localVars = new Map();
    const propDecls = [];
    cssRule.walkDecls((decl) => {
      const val = decl.value.trim();
      if (!val) return;
      if (decl.prop.startsWith('--')) {
        localVars.set(decl.prop, val);
      } else {
        propDecls.push([decl.prop, val]);
      }
    });
    if (propDecls.length === 0) return;

    const activeThemeVars =
      media.mediaTheme === 'light' ? lightVars : media.mediaTheme === 'dark' ? darkVars : null;
    const effectiveVars = new Map(baseVars);
    if (activeThemeVars) {
      for (const [k, v] of activeThemeVars) effectiveVars.set(k, v);
    }
    for (const [k, v] of localVars) effectiveVars.set(k, v);

    for (const selector of cssRule.selectors) {
      const target = parseSelectorTarget(selector);
      if (!target) continue;

      const rule = upsertRule(target, media);
      for (const [prop, rawVal] of propDecls) {
        applyDeclaration(rule, prop, resolveCssVariables(rawVal, effectiveVars));
      }

      if (media.mediaTheme === null) {
        for (const [themeName, overrideMap] of [
          ['light', lightVars],
          ['dark', darkVars],
        ]) {
          if (overrideMap.size === 0) continue;
          const themedVars = new Map(effectiveVars);
          for (const [k, v] of overrideMap) themedVars.set(k, v);
          for (const [k, v] of localVars) themedVars.set(k, v);

          const changedDecls = [];
          for (const [prop, rawVal] of propDecls) {
            if (!rawVal.includes('var(')) continue;
            const baseResolved = resolveCssVariables(rawVal, effectiveVars);
            const themedResolved = resolveCssVariables(rawVal, themedVars);
            if (themedResolved !== baseResolved) {
              changedDecls.push([prop, themedResolved]);
            }
          }
          if (changedDecls.length > 0) {
            const themeRule = upsertRule(target, { ...media, mediaTheme: themeName });
            for (const [prop, resolvedVal] of changedDecls) {
              applyDeclaration(themeRule, prop, resolvedVal);
            }
          }
        }
      }
    }
  });

  return [...rulesByKey.values()];
}

const STYLE_EXTENSION_FIELDS = [
  ['borderRadius', 'radius'],
  ['fontSize', 'font-size'],
  ['fontWeight', 'font-weight'],
  ['minWidth', 'min-width'],
  ['minHeight', 'min-height'],
  ['orientation', 'orientation'],
  ['hexpand', 'hexpand'],
  ['vexpand', 'vexpand'],
  ['halign', 'halign'],
  ['valign', 'valign'],
  ['minChildren', 'min-children'],
  ['maxChildren', 'max-children'],
  ['homogeneous', 'homogeneous'],
  ['pseudoClass', 'pseudo'],
  ['mediaTheme', 'media-theme'],
  ['mediaMinWidth', 'media-min-width'],
  ['mediaMaxWidth', 'media-max-width'],
  ['opacity', 'opacity'],
  ['transitionMs', 'transition-ms'],
  ['transitionProp', 'transition-prop'],
];

/**
 * Formats optional Style IR typography/layout/media/pseudo extensions as space-separated `key=value` tokens.
 */
export function formatStyleRuleExtensions(rule) {
  const extensions = [];
  for (const [prop, key] of STYLE_EXTENSION_FIELDS) {
    const value = rule?.[prop];
    if (value !== null && value !== undefined) {
      extensions.push(`${key}=${value}`);
    }
  }
  return extensions.join(' ');
}

/**
 * Serializes a Style IR rule into a `.ngb` `style` instruction, appending optional
 * `key=value` extensions only when declared (keeps legacy bundles byte-identical).
 */
export function emitStyleInstruction(rule) {
  const base = `style ${rule.className} ${rule.background} ${rule.color} ${rule.padding} ${rule.spacing}`;
  const extras = formatStyleRuleExtensions(rule);
  return extras.length > 0 ? `${base} ${extras}` : base;
}
