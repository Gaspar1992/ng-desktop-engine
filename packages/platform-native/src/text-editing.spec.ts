import { describe, expect, it } from 'vitest';
import { NativeImeCompositionTracker, NativeTextUndoStack } from './text-editing';

describe('NativeImeCompositionTracker & NativeTextUndoStack', () => {
  it('tracks IME preedit lifecycle across start, update, end, and reset', () => {
    const tracker = new NativeImeCompositionTracker();
    expect(tracker.isComposing).toBe(false);

    expect(tracker.onCompositionStart('')).toEqual({ composing: true, text: '' });
    expect(tracker.onCompositionUpdate('にほ')).toEqual({ composing: true, text: 'にほ' });
    expect(tracker.isComposing).toBe(true);

    expect(tracker.onCompositionEnd('日本')).toEqual({ composing: false, text: '日本' });
    expect(tracker.isComposing).toBe(false);

    tracker.onCompositionStart('a');
    tracker.reset();
    expect(tracker.state).toEqual({ composing: false, text: '' });
  });

  it('pushes snapshots, coalesces duplicates, truncates redo branch, and enforces maxEntries', () => {
    const stack = new NativeTextUndoStack('init', 3);
    expect(stack.canUndo()).toBe(false);
    expect(stack.canRedo()).toBe(false);

    expect(stack.push('init')).toBe(false);
    expect(stack.push('v1')).toBe(true);
    expect(stack.push('v2')).toBe(true);
    expect(stack.push('v3')).toBe(true);

    expect(stack.current).toBe('v3');
    expect(stack.undo()).toBe('v2');
    expect(stack.undo()).toBe('v1');
    expect(stack.undo()).toBeNull();
    expect(stack.redo()).toBe('v2');

    expect(stack.push('v2-branch')).toBe(true);
    expect(stack.canRedo()).toBe(false);

    stack.clear('fresh');
    expect(stack.current).toBe('fresh');
    expect(stack.canUndo()).toBe(false);
  });
});
