// @ts-expect-error -- internal ESM helper without .d.mts
import { applyDeclaration, toPixelInt } from './style-declarations.mjs';

describe('style-declarations full branch coverage', () => {
  it('parses pixels, opacity, font-weight, transitions, grid columns, and alignment keywords', () => {
    expect(toPixelInt('24px')).toBe(24);
    expect(toPixelInt('-5px')).toBeNull();

    const rule: Record<string, unknown> = { spacing: '0' };
    applyDeclaration(rule, 'background-color', '#0f172a');
    applyDeclaration(rule, 'color', '#f8fafc');
    applyDeclaration(rule, 'padding', '12px');
    applyDeclaration(rule, 'row-gap', '8px');
    applyDeclaration(rule, 'gap', '16px');
    applyDeclaration(rule, 'border-radius', '10px');
    applyDeclaration(rule, 'font-size', '14px');
    applyDeclaration(rule, 'font-weight', 'bold');
    applyDeclaration(rule, 'min-width', '200px');
    applyDeclaration(rule, 'min-height', '100px');
    applyDeclaration(rule, 'opacity', '75%');
    applyDeclaration(rule, 'opacity', '0.5');
    applyDeclaration(rule, 'transition', 'opacity 200ms');
    applyDeclaration(rule, 'transition-duration', '0.3s');
    applyDeclaration(rule, 'transition-property', 'background');
    applyDeclaration(rule, 'width', '100%');
    applyDeclaration(rule, 'height', '100%');
    applyDeclaration(rule, 'grid-template-columns', 'repeat(3, 1fr)');
    applyDeclaration(rule, 'justify-self', 'flex-start');
    applyDeclaration(rule, 'align-self', 'flex-end');
    applyDeclaration(rule, 'justify-content', 'center');
    applyDeclaration(rule, 'align-items', 'stretch');

    expect(rule['background']).toBe('#0f172a');
    expect(rule['padding']).toBe('12');
    expect(rule['spacing']).toBe('16');
    expect(rule['fontWeight']).toBe(700);
    expect(rule['opacity']).toBe(50);
    expect(rule['hexpand']).toBe(true);
    expect(rule['vexpand']).toBe(true);
    expect(rule['halign']).toBe('start');
    expect(rule['valign']).toBe('end');
  });
});
