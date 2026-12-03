import { Component, computed, signal } from '@angular/core';
import {
  createNativeCanvasHostAdapter,
  NgBox,
  NgButton,
  NgCanvas,
  NgHeaderBar,
  NgLabel,
  NgSeparator,
  NgSlider,
  NgWindow,
  type CanvasRenderMode,
} from '@ng-desktop/platform';
import { buildGpuShaderScene, buildVectorScene2D } from './canvas-studio.scenes';

@Component({
  selector: 'app-canvas-studio',
  standalone: true,
  imports: [NgWindow, NgHeaderBar, NgBox, NgLabel, NgButton, NgCanvas, NgSlider, NgSeparator],
  templateUrl: './canvas-studio.app.html',
})
export class CanvasStudioApp {
  readonly renderMode = signal<CanvasRenderMode>('2d');
  readonly theme = signal<'dark' | 'light'>('dark');
  readonly nodeCount = signal(8);
  readonly rotationDeg = signal(24);
  readonly phase = signal(0);
  readonly canvasWidth = signal(640);
  readonly canvasHeight = signal(360);
  readonly frameCount = signal(1);

  readonly hostAdapter = createNativeCanvasHostAdapter({
    width: 640,
    height: 360,
    devicePixelRatio: 1,
  });

  readonly vectorScene = computed(() =>
    buildVectorScene2D({
      width: this.canvasWidth(),
      height: this.canvasHeight(),
      nodeCount: this.nodeCount(),
      rotationDeg: this.rotationDeg(),
      theme: this.theme(),
    }),
  );

  readonly gpuScene = computed(() =>
    buildGpuShaderScene({
      width: this.canvasWidth(),
      height: this.canvasHeight(),
      phase: this.phase(),
      instanceCount: this.nodeCount(),
    }),
  );

  readonly statusText = computed(
    () =>
      `Mode: ${this.renderMode()} | Frame #${this.frameCount()} | Surface: ${this.canvasWidth()}x${this.canvasHeight()}`,
  );

  setRenderMode(mode: CanvasRenderMode): void {
    this.renderMode.set(mode);
  }

  toggleTheme(): void {
    this.theme.update((current) => (current === 'dark' ? 'light' : 'dark'));
  }

  stepFrame(): void {
    this.frameCount.update((f) => f + 1);
    this.rotationDeg.update((deg) => (deg + 15) % 360);
    this.phase.update((p) => Number((p + 0.25).toFixed(2)));
  }

  resetScene(): void {
    this.renderMode.set('2d');
    this.theme.set('dark');
    this.nodeCount.set(8);
    this.rotationDeg.set(24);
    this.phase.set(0);
    this.frameCount.set(1);
  }

  onNodeCountChange(ev: unknown): void {
    const val = Number((ev as { value?: unknown })?.value ?? 8);
    if (Number.isFinite(val)) {
      this.nodeCount.set(Math.max(3, Math.min(24, Math.round(val))));
    }
  }

  onRotationChange(ev: unknown): void {
    const val = Number((ev as { value?: unknown })?.value ?? 24);
    if (Number.isFinite(val)) {
      this.rotationDeg.set(Math.max(0, Math.min(360, Math.round(val))));
    }
  }

  onCanvasResize(ev: unknown): void {
    const detail = ev as { width?: unknown; height?: unknown };
    const width = Number(detail?.width ?? 0);
    const height = Number(detail?.height ?? 0);
    if (width > 0 && height > 0) {
      this.canvasWidth.set(width);
      this.canvasHeight.set(height);
      this.hostAdapter.resize(width, height);
    }
  }
}
