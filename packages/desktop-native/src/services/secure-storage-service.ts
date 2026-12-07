import { Injectable } from '@angular/core';
import { ensureNgNativeBridge } from '@ng-desktop/platform';

/**
 * Capability-gated OS Keychain / secret storage service (`libsecret`, macOS `Keychain`,
 * Windows `DPAPI` / in-memory sandbox fallback), gated by the `secure-storage` permission.
 */
@Injectable({ providedIn: 'root' })
export class NativeSecureStorageService {
  private readonly bridge = ensureNgNativeBridge();

  getSecret(key: string): string | null {
    return this.bridge.secretGet?.(key) ?? null;
  }

  setSecret(key: string, value: string): boolean {
    return this.bridge.secretSet?.(key, value) ?? false;
  }

  deleteSecret(key: string): boolean {
    return this.bridge.secretDelete?.(key) ?? false;
  }

  hasSecret(key: string): boolean {
    return this.getSecret(key) !== null;
  }
}
