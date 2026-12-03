import { Component } from '@angular/core';
import { TestBed } from '@angular/core/testing';
import { type ActivatedRouteSnapshot, Router } from '@angular/router';
import { ensureNgNativeBridge, NativeTitleService } from '@ng-desktop/platform';
import { describe, expect, it, vi } from 'vitest';
import {
  NativePlatformLocation,
  NativeStackRouteReuseStrategy,
  NativeTitleStrategy,
  parseDeepLinkToRoutePath,
  provideNativeDeepLinkRouting,
  provideNativeRouter,
  withNativeRouteReuse,
  withNativeTitleStrategy,
} from './index';

describe('NativePlatformLocation', () => {
  it('tracks pathname, search, hash, and state across pushState, replaceState, back, and forward', () => {
    const loc = new NativePlatformLocation();
    expect(loc.getBaseHrefFromDOM()).toBe('/');
    expect(loc.pathname).toBe('/');
    expect(loc.search).toBe('');
    expect(loc.hash).toBe('');
    expect(loc.href).toBe('ng-native://ng-native.local/');
    expect(loc.canGoBack()).toBe(false);
    expect(loc.canGoForward()).toBe(false);

    const popEvents: Array<{ type: string; state: unknown }> = [];
    const hashEvents: Array<{ type: string; state: unknown }> = [];
    const unsubPop = loc.onPopState((evt) => popEvents.push({ type: evt.type, state: evt.state }));
    const unsubHash = loc.onHashChange((evt) =>
      hashEvents.push({ type: evt.type, state: evt.state }),
    );

    loc.pushState({ page: 1 }, 'Catalog', '/catalog?type=fire#top');
    expect(loc.pathname).toBe('/catalog');
    expect(loc.search).toBe('?type=fire');
    expect(loc.hash).toBe('#top');
    expect(loc.getState()).toEqual({ page: 1 });
    expect(loc.canGoBack()).toBe(true);
    expect(hashEvents).toHaveLength(1);

    loc.replaceState({ page: 1, edited: true }, 'Catalog Updated', 'catalog?type=water#list');
    expect(loc.pathname).toBe('/catalog');
    expect(loc.search).toBe('?type=water');
    expect(loc.hash).toBe('#list');
    expect(loc.getState()).toEqual({ page: 1, edited: true });
    expect(hashEvents).toHaveLength(2);

    loc.back();
    expect(loc.pathname).toBe('/');
    expect(loc.hash).toBe('');
    expect(popEvents).toHaveLength(1);
    expect(popEvents[0]).toEqual({ type: 'popstate', state: null });
    expect(loc.canGoForward()).toBe(true);

    loc.forward();
    expect(loc.pathname).toBe('/catalog');
    expect(loc.getState()).toEqual({ page: 1, edited: true });
    expect(popEvents).toHaveLength(2);

    // Out-of-bounds historyGo / zero offset are safe no-ops
    loc.historyGo(0);
    loc.historyGo(99);
    loc.historyGo(-99);
    expect(loc.pathname).toBe('/catalog');

    unsubPop();
    unsubHash();
    loc.back();
    expect(popEvents).toHaveLength(2);
  });
});

describe('NativeStackRouteReuseStrategy & NativeTitleStrategy', () => {
  it('caches detached route handles, respects reuse=false, and evicts oldest entry beyond 16', () => {
    const strategy = new NativeStackRouteReuseStrategy();
    const makeRoute = (path: string, reuse = true) =>
      ({
        routeConfig: { path },
        data: reuse ? {} : { reuse: false },
        pathFromRoot: [{ url: [{ path }] }],
      }) as unknown as ActivatedRouteSnapshot;

    const disabledRoute = makeRoute('no-cache', false);
    expect(strategy.shouldDetach(disabledRoute)).toBe(false);

    for (let i = 0; i < 17; i += 1) {
      const route = makeRoute(`route-${i}`);
      const destroy = vi.fn();
      expect(strategy.shouldDetach(route)).toBe(true);
      strategy.store(route, { componentRef: { destroy } } as unknown as never);
    }

    expect(strategy.cachedRoutes()).toHaveLength(16);
    expect(strategy.shouldAttach(makeRoute('route-0'))).toBe(false);
    expect(strategy.shouldAttach(makeRoute('route-16'))).toBe(true);
    expect(strategy.retrieve(makeRoute('route-16'))).toBeTruthy();
    expect(strategy.shouldAttach(makeRoute('route-16'))).toBe(false);

    strategy.clearCache();
    expect(strategy.cachedRoutes()).toHaveLength(0);
  });

  it('synchronizes route title with NativeTitleService via withNativeTitleStrategy', () => {
    const setTitle = vi.fn();
    TestBed.configureTestingModule({
      providers: [
        { provide: NativeTitleService, useValue: { setTitle } },
        withNativeTitleStrategy('Pokédex'),
        withNativeRouteReuse(),
      ],
    });

    const titleStrategy = TestBed.inject(NativeTitleStrategy);
    vi.spyOn(titleStrategy, 'buildTitle').mockReturnValue('Detail');
    titleStrategy.updateTitle({} as never);
    expect(setTitle).toHaveBeenCalledWith('Pokédex — Detail');
  });

  it('parses deep-link URLs and navigates Angular Router on open-url host events', async () => {
    expect(parseDeepLinkToRoutePath('myapp://pokemon/25?tab=stats#moves')).toBe(
      '/pokemon/25?tab=stats#moves',
    );
    expect(parseDeepLinkToRoutePath('MYAPP://settings', ['myapp'])).toBe('/settings');
    expect(parseDeepLinkToRoutePath('other://settings', ['myapp'])).toBeNull();
    expect(parseDeepLinkToRoutePath('not-a-url')).toBeNull();

    @Component({ template: '' })
    class DummyComponent {}

    TestBed.resetTestingModule();
    TestBed.configureTestingModule({
      providers: [
        provideNativeRouter([{ path: '**', component: DummyComponent }]),
        provideNativeDeepLinkRouting({ schemes: ['myapp'] }),
      ],
    });

    const router = TestBed.inject(Router);
    const navSpy = vi.spyOn(router, 'navigateByUrl').mockResolvedValue(true);
    const bridge = ensureNgNativeBridge();

    bridge.__dispatchEvent('__host__', 'open-url', {
      value: '{"url":"myapp://pokemon/150?shiny=1"}',
    });
    expect(navSpy).toHaveBeenCalledWith('/pokemon/150?shiny=1');

    navSpy.mockClear();
    bridge.__dispatchEvent('__host__', 'open-url', {
      value: '{"url":"https://ignored.example.com/path"}',
    });
    expect(navSpy).not.toHaveBeenCalled();
  });
});
