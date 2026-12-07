import { Renderer2, RendererStyleFlags2 } from '@angular/core';
import { NgNativeBridge } from '../bridge/bridge';
import { mapAlignKeyword } from './css-style-parser';
import { NativeElementNode } from './native-element';
import {
  defaultHtmlTagResolver,
  defaultRichTextFormatter,
  formatRichTextNode,
  HTML_CONTAINER_TAGS,
  INLINE_RICH_TEXT_TAGS,
  isImageTag,
  isInternalAngularAttr,
  lazyControllerTokenFor,
  mapNativeEventNames,
  type NativeRendererHooks,
  normalizeNativeEventPayload,
  parseHtmlBooleanFlag,
  resolveNativeTag,
  TEXT_BEARING_TAGS,
  TEXT_INPUT_TAGS,
  type VirtualListenerRegistration,
} from './renderer-events';

export { HTML_TO_NATIVE_TAG, resolveNativeTag } from './renderer-events';

/**
 * Custom Angular `Renderer2` implementation that translates Ivy template instructions
 * (`createElement`, `createComment`, `insertBefore`, `removeChild`, `setAttribute`, `listen`)
 * into `globalThis.__NG_NATIVE__` scene graph commands.
 */

export class NativeRenderer2 extends Renderer2 {
  readonly data: { [key: string]: unknown } = Object.create(null);
  override destroyNode: ((node: unknown) => void) | null;

  private readonly bridge: NgNativeBridge;
  private readonly nodesById: Map<string, NativeElementNode>;
  private readonly nextId: () => string;
  private readonly scopedClassesByScope: Map<string, Set<string>>;
  private readonly hooks?: NativeRendererHooks;
  private readonly materializedTextLabels = new Map<NativeElementNode, string>();
  private readonly imageLoadSeq = new WeakMap<NativeElementNode, number>();
  private readonly enabledEventTokens = new Map<string, Set<string>>();
  private readonly pendingVirtualListeners = new WeakMap<
    NativeElementNode,
    Set<VirtualListenerRegistration>
  >();

  constructor(
    bridge: NgNativeBridge,
    nodesById: Map<string, NativeElementNode>,
    nextId: () => string,
    hooks?: NativeRendererHooks,
    scopedClassesByScope: Map<string, Set<string>> = new Map(),
  ) {
    super();
    this.bridge = bridge;
    this.nodesById = nodesById;
    this.nextId = nextId;
    this.hooks = hooks;
    this.scopedClassesByScope = scopedClassesByScope;
    this.destroyNode = (node: unknown) => {
      if (node instanceof NativeElementNode) {
        this.destroySubtreeNodes(node, true);
      }
    };
  }

  private destroySubtreeNodes(node: NativeElementNode, emitBridgeDestroy: boolean): void {
    for (const child of node.children) {
      this.destroySubtreeNodes(child, emitBridgeDestroy && node.isVirtual);
    }
    this.nodesById.delete(node.id);
    this.imageLoadSeq.delete(node);
    this.enabledEventTokens.delete(node.id);
    const pending = this.pendingVirtualListeners.get(node);
    if (pending) {
      for (const reg of pending) {
        reg.disposed = true;
        for (const unlisten of reg.activeUnsubs) {
          unlisten();
        }
        reg.activeUnsubs.clear();
        reg.attachedRealIds.clear();
      }
      this.pendingVirtualListeners.delete(node);
    }
    const materializedId = this.materializedTextLabels.get(node);
    if (materializedId) {
      this.materializedTextLabels.delete(node);
      if (emitBridgeDestroy) {
        this.bridge.destroyNode(materializedId);
      }
    }
    if (!node.isVirtual && emitBridgeDestroy) {
      this.bridge.destroyNode(node.id);
    }
  }

  override destroy(): void {
    // Renderer lifecycle cleanup
  }

  override createElement(name: string, _namespace?: string | null): NativeElementNode {
    const id = this.nextId();
    const trimmed = name.trim();
    const lower = trimmed.toLowerCase();
    const resolvedTag = resolveNativeTag(trimmed);
    const isNative = resolvedTag !== null;
    const node = new NativeElementNode(id, resolvedTag ?? trimmed, false, !isNative, false, lower);
    this.nodesById.set(id, node);
    if (resolvedTag !== null) {
      this.hooks?.onRealElementCreated?.(resolvedTag, id);
      this.bridge.createElement(id, resolvedTag);
      if (resolvedTag === 'ng-window' || resolvedTag === 'adw-window') {
        this.attachGlobalWindowIcon(id);
      }
    }
    return node;
  }

  override createComment(value: string): NativeElementNode {
    const id = this.nextId();
    const cleanComment = value.trim() || 'anchor';
    const node = new NativeElementNode(id, '#comment', true, false, false);
    node.textContent = cleanComment;
    this.nodesById.set(id, node);
    this.bridge.createComment(id, cleanComment);
    return node;
  }

  override createText(value: string): NativeElementNode {
    const id = this.nextId();
    const node = new NativeElementNode(id, '#text', false, true, true);
    node.textContent = value;
    this.nodesById.set(id, node);
    return node;
  }

  override appendChild(parent: NativeElementNode, newChild: NativeElementNode): void {
    if (!parent) {
      return;
    }
    if (newChild.parent) {
      this.removeChild(newChild.parent, newChild);
    }
    newChild.parent = parent;
    parent.children.push(newChild);
    this.projectInsertion(parent, newChild, null, true);
  }

  override insertBefore(
    parent: NativeElementNode,
    newChild: NativeElementNode,
    refChild: NativeElementNode | null,
    _isMove?: boolean,
  ): void {
    if (!parent) {
      return;
    }
    const prevParent = newChild.parent;
    if (prevParent) {
      const existingIdx = prevParent.children.indexOf(newChild);
      if (existingIdx !== -1) {
        prevParent.children.splice(existingIdx, 1);
      }
      const prevReal = this.findRealAncestor(prevParent);
      const nextReal = this.findRealAncestor(parent);
      if (prevParent !== parent && prevReal && prevReal !== nextReal && !newChild.isText) {
        for (const realId of this.collectRealRootIds(newChild)) {
          this.bridge.removeChild(prevReal.id, realId);
        }
      }
    }
    newChild.parent = parent;

    if (refChild) {
      const refIdx = parent.children.indexOf(refChild);
      if (refIdx !== -1) {
        parent.children.splice(refIdx, 0, newChild);
        this.projectInsertion(parent, newChild, refChild, false);
        return;
      }
    }

    parent.children.push(newChild);
    this.projectInsertion(parent, newChild, null, false);
  }

  override removeChild(
    parent: NativeElementNode | null,
    oldChild: NativeElementNode,
    _isHostElement?: boolean,
  ): void {
    const targetParent = parent ?? oldChild.parent;
    if (!targetParent) {
      return;
    }
    const realParent = this.findRealAncestor(targetParent);
    const materializedId = this.materializedTextLabels.get(oldChild);
    const realIds = oldChild.isText ? [] : this.collectRealRootIds(oldChild);

    const idx = targetParent.children.indexOf(oldChild);
    if (idx !== -1) {
      targetParent.children.splice(idx, 1);
    }
    oldChild.parent = null;

    if (!realParent) {
      return;
    }
    if (oldChild.isText) {
      if (materializedId) {
        this.bridge.removeChild(realParent.id, materializedId);
      } else if (TEXT_BEARING_TAGS.has(realParent.tag)) {
        this.syncTextBearingParent(realParent);
      }
      return;
    }
    for (const realId of realIds) {
      this.bridge.removeChild(realParent.id, realId);
    }
  }

  override selectRootElement(
    selectorOrNode: string | NativeElementNode,
    _preserveContent?: boolean,
  ): NativeElementNode {
    if (selectorOrNode instanceof NativeElementNode) {
      return selectorOrNode;
    }
    const trimmed = selectorOrNode.trim();
    const normalizedId = trimmed.replace(/^[#.]/, '') || 'ng_root';
    const existing = this.nodesById.get(normalizedId);
    if (existing) {
      return existing;
    }
    const isRealWindow =
      trimmed.startsWith('#') || trimmed === 'ng-window' || trimmed === 'adw-window';
    if (isRealWindow) {
      const root = new NativeElementNode(normalizedId, 'ng-window', false, false, false);
      this.nodesById.set(normalizedId, root);
      this.hooks?.onRealElementCreated?.('ng-window', normalizedId);
      this.bridge.createElement(normalizedId, 'ng-window');
      this.attachGlobalWindowIcon(normalizedId);
      return root;
    }
    const virtualRoot = new NativeElementNode(normalizedId, trimmed, false, true, false);
    this.nodesById.set(normalizedId, virtualRoot);
    return virtualRoot;
  }

  override parentNode(node: NativeElementNode): NativeElementNode | null {
    return node.parent;
  }

  override nextSibling(node: NativeElementNode): NativeElementNode | null {
    return node.nextSibling;
  }

  override setAttribute(
    el: NativeElementNode,
    name: string,
    value: string,
    _namespace?: string | null,
  ): void {
    if (name.startsWith('_ngcontent-')) {
      const scopeToken = name.slice('_ngcontent-'.length);
      if (scopeToken && el.encapsulationScope !== scopeToken) {
        el.encapsulationScope = scopeToken;
        if (!el.isVirtual) {
          const scopedSet = this.scopedClassesByScope.get(scopeToken);
          if (scopedSet) {
            for (const existing of el.classes) {
              if (scopedSet.has(existing)) {
                this.bridge.addClass(el.id, `${existing}__${scopeToken}`);
              }
            }
          }
        }
      }
      return;
    }
    if (name.startsWith('_nghost-')) {
      const hostToken = name.slice('_nghost-'.length);
      if (hostToken && el.hostEncapsulationScope !== hostToken) {
        el.hostEncapsulationScope = hostToken;
        if (!el.isVirtual && this.scopedClassesByScope.get(hostToken)?.has('__host')) {
          this.bridge.addClass(el.id, `__host__${hostToken}`);
        }
      }
      return;
    }
    if (isInternalAngularAttr(name)) {
      return;
    }
    if (
      name !== 'class' &&
      name !== 'className' &&
      name !== 'src' &&
      name !== 'ngSrc' &&
      name !== 'scroll-to' &&
      name !== 'scroll-anchor' &&
      el.attributes.get(name) === value
    ) {
      return;
    }
    el.attributes.set(name, value);
    if (el.sourceTag === 'input' && name === 'type') {
      const resolver = this.hooks?.htmlTagResolver ?? defaultHtmlTagResolver;
      const morphed = resolver.resolve({ tag: el.sourceTag, type: value });
      if (morphed) {
        this.morphElementTag(el, morphed);
      }
      return;
    }
    if (name === 'class' || name === 'className') {
      this.syncClassList(el, value);
      return;
    }
    if (el.isVirtual) {
      return;
    }
    if (name === 'disabled') {
      const nextSensitive = parseHtmlBooleanFlag(value) ? 'false' : 'true';
      el.attributes.set('sensitive', nextSensitive);
      this.bridge.setAttribute(el.id, 'sensitive', nextSensitive);
      return;
    }
    if (isImageTag(el.tag) && (name === 'src' || name === 'ngSrc')) {
      this.handleImageSource(el, value);
      return;
    }
    if (
      name === 'label' ||
      (name === 'text' && TEXT_BEARING_TAGS.has(el.tag)) ||
      (name === 'title' &&
        (el.tag === 'ng-window' ||
          el.tag === 'adw-window' ||
          el.tag === 'ng-dialog' ||
          el.tag === 'gtk-dialog' ||
          el.tag === 'adw-dialog' ||
          el.tag === 'ng-header-bar' ||
          el.tag === 'adw-header-bar'))
    ) {
      el.textContent = value;
      this.bridge.setText(el.id, value);
    } else {
      this.bridge.setAttribute(el.id, name, value);
    }
  }

  override removeAttribute(el: NativeElementNode, name: string, _namespace?: string | null): void {
    el.attributes.delete(name);
    if (isInternalAngularAttr(name) || el.isVirtual) {
      return;
    }
    if (name === 'class' || name === 'className') {
      const classesToRemove: string[] = [];
      for (const cls of el.classes) {
        classesToRemove.push(cls);
      }
      for (const cls of classesToRemove) {
        this.removeClass(el, cls);
      }
      return;
    }
    if (name === 'disabled') {
      el.attributes.set('sensitive', 'true');
      this.bridge.setAttribute(el.id, 'sensitive', 'true');
      return;
    }
    this.bridge.setAttribute(el.id, name, '');
  }

  override addClass(el: NativeElementNode, name: string): void {
    el.classes.add(name);
    if (!el.isVirtual) {
      this.bridge.addClass(el.id, name);
      if (
        el.encapsulationScope &&
        this.scopedClassesByScope.get(el.encapsulationScope)?.has(name)
      ) {
        this.bridge.addClass(el.id, `${name}__${el.encapsulationScope}`);
      }
    }
  }

  override removeClass(el: NativeElementNode, name: string): void {
    el.classes.delete(name);
    if (!el.isVirtual) {
      this.bridge.removeClass(el.id, name);
      if (
        el.encapsulationScope &&
        this.scopedClassesByScope.get(el.encapsulationScope)?.has(name)
      ) {
        this.bridge.removeClass(el.id, `${name}__${el.encapsulationScope}`);
      }
    }
  }

  override setStyle(
    el: NativeElementNode,
    style: string,
    value: unknown,
    _flags?: RendererStyleFlags2,
  ): void {
    if (value === null || value === undefined || value === false) {
      this.removeStyle(el, style, _flags);
      return;
    }
    const strVal = String(value);
    el.styles.set(style, strVal);
    if (el.isVirtual) {
      return;
    }
    const key = style.trim().toLowerCase();
    const trimmed = strVal.trim();
    if (HTML_CONTAINER_TAGS.has(el.sourceTag) && el.tag === 'ng-box') {
      const resolver = this.hooks?.htmlTagResolver ?? defaultHtmlTagResolver;
      const promoted =
        key === 'display'
          ? resolver.resolve({ tag: el.sourceTag, display: trimmed })
          : key === 'overflow' || key === 'overflow-y' || key === 'overflow-x'
            ? resolver.resolve({ tag: el.sourceTag, overflow: trimmed })
            : null;
      if (promoted && promoted !== el.tag) {
        this.morphElementTag(el, promoted);
        return;
      }
    }
    if (key === 'flex' || key === 'flex-grow') {
      const grow = Number.parseFloat(trimmed);
      if (Number.isFinite(grow) && grow >= 1) {
        this.bridge.setAttribute(el.id, 'hexpand', 'true');
      }
      return;
    }
    if (key === 'flex-direction') {
      this.bridge.setAttribute(
        el.id,
        'orientation',
        trimmed.toLowerCase().startsWith('row') ? 'horizontal' : 'vertical',
      );
      return;
    }
    if (key === 'gap' || key === 'row-gap' || key === 'column-gap') {
      this.bridge.setAttribute(
        el.id,
        key === 'gap' ? 'spacing' : key.replace('-gap', '-spacing'),
        trimmed,
      );
      return;
    }
    if (key === 'width' && trimmed === '100%') {
      this.bridge.setAttribute(el.id, 'hexpand', 'true');
      return;
    }
    if (key === 'height' && trimmed === '100%') {
      this.bridge.setAttribute(el.id, 'vexpand', 'true');
      return;
    }
    if (key === 'justify-self') {
      const aligned = mapAlignKeyword(trimmed);
      if (aligned) this.bridge.setAttribute(el.id, 'halign', aligned);
      return;
    }
    if (key === 'align-self') {
      const aligned = mapAlignKeyword(trimmed);
      if (aligned) this.bridge.setAttribute(el.id, 'valign', aligned);
      return;
    }
    if (key === 'margin-left') {
      this.bridge.setAttribute(el.id, 'margin-start', trimmed);
      return;
    }
    if (key === 'margin-right') {
      this.bridge.setAttribute(el.id, 'margin-end', trimmed);
      return;
    }
    this.bridge.setAttribute(el.id, style, strVal);
  }

  override removeStyle(el: NativeElementNode, style: string, _flags?: RendererStyleFlags2): void {
    el.styles.delete(style);
    if (!el.isVirtual) {
      const key = style.trim().toLowerCase();
      let nativeAttr = style;
      if (key === 'flex' || key === 'flex-grow' || key === 'width') {
        nativeAttr = 'hexpand';
      } else if (key === 'height') {
        nativeAttr = 'vexpand';
      } else if (key === 'flex-direction') {
        nativeAttr = 'orientation';
      } else if (key === 'gap') {
        nativeAttr = 'spacing';
      } else if (key === 'row-gap' || key === 'column-gap') {
        nativeAttr = key.replace('-gap', '-spacing');
      } else if (key === 'justify-self') {
        nativeAttr = 'halign';
      } else if (key === 'align-self') {
        nativeAttr = 'valign';
      } else if (key === 'margin-left') {
        nativeAttr = 'margin-start';
      } else if (key === 'margin-right') {
        nativeAttr = 'margin-end';
      }
      this.bridge.setAttribute(el.id, nativeAttr, '');
    }
  }

  override setProperty(el: NativeElementNode, name: string, value: unknown): void {
    if (isInternalAngularAttr(name)) {
      return;
    }
    const strVal = String(value ?? '');
    if (name === 'className') {
      this.syncClassList(el, strVal);
      return;
    }
    if (el.isVirtual) {
      return;
    }
    if (name === 'disabled') {
      const nextSensitive = parseHtmlBooleanFlag(value) ? 'false' : 'true';
      el.attributes.set('sensitive', nextSensitive);
      this.bridge.setAttribute(el.id, 'sensitive', nextSensitive);
      return;
    }
    if (name === 'hidden') {
      const nextVisible = parseHtmlBooleanFlag(value) ? 'false' : 'true';
      el.attributes.set('visible', nextVisible);
      this.bridge.setAttribute(el.id, 'visible', nextVisible);
      return;
    }
    if (name === 'checked') {
      const checked = parseHtmlBooleanFlag(value);
      el.checked = checked;
      this.bridge.setAttribute(el.id, 'active', checked ? 'true' : 'false');
      return;
    }
    if (el.sourceTag === 'input' && name === 'type') {
      el.attributes.set(name, strVal);
      const resolver = this.hooks?.htmlTagResolver ?? defaultHtmlTagResolver;
      const morphed = resolver.resolve({ tag: el.sourceTag, type: strVal });
      if (morphed) {
        this.morphElementTag(el, morphed);
      }
      return;
    }
    if (name === 'value' && TEXT_INPUT_TAGS.has(el.tag)) {
      el.value = strVal;
      this.bridge.setAttribute(el.id, 'value', strVal);
      return;
    }
    if (isImageTag(el.tag) && (name === 'src' || name === 'ngSrc')) {
      el.attributes.set(name, strVal);
      this.handleImageSource(el, strVal);
      return;
    }
    if (
      name === 'textContent' ||
      name === 'innerText' ||
      name === 'label' ||
      (name === 'text' && TEXT_BEARING_TAGS.has(el.tag)) ||
      (name === 'title' &&
        (el.tag === 'ng-window' ||
          el.tag === 'adw-window' ||
          el.tag === 'ng-dialog' ||
          el.tag === 'gtk-dialog' ||
          el.tag === 'adw-dialog' ||
          el.tag === 'ng-header-bar' ||
          el.tag === 'adw-header-bar'))
    ) {
      el.attributes.set(name, strVal);
      el.textContent = strVal;
      this.bridge.setText(el.id, strVal);
    } else {
      el.attributes.set(name, strVal);
      this.bridge.setAttribute(el.id, name, strVal);
    }
  }

  override setValue(node: NativeElementNode, value: string): void {
    node.textContent = value;
    if (node.isText) {
      const realParent = this.findRealAncestor(node.parent);
      if (!realParent) {
        return;
      }
      if (TEXT_BEARING_TAGS.has(realParent.tag)) {
        this.syncTextBearingParent(realParent);
      } else {
        const existingMat = this.materializedTextLabels.get(node);
        if (existingMat) {
          this.bridge.setText(existingMat, value);
        } else if (value.trim().length > 0 && node.parent) {
          this.materializeTextIntoContainer(node.parent, realParent, node, null, false);
        }
      }
      return;
    }
    this.bridge.setText(node.id, value);
  }

  private ensureLazyEventController(nodeId: string, tag: string, eventName: string): void {
    const token = lazyControllerTokenFor(eventName);
    if (!token) {
      return;
    }
    const lowerTag = tag.trim().toLowerCase();
    if ((lowerTag === 'ng-button' || lowerTag === 'gtk-button') && eventName === 'click') {
      return;
    }
    let active = this.enabledEventTokens.get(nodeId);
    if (!active) {
      active = new Set();
      this.enabledEventTokens.set(nodeId, active);
    }
    if (active.has(token)) {
      return;
    }
    active.add(token);
    this.bridge.setAttribute(nodeId, 'event-mask', [...active].join(','));
  }

  override listen(
    target: 'window' | 'document' | 'body' | NativeElementNode,
    eventName: string,
    callback: (event: unknown) => boolean | void,
  ): () => void {
    const nativeEvents = mapNativeEventNames(eventName);
    if (typeof target === 'string') {
      const nodeId =
        target === 'window' || target === 'document' || target === 'body'
          ? (this.hooks?.getPrimaryWindowId?.() ?? 'win')
          : target;
      const isWindowGlobal = target === 'window' || target === 'document' || target === 'body';
      if (
        !isWindowGlobal ||
        (eventName !== 'focus' &&
          eventName !== 'blur' &&
          eventName !== 'windowFocus' &&
          eventName !== 'windowBlur')
      ) {
        this.ensureLazyEventController(nodeId, 'ng-window', eventName);
      }
      const unsubs = nativeEvents.map((nativeEvent) =>
        this.bridge.listen(nodeId, nativeEvent, (evt) => {
          callback(normalizeNativeEventPayload(eventName, evt));
        }),
      );
      return () => {
        for (const unlisten of unsubs) {
          unlisten();
        }
      };
    }

    if (target.isVirtual) {
      // Built-in virtual containers own their internal <ng-scroll> / <ng-list> and expose scrollBottom /
      // rowActivated as Angular outputs; forwarding host DOM listeners would fire them twice with raw payloads.
      if (
        ((target.tag === 'ng-virtual-list' || target.tag === 'ng-virtual-grid') &&
          (eventName === 'scrollBottom' || eventName === 'scroll-bottom')) ||
        (target.tag === 'ng-virtual-list' &&
          (eventName === 'rowActivated' || eventName === 'row-activated'))
      ) {
        return () => {};
      }
      const reg: VirtualListenerRegistration = {
        nativeEvents,
        eventName,
        callback,
        attachedRealIds: new Set(),
        activeUnsubs: new Set(),
        disposed: false,
      };
      let pendingSet = this.pendingVirtualListeners.get(target);
      if (!pendingSet) {
        pendingSet = new Set();
        this.pendingVirtualListeners.set(target, pendingSet);
      }
      pendingSet.add(reg);

      const currentRootIds = this.collectRealRootIds(target);
      if (currentRootIds.length > 0) {
        this.attachRegistrationToRealIds(reg, currentRootIds);
      }

      return () => {
        reg.disposed = true;
        pendingSet.delete(reg);
        for (const unlisten of reg.activeUnsubs) {
          unlisten();
        }
        reg.activeUnsubs.clear();
        reg.attachedRealIds.clear();
      };
    }

    this.ensureLazyEventController(target.id, target.tag, eventName);
    const unsubs = nativeEvents.map((nativeEvent) =>
      this.bridge.listen(target.id, nativeEvent, (evt) => {
        callback(normalizeNativeEventPayload(eventName, evt, target));
      }),
    );
    return () => {
      for (const unlisten of unsubs) {
        unlisten();
      }
    };
  }

  private attachRegistrationToRealIds(reg: VirtualListenerRegistration, realIds: string[]): void {
    if (reg.disposed) {
      return;
    }
    for (const realId of realIds) {
      if (reg.attachedRealIds.has(realId)) {
        continue;
      }
      reg.attachedRealIds.add(realId);
      const realNode = this.nodesById.get(realId);
      const realTag = realNode?.tag ?? '';
      this.ensureLazyEventController(realId, realTag, reg.eventName);
      for (const nativeEvent of reg.nativeEvents) {
        const unlisten = this.bridge.listen(realId, nativeEvent, (evt) => {
          reg.callback(normalizeNativeEventPayload(reg.eventName, evt, realNode));
        });
        reg.activeUnsubs.add(unlisten);
      }
    }
  }

  private attachVirtualListenersForAncestors(
    startParent: NativeElementNode | null,
    realIds: string[],
  ): void {
    let ancestor = startParent;
    while (ancestor) {
      if (ancestor.isVirtual) {
        const regs = this.pendingVirtualListeners.get(ancestor);
        if (regs) {
          for (const reg of regs) {
            this.attachRegistrationToRealIds(reg, realIds);
          }
        }
      }
      ancestor = ancestor.parent;
    }
  }

  private attachGlobalWindowIcon(windowId: string): void {
    const iconMeta = (globalThis as { __NG_DESKTOP_ICON__?: { appId?: string; relPath?: string } })
      .__NG_DESKTOP_ICON__;
    if (iconMeta?.appId && iconMeta.relPath) {
      this.bridge.setWindowIcon(windowId, iconMeta.appId, iconMeta.relPath);
    }
  }

  private syncClassList(el: NativeElementNode, rawClasses: string): void {
    const nextClasses = new Set(
      rawClasses
        .split(/\s+/)
        .map((c) => c.trim())
        .filter(Boolean),
    );
    const toRemove: string[] = [];
    for (const existing of el.classes) {
      if (!nextClasses.has(existing)) {
        toRemove.push(existing);
      }
    }
    for (const existing of toRemove) {
      this.removeClass(el, existing);
    }
    for (const added of nextClasses) {
      if (!el.classes.has(added)) {
        this.addClass(el, added);
      }
    }
  }

  private handleImageSource(el: NativeElementNode, src: string): void {
    const seq = (this.imageLoadSeq.get(el) ?? 0) + 1;
    this.imageLoadSeq.set(el, seq);
    if (src.startsWith('http://') || src.startsWith('https://')) {
      if (typeof this.bridge.downloadImageAsync === 'function') {
        void this.bridge.downloadImageAsync(src).then((res) => {
          if (
            this.imageLoadSeq.get(el) === seq &&
            res?.ok &&
            res.path &&
            this.nodesById.has(el.id)
          ) {
            this.bridge.setText(el.id, res.path);
          }
        });
      } else {
        this.bridge.setText(el.id, this.bridge.resolveImageAsset(src));
      }
    } else {
      this.bridge.setText(el.id, src);
    }
  }

  private findRealAncestor(node: NativeElementNode | null): NativeElementNode | null {
    let cur = node;
    while (cur) {
      if (!cur.isVirtual && !cur.isText) {
        return cur;
      }
      cur = cur.parent;
    }
    return null;
  }

  private collectRealRootIds(node: NativeElementNode, out: string[] = []): string[] {
    if (!node.isVirtual && !node.isText) {
      out.push(node.id);
      return out;
    }
    if (node.isText) {
      const matId = this.materializedTextLabels.get(node);
      if (matId) {
        out.push(matId);
      }
      return out;
    }
    for (const child of node.children) {
      this.collectRealRootIds(child, out);
    }
    return out;
  }

  private findFirstRealId(node: NativeElementNode): string | null {
    if (!node.isVirtual && !node.isText) {
      return node.id;
    }
    if (node.isText) {
      return this.materializedTextLabels.get(node) ?? null;
    }
    for (const child of node.children) {
      const found = this.findFirstRealId(child);
      if (found) {
        return found;
      }
    }
    return null;
  }

  private findNextRealSiblingId(
    targetNode: NativeElementNode,
    realParent: NativeElementNode,
  ): string | null {
    let cur: NativeElementNode | null = targetNode;
    while (cur && cur !== realParent) {
      const parent: NativeElementNode | null = cur.parent;
      if (!parent) {
        break;
      }
      const siblings = parent.children;
      const idx = siblings.indexOf(cur);
      if (idx !== -1) {
        for (let i = idx + 1; i < siblings.length; i += 1) {
          const sibling = siblings[i];
          if (sibling) {
            const firstId = this.findFirstRealId(sibling);
            if (firstId) {
              return firstId;
            }
          }
        }
      }
      cur = parent;
    }
    return null;
  }

  private collectTextContent(node: NativeElementNode): string {
    let out = '';
    for (const child of node.children) {
      if (child.isText) {
        out += child.textContent;
      } else if (child.isVirtual) {
        out += this.collectTextContent(child);
      }
    }
    return out;
  }

  private morphElementTag(el: NativeElementNode, targetTag: string): void {
    if (el.isVirtual || el.tag === targetTag) {
      return;
    }
    const realParent = el.parent ? this.findRealAncestor(el.parent) : null;
    const nextRealId = realParent ? this.findNextRealSiblingId(el, realParent) : null;
    if (realParent) {
      this.bridge.removeChild(realParent.id, el.id);
    }
    this.bridge.destroyNode(el.id);

    el.tag = targetTag;
    this.hooks?.onRealElementCreated?.(targetTag, el.id);
    this.bridge.createElement(el.id, targetTag);

    for (const [attrKey, attrVal] of el.attributes.entries()) {
      if (attrKey === 'type' || attrKey === 'class' || attrKey === 'className') {
        continue;
      }
      if (attrKey === 'disabled') {
        const nextSensitive = parseHtmlBooleanFlag(attrVal) ? 'false' : 'true';
        this.bridge.setAttribute(el.id, 'sensitive', nextSensitive);
      } else {
        this.bridge.setAttribute(el.id, attrKey, attrVal);
      }
    }
    for (const cls of el.classes) {
      this.bridge.addClass(el.id, cls);
      if (el.encapsulationScope && this.scopedClassesByScope.get(el.encapsulationScope)?.has(cls)) {
        this.bridge.addClass(el.id, `${cls}__${el.encapsulationScope}`);
      }
    }
    if (el.textContent) {
      this.bridge.setText(el.id, el.textContent);
    }
    const evTokens = this.enabledEventTokens.get(el.id);
    if (evTokens && evTokens.size > 0) {
      this.bridge.setAttribute(el.id, '__events', Array.from(evTokens).join(','));
    }
    for (const child of el.children) {
      if (!child.isText) {
        for (const realId of this.collectRealRootIds(child)) {
          this.bridge.appendChild(el.id, realId);
        }
      }
    }
    if (realParent) {
      if (nextRealId) {
        this.bridge.insertBefore(realParent.id, el.id, nextRealId);
      } else {
        this.bridge.appendChild(realParent.id, el.id);
      }
    }
  }

  private demoteInlineRichTree(node: NativeElementNode): void {
    if (!node.isVirtual && !node.isText && !node.isComment) {
      this.bridge.destroyNode(node.id);
      node.isVirtual = true;
    }
    for (const child of node.children) {
      this.demoteInlineRichTree(child);
    }
  }

  private syncTextBearingParent(realParent: NativeElementNode): void {
    if (realParent.tag === 'ng-label' || realParent.tag === 'gtk-label') {
      const formatter = this.hooks?.richTextFormatter ?? defaultRichTextFormatter;
      const { text, isMarkup } = formatRichTextNode(realParent, formatter);
      if (isMarkup && realParent.attributes.get('markup') !== 'true') {
        realParent.attributes.set('markup', 'true');
        this.bridge.setAttribute(realParent.id, 'markup', 'true');
      } else if (!isMarkup && realParent.attributes.get('markup') === 'true') {
        realParent.attributes.delete('markup');
        this.bridge.setAttribute(realParent.id, 'markup', 'false');
      }
      this.bridge.setText(realParent.id, text);
      return;
    }
    const text = this.collectTextContent(realParent);
    this.bridge.setText(realParent.id, text);
  }

  private materializeTextIntoContainer(
    logicalParent: NativeElementNode,
    realParent: NativeElementNode,
    textNode: NativeElementNode,
    refChild: NativeElementNode | null,
    isAppend: boolean,
  ): void {
    let labelId = this.materializedTextLabels.get(textNode);
    const createdNow = !labelId;
    if (!labelId) {
      labelId = this.nextId();
      this.materializedTextLabels.set(textNode, labelId);
      this.bridge.createElement(labelId, 'ng-label');
    }
    this.bridge.setText(labelId, textNode.textContent);
    const nextRealId =
      refChild || logicalParent !== realParent
        ? this.findNextRealSiblingId(textNode, realParent)
        : null;
    if (nextRealId) {
      this.bridge.insertBefore(realParent.id, labelId, nextRealId);
    } else if (isAppend) {
      this.bridge.appendChild(realParent.id, labelId);
    } else {
      this.bridge.insertBefore(realParent.id, labelId);
    }
    if (createdNow) {
      this.attachVirtualListenersForAncestors(logicalParent, [labelId]);
    }
  }

  private projectInsertion(
    parent: NativeElementNode,
    newChild: NativeElementNode,
    refChild: NativeElementNode | null,
    isAppend: boolean,
  ): void {
    const realParent = this.findRealAncestor(parent);
    if (
      realParent &&
      !newChild.isText &&
      !newChild.isComment &&
      INLINE_RICH_TEXT_TAGS.has(newChild.sourceTag) &&
      (realParent.tag === 'ng-label' || realParent.tag === 'gtk-label')
    ) {
      this.demoteInlineRichTree(newChild);
      this.syncTextBearingParent(realParent);
      return;
    }

    let realRootIds: string[] = [];
    if (!newChild.isText) {
      realRootIds = this.collectRealRootIds(newChild);
      if (realRootIds.length > 0) {
        this.attachVirtualListenersForAncestors(parent, realRootIds);
      }
    }

    if (!realParent) {
      return;
    }

    if (newChild.isText) {
      if (TEXT_BEARING_TAGS.has(realParent.tag)) {
        this.syncTextBearingParent(realParent);
      } else if (newChild.textContent.trim().length > 0) {
        this.materializeTextIntoContainer(parent, realParent, newChild, refChild, isAppend);
      }
      return;
    }

    if (realRootIds.length === 0) {
      return;
    }
    const nextRealId =
      refChild || parent !== realParent ? this.findNextRealSiblingId(newChild, realParent) : null;
    for (const realId of realRootIds) {
      if (nextRealId) {
        this.bridge.insertBefore(realParent.id, realId, nextRealId);
      } else if (isAppend) {
        this.bridge.appendChild(realParent.id, realId);
      } else {
        this.bridge.insertBefore(realParent.id, realId);
      }
    }
  }
}
