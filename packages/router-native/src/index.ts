export {
  ActivatedRoute,
  NavigationEnd,
  Router,
  RouterLink,
  RouterLinkActive,
  RouterOutlet,
  withComponentInputBinding,
  type Routes,
} from '@angular/router';
export { NativePlatformLocation, provideNativeRouter } from './platform-location';
export {
  parseDeepLinkToRoutePath,
  provideNativeDeepLinkRouting,
  type NativeDeepLinkRoutingOptions,
} from './deep-link';
export {
  NATIVE_TITLE_PREFIX,
  NativeStackRouteReuseStrategy,
  NativeTitleStrategy,
  withNativeRouteReuse,
  withNativeTitleStrategy,
} from './route-strategies';
