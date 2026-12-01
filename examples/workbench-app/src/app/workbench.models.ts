export type WorkbenchTab = 'editor' | 'logs' | 'preferences';

export type LogLevel = 'INFO' | 'WARN' | 'ERROR' | 'DEBUG';

export type WorkbenchBackdrop = 'none' | 'mica' | 'acrylic' | 'vibrancy';

export type WorkbenchTheme = 'system' | 'light' | 'dark';

export interface WorkbenchFile {
  id: string;
  name: string;
  path: string;
  content: string;
  savedContent: string;
  updatedAt: string;
  source: 'workspace' | 'dropped' | 'watched';
}

export interface LogEntry {
  id: string;
  seq: number;
  level: LogLevel;
  subsystem: string;
  message: string;
  details?: string;
  timestamp: string;
}

export interface WorkbenchPreferences {
  fontSize: number;
  backdrop: WorkbenchBackdrop;
  theme: WorkbenchTheme;
  wordWrap: boolean;
  apiToken: string;
  syncProgress: number;
}

export const BACKDROP_OPTIONS: readonly WorkbenchBackdrop[] = [
  'none',
  'mica',
  'acrylic',
  'vibrancy',
] as const;

export const THEME_OPTIONS: readonly WorkbenchTheme[] = ['system', 'light', 'dark'] as const;

const SUBSYSTEMS = ['gtk4-host', 'vdom-bridge', 'fs-watcher', 'sqlite-pool', 'compute'] as const;

/**
 * Generates deterministic variable-height log entries for stress-testing `<ng-virtual-list>`
 * with 10,000+ rows and `FenwickOffsetTree` prefix-sum lookups.
 */
export function createSeedLogs(count = 10_000): LogEntry[] {
  const entries: LogEntry[] = new Array<LogEntry>(count);
  for (let i = 0; i < count; i++) {
    const seq = i + 1;
    const subsystem = SUBSYSTEMS[i % SUBSYSTEMS.length];
    let level: LogLevel = 'INFO';
    let details: string | undefined;

    if (seq % 17 === 0) {
      level = 'ERROR';
      details = `Stack trace frame #${seq}: native handle timeout in ${subsystem} worker pool`;
    } else if (seq % 7 === 0) {
      level = 'WARN';
    } else if (seq % 5 === 0) {
      level = 'DEBUG';
    }

    const minutes = String(Math.floor(i / 60) % 60).padStart(2, '0');
    const seconds = String(i % 60).padStart(2, '0');
    entries[i] = {
      id: `log-${seq}`,
      seq,
      level,
      subsystem,
      message: `[#${seq}] ${subsystem}: processed frame batch (${level})`,
      details,
      timestamp: `08:${minutes}:${seconds}`,
    };
  }
  return entries;
}

/**
 * Variable row-height resolver matching each log entry's rendered density so `<ng-virtual-list>`
 * exercises Fenwick tree variable-height offsets accurately.
 */
export function resolveLogRowHeight(_index: number, item: LogEntry): number {
  if (item.details) {
    return 84;
  }
  if (item.level === 'WARN') {
    return 60;
  }
  return 44;
}

export function createSeedFiles(): WorkbenchFile[] {
  const readme = [
    '# NgDesktop Workbench',
    '',
    'This studio exercises multi-window, modal close guards, drag-and-drop,',
    'kernel file watchers, and 10,000-row variable-height virtual scrolling.',
  ].join('\n');

  const configJson = JSON.stringify(
    {
      appId: 'com.ngdesktop.workbench',
      version: '0.8.0',
      features: ['multi-window', 'drop-target', 'fs-watch', 'fenwick-virtual-list'],
    },
    null,
    2,
  );

  return [
    {
      id: 'readme',
      name: 'README.md',
      path: 'workspace/README.md',
      content: readme,
      savedContent: readme,
      updatedAt: '08:00:00',
      source: 'workspace',
    },
    {
      id: 'config',
      name: 'workbench.json',
      path: 'workspace/workbench.json',
      content: configJson,
      savedContent: configJson,
      updatedAt: '08:00:00',
      source: 'workspace',
    },
  ];
}
