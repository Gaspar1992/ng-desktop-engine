import { TestBed } from '@angular/core/testing';
import {
  NativeDesktopService,
  NativeFileSystemService,
  NativeSecureStorageService,
} from '@ng-desktop/desktop';
import {
  ensureNgNativeBridge,
  type NativeHttpStreamEvent,
  type NativeWsEvent,
  provideNativePlatform,
} from '@ng-desktop/platform';
import { vi } from 'vitest';
import { WorkbenchApp } from './workbench.app';
import { workbenchConfig } from './workbench.config';
import { createSeedLogs, resolveLogRowHeight } from './workbench.models';
import { WorkbenchService } from './workbench.service';

describe('WorkbenchApp (v0.8.0 Desktop Workbench)', () => {
  beforeEach(async () => {
    await TestBed.configureTestingModule({
      imports: [WorkbenchApp],
      providers: [provideNativePlatform(), ...(workbenchConfig.providers ?? [])],
    }).compileComponents();
  });

  afterEach(() => {
    vi.restoreAllMocks();
  });

  it('creates 10,000 deterministic log entries with variable Fenwick row heights', () => {
    const logs = createSeedLogs(10_000);
    expect(logs.length).toBe(10_000);

    const errorLog = logs.find((entry) => entry.level === 'ERROR');
    const warnLog = logs.find((entry) => entry.level === 'WARN');
    const infoLog = logs.find((entry) => entry.level === 'INFO');
    expect(errorLog).toBeDefined();
    expect(warnLog).toBeDefined();
    expect(infoLog).toBeDefined();

    expect(resolveLogRowHeight(0, errorLog!)).toBe(84);
    expect(resolveLogRowHeight(0, warnLog!)).toBe(60);
    expect(resolveLogRowHeight(0, infoLog!)).toBe(44);
  });

  it('guards dirty edits with modal <ng-dialog> on closeRequest and supports Save/Discard/Cancel', () => {
    const fixture = TestBed.createComponent(WorkbenchApp);
    fixture.detectChanges();

    const wb = TestBed.inject(WorkbenchService);
    const desktop = TestBed.inject(NativeDesktopService);
    const closeSpy = vi.spyOn(desktop, 'closeWindow');

    expect(wb.dirty()).toBe(false);
    wb.updateActiveContent('# Modified heading\n');
    fixture.detectChanges();
    expect(wb.dirty()).toBe(true);
    expect(fixture.componentInstance.windowTitle()).toContain('*');

    wb.requestClose();
    expect(wb.closeDialogOpen()).toBe(true);
    expect(closeSpy).not.toHaveBeenCalled();

    wb.cancelClose();
    expect(wb.closeDialogOpen()).toBe(false);
    expect(wb.dirty()).toBe(true);

    wb.requestClose();
    wb.discardAndClose();
    expect(wb.closeDialogOpen()).toBe(false);
    expect(wb.dirty()).toBe(false);
    expect(closeSpy).toHaveBeenCalledWith('win');

    closeSpy.mockClear();
    wb.updateActiveContent('# Saved content\n');
    wb.requestClose();
    expect(wb.closeDialogOpen()).toBe(true);
    wb.saveAndClose();
    expect(wb.closeDialogOpen()).toBe(false);
    expect(wb.dirty()).toBe(false);
    expect(closeSpy).toHaveBeenCalledWith('win');
  });

  it('ingests dropped files via NativeDropTargetDirective and syncs kernel watcher updates', () => {
    const fixture = TestBed.createComponent(WorkbenchApp);
    fixture.detectChanges();

    const wb = TestBed.inject(WorkbenchService);
    const fs = TestBed.inject(NativeFileSystemService);
    const bridge = ensureNgNativeBridge();

    const filePath = '/tmp/workbench-dropped-notes.md';
    fs.writeText(filePath, 'initial dropped text');

    wb.handleFileDrop([filePath]);
    fixture.detectChanges();

    expect(wb.activeFile().path).toBe(filePath);
    expect(wb.activeFile().content).toBe('initial dropped text');
    expect(wb.watchedEvents().some((e) => e.includes(filePath))).toBe(true);

    fs.writeText(filePath, 'updated externally via watcher');
    vi.spyOn(bridge, 'fsPollChangedFiles').mockReturnValue([filePath]);
    const changed = wb.pollWatchedFiles();
    expect(changed).toEqual([filePath]);
    expect(wb.activeFile().content).toBe('updated externally via watcher');
  });

  it('filters 10,000 log rows via NativeComputeService and jumps via scrollToIndex', () => {
    const fixture = TestBed.createComponent(WorkbenchApp);
    fixture.detectChanges();

    const wb = TestBed.inject(WorkbenchService);
    wb.setTab('logs');
    fixture.detectChanges();

    expect(wb.filteredLogs().length).toBe(10_000);

    fixture.componentInstance.onLogQueryInput({ target: { value: 'sqlite-pool' } });
    fixture.detectChanges();
    expect(wb.filteredLogs().length).toBeGreaterThan(0);
    expect(wb.filteredLogs().length).toBeLessThanOrEqual(200);

    fixture.componentInstance.onLogQueryInput('');
    fixture.detectChanges();
    expect(wb.filteredLogs().length).toBe(10_000);

    const listCmp = fixture.componentInstance.logList();
    expect(listCmp).toBeDefined();
    fixture.componentInstance.jumpToLog(5000);
    expect(listCmp!.scrollTop()).toBeGreaterThan(0);
  });

  it('updates preferences controls, popover quick actions, menu shortcuts, and secondary inspector window', () => {
    const fixture = TestBed.createComponent(WorkbenchApp);
    fixture.detectChanges();

    const wb = TestBed.inject(WorkbenchService);
    const desktop = TestBed.inject(NativeDesktopService);

    fixture.componentInstance.onFontSizeChange({ value: 18 });
    fixture.componentInstance.onBackdropChange({ value: 2 });
    fixture.componentInstance.onThemeChange({ value: 1 });
    fixture.componentInstance.onWordWrapChange({ checked: false });
    fixture.componentInstance.onApiTokenInput({ value: 'tok_secret_123' });
    fixture.detectChanges();

    expect(wb.preferences().fontSize).toBe(18);
    expect(wb.preferences().backdrop).toBe('acrylic');
    expect(wb.preferences().theme).toBe('light');
    expect(wb.preferences().wordWrap).toBe(false);
    expect(wb.preferences().apiToken).toBe('tok_secret_123');

    wb.togglePopover();
    expect(wb.popoverOpen()).toBe(true);
    wb.updateActiveContent('line with trailing spaces   \n\n');
    wb.formatActiveDocument();
    expect(wb.popoverOpen()).toBe(false);
    expect(wb.activeFile().content).toBe('line with trailing spaces\n');

    expect(wb.inspectorOpen()).toBe(false);
    expect(desktop.triggerShortcut('Ctrl+I')).toBe(true);
    expect(wb.inspectorOpen()).toBe(true);
    wb.closeInspector();
    expect(wb.inspectorOpen()).toBe(false);
    expect(desktop.triggerShortcut('Ctrl+Shift+L')).toBe(true);
    expect(wb.activeTab()).toBe('logs');
    wb.setTab('preferences');
    expect(wb.activeTab()).toBe('preferences');
    wb.setTab('editor');
    expect(wb.activeTab()).toBe('editor');
  });

  it('switches documents without marking clean files dirty and wires popover anchor & flex inputs', () => {
    const fixture = TestBed.createComponent(WorkbenchApp);
    fixture.detectChanges();

    const wb = TestBed.inject(WorkbenchService);
    expect(wb.dirty()).toBe(false);
    expect(fixture.componentInstance.windowTitle()).toBe('NgDesktop Workbench — README.md');

    wb.selectFile('config');
    fixture.detectChanges();
    expect(wb.activeFile().name).toBe('workbench.json');
    expect(wb.dirty()).toBe(false);
    expect(fixture.componentInstance.windowTitle()).toBe('NgDesktop Workbench — workbench.json');

    wb.selectFile('readme');
    fixture.detectChanges();
    TestBed.flushEffects();
    expect(wb.activeFile().name).toBe('README.md');
    expect(wb.dirty()).toBe(false);

    const queue = ensureNgNativeBridge().__drainQueue();
    expect(queue).toContain('anchor btn_quick_actions');
    expect(queue).toContain('id btn_quick_actions');
    expect(queue).toContain('wb-flex-grow');
  });

  it('creates new disk-backed files, opens via native dialog, and saves as a new path', () => {
    const fixture = TestBed.createComponent(WorkbenchApp);
    fixture.detectChanges();

    const wb = TestBed.inject(WorkbenchService);
    const desktop = TestBed.inject(NativeDesktopService);
    const fs = TestBed.inject(NativeFileSystemService);

    const created = wb.createNewFile();
    expect(created.name).toBe('untitled-1.md');
    expect(wb.activeFile().id).toBe(created.id);
    expect(wb.dirty()).toBe(false);

    const externalPath = '/tmp/workbench-opened-via-dialog.md';
    fs.writeText(externalPath, '# Opened via dialog\n');
    vi.spyOn(desktop, 'openFileDialog').mockReturnValue(externalPath);
    wb.openFileFromDialog();
    expect(wb.activeFile().path).toBe(externalPath);
    expect(wb.activeFile().content).toBe('# Opened via dialog\n');

    wb.updateActiveContent('# Renamed & saved\n');
    expect(wb.dirty()).toBe(true);
    const saveAsPath = '/tmp/workbench-saved-as.md';
    vi.spyOn(desktop, 'saveFileDialog').mockReturnValue(saveAsPath);
    expect(wb.saveActiveFileAs()).toBe(true);
    expect(wb.activeFile().path).toBe(saveAsPath);
    expect(wb.activeFile().name).toBe('workbench-saved-as.md');
    expect(wb.dirty()).toBe(false);
    expect(fs.readText(saveAsPath)).toBe('# Renamed & saved\n');
  });

  it('auto-syncs clean files on pushed fs-changed events and preserves unsaved local edits', () => {
    const fixture = TestBed.createComponent(WorkbenchApp);
    fixture.detectChanges();

    const wb = TestBed.inject(WorkbenchService);
    const fs = TestBed.inject(NativeFileSystemService);
    const bridge = ensureNgNativeBridge();

    const readmePath = wb.activeFile().path;
    const diskStore = new Map<string, string>([[readmePath, '# Updated on disk\n']]);
    vi.spyOn(bridge, 'fsReadText').mockImplementation((p) => diskStore.get(p) ?? null);
    vi.spyOn(fs, 'readText').mockImplementation((p) => diskStore.get(p) ?? null);

    bridge.__dispatchEvent('__host__', 'fs-changed', {
      value: JSON.stringify([readmePath]),
    });
    expect(wb.activeFile().content).toBe('# Updated on disk\n');
    expect(wb.dirty()).toBe(false);
    expect(wb.statusMessage()).toContain('Auto-synced');

    // Dirty local buffer should be preserved when disk changes externally.
    wb.updateActiveContent('# Local unsaved draft\n');
    expect(wb.dirty()).toBe(true);
    diskStore.set(readmePath, '# Concurrent external write\n');
    bridge.__dispatchEvent('__host__', 'fs-changed', {
      value: JSON.stringify([readmePath]),
    });
    expect(wb.activeFile().content).toBe('# Local unsaved draft\n');
    expect(wb.activeFile().savedContent).toBe('# Concurrent external write\n');
    expect(wb.statusMessage()).toContain('local unsaved edits kept');
  });

  it('persists and clears telemetry tokens via NativeSecureStorageService and reacts to powerStatus', () => {
    const secureStorage = TestBed.inject(NativeSecureStorageService);
    secureStorage.setSecret('telemetry_api_token', 'hydrated-secret-99');

    const fixture = TestBed.createComponent(WorkbenchApp);
    fixture.detectChanges();
    const wb = TestBed.inject(WorkbenchService);
    expect(wb.preferences().apiToken).toBe('hydrated-secret-99');

    wb.updatePreference('apiToken', 'updated-secret-42');
    expect(wb.saveApiTokenToKeychain()).toBe(true);
    expect(secureStorage.getSecret('telemetry_api_token')).toBe('updated-secret-42');

    expect(wb.clearApiTokenFromKeychain()).toBe(true);
    expect(wb.preferences().apiToken).toBe('');
    expect(secureStorage.getSecret('telemetry_api_token')).toBeNull();

    const bridge = ensureNgNativeBridge();
    bridge.__dispatchEvent('__host__', 'power-changed', {
      onBattery: true,
      batteryPercent: 55,
      charging: false,
    });
    expect(wb.powerStatus().onBattery).toBe(true);
    expect(wb.powerStatus().batteryPercent).toBe(55);
  });

  it('streams logs via streamHttp and cancels cooperatively via cancelLogStream', () => {
    const bridge = ensureNgNativeBridge();
    vi.spyOn(bridge, 'httpStreamStart').mockReturnValue({ ok: true, streamId: 501 });
    const cancelSpy = vi.spyOn(bridge, 'httpStreamCancel').mockReturnValue(true);

    const fixture = TestBed.createComponent(WorkbenchApp);
    fixture.detectChanges();
    const wb = TestBed.inject(WorkbenchService);

    wb.startLogStream('http://127.0.0.1:8080/logs', true);
    expect(wb.streamStatus()).toBe('streaming');

    bridge.__dispatchEvent('__host__', 'http-stream-event', {
      streamId: 501,
      kind: 'chunk',
      data: 'line-one',
    } satisfies NativeHttpStreamEvent);
    expect(wb.streamChunks()).toEqual(['line-one']);

    wb.cancelLogStream();
    expect(cancelSpy).toHaveBeenCalledWith(501);
    expect(wb.streamStatus()).toBe('cancelled');
  });

  it('connects, sends, receives, and disconnects telemetry WebSockets', () => {
    const bridge = ensureNgNativeBridge();
    vi.spyOn(bridge, 'wsConnect').mockReturnValue({ ok: true, socketId: 88 });
    const sendSpy = vi.spyOn(bridge, 'wsSend').mockReturnValue(true);
    const closeSpy = vi.spyOn(bridge, 'wsClose').mockReturnValue(true);

    const fixture = TestBed.createComponent(WorkbenchApp);
    fixture.detectChanges();
    const wb = TestBed.inject(WorkbenchService);

    wb.connectTelemetrySocket('ws://127.0.0.1:9090/telemetry');
    expect(wb.wsState()).toBe('connecting');

    bridge.__dispatchEvent('__host__', 'ws-event', {
      socketId: 88,
      kind: 'open',
      url: 'ws://127.0.0.1:9090/telemetry',
    } satisfies NativeWsEvent);
    expect(wb.wsState()).toBe('open');

    expect(wb.sendTelemetryMessage('hello-telemetry')).toBe(true);
    expect(sendSpy).toHaveBeenCalledWith(88, 'hello-telemetry');

    bridge.__dispatchEvent('__host__', 'ws-event', {
      socketId: 88,
      kind: 'message',
      data: 'ack-telemetry',
    } satisfies NativeWsEvent);
    expect(wb.wsMessages()).toEqual(['ack-telemetry']);

    wb.disconnectTelemetrySocket();
    expect(closeSpy).toHaveBeenCalledWith(88, 1000, 'workbench-disconnect');
    expect(wb.wsState()).toBe('closed');
  });

  it('enumerates displays and toggles display wake locks', () => {
    const fixture = TestBed.createComponent(WorkbenchApp);
    fixture.detectChanges();
    const wb = TestBed.inject(WorkbenchService);

    expect(wb.monitors().length).toBeGreaterThanOrEqual(1);
    expect(wb.wakeLockActive()).toBe(false);
    expect(wb.toggleWakeLock()).toBe(true);
    expect(wb.wakeLockActive()).toBe(true);
    expect(wb.toggleWakeLock()).toBe(false);
    expect(wb.wakeLockActive()).toBe(false);
  });
});
