import { Component, signal } from '@angular/core';
import { TestBed } from '@angular/core/testing';
import { ensureNgNativeBridge } from '../bridge/bridge';
import {
  createNativeCanvasHostAdapter,
  NativeCanvasContext2D,
  NativeCanvasGpuContext,
  NgCanvas,
  NgWindow,
  provideNativePlatform,
  serializeGpuCommands,
} from '../index';

describe('NativeCanvasGpuContext and NativeCanvasHostAdapter', () => {
  it('builds and serializes WGSL shader, pipeline, and draw commands fluently', () => {
    const gpu = new NativeCanvasGpuContext()
      .clear(0.06, 0.09, 0.16, 1)
      .viewport(0, 0, 800, 600)
      .shaderModule('tri_vs', '@vertex fn main() {}')
      .shaderModule('tri_fs', '@fragment fn main() {}')
      .buffer('vbo', [0, 0.5, -0.5, -0.5, 0.5, -0.5], 'vertex')
      .pipeline('tri_pipe', 'tri_vs', 'tri_fs', 'triangle-list')
      .uniform('u_time', [0.5])
      .draw('tri_pipe', 3, 2)
      .drawIndexed('tri_pipe', 6, 1);

    expect(gpu.commands.length).toBe(9);
    const parsed = JSON.parse(gpu.serialize()) as Array<Record<string, unknown>>;
    expect(parsed[2]).toEqual({ op: 'shader', id: 'tri_vs', wgsl: '@vertex fn main() {}' });
    expect(parsed[5]).toEqual({
      op: 'pipeline',
      id: 'tri_pipe',
      vertexShader: 'tri_vs',
      fragmentShader: 'tri_fs',
      topology: 'triangle-list',
    });

    gpu.reset();
    expect(gpu.serialize()).toBe('[]');
    expect(serializeGpuCommands(undefined)).toBe('[]');
    expect(serializeGpuCommands('[{"op":"clear"}]')).toBe('[{"op":"clear"}]');
  });

  it('provides a browser-canvas-compatible host adapter for Three.js / angular-three', () => {
    const host = createNativeCanvasHostAdapter({ width: 640, height: 480, devicePixelRatio: 2 });
    expect(host.clientWidth).toBe(640);
    expect(host.clientHeight).toBe(480);
    expect(host.getBoundingClientRect().right).toBe(640);

    expect(host.getContext('2d')).toBeInstanceOf(NativeCanvasContext2D);
    expect(host.getContext('webgpu')).toBeInstanceOf(NativeCanvasGpuContext);
    expect(host.getContext('webgl2')).toBeInstanceOf(NativeCanvasGpuContext);

    const events: unknown[] = [];
    const onResize = (ev: unknown) => events.push(ev);
    host.addEventListener('resize', onResize);
    host.resize(1024, 768, 1.5);
    expect(events).toEqual([{ type: 'resize', width: 1024, height: 768, devicePixelRatio: 1.5 }]);

    host.removeEventListener('resize', onResize);
    host.resize(800, 600);
    expect(events.length).toBe(1);
  });

  it('binds [gpuCommands] on <ng-canvas> via NgCanvas directive', () => {
    @Component({
      standalone: true,
      imports: [NgWindow, NgCanvas],
      template: `
        <ng-window title="GPU Demo">
          <ng-canvas
            [width]="640"
            [height]="480"
            [renderMode]="'webgpu'"
            [gpuCommands]="gpuScene()"
          ></ng-canvas>
        </ng-window>
      `,
    })
    class GpuCanvasHost {
      readonly gpuScene = signal(new NativeCanvasGpuContext().clear(0.1, 0.2, 0.3, 1));
    }

    TestBed.resetTestingModule();
    TestBed.configureTestingModule({
      imports: [GpuCanvasHost],
      providers: [provideNativePlatform()],
    });
    const bridge = ensureNgNativeBridge();
    bridge.__drainQueue();

    const fixture = TestBed.createComponent(GpuCanvasHost);
    fixture.detectChanges();

    const cmds = bridge.__drainQueue().split('\n');
    const canvasId = cmds.find((line) => line.endsWith(' ng-canvas'))!.split(' ')[1]!;
    expect(cmds).toContain(`attr ${canvasId} render-mode webgpu`);
    const gpuLine = cmds.find((line) => line.startsWith(`attr ${canvasId} gpu-commands `));
    expect(gpuLine).toBeDefined();
    expect(gpuLine).toContain('"op":"clear"');
    fixture.destroy();
  });
});
