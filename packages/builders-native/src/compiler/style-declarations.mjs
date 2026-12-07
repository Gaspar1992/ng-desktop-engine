const SUPPORTED_TRANSITION_PROPS = new Set([
  'all',
  'background',
  'color',
  'opacity',
  'padding',
  'border-radius',
]);

export function toPixelInt(raw) {
  const parsed = Number.parseInt(String(raw).trim().replace(/px$/, ''), 10);
  return Number.isFinite(parsed) && parsed >= 0 ? parsed : null;
}

function mapAlignKeyword(raw) {
  switch (String(raw).trim().toLowerCase()) {
    case 'center':
      return 'center';
    case 'flex-start':
    case 'start':
      return 'start';
    case 'flex-end':
    case 'end':
      return 'end';
    case 'stretch':
    case 'fill':
      return 'fill';
    case 'baseline':
      return 'baseline';
    default:
      return null;
  }
}

function parseOpacityPercent(raw) {
  const trimmed = String(raw).trim();
  if (!trimmed) return null;
  if (trimmed.endsWith('%')) {
    const pct = Number.parseFloat(trimmed.slice(0, -1));
    return Number.isFinite(pct) ? Math.max(0, Math.min(100, Math.round(pct))) : null;
  }
  const num = Number.parseFloat(trimmed);
  if (!Number.isFinite(num) || num < 0) return null;
  const pct = num <= 1 ? Math.round(num * 100) : Math.round(num);
  return Math.max(0, Math.min(100, pct));
}

function parseDurationMs(raw) {
  const match = String(raw)
    .trim()
    .toLowerCase()
    .match(/^(\d+(?:\.\d+)?)(ms|s)$/);
  if (!match) return null;
  const num = Number.parseFloat(match[1]);
  if (!Number.isFinite(num) || num < 0) return null;
  return match[2] === 's' ? Math.round(num * 1000) : Math.round(num);
}

function mapTransitionProp(token) {
  const lower = String(token).trim().toLowerCase();
  const normalized = lower === 'background-color' ? 'background' : lower;
  return SUPPORTED_TRANSITION_PROPS.has(normalized) ? normalized : null;
}

function applyTransitionDeclaration(rule, prop, val) {
  const firstSegment = String(val).split(',')[0]?.trim() ?? '';
  if (!firstSegment || firstSegment.toLowerCase() === 'none') {
    return;
  }
  if (prop === 'transition-duration') {
    const ms = parseDurationMs(firstSegment);
    if (ms !== null) rule.transitionMs = ms;
    return;
  }
  if (prop === 'transition-property') {
    const mapped = mapTransitionProp(firstSegment);
    if (mapped) rule.transitionProp = mapped;
    return;
  }
  for (const token of firstSegment.split(/\s+/)) {
    const ms = parseDurationMs(token);
    if (ms !== null) {
      rule.transitionMs = ms;
      continue;
    }
    const mappedProp = mapTransitionProp(token);
    if (mappedProp) {
      rule.transitionProp = mappedProp;
    }
  }
  if (rule.transitionMs !== null && rule.transitionProp === null) {
    rule.transitionProp = 'all';
  }
}

function applyGridTemplateColumns(rule, value) {
  const match = String(value)
    .trim()
    .match(/repeat\(\s*(auto-fit|auto-fill|\d+)\s*,\s*(?:minmax\(\s*(\d+)px\s*,[^)]+\)|[^)]+)\)/i);
  if (!match) return;
  const track = match[1].toLowerCase();
  if (track === 'auto-fit' || track === 'auto-fill') {
    rule.minChildren = 1;
    rule.maxChildren = 12;
  } else {
    const cols = Number.parseInt(track, 10);
    if (!Number.isFinite(cols) || cols < 1) return;
    rule.minChildren = cols;
    rule.maxChildren = cols;
  }
  rule.homogeneous = true;
  rule.hexpand = true;
  if (match[2]) {
    rule.minWidth ??= Number.parseInt(match[2], 10);
  }
}

function applyLayoutDeclaration(rule, prop, value) {
  const lower = String(value).trim().toLowerCase();
  switch (prop) {
    case 'display':
      if (lower === 'flex' || lower === 'inline-flex') {
        rule.orientation ??= 'horizontal';
      }
      break;
    case 'flex-direction':
      if (lower.startsWith('row')) rule.orientation = 'horizontal';
      else if (lower.startsWith('column')) rule.orientation = 'vertical';
      break;
    case 'flex-wrap':
      if (lower.startsWith('wrap')) {
        rule.minChildren ??= 1;
        rule.maxChildren ??= 12;
        rule.homogeneous = true;
        rule.hexpand = true;
      }
      break;
    case 'flex':
    case 'flex-grow': {
      const grow = Number.parseFloat(lower);
      if (Number.isFinite(grow) && grow >= 1) rule.hexpand = true;
      if (prop === 'flex') {
        const basisMatch = lower.match(/(\d+)px/);
        if (basisMatch) rule.minWidth ??= Number.parseInt(basisMatch[1], 10);
      }
      break;
    }
    case 'width':
      if (lower === '100%') rule.hexpand = true;
      else {
        const px = toPixelInt(value);
        if (px !== null) rule.minWidth ??= px;
      }
      break;
    case 'height':
      if (lower === '100%') rule.vexpand = true;
      else {
        const px = toPixelInt(value);
        if (px !== null) rule.minHeight ??= px;
      }
      break;
    case 'grid-template-columns':
      applyGridTemplateColumns(rule, value);
      break;
    case 'justify-self': {
      const aligned = mapAlignKeyword(value);
      if (aligned) rule.halign = aligned;
      break;
    }
    case 'align-self': {
      const aligned = mapAlignKeyword(value);
      if (aligned) rule.valign = aligned;
      break;
    }
    case 'justify-content': {
      const aligned = mapAlignKeyword(value);
      if (!rule.hexpand && aligned) rule.halign ??= aligned;
      break;
    }
    case 'align-items': {
      const aligned = mapAlignKeyword(value);
      if (!rule.vexpand && aligned) rule.valign ??= aligned;
      break;
    }
    default:
      break;
  }
}

export function applyDeclaration(rule, rawProp, value) {
  const prop = String(rawProp).toLowerCase();
  switch (prop) {
    case 'background':
    case 'background-color':
      rule.background = value;
      break;
    case 'color':
      rule.color = value;
      break;
    case 'padding': {
      const px = toPixelInt(value);
      if (px !== null) rule.padding = String(px);
      break;
    }
    case 'gap':
    case 'spacing': {
      const px = toPixelInt(value);
      if (px !== null) rule.spacing = String(px);
      break;
    }
    case 'row-gap':
    case 'column-gap': {
      if (rule.spacing === '0') {
        const px = toPixelInt(value);
        if (px !== null) rule.spacing = String(px);
      }
      break;
    }
    case 'border-radius':
      rule.borderRadius = toPixelInt(value);
      break;
    case 'font-size':
      rule.fontSize = toPixelInt(value);
      break;
    case 'font-weight': {
      const keyword = { normal: 400, bold: 700 }[value];
      rule.fontWeight = keyword ?? toPixelInt(value);
      break;
    }
    case 'min-width':
      rule.minWidth = toPixelInt(value);
      break;
    case 'min-height':
      rule.minHeight = toPixelInt(value);
      break;
    case 'opacity': {
      const op = parseOpacityPercent(value);
      if (op !== null) rule.opacity = op;
      break;
    }
    case 'transition':
    case 'transition-duration':
    case 'transition-property':
      applyTransitionDeclaration(rule, prop, value);
      break;
    default:
      applyLayoutDeclaration(rule, prop, value);
      break;
  }
}
