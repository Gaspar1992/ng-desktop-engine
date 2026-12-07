import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import type { Observable } from 'rxjs';
import { runNativeDevServerBuilder } from '../builders/dev-server-builder.mjs';
import {
  formatUnsupportedAttrMessage,
  formatUnsupportedTagMessage,
  scanHtmlTemplateForIssues,
  UNSUPPORTED_HTML_ATTRS,
  UNSUPPORTED_HTML_TAGS,
  UNSUPPORTED_INPUT_TYPES,
  // @ts-expect-error -- internal ESM helper without .d.mts
} from '../lint/native-lint-rules.mjs';
// @ts-expect-error -- internal ESM helper without .d.mts
import { applyPipeTransform } from '../compiler/template-pipes.mjs';

function createMinimalWorkspaceFixture(): string {
  const dir = mkdtempSync(join(tmpdir(), 'ng-dev-builder-'));
  mkdirSync(join(dir, 'src/app'), { recursive: true });
  writeFileSync(join(dir, 'package.json'), JSON.stringify({ name: 'mini-app', version: '1.0.0' }));
  writeFileSync(
    join(dir, 'angular.json'),
    JSON.stringify({
      version: 1,
      projects: {
        mini: {
          root: '',
          sourceRoot: 'src',
          architect: {
            build: { options: { outputPath: 'dist/mini' } },
          },
        },
      },
    }),
  );
  writeFileSync(
    join(dir, 'src/app/app.ts'),
    `import { Component } from '@angular/core';
@Component({ selector: 'app-root', template: '<ng-window title="Mini"><ng-label text="Hi"></ng-label></ng-window>' })
export class AppComponent {}
`,
  );
  writeFileSync(
    join(dir, 'src/main.ts'),
    `import { AppComponent } from './app/app';\nconsole.log(AppComponent);\n`,
  );
  return dir;
}

describe('dev-server-builder, native-lint-rules, and template-pipes', () => {
  it('runs runNativeDevServerBuilder in non-watch and watch modes with clean teardown', async () => {
    const cwd = createMinimalWorkspaceFixture();
    try {
      const single = await runNativeDevServerBuilder(
        { watch: false, cwd, projectName: 'mini', outputPath: 'dist/mini' },
        { workspaceRoot: cwd },
      );
      expect(single.success).toBe(true);
      expect(single.watching).toBe(false);

      const obs = runNativeDevServerBuilder(
        { watch: true, cwd, projectName: 'mini' },
        { workspaceRoot: cwd, addTeardown: () => {} },
      ) as unknown as Observable<{ success: boolean; watching: boolean }>;
      const events: Array<{ success: boolean; watching: boolean }> = [];
      const sub = obs.subscribe((evt) => {
        events.push(evt);
      });
      expect(events).toEqual([{ success: true, watching: true }]);
      writeFileSync(
        join(cwd, 'src/app/app.ts'),
        `import { Component } from '@angular/core';
@Component({ selector: 'app-root', template: '<ng-window title="Mini2"><ng-label text="Hi2"></ng-label></ng-window>' })
export class AppComponent {}
`,
      );
      await new Promise((r) => setTimeout(r, 120));
      sub.unsubscribe();
    } finally {
      rmSync(cwd, { recursive: true, force: true });
    }
  });

  it('scans inline HTML templates for unsupported tags, attrs, input types, and target="_blank"', () => {
    expect(scanHtmlTemplateForIssues('')).toEqual([]);
    const html = `
      <!-- <iframe src="ignored"></iframe> -->
      <iframe src="https://example.com"></iframe>
      <svg><circle /></svg>
      <div [innerHTML]="raw" contenteditable="true" outerHTML="x"></div>
      <input type="file">
      <input type='date'>
      <a href="https://example.com" target="_blank">Link</a>
    `;
    const issues = scanHtmlTemplateForIssues(html) as Array<{
      kind: string;
      tag?: string;
      attr?: string;
      message: string;
    }>;
    expect(issues.some((i) => i.tag === 'iframe')).toBe(true);
    expect(issues.some((i) => i.tag === 'svg')).toBe(true);
    expect(issues.some((i) => i.attr === '[innerHTML]')).toBe(true);
    expect(issues.some((i) => i.attr === 'contenteditable')).toBe(true);
    expect(issues.some((i) => i.attr === 'type="file"')).toBe(true);
    expect(issues.some((i) => i.attr === 'type="date"')).toBe(true);
    expect(issues.some((i) => i.attr === 'target="_blank"')).toBe(true);

    expect(formatUnsupportedTagMessage('iframe', UNSUPPORTED_HTML_TAGS['iframe'])).toContain(
      'NativeDesktopService.openExternal',
    );
    expect(
      formatUnsupportedAttrMessage('type="color"', UNSUPPORTED_INPUT_TYPES['color']),
    ).toContain('not mapped');
    expect(Object.keys(UNSUPPORTED_HTML_ATTRS)).toContain('innerhtml');
  });

  it('transforms built-in Angular pipes cleanly', () => {
    expect(applyPipeTransform('hello world', 'titlecase')).toBe('Hello World');
    expect(applyPipeTransform(12.3456, 'number', ['1.1-2'])).toBe('12.35');
    expect(applyPipeTransform(99.5, 'currency', ['EUR', 'symbol', '1.2-2'])).toBe('€99.50');
    expect(applyPipeTransform(99.5, 'currency', ['USD', 'code', '1.0-0'])).toBe('USD 100');
    expect(applyPipeTransform(0.255, 'percent', ['1.0-1'])).toBe('25.5%');
    expect(applyPipeTransform('abc', 'uppercase')).toBe('ABC');
    expect(applyPipeTransform('ABC', 'lowercase')).toBe('abc');
  });
});
