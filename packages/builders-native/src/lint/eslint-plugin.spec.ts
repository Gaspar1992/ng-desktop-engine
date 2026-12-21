import { execFileSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import angularTemplateParser from '@angular-eslint/template-parser';
import tsparser from '@typescript-eslint/parser';
import { Linter } from 'eslint';
import { describe, expect, it } from 'vitest';
import ngDesktopEslintPlugin, { createNativeEslintConfig } from './eslint-plugin.mjs';

const ROOT_DIR = process.cwd();
const OXLINT_CLI = resolve(ROOT_DIR, 'node_modules/oxlint/bin/oxlint');
const PLUGIN_PATH = resolve(ROOT_DIR, 'packages/builders-native/src/lint/eslint-plugin.mjs');

function lintTemplate(html: string) {
  const linter = new Linter({ configType: 'flat' });
  return linter.verify(
    html,
    [
      {
        files: ['**/*.html'],
        languageOptions: {
          parser: angularTemplateParser,
        },
        plugins: {
          'ng-desktop': ngDesktopEslintPlugin as never,
        },
        rules: {
          'ng-desktop/no-unsupported-html-tag': 'error',
          'ng-desktop/no-unsupported-html-attr': 'error',
        },
      },
    ],
    'component.html',
  );
}

function lintTypeScript(code: string) {
  const linter = new Linter({ configType: 'flat' });
  return linter.verify(
    code,
    [
      {
        files: ['**/*.ts'],
        languageOptions: {
          parser: tsparser,
        },
        plugins: {
          'ng-desktop': ngDesktopEslintPlugin as never,
        },
        rules: {
          'ng-desktop/no-browser-only-globals': 'error',
        },
      },
    ],
    'component.ts',
  );
}

describe('@ng-desktop/builders/eslint', () => {
  describe('ng-desktop/no-unsupported-html-tag', () => {
    it('flags unsupported HTML tags with exact native replacements', () => {
      const cases = [
        { html: '<svg viewBox="0 0 10 10"></svg>', expected: '<ng-icon' },
        { html: '<iframe src="https://example.com"></iframe>', expected: 'openExternal' },
        { html: '<canvas></canvas>', expected: '<ng-canvas>' },
        { html: '<video src="a.mp4"></video>', expected: 'openExternal' },
        { html: '<audio src="a.mp3"></audio>', expected: 'openExternal' },
        { html: '<object data="a.swf"></object>', expected: '<ng-image>' },
        { html: '<embed src="a.pdf" />', expected: '<ng-image>' },
      ];

      for (const testCase of cases) {
        const messages = lintTemplate(testCase.html);
        expect(messages.length).toBeGreaterThanOrEqual(1);
        expect(messages[0].ruleId).toBe('ng-desktop/no-unsupported-html-tag');
        expect(messages[0].message).toContain(testCase.expected);
      }
    });

    it('allows supported HTML-first and native tags', () => {
      const messages = lintTemplate(`
        <div>
          <p><strong>Hello</strong></p>
          <button type="button">Click</button>
          <input type="checkbox" />
          <ng-canvas></ng-canvas>
          <ng-icon name="document-open"></ng-icon>
        </div>
      `);
      expect(messages).toEqual([]);
    });
  });

  describe('ng-desktop/no-unsupported-html-attr', () => {
    it('flags unsupported attributes, input types, and target=_blank with replacements', () => {
      const cases = [
        {
          html: '<div [innerHTML]="html"></div>',
          expected: 'Supported inline rich-text tags'.toLowerCase(),
        },
        { html: '<div innerHTML="<b>x</b>"></div>', expected: 'interpolation' },
        { html: '<div [outerHTML]="html"></div>', expected: 'Angular templates' },
        { html: '<div contenteditable="true"></div>', expected: '<ng-text-view>' },
        { html: '<input type="file" />', expected: 'openFileDialog()' },
        { html: '<input type="date" />', expected: '<input type="text">' },
        { html: '<input type="color" />', expected: '<input type="text">' },
        {
          html: '<a href="https://example.com" target="_blank">Open</a>',
          expected: 'openExternal',
        },
      ];

      for (const testCase of cases) {
        const messages = lintTemplate(testCase.html);
        expect(messages.length).toBeGreaterThanOrEqual(1);
        expect(messages[0].ruleId).toBe('ng-desktop/no-unsupported-html-attr');
        expect(messages[0].message.toLowerCase()).toContain(testCase.expected.toLowerCase());
      }
    });

    it('allows supported input types, anchors, and inline rich-text', () => {
      const messages = lintTemplate(`
        <form>
          <input type="text" />
          <input type="checkbox" />
          <input type="range" />
          <input type="password" />
          <input type="search" />
          <input type="number" />
          <a href="https://example.com">Visit</a>
          <p><strong>Bold</strong> and <code>code</code></p>
        </form>
      `);
      expect(messages).toEqual([]);
    });
  });

  describe('ng-desktop/no-browser-only-globals', () => {
    it('flags browser-only storage, DOM, and dialog globals with @ng-desktop replacements', () => {
      const cases = [
        { code: `localStorage.setItem('k', 'v');`, expected: 'NativeSecureStorageService' },
        {
          code: `const x = window.localStorage.getItem('k');`,
          expected: 'NativeSecureStorageService',
        },
        { code: `sessionStorage.getItem('k');`, expected: 'NativeSqliteService' },
        { code: `const el = document.querySelector('#app');`, expected: 'viewChild()' },
        { code: `const div = document.createElement('div');`, expected: '@ng-desktop/platform' },
        { code: `window.alert('hi');`, expected: 'showNotification' },
        { code: `const ok = confirm('sure?');`, expected: 'confirmDialog' },
        { code: `const val = globalThis.prompt('name');`, expected: '<ng-dialog>' },
      ];

      for (const testCase of cases) {
        const messages = lintTypeScript(testCase.code);
        expect(messages.length).toBeGreaterThanOrEqual(1);
        expect(messages[0].ruleId).toBe('ng-desktop/no-browser-only-globals');
        expect(messages[0].message).toContain(testCase.expected);
      }
    });

    it('ignores non-reference identifiers and native service calls', () => {
      const messages = lintTypeScript(`
        const cfg = { localStorage: 1 };
        const val = obj.localStorage;
        function alertUser(msg: string) {
          return msg;
        }
        export class DemoService {
          run(desktop: { confirmDialog: (t: string) => void }) {
            desktop.confirmDialog('Continue?');
            return [cfg, val, alertUser('ok')];
          }
        }
      `);
      expect(messages).toEqual([]);
    });
  });

  it('provides recommended flat config helper', () => {
    const configs = createNativeEslintConfig({
      tsFiles: ['apps/desktop/**/*.ts'],
      htmlFiles: ['apps/desktop/**/*.html'],
    });
    expect(configs).toHaveLength(2);
    expect(configs[0]['files']).toEqual(['apps/desktop/**/*.ts']);
    expect(configs[1]['files']).toEqual(['apps/desktop/**/*.html']);
  });

  describe('Oxlint CLI E2E integration', () => {
    it('runs all 3 native rules via Oxlint jsPlugins on real .ts files', () => {
      const workDir = mkdtempSync(join(tmpdir(), 'ng-desktop-oxlint-'));
      try {
        mkdirSync(workDir, { recursive: true });
        writeFileSync(
          join(workDir, '.oxlintrc.json'),
          JSON.stringify(
            {
              jsPlugins: [{ name: 'ng-desktop', specifier: PLUGIN_PATH }],
              rules: {
                'ng-desktop/no-browser-only-globals': 'error',
                'ng-desktop/no-unsupported-html-tag': 'error',
                'ng-desktop/no-unsupported-html-attr': 'error',
              },
            },
            null,
            2,
          ),
          'utf8',
        );

        const validFile = join(workDir, 'valid.ts');
        writeFileSync(
          validFile,
          `
          function Component(_meta: unknown) {
            return (_target: unknown) => {};
          }
          @Component({
            template: '<p><strong>Hello</strong></p><input type="checkbox" />',
          })
          export class ValidComponent {
            save(desktop: { confirmDialog: (msg: string) => void }) {
              desktop.confirmDialog('Save?');
            }
          }
          `,
          'utf8',
        );

        const invalidFile = join(workDir, 'invalid.ts');
        writeFileSync(
          invalidFile,
          `
          function Component(_meta: unknown) {
            return (_target: unknown) => {};
          }
          @Component({
            template: '<svg></svg><input type="file">',
          })
          export class InvalidComponent {
            read() {
              return window.localStorage.getItem('k');
            }
          }
          `,
          'utf8',
        );

        const validOut = execFileSync(
          process.execPath,
          [OXLINT_CLI, '-c', join(workDir, '.oxlintrc.json'), validFile],
          {
            encoding: 'utf8',
          },
        );
        expect(validOut).toBeDefined();

        let failedOutput = '';
        let exitCode = 0;
        try {
          execFileSync(
            process.execPath,
            [OXLINT_CLI, '-c', join(workDir, '.oxlintrc.json'), invalidFile],
            {
              encoding: 'utf8',
            },
          );
        } catch (err: unknown) {
          const execErr = err as { status?: number; stdout?: string; stderr?: string };
          exitCode = execErr.status ?? 1;
          failedOutput = `${execErr.stdout ?? ''}\n${execErr.stderr ?? ''}`;
        }

        expect(exitCode).not.toBe(0);
        expect(failedOutput).toContain('no-browser-only-globals');
        expect(failedOutput).toContain('no-unsupported-html-tag');
        expect(failedOutput).toContain('no-unsupported-html-attr');
      } finally {
        rmSync(workDir, { recursive: true, force: true });
      }
    });
  });
});
