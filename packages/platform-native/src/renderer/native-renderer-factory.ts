import { Injectable, Renderer2, RendererFactory2, RendererType2 } from '@angular/core';
import { ensureNgNativeBridge, NgNativeBridge } from '../bridge/bridge';
import { registerParsedStyles } from './css-style-parser';
import { NativeElementNode } from './native-element';
import { NativeRenderer2 } from './native-renderer';

@Injectable({ providedIn: 'root' })
export class NativeRendererFactory2 implements RendererFactory2 {
  private readonly bridge: NgNativeBridge;
  private readonly nodesById = new Map<string, NativeElementNode>();
  private readonly defaultRenderer: NativeRenderer2;
  private readonly registeredTypeIds = new Set<string>();
  private readonly scopedClassesByScope = new Map<string, Set<string>>();
  private readonly sharedRootVars = {
    baseVars: new Map<string, string>(),
    lightVars: new Map<string, string>(),
    darkVars: new Map<string, string>(),
  };
  private nodeCounter = 1;
  private primaryWindowId: string | null = null;
  private primaryScrollId: string | null = null;

  constructor() {
    this.bridge = ensureNgNativeBridge();
    this.defaultRenderer = new NativeRenderer2(
      this.bridge,
      this.nodesById,
      () => `ng_node_${this.nodeCounter++}`,
      {
        onRealElementCreated: (tag, id) => {
          if (tag === 'ng-window' || tag === 'adw-window') {
            if (!this.primaryWindowId || !this.nodesById.has(this.primaryWindowId)) {
              this.primaryWindowId = id;
            }
          } else if (tag === 'ng-scroll' || tag === 'gtk-scrolled-window') {
            if (!this.primaryScrollId || !this.nodesById.has(this.primaryScrollId)) {
              this.primaryScrollId = id;
            }
          }
        },
        getPrimaryWindowId: () => this.getPrimaryWindowId(),
      },
      this.scopedClassesByScope,
    );
  }

  createRenderer(_hostElement: unknown, type: RendererType2 | null): Renderer2 {
    if (type?.styles?.length) {
      const typeKey = type.id || '__anonymous__';
      if (!this.registeredTypeIds.has(typeKey)) {
        this.registeredTypeIds.add(typeKey);
        registerParsedStyles(
          this.bridge,
          type.styles,
          this.scopedClassesByScope,
          this.sharedRootVars,
        );
      }
    }
    return this.defaultRenderer;
  }

  begin(): void {
    this.bridge.beginBatch?.();
  }

  end(): void {
    this.bridge.endBatch?.();
  }

  getPrimaryWindowId(): string | null {
    if (this.primaryWindowId && this.nodesById.has(this.primaryWindowId)) {
      return this.primaryWindowId;
    }
    for (const node of this.nodesById.values()) {
      if (!node.isVirtual && (node.tag === 'ng-window' || node.tag === 'adw-window')) {
        this.primaryWindowId = node.id;
        return node.id;
      }
    }
    this.primaryWindowId = null;
    return null;
  }

  getPrimaryScrollId(): string | null {
    if (this.primaryScrollId && this.nodesById.has(this.primaryScrollId)) {
      return this.primaryScrollId;
    }
    for (const node of this.nodesById.values()) {
      if (!node.isVirtual && (node.tag === 'ng-scroll' || node.tag === 'gtk-scrolled-window')) {
        this.primaryScrollId = node.id;
        return node.id;
      }
    }
    this.primaryScrollId = null;
    return null;
  }

  getNode(id: string): NativeElementNode | undefined {
    return this.nodesById.get(id);
  }
}
