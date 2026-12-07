import { computed, DestroyRef, Injectable, Signal, signal, WritableSignal } from '@angular/core';
import { ensureNgNativeBridge, NativeConnectivity } from '@ng-desktop/platform';
import { bindDestroyRefCleanup, parseBridgePayloadObject } from '../core/bridge-events';

export interface NativeNetworkStatusEvent {
  online: boolean;
  metered: boolean;
  connectivity: NativeConnectivity;
}

/**
 * Reactive OS Network Monitor backed by `GNetworkMonitor` (Linux GIO), `NWPathMonitor` (macOS),
 * or `NetworkInformation` (Windows), exposing Signal-based online/metered state.
 */
@Injectable({ providedIn: 'root' })
export class NativeNetworkService {
  private readonly bridge = ensureNgNativeBridge();
  private readonly listeners = new Set<(status: NativeNetworkStatusEvent) => void>();
  private readonly _isOnline: WritableSignal<boolean>;
  private readonly _isMetered: WritableSignal<boolean>;
  readonly isOnline: Signal<boolean>;
  readonly isMetered: Signal<boolean>;
  readonly connectivity: Signal<NativeConnectivity>;

  constructor() {
    const initial = this.bridge.getNetworkStatus();
    this._isOnline = signal<boolean>(initial.online);
    this._isMetered = signal<boolean>(initial.metered);
    this.isOnline = this._isOnline.asReadonly();
    this.isMetered = this._isMetered.asReadonly();
    this.connectivity = computed<NativeConnectivity>(() => {
      if (!this._isOnline()) return 'offline';
      return this._isMetered() ? 'limited' : 'full';
    });

    this.bridge.listen?.('__host__', 'network-changed', (raw) => {
      const parsed = parseBridgePayloadObject(raw);
      const online = typeof parsed['online'] === 'boolean' ? parsed['online'] : this._isOnline();
      const metered =
        typeof parsed['metered'] === 'boolean' ? parsed['metered'] : this._isMetered();
      this._isOnline.set(online);
      this._isMetered.set(metered);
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

  onNetworkChange(
    handler: (status: NativeNetworkStatusEvent) => void,
    destroyRef?: DestroyRef,
  ): () => void {
    this.listeners.add(handler);
    return bindDestroyRefCleanup(() => {
      this.listeners.delete(handler);
    }, destroyRef);
  }

  refresh(): void {
    const current = this.bridge.getNetworkStatus();
    this._isOnline.set(current.online);
    this._isMetered.set(current.metered);
  }

  setOnlineStatus(online: boolean, metered = false): void {
    this.bridge.setNetworkStatus(online, metered);
    this._isOnline.set(online);
    this._isMetered.set(metered);
  }
}
