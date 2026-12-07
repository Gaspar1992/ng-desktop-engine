import { bootstrapNativeApplication } from '@ng-desktop/platform';
import { EnterpriseGridApp } from './app/enterprise-grid.app';
import { enterpriseGridConfig } from './app/enterprise-grid.config';

bootstrapNativeApplication(EnterpriseGridApp, enterpriseGridConfig).catch((err: unknown) => {
  console.error('Failed to bootstrap ng-enterprise-grid:', err);
});
