import { bootstrapNativeApplication } from '@ng-desktop/platform';
import { WorkbenchApp } from './app/workbench.app';
import { workbenchConfig } from './app/workbench.config';

bootstrapNativeApplication(WorkbenchApp, workbenchConfig).catch((err: unknown) => {
  console.error('Failed to bootstrap NgDesktop Workbench:', err);
});
