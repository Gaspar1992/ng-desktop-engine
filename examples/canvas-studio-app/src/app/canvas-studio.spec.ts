import { createNativeTestHarness } from '@ng-desktop/testing';
import { CanvasStudioApp } from './canvas-studio.app';
import { buildGpuShaderScene, buildVectorScene2D } from './canvas-studio.scenes';

describe('NgCanvas Studio Example App', () => {
  it('builds valid 2D Cairo and WGSL GPU command buffers', () => {
    const vec = buildVectorScene2D({
      width: 640,
      height: 360,
      nodeCount: 8,
      rotationDeg: 24,
      theme: 'dark',
    });
    expect(vec.commands.length).toBeGreaterThan(10);
    expect(vec.serialize()).toContain('"op":"circle"');

    const gpu = buildGpuShaderScene({
      width: 640,
      height: 360,
      phase: 0.5,
      instanceCount: 6,
    });
    expect(gpu.commands.length).toBe(8);
    expect(gpu.serialize()).toContain('"op":"shader"');
    expect(gpu.serialize()).toContain('"op":"pipeline"');
    expect(gpu.serialize()).toContain('"op":"draw"');
  });

  it('switches between 2D and WebGPU modes, steps frames, and handles canvas-resize via @ng-desktop/testing', () => {
    const harness = createNativeTestHarness(CanvasStudioApp);

    const canvas = harness.getById('studio_canvas');
    expect(canvas.tag).toBe('ng-canvas');
    expect(canvas.attributes['render-mode']).toBe('2d');
    expect(canvas.attributes['commands']).toContain('"op":"clear"');
    expect(canvas.attributes['gpu-commands']).toContain('"op":"pipeline"');
    expect(harness.getById('status_lbl').text).toContain('Mode: 2d | Frame #1');

    harness.click(harness.getById('mode_gpu_btn'));
    expect(harness.getById('studio_canvas').attributes['render-mode']).toBe('webgpu');
    expect(harness.getById('status_lbl').text).toContain('Mode: webgpu');

    harness.click(harness.getById('step_btn'));
    expect(harness.componentInstance.frameCount()).toBe(2);
    expect(harness.componentInstance.rotationDeg()).toBe(39);
    expect(harness.getById('status_lbl').text).toContain('Frame #2');

    harness.click(harness.getById('theme_btn'));
    expect(harness.componentInstance.theme()).toBe('light');

    harness.dispatchNativeEvent(canvas, 'canvas-resize', '800x480');
    expect(harness.componentInstance.canvasWidth()).toBe(800);
    expect(harness.componentInstance.canvasHeight()).toBe(480);
    expect(harness.componentInstance.hostAdapter.clientWidth).toBe(800);

    harness.click(harness.getById('reset_btn'));
    expect(harness.componentInstance.renderMode()).toBe('2d');
    expect(harness.componentInstance.frameCount()).toBe(1);

    harness.destroy();
  });
});
