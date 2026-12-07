import { extractComponentMetadata } from './ast-metadata-extractor.mjs';

describe('ast-metadata-extractor coverage', () => {
  it('extracts backtick templates, computed expressions, and signal set/update methods', () => {
    const source = `
      import { Component, computed, signal } from '@angular/core';

      @Component({
        selector: 'app-stats',
        template: \`<ng-label [text]="summary()"></ng-label>\`,
      })
      export class StatsComponent {
        readonly base = signal(10);
        readonly scale = signal(2);
        readonly doubled = computed(() => this.base() * this.scale() + 4 - 2 / 1);
        readonly flags = computed(() => this.base() > 5);
        readonly pair = computed(() => [this.base(), { doubled: this.doubled() }]);

        reset(): void {
          this.base.set(0);
        }

        inc(): void {
          this.base.update((n) => n + 3);
        }

        dec(): void {
          this.base.update((n) => n - 1);
        }
      }
    `;

    const meta = extractComponentMetadata(source, 'stats.component.ts');
    expect(meta.component.selector).toBe('app-stats');
    expect(meta.methods['reset']).toEqual({ kind: 'set', signalName: 'base', value: 0 });
    expect(meta.methods['inc']).toEqual({ kind: 'add', signalName: 'base', value: 3 });
    expect(meta.methods['dec']).toEqual({ kind: 'add', signalName: 'base', value: -1 });
    expect(meta.state['doubled']).toBe('22');
    expect(meta.state['flags']).toBe('true');
  });
});
