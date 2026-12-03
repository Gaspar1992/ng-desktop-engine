import {
  makeEnvironmentProviders,
  type EnvironmentProviders,
  type Provider,
  type Type,
} from '@angular/core';
import { type ComponentFixture, TestBed } from '@angular/core/testing';
import {
  ensureNgNativeBridge,
  provideNativePlatform,
  type NgNativeBridge,
} from '@ng-desktop/platform';

/**
 * Node in the in-memory native widget tree reconstructed from drained `NgNativeBridge` batches.
 */
export interface NativeTestNode {
  readonly id: string;
  readonly tag: string;
  text: string;
  readonly attributes: Record<string, string>;
  readonly classes: Set<string>;
  parentId: string | null;
  readonly children: NativeTestNode[];
}

export type NativeTestTarget = string | NativeTestNode;

export interface NativeTestingOptions {
  readonly providers?: readonly (Provider | EnvironmentProviders)[];
}

export interface NativeTestHarnessOptions extends NativeTestingOptions {
  readonly imports?: readonly Type<unknown>[];
  readonly autoDetectChanges?: boolean;
}

/**
 * In-memory scene graph parser and query engine for `@ng-desktop/*` unit and integration tests.
 */
export class NativeSceneTree {
  private readonly nodes = new Map<string, NativeTestNode>();
  private readonly roots: NativeTestNode[] = [];

  reset(): void {
    this.nodes.clear();
    this.roots.length = 0;
  }

  get size(): number {
    return this.nodes.size;
  }

  applyBatch(batch: string): void {
    const lines = batch.split('\n');
    for (const rawLine of lines) {
      const line = rawLine.trim();
      if (!line) continue;
      this.applyLine(line);
    }
  }

  private applyLine(line: string): void {
    const firstSpace = line.indexOf(' ');
    if (firstSpace === -1) return;
    const op = line.slice(0, firstSpace);
    const rest = line.slice(firstSpace + 1);

    switch (op) {
      case 'create': {
        const [id, tag] = splitPair(rest);
        if (id && tag) {
          this.ensureNode(id, tag);
        }
        break;
      }
      case 'comment':
      case 'create_comment': {
        const [id] = splitPair(rest);
        if (id) {
          this.ensureNode(id, '#comment');
        }
        break;
      }
      case 'text': {
        const [id, text] = splitPair(rest);
        const node = this.nodes.get(id);
        if (node) node.text = text;
        break;
      }
      case 'attr': {
        const [id, keyAndVal] = splitPair(rest);
        const [key, val] = splitPair(keyAndVal);
        const node = this.nodes.get(id);
        if (node && key) {
          node.attributes[key] = val;
        }
        break;
      }
      case 'remove_attr': {
        const [id, key] = splitPair(rest);
        const node = this.nodes.get(id);
        if (node && key) {
          delete node.attributes[key];
        }
        break;
      }
      case 'add_class': {
        const [id, className] = splitPair(rest);
        const node = this.nodes.get(id);
        if (node && className) node.classes.add(className);
        break;
      }
      case 'remove_class': {
        const [id, className] = splitPair(rest);
        const node = this.nodes.get(id);
        if (node && className) node.classes.delete(className);
        break;
      }
      case 'append': {
        const [parentId, childId] = splitPair(rest);
        this.appendChild(parentId, childId);
        break;
      }
      case 'insert_before': {
        const [parentId, tail] = splitPair(rest);
        const [childId, refId] = splitPair(tail);
        this.insertBefore(parentId, childId, refId || null);
        break;
      }
      case 'remove': {
        const [parentId, childId] = splitPair(rest);
        this.removeChild(parentId, childId);
        break;
      }
      case 'destroy': {
        this.destroyNode(rest.trim());
        break;
      }
      default:
        break;
    }
  }

  private ensureNode(id: string, tag: string): NativeTestNode {
    const existing = this.nodes.get(id);
    if (existing) return existing;
    const node: NativeTestNode = {
      id,
      tag,
      text: '',
      attributes: {},
      classes: new Set(),
      parentId: null,
      children: [],
    };
    this.nodes.set(id, node);
    this.roots.push(node);
    return node;
  }

  private detachFromParent(node: NativeTestNode): void {
    if (node.parentId) {
      const prevParent = this.nodes.get(node.parentId);
      if (prevParent) {
        const idx = prevParent.children.indexOf(node);
        if (idx !== -1) prevParent.children.splice(idx, 1);
      }
      node.parentId = null;
    } else {
      const idx = this.roots.indexOf(node);
      if (idx !== -1) this.roots.splice(idx, 1);
    }
  }

  private appendChild(parentId: string, childId: string): void {
    const parent = this.nodes.get(parentId);
    const child = this.nodes.get(childId);
    if (!parent || !child) return;
    this.detachFromParent(child);
    child.parentId = parentId;
    parent.children.push(child);
  }

  private insertBefore(parentId: string, childId: string, refId: string | null): void {
    const parent = this.nodes.get(parentId);
    const child = this.nodes.get(childId);
    if (!parent || !child) return;
    this.detachFromParent(child);
    child.parentId = parentId;
    if (refId) {
      const refIdx = parent.children.findIndex((c) => c.id === refId);
      if (refIdx !== -1) {
        parent.children.splice(refIdx, 0, child);
        return;
      }
    }
    parent.children.push(child);
  }

  private removeChild(parentId: string, childId: string): void {
    const parent = this.nodes.get(parentId);
    const child = this.nodes.get(childId);
    if (!parent || !child || child.parentId !== parentId) return;
    const idx = parent.children.indexOf(child);
    if (idx !== -1) parent.children.splice(idx, 1);
    child.parentId = null;
    this.roots.push(child);
  }

  private destroyNode(id: string): void {
    const node = this.nodes.get(id);
    if (!node) return;
    this.detachFromParent(node);
    this.nodes.delete(id);
  }

  queryAllByTag(tag: string): NativeTestNode[] {
    const out: NativeTestNode[] = [];
    for (const node of this.nodes.values()) {
      if (node.tag === tag) out.push(node);
    }
    return out;
  }

  queryByTag(tag: string): NativeTestNode | null {
    return this.queryAllByTag(tag)[0] ?? null;
  }

  getByTag(tag: string): NativeTestNode {
    const found = this.queryByTag(tag);
    if (!found) {
      throw new Error(`Expected native widget with tag <${tag}>.\n${this.debugTree()}`);
    }
    return found;
  }

  queryById(domId: string): NativeTestNode | null {
    for (const node of this.nodes.values()) {
      if (node.attributes['id'] === domId || node.id === domId) {
        return node;
      }
    }
    return null;
  }

  getById(domId: string): NativeTestNode {
    const found = this.queryById(domId);
    if (!found) {
      throw new Error(`Expected native widget with id "${domId}".\n${this.debugTree()}`);
    }
    return found;
  }

  queryAllByText(matcher: string | RegExp): NativeTestNode[] {
    const out: NativeTestNode[] = [];
    for (const node of this.nodes.values()) {
      const candidate = node.text || node.attributes['label'] || node.attributes['title'] || '';
      if (typeof matcher === 'string' ? candidate.includes(matcher) : matcher.test(candidate)) {
        out.push(node);
      }
    }
    return out;
  }

  queryByText(matcher: string | RegExp): NativeTestNode | null {
    return this.queryAllByText(matcher)[0] ?? null;
  }

  getByText(matcher: string | RegExp): NativeTestNode {
    const found = this.queryByText(matcher);
    if (!found) {
      throw new Error(
        `Expected native widget matching text ${String(matcher)}.\n${this.debugTree()}`,
      );
    }
    return found;
  }

  queryByAttr(key: string, value?: string): NativeTestNode | null {
    for (const node of this.nodes.values()) {
      if (key in node.attributes && (value === undefined || node.attributes[key] === value)) {
        return node;
      }
    }
    return null;
  }

  debugTree(): string {
    const lines: string[] = [];
    const visit = (node: NativeTestNode, depth: number): void => {
      const indent = '  '.repeat(depth);
      const attrs = Object.entries(node.attributes)
        .map(([k, v]) => `${k}=${JSON.stringify(v)}`)
        .join(' ');
      const textSuffix = node.text ? ` ${JSON.stringify(node.text)}` : '';
      const attrSuffix = attrs ? ` ${attrs}` : '';
      lines.push(`${indent}<${node.tag}#${node.id}${attrSuffix}>${textSuffix}`);
      for (const child of node.children) {
        visit(child, depth + 1);
      }
    };
    for (const root of this.roots) {
      visit(root, 0);
    }
    return lines.join('\n');
  }
}

function splitPair(input: string): [string, string] {
  const idx = input.indexOf(' ');
  if (idx === -1) return [input, ''];
  return [input.slice(0, idx), input.slice(idx + 1)];
}

/**
 * Provides the DOM-free `@ng-desktop/platform` runtime inside Angular `TestBed`.
 */
export function provideNativeTesting(options: NativeTestingOptions = {}): EnvironmentProviders {
  return makeEnvironmentProviders([provideNativePlatform(), ...(options.providers ?? [])]);
}

/**
 * High-level Angular desktop test harness eliminating raw bridge command-queue parsing.
 */
export class NativeTestHarness<T> {
  readonly scene = new NativeSceneTree();
  private readonly log: string[] = [];

  constructor(
    readonly fixture: ComponentFixture<T>,
    readonly bridge: NgNativeBridge,
  ) {}

  get componentInstance(): T {
    return this.fixture.componentInstance;
  }

  get commandLog(): readonly string[] {
    return this.log;
  }

  detectChanges(): void {
    this.fixture.detectChanges();
    this.sync();
  }

  sync(): void {
    const batch = this.bridge.__drainQueue();
    if (!batch) return;
    this.log.push(...batch.split('\n').filter(Boolean));
    this.scene.applyBatch(batch);
  }

  queryAllByTag(tag: string): NativeTestNode[] {
    return this.scene.queryAllByTag(tag);
  }

  queryByTag(tag: string): NativeTestNode | null {
    return this.scene.queryByTag(tag);
  }

  getByTag(tag: string): NativeTestNode {
    return this.scene.getByTag(tag);
  }

  queryById(domId: string): NativeTestNode | null {
    return this.scene.queryById(domId);
  }

  getById(domId: string): NativeTestNode {
    return this.scene.getById(domId);
  }

  queryAllByText(matcher: string | RegExp): NativeTestNode[] {
    return this.scene.queryAllByText(matcher);
  }

  queryByText(matcher: string | RegExp): NativeTestNode | null {
    return this.scene.queryByText(matcher);
  }

  getByText(matcher: string | RegExp): NativeTestNode {
    return this.scene.getByText(matcher);
  }

  queryByAttr(key: string, value?: string): NativeTestNode | null {
    return this.scene.queryByAttr(key, value);
  }

  debugTree(): string {
    return this.scene.debugTree();
  }

  click(target: NativeTestTarget): void {
    this.dispatchNativeEvent(target, 'clicked', {});
  }

  type(target: NativeTestTarget, value: string): void {
    this.dispatchNativeEvent(target, 'input', { value });
  }

  toggle(target: NativeTestTarget, active: boolean): void {
    this.dispatchNativeEvent(target, 'toggled', { active, checked: active, value: active });
  }

  select(target: NativeTestTarget, value: string | number): void {
    this.dispatchNativeEvent(target, 'change', { value });
  }

  dispatchNativeEvent(target: NativeTestTarget, eventName: string, payload: unknown = {}): void {
    const id = typeof target === 'string' ? target : target.id;
    this.bridge.__dispatchEvent(id, eventName, payload);
    this.detectChanges();
  }

  dispatchHostEvent(eventName: string, payload: unknown = {}): void {
    this.bridge.__dispatchEvent('__host__', eventName, payload);
    this.detectChanges();
  }

  destroy(): void {
    this.fixture.destroy();
    this.sync();
  }
}

/**
 * Configures Angular `TestBed` with `provideNativeTesting()`, mounts `component`,
 * and returns a synced [`NativeTestHarness`].
 */
export function createNativeTestHarness<T>(
  component: Type<T>,
  options: NativeTestHarnessOptions = {},
): NativeTestHarness<T> {
  TestBed.resetTestingModule();
  TestBed.configureTestingModule({
    imports: [component, ...(options.imports ?? [])],
    providers: [provideNativeTesting({ providers: options.providers })],
  });
  const bridge = ensureNgNativeBridge();
  bridge.__drainQueue();

  const fixture = TestBed.createComponent(component);
  const harness = new NativeTestHarness(fixture, bridge);
  if (options.autoDetectChanges !== false) {
    harness.detectChanges();
  }
  return harness;
}
