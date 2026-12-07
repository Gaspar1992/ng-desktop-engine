/**
 * Batched GPU 3D / WGSL shader command buffer and browser-canvas-compatible host adapter
 * for `<ng-canvas [renderMode]="'webgpu'">` (`Three.js`, `angular-three`, `ECharts`).
 */

import { NativeCanvasContext2D, type CanvasRenderMode } from './canvas-2d';

export interface GpuClearCommand {
  readonly op: 'clear';
  readonly r?: number;
  readonly g?: number;
  readonly b?: number;
  readonly a?: number;
  readonly depth?: number;
}

export interface GpuViewportCommand {
  readonly op: 'viewport';
  readonly x: number;
  readonly y: number;
  readonly width: number;
  readonly height: number;
  readonly minDepth?: number;
  readonly maxDepth?: number;
}

export interface GpuShaderModuleCommand {
  readonly op: 'shader';
  readonly id: string;
  readonly wgsl: string;
}

export interface GpuBufferCommand {
  readonly op: 'buffer';
  readonly id: string;
  readonly usage?: 'vertex' | 'index' | 'uniform' | 'storage';
  readonly byteLength?: number;
  readonly data?: readonly number[];
}

export interface GpuPipelineCommand {
  readonly op: 'pipeline';
  readonly id: string;
  readonly vertexShader: string;
  readonly fragmentShader: string;
  readonly topology?: 'triangle-list' | 'triangle-strip' | 'line-list' | 'point-list';
}

export interface GpuUniformCommand {
  readonly op: 'uniform';
  readonly name: string;
  readonly values: readonly number[];
}

export interface GpuDrawCommand {
  readonly op: 'draw';
  readonly pipeline: string;
  readonly vertexCount: number;
  readonly instanceCount?: number;
  readonly firstVertex?: number;
  readonly firstInstance?: number;
}

export interface GpuDrawIndexedCommand {
  readonly op: 'draw-indexed';
  readonly pipeline: string;
  readonly indexCount: number;
  readonly instanceCount?: number;
  readonly firstIndex?: number;
  readonly baseVertex?: number;
  readonly firstInstance?: number;
}

export type GpuCommand =
  | GpuClearCommand
  | GpuViewportCommand
  | GpuShaderModuleCommand
  | GpuBufferCommand
  | GpuPipelineCommand
  | GpuUniformCommand
  | GpuDrawCommand
  | GpuDrawIndexedCommand;

export type GpuCommandsInput =
  | string
  | readonly GpuCommand[]
  | NativeCanvasGpuContext
  | null
  | undefined;

/**
 * Fluent GPU 3D / WGSL shader command builder targeting `<ng-canvas [gpuCommands]>`.
 */
export class NativeCanvasGpuContext {
  private readonly ops: GpuCommand[] = [];

  get commands(): readonly GpuCommand[] {
    return this.ops;
  }

  reset(): this {
    this.ops.length = 0;
    return this;
  }

  clear(r = 0, g = 0, b = 0, a = 1, depth = 1): this {
    this.ops.push({ op: 'clear', r, g, b, a, depth });
    return this;
  }

  viewport(x: number, y: number, width: number, height: number, minDepth = 0, maxDepth = 1): this {
    this.ops.push({ op: 'viewport', x, y, width, height, minDepth, maxDepth });
    return this;
  }

  shaderModule(id: string, wgsl: string): this {
    this.ops.push({ op: 'shader', id, wgsl });
    return this;
  }

  buffer(
    id: string,
    data: readonly number[],
    usage: GpuBufferCommand['usage'] = 'vertex',
    byteLength?: number,
  ): this {
    this.ops.push({
      op: 'buffer',
      id,
      usage,
      byteLength: byteLength ?? data.length * 4,
      data,
    });
    return this;
  }

  pipeline(
    id: string,
    vertexShader: string,
    fragmentShader: string,
    topology: GpuPipelineCommand['topology'] = 'triangle-list',
  ): this {
    this.ops.push({ op: 'pipeline', id, vertexShader, fragmentShader, topology });
    return this;
  }

  uniform(name: string, values: readonly number[]): this {
    this.ops.push({ op: 'uniform', name, values });
    return this;
  }

  draw(
    pipeline: string,
    vertexCount: number,
    instanceCount = 1,
    firstVertex = 0,
    firstInstance = 0,
  ): this {
    this.ops.push({ op: 'draw', pipeline, vertexCount, instanceCount, firstVertex, firstInstance });
    return this;
  }

  drawIndexed(
    pipeline: string,
    indexCount: number,
    instanceCount = 1,
    firstIndex = 0,
    baseVertex = 0,
    firstInstance = 0,
  ): this {
    this.ops.push({
      op: 'draw-indexed',
      pipeline,
      indexCount,
      instanceCount,
      firstIndex,
      baseVertex,
      firstInstance,
    });
    return this;
  }

  serialize(): string {
    return JSON.stringify(this.ops);
  }
}

/**
 * Serializes any supported `<ng-canvas>` `gpuCommands` binding into the JSON buffer expected by Rust.
 */
export function serializeGpuCommands(input: GpuCommandsInput): string {
  if (input === null || input === undefined) {
    return '[]';
  }
  if (typeof input === 'string') {
    return input;
  }
  if (input instanceof NativeCanvasGpuContext) {
    return input.serialize();
  }
  return JSON.stringify(input);
}

export interface NativeCanvasHostAdapterOptions {
  readonly width?: number;
  readonly height?: number;
  readonly devicePixelRatio?: number;
}

export type CanvasHostEventListener = (event: unknown) => void;

/**
 * Browser-canvas-compatible host facade allowing `Three.js`, `angular-three`, or `ECharts`
 * to bind against `<ng-canvas>` without browser DOM globals.
 */
export interface NativeCanvasHostAdapter {
  width: number;
  height: number;
  readonly clientWidth: number;
  readonly clientHeight: number;
  devicePixelRatio: number;
  readonly style: Record<string, string>;
  getBoundingClientRect(): {
    readonly x: number;
    readonly y: number;
    readonly left: number;
    readonly top: number;
    readonly width: number;
    readonly height: number;
    readonly right: number;
    readonly bottom: number;
  };
  addEventListener(type: string, listener: CanvasHostEventListener): void;
  removeEventListener(type: string, listener: CanvasHostEventListener): void;
  dispatchEvent(type: string, event?: unknown): void;
  resize(width: number, height: number, devicePixelRatio?: number): void;
  getContext(mode: '2d'): NativeCanvasContext2D;
  getContext(mode: 'webgpu' | 'webgl2'): NativeCanvasGpuContext;
  getContext(mode: CanvasRenderMode): NativeCanvasContext2D | NativeCanvasGpuContext;
}

export function createNativeCanvasHostAdapter(
  options: NativeCanvasHostAdapterOptions = {},
): NativeCanvasHostAdapter {
  let width = options.width ?? 320;
  let height = options.height ?? 200;
  let dpr = options.devicePixelRatio ?? 1;
  const listeners = new Map<string, Set<CanvasHostEventListener>>();
  const ctx2d = new NativeCanvasContext2D();
  const ctxGpu = new NativeCanvasGpuContext();
  const style: Record<string, string> = {};

  const adapter: NativeCanvasHostAdapter = {
    get width() {
      return width;
    },
    set width(value: number) {
      width = Math.max(0, value);
    },
    get height() {
      return height;
    },
    set height(value: number) {
      height = Math.max(0, value);
    },
    get clientWidth() {
      return width;
    },
    get clientHeight() {
      return height;
    },
    get devicePixelRatio() {
      return dpr;
    },
    set devicePixelRatio(value: number) {
      dpr = value > 0 ? value : 1;
    },
    style,
    getBoundingClientRect() {
      return {
        x: 0,
        y: 0,
        left: 0,
        top: 0,
        width,
        height,
        right: width,
        bottom: height,
      };
    },
    addEventListener(type, listener) {
      let set = listeners.get(type);
      if (!set) {
        set = new Set();
        listeners.set(type, set);
      }
      set.add(listener);
    },
    removeEventListener(type, listener) {
      listeners.get(type)?.delete(listener);
    },
    dispatchEvent(type, event = { type }) {
      for (const listener of listeners.get(type) ?? []) {
        listener(event);
      }
    },
    resize(nextWidth, nextHeight, nextDpr) {
      width = Math.max(0, nextWidth);
      height = Math.max(0, nextHeight);
      if (nextDpr !== undefined && nextDpr > 0) {
        dpr = nextDpr;
      }
      adapter.dispatchEvent('resize', { type: 'resize', width, height, devicePixelRatio: dpr });
    },
    getContext(mode: CanvasRenderMode): any {
      return mode === '2d' ? ctx2d : ctxGpu;
    },
  };

  return adapter;
}
