import { NativeWebSocketService, streamHttp } from './index';

describe('http-stream and NativeWebSocketService error/edge branches', () => {
  it('errors cleanly when httpStreamStart or wsConnect are unavailable on the bridge', async () => {
    const prevBridge = (globalThis as Record<string, unknown>)['__NG_NATIVE_BRIDGE__'];
    (globalThis as Record<string, unknown>)['__NG_NATIVE_BRIDGE__'] = {
      send: () => {},
      listen: () => () => {},
    };

    try {
      await expect(
        new Promise((resolve, reject) => {
          streamHttp('https://example.com/stream').subscribe({
            next: resolve,
            error: reject,
          });
        }),
      ).rejects.toThrow(/streaming|unavailable/i);

      const wsService = new NativeWebSocketService();
      const conn = wsService.connect('wss://example.com/ws');
      expect(conn.state()).toBe('closed');
      expect(conn.send('hello')).toBe(false);
      conn.close();
      await new Promise((r) => setTimeout(r, 0));
    } finally {
      (globalThis as Record<string, unknown>)['__NG_NATIVE_BRIDGE__'] = prevBridge;
    }
  });
});
