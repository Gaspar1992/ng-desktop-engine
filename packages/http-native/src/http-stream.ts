import { Injectable, Signal, signal } from '@angular/core';
import {
  ensureNgNativeBridge,
  type NativeHttpStreamEvent,
  type NativeHttpStreamOptions,
  type NativeWsEvent,
} from '@ng-desktop/platform';
import { Observable, Subject } from 'rxjs';

export type NativeWebSocketState = 'connecting' | 'open' | 'closing' | 'closed';

function unwrapHostEventPayload<T>(raw: unknown): T | null {
  if (typeof raw === 'string') {
    try {
      return JSON.parse(raw) as T;
    } catch {
      return null;
    }
  }
  if (!raw || typeof raw !== 'object') {
    return null;
  }
  const obj = raw as Record<string, unknown>;
  if (typeof obj['value'] === 'string') {
    try {
      return JSON.parse(obj['value']) as T;
    } catch {
      return null;
    }
  }
  return raw as T;
}

export interface NativeWebSocketConnection {
  readonly socketId: number;
  readonly state: Signal<NativeWebSocketState>;
  readonly messages$: Observable<string>;
  readonly events$: Observable<NativeWsEvent>;
  send(data: string): boolean;
  close(code?: number, reason?: string): void;
}

/**
 * Streams chunked HTTP responses, Server-Sent Events (`sse: true`), or large file downloads
 * (`destPath`) directly from the Rust host without buffering the entire payload in JS memory.
 * Unsubscribing cooperatively cancels the active Rust worker via `httpStreamCancel`.
 */
export function streamHttp(
  url: string,
  options?: NativeHttpStreamOptions,
): Observable<NativeHttpStreamEvent> {
  return new Observable<NativeHttpStreamEvent>((observer) => {
    const bridge = ensureNgNativeBridge();
    if (typeof bridge.httpStreamStart !== 'function') {
      observer.error(new Error('Native host streaming is unavailable'));
      return undefined;
    }

    let active = true;
    let streamId = 0;
    let unlisten: (() => void) | undefined;

    unlisten = bridge.listen('__host__', 'http-stream-event', (raw) => {
      const ev = active ? unwrapHostEventPayload<NativeHttpStreamEvent>(raw) : null;
      if (!ev || streamId === 0 || ev.streamId !== streamId) {
        return;
      }
      observer.next(ev);
      if (ev.kind === 'end' || ev.kind === 'cancelled') {
        active = false;
        unlisten?.();
        observer.complete();
      } else if (ev.kind === 'error') {
        active = false;
        unlisten?.();
        observer.error(new Error(ev.error || 'HTTP stream failed'));
      }
    });

    const start = bridge.httpStreamStart(url, options);
    if (!start.ok || !start.streamId) {
      active = false;
      unlisten?.();
      observer.error(new Error(start.error || 'Failed to start HTTP stream'));
      return undefined;
    }
    streamId = start.streamId;

    return () => {
      if (!active) {
        return;
      }
      active = false;
      unlisten?.();
      bridge.httpStreamCancel?.(streamId);
    };
  });
}

/**
 * Angular service managing native RFC 6455 WebSocket connections backed by Rust `NativeWebSocketManager`.
 */
@Injectable({ providedIn: 'root' })
export class NativeWebSocketService {
  connect(url: string, protocols: readonly string[] = []): NativeWebSocketConnection {
    const bridge = ensureNgNativeBridge();
    const state = signal<NativeWebSocketState>('connecting');
    const messagesSubject = new Subject<string>();
    const eventsSubject = new Subject<NativeWsEvent>();

    let socketId = 0;
    let unlisten: (() => void) | undefined;

    unlisten = bridge.listen('__host__', 'ws-event', (raw) => {
      const ev = unwrapHostEventPayload<NativeWsEvent>(raw);
      if (!ev || socketId === 0 || ev.socketId !== socketId) {
        return;
      }
      eventsSubject.next(ev);
      if (ev.kind === 'open') {
        state.set('open');
      } else if (ev.kind === 'message') {
        messagesSubject.next(ev.data ?? '');
      } else if (ev.kind === 'close') {
        state.set('closed');
        unlisten?.();
        messagesSubject.complete();
        eventsSubject.complete();
      }
    });

    const res =
      typeof bridge.wsConnect === 'function'
        ? bridge.wsConnect(url, protocols)
        : { ok: false, socketId: 0, error: 'Native WebSocket bridge unavailable' };

    if (!res.ok || !res.socketId) {
      state.set('closed');
      unlisten?.();
      const errEvent: NativeWsEvent = {
        socketId: 0,
        kind: 'error',
        error: res.error || 'Failed to connect WebSocket',
      };
      queueMicrotask(() => {
        eventsSubject.next(errEvent);
        messagesSubject.complete();
        eventsSubject.complete();
      });
    } else {
      socketId = res.socketId;
    }

    return {
      socketId,
      state: state.asReadonly(),
      messages$: messagesSubject.asObservable(),
      events$: eventsSubject.asObservable(),
      send(data: string): boolean {
        if (socketId === 0 || state() !== 'open') {
          return false;
        }
        return bridge.wsSend?.(socketId, data) ?? false;
      },
      close(code = 1000, reason = ''): void {
        if (socketId === 0 || state() === 'closed' || state() === 'closing') {
          return;
        }
        state.set('closing');
        const closed = bridge.wsClose?.(socketId, code, reason) ?? false;
        if (!closed) {
          state.set('closed');
          unlisten?.();
          messagesSubject.complete();
          eventsSubject.complete();
        }
      },
    };
  }
}
