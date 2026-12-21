import { DestroyRef, inject, Injectable, signal } from '@angular/core';

@Injectable({
  providedIn: 'root',
})
export class DocsLiveAnnouncerService {
  private readonly destroyRef = inject(DestroyRef);
  private readonly currentMessage = signal<string>('');
  private debounceTimer: ReturnType<typeof setTimeout> | undefined;
  private repeatTimer: ReturnType<typeof setTimeout> | undefined;

  readonly message = this.currentMessage.asReadonly();

  constructor() {
    this.destroyRef.onDestroy(() => {
      this.clearTimers();
    });
  }

  announce(text: string): void {
    const normalized = text.trim();
    this.clearTimers();
    if (!normalized) {
      this.currentMessage.set('');
      return;
    }

    if (this.currentMessage() === normalized) {
      this.currentMessage.set('');
      this.repeatTimer = setTimeout(() => {
        this.repeatTimer = undefined;
        this.currentMessage.set(normalized);
      }, 0);
      return;
    }

    this.currentMessage.set(normalized);
  }

  announceDebounced(text: string, delayMs = 250): void {
    if (this.debounceTimer !== undefined) {
      clearTimeout(this.debounceTimer);
    }
    this.debounceTimer = setTimeout(() => {
      this.debounceTimer = undefined;
      this.announce(text);
    }, delayMs);
  }

  clear(): void {
    this.clearTimers();
    this.currentMessage.set('');
  }

  private clearTimers(): void {
    if (this.debounceTimer !== undefined) {
      clearTimeout(this.debounceTimer);
      this.debounceTimer = undefined;
    }
    if (this.repeatTimer !== undefined) {
      clearTimeout(this.repeatTimer);
      this.repeatTimer = undefined;
    }
  }
}
