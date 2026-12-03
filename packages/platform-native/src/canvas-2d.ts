/**
 * Batched 2D vector draw command buffer and fluent builder for `<ng-canvas>`.
 */

export type CanvasRenderMode = '2d' | 'webgpu' | 'webgl2';

export interface CanvasSurfaceMetrics {
  readonly width: number;
  readonly height: number;
  readonly devicePixelRatio: number;
}

export interface CanvasClearCommand {
  readonly op: 'clear';
  readonly color?: string;
}

export interface CanvasSaveCommand {
  readonly op: 'save';
}

export interface CanvasRestoreCommand {
  readonly op: 'restore';
}

export interface CanvasTranslateCommand {
  readonly op: 'translate';
  readonly x: number;
  readonly y: number;
}

export interface CanvasRotateCommand {
  readonly op: 'rotate';
  readonly radians: number;
}

export interface CanvasScaleCommand {
  readonly op: 'scale';
  readonly sx: number;
  readonly sy: number;
}

export interface CanvasAlphaCommand {
  readonly op: 'alpha';
  readonly alpha: number;
}

export interface CanvasRectCommand {
  readonly op: 'rect';
  readonly x: number;
  readonly y: number;
  readonly width: number;
  readonly height: number;
  readonly radius?: number;
  readonly fill?: string;
  readonly stroke?: string;
  readonly lineWidth?: number;
}

export interface CanvasCircleCommand {
  readonly op: 'circle';
  readonly cx: number;
  readonly cy: number;
  readonly radius: number;
  readonly fill?: string;
  readonly stroke?: string;
  readonly lineWidth?: number;
}

export interface CanvasLineCommand {
  readonly op: 'line';
  readonly x1: number;
  readonly y1: number;
  readonly x2: number;
  readonly y2: number;
  readonly stroke?: string;
  readonly lineWidth?: number;
}

export interface CanvasPathCommand {
  readonly op: 'path';
  readonly points: readonly (readonly [number, number])[];
  readonly closed?: boolean;
  readonly fill?: string;
  readonly stroke?: string;
  readonly lineWidth?: number;
}

export interface CanvasTextCommand {
  readonly op: 'text';
  readonly x: number;
  readonly y: number;
  readonly text: string;
  readonly color?: string;
  readonly size?: number;
  readonly family?: string;
  readonly bold?: boolean;
}

export type CanvasDrawCommand =
  | CanvasClearCommand
  | CanvasSaveCommand
  | CanvasRestoreCommand
  | CanvasTranslateCommand
  | CanvasRotateCommand
  | CanvasScaleCommand
  | CanvasAlphaCommand
  | CanvasRectCommand
  | CanvasCircleCommand
  | CanvasLineCommand
  | CanvasPathCommand
  | CanvasTextCommand;

export type CanvasCommandsInput =
  | string
  | readonly CanvasDrawCommand[]
  | NativeCanvasContext2D
  | null
  | undefined;

export interface CanvasRectOptions {
  readonly radius?: number;
  readonly fill?: string;
  readonly stroke?: string;
  readonly lineWidth?: number;
}

export interface CanvasCircleOptions {
  readonly fill?: string;
  readonly stroke?: string;
  readonly lineWidth?: number;
}

export interface CanvasPathOptions {
  readonly closed?: boolean;
  readonly fill?: string;
  readonly stroke?: string;
  readonly lineWidth?: number;
}

export interface CanvasTextOptions {
  readonly color?: string;
  readonly size?: number;
  readonly family?: string;
  readonly bold?: boolean;
}

/**
 * Fluent, platform-agnostic 2D vector command builder backed by Cairo / Direct2D / CoreGraphics.
 */
export class NativeCanvasContext2D {
  private readonly ops: CanvasDrawCommand[] = [];

  get commands(): readonly CanvasDrawCommand[] {
    return this.ops;
  }

  reset(): this {
    this.ops.length = 0;
    return this;
  }

  clear(color?: string): this {
    this.ops.push(color === undefined ? { op: 'clear' } : { op: 'clear', color });
    return this;
  }

  save(): this {
    this.ops.push({ op: 'save' });
    return this;
  }

  restore(): this {
    this.ops.push({ op: 'restore' });
    return this;
  }

  translate(x: number, y: number): this {
    this.ops.push({ op: 'translate', x, y });
    return this;
  }

  rotate(radians: number): this {
    this.ops.push({ op: 'rotate', radians });
    return this;
  }

  scale(sx: number, sy = sx): this {
    this.ops.push({ op: 'scale', sx, sy });
    return this;
  }

  alpha(alpha: number): this {
    this.ops.push({ op: 'alpha', alpha });
    return this;
  }

  rect(x: number, y: number, width: number, height: number, options: CanvasRectOptions = {}): this {
    this.ops.push({ op: 'rect', x, y, width, height, ...options });
    return this;
  }

  fillRect(x: number, y: number, width: number, height: number, fill: string, radius = 0): this {
    return this.rect(x, y, width, height, radius > 0 ? { fill, radius } : { fill });
  }

  strokeRect(
    x: number,
    y: number,
    width: number,
    height: number,
    stroke: string,
    lineWidth = 1,
    radius = 0,
  ): this {
    return this.rect(
      x,
      y,
      width,
      height,
      radius > 0 ? { stroke, lineWidth, radius } : { stroke, lineWidth },
    );
  }

  circle(cx: number, cy: number, radius: number, options: CanvasCircleOptions = {}): this {
    this.ops.push({ op: 'circle', cx, cy, radius, ...options });
    return this;
  }

  fillCircle(cx: number, cy: number, radius: number, fill: string): this {
    return this.circle(cx, cy, radius, { fill });
  }

  strokeCircle(cx: number, cy: number, radius: number, stroke: string, lineWidth = 1): this {
    return this.circle(cx, cy, radius, { stroke, lineWidth });
  }

  line(x1: number, y1: number, x2: number, y2: number, stroke = '#000000', lineWidth = 1): this {
    this.ops.push({ op: 'line', x1, y1, x2, y2, stroke, lineWidth });
    return this;
  }

  path(points: readonly (readonly [number, number])[], options: CanvasPathOptions = {}): this {
    this.ops.push({ op: 'path', points, ...options });
    return this;
  }

  text(x: number, y: number, text: string, options: CanvasTextOptions = {}): this {
    this.ops.push({ op: 'text', x, y, text, ...options });
    return this;
  }

  serialize(): string {
    return JSON.stringify(this.ops);
  }
}

/**
 * Serializes any supported `<ng-canvas>` `commands` binding into the JSON buffer expected by Rust.
 */
export function serializeCanvasCommands(input: CanvasCommandsInput): string {
  if (input === null || input === undefined) {
    return '[]';
  }
  if (typeof input === 'string') {
    return input;
  }
  if (input instanceof NativeCanvasContext2D) {
    return input.serialize();
  }
  return JSON.stringify(input);
}
