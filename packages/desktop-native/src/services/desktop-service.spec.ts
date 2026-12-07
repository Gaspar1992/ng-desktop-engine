import { Component, DestroyRef } from '@angular/core';
import { TestBed } from '@angular/core/testing';
import { ensureNgNativeBridge, type NativeDragStartResult } from '@ng-desktop/platform';
import { NativeComputeService } from './compute-service';
import { NativeDesktopService, provideNativeDesktop } from './desktop-service';
import { NativeDisplayService } from './display-service';
import { NativeDragSourceDirective } from '../directives/drag-source.directive';
import { NativeDropTargetDirective } from '../directives/drop-target.directive';
import { NativeFileSystemService } from './fs-service';
import { NativeNetworkService } from './network-service';
import { NativePowerService } from './power-service';
import { NativeSecureStorageService } from './secure-storage-service';
import { NativeSqliteService } from './sqlite-service';

describe('@ng-desktop/desktop Nivel 1-3 services', () => {
  beforeEach(() => {
    globalThis.__NG_NATIVE__ = undefined;
    ensureNgNativeBridge().__drainQueue();
    TestBed.configureTestingModule({
      providers: [provideNativeDesktop()],
    });
  });

  it('provides NativeComputeService for fuzzy filtering and deterministic FNV-1a hashing', () => {
    const compute = TestBed.inject(NativeComputeService);
    const items = [
      { id: 1, name: 'Alpha' },
      { id: 4, name: 'Bravo' },
      { id: 25, name: 'Delta' },
      { id: 26, name: 'Deluxe' },
    ];

    const filtered = compute.fuzzyFilter(items, (i) => i.name, 'delta', 3);
    expect(filtered[0]?.item.id).toBe(25);
    expect(filtered[0]?.score).toBe(1000);

    const sub = compute.fuzzyFilterStrings(['alpha', 'delta', 'deluxe'], 'del', 5);
    expect(sub.map((m) => m.value)).toEqual(['delta', 'deluxe']);

    const hashA = compute.hash('ng-native-engine');
    const hashB = compute.hash('ng-native-engine');
    expect(hashA).toHaveLength(16);
    expect(hashA).toBe(hashB);
  });

  it('provides NativeFileSystemService with XDG path validation, atomic JSON I/O, and reactive file watching', () => {
    const fs = TestBed.inject(NativeFileSystemService);

    const cfgPath = fs.resolveXdgPath('config', 'settings/theme.json');
    expect(cfgPath).toContain('.config/ng-desktop-app/settings/theme.json');
    expect(() => fs.resolveXdgPath('config', '../etc/passwd')).toThrow();

    const watched = fs.watchJson<{ theme: string }>(cfgPath, { theme: 'dark' });
    expect(watched.value()).toEqual({ theme: 'dark' });

    expect(fs.writeJson(cfgPath, { theme: 'light' })).toBe(true);
    expect(watched.value()).toEqual({ theme: 'light' });
  });

  it('parses dropped file paths in NativeDropTargetDirective', () => {
    expect(NativeDropTargetDirective.extractPaths('/tmp/a.json\n/tmp/b.json')).toEqual([
      '/tmp/a.json',
      '/tmp/b.json',
    ]);
    expect(
      NativeDropTargetDirective.extractPaths({ paths: ['/home/user/favorites.json'] }),
    ).toEqual(['/home/user/favorites.json']);
    expect(
      NativeDropTargetDirective.extractPaths({ value: '/tmp/drop1.json,/tmp/drop2.json' }),
    ).toEqual(['/tmp/drop1.json', '/tmp/drop2.json']);
  });

  it('integrates NativeDesktopService, NativeSqliteService, and NativeNetworkService', () => {
    const desktop = TestBed.inject(NativeDesktopService);
    const sqlite = TestBed.inject(NativeSqliteService);
    const network = TestBed.inject(NativeNetworkService);

    expect(desktop.toggleTheme()).toBe('light');
    desktop.setTheme('dark');
    expect(desktop.theme()).toBe('dark');

    sqlite.execute('CREATE TABLE IF NOT EXISTS desktop_notes (id TEXT PRIMARY KEY, title TEXT)');
    sqlite.execute('DELETE FROM desktop_notes');
    const live = sqlite.liveQuery<{ id: string; title: string }>(
      'SELECT * FROM desktop_notes ORDER BY id ASC',
    );
    sqlite.execute("INSERT OR REPLACE INTO desktop_notes (id, title) VALUES ('1', 'Nivel 3')");
    expect(live.count()).toBe(1);
    expect(live.rows()[0]?.title).toBe('Nivel 3');

    network.setOnlineStatus(false, true);
    expect(network.isOnline()).toBe(false);
    expect(network.connectivity()).toBe('offline');
    network.setOnlineStatus(true, false);
    expect(network.isOnline()).toBe(true);
  });

  it('persists window geometry and manages application menus, tray state, and keyboard shortcuts', () => {
    const desktop = TestBed.inject(NativeDesktopService);

    const saved = desktop.saveWindowGeometry({
      width: 1280,
      height: 840,
      x: 100,
      y: 60,
      maximized: true,
    });
    expect(saved).toEqual({
      width: 1280,
      height: 840,
      x: 100,
      y: 60,
      maximized: true,
    });
    expect(desktop.loadWindowGeometry()).toEqual(saved);

    let refreshed = false;
    let cleared = false;
    desktop.setAppMenu(
      [
        { id: 'refresh', label: 'Refresh', accelerator: '<Control>r', enabled: true },
        { id: 'disabled-item', label: 'Disabled', enabled: false },
      ],
      {
        refresh: () => {
          refreshed = true;
        },
        'disabled-item': () => {
          cleared = true;
        },
      },
    );
    expect(desktop.appMenu()).toHaveLength(2);
    expect(desktop.triggerMenuAction('refresh')).toBe(true);
    expect(refreshed).toBe(true);
    expect(desktop.triggerMenuAction('disabled-item')).toBe(false);
    expect(cleared).toBe(false);

    const tray = desktop.setTray({
      visible: true,
      icon: 'desktop-tray',
      tooltip: 'App Active',
      menuItems: desktop.appMenu(),
    });
    expect(tray.visible).toBe(true);
    expect(tray.tooltip).toBe('App Active');

    let searched = false;
    desktop.registerShortcut('<Control>f', 'focus-search', () => {
      searched = true;
    });
    expect(desktop.shortcuts()).toEqual([{ accelerator: '<Control>f', actionId: 'focus-search' }]);
    expect(desktop.triggerShortcut('<Control>f')).toBe(true);
    expect(searched).toBe(true);

    desktop.unregisterShortcut('<Control>f');
    expect(desktop.shortcuts()).toEqual([]);
    expect(desktop.triggerShortcut('<Control>f')).toBe(false);
  });

  it('tracks window resize/focus and scroll/scrollBottom desktop helper events', () => {
    const desktop = TestBed.inject(NativeDesktopService);
    const bridge = ensureNgNativeBridge();

    const resized: Array<{ width: number; height: number; maximized: boolean }> = [];
    const focuses: boolean[] = [];
    const scrolls: Array<{ scrollTop: number; progress: number }> = [];
    let bottomHits = 0;

    const unResize = desktop.onWindowResize((ev) => resized.push(ev), 'win');
    const unFocus = desktop.onWindowFocusChange((f) => focuses.push(f), 'win');
    const unScroll = desktop.onScroll('scroll', (ev) =>
      scrolls.push({ scrollTop: ev.scrollTop, progress: ev.progress }),
    );
    const unBottom = desktop.onScrollBottom('scroll', () => {
      bottomHits += 1;
    });

    bridge.__dispatchEvent('win', 'resize', {
      value: '{"width":1600,"height":900,"maximized":true}',
    });
    expect(resized).toEqual([{ width: 1600, height: 900, maximized: true }]);
    expect(desktop.windowGeometry()).toMatchObject({ width: 1600, height: 900, maximized: true });

    bridge.__dispatchEvent('win', 'blur', { value: false });
    bridge.__dispatchEvent('win', 'focus', { value: true });
    expect(focuses).toEqual([false, true]);
    expect(desktop.windowFocused()).toBe(true);

    bridge.__dispatchEvent('scroll', 'scroll', {
      value:
        '{"scrollTop":240,"scrollHeight":960,"clientHeight":480,"atTop":false,"atBottom":false,"progress":0.5}',
    });
    bridge.__dispatchEvent('scroll', 'scroll-bottom', {});
    expect(scrolls).toEqual([{ scrollTop: 240, progress: 0.5 }]);
    expect(bottomHits).toBe(1);

    unResize();
    unFocus();
    unScroll();
    unBottom();

    const closeEvents: boolean[] = [];
    const unClose = desktop.onWindowCloseRequest((ev) => closeEvents.push(ev.preventable), {
      preventClose: true,
    });
    expect(bridge.__drainQueue()).toContain('attr win prevent-close true');

    bridge.__dispatchEvent('win', 'close-request', { value: '{"preventable":true}' });
    expect(closeEvents).toEqual([true]);

    desktop.closeWindow('win');
    expect(bridge.__drainQueue()).toContain('attr win close-window true');

    unClose();
    expect(bridge.__drainQueue()).toContain('attr win prevent-close false');

    expect(
      desktop.confirmDialog({
        title: 'Discard changes?',
        message: 'You have unsaved notes.',
        defaultConfirmed: true,
      }),
    ).toBe(true);
    desktop.setNextConfirmDialogResponse(false);
    expect(
      desktop.confirmDialog({
        title: 'Overwrite file?',
        message: 'Target already exists.',
        defaultConfirmed: true,
      }),
    ).toBe(false);
  });

  it('auto-syncs pushed fs-changed events, window focus/resize signals, and keydown shortcuts', () => {
    const bridge = ensureNgNativeBridge();
    const desktop = TestBed.inject(NativeDesktopService);
    const fs = TestBed.inject(NativeFileSystemService);

    const filePath = fs.resolveXdgPath('data', 'notes/auto.txt');
    const watched = fs.watchFile(filePath, 'initial');

    fs.writeText(filePath, 'v1');
    expect(watched.value()).toBe('v1');

    const batches: Array<readonly string[]> = [];
    const unFs = fs.onFilesChanged((paths) => batches.push(paths));

    // Simulate an external OS write where the file changes without calling refreshWatchedFiles().
    const storage = new Map<string, string>();
    storage.set(filePath, 'v2-external');
    vi.spyOn(bridge, 'fsReadText').mockImplementation((p) => storage.get(p) ?? null);

    bridge.__dispatchEvent('__host__', 'fs-changed', {
      value: JSON.stringify([filePath]),
    });
    expect(watched.value()).toBe('v2-external');
    expect(batches).toEqual([[filePath]]);
    unFs();

    // Window focus/blur/resize signals update automatically without calling onWindowFocusChange/onWindowResize.
    bridge.__dispatchEvent('win', 'blur', { value: false });
    expect(desktop.windowFocused()).toBe(false);
    bridge.__dispatchEvent('win', 'focus', { value: true });
    expect(desktop.windowFocused()).toBe(true);
    bridge.__dispatchEvent('win', 'resize', {
      value: '{"width":1440,"height":900,"maximized":false}',
    });
    expect(desktop.windowGeometry()).toMatchObject({ width: 1440, height: 900, maximized: false });

    // Keydown events on 'win' dispatch registered keyboard shortcuts automatically.
    let savedHits = 0;
    const disposeShortcut = desktop.bindShortcut('<Control>s', 'file.save', () => {
      savedHits += 1;
    });
    bridge.__dispatchEvent('win', 'keydown', {
      value: '{"key":"Control_L","ctrlKey":true,"shiftKey":false,"altKey":false,"metaKey":false}',
    });
    expect(savedHits).toBe(0);
    bridge.__dispatchEvent('win', 'keydown', {
      value: '{"key":"s","ctrlKey":true,"shiftKey":false,"altKey":false,"metaKey":false}',
    });
    expect(savedHits).toBe(1);
    disposeShortcut();
  });

  it('subscribes to OS theme, clipboard, network, display scale, and menu/tray host events', () => {
    const bridge = ensureNgNativeBridge();
    const watchSpy = vi.spyOn(bridge, 'watchClipboard');
    const desktop = TestBed.inject(NativeDesktopService);
    const network = TestBed.inject(NativeNetworkService);

    const themes: string[] = [];
    const unTheme = desktop.onThemeChange((mode) => themes.push(mode));
    bridge.__dispatchEvent('__host__', 'theme-changed', { value: '{"theme":"light"}' });
    expect(desktop.theme()).toBe('light');
    expect(themes).toEqual(['light']);
    unTheme();

    const clips: string[] = [];
    const unClip = desktop.onClipboardChange((text) => clips.push(text));
    expect(watchSpy).toHaveBeenCalledWith(true);
    bridge.__dispatchEvent('__host__', 'clipboard-changed', { value: '{"text":"copied text"}' });
    expect(desktop.clipboardText()).toBe('copied text');
    expect(clips).toEqual(['copied text']);
    unClip();
    expect(watchSpy).toHaveBeenCalledWith(false);

    const netEvents: Array<{ online: boolean; metered: boolean; connectivity: string }> = [];
    const unNet = network.onNetworkChange((ev) => netEvents.push(ev));
    bridge.__dispatchEvent('__host__', 'network-changed', {
      value: '{"online":true,"metered":true}',
    });
    expect(network.isOnline()).toBe(true);
    expect(network.isMetered()).toBe(true);
    expect(network.connectivity()).toBe('limited');
    expect(netEvents).toEqual([{ online: true, metered: true, connectivity: 'limited' }]);
    unNet();

    const displays: Array<{ scaleFactor: number; width: number; height: number }> = [];
    const unDisplay = desktop.onDisplayChange((ev) => displays.push(ev));
    bridge.__dispatchEvent('win', 'display-changed', {
      value: '{"scaleFactor":2,"width":1920,"height":1080}',
    });
    expect(desktop.displayScaleFactor()).toBe(2);
    expect(displays).toEqual([{ scaleFactor: 2, width: 1920, height: 1080 }]);
    unDisplay();

    let menuHits = 0;
    const menuIds: string[] = [];
    const trayIds: string[] = [];
    desktop.setAppMenu([{ id: 'app.about', label: 'About' }], {
      'app.about': () => {
        menuHits += 1;
      },
    });
    const unMenu = desktop.onMenuAction((id) => menuIds.push(id));
    const unTray = desktop.onTrayAction((id) => trayIds.push(id));

    bridge.__dispatchEvent('__host__', 'menu-action', { value: '{"actionId":"app.about"}' });
    bridge.__dispatchEvent('__host__', 'tray-action', { value: '{"actionId":"app.about"}' });
    expect(menuHits).toBe(2);
    expect(menuIds).toEqual(['app.about']);
    expect(trayIds).toEqual(['app.about']);

    unMenu();
    unTray();
  });

  it('propagates physical OS tray driver/attached metadata and separator menu items', () => {
    const bridge = ensureNgNativeBridge();
    const setTraySpy = vi.spyOn(bridge, 'setTrayState').mockReturnValue({
      visible: true,
      icon: 'tray-icon',
      tooltip: 'Running',
      menuItems: [
        { id: 'open', label: 'Open', enabled: true },
        { id: 'sep', label: '---', enabled: true },
      ],
      driver: 'linux-dbus-sni',
      attached: true,
    });

    const desktop = TestBed.inject(NativeDesktopService);
    const next = desktop.setTray({
      visible: true,
      icon: 'tray-icon',
      tooltip: 'Running',
      menuItems: [
        { id: 'open', label: 'Open', enabled: true },
        { id: 'sep', label: '---', enabled: true },
      ],
    });

    expect(setTraySpy).toHaveBeenCalledOnce();
    expect(next.driver).toBe('linux-dbus-sni');
    expect(next.attached).toBe(true);
    expect(desktop.trayState().attached).toBe(true);
  });

  it('auto-cleans OS event subscriptions when DestroyRef destroys', () => {
    const bridge = ensureNgNativeBridge();
    const watchSpy = vi.spyOn(bridge, 'watchClipboard');
    const desktop = TestBed.inject(NativeDesktopService);
    const network = TestBed.inject(NativeNetworkService);
    const fs = TestBed.inject(NativeFileSystemService);

    const destroyCallbacks: Array<() => void> = [];
    const mockDestroyRef = {
      onDestroy(cb: () => void) {
        destroyCallbacks.push(cb);
        return () => {};
      },
    } as unknown as DestroyRef;

    let themeHits = 0;
    let clipHits = 0;
    let netHits = 0;
    let fsHits = 0;

    desktop.onThemeChange(() => {
      themeHits += 1;
    }, mockDestroyRef);
    desktop.onClipboardChange(() => {
      clipHits += 1;
    }, mockDestroyRef);
    network.onNetworkChange(() => {
      netHits += 1;
    }, mockDestroyRef);
    fs.onFilesChanged(() => {
      fsHits += 1;
    }, mockDestroyRef);

    expect(watchSpy).toHaveBeenCalledWith(true);
    expect(destroyCallbacks.length).toBe(4);

    // Trigger destroy callbacks (simulating component destruction).
    for (const cb of destroyCallbacks) {
      cb();
    }
    expect(watchSpy).toHaveBeenCalledWith(false);

    bridge.__dispatchEvent('__host__', 'theme-changed', { value: '{"theme":"light"}' });
    bridge.__dispatchEvent('__host__', 'clipboard-changed', { value: '{"text":"after"}' });
    bridge.__dispatchEvent('__host__', 'network-changed', {
      value: '{"online":false,"metered":false}',
    });
    bridge.__dispatchEvent('__host__', 'fs-changed', { value: '["/tmp/after.txt"]' });

    expect(themeHits).toBe(0);
    expect(clipHits).toBe(0);
    expect(netHits).toBe(0);
    expect(fsHits).toBe(0);
  });

  it('manages NativeSecureStorageService secrets and reactive OS powerStatus updates', () => {
    const bridge = ensureNgNativeBridge();
    const secrets = TestBed.inject(NativeSecureStorageService);
    const desktop = TestBed.inject(NativeDesktopService);

    expect(secrets.hasSecret('api_key')).toBe(false);
    expect(secrets.setSecret('api_key', 'tok_phase20')).toBe(true);
    expect(secrets.hasSecret('api_key')).toBe(true);
    expect(secrets.getSecret('api_key')).toBe('tok_phase20');
    expect(secrets.deleteSecret('api_key')).toBe(true);
    expect(secrets.getSecret('api_key')).toBeNull();

    const destroyCallbacks: Array<() => void> = [];
    const mockDestroyRef = {
      onDestroy(cb: () => void) {
        destroyCallbacks.push(cb);
        return () => {};
      },
    } as unknown as DestroyRef;

    const powerEvents: Array<{
      onBattery: boolean;
      batteryPercent: number | null;
      charging: boolean;
    }> = [];
    desktop.onPowerChange((status) => powerEvents.push(status), mockDestroyRef);

    bridge.__dispatchEvent('__host__', 'power-changed', {
      value: '{"onBattery":true,"batteryPercent":74,"charging":false}',
    });
    expect(desktop.powerStatus()).toEqual({
      onBattery: true,
      batteryPercent: 74,
      charging: false,
    });
    expect(powerEvents).toEqual([{ onBattery: true, batteryPercent: 74, charging: false }]);

    for (const cb of destroyCallbacks) {
      cb();
    }
    bridge.__dispatchEvent('__host__', 'power-changed', {
      value: '{"onBattery":false,"batteryPercent":80,"charging":true}',
    });
    expect(powerEvents.length).toBe(1);
  });

  it('enumerates monitors and manages idempotent/DestroyRef wake-lock guards', () => {
    const desktop = TestBed.inject(NativeDesktopService);

    const monitors = desktop.listMonitors();
    expect(monitors.length).toBeGreaterThanOrEqual(1);
    expect(monitors[0]?.width).toBeGreaterThan(0);

    const destroyCallbacks: Array<() => void> = [];
    const mockDestroyRef = {
      onDestroy(cb: () => void) {
        destroyCallbacks.push(cb);
        return () => {};
      },
    } as unknown as DestroyRef;

    const release1 = desktop.acquireWakeLock('display', 'Presentation');
    expect(desktop.wakeLockCount()).toBe(1);
    const release2 = desktop.acquireWakeLock('system', 'Background sync', mockDestroyRef);
    expect(desktop.wakeLockCount()).toBe(2);

    release1();
    release1(); // idempotent
    expect(desktop.wakeLockCount()).toBe(1);

    for (const cb of destroyCallbacks) {
      cb();
    }
    expect(desktop.wakeLockCount()).toBe(0);
    release2();
    expect(desktop.wakeLockCount()).toBe(0);
  });

  it('keeps NativePowerService and NativeDisplayService synchronized with NativeDesktopService facade', () => {
    const desktop = TestBed.inject(NativeDesktopService);
    const power = TestBed.inject(NativePowerService);
    const display = TestBed.inject(NativeDisplayService);

    expect(display.listMonitors()).toEqual(desktop.listMonitors());
    const rel = power.acquireWakeLock('display', 'Direct service lock');
    expect(power.wakeLockCount()).toBe(1);
    expect(desktop.wakeLockCount()).toBe(1);
    rel();
    expect(power.wakeLockCount()).toBe(0);
    expect(desktop.wakeLockCount()).toBe(0);
  });

  it('supports FFI clipboard images/files and outgoing drag-and-drop via NativeDragSourceDirective', () => {
    const desktop = TestBed.inject(NativeDesktopService);
    const pngB64 = 'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAAC0lEQVR4nGNgAAIAAAUAAXpeqz8=';

    expect(desktop.getClipboardImage()).toBeNull();
    expect(desktop.setClipboardImage(pngB64)).toBe(true);
    expect(desktop.getClipboardImage()).toBe(pngB64);

    expect(desktop.getClipboardFiles()).toEqual([]);
    expect(desktop.setClipboardFiles(['/tmp/report.pdf', '/tmp/chart.png'])).toBe(true);
    expect(desktop.getClipboardFiles()).toEqual(['/tmp/report.pdf', '/tmp/chart.png']);

    const directDrag = desktop.startDrag({ kind: 'text', text: 'dragged snippet' });
    expect(directDrag).toEqual({
      started: true,
      itemCount: 1,
      driver: 'headless-memory',
    });

    @Component({
      imports: [NativeDragSourceDirective],
      template: `<div
        [ngNativeDragSource]="['/tmp/export.csv']"
        (dragStarted)="onDrag($event)"
      ></div>`,
    })
    class DragHostComponent {
      started: NativeDragStartResult | null = null;
      onDrag(res: NativeDragStartResult): void {
        this.started = res;
      }
    }

    const fixture = TestBed.createComponent(DragHostComponent);
    fixture.detectChanges();
    const divEl = fixture.nativeElement.querySelector('div') as HTMLElement;
    expect(divEl.getAttribute('drag-source')).toBe('true');
    divEl.dispatchEvent(new Event('dragstart'));
    expect(fixture.componentInstance.started).toEqual({
      started: true,
      itemCount: 1,
      driver: 'headless-memory',
    });
  });

  it('tracks open-url, open-file, and second-instance host events with DestroyRef cleanup', () => {
    const bridge = ensureNgNativeBridge();
    TestBed.configureTestingModule({ providers: [NativeDesktopService] });
    const desktop = TestBed.inject(NativeDesktopService);

    const urls: string[] = [];
    const files: string[] = [];
    const secondInstances: Array<{
      urls: readonly string[];
      files: readonly string[];
      cwd: string;
    }> = [];

    let destroyedCb: (() => void) | undefined;
    const mockDestroyRef = {
      onDestroy: (cb: () => void) => {
        destroyedCb = cb;
        return () => {};
      },
    } as never;

    const unUrl = desktop.onOpenUrl((u) => urls.push(u), mockDestroyRef);
    const unFile = desktop.onOpenFile((p) => files.push(p));
    const unSecond = desktop.onSecondInstance((ev) => secondInstances.push(ev));

    bridge.__dispatchEvent('__host__', 'open-url', {
      value: '{"url":"myapp://pokemon/25?tab=stats"}',
    });
    bridge.__dispatchEvent('__host__', 'open-file', {
      value: '{"path":"/tmp/notes.ngdoc"}',
    });
    bridge.__dispatchEvent('__host__', 'second-instance', {
      value:
        '{"args":["myapp://pokemon/25","/tmp/notes.ngdoc"],"urls":["myapp://pokemon/25"],"files":["/tmp/notes.ngdoc"],"cwd":"/tmp"}',
    });

    expect(desktop.lastOpenedUrl()).toBe('myapp://pokemon/25?tab=stats');
    expect(desktop.lastOpenedFile()).toBe('/tmp/notes.ngdoc');
    expect(urls).toEqual(['myapp://pokemon/25?tab=stats']);
    expect(files).toEqual(['/tmp/notes.ngdoc']);
    expect(secondInstances).toHaveLength(1);
    expect(secondInstances[0]?.cwd).toBe('/tmp');

    destroyedCb?.();
    unUrl();
    unFile();
    unSecond();

    bridge.__dispatchEvent('__host__', 'open-url', { value: '{"url":"myapp://ignored"}' });
    expect(urls).toEqual(['myapp://pokemon/25?tab=stats']);
  });

  it('registers global shortcuts and dispatches actionable notification callbacks', () => {
    const bridge = ensureNgNativeBridge();
    TestBed.configureTestingModule({ providers: [NativeDesktopService] });
    const desktop = TestBed.inject(NativeDesktopService);

    let shortcutTriggered = 0;
    const globalEvents: Array<{ accelerator: string; actionId: string }> = [];
    const notifActions: Array<{ notificationId: string; actionId: string; replyText?: string }> =
      [];
    const notifClosed: Array<{ notificationId: string; reason: string }> = [];

    const unReg = desktop.registerGlobalShortcut(
      'CommandOrControl+Shift+K',
      'quick-capture',
      () => {
        shortcutTriggered += 1;
      },
    );
    expect(desktop.globalShortcuts()).toEqual([
      { accelerator: 'CommandOrControl+Shift+K', actionId: 'quick-capture' },
    ]);

    const unGlobal = desktop.onGlobalShortcut((ev) => globalEvents.push(ev));
    const unNotifAct = desktop.onNotificationAction((ev) => notifActions.push(ev));
    const unNotifClose = desktop.onNotificationClosed((ev) => notifClosed.push(ev));

    const sent = desktop.sendRichNotification({
      title: 'Incoming Message',
      body: 'Reply inline',
      urgency: 'critical',
      actions: [{ id: 'open', label: 'Open' }],
      replyPlaceholder: 'Type reply...',
    });
    expect(sent.id).toContain('notif-');

    bridge.__dispatchEvent('__host__', 'global-shortcut', {
      value: '{"accelerator":"CommandOrControl+Shift+K","actionId":"quick-capture"}',
    });
    bridge.__dispatchEvent('__host__', 'notification-action', {
      value: `{"notificationId":"${sent.id}","actionId":"reply","replyText":"Sounds good!"}`,
    });
    bridge.__dispatchEvent('__host__', 'notification-closed', {
      value: `{"notificationId":"${sent.id}","reason":"dismissed"}`,
    });

    expect(shortcutTriggered).toBe(1);
    expect(globalEvents).toEqual([
      { accelerator: 'CommandOrControl+Shift+K', actionId: 'quick-capture' },
    ]);
    expect(notifActions).toEqual([
      { notificationId: sent.id, actionId: 'reply', replyText: 'Sounds good!' },
    ]);
    expect(notifClosed).toEqual([{ notificationId: sent.id, reason: 'dismissed' }]);
    expect(desktop.dismissNotification(sent.id)).toBe(true);

    unGlobal();
    unNotifAct();
    unNotifClose();
    unReg();
    expect(desktop.globalShortcuts()).toEqual([]);
  });
});
