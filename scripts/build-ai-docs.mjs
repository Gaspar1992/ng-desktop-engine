import { readFileSync, writeFileSync } from 'node:fs';
import { resolve } from 'node:path';
import ts from 'typescript';
import {
  BROWSER_ONLY_GLOBALS,
  UNSUPPORTED_ANCHOR_TARGET_BLANK,
  UNSUPPORTED_HTML_ATTRS,
  UNSUPPORTED_HTML_TAGS,
  UNSUPPORTED_INPUT_TYPES,
} from '../packages/builders-native/src/lint/native-lint-rules.mjs';

const REPO_URL = 'https://github.com/Gaspar1992/ng-desktop-engine';
const DOCS_URL = 'https://gaspar1992.github.io/ng-desktop-engine/';

function readLiteralString(node) {
  if (!node) return undefined;
  if (ts.isStringLiteral(node) || ts.isNoSubstitutionTemplateLiteral(node)) {
    return node.text;
  }
  return undefined;
}

function readStringArray(node) {
  if (!node || !ts.isArrayLiteralExpression(node)) return [];
  return node.elements.map(readLiteralString).filter((val) => typeof val === 'string');
}

/**
 * Extracts `PRIMITIVES_CATALOG` entries directly from `primitives-catalog.data.ts` via TypeScript AST
 * so `ai-catalog.json` and `llms.txt` stay in 1:1 parity with the web portal without duplicating data.
 */
export function extractPrimitivesCatalog(rootDir) {
  const filePath = resolve(rootDir, 'docs-site/src/app/data/primitives-catalog.data.ts');
  const sourceText = readFileSync(filePath, 'utf8');
  const sf = ts.createSourceFile(filePath, sourceText, ts.ScriptTarget.Latest, true);

  let catalogArray = null;
  ts.forEachChild(sf, (node) => {
    if (!ts.isVariableStatement(node)) return;
    for (const decl of node.declarationList.declarations) {
      if (
        ts.isIdentifier(decl.name) &&
        decl.name.text === 'PRIMITIVES_CATALOG' &&
        decl.initializer &&
        ts.isArrayLiteralExpression(decl.initializer)
      ) {
        catalogArray = decl.initializer;
      }
    }
  });

  if (!catalogArray) {
    throw new Error('Could not locate PRIMITIVES_CATALOG array in primitives-catalog.data.ts');
  }

  return catalogArray.elements
    .filter((el) => ts.isObjectLiteralExpression(el))
    .map((obj) => {
      const props = new Map();
      for (const prop of obj.properties) {
        if (!ts.isPropertyAssignment(prop)) continue;
        const key = ts.isIdentifier(prop.name) ? prop.name.text : readLiteralString(prop.name);
        if (key) props.set(key, prop.initializer);
      }

      const htmlShortcut = readLiteralString(props.get('htmlShortcut'));
      return {
        id: readLiteralString(props.get('id')) ?? '',
        name: readLiteralString(props.get('name')) ?? '',
        category: readLiteralString(props.get('category')) ?? '',
        canonicalTag: readLiteralString(props.get('canonicalTag')) ?? '',
        directive: readLiteralString(props.get('directive')) ?? '',
        ...(htmlShortcut ? { htmlShortcut } : {}),
        aliases: readStringArray(props.get('aliases')),
        gtk4: readLiteralString(props.get('gtk4')) ?? '',
        winui3: readLiteralString(props.get('winui3')) ?? '',
        appkit: readLiteralString(props.get('appkit')) ?? '',
        attributes: readStringArray(props.get('attributes')),
        events: readStringArray(props.get('events')),
        summary: readLiteralString(props.get('summary')) ?? '',
      };
    });
}

function readPlatformVersion(rootDir) {
  const pkg = JSON.parse(
    readFileSync(resolve(rootDir, 'packages/platform-native/package.json'), 'utf8'),
  );
  return typeof pkg.version === 'string' ? pkg.version : '0.10.0';
}

function buildLintRulesSection() {
  return {
    unsupportedHtmlTags: UNSUPPORTED_HTML_TAGS,
    unsupportedHtmlAttrs: UNSUPPORTED_HTML_ATTRS,
    unsupportedInputTypes: UNSUPPORTED_INPUT_TYPES,
    unsupportedAnchorTargetBlank: UNSUPPORTED_ANCHOR_TARGET_BLANK,
    browserOnlyGlobals: BROWSER_ONLY_GLOBALS,
  };
}

function buildAiCatalogObject({ rootDir, tsCatalog, baseHref }) {
  const version = readPlatformVersion(rootDir);
  const primitives = extractPrimitivesCatalog(rootDir);
  const lintRules = buildLintRulesSection();

  const packages = tsCatalog.packages.map((pkg) => ({
    name: pkg.name,
    slug: pkg.slug,
    ...(pkg.name === '@ng-desktop/builders'
      ? { subpathExports: ['@ng-desktop/builders/eslint', '@ng-desktop/builders/oxlint'] }
      : {}),
    symbolCount: pkg.symbolCount,
    symbols: pkg.symbols.map((sym) => ({
      name: sym.name,
      kind: sym.kind,
      signature: sym.signature,
      ...(sym.summary ? { summary: sym.summary } : {}),
    })),
  }));

  return {
    schemaVersion: '1.0',
    name: 'ng-desktop-engine',
    version,
    repository: REPO_URL,
    docsUrl: DOCS_URL,
    baseHref,
    conventions: [
      'Angular 22+ zoneless Signals runtime backed by Rust + GTK4 / WinUI 3 / AppKit — zero WebView and zero Electron.',
      'Prefer importing granular standalone Ng* directives (NgWindow, NgBox, NgButton, NgLabel, etc.) from @ng-desktop/platform (each composes NativeElementInputs via hostDirectives); NATIVE_UI_DIRECTIVES remains available as a convenience bundle.',
      'HTML-First Ergonomics: standard HTML tags (<div>, <p>, <button>, <input type="checkbox|range|password|search|number|switch">, <select>, <textarea>, <dialog>, <hr>, <img>) and inline rich-text (<strong>, <em>, <code>, <a>) map automatically to native widgets.',
      'Never use browser-only DOM/storage APIs (window.localStorage, sessionStorage, document.querySelector*, alert/confirm/prompt) or unsupported tags (<svg>, <iframe>, <canvas>, <video>, <audio>) in native desktop code.',
      'Enable @ng-desktop/builders/eslint and @ng-desktop/builders/oxlint to catch unsupported HTML tags, attributes, and browser-only globals at edit time with exact @ng-desktop/* replacements.',
    ],
    quickstart: {
      install: 'ng add @ng-desktop/builders',
      build: 'ng build && npx ng-desktop build',
      run: 'npx ng-desktop run',
      eslintImport: '@ng-desktop/builders/eslint',
      oxlintImport: '@ng-desktop/builders/oxlint',
    },
    packages,
    primitives,
    lintRules,
  };
}

function buildLlmsTxt(catalog, { isRepoRoot = false } = {}) {
  const linkPrefix = isRepoRoot ? 'docs/' : '';
  const apiPrefix = isRepoRoot ? DOCS_URL : '';

  const primitiveRows = catalog.primitives
    .map(
      (p) =>
        `| \`<${p.canonicalTag}>\` | \`${p.directive}\` | ${p.htmlShortcut ? `\`${p.htmlShortcut}\`` : '—'} | ${p.gtk4} / ${p.winui3} / ${p.appkit} |`,
    )
    .join('\n');

  const packageLines = catalog.packages
    .map((pkg) => {
      const subpaths = pkg.subpathExports ? ` (subpaths: ${pkg.subpathExports.join(', ')})` : '';
      return `- [${pkg.name}](${apiPrefix}api-ts/${pkg.slug}.html): ${pkg.symbolCount} exported TypeScript symbols${subpaths}`;
    })
    .join('\n');

  const bannedTags = Object.entries(catalog.lintRules.unsupportedHtmlTags)
    .map(([tag, info]) => `- \`<${tag}>\`: ${info.replacement}`)
    .join('\n');

  const bannedGlobals = Object.entries(catalog.lintRules.browserOnlyGlobals.BARE_OR_WINDOW_GLOBALS)
    .map(([api, info]) => `- \`${api}\`: ${info.replacement}`)
    .join('\n');

  return [
    `# ${catalog.name}`,
    '',
    `> Angular 22+ native desktop rendering engine (v${catalog.version}) compiling Angular templates, Signals, and scoped CSS directly into GTK4 / Libadwaita, Windows 11 WinUI 3, and macOS AppKit widgets powered by Rust — zero WebView, zero Electron.`,
    '',
    '## Core Rules for AI Coding Agents',
    '',
    "- **Granular Directive Imports:** Import only the standalone `Ng*` directives you need (`import { NgWindow, NgBox, NgLabel, NgButton } from '@ng-desktop/platform'`). Each directive composes `NativeElementInputs` (`width`, `height`, `hexpand`, `disabled`, `tooltip`, etc.) via `hostDirectives`. `NATIVE_UI_DIRECTIVES` is also exported as a convenience bundle.",
    '- **HTML-First Ergonomics:** Standard HTML elements (`<div>`, `<p>`, `<button>`, `<input type="text|checkbox|range|password|search|number|switch">`, `<select>`, `<textarea>`, `<dialog>`, `<hr>`, `<img>`) and inline rich-text (`<strong>`, `<em>`, `<code>`, `<a>`) map automatically to native widgets.',
    '- **IDE/CI Linting:** Enable `@ng-desktop/builders/eslint` (`createNativeEslintConfig`) and `@ng-desktop/builders/oxlint` (`jsPlugins`) to catch invalid tags, attributes, and browser globals immediately.',
    '',
    '### Unsupported HTML Tags & Replacements',
    bannedTags,
    '',
    '### Unsupported Browser Globals & Replacements',
    bannedGlobals,
    `- \`document.querySelector* / createElement\`: ${catalog.lintRules.browserOnlyGlobals.DOCUMENT_PROPERTIES.querySelector.replacement}`,
    '',
    '## Machine-Readable & Full Context',
    '',
    `- [ai-catalog.json](${linkPrefix}ai-catalog.json): Structured JSON catalog of all 7 packages, ${catalog.primitives.length} native primitives, and lint rule replacements`,
    `- [llms-full.txt](${apiPrefix}llms-full.txt): Single-file complete context with all exported symbols and guides`,
    `- [api-index.json](${apiPrefix}api-ts/api-index.json): TypeScript API index JSON`,
    '',
    '## Documentation & Guides',
    '',
    `- [Getting Started](${isRepoRoot ? 'docs/GETTING_STARTED.md' : `${REPO_URL}/blob/main/docs/GETTING_STARTED.md`}): Setup, Signal Forms, HTML-First authoring, and ESLint/Oxlint config`,
    `- [Ecosystem Compatibility](${isRepoRoot ? 'docs/ECOSYSTEM_COMPATIBILITY.md' : `${REPO_URL}/blob/main/docs/ECOSYSTEM_COMPATIBILITY.md`}): NgRx, Angular Aria, CDK, Material gap analysis, and Nx`,
    `- [Roadmap](${isRepoRoot ? 'ROADMAP.md' : `${REPO_URL}/blob/main/ROADMAP.md`}): Release status and upcoming milestones`,
    `- [TypeScript API Reference](${apiPrefix}api-ts/): Generated HTML reference for all 7 @ng-desktop/* packages`,
    `- [Rust Crate Docs](${apiPrefix}api-rust/): Generated rustdoc for ng_native_engine`,
    '',
    '## Packages',
    '',
    packageLines,
    '',
    `## Native UI Primitives (${catalog.primitives.length})`,
    '',
    '| Tag | Granular Directive | HTML-First Shortcut | GTK4 / WinUI 3 / AppKit |',
    '| :--- | :--- | :--- | :--- |',
    primitiveRows,
    '',
  ].join('\n');
}

function buildLlmsFullTxt(catalog, llmsTxt, rootDir) {
  const gettingStarted = readFileSync(resolve(rootDir, 'docs/GETTING_STARTED.md'), 'utf8');
  const ecosystemGuide = readFileSync(resolve(rootDir, 'docs/ECOSYSTEM_COMPATIBILITY.md'), 'utf8');

  const packageSymbolsSections = catalog.packages.map((pkg) => {
    const lines = pkg.symbols.map((sym) => `- \`[${sym.kind}] ${sym.signature}\``);
    return [`### ${pkg.name} (${pkg.symbolCount} symbols)`, '', ...lines, ''].join('\n');
  });

  const attrRules = Object.entries(catalog.lintRules.unsupportedHtmlAttrs)
    .map(([attr, info]) => `- \`${attr}\`: ${info.reason} Use: ${info.replacement}`)
    .join('\n');
  const inputRules = Object.entries(catalog.lintRules.unsupportedInputTypes)
    .map(([type, info]) => `- \`<input type="${type}">\`: ${info.reason} Use: ${info.replacement}`)
    .join('\n');

  return [
    llmsTxt,
    '---',
    '',
    '## Unsupported HTML Attributes & Input Types',
    '',
    attrRules,
    inputRules,
    `- \`<a target="_blank">\`: ${catalog.lintRules.unsupportedAnchorTargetBlank.reason} Use: ${catalog.lintRules.unsupportedAnchorTargetBlank.replacement}`,
    '',
    '---',
    '',
    '## Full Exported TypeScript API Symbols',
    '',
    ...packageSymbolsSections,
    '---',
    '',
    gettingStarted.trim(),
    '',
    '---',
    '',
    ecosystemGuide.trim(),
    '',
  ].join('\n');
}

/**
 * Generates `ai-catalog.json`, `llms.txt`, and `llms-full.txt` from the live TypeScript API
 * catalog, UI primitive catalog, and native lint rule contract.
 */
export function generateAiDocsArtifacts({ rootDir, tsCatalog, baseHref = '/' }) {
  const catalog = buildAiCatalogObject({ rootDir, tsCatalog, baseHref });
  const llmsTxt = buildLlmsTxt(catalog, { isRepoRoot: false });
  const llmsRepoTxt = buildLlmsTxt(catalog, { isRepoRoot: true });
  const llmsFullTxt = buildLlmsFullTxt(catalog, llmsTxt, rootDir);
  const aiCatalogJson = `${JSON.stringify(catalog, null, 2)}\n`;

  return {
    catalog,
    llmsTxt,
    llmsRepoTxt,
    llmsFullTxt,
    aiCatalogJson,
  };
}

export function writeAiDocsToDir(outDir, artifacts) {
  writeFileSync(resolve(outDir, 'llms.txt'), artifacts.llmsTxt, 'utf8');
  writeFileSync(resolve(outDir, 'llms-full.txt'), artifacts.llmsFullTxt, 'utf8');
  writeFileSync(resolve(outDir, 'ai-catalog.json'), artifacts.aiCatalogJson, 'utf8');
}
