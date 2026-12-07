import { DestroyRef, Injectable, Signal, signal, WritableSignal } from '@angular/core';
import { ensureNgNativeBridge, type NativeMonitorInfo } from '@ng-desktop/platform';
import { bindDestroyRefCleanup, parseBridgePayloadObject } from '../core/bridge-events';
import type { NativeDisplayEvent } from '../core/desktop-types';

/**
 * Cohesive Angular service exposing multi-monitor enumeration, work-area bounds, and DPI scale reactivity.
 */
@Injectable({ providedIn: 'root' })
export class NativeDisplayService {
  private readonly bridge = ensureNgNativeBridge();
  private readonly displayListeners = new Set<(event: NativeDisplayEvent) => void>();
  private readonly _displayScaleFactor: WritableSignal<number> = signal(1);

  readonly displayScaleFactor: Signal<number>;

  constructor() {
    this.displayScaleFactor = this._displayScaleFactor.asReadonly();

    this.bridge.listen?.('win', 'display-changed', (raw) => {
      const parsed = parseBridgePayloadObject(raw);
      const scaleFactor = Number(parsed['scaleFactor'] ?? this._displayScaleFactor()) || 1;
      const geom = this.bridge.getWindowGeometry?.();
      const event: NativeDisplayEvent = {
        scaleFactor,
        width: Number(parsed['width'] ?? geom?.width ?? 1020),
        height: Number(parsed['height'] ?? geom?.height ?? 720),
      };
      this._displayScaleFactor.set(scaleFactor);
      for (const handler of Array.from(this.displayListeners)) {
        handler(event);
      }
    });
  }

  onDisplayChange(
    handler: (event: NativeDisplayEvent) => void,
    destroyRef?: DestroyRef,
  ): () => void {
    this.displayListeners.add(handler);
    return bindDestroyRefCleanup(() => {
      this.displayListeners.delete(handler);
    }, destroyRef);
  }

  /** Enumerates connected OS displays, work areas, and DPI scale factors. */
  listMonitors(): NativeMonitorInfo[] {
    return this.bridge.listMonitors?.() ?? [];
  }
}
