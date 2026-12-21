import { Component, DestroyRef, effect, inject, input, signal } from '@angular/core';
import { DocsLiveAnnouncerService } from '../core/live-announcer.service';

@Component({
  selector: 'docs-code-block',
  template: `
    <div class="code-block">
      @if (copyable()) {
        <div class="code-toolbar">
          <button
            type="button"
            class="btn btn-ghost copy-btn"
            [attr.aria-label]="copyLabel()"
            (click)="copyCode()"
          >
            {{ copied() ? 'Copied' : copyButtonText() }}
          </button>
        </div>
      }
      <pre
        tabindex="0"
        [attr.aria-label]="ariaLabel()"
        [style.max-height]="maxHeight()"
      ><code>{{ code() }}</code></pre>
    </div>
  `,
  styles: `
    :host {
      display: block;
      min-width: 0;
    }

    .code-block {
      display: grid;
      gap: 0.45rem;
      min-width: 0;
    }

    .code-toolbar {
      display: flex;
      justify-content: flex-end;
    }

    .copy-btn {
      min-height: 2.15rem;
      padding: 0.35rem 0.8rem;
      font-size: 0.85rem;
    }
  `,
})
export class DocsCodeBlockComponent {
  private readonly destroyRef = inject(DestroyRef);
  private readonly liveAnnouncer = inject(DocsLiveAnnouncerService);

  readonly code = input.required<string>();
  readonly ariaLabel = input.required<string>();
  readonly copyable = input<boolean>(false);
  readonly copyLabel = input<string>('Copy code');
  readonly copyButtonText = input<string>('Copy');
  readonly copiedAnnouncement = input<string | null>(null);
  readonly maxHeight = input<string | null>(null);

  readonly copied = signal<boolean>(false);
  private copyTimer: ReturnType<typeof setTimeout> | undefined;

  constructor() {
    effect(() => {
      this.code();
      this.copied.set(false);
      if (this.copyTimer !== undefined) {
        clearTimeout(this.copyTimer);
        this.copyTimer = undefined;
      }
    });

    this.destroyRef.onDestroy(() => {
      if (this.copyTimer !== undefined) {
        clearTimeout(this.copyTimer);
      }
    });
  }

  async copyCode(): Promise<void> {
    if (!globalThis.navigator?.clipboard?.writeText) {
      return;
    }
    try {
      await globalThis.navigator.clipboard.writeText(this.code());
      this.copied.set(true);
      const customAnnouncement = this.copiedAnnouncement()?.trim();
      const target =
        this.copyLabel()
          .replace(/^copy\s+/i, '')
          .trim() || 'code';
      this.liveAnnouncer.announce(customAnnouncement || `Copied ${target}`);
      if (this.copyTimer !== undefined) {
        clearTimeout(this.copyTimer);
      }
      this.copyTimer = setTimeout(() => {
        this.copyTimer = undefined;
        this.copied.set(false);
      }, 1800);
    } catch {
      // Do not indicate success when clipboard write fails.
    }
  }
}
