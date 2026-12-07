import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import vm from 'node:vm';
import { describe, expect, it, vi } from 'vitest';
import { ensureNgNativeBridge } from '../bridge/bridge';
import {
  clearRuntimeStyleCache,
  getRuntimeStyleCacheSize,
  parseRuntimeStyles,
} from '../renderer/css-style-parser';
import { listenHostEvent, unwrapHostEventPayload } from '../bridge/host-events';

interface BootstrapTestBridge {
  listen(id: string, eventName: string, cb: (ev?: unknown) => void): () => void;
  __dispatchEvent(id: string, eventName: string, payload?: unknown): void;
  __tickAndDrain(nowMs?: number, completions?: unknown[]): string;
}

interface BootstrapSandbox {
  __NG_NATIVE__: BootstrapTestBridge;
  setTimeout: (cb: (...args: unknown[]) => void, ms?: number, ...args: unknown[]) => number;
  clearTimeout: (id: number) => void;
  setInterval: (cb: (...args: unknown[]) => void, ms?: number, ...args: unknown[]) => number;
  clearInterval: (id: number) => void;
}

function createBootstrapSandbox(): BootstrapSandbox {
  const source = readFileSync(resolve(process.cwd(), 'src/runtime/ng_native_bootstrap.js'), 'utf8');
  const sandbox: Record<string, unknown> = {
    Date,
    Math,
    Number,
    String,
    Boolean,
    Array,
    Object,
    Map,
    Set,
    Promise,
    JSON,
    Error,
    TextEncoder,
    URLSearchParams,
    console,
  };
  sandbox['globalThis'] = sandbox;
  vm.runInNewContext(source, sandbox);
  return sandbox as unknown as BootstrapSandbox;
}

describe('Performance & Bottleneck Patterns (Flyweight, Host Bus, Bootstrap Fast-Paths)', () => {
  it('memoizes parseRuntimeStyles via bounded Flyweight cache with mutation isolation', () => {
    clearRuntimeStyleCache();
    expect(getRuntimeStyleCacheSize()).toBe(0);

    const css = '.card { background: #1e293b; color: #f8fafc; padding: 12px; gap: 8px; }';
    const first = parseRuntimeStyles(css);
    expect(first.length).toBe(1);
    expect(getRuntimeStyleCacheSize()).toBe(1);

    // Mutating returned object must not corrupt the cached Flyweight copy.
    first[0]!.padding = 999;
    const second = parseRuntimeStyles(css);
    expect(second[0]?.padding).toBe(12);
    expect(getRuntimeStyleCacheSize()).toBe(1);

    // Evicts oldest entry when exceeding 512 distinct stylesheets.
    for (let i = 0; i < 520; i++) {
      parseRuntimeStyles(`.c-${i} { padding: ${i % 20}px; }`);
    }
    expect(getRuntimeStyleCacheSize()).toBe(512);
  });

  it('unwraps and listens to typed __host__ events via listenHostEvent', () => {
    const bridge = ensureNgNativeBridge();
    const received: Array<{ id: number; ok: boolean }> = [];
    const unlisten = listenHostEvent<{ id: number; ok: boolean }>('custom-host-ev', (payload) => {
      received.push(payload);
    });

    bridge.__dispatchEvent('__host__', 'custom-host-ev', {
      value: '{"id":1,"ok":true}',
    });
    bridge.__dispatchEvent('__host__', 'custom-host-ev', '{"id":2,"ok":false}');
    bridge.__dispatchEvent('__host__', 'custom-host-ev', { id: 3, ok: true });
    bridge.__dispatchEvent('__host__', 'custom-host-ev', { value: '{broken-json' });

    expect(received).toEqual([
      { id: 1, ok: true },
      { id: 2, ok: false },
      { id: 3, ok: true },
    ]);

    unlisten();
    bridge.__dispatchEvent('__host__', 'custom-host-ev', { id: 4, ok: true });
    expect(received).toHaveLength(3);
    expect(unwrapHostEventPayload<unknown>('')).toBeNull();
  });

  it('uses single-listener fast-path dispatch and nextTimerDueAt skipping in ng_native_bootstrap.js', () => {
    const sandbox = createBootstrapSandbox();
    const bridge = sandbox.__NG_NATIVE__;

    // 1. Single-listener fast-path + multi-listener mutation safety
    const singleSpy = vi.fn();
    const unsub1 = bridge.listen('n1', 'scroll', singleSpy);
    bridge.__dispatchEvent('n1', 'scroll', { scrollTop: 40 });
    expect(singleSpy).toHaveBeenCalledWith({ scrollTop: 40 });

    const secondSpy = vi.fn();
    const unsub2 = bridge.listen('n1', 'scroll', () => {
      secondSpy();
      unsub2();
    });
    bridge.__dispatchEvent('n1', 'scroll', { scrollTop: 80 });
    expect(singleSpy).toHaveBeenCalledTimes(2);
    expect(secondSpy).toHaveBeenCalledTimes(1);
    unsub1();

    // 2. nextTimerDueAt skips premature ticks and fires setTimeout/setInterval on due time
    const fired: string[] = [];
    const baseNow = Date.now();
    sandbox.setTimeout(() => fired.push('t1'), 100);
    const intervalId = sandbox.setInterval(() => fired.push('iv'), 200);

    bridge.__tickAndDrain(baseNow + 10);
    expect(fired).toEqual([]);

    bridge.__tickAndDrain(baseNow + 150);
    expect(fired).toEqual(['t1']);

    bridge.__tickAndDrain(baseNow + 260);
    expect(fired).toEqual(['t1', 'iv']);

    sandbox.clearInterval(intervalId);
    bridge.__tickAndDrain(baseNow + 1000);
    expect(fired).toEqual(['t1', 'iv']);
  });
});
