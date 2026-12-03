/**
 * IME composition state and bounded text undo/redo stack helpers for native text widgets
 * (`<ng-entry>`, `<ng-text-view>`, `<ng-search-entry>`, `<ng-password-entry>`).
 */

export interface NativeImeCompositionState {
  readonly composing: boolean;
  readonly text: string;
}

/**
 * Tracks `compositionstart`, `compositionupdate`, and `compositionend` events so reactive forms
 * and validators can defer commits until an IME sequence finalizes.
 */
export class NativeImeCompositionTracker {
  private composing = false;
  private preeditText = '';

  get state(): NativeImeCompositionState {
    return {
      composing: this.composing,
      text: this.preeditText,
    };
  }

  get isComposing(): boolean {
    return this.composing;
  }

  onCompositionStart(initialText = ''): NativeImeCompositionState {
    this.composing = true;
    this.preeditText = initialText;
    return this.state;
  }

  onCompositionUpdate(text: string): NativeImeCompositionState {
    this.composing = true;
    this.preeditText = text;
    return this.state;
  }

  onCompositionEnd(committedText = ''): NativeImeCompositionState {
    this.composing = false;
    this.preeditText = committedText;
    return this.state;
  }

  reset(): void {
    this.composing = false;
    this.preeditText = '';
  }
}

/**
 * Bounded text undo/redo history stack with consecutive-duplicate coalescing.
 */
export class NativeTextUndoStack {
  private readonly maxEntries: number;
  private history: string[];
  private cursor: number;

  constructor(initialValue = '', maxEntries = 100) {
    this.maxEntries = Math.max(2, Math.floor(maxEntries));
    this.history = [initialValue];
    this.cursor = 0;
  }

  get current(): string {
    return this.history[this.cursor] ?? '';
  }

  canUndo(): boolean {
    return this.cursor > 0;
  }

  canRedo(): boolean {
    return this.cursor + 1 < this.history.length;
  }

  push(value: string): boolean {
    if (value === this.current) {
      return false;
    }
    if (this.cursor + 1 < this.history.length) {
      this.history = this.history.slice(0, this.cursor + 1);
    }
    this.history.push(value);
    if (this.history.length > this.maxEntries) {
      this.history.shift();
    }
    this.cursor = this.history.length - 1;
    return true;
  }

  undo(): string | null {
    if (!this.canUndo()) {
      return null;
    }
    this.cursor -= 1;
    return this.current;
  }

  redo(): string | null {
    if (!this.canRedo()) {
      return null;
    }
    this.cursor += 1;
    return this.current;
  }

  clear(initialValue = ''): void {
    this.history = [initialValue];
    this.cursor = 0;
  }
}
