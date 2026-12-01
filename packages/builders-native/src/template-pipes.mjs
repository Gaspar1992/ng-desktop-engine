import { ParenthesizedExpression, PrefixNot } from '@angular/compiler';

const CURRENCY_SYMBOLS = {
  USD: '$',
  EUR: '€',
  GBP: '£',
  JPY: '¥',
};

function parseDecimalDigitsInfo(digitsInfo = '1.0-3') {
  const match = String(digitsInfo).match(/^(\d+)\.(\d+)-(\d+)$/);
  if (!match) {
    return { minInt: 1, minFrac: 0, maxFrac: 3 };
  }
  const minInt = Number.parseInt(match[1], 10);
  const minFrac = Number.parseInt(match[2], 10);
  const maxFrac = Math.max(minFrac, Number.parseInt(match[3], 10));
  return { minInt, minFrac, maxFrac };
}

function formatNumberDigits(rawValue, digitsInfo = '1.0-3') {
  const num = Number(rawValue);
  if (!Number.isFinite(num)) return String(rawValue ?? '');
  const { minInt, minFrac, maxFrac } = parseDecimalDigitsInfo(digitsInfo);
  return new Intl.NumberFormat('en-US', {
    minimumIntegerDigits: Math.max(1, minInt),
    minimumFractionDigits: minFrac,
    maximumFractionDigits: maxFrac,
  }).format(num);
}

/**
 * Applies built-in Angular pipe transformations (`uppercase`, `lowercase`, `titlecase`,
 * `number`, `currency`, `percent`, `slice`, `json`, `default`) at template compile time.
 */
export function applyPipeTransform(value, pipeName, args = []) {
  const name = String(pipeName).trim();
  switch (name) {
    case 'uppercase':
      return String(value ?? '').toUpperCase();
    case 'lowercase':
      return String(value ?? '').toLowerCase();
    case 'titlecase':
      return String(value ?? '').replace(/\w\S*/g, (word) => {
        return word.charAt(0).toUpperCase() + word.slice(1).toLowerCase();
      });
    case 'number':
    case 'decimal':
      return formatNumberDigits(value, args[0] ?? '1.0-3');
    case 'currency': {
      const code = String(args[0] ?? 'USD').toUpperCase();
      const display = String(args[1] ?? 'symbol');
      const symbol = display === 'code' ? `${code} ` : (CURRENCY_SYMBOLS[code] ?? `${code} `);
      const formatted = formatNumberDigits(value, args[2] ?? '1.2-2');
      return `${symbol}${formatted}`;
    }
    case 'percent': {
      const num = Number(value);
      if (!Number.isFinite(num)) return String(value ?? '');
      return `${formatNumberDigits(num * 100, args[0] ?? '1.0-2')}%`;
    }
    case 'slice': {
      const start = Number(args[0] ?? 0);
      const end = args[1] !== undefined ? Number(args[1]) : undefined;
      if (Array.isArray(value) || typeof value === 'string') {
        return value.slice(start, end);
      }
      return String(value ?? '').slice(start, end);
    }
    case 'json':
      return typeof value === 'string' ? value : JSON.stringify(value);
    case 'default':
    case 'coalesce':
      return value === null || value === undefined || value === '' ? (args[0] ?? '') : value;
    default:
      return value;
  }
}

function readStatePath(pathParts, state) {
  if (pathParts.length === 0) return { found: false, value: undefined };

  const joined = pathParts.join('.');
  if (joined in state) {
    return { found: true, value: state[joined] };
  }

  let current = state[pathParts[0]];
  if (!(pathParts[0] in state)) {
    return { found: false, value: undefined };
  }

  for (let i = 1; i < pathParts.length; i++) {
    if (typeof current === 'string' && current.trim().startsWith('{')) {
      try {
        current = JSON.parse(current);
      } catch {
        return { found: false, value: undefined };
      }
    }
    if (current && typeof current === 'object' && pathParts[i] in current) {
      current = current[pathParts[i]];
    } else {
      return { found: false, value: undefined };
    }
  }
  return { found: true, value: current };
}

export function collectReceiverChain(exprAst) {
  if (!exprAst) return null;
  if (exprAst.exp && typeof exprAst.name === 'string') {
    return collectReceiverChain(exprAst.exp);
  }
  if (exprAst.receiver && Array.isArray(exprAst.args)) {
    return collectReceiverChain(exprAst.receiver);
  }
  if (typeof exprAst.name === 'string') {
    if (!exprAst.receiver || exprAst.receiver.name === undefined) {
      return [exprAst.name];
    }
    const parent = collectReceiverChain(exprAst.receiver);
    return parent ? [...parent, exprAst.name] : [exprAst.name];
  }
  if (exprAst.receiver && typeof exprAst.receiver.name === 'string') {
    return [exprAst.receiver.name];
  }
  return null;
}

export function extractExpressionIdentifier(exprAst) {
  const chain = collectReceiverChain(exprAst);
  return chain && chain.length > 0 ? chain.join('.') : null;
}

export function evaluateScalarAst(ast, state) {
  if (!ast) {
    return { value: undefined, signalName: null, pipes: [] };
  }

  if (ast instanceof ParenthesizedExpression) {
    return evaluateScalarAst(ast.expression, state);
  }

  if (ast instanceof PrefixNot) {
    const inner = evaluateScalarAst(ast.expression, state);
    return { value: !isTruthyCondition(inner.value), signalName: null, pipes: [] };
  }

  if (typeof ast.name === 'string' && 'exp' in ast && Array.isArray(ast.args)) {
    const inner = evaluateScalarAst(ast.exp, state);
    const evaluatedArgs = ast.args.map((argAst) => evaluateScalarAst(argAst, state).value);
    const transformed = applyPipeTransform(inner.value, ast.name, evaluatedArgs);
    return {
      value: transformed,
      signalName: inner.signalName,
      pipes: [...inner.pipes, ast.name],
    };
  }

  if ('value' in ast && typeof ast.value !== 'object') {
    return { value: ast.value, signalName: null, pipes: [] };
  }

  if (Array.isArray(ast.elements)) {
    return {
      value: ast.elements.map((el) => evaluateScalarAst(el, state).value),
      signalName: null,
      pipes: [],
    };
  }

  if (typeof ast.operation === 'string' && ast.left !== undefined && ast.right !== undefined) {
    const l = evaluateScalarAst(ast.left, state).value;
    const r = evaluateScalarAst(ast.right, state).value;
    switch (ast.operation) {
      case '+':
        return {
          value:
            typeof l === 'string' || typeof r === 'string' ? `${l}${r}` : Number(l) + Number(r),
          signalName: null,
          pipes: [],
        };
      case '-':
        return { value: Number(l) - Number(r), signalName: null, pipes: [] };
      case '*':
        return { value: Number(l) * Number(r), signalName: null, pipes: [] };
      case '/':
        return { value: Number(r) === 0 ? 0 : Number(l) / Number(r), signalName: null, pipes: [] };
      case '==':
      case '===':
        return { value: String(l) === String(r), signalName: null, pipes: [] };
      case '!=':
      case '!==':
        return { value: String(l) !== String(r), signalName: null, pipes: [] };
      case '>':
        return { value: Number(l) > Number(r), signalName: null, pipes: [] };
      case '<':
        return { value: Number(l) < Number(r), signalName: null, pipes: [] };
      case '>=':
        return { value: Number(l) >= Number(r), signalName: null, pipes: [] };
      case '<=':
        return { value: Number(l) <= Number(r), signalName: null, pipes: [] };
      case '&&':
        return { value: Boolean(l) && Boolean(r), signalName: null, pipes: [] };
      case '||':
        return { value: Boolean(l) || Boolean(r), signalName: null, pipes: [] };
      case '??':
        return { value: l ?? r, signalName: null, pipes: [] };
      default:
        break;
    }
  }

  if (ast.condition !== undefined && ast.trueExp !== undefined && ast.falseExp !== undefined) {
    const cond = evaluateScalarAst(ast.condition, state).value;
    const isTruthy = cond !== 'false' && cond !== '0' && cond !== '' && Boolean(cond);
    return isTruthy
      ? evaluateScalarAst(ast.trueExp, state)
      : evaluateScalarAst(ast.falseExp, state);
  }

  const chain = collectReceiverChain(ast);
  if (chain) {
    const lookedUp = readStatePath(chain, state);
    return {
      value: lookedUp.found ? lookedUp.value : undefined,
      signalName: chain.length === 1 ? chain[0] : null,
      pipes: [],
    };
  }

  return { value: undefined, signalName: null, pipes: [] };
}

function buildPipePlaceholder(pipes) {
  if (!pipes || pipes.length === 0) return '{}';
  const last = pipes[pipes.length - 1];
  if (last === 'uppercase' || last === 'lowercase' || last === 'titlecase' || last === 'percent') {
    return `{|${last}}`;
  }
  return '{}';
}

export function evaluateBoundValue(boundValue, state) {
  const ast = boundValue?.ast;
  if (!ast) {
    return { text: '', rawValue: undefined, signalName: null, templatePattern: '{}' };
  }

  if (Array.isArray(ast.strings) && Array.isArray(ast.expressions)) {
    let text = '';
    for (let i = 0; i < ast.strings.length; i++) {
      text += ast.strings[i];
      if (i < ast.expressions.length) {
        const res = evaluateScalarAst(ast.expressions[i], state);
        if (res.value !== undefined && res.value !== null) {
          text += String(res.value);
        }
      }
    }

    let signalName = null;
    let templatePattern = text.trim();
    if (ast.expressions.length === 1) {
      const only = evaluateScalarAst(ast.expressions[0], state);
      signalName = only.signalName;
      const placeholder = buildPipePlaceholder(only.pipes);
      templatePattern = `${ast.strings[0]}${placeholder}${ast.strings[1] ?? ''}`.trim();
    }

    return { text: text.trim(), rawValue: text.trim(), signalName, templatePattern };
  }

  const evaluated = evaluateScalarAst(ast, state);
  const rawValue = evaluated.value;
  const text = rawValue !== undefined && rawValue !== null ? String(rawValue) : '';
  return {
    text,
    rawValue,
    signalName: evaluated.signalName,
    templatePattern: buildPipePlaceholder(evaluated.pipes),
  };
}

export function isTruthyCondition(val) {
  return val !== 'false' && val !== '0' && val !== '' && Boolean(val);
}

export function isBranchActive(branch, state) {
  if (!branch.expression) {
    return true;
  }
  const evaluated = evaluateScalarAst(branch.expression.ast, state);
  if (evaluated.value === undefined) {
    const ident = extractExpressionIdentifier(branch.expression.ast);
    if (!ident || !(ident in state)) {
      return true;
    }
    return isTruthyCondition(state[ident]);
  }
  return isTruthyCondition(evaluated.value);
}

function normalizeComparisonOp(op) {
  if (op === '===') return '==';
  if (op === '!==') return '!=';
  if (op === '==' || op === '!=' || op === '>' || op === '>=' || op === '<' || op === '<=') {
    return op;
  }
  return null;
}

export function invertComparisonOp(op) {
  switch (op) {
    case '==':
      return '!=';
    case '!=':
      return '==';
    case '>':
      return '<=';
    case '<=':
      return '>';
    case '<':
      return '>=';
    case '>=':
      return '<';
    default:
      return '!=';
  }
}

export function extractReactiveCondition(ast, numericSignals, signalAliases = {}) {
  if (!ast || !numericSignals) return null;

  if (ast instanceof ParenthesizedExpression) {
    return extractReactiveCondition(ast.expression, numericSignals, signalAliases);
  }

  if (ast instanceof PrefixNot) {
    const inner = extractReactiveCondition(ast.expression, numericSignals, signalAliases);
    if (!inner) return null;
    return {
      signalName: inner.signalName,
      op: invertComparisonOp(inner.op),
      rhs: inner.rhs,
    };
  }

  if (typeof ast.operation === 'string' && ast.left !== undefined && ast.right !== undefined) {
    const op = normalizeComparisonOp(ast.operation);
    if (!op) return null;
    const leftChain = collectReceiverChain(ast.left);
    if (!leftChain || leftChain.length !== 1 || !(leftChain[0] in numericSignals)) {
      return null;
    }
    const rightVal = evaluateScalarAst(ast.right, {}).value;
    const signalName = signalAliases[leftChain[0]] || leftChain[0];
    if (typeof rightVal === 'number' && Number.isFinite(rightVal)) {
      return { signalName, op, rhs: rightVal };
    }
    if (typeof rightVal === 'boolean') {
      return { signalName, op, rhs: rightVal ? 1 : 0 };
    }
    return null;
  }

  const chain = collectReceiverChain(ast);
  if (chain && chain.length === 1 && chain[0] in numericSignals) {
    return { signalName: signalAliases[chain[0]] || chain[0], op: '!=', rhs: 0 };
  }
  return null;
}

export function resolveCollectionValue(exprAst, state) {
  const evaluated = evaluateScalarAst(exprAst, state);
  const raw = evaluated.value;
  if (Array.isArray(raw)) {
    return raw;
  }
  if (typeof raw === 'string') {
    const trimmed = raw.trim();
    if (!trimmed) return [];
    if (trimmed.startsWith('[')) {
      try {
        const parsed = JSON.parse(trimmed);
        return Array.isArray(parsed) ? parsed : [];
      } catch {
        return [];
      }
    }
    return trimmed
      .split(',')
      .map((s) => s.trim())
      .filter(Boolean);
  }
  return [];
}
