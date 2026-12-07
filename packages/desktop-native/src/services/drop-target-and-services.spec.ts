import { Component, signal } from '@angular/core';
import {
  createNativeTestHarness,
  FakeNativeDesktopService,
  FakeNativeFsService,
  FakeNativeHttpController,
  FakeNativeSecureStorageService,
  provideNativeTesting,
} from '@ng-desktop/testing';
import { NativeDragSourceDirective, NativeDropTargetDirective } from '../index';

describe('desktop-native drop/drag directives and testing fakes', () => {
  it('handles NativeDropTargetDirective string, array, and object payloads', () => {
    expect(NativeDropTargetDirective.extractPaths('/tmp/a.txt\n/tmp/b.txt')).toEqual([
      '/tmp/a.txt',
      '/tmp/b.txt',
    ]);
    expect(NativeDropTargetDirective.extractPaths({ paths: [' /tmp/c.png ', ''] })).toEqual([
      '/tmp/c.png',
    ]);
    expect(NativeDropTargetDirective.extractPaths({ value: '/tmp/d.md,/tmp/e.md' })).toEqual([
      '/tmp/d.md',
      '/tmp/e.md',
    ]);
    expect(NativeDropTargetDirective.extractPaths(null)).toEqual([]);

    @Component({
      imports: [NativeDropTargetDirective, NativeDragSourceDirective],
      template: `
        <ng-box ngNativeDropTarget (fileDrop)="dropped.set($event)">
          <ng-label [ngNativeDragSource]="['/tmp/export.csv']" text="Drag or Drop"></ng-label>
        </ng-box>
      `,
    })
    class DragDropHostComponent {
      readonly dropped = signal<string[]>([]);
    }

    const harness = createNativeTestHarness(DragDropHostComponent, {
      providers: [provideNativeTesting()],
    });

    const box = harness.getByTag('ng-box');
    expect(box.attributes['drop-target']).toBe('true');

    harness.dispatchNativeEvent(box, 'drop', { paths: ['/tmp/photo.png'] });
    expect(harness.fixture.componentInstance.dropped()).toEqual(['/tmp/photo.png']);
  });

  it('exercises FakeNativeFsService, FakeNativeSecureStorageService, FakeNativeDesktopService, and FakeNativeHttpController', async () => {
    const fs = new FakeNativeFsService();
    fs.seedFile('/app/cfg.json', '{"ok":true}');
    expect(await fs.exists('/app/cfg.json')).toBe(true);
    expect(await fs.readFile('/app/cfg.json')).toBe('{"ok":true}');
    await fs.writeFile('/app/out.txt', 'hello');
    expect(fs.writtenFiles).toEqual(['/app/out.txt']);
    expect(await fs.listDir('/app/')).toEqual(['/app/cfg.json', '/app/out.txt']);
    await fs.removeFile('/app/cfg.json');
    await expect(fs.readFile('/app/cfg.json')).rejects.toThrow('file not found');
    fs.reset();
    expect(await fs.exists('/app/out.txt')).toBe(false);

    const sec = new FakeNativeSecureStorageService();
    expect(await sec.hasSecret('svc', 'acc')).toBe(false);
    await sec.setSecret('svc', 'acc', 'tok-123');
    expect(await sec.hasSecret('svc', 'acc')).toBe(true);
    expect(await sec.getSecret('svc', 'acc')).toBe('tok-123');
    await sec.deleteSecret('svc', 'acc');
    expect(await sec.getSecret('svc', 'acc')).toBeNull();
    sec.clear();

    const desktop = new FakeNativeDesktopService();
    desktop.setNextOpenFileResult('/tmp/selected.txt');
    desktop.setNextSaveFileResult('/tmp/saved.txt');
    desktop.setNextConfirmResult(false);
    expect(await desktop.openFileDialog()).toBe('/tmp/selected.txt');
    expect(await desktop.saveFileDialog()).toBe('/tmp/saved.txt');
    expect(await desktop.confirmDialog()).toBe(false);
    desktop.setClipboard('copied');
    expect(desktop.clipboardText()).toBe('copied');
    desktop.setTheme('light');
    expect(desktop.theme()).toBe('light');

    desktop.sendNotification('Hello', 'World');
    desktop.sendRichNotification({ id: 'n1', title: 'Action', body: 'Pick', actions: ['OK'] });
    expect(desktop.sentNotifications).toHaveLength(2);

    const actionEvents: string[] = [];
    const unsubAction = desktop.onNotificationAction((ev) =>
      actionEvents.push(`${ev.notificationId}:${ev.actionId}`),
    );
    desktop.triggerNotificationAction('n1', 'OK');
    unsubAction();
    expect(actionEvents).toEqual(['n1:OK']);

    let shortcutHits = 0;
    const unsubShortcut = desktop.registerGlobalShortcut('Ctrl+Shift+K', () => {
      shortcutHits += 1;
    });
    expect(desktop.triggerGlobalShortcut('Ctrl+Shift+K')).toBe(true);
    expect(shortcutHits).toBe(1);
    unsubShortcut();
    desktop.unregisterGlobalShortcut('Ctrl+Shift+K');
    expect(desktop.triggerGlobalShortcut('Ctrl+Shift+K')).toBe(false);

    const urls: string[] = [];
    const files: string[] = [];
    const argsList: Array<readonly string[]> = [];
    const u1 = desktop.onOpenUrl((u) => urls.push(u));
    const u2 = desktop.onOpenFile((f) => files.push(f));
    const u3 = desktop.onSecondInstance((a) => argsList.push(a));
    desktop.triggerOpenUrl('myapp://open/1');
    desktop.triggerOpenFile('/tmp/doc.md');
    desktop.triggerSecondInstance(['--open', '2']);
    u1();
    u2();
    u3();
    expect(urls).toEqual(['myapp://open/1']);
    expect(files).toEqual(['/tmp/doc.md']);
    expect(argsList).toEqual([['--open', '2']]);

    const http = new FakeNativeHttpController();
    http.when('GET', '/api/ping', { pong: true }, 200);
    const res = await http.handle('GET', '/api/ping');
    expect(res.status).toBe(200);
    expect(res.body).toEqual({ pong: true });
    http.verifyAllMatched();
    http.when('POST', '/api/unmatched', null, 204);
    expect(() => http.verifyAllMatched()).toThrow('Unmatched');
    await expect(http.handle('DELETE', '/api/unmocked')).rejects.toThrow('Unexpected');
    http.reset();
  });
});
