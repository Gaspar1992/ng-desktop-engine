import { parseTemplate } from '@angular/compiler';
import {
  applyPipeTransform,
  evaluateBoundValue,
  evaluateScalarAst,
  extractReactiveCondition,
  invertComparisonOp,
  resolveCollectionValue,
  // @ts-expect-error -- internal ESM helper without .d.mts
} from './template-pipes.mjs';

describe('template-pipes AST evaluator and pipe branches', () => {
  it('evaluates arithmetic, comparison, logical, ternary, array, and pipe expressions', () => {
    const parseExpr = (expr: string) => {
      const res = parseTemplate(
        `<span [title]="${expr.replaceAll('"', "'")}"></span>`,
        'test.html',
      );
      const el = res.nodes[0] as unknown as { inputs: Array<{ value: { ast: unknown } }> };
      return el.inputs[0]!.value.ast;
    };
    const state = {
      count: 10,
      zero: 0,
      flag: true,
      empty: '',
      user: '{"name":"Ada"}',
    };

    expect(evaluateScalarAst(parseExpr('count + 5'), state).value).toBe(15);
    expect(evaluateScalarAst(parseExpr('count - 3'), state).value).toBe(7);
    expect(evaluateScalarAst(parseExpr('count * 2'), state).value).toBe(20);
    expect(evaluateScalarAst(parseExpr('count / 2'), state).value).toBe(5);
    expect(evaluateScalarAst(parseExpr('count / zero'), state).value).toBe(0);
    expect(evaluateScalarAst(parseExpr('count == 10'), state).value).toBe(true);
    expect(evaluateScalarAst(parseExpr('count != 5'), state).value).toBe(true);
    expect(evaluateScalarAst(parseExpr('count > 5'), state).value).toBe(true);
    expect(evaluateScalarAst(parseExpr('count < 20'), state).value).toBe(true);
    expect(evaluateScalarAst(parseExpr('count >= 10'), state).value).toBe(true);
    expect(evaluateScalarAst(parseExpr('count <= 10'), state).value).toBe(true);
    expect(evaluateScalarAst(parseExpr('flag && count'), state).value).toBe(true);
    expect(evaluateScalarAst(parseExpr('zero || flag'), state).value).toBe(true);
    expect(evaluateScalarAst(parseExpr('missing ?? "fallback"'), state).value).toBe('fallback');
    expect(evaluateScalarAst(parseExpr('!flag'), state).value).toBe(false);
    expect(evaluateScalarAst(parseExpr('(count + 1)'), state).value).toBe(11);
    expect(
      evaluateScalarAst({ elements: [{ value: 1 }, { value: 2 }, { value: 3 }] }, state).value,
    ).toEqual([1, 2, 3]);
    expect(evaluateScalarAst(parseExpr('flag ? "yes" : "no"'), state).value).toBe('yes');
    expect(evaluateScalarAst(parseExpr('user.name'), state).value).toBe('Ada');

    expect(applyPipeTransform([1, 2, 3, 4], 'slice', [1, 3])).toEqual([2, 3]);
    expect(applyPipeTransform('abcdef', 'slice', [0, 3])).toBe('abc');
    expect(applyPipeTransform({ a: 1 }, 'json')).toBe('{"a":1}');
    expect(applyPipeTransform('', 'default', ['N/A'])).toBe('N/A');
    expect(applyPipeTransform(null, 'coalesce', ['None'])).toBe('None');

    const bound = evaluateBoundValue({ ast: parseExpr('user.name | uppercase') }, state);
    expect(bound.text).toBe('ADA');
    expect(bound.templatePattern).toBe('{|uppercase}');

    // Interpolation AST branch
    const interp = parseTemplate('<span>Hello {{ user.name }}!</span>', 'test.html');
    const span = interp.nodes[0] as unknown as {
      children: Array<{ value: { ast: unknown } }>;
    };
    const interpBound = evaluateBoundValue({ ast: span.children[0]!.value.ast }, state);
    expect(interpBound.text).toBe('Hello Ada!');

    // invertComparisonOp, extractReactiveCondition, resolveCollectionValue
    expect(invertComparisonOp('==')).toBe('!=');
    expect(invertComparisonOp('!=')).toBe('==');
    expect(invertComparisonOp('>')).toBe('<=');
    expect(invertComparisonOp('<=')).toBe('>');
    expect(invertComparisonOp('<')).toBe('>=');
    expect(invertComparisonOp('>=')).toBe('<');
    expect(invertComparisonOp('??')).toBe('!=');

    const nums = { count: 10 };
    expect(extractReactiveCondition(parseExpr('!(count > 5)'), nums)).toEqual({
      signalName: 'count',
      op: '<=',
      rhs: 5,
    });
    expect(extractReactiveCondition(parseExpr('count == true'), nums)).toEqual({
      signalName: 'count',
      op: '==',
      rhs: 1,
    });
    expect(extractReactiveCondition(parseExpr('count'), nums)).toEqual({
      signalName: 'count',
      op: '!=',
      rhs: 0,
    });

    expect(resolveCollectionValue(parseExpr('jsonArr'), { jsonArr: '["a","b"]' })).toEqual([
      'a',
      'b',
    ]);
    expect(resolveCollectionValue(parseExpr('csv'), { csv: 'x, y, z' })).toEqual(['x', 'y', 'z']);
    expect(resolveCollectionValue(parseExpr('badJson'), { badJson: '[oops' })).toEqual([]);
    expect(resolveCollectionValue(parseExpr('emptyStr'), { emptyStr: '' })).toEqual([]);
    expect(resolveCollectionValue(parseExpr('numVal'), { numVal: 42 })).toEqual([]);
  });
});
