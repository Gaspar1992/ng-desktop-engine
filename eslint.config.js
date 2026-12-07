import angularEslint from '@angular-eslint/eslint-plugin';
import angularTemplateEslint from '@angular-eslint/eslint-plugin-template';
import angularTemplateParser from '@angular-eslint/template-parser';
import tsparser from '@typescript-eslint/parser';
import { configs, processInlineTemplates } from 'angular-eslint';
import oxlint from 'eslint-plugin-oxlint';
import ngDesktopEslintPlugin from './packages/builders-native/src/lint/eslint-plugin.mjs';

export default [
  {
    ignores: [
      '**/dist/**',
      '**/target/**',
      '**/out-tsc/**',
      '**/coverage/**',
      '**/.angular/**',
      '**/node_modules/**',
    ],
  },
  {
    files: ['**/*.ts'],
    processor: processInlineTemplates,
    languageOptions: {
      parser: tsparser,
    },
    plugins: {
      '@angular-eslint': angularEslint,
    },
    rules: {
      '@angular-eslint/directive-selector': [
        'error',
        { type: 'attribute', prefix: 'app', style: 'camelCase' },
      ],
      '@angular-eslint/component-selector': [
        'error',
        { type: 'element', prefix: 'app', style: 'kebab-case' },
      ],
    },
  },
  {
    files: ['packages/**/*.ts'],
    rules: {
      '@angular-eslint/directive-selector': 'off',
      '@angular-eslint/component-selector': [
        'error',
        { type: 'element', prefix: ['ng', 'gtk', 'adw'], style: 'kebab-case' },
      ],
    },
  },
  {
    files: ['docs-site/**/*.ts'],
    rules: {
      '@angular-eslint/directive-selector': [
        'error',
        { type: 'attribute', prefix: ['docs', 'app'], style: 'camelCase' },
      ],
      '@angular-eslint/component-selector': [
        'error',
        { type: 'element', prefix: ['docs', 'app'], style: 'kebab-case' },
      ],
    },
  },
  {
    files: ['**/*.html'],
    languageOptions: {
      parser: angularTemplateParser,
    },
    plugins: {
      '@angular-eslint/template': angularTemplateEslint,
    },
    rules: {
      ...configs.templateRecommended[1].rules,
    },
  },
  {
    files: ['docs-site/**/*.html'],
    rules: {
      ...configs.templateAccessibility[1].rules,
    },
  },
  ...oxlint.buildFromOxlintConfigFile('./.oxlintrc.json'),
  {
    files: [
      'examples/counter-app/src/**/*.html',
      'examples/workbench-app/src/**/*.html',
      'examples/canvas-studio-app/src/**/*.html',
      'examples/enterprise-grid-app/src/**/*.html',
    ],
    plugins: {
      'ng-desktop': ngDesktopEslintPlugin,
    },
    rules: {
      'ng-desktop/no-unsupported-html-tag': 'error',
      'ng-desktop/no-unsupported-html-attr': 'error',
    },
  },
  {
    files: [
      'examples/counter-app/src/**/*.ts',
      'examples/workbench-app/src/**/*.ts',
      'examples/canvas-studio-app/src/**/*.ts',
      'examples/enterprise-grid-app/src/**/*.ts',
    ],
    plugins: {
      'ng-desktop': ngDesktopEslintPlugin,
    },
    rules: {
      'ng-desktop/no-browser-only-globals': 'error',
    },
  },
];
