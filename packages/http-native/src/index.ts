export {
  detectNativeCallKind,
  HttpFeatureKind,
  NATIVE_HTTP_CONFIG,
  NativeHttpBackend,
  provideHttpClient,
  provideNativeHttpClient,
  resolveNativeHttpConfig,
  withFetch,
  withHttpCaching,
  withInterceptors,
  withInterceptorsFromDi,
  withJsonpSupport,
  withNativeHttpConfig,
  withNoXsrfProtection,
  withParallelBatching,
  withRequestsMadeViaParent,
  withXhr,
  withXsrfConfiguration,
} from './http-backend';
export {
  createNativeHttpResource,
  type NativeHttpResourceOptions,
  type NativeHttpResourceRef,
  type NativeResourceStatus,
} from './http-resource';
export {
  NativeWebSocketService,
  streamHttp,
  type NativeWebSocketConnection,
  type NativeWebSocketState,
} from './http-stream';
