import { Component, signal } from '@angular/core';
import { NgBox, NgButton, NgEntry, NgLabel, NgSwitch, NgWindow } from '@ng-desktop/platform';
import {
  createNativeTestHarness,
  FakeNativeDesktopService,
  FakeNativeFsService,
  FakeNativeHttpController,
  FakeNativeSecureStorageService,
} from './index';

describe('@ng-desktop/testing harness and OS fakes', () => {
  it('mounts an Angular component, queries widgets, and dispatches interactions via NativeTestHarness', () => {
    @Component({
      standalone: true,
      imports: [NgWindow, NgBox, NgLabel, NgButton, NgEntry, NgSwitch],
      template: `
        <ng-window title="Testing Harness App">
          <ng-box orientation="vertical">
            <ng-label id="counter_lbl" [text]="'Count: ' + count()"></ng-label>
            <ng-entry
              id="name_input"
              [value]="name()"
              (input)="name.set($any($event).value)"
            ></ng-entry>
            <ng-switch
              id="dark_sw"
              [active]="darkMode()"
              (toggled)="darkMode.set($any($event).active)"
            ></ng-switch>
            <ng-button
              id="inc_btn"
              label="Increment"
              (clicked)="count.set(count() + 1)"
            ></ng-button>
          </ng-box>
        </ng-window>
      `,
    })
    class HarnessDemoComponent {
      readonly count = signal(0);
      readonly name = signal('Ada');
      readonly darkMode = signal(false);
    }

    const harness = createNativeTestHarness(HarnessDemoComponent);

    expect(harness.getByText('Testing Harness App').tag).toBe('ng-window');
    expect(harness.getById('counter_lbl').text).toBe('Count: 0');
    expect(harness.getByText('Increment').id).toBe(harness.getById('inc_btn').id);

    harness.click(harness.getById('inc_btn'));
    expect(harness.componentInstance.count()).toBe(1);
    expect(harness.getById('counter_lbl').text).toBe('Count: 1');

    harness.type(harness.getById('name_input'), 'Grace');
    expect(harness.componentInstance.name()).toBe('Grace');

    harness.toggle(harness.getById('dark_sw'), true);
    expect(harness.componentInstance.darkMode()).toBe(true);

    expect(harness.debugTree()).toContain('<ng-window#');
    expect(harness.queryByAttr('orientation', 'vertical')).not.toBeNull();

    harness.destroy();
  });

  it('provides deterministic in-memory fakes for FS, Keychain, Desktop, and HTTP', async () => {
    const fs = new FakeNativeFsService();
    fs.seedFile('/tmp/config.json', '{"ok":true}');
    expect(await fs.exists('/tmp/config.json')).toBe(true);
    expect(await fs.readFile('/tmp/config.json')).toBe('{"ok":true}');
    await fs.writeFile('/tmp/out.txt', 'hello');
    expect(fs.writtenFiles).toEqual(['/tmp/out.txt']);
    expect(await fs.listDir('/tmp/')).toEqual(['/tmp/config.json', '/tmp/out.txt']);

    const secrets = new FakeNativeSecureStorageService();
    await secrets.setSecret('ng-app', 'token', 's3cr3t');
    expect(await secrets.hasSecret('ng-app', 'token')).toBe(true);
    expect(await secrets.getSecret('ng-app', 'token')).toBe('s3cr3t');
    await secrets.deleteSecret('ng-app', 'token');
    expect(await secrets.getSecret('ng-app', 'token')).toBeNull();

    const desktop = new FakeNativeDesktopService();
    desktop.setNextOpenFileResult('/home/user/doc.md');
    expect(await desktop.openFileDialog()).toBe('/home/user/doc.md');

    let shortcutFired = false;
    desktop.registerGlobalShortcut('Ctrl+Shift+P', () => {
      shortcutFired = true;
    });
    expect(desktop.triggerGlobalShortcut('Ctrl+Shift+P')).toBe(true);
    expect(shortcutFired).toBe(true);

    const urls: string[] = [];
    desktop.onOpenUrl((url) => urls.push(url));
    desktop.triggerOpenUrl('myapp://open/42');
    expect(urls).toEqual(['myapp://open/42']);

    const http = new FakeNativeHttpController();
    http.when('GET', 'https://api.example.com/status', { healthy: true }, 200);
    const res = await http.handle('get', 'https://api.example.com/status');
    expect(res).toEqual({ status: 200, body: { healthy: true } });
    http.verifyAllMatched();
  });
});
