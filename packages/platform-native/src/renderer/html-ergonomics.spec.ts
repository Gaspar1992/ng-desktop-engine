import { TestBed } from '@angular/core/testing';
import { beforeEach, describe, expect, it } from 'vitest';
import {
  ensureNgNativeBridge,
  HtmlTagResolver,
  type InlineRichNode,
  NativeRendererFactory2,
  PangoMarkupFormatter,
  PlainTextFormatter,
  provideNativePlatform,
} from '../index';

describe('HTML-first ergonomics in NativeRenderer2', () => {
  beforeEach(() => {
    globalThis.__NG_NATIVE__ = undefined;
    ensureNgNativeBridge().__drainQueue();
    TestBed.configureTestingModule({
      providers: [provideNativePlatform()],
    });
  });

  it('morphs <input type="..."> dynamically into specialized native widgets while preserving parent position', () => {
    const bridge = ensureNgNativeBridge();
    bridge.__drainQueue();
    const factory = TestBed.inject(NativeRendererFactory2);
    const renderer = factory.createRenderer(null, null);

    const win = renderer.selectRootElement('ng-window');
    const box = renderer.createElement('div');
    const checkInput = renderer.createElement('input');
    const rangeInput = renderer.createElement('input');
    const tail = renderer.createElement('span');

    renderer.appendChild(box, checkInput);
    renderer.appendChild(box, rangeInput);
    renderer.appendChild(box, tail);
    renderer.appendChild(win, box);

    renderer.addClass(checkInput, 'agree-toggle');
    renderer.setAttribute(checkInput, 'type', 'checkbox');
    renderer.setAttribute(rangeInput, 'type', 'range');

    const switchInput = renderer.createElement('input');
    renderer.setProperty(switchInput, 'type', 'switch');
    renderer.appendChild(box, switchInput);

    const queue = bridge.__drainQueue();
    expect(checkInput.tag).toBe('ng-check-button');
    expect(rangeInput.tag).toBe('ng-slider');
    expect(switchInput.tag).toBe('ng-switch');

    expect(queue).toContain(`create ${checkInput.id} ng-check-button`);
    expect(queue).toContain(`add_class ${checkInput.id} agree-toggle`);
    expect(queue).toContain(`insert_before ${box.id} ${checkInput.id} ${rangeInput.id}`);
    expect(queue).toContain(`create ${rangeInput.id} ng-slider`);
    expect(queue).toContain(`create ${switchInput.id} ng-switch`);
  });

  it('promotes <div> containers with display: grid or overflow: auto to ng-grid and ng-scroll', () => {
    const bridge = ensureNgNativeBridge();
    bridge.__drainQueue();
    const factory = TestBed.inject(NativeRendererFactory2);
    const renderer = factory.createRenderer(null, null);

    const gridDiv = renderer.createElement('div');
    renderer.setStyle(gridDiv, 'display', 'grid');
    expect(gridDiv.tag).toBe('ng-grid');

    const scrollDiv = renderer.createElement('section');
    renderer.setStyle(scrollDiv, 'overflow-y', 'auto');
    expect(scrollDiv.tag).toBe('ng-scroll');

    const queue = bridge.__drainQueue();
    expect(queue).toContain(`create ${gridDiv.id} ng-grid`);
    expect(queue).toContain(`create ${scrollDiv.id} ng-scroll`);
  });

  it('collapses inline rich-text children inside <p> into escaped Pango markup and updates on setValue', () => {
    const bridge = ensureNgNativeBridge();
    bridge.__drainQueue();
    const factory = TestBed.inject(NativeRendererFactory2);
    const renderer = factory.createRenderer(null, null);

    const p = renderer.createElement('p');
    const t1 = renderer.createText('Hello & ');
    const strong = renderer.createElement('strong');
    const strongText = renderer.createText('<World>');
    const space = renderer.createText(' ');
    const em = renderer.createElement('em');
    const emText = renderer.createText('fast');
    const link = renderer.createElement('a');
    const linkText = renderer.createText('docs');

    renderer.appendChild(strong, strongText);
    renderer.appendChild(em, emText);
    renderer.appendChild(link, linkText);
    renderer.appendChild(p, t1);
    renderer.appendChild(p, strong);
    renderer.appendChild(p, space);
    renderer.appendChild(p, em);
    renderer.appendChild(p, link);

    expect(strong.isVirtual).toBe(true);
    expect(em.isVirtual).toBe(true);
    expect(link.isVirtual).toBe(true);

    let queue = bridge.__drainQueue();
    expect(queue).toContain(`attr ${p.id} markup true`);
    expect(queue).toContain(
      `text ${p.id} Hello &amp; <b>&lt;World&gt;</b> <i>fast</i><span underline="single">docs</span>`,
    );

    renderer.setValue(strongText, 'Angular');
    queue = bridge.__drainQueue();
    expect(queue).toContain(
      `text ${p.id} Hello &amp; <b>Angular</b> <i>fast</i><span underline="single">docs</span>`,
    );
  });

  it('supports custom HtmlTagResolver rules and interchangeable RichTextFormatter strategies', () => {
    const customResolver = new HtmlTagResolver().register({
      name: 'custom-date-input',
      resolve: (desc) => (desc.tag === 'input' && desc.type === 'date' ? 'ng-calendar' : null),
    });

    expect(customResolver.resolve({ tag: 'input', type: 'date' })).toBe('ng-calendar');
    expect(customResolver.resolve({ tag: 'input', type: 'checkbox' })).toBe('ng-check-button');
    expect(customResolver.resolve({ tag: 'div', display: 'grid' })).toBe('ng-grid');

    const ir: InlineRichNode[] = [
      { kind: 'text', value: 'A & B ' },
      { kind: 'styled', style: 'bold', children: [{ kind: 'text', value: 'bold' }] },
      { kind: 'styled', style: 'code', children: [{ kind: 'text', value: 'x<y' }] },
    ];
    expect(new PangoMarkupFormatter().format(ir)).toEqual({
      text: 'A &amp; B <b>bold</b><tt>x&lt;y</tt>',
      isMarkup: true,
    });
    expect(new PlainTextFormatter().format(ir)).toEqual({
      text: 'A & B boldx<y',
      isMarkup: false,
    });
  });
});
