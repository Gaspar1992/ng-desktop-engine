import { NativeCanvasContext2D, NativeCanvasGpuContext } from '@ng-desktop/platform';

export const DEFAULT_VERTEX_WGSL = `
@vertex
fn main(@builtin(vertex_index) idx: u32) -> @builtin(position) vec4<f32> {
  var pos = array<vec2<f32>, 3>(
    vec2<f32>(0.0, 0.55),
    vec2<f32>(-0.55, -0.45),
    vec2<f32>(0.55, -0.45)
  );
  return vec4<f32>(pos[idx], 0.0, 1.0);
}
`.trim();

export const DEFAULT_FRAGMENT_WGSL = `
@fragment
fn main() -> @location(0) vec4<f32> {
  return vec4<f32>(0.22, 0.74, 0.97, 1.0);
}
`.trim();

export interface VectorSceneOptions {
  readonly width: number;
  readonly height: number;
  readonly nodeCount: number;
  readonly rotationDeg: number;
  readonly theme: 'dark' | 'light';
}

export interface GpuSceneOptions {
  readonly width: number;
  readonly height: number;
  readonly phase: number;
  readonly instanceCount: number;
}

export function buildVectorScene2D(opts: VectorSceneOptions): NativeCanvasContext2D {
  const isDark = opts.theme === 'dark';
  const bg = isDark ? '#0f172a' : '#f8fafc';
  const grid = isDark ? '#1e293b' : '#e2e8f0';
  const accent = isDark ? '#38bdf8' : '#0284c7';
  const ring = isDark ? '#a855f7' : '#7c3aed';
  const textCol = isDark ? '#f8fafc' : '#0f172a';

  const ctx = new NativeCanvasContext2D().clear(bg);
  const step = 40;
  for (let x = step; x < opts.width; x += step) {
    ctx.line(x, 0, x, opts.height, grid, 1);
  }
  for (let y = step; y < opts.height; y += step) {
    ctx.line(0, y, opts.width, y, grid, 1);
  }

  const cx = opts.width / 2;
  const cy = opts.height / 2;
  const orbitR = Math.min(opts.width, opts.height) * 0.32;
  const count = Math.max(3, Math.min(24, Math.round(opts.nodeCount)));
  const radOffset = (opts.rotationDeg * Math.PI) / 180;

  ctx.strokeCircle(cx, cy, orbitR, ring, 2);

  const vertices: [number, number][] = [];
  for (let i = 0; i < count; i += 1) {
    const angle = radOffset + (i / count) * Math.PI * 2;
    const px = cx + Math.cos(angle) * orbitR;
    const py = cy + Math.sin(angle) * orbitR;
    vertices.push([px, py]);
  }
  ctx.path(vertices, { closed: true, stroke: accent, lineWidth: 2 });
  for (const [px, py] of vertices) {
    ctx.fillCircle(px, py, 7, accent);
  }

  ctx
    .fillRect(14, 14, 240, 44, isDark ? '#1e293bcc' : '#ffffffcc', 8)
    .text(26, 41, `2D Cairo · ${count} nodes · ${Math.round(opts.rotationDeg)}deg`, {
      color: textCol,
      size: 13,
      family: 'sans-serif',
      bold: true,
    });

  return ctx;
}

export function buildGpuShaderScene(opts: GpuSceneOptions): NativeCanvasGpuContext {
  const instances = Math.max(1, Math.min(64, Math.round(opts.instanceCount)));
  return new NativeCanvasGpuContext()
    .clear(0.06, 0.09, 0.16, 1, 1)
    .viewport(0, 0, opts.width, opts.height, 0, 1)
    .shaderModule('orbit_vs', DEFAULT_VERTEX_WGSL)
    .shaderModule('orbit_fs', DEFAULT_FRAGMENT_WGSL)
    .buffer('orbit_vbo', [0, 0.55, -0.55, -0.45, 0.55, -0.45], 'vertex')
    .pipeline('orbit_pipe', 'orbit_vs', 'orbit_fs', 'triangle-list')
    .uniform('u_phase', [opts.phase, opts.width, opts.height])
    .draw('orbit_pipe', 3, instances, 0, 0);
}
