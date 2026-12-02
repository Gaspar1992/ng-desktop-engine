import { HttpRequest } from '@angular/common/http';
import {
  ensureNgNativeBridge,
  type NativeHttpStreamEvent,
  type NativeWsEvent,
} from '@ng-desktop/platform';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { NativeHttpBackend } from './http-backend';
import { NativeWebSocketService, streamHttp } from './http-stream';

describe('HTTP Cancellation, Streaming & WebSockets', () => {
  const originalHostService = (globalThis as { __NG_NATIVE_HOST_SERVICE__?: unknown })
    .__NG_NATIVE_HOST_SERVICE__;
  const originalBridge = (globalThis as { __NG_NATIVE__?: unknown }).__NG_NATIVE__;

  beforeEach(() => {
    (globalThis as { __NG_NATIVE__?: unknown }).__NG_NATIVE__ = undefined;
  });

  afterEach(() => {
    (globalThis as { __NG_NATIVE_HOST_SERVICE__?: unknown }).__NG_NATIVE_HOST_SERVICE__ =
      originalHostService;
    (globalThis as { __NG_NATIVE__?: unknown }).__NG_NATIVE__ = originalBridge;
    vi.restoreAllMocks();
  });

  it('aborts the forwarded AbortSignal when unsubscribing from NativeHttpBackend', () => {
    (globalThis as { __NG_NATIVE_HOST_SERVICE__?: unknown }).__NG_NATIVE_HOST_SERVICE__ = () =>
      '{}';
    (globalThis as { __NG_NATIVE__?: unknown }).__NG_NATIVE__ = undefined;
    const bridge = ensureNgNativeBridge();
    let capturedSignal: AbortSignal | undefined;

    vi.spyOn(bridge, 'httpRequestAsync').mockImplementation((_m, _u, _b, opts) => {
      capturedSignal = opts?.signal;
      return new Promise(() => {});
    });

    const backend = new NativeHttpBackend();
    const sub = backend.handle(new HttpRequest('GET', 'https://api.example.com/slow')).subscribe();
    expect(capturedSignal?.aborted).toBe(false);

    sub.unsubscribe();
    expect(capturedSignal?.aborted).toBe(true);
  });

  it('streams chunks/SSE events and calls httpStreamCancel on unsubscribe', () => {
    const bridge = ensureNgNativeBridge();
    const listeners = new Set<(ev: unknown) => void>();
    vi.spyOn(bridge, 'listen').mockImplementation((_id, eventName, cb) => {
      if (eventName === 'http-stream-event') {
        listeners.add(cb);
      }
      return () => {
        listeners.delete(cb);
      };
    });
    vi.spyOn(bridge, 'httpStreamStart').mockReturnValue({ ok: true, streamId: 77 });
    const cancelSpy = vi.spyOn(bridge, 'httpStreamCancel').mockReturnValue(true);

    const received: NativeHttpStreamEvent[] = [];
    const sub = streamHttp('http://127.0.0.1:8080/events', { sse: true }).subscribe((ev) => {
      received.push(ev);
    });

    const emit = (ev: NativeHttpStreamEvent) => {
      for (const listener of listeners) {
        listener(ev);
      }
    };

    emit({ streamId: 77, kind: 'headers', status: 200 });
    emit({ streamId: 77, kind: 'chunk', event: 'tick', id: '1', data: 'hello' });
    expect(received).toHaveLength(2);
    expect(received[1]?.data).toBe('hello');

    sub.unsubscribe();
    expect(cancelSpy).toHaveBeenCalledWith(77);
  });

  it('manages NativeWebSocketService state, messages, send, and close', () => {
    const bridge = ensureNgNativeBridge();
    const listeners = new Set<(ev: unknown) => void>();
    vi.spyOn(bridge, 'listen').mockImplementation((_id, eventName, cb) => {
      if (eventName === 'ws-event') {
        listeners.add(cb);
      }
      return () => {
        listeners.delete(cb);
      };
    });
    vi.spyOn(bridge, 'wsConnect').mockReturnValue({ ok: true, socketId: 12 });
    const sendSpy = vi.spyOn(bridge, 'wsSend').mockReturnValue(true);
    const closeSpy = vi.spyOn(bridge, 'wsClose').mockImplementation(() => {
      for (const listener of listeners) {
        listener({
          socketId: 12,
          kind: 'close',
          code: 1000,
          reason: 'bye',
        } satisfies NativeWsEvent);
      }
      return true;
    });

    const service = new NativeWebSocketService();
    const conn = service.connect('ws://127.0.0.1:9000/ws');
    expect(conn.state()).toBe('connecting');
    expect(conn.send('too-early')).toBe(false);

    const messages: string[] = [];
    conn.messages$.subscribe((msg) => messages.push(msg));

    for (const listener of listeners) {
      listener({
        socketId: 12,
        kind: 'open',
        url: 'ws://127.0.0.1:9000/ws',
      } satisfies NativeWsEvent);
      listener({ socketId: 12, kind: 'message', data: 'welcome' } satisfies NativeWsEvent);
    }

    expect(conn.state()).toBe('open');
    expect(messages).toEqual(['welcome']);
    expect(conn.send('hello-ws')).toBe(true);
    expect(sendSpy).toHaveBeenCalledWith(12, 'hello-ws');

    conn.close(1000, 'bye');
    expect(closeSpy).toHaveBeenCalledWith(12, 1000, 'bye');
    expect(conn.state()).toBe('closed');
  });
});
