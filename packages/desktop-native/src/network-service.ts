import { computed, Injectable, Signal, signal, WritableSignal } from '@angular/core';
import { ensureNgNativeBridge, NativeConnectivity } from '@ng-desktop/platform';

export interface NativeNetworkStatusEvent {
  online: boolean;
  metered: boolean;
  connectivity: NativeConnectivity;
}

function parseNetworkPayload(raw: unknown): { online?: boolean; metered?: boolean } {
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
  const obj =
    tryParse(raw) ??
    (raw && typeof raw === 'object' && !Array.isArray(raw)
      ? (tryParse((raw as Record<string, unknown>)['value']) ?? (raw as Record<string, unknown>))
      : {});
  return {
    online: typeof obj['online'] === 'boolean' ? obj['online'] : undefined,
    metered: typeof obj['metered'] === 'boolean' ? obj['metered'] : undefined,
  };
}

/**
 * Reactive OS Network Monitor backed by `GNetworkMonitor` (Linux GIO), `NWPathMonitor` (macOS),
 * or `NetworkInformation` (Windows), exposing Signal-based online/metered state.
 */
@Injectable({ providedIn: 'root' })
export class NativeNetworkService {
  private readonly bridge = ensureNgNativeBridge();
  private readonly listeners = new Set<(status: NativeNetworkStatusEvent) => void>();
  readonly isOnline: WritableSignal<boolean>;
  readonly isMetered: WritableSignal<boolean>;
  readonly connectivity: Signal<NativeConnectivity>;

  constructor() {
    const initial = this.bridge.getNetworkStatus();
    this.isOnline = signal<boolean>(initial.online);
    this.isMetered = signal<boolean>(initial.metered);
    this.connectivity = computed<NativeConnectivity>(() => {
      if (!this.isOnline()) return 'offline';
      return this.isMetered() ? 'limited' : 'full';
    });

    this.bridge.listen?.('__host__', 'network-changed', (raw) => {
      const parsed = parseNetworkPayload(raw);
      const online = parsed.online ?? this.isOnline();
      const metered = parsed.metered ?? this.isMetered();
      this.isOnline.set(online);
      this.isMetered.set(metered);
      const event: NativeNetworkStatusEvent = {
        online,
        metered,
        connectivity: this.connectivity(),
      };
      for (const handler of Array.from(this.listeners)) {
        handler(event);
      }
    });
  }

  onNetworkChange(handler: (status: NativeNetworkStatusEvent) => void): () => void {
    this.listeners.add(handler);
    return () => {
      this.listeners.delete(handler);
    };
  }

  refresh(): void {
    const current = this.bridge.getNetworkStatus();
    this.isOnline.set(current.online);
    this.isMetered.set(current.metered);
  }

  setOnlineStatus(online: boolean, metered = false): void {
    this.bridge.setNetworkStatus(online, metered);
    this.isOnline.set(online);
    this.isMetered.set(metered);
  }
}
