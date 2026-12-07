import {
  type LocationChangeEvent,
  type LocationChangeListener,
  PlatformLocation,
} from '@angular/common';
import { type EnvironmentProviders, makeEnvironmentProviders, Service } from '@angular/core';
import { provideRouter, type RouterFeatures, type Routes } from '@angular/router';
import { withNativeTitleStrategy } from './route-strategies';

interface HistoryEntry {
  url: string;
  title: string;
  state: unknown;
}

/**
 * DOM-free Angular `PlatformLocation` implementation for native desktop applications.
 * Maintains an in-memory URL and state history stack so `@angular/router` (`<router-outlet>`,
 * `routerLink`, guards, resolvers, lazy loading) runs natively without `window.location`.
 */
@Service({ autoProvided: false })
export class NativePlatformLocation extends PlatformLocation {
  private readonly historyStack: HistoryEntry[] = [{ url: '/', title: '', state: null }];
  private currentIndex = 0;
  private readonly popStateListeners = new Set<LocationChangeListener>();
  private readonly hashChangeListeners = new Set<LocationChangeListener>();

  readonly hostname = 'ng-native.local';
  readonly protocol = 'ng-native:';
  readonly port = '';

  override getBaseHrefFromDOM(): string {
    return '/';
  }

  override getState(): unknown {
    return this.currentEntry().state;
  }

  override onPopState(fn: LocationChangeListener): VoidFunction {
    this.popStateListeners.add(fn);
    return () => {
      this.popStateListeners.delete(fn);
    };
  }

  override onHashChange(fn: LocationChangeListener): VoidFunction {
    this.hashChangeListeners.add(fn);
    return () => {
      this.hashChangeListeners.delete(fn);
    };
  }

  override get href(): string {
    return `${this.protocol}//${this.hostname}${this.currentEntry().url}`;
  }

  override get pathname(): string {
    const raw = this.currentEntry().url;
    const qIdx = raw.indexOf('?');
    const hIdx = raw.indexOf('#');
    const end =
      qIdx !== -1 && hIdx !== -1
        ? Math.min(qIdx, hIdx)
        : qIdx !== -1
          ? qIdx
          : hIdx !== -1
            ? hIdx
            : raw.length;
    return raw.slice(0, end) || '/';
  }

  override get search(): string {
    const raw = this.currentEntry().url;
    const qIdx = raw.indexOf('?');
    if (qIdx === -1) {
      return '';
    }
    const hIdx = raw.indexOf('#', qIdx);
    return hIdx === -1 ? raw.slice(qIdx) : raw.slice(qIdx, hIdx);
  }

  override get hash(): string {
    const raw = this.currentEntry().url;
    const hIdx = raw.indexOf('#');
    return hIdx === -1 ? '' : raw.slice(hIdx);
  }

  override replaceState(state: unknown, title: string, url: string): void {
    const prevHash = this.hash;
    this.historyStack[this.currentIndex] = {
      url: this.normalizeUrl(url),
      title,
      state,
    };
    if (this.hash !== prevHash) {
      this.notifyHashChange(state);
    }
  }

  override pushState(state: unknown, title: string, url: string): void {
    const prevHash = this.hash;
    this.historyStack.splice(this.currentIndex + 1);
    this.historyStack.push({
      url: this.normalizeUrl(url),
      title,
      state,
    });
    this.currentIndex = this.historyStack.length - 1;
    if (this.hash !== prevHash) {
      this.notifyHashChange(state);
    }
  }

  canGoBack(): boolean {
    return this.currentIndex > 0;
  }

  canGoForward(): boolean {
    return this.currentIndex + 1 < this.historyStack.length;
  }

  override forward(): void {
    this.historyGo(1);
  }

  override back(): void {
    this.historyGo(-1);
  }

  override historyGo(relativePosition = 0): void {
    if (relativePosition === 0) {
      return;
    }
    const nextIdx = this.currentIndex + relativePosition;
    if (nextIdx < 0 || nextIdx >= this.historyStack.length) {
      return;
    }
    const prevHash = this.hash;
    this.currentIndex = nextIdx;
    const state = this.currentEntry().state;
    const evt: LocationChangeEvent = {
      type: 'popstate',
      state,
    };
    for (const listener of this.popStateListeners) {
      listener(evt);
    }
    if (this.hash !== prevHash) {
      this.notifyHashChange(state);
    }
  }

  private notifyHashChange(state: unknown): void {
    const evt: LocationChangeEvent = {
      type: 'hashchange',
      state,
    };
    for (const listener of this.hashChangeListeners) {
      listener(evt);
    }
  }

  private currentEntry(): HistoryEntry {
    return (
      this.historyStack[this.currentIndex] ?? {
        url: '/',
        title: '',
        state: null,
      }
    );
  }

  private normalizeUrl(url: string): string {
    const trimmed = url.trim();
    if (!trimmed) {
      return '/';
    }
    return trimmed.startsWith('/') ? trimmed : `/${trimmed}`;
  }
}

/**
 * Provides `@angular/router` backed by `NativePlatformLocation` for DOM-free native windows.
 */
export function provideNativeRouter(
  routes: Routes,
  ...features: RouterFeatures[]
): EnvironmentProviders {
  return makeEnvironmentProviders([
    NativePlatformLocation,
    { provide: PlatformLocation, useExisting: NativePlatformLocation },
    provideRouter(routes, ...features),
    withNativeTitleStrategy(),
  ]);
}
