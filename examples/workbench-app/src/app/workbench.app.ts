import { Component, computed, DestroyRef, inject, viewChild } from '@angular/core';
import { NativeDesktopService, NativeDropTargetDirective } from '@ng-desktop/desktop';
import {
  NativeVirtualListComponent,
  NgBox,
  NgButton,
  NgCheckbox,
  NgDialog,
  NgHeaderBar,
  NgLabel,
  NgPaned,
  NgPasswordEntry,
  NgPopover,
  NgProgressBar,
  NgScroll,
  NgSelect,
  NgSlider,
  NgStack,
  NgTextView,
  NgWindow,
} from '@ng-desktop/platform';
import {
  BACKDROP_OPTIONS,
  type LogEntry,
  resolveLogRowHeight,
  THEME_OPTIONS,
} from './workbench.models';
import { WorkbenchService } from './workbench.service';

@Component({
  selector: 'app-workbench',
  imports: [
    NgWindow,
    NgHeaderBar,
    NgPaned,
    NgLabel,
    NgButton,
    NgPopover,
    NgBox,
    NgStack,
    NgScroll,
    NgTextView,
    NgSlider,
    NgSelect,
    NgCheckbox,
    NgPasswordEntry,
    NgProgressBar,
    NgDialog,
    NativeVirtualListComponent,
    NativeDropTargetDirective,
  ],
  templateUrl: './workbench.app.html',
})
export class WorkbenchApp {
  readonly wb = inject(WorkbenchService);
  private readonly desktop = inject(NativeDesktopService);
  private readonly destroyRef = inject(DestroyRef);

  readonly logList = viewChild<NativeVirtualListComponent<LogEntry>>('logList');

  readonly windowTitle = computed(() => {
    const file = this.wb.activeFile();
    const dirtySuffix = this.wb.dirty() ? ' *' : '';
    return `NgDesktop Workbench — ${file.name}${dirtySuffix}`;
  });

  readonly backdropIndex = computed(() =>
    Math.max(0, BACKDROP_OPTIONS.indexOf(this.wb.preferences().backdrop)),
  );

  readonly themeIndex = computed(() =>
    Math.max(0, THEME_OPTIONS.indexOf(this.wb.preferences().theme)),
  );

  readonly resolveLogHeight = resolveLogRowHeight;
  readonly trackLogBy = (_index: number, item: LogEntry): string => item.id;

  constructor() {
    this.desktop.setAppMenu(
      [
        { id: 'wb.save', label: 'Save Document', accelerator: 'Ctrl+S', enabled: true },
        { id: 'wb.inspector', label: 'Toggle Inspector', accelerator: 'Ctrl+I', enabled: true },
        { id: 'wb.quit', label: 'Quit Workbench', accelerator: 'Ctrl+Q', enabled: true },
      ],
      {
        'wb.save': () => this.wb.saveActiveFile(),
        'wb.inspector': () => this.wb.toggleInspector(),
        'wb.quit': () => this.wb.requestClose(),
      },
      { registerShortcuts: true },
    );

    this.desktop.bindShortcut(
      'Ctrl+Shift+L',
      'wb.focusLogs',
      () => this.wb.setTab('logs'),
      this.destroyRef,
    );
  }

  onEditorInput(event: unknown): void {
    this.wb.updateActiveContent(this.extractString(event));
  }

  onLogQueryInput(event: unknown): void {
    this.wb.logQuery.set(this.extractString(event));
  }

  onFontSizeChange(event: unknown): void {
    const parsed = this.extractNumber(event);
    if (parsed !== null) {
      this.wb.updatePreference('fontSize', Math.round(parsed));
    }
  }

  onBackdropChange(event: unknown): void {
    const idx = this.extractNumber(event);
    if (idx !== null) {
      const choice = BACKDROP_OPTIONS[Math.floor(idx)];
      if (choice) {
        this.wb.updatePreference('backdrop', choice);
      }
    }
  }

  onThemeChange(event: unknown): void {
    const idx = this.extractNumber(event);
    if (idx !== null) {
      const choice = THEME_OPTIONS[Math.floor(idx)];
      if (choice) {
        this.wb.updatePreference('theme', choice);
      }
    }
  }

  onWordWrapChange(event: unknown): void {
    const checked = this.extractBoolean(event);
    if (checked !== null) {
      this.wb.updatePreference('wordWrap', checked);
    }
  }

  onApiTokenInput(event: unknown): void {
    this.wb.updatePreference('apiToken', this.extractString(event));
  }

  jumpToLog(index: number): void {
    this.logList()?.scrollToIndex(index);
  }

  private extractString(event: unknown): string {
    if (typeof event === 'string') {
      return event;
    }
    if (!event || typeof event !== 'object') {
      return '';
    }
    const obj = event as Record<string, unknown>;
    if (typeof obj['value'] === 'string') {
      return obj['value'];
    }
    const target = obj['target'] as Record<string, unknown> | undefined;
    if (target && typeof target['value'] === 'string') {
      return target['value'];
    }
    return '';
  }

  private extractNumber(event: unknown): number | null {
    if (typeof event === 'number' && Number.isFinite(event)) {
      return event;
    }
    if (!event || typeof event !== 'object') {
      return null;
    }
    const obj = event as Record<string, unknown>;
    const candidate =
      obj['value'] ?? (obj['target'] as Record<string, unknown> | undefined)?.['value'];
    const num = Number(candidate);
    return Number.isFinite(num) ? num : null;
  }

  private extractBoolean(event: unknown): boolean | null {
    if (typeof event === 'boolean') {
      return event;
    }
    if (!event || typeof event !== 'object') {
      return null;
    }
    const obj = event as Record<string, unknown>;
    const target = obj['target'] as Record<string, unknown> | undefined;
    const raw = obj['checked'] ?? obj['value'] ?? target?.['checked'] ?? target?.['value'];
    if (typeof raw === 'boolean') {
      return raw;
    }
    if (typeof raw === 'string') {
      return raw === 'true' || raw === '1';
    }
    return null;
  }
}
