import { createNativeServerRouter, type NativeServerHostBridge } from './index';

describe('server-native host context and router error/serialization branches', () => {
  it('forwards host bridge SQLite/FS/Compute/HTTP calls and handles string, void, and 400 URI errors', async () => {
    const fakeHost: NativeServerHostBridge = {
      sqliteExecute: () => true,
      sqliteQuery: () => [{ total: 42 }],
      fsResolvePath: (_kind, rel) => `/tmp/app/${rel}`,
      fsReadText: () => 'file-body',
      fsWriteText: () => true,
      fsWatchFile: () => true,
      fsPollChangedFiles: () => ['/tmp/app/a.txt'],
      computeFuzzyFilter: (items, query) =>
        items.map((value, index) => ({ index, value, score: value.includes(query) ? 10 : 0 })),
      computeHash: (input) => `h:${input}`,
      httpRequest: async (method, url) => ({
        status: 200,
        statusText: 'OK',
        body: `${method}:${url}`,
        headers: { 'x-test': '1' },
        cached: false,
      }),
    };

    const prevHost = globalThis.__NG_NATIVE_SERVER_HOST__;
    globalThis.__NG_NATIVE_SERVER_HOST__ = fakeHost;
    try {
      const router = createNativeServerRouter([
        {
          method: 'GET',
          pattern: '/api/host-smoke',
          handler: async (event) => {
            expect(event.context.db.execute('SELECT 1')).toBe(true);
            expect(event.context.db.query('SELECT 1')).toEqual([{ total: 42 }]);
            expect(event.context.fs.resolvePath('config', 'a.json')).toBe('/tmp/app/a.json');
            expect(event.context.fs.readText('/tmp/app/a.json')).toBe('file-body');
            expect(event.context.fs.writeText('/tmp/app/a.json', 'x')).toBe(true);
            expect(event.context.fs.watchFile('/tmp/app/a.json')).toBe(true);
            expect(event.context.fs.pollChangedFiles()).toEqual(['/tmp/app/a.txt']);
            expect(event.context.compute.hash('abc')).toBe('h:abc');
            expect(event.context.compute.fuzzyFilter(['alpha'], 'al')).toHaveLength(1);
            const g = await event.context.http.get('https://example.com');
            const p = await event.context.http.post('https://example.com', { a: 1 });
            const r = await event.context.http.request('PUT', 'https://example.com', 'raw');
            return `${g.body}|${p.body}|${r.body}`;
          },
        },
        {
          method: 'POST',
          pattern: '/api/void',
          handler: () => undefined,
        },
        {
          method: 'GET',
          pattern: '/api/items/:id',
          handler: (event) => event.context.params['id'],
        },
      ]);

      const okRes = await router.handle({
        method: 'GET',
        url: 'https://localhost:3000/api/host-smoke',
      });
      expect(okRes.status).toBe(200);
      expect(okRes.body).toContain('GET:https://example.com');

      const voidRes = await router.handle({ method: 'POST', url: '/api/void' });
      expect(voidRes.status).toBe(200);
      expect(voidRes.body).toBe('');

      const badRes = await router.handle({ method: 'GET', url: '/api/items/%E0%A4%A' });
      expect(badRes.status).toBe(400);
    } finally {
      globalThis.__NG_NATIVE_SERVER_HOST__ = prevHost;
    }

    // Exercise createFallbackHostBridge when __NG_NATIVE_SERVER_HOST__ is undefined
    globalThis.__NG_NATIVE_SERVER_HOST__ = undefined;
    try {
      const fallbackRouter = createNativeServerRouter([
        {
          method: 'GET',
          pattern: '/api/fallback-smoke',
          handler: async (event) => {
            expect(event.context.db.execute('CREATE TABLE t (id INT)')).toBe(true);
            expect(event.context.db.query('SELECT * FROM t')).toEqual([]);
            const p = event.context.fs.resolvePath('config', '/sub.json');
            expect(p).toContain('sub.json');
            expect(event.context.fs.watchFile(p)).toBe(true);
            expect(event.context.fs.writeText(p, '{"ok":1}')).toBe(true);
            expect(event.context.fs.readText(p)).toBe('{"ok":1}');
            expect(event.context.fs.pollChangedFiles()).toEqual([p]);
            expect(event.context.compute.hash('ng')).toHaveLength(8);
            expect(
              event.context.compute.fuzzyFilter(['alpha', 'alphabet', 'beta', ''], 'alp'),
            ).toHaveLength(2);
            const httpRes = await event.context.http.get('https://example.com');
            expect(httpRes.status).toBe(501);
            return { ok: true };
          },
        },
      ]);
      const fbRes = await fallbackRouter.handle({ method: 'GET', url: '/api/fallback-smoke' });
      expect(fbRes.status).toBe(200);
    } finally {
      globalThis.__NG_NATIVE_SERVER_HOST__ = prevHost;
    }
  });
});
