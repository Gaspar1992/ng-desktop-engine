import { Component, signal } from '@angular/core';
import { TestBed } from '@angular/core/testing';
import { ensureNgNativeBridge } from '../bridge/bridge';
import { NativeCanvasContext2D, serializeCanvasCommands } from './canvas-2d';
import { NgCanvas, NgWindow } from '../directives/native-directives';
import { provideNativePlatform } from '../index';
import { normalizeNativeEventPayload } from '../renderer/renderer-events';

describe('NativeCanvasContext2D and NgCanvas', () => {
  it('builds and serializes batched 2D draw operations fluently', () => {
    const ctx = new NativeCanvasContext2D()
      .clear('#0f172a')
      .save()
      .translate(16, 24)
      .rotate(0.25)
      .scale(1.5)
      .alpha(0.8)
      .fillRect(0, 0, 120, 64, '#38bdf8', 8)
      .strokeRect(4, 4, 112, 56, '#ffffff', 2, 6)
      .fillCircle(60, 32, 16, '#10b981')
      .strokeCircle(60, 32, 20, '#f43f5e', 2)
      .line(0, 0, 120, 64, '#eab308', 1.5)
      .path(
        [
          [0, 0],
          [20, 10],
          [40, 0],
        ],
        { closed: true, stroke: '#a855f7' },
      )
      .text(12, 24, '60 FPS', { color: '#f8fafc', size: 14, family: 'monospace', bold: true })
      .restore();

    expect(ctx.commands.length).toBe(14);
    const parsed = JSON.parse(ctx.serialize()) as Array<Record<string, unknown>>;
    expect(parsed[0]).toEqual({ op: 'clear', color: '#0f172a' });
    expect(parsed[6]).toEqual({
      op: 'rect',
      x: 0,
      y: 0,
      width: 120,
      height: 64,
      fill: '#38bdf8',
      radius: 8,
    });
    expect(parsed[12]).toEqual({
      op: 'text',
      x: 12,
      y: 24,
      text: '60 FPS',
      color: '#f8fafc',
      size: 14,
      family: 'monospace',
      bold: true,
    });

    ctx.reset();
    expect(ctx.commands.length).toBe(0);
    expect(ctx.serialize()).toBe('[]');
  });

  it('serializes string, array, nullish, and builder inputs uniformly', () => {
    expect(serializeCanvasCommands(undefined)).toBe('[]');
    expect(serializeCanvasCommands(null)).toBe('[]');
    expect(serializeCanvasCommands('[{"op":"save"}]')).toBe('[{"op":"save"}]');
    expect(serializeCanvasCommands([{ op: 'clear', color: '#000' }])).toBe(
      '[{"op":"clear","color":"#000"}]',
    );
    const ctx = new NativeCanvasContext2D().clear('#111');
    expect(serializeCanvasCommands(ctx)).toBe('[{"op":"clear","color":"#111"}]');
  });

  it('parses canvas-resize WxH payloads into structured dimensions', () => {
    const normalized = normalizeNativeEventPayload('canvas-resize', '640x480') as Record<
      string,
      unknown
    >;
    expect(normalized['width']).toBe(640);
    expect(normalized['height']).toBe(480);
    expect(normalized['detail']).toEqual({ width: 640, height: 480 });
  });

  it('binds <ng-canvas [commands]> via NgCanvas granular directive without CUSTOM_ELEMENTS_SCHEMA', () => {
    @Component({
      standalone: true,
      imports: [NgWindow, NgCanvas],
      template: `
        <ng-window title="Canvas Demo">
          <ng-canvas
            [width]="320"
            [height]="200"
            [commands]="scene()"
            [fps]="60"
            [renderMode]="'webgpu'"
          ></ng-canvas>
        </ng-window>
      `,
    })
    class CanvasHost {
      readonly scene = signal<NativeCanvasContext2D>(
        new NativeCanvasContext2D().clear('#0f172a').fillCircle(160, 100, 40, '#38bdf8'),
      );
    }

    TestBed.resetTestingModule();
    TestBed.configureTestingModule({
      imports: [CanvasHost],
      providers: [provideNativePlatform()],
    });
    const bridge = ensureNgNativeBridge();
    bridge.__drainQueue();

    const fixture = TestBed.createComponent(CanvasHost);
    fixture.detectChanges();

    const cmds = bridge.__drainQueue().split('\n');
    expect(cmds.some((line) => line.endsWith(' ng-canvas'))).toBe(true);
    const canvasId = cmds.find((line) => line.endsWith(' ng-canvas'))!.split(' ')[1]!;
    expect(cmds).toContain(`attr ${canvasId} width 320`);
    expect(cmds).toContain(`attr ${canvasId} height 200`);
    expect(cmds).toContain(`attr ${canvasId} fps 60`);
    expect(cmds).toContain(`attr ${canvasId} render-mode webgpu`);
    const cmdLine = cmds.find((line) => line.startsWith(`attr ${canvasId} commands `));
    expect(cmdLine).toBeDefined();
    expect(cmdLine).toContain('"op":"circle"');
    fixture.destroy();
  });
});
