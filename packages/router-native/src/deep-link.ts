import {
  DestroyRef,
  type EnvironmentProviders,
  inject,
  provideEnvironmentInitializer,
} from '@angular/core';
import { Router } from '@angular/router';
import { ensureNgNativeBridge } from '@ng-desktop/platform';

export interface NativeDeepLinkRoutingOptions {
  readonly schemes?: readonly string[];
  readonly mapUrl?: (url: string) => string | null;
}

function parseUrlFromHostPayload(raw: unknown): string {
  if (typeof raw === 'string') {
    const trimmed = raw.trim();
    if (trimmed.startsWith('{')) {
      try {
        const parsed = JSON.parse(trimmed) as { url?: unknown };
        return typeof parsed.url === 'string' ? parsed.url.trim() : '';
      } catch {
        return '';
      }
    }
    return trimmed;
  }
  if (raw && typeof raw === 'object') {
    const obj = raw as { url?: unknown; value?: unknown };
    if (typeof obj.url === 'string') {
      return obj.url.trim();
    }
    if (typeof obj.value === 'string') {
      return parseUrlFromHostPayload(obj.value);
    }
  }
  return '';
}

/**
 * Converts a custom-scheme deep link (`myapp://pokemon/25?tab=stats#moves`) into an Angular
 * router URL (`/pokemon/25?tab=stats#moves`).
 */
export function parseDeepLinkToRoutePath(
  url: string,
  allowedSchemes?: readonly string[],
): string | null {
  const trimmed = url.trim();
  const sepIdx = trimmed.indexOf('://');
  if (sepIdx <= 0) {
    return null;
  }

  const scheme = trimmed.slice(0, sepIdx).toLowerCase();
  if (!/^[a-z][a-z0-9+.-]*$/.test(scheme)) {
    return null;
  }

  if (allowedSchemes && allowedSchemes.length > 0) {
    const allowed = allowedSchemes.map((s) =>
      s
        .trim()
        .replace(/:\/\/$/, '')
        .toLowerCase(),
    );
    if (!allowed.includes(scheme)) {
      return null;
    }
  }

  const rest = trimmed.slice(sepIdx + 3).replace(/^\/+/, '');
  return rest.length > 0 ? `/${rest}` : '/';
}

/**
 * Automatically routes incoming OS deep-link `open-url` host events into Angular's `Router`.
 */
export function provideNativeDeepLinkRouting(
  options?: NativeDeepLinkRoutingOptions,
): EnvironmentProviders {
  return provideEnvironmentInitializer(() => {
    const router = inject(Router);
    const destroyRef = inject(DestroyRef);
    const bridge = ensureNgNativeBridge();

    const unlisten = bridge.listen?.('__host__', 'open-url', (raw) => {
      const url = parseUrlFromHostPayload(raw);
      if (!url) return;
      const target = options?.mapUrl
        ? options.mapUrl(url)
        : parseDeepLinkToRoutePath(url, options?.schemes);
      if (target) {
        void router.navigateByUrl(target);
      }
    });

    if (typeof unlisten === 'function') {
      destroyRef.onDestroy(() => unlisten());
    }
  });
}
