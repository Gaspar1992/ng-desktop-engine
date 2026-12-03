import { bootstrapNativeApplication } from '@ng-desktop/platform';
import { CanvasStudioApp } from './app/canvas-studio.app';
import { canvasStudioConfig } from './app/canvas-studio.config';

bootstrapNativeApplication(CanvasStudioApp, canvasStudioConfig).catch((err: unknown) => {
  console.error('Failed to bootstrap NgCanvas Studio:', err);
});
