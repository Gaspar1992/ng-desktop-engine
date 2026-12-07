import tsparser from '@typescript-eslint/parser';
import { Linter } from 'eslint';
import ngDesktopEslintPlugin, { createNativeEslintConfig } from './eslint-plugin.mjs';

describe('eslint-plugin template literal and flat config coverage', () => {
  it('lints backtick TemplateLiteral @Component templates and builds createNativeEslintConfig()', () => {
    const configs = createNativeEslintConfig();
    expect(Array.isArray(configs)).toBe(true);
    expect(configs.length).toBeGreaterThan(0);

    const linter = new Linter({ configType: 'flat' });
    const tsCode = `
      import { Component } from '@angular/core';
      @Component({
        selector: 'app-demo',
        template: \`<iframe src="https://example.com"></iframe><div [innerHTML]="x"></div>\`,
      })
      export class DemoComponent {
        open() {
          return window.localStorage.getItem('k');
        }
      }
    `;
    const messages = linter.verify(
      tsCode,
      [
        {
          files: ['**/*.ts'],
          languageOptions: { parser: tsparser },
          plugins: { '@ng-desktop': ngDesktopEslintPlugin as unknown as never },
          rules: {
            '@ng-desktop/no-unsupported-html-tag': 'error',
            '@ng-desktop/no-unsupported-html-attr': 'error',
            '@ng-desktop/no-browser-only-globals': 'error',
          },
        },
      ],
      'demo.ts',
    );
    expect(messages.some((m) => m.ruleId === '@ng-desktop/no-browser-only-globals')).toBe(true);
  });
});
