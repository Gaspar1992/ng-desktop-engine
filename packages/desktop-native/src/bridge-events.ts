import { DestroyRef, inject } from '@angular/core';

const BARE_MODIFIER_KEYS = new Set([
  'control',
  'control_l',
  'control_r',
  'shift',
  'shift_l',
  'shift_r',
  'alt',
  'alt_l',
  'alt_r',
  'super',
  'super_l',
  'super_r',
  'meta',
  'meta_l',
  'meta_r',
]);

/** Extracts a JSON object from a native bridge event payload or `{ value: string }` wrapper. */
export function parseBridgePayloadObject(raw: unknown): Record<string, unknown> {
  const tryParse = (candidate: unknown): Record<string, unknown> | null => {
    if (typeof candidate !== 'string') return null;
    const trimmed = candidate.trim();
    if (!trimmed.startsWith('{') || !trimmed.endsWith('}')) return null;
    try {
      const parsed = JSON.parse(trimmed) as unknown;
      return parsed && typeof parsed === 'object' && !Array.isArray(parsed)
        ? (parsed as Record<string, unknown>)
        : null;
    } catch {
      return null;
    }
  };
  const direct = tryParse(raw);
  if (direct) return direct;
  if (raw && typeof raw === 'object' && !Array.isArray(raw)) {
    const obj = raw as Record<string, unknown>;
    const nested = tryParse(obj['value']);
    return nested ? { ...obj, ...nested } : obj;
  }
  return {};
}

/** Converts a native `keydown` payload into a normalized GTK accelerator string (e.g. `<Control>s`). */
export function formatKeyEventAccelerator(raw: unknown): string | null {
  const parsed = parseBridgePayloadObject(raw);
  const rawKey = typeof parsed['key'] === 'string' ? parsed['key'].trim() : '';
  if (!rawKey || BARE_MODIFIER_KEYS.has(rawKey.toLowerCase())) {
    return null;
  }
  let mods = '';
  if (Boolean(parsed['ctrlKey'])) mods += '<Control>';
  if (Boolean(parsed['shiftKey'])) mods += '<Shift>';
  if (Boolean(parsed['altKey'])) mods += '<Alt>';
  if (Boolean(parsed['metaKey'])) mods += '<Super>';
  const normalizedKey = rawKey.length === 1 ? rawKey.toLowerCase() : rawKey;
  return `${mods}${normalizedKey}`;
}

/**
 * Wraps a disposer in an idempotent guard and registers it on `DestroyRef`
 * when provided or when invoked inside an Angular injection context.
 */
export function bindDestroyRefCleanup(dispose: () => void, destroyRef?: DestroyRef): () => void {
  let disposed = false;
  const safeDispose = () => {
    if (disposed) {
      return;
    }
    disposed = true;
    dispose();
  };
  let resolvedDestroyRef = destroyRef ?? null;
  if (!resolvedDestroyRef) {
    try {
      resolvedDestroyRef = inject(DestroyRef, { optional: true });
    } catch {
      resolvedDestroyRef = null;
    }
  }
  resolvedDestroyRef?.onDestroy(safeDispose);
  return safeDispose;
}
