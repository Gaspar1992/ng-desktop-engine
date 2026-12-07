import { DestroyRef, Injectable, Signal, signal, WritableSignal } from '@angular/core';
import {
  ensureNgNativeBridge,
  type NativePowerStatus,
  type NativeWakeLockKind,
} from '@ng-desktop/platform';
import { bindDestroyRefCleanup, parseBridgePayloadObject } from '../core/bridge-events';

/**
 * Cohesive Angular service managing OS battery/AC power telemetry and display/system wake-lock guards.
 */
@Injectable({ providedIn: 'root' })
export class NativePowerService {
  private readonly bridge = ensureNgNativeBridge();
  private readonly powerListeners = new Set<(status: NativePowerStatus) => void>();
  private readonly _powerStatus: WritableSignal<NativePowerStatus>;
  private readonly _wakeLockCount: WritableSignal<number>;

  readonly powerStatus: Signal<NativePowerStatus>;
  readonly wakeLockCount: Signal<number>;

  constructor() {
    this._powerStatus = signal<NativePowerStatus>(
      this.bridge.getPowerStatus?.() ?? {
        onBattery: false,
        batteryPercent: null,
        charging: false,
      },
    );
    this._wakeLockCount = signal<number>(this.bridge.getWakeLockCount?.() ?? 0);
    this.powerStatus = this._powerStatus.asReadonly();
    this.wakeLockCount = this._wakeLockCount.asReadonly();

    this.bridge.listen?.('__host__', 'power-changed', (raw) => {
      const parsed = parseBridgePayloadObject(raw);
      const next: NativePowerStatus = {
        onBattery: Boolean(parsed['onBattery']),
        batteryPercent:
          typeof parsed['batteryPercent'] === 'number' ? parsed['batteryPercent'] : null,
        charging: Boolean(parsed['charging']),
      };
      this._powerStatus.set(next);
      for (const handler of Array.from(this.powerListeners)) {
        handler(next);
      }
    });
  }

  onPowerChange(handler: (status: NativePowerStatus) => void, destroyRef?: DestroyRef): () => void {
    this.powerListeners.add(handler);
    return bindDestroyRefCleanup(() => {
      this.powerListeners.delete(handler);
    }, destroyRef);
  }

  /**
   * Acquires an OS display/system wake lock and returns an idempotent release callback.
   * When `destroyRef` is provided, the wake lock is automatically released on destroy.
   */
  acquireWakeLock(
    kind: NativeWakeLockKind = 'display',
    reason = 'Application activity',
    destroyRef?: DestroyRef,
  ): () => void {
    const lockId = this.bridge.acquireWakeLock?.(kind, reason) ?? 0;
    if (lockId > 0) {
      this._wakeLockCount.set(this.bridge.getWakeLockCount?.() ?? this._wakeLockCount() + 1);
    }
    let released = false;
    const release = () => {
      if (released || lockId <= 0) {
        return;
      }
      released = true;
      this.bridge.releaseWakeLock?.(lockId);
      this._wakeLockCount.set(
        this.bridge.getWakeLockCount?.() ?? Math.max(0, this._wakeLockCount() - 1),
      );
    };
    return bindDestroyRefCleanup(release, destroyRef);
  }
}
