import { ApplicationConfig } from '@angular/core';
import { provideNativeDesktop } from '@ng-desktop/desktop';

export const workbenchConfig: ApplicationConfig = {
  providers: [provideNativeDesktop({ persistWindowGeometry: true })],
};
