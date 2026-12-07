import { spawnSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { describe, expect, it } from 'vitest';

const CLI_PATH = resolve(process.cwd(), 'packages/builders-native/bin/ng-desktop.mjs');

describe('ng-desktop CLI', () => {
  it('prints usage help and exits 0 on --help', () => {
    const res = spawnSync(process.execPath, [CLI_PATH, '--help'], { encoding: 'utf8' });
    expect(res.status).toBe(0);
    expect(res.stdout).toContain('ng-desktop — Angular Desktop Engine CLI');
    expect(res.stdout).toContain('ng-desktop permissions');
    expect(res.stdout).toContain('ng-desktop package');
  });

  it('exits non-zero on unknown subcommands', () => {
    const res = spawnSync(process.execPath, [CLI_PATH, 'unknown-cmd'], { encoding: 'utf8' });
    expect(res.status).not.toBe(0);
    expect(res.stderr).toContain("Unknown command 'unknown-cmd'");
  });

  it('initializes architect.native in angular.json via `ng-desktop init`', () => {
    const tempDir = mkdtempSync(join(tmpdir(), 'ng-desktop-cli-init-'));
    try {
      const angularJson = {
        version: 1,
        defaultProject: 'demo-app',
        projects: {
          'demo-app': {
            root: '',
            architect: {},
          },
        },
      };
      writeFileSync(join(tempDir, 'angular.json'), JSON.stringify(angularJson, null, 2), 'utf8');

      const res = spawnSync(
        process.execPath,
        [CLI_PATH, 'init', '--project=demo-app', '--target=windows-winui'],
        { cwd: tempDir, encoding: 'utf8' },
      );
      expect(res.status).toBe(0);
      expect(res.stdout).toContain("Configured 'architect.native' for 'demo-app'");

      const updated = JSON.parse(readFileSync(join(tempDir, 'angular.json'), 'utf8'));
      expect(updated.projects['demo-app'].architect.native).toEqual({
        builder: '@ng-desktop/builders:application',
        options: {
          targetPlatform: 'windows-winui',
          permissions: { mode: 'auto' },
        },
      });
    } finally {
      rmSync(tempDir, { recursive: true, force: true });
    }
  });
});
