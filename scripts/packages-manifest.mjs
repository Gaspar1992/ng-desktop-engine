/**
 * Canonical ordered list of publishable `@ng-desktop/*` library packages.
 * Ordered so internal peer/runtime dependencies build and publish before consumers.
 */
export const LIBRARY_PACKAGES = [
  {
    dir: 'platform-native',
    name: '@ng-desktop/platform',
    slug: 'platform',
    publishPrefix: 'platform-',
    compiler: 'ngc',
  },
  {
    dir: 'forms-native',
    name: '@ng-desktop/forms',
    slug: 'forms',
    publishPrefix: 'forms-',
    compiler: 'ngc',
  },
  {
    dir: 'router-native',
    name: '@ng-desktop/router',
    slug: 'router',
    publishPrefix: 'router-',
    compiler: 'ngc',
  },
  {
    dir: 'http-native',
    name: '@ng-desktop/http',
    slug: 'http',
    publishPrefix: 'http-',
    compiler: 'ngc',
  },
  {
    dir: 'desktop-native',
    name: '@ng-desktop/desktop',
    slug: 'desktop',
    publishPrefix: 'desktop-',
    compiler: 'ngc',
  },
  {
    dir: 'server-native',
    name: '@ng-desktop/server',
    slug: 'server',
    publishPrefix: 'server-',
    compiler: 'tsc',
  },
  {
    dir: 'builders-native',
    name: '@ng-desktop/builders',
    slug: 'builders',
    publishPrefix: 'builders-',
    compiler: 'tsc',
  },
  {
    dir: 'testing-native',
    name: '@ng-desktop/testing',
    slug: 'testing',
    publishPrefix: 'testing-',
    compiler: 'ngc',
  },
  {
    dir: 'grid-native',
    name: '@ng-desktop/grid',
    slug: 'grid',
    publishPrefix: 'grid-',
    compiler: 'ngc',
  },
];
