import { ApplicationConfig } from '@angular/core';
import { provideNativePlatform } from '@ng-desktop/platform';

export const canvasStudioConfig: ApplicationConfig = {
  providers: [provideNativePlatform()],
};
