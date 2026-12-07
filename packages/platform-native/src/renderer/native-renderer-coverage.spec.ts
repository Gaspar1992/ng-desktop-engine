import { TestBed } from '@angular/core/testing';
import { provideNativeTesting } from '@ng-desktop/testing';
import { ensureNgNativeBridge, NativeElementNode, NativeRendererFactory2 } from '../index';

describe('NativeRenderer2 DOM-like tree and attribute edge cases', () => {
  it('handles insertBefore refChild, cross-parent move, removeChild, selectRootElement, disabled, and removeAttribute class', async () => {
    TestBed.configureTestingModule({ providers: [provideNativeTesting()] });
    const bridge = ensureNgNativeBridge();
    bridge.__drainQueue();
    const factory = TestBed.inject(NativeRendererFactory2);
    const renderer = factory.createRenderer(null, null);

    const rootWin = renderer.selectRootElement('#main_win');
    expect(renderer.selectRootElement(rootWin)).toBe(rootWin);
    expect(renderer.selectRootElement('#main_win')).toBe(rootWin);

    const boxA = renderer.createElement('ng-box') as NativeElementNode;
    const boxB = renderer.createElement('ng-box') as NativeElementNode;
    const child1 = renderer.createElement('ng-button') as NativeElementNode;
    const child2 = renderer.createElement('ng-button') as NativeElementNode;
    const img = renderer.createElement('ng-image') as NativeElementNode;

    renderer.appendChild(rootWin, boxA);
    renderer.appendChild(rootWin, boxB);
    renderer.appendChild(boxA, child1);
    renderer.insertBefore(boxA, child2, child1);
    expect(boxA.children[0]).toBe(child2);

    // Move child2 from boxA to boxB
    renderer.appendChild(boxB, child2);
    expect(boxB.children).toContain(child2);
    expect(boxA.children).not.toContain(child2);

    // Text node + removal
    const txt = renderer.createText('Hello') as NativeElementNode;
    renderer.appendChild(boxA, txt);
    renderer.removeChild(boxA, txt);
    renderer.removeChild(boxB, child2);

    // Attributes: _nghost, disabled, image src, class + removeAttribute
    renderer.setAttribute(boxA, '_nghost-c99', '');
    renderer.setAttribute(child1, 'disabled', 'true');
    expect(child1.attributes.get('sensitive')).toBe('false');
    renderer.setAttribute(img, 'src', 'asset://icon.png');
    renderer.setAttribute(boxA, 'class', 'card active');
    renderer.removeAttribute(boxA, 'class');
    expect(boxA.classes.size).toBe(0);

    // setStyle & removeStyle layout mappings
    const styleProps: Array<[string, string]> = [
      ['width', '100%'],
      ['height', '100%'],
      ['justify-self', 'center'],
      ['align-self', 'flex-end'],
      ['margin-left', '8'],
      ['margin-right', '12'],
      ['flex-direction', 'row'],
      ['gap', '6'],
      ['row-gap', '4'],
      ['column-gap', '4'],
      ['flex', '1'],
    ];
    for (const [k, v] of styleProps) {
      renderer.setStyle(boxA, k, v);
      renderer.removeStyle(boxA, k);
    }

    // setProperty branches
    renderer.setProperty(boxA, 'className', 'row-item');
    renderer.setProperty(child1, 'disabled', true);
    renderer.setProperty(child1, 'hidden', true);
    renderer.setProperty(child1, 'checked', true);
    expect(child1.checked).toBe(true);
    expect(child1.attributes.get('visible')).toBe('false');

    // setValue on materialized text node + non-text node
    const matText = renderer.createText('Initial') as NativeElementNode;
    renderer.appendChild(boxA, matText);
    renderer.setValue(matText, 'Updated');
    renderer.setValue(child1, 'BtnText');

    // HTML <input> morphing with disabled, class, and type="search"
    const inputEl = renderer.createElement('input') as NativeElementNode;
    renderer.setAttribute(inputEl, 'disabled', 'true');
    renderer.setAttribute(inputEl, 'class', 'search-box');
    renderer.setAttribute(inputEl, 'placeholder', 'Find...');
    renderer.appendChild(boxA, inputEl);
    renderer.setAttribute(inputEl, 'type', 'search');
    expect(inputEl.tag).toBe('ng-search-entry');

    // Fallback bridge async/batch/stream/ws helpers
    const prevBridge = (globalThis as Record<string, unknown>)['__NG_NATIVE_BRIDGE__'];
    delete (globalThis as Record<string, unknown>)['__NG_NATIVE_BRIDGE__'];
    try {
      const fb = ensureNgNativeBridge();
      if (typeof fb.httpRequestAsync === 'function') {
        const batchRes = fb.httpBatchRequest!([{ method: 'GET', url: 'https://example.com/1' }]);
        expect(batchRes).toHaveLength(1);
        const ac = new AbortController();
        ac.abort();
        await expect(
          fb.httpRequestAsync('GET', 'https://example.com/2', undefined, { signal: ac.signal }),
        ).rejects.toThrow('aborted');
        const okAsync = await fb.httpRequestAsync('GET', 'https://example.com/2');
        expect(okAsync.transport).toBe('js-fallback');
        const batchAsync = await fb.httpBatchRequestAsync!([
          { method: 'GET', url: 'https://example.com/3' },
        ]);
        expect(batchAsync).toHaveLength(1);
        expect(fb.httpStreamCancel!(1)).toBe(false);
        expect(fb.wsSend!(1, 'hi')).toBe(false);
        expect(fb.wsClose!(1)).toBe(false);
      }
    } finally {
      if (prevBridge !== undefined) {
        (globalThis as Record<string, unknown>)['__NG_NATIVE_BRIDGE__'] = prevBridge;
      }
    }
  });
});
