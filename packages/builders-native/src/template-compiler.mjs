import { parseTemplate } from '@angular/compiler';
import {
  evaluateBoundValue,
  evaluateScalarAst,
  extractExpressionIdentifier,
  extractReactiveCondition,
  invertComparisonOp,
  isBranchActive,
  isTruthyCondition,
  resolveCollectionValue,
} from './template-pipes.mjs';

export { applyPipeTransform } from './template-pipes.mjs';

function makeCommentNode(idState, prefix, text) {
  return {
    id: `${prefix}_${idState.next++}`,
    tag: '#comment',
    isComment: true,
    text,
    title: null,
    classes: [],
    attributes: {},
    reactiveBinding: null,
    reactiveAttrs: [],
    visibilityBinding: null,
    events: {},
    children: [],
  };
}

const HTML_TO_NATIVE_TAG = {
  div: 'ng-box',
  section: 'ng-box',
  main: 'ng-box',
  article: 'ng-box',
  aside: 'ng-box',
  nav: 'ng-box',
  header: 'ng-box',
  footer: 'ng-box',
  form: 'ng-box',
  ul: 'ng-box',
  ol: 'ng-box',
  li: 'ng-box',
  figure: 'ng-box',
  figcaption: 'ng-box',
  p: 'ng-label',
  span: 'ng-label',
  label: 'ng-label',
  h1: 'ng-label',
  h2: 'ng-label',
  h3: 'ng-label',
  h4: 'ng-label',
  h5: 'ng-label',
  h6: 'ng-label',
  strong: 'ng-label',
  em: 'ng-label',
  small: 'ng-label',
  code: 'ng-label',
  pre: 'ng-label',
  a: 'ng-label',
  button: 'ng-button',
  img: 'ng-image',
  hr: 'ng-separator',
  input: 'ng-entry',
  textarea: 'ng-text-view',
  select: 'ng-select',
  progress: 'ng-progress-bar',
  details: 'ng-expander',
  dialog: 'ng-dialog',
};

const HTML_TAG_RULES = [
  (lower, attrs) => {
    if (lower !== 'input') return null;
    const inputType = String(attrs?.type || '')
      .trim()
      .toLowerCase();
    switch (inputType) {
      case 'search':
        return 'ng-search-entry';
      case 'password':
        return 'ng-password-entry';
      case 'checkbox':
        return 'ng-check-button';
      case 'range':
        return 'ng-slider';
      case 'number':
        return 'ng-spin-button';
      case 'switch':
        return 'ng-switch';
      default:
        return 'ng-entry';
    }
  },
  (lower, attrs) => {
    const mapped = HTML_TO_NATIVE_TAG[lower];
    if (mapped !== 'ng-box' || typeof attrs?.style !== 'string') return null;
    if (/display\s*:\s*(inline-)?grid/i.test(attrs.style)) return 'ng-grid';
    if (/overflow(-[xy])?\s*:\s*(auto|scroll)/i.test(attrs.style)) return 'ng-scroll';
    return null;
  },
  (lower) => HTML_TO_NATIVE_TAG[lower] || null,
];

function resolveNativeHtmlTag(tagName, attrs) {
  const lower = String(tagName || '')
    .trim()
    .toLowerCase();
  for (const rule of HTML_TAG_RULES) {
    const resolved = rule(lower, attrs);
    if (resolved !== null) {
      return resolved;
    }
  }
  return tagName;
}

function isControlOrElementChild(child) {
  return (
    typeof child.name === 'string' ||
    Array.isArray(child.branches) ||
    child.triggers !== undefined ||
    Array.isArray(child.definedTriggers) ||
    (child.item !== undefined && child.trackBy !== undefined) ||
    Array.isArray(child.groups) ||
    (child.value !== undefined && typeof child.name === 'string' && child.attributes === undefined)
  );
}

/**
 * Parses an Angular 22 HTML template using `@angular/compiler`'s official `parseTemplate` AST,
 * resolving static attributes, `[property]` / `{{ interpolation | pipe }}` bindings,
 * `(event)` outputs, `@if`, `@for`/`@empty`, `@switch`/`@case`/`@default`, `@let`, and `@defer` blocks
 * into the Native Scene Graph IR.
 */
export function parseTemplateHtml(
  html,
  state,
  numericSignals,
  templateUrl = 'app.html',
  componentRegistry = {},
  projectedChildren = null,
  // Shared across nested component expansions so auto-generated ids stay globally unique
  // within one compilation (each expansion used to restart at 1 and collide).
  idState = { next: 1 },
  signalAliases = {},
) {
  const parsed = parseTemplate(html, templateUrl, {
    preserveWhitespaces: false,
    collectCommentNodes: true,
  });

  function transformNodes(astNodes, currentState) {
    const scopeState = { ...currentState };
    const out = [];

    for (const tmplNode of astNodes || []) {
      if (
        tmplNode.value !== undefined &&
        typeof tmplNode.name === 'string' &&
        tmplNode.attributes === undefined
      ) {
        const evaluated = evaluateBoundValue(tmplNode.value, scopeState);
        scopeState[tmplNode.name] =
          evaluated.rawValue !== undefined ? evaluated.rawValue : evaluated.text;
        continue;
      }

      if (tmplNode.name === 'ng-content') {
        if (projectedChildren && projectedChildren.length > 0) {
          out.push(...projectedChildren);
        }
        continue;
      }

      if (tmplNode.name === 'ng-container') {
        if (Array.isArray(tmplNode.children) && tmplNode.children.length > 0) {
          out.push(...transformNodes(tmplNode.children, scopeState));
        }
        continue;
      }

      if (tmplNode.name === 'router-outlet') {
        out.push(makeCommentNode(idState, 'outlet', 'router-outlet'));
        if (Array.isArray(tmplNode.children) && tmplNode.children.length > 0) {
          out.push(...transformNodes(tmplNode.children, scopeState));
        }
        continue;
      }

      if (Array.isArray(tmplNode.branches)) {
        const firstExpr = tmplNode.branches[0]?.expression?.source?.trim() || 'cond';
        out.push(makeCommentNode(idState, 'anchor', `@if(${firstExpr})`));

        const firstCond = extractReactiveCondition(
          tmplNode.branches[0]?.expression?.ast,
          numericSignals,
          signalAliases,
        );
        if (firstCond) {
          for (const branch of tmplNode.branches) {
            const branchCond = branch.expression
              ? extractReactiveCondition(branch.expression.ast, numericSignals, signalAliases)
              : {
                  signalName: firstCond.signalName,
                  op: invertComparisonOp(firstCond.op),
                  rhs: firstCond.rhs,
                };
            const active = isBranchActive(branch, scopeState);
            const branchNodes = transformNodes(branch.children, scopeState);
            for (const node of branchNodes) {
              if (!node.isComment && branchCond) {
                node.attributes.visible = String(active);
                node.visibilityBinding = branchCond;
              }
              out.push(node);
            }
          }
        } else {
          for (const branch of tmplNode.branches) {
            if (isBranchActive(branch, scopeState)) {
              out.push(...transformNodes(branch.children, scopeState));
              break;
            }
          }
        }
        continue;
      }

      if (tmplNode.item !== undefined && tmplNode.trackBy !== undefined) {
        const exprSource = tmplNode.expression?.source?.trim() || 'items';
        const trackSource = tmplNode.trackBy?.source?.trim() || '$index';
        out.push(makeCommentNode(idState, 'for', `@for(${exprSource}; track:${trackSource})`));

        const items = resolveCollectionValue(tmplNode.expression?.ast, scopeState);
        if (items.length > 0) {
          items.forEach((itemVal, idx) => {
            const itemScope = {
              ...scopeState,
              [tmplNode.item.name]: itemVal,
              $index: idx,
              $count: items.length,
              $first: idx === 0,
              $last: idx === items.length - 1,
              $even: idx % 2 === 0,
              $odd: idx % 2 === 1,
            };
            out.push(...transformNodes(tmplNode.children, itemScope));
          });
        } else if (tmplNode.empty?.children) {
          out.push(...transformNodes(tmplNode.empty.children, scopeState));
        }
        continue;
      }

      if (Array.isArray(tmplNode.groups)) {
        const exprSource = tmplNode.expression?.source?.trim() || 'value';
        out.push(makeCommentNode(idState, 'switch', `@switch(${exprSource})`));

        const switchEval = evaluateScalarAst(tmplNode.expression?.ast, scopeState);
        const rawSwitchSig = switchEval.signalName;
        const switchSig =
          rawSwitchSig && rawSwitchSig in numericSignals
            ? signalAliases[rawSwitchSig] || rawSwitchSig
            : null;

        const numericCases = [];
        if (switchSig) {
          for (const group of tmplNode.groups) {
            const firstCase = (group.cases || []).find((c) => c.expression);
            if (firstCase) {
              const caseVal = evaluateScalarAst(firstCase.expression.ast, scopeState).value;
              if (typeof caseVal === 'number' && Number.isFinite(caseVal)) {
                numericCases.push(caseVal);
              }
            }
          }
        }

        if (switchSig && numericCases.length > 0) {
          for (const group of tmplNode.groups) {
            const cases = group.cases || [];
            const firstCase = cases.find((c) => c.expression);
            if (firstCase) {
              const caseVal = evaluateScalarAst(firstCase.expression.ast, scopeState).value;
              if (typeof caseVal !== 'number' || !Number.isFinite(caseVal)) continue;
              const isMatch = Number(caseVal) === Number(switchEval.value);
              const groupNodes = transformNodes(group.children, scopeState);
              for (const node of groupNodes) {
                if (!node.isComment) {
                  node.attributes.visible = String(isMatch);
                  node.visibilityBinding = {
                    signalName: switchSig,
                    op: '==',
                    rhs: Number(caseVal),
                  };
                }
                out.push(node);
              }
            } else if (cases.some((c) => !c.expression) && numericCases.length === 1) {
              const isMatch = Number(switchEval.value) !== numericCases[0];
              const groupNodes = transformNodes(group.children, scopeState);
              for (const node of groupNodes) {
                if (!node.isComment) {
                  node.attributes.visible = String(isMatch);
                  node.visibilityBinding = {
                    signalName: switchSig,
                    op: '!=',
                    rhs: numericCases[0],
                  };
                }
                out.push(node);
              }
            }
          }
          continue;
        }

        const switchVal = switchEval.value;
        let matchedGroup = null;
        let defaultGroup = null;

        for (const group of tmplNode.groups) {
          const cases = group.cases || [];
          const hasDefault = cases.some((c) => !c.expression);
          if (hasDefault && !defaultGroup) {
            defaultGroup = group;
          }
          const matches = cases.some((c) => {
            if (!c.expression) return false;
            const caseVal = evaluateScalarAst(c.expression.ast, scopeState).value;
            return String(caseVal) === String(switchVal);
          });
          if (matches) {
            matchedGroup = group;
            break;
          }
        }

        const chosen = matchedGroup || defaultGroup;
        if (chosen?.children) {
          out.push(...transformNodes(chosen.children, scopeState));
        }
        continue;
      }

      if (tmplNode.triggers !== undefined || Array.isArray(tmplNode.definedTriggers)) {
        const triggers =
          Array.isArray(tmplNode.definedTriggers) && tmplNode.definedTriggers.length > 0
            ? tmplNode.definedTriggers.join(',')
            : 'idle';
        const prefetch =
          Array.isArray(tmplNode.definedPrefetchTriggers) &&
          tmplNode.definedPrefetchTriggers.length > 0
            ? `; prefetch:${tmplNode.definedPrefetchTriggers.join(',')}`
            : '';
        out.push(makeCommentNode(idState, 'defer', `@defer(${triggers}${prefetch})`));
        if (tmplNode.placeholder?.children) {
          out.push(...transformNodes(tmplNode.placeholder.children, scopeState));
        }
        if (tmplNode.loading?.children) {
          out.push(...transformNodes(tmplNode.loading.children, scopeState));
        }
        if (tmplNode.error?.children) {
          out.push(...transformNodes(tmplNode.error.children, scopeState));
        }
        if (Array.isArray(tmplNode.children)) {
          out.push(...transformNodes(tmplNode.children, scopeState));
        }
        continue;
      }

      if (typeof tmplNode.name !== 'string') {
        continue;
      }

      if (tmplNode.name in componentRegistry) {
        const compDef = componentRegistry[tmplNode.name];
        const compState = { ...scopeState };
        const childSignalAliases = { ...signalAliases };
        const childNumericSignals = { ...numericSignals };
        for (const attr of tmplNode.attributes || []) {
          compState[attr.name] = attr.value;
        }
        for (const input of tmplNode.inputs || []) {
          const evaluated = evaluateBoundValue(input.value, scopeState);
          compState[input.name] =
            evaluated.rawValue !== undefined ? evaluated.rawValue : evaluated.text;
          if (evaluated.signalName) {
            const resolvedSig = signalAliases[evaluated.signalName] || evaluated.signalName;
            if (resolvedSig in numericSignals) {
              childSignalAliases[input.name] = resolvedSig;
              childNumericSignals[input.name] = numericSignals[resolvedSig];
            }
          }
        }

        const projected = transformNodes(tmplNode.children, scopeState);
        const compNodes = parseTemplateHtml(
          compDef.templateHtml,
          compState,
          childNumericSignals,
          compDef.templateUrl || `${tmplNode.name}.html`,
          componentRegistry,
          projected,
          idState,
          childSignalAliases,
        );

        const hostId = tmplNode.attributes?.find((a) => a.name === 'id')?.value;
        const hostClasses =
          tmplNode.attributes
            ?.find((a) => a.name === 'class')
            ?.value?.split(/\s+/)
            .filter(Boolean) || [];

        if (compNodes.length > 0) {
          if (hostId) compNodes[0].id = hostId;
          if (hostClasses.length > 0) {
            compNodes[0].classes = Array.from(new Set([...compNodes[0].classes, ...hostClasses]));
          }
          for (const output of tmplNode.outputs || []) {
            const handlerName =
              extractExpressionIdentifier(output.handler?.ast) ||
              output.handler?.source?.replace(/\(\)\s*$/, '').trim();
            if (handlerName) {
              const mappedEvent = output.name === 'select' ? 'click' : output.name;
              compNodes[0].events[mappedEvent] = handlerName;
            }
          }
        }

        out.push(...compNodes);
        continue;
      }

      const attrs = {};
      for (const attr of tmplNode.attributes || []) {
        attrs[attr.name] = attr.value;
      }

      const reactiveAttrs = [];
      let visibilityBinding = null;
      for (const input of tmplNode.inputs || []) {
        const evaluated = evaluateBoundValue(input.value, scopeState);
        attrs[input.name] = evaluated.text;
        if (input.name === 'visible') {
          const cond = extractReactiveCondition(input.value?.ast, numericSignals, signalAliases);
          if (cond) {
            visibilityBinding = cond;
            attrs.visible = String(
              isTruthyCondition(evaluateScalarAst(input.value?.ast, scopeState).value),
            );
          }
        } else if (evaluated.signalName && evaluated.signalName in numericSignals) {
          reactiveAttrs.push({
            attrKey: input.name,
            signalName: signalAliases[evaluated.signalName] || evaluated.signalName,
            template: evaluated.templatePattern,
          });
        }
      }

      const events = {};
      for (const output of tmplNode.outputs || []) {
        const handlerName =
          extractExpressionIdentifier(output.handler?.ast) ||
          output.handler?.source?.replace(/\(\)\s*$/, '').trim();
        if (handlerName) {
          events[output.name] = handlerName;
        }
      }

      const customAttrs = {};
      for (const [k, v] of Object.entries(attrs)) {
        if (k !== 'id' && k !== 'title' && k !== 'class') {
          customAttrs[k] = v;
        }
      }

      let textContent = null;
      let reactiveBinding = null;
      const childElements = [];

      for (const child of tmplNode.children || []) {
        if (isControlOrElementChild(child)) {
          childElements.push(...transformNodes([child], scopeState));
        } else if (typeof child.value === 'string') {
          const trimmed = child.value.trim();
          if (trimmed) {
            textContent = trimmed;
          }
        } else if (child.value && typeof child.value === 'object') {
          const evaluated = evaluateBoundValue(child.value, scopeState);
          if (evaluated.text) {
            textContent = evaluated.text;
          }
          if (evaluated.signalName && evaluated.signalName in numericSignals) {
            reactiveBinding = {
              signalName: signalAliases[evaluated.signalName] || evaluated.signalName,
              template: evaluated.templatePattern,
            };
          }
        }
      }

      out.push({
        id: attrs.id || `node_${idState.next++}`,
        tag: resolveNativeHtmlTag(tmplNode.name, attrs),
        title: attrs.title || null,
        classes: attrs.class ? attrs.class.split(/\s+/).filter(Boolean) : [],
        attributes: customAttrs,
        text: textContent,
        reactiveBinding,
        reactiveAttrs,
        visibilityBinding,
        events,
        children: childElements,
      });
    }

    return out;
  }

  return transformNodes(parsed.nodes, state);
}
