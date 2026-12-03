import { ensureNgNativeBridge } from './bridge';

/**
 * Unwraps a `__host__` event payload dispatched by either the Rust engine
 * (`{ value: "<json>" }` via `EventPayload::Text`) or in-memory Vitest mocks.
 */
export function unwrapHostEventPayload<T>(raw: unknown): T | null {
  if (typeof raw === 'string') {
    const trimmed = raw.trim();
    if (!trimmed) {
      return null;
    }
    try {
      return JSON.parse(trimmed) as T;
    } catch {
      return null;
    }
  }
  if (!raw || typeof raw !== 'object') {
    return null;
  }
  const obj = raw as Record<string, unknown>;
  if (typeof obj['value'] === 'string') {
    const trimmed = obj['value'].trim();
    if (!trimmed) {
      return null;
    }
    try {
      return JSON.parse(trimmed) as T;
    } catch {
      return null;
    }
  }
  return raw as T;
}

/**
 * Subscribes to a typed `__host__` event on the active `NgNativeBridge`, automatically
 * unwrapping `{ value: "<json>" }` envelopes before invoking `handler`.
 */
export function listenHostEvent<T>(eventName: string, handler: (payload: T) => void): () => void {
  const bridge = ensureNgNativeBridge();
  return bridge.listen('__host__', eventName, (raw) => {
    const payload = unwrapHostEventPayload<T>(raw);
    if (payload !== null) {
      handler(payload);
    }
  });
}
