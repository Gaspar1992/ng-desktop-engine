export {
  extractComponentMetadata,
  type ComponentDecoratorMeta,
  type ExtractedComponentMetadata,
  type MethodMutationMeta,
} from './compiler/ast-metadata-extractor.mjs';
export {
  ARCHITECT_BUILDER_SYMBOL,
  ARCHITECT_VERSION_SYMBOL,
  applicationBuilder,
  createArchitectBuilder,
  runNativeApplicationBuilder,
  type ArchitectBuilderContextLike,
  type ArchitectBuilderObject,
  type NativeApplicationBuilderOptions,
  type NativeApplicationBuilderOutput,
} from './builders/application-builder.mjs';
export {
  devServerBuilder,
  runNativeDevServerBuilder,
  type NativeDevServerBuilderOptions,
  type NativeDevServerBuilderOutput,
} from './builders/dev-server-builder.mjs';
export {
  compileBundle,
  emitNgbBundle,
  watchBundle,
  type CompileBundleOptions,
  type CompileBundleResult,
  type HmrDeltaSummary,
} from './compiler/build-bundle.mjs';
export {
  analyzeProjectPermissions,
  analyzeSourcePermissions,
  type NativeCapabilitiesObject,
  type PermissionAnalysisManifest,
  type PermissionEvidence,
  type PermissionPolicyMode,
  type PermissionsPolicyConfig,
} from './workspace/permission-analyzer.mjs';
export {
  resolveWorkspaceProject,
  type ResolvedWorkspaceProject,
  type ResolveWorkspaceOptions,
  type WorkspaceKind,
} from './workspace/workspace-resolver.mjs';
export {
  ENGINE_BINARY_PACKAGES,
  resolveEngineBinaryPath,
  type EngineBinaryPackageMeta,
  type EngineBinaryResolution,
  type EngineBinarySource,
  type ResolveEngineBinaryOptions,
} from './workspace/resolve-engine-binary.mjs';
export {
  createNativeTargetConfig,
  executeNativeBuilder,
  resolveNativeBuilderConfig,
  type LinuxPackageFormat,
  type NativeArchKind,
  type NativeBuilderOptions,
  type NativeBuilderResult,
  type NativeCpuProfile,
  type NativeJsEngineKind,
  type NativeOsKind,
  type NativePackageFormat,
  type NativePermissionsMode,
  type NativePermissionsOptions,
  type NativePlatformTarget,
  type ResolvedNativeBuilderConfig,
} from './builders/builder';
export {
  pingHmr,
  pushHmrEval,
  pushHmrReload,
  pushHmrServerReload,
  sendHmrMessage,
  type HmrClientResult,
} from './dev-server/hmr-client.mjs';
export { buildMultiResolutionIcons } from './compiler/icon-compiler.mjs';
export {
  emitStyleInstruction,
  extractCssVariables,
  formatStyleRuleExtensions,
  parseStylesCss,
  type SharedCssVariables,
  type StyleRuleIr,
} from './compiler/style-compiler.mjs';
export {
  applyPipeTransform,
  parseTemplateHtml,
  type ComponentDefinitionIr,
  type ReactiveBindingIr,
  type TemplateAstNode,
  type TemplateIdState,
} from './compiler/template-compiler.mjs';
export {
  compileServerBundle,
  discoverServerRoutes,
  type CompileServerBundleOptions,
  type DiscoveredServerRoute,
} from './compiler/server-compiler.mjs';
