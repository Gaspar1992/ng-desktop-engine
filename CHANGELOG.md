# Changelog

All notable changes and completed roadmap tasks for `ng-native-engine` are documented in this file.
This project adheres to [Conventional Commits](https://www.conventionalcommits.org/) and [Semantic Versioning](https://semver.org/).

## [Unreleased]

## [0.11.0] - 2026-12-22

### Final Learning Edition — Safe Rust Refactor, Engine Performance, Security Hardening & Engineering Journal (`v0.11.0`)

- **Safe Rust & MSRV 1.92 (`PR #114`, `PR #107`):** reduced Rust `unsafe` by 69.5% by migrating Linux/Windows/OS layers to `gtk4-rs`, `libadwaita`, and official Microsoft `windows` crates, upgraded `rquickjs` to `0.15.0`, and serialized live GTK4 unit tests.
- **Security hardening (`PR #115`, `PR #128`):** centralized `network_allow_hosts` enforcement in `NativeHttpEngine` and hardened key validation and keychain subprocess calls in `NativeSecureStorage`.
- **Engine & UI performance (`PR #119`, `PR #125`, `PR #128`):** added shared incremental `VirtualHeightStore`, reverse indexes for constant-time widget teardown, pre-sorted class-to-style index, dirty-flag gated layout solves with native bounds diffing, asynchronous RFC 6455 WebSocket handshakes, and parallel outbound HTTP batch execution.
- **Engineering Journal, accessibility & docs portal (`PR #116`, `PR #117`, `PR #118`, `PR #123`, `PR #126`):** published `docs/ENGINEERING_JOURNAL.md` and the `/blog` learning series, centralized accessible theme tokens and shared a11y primitives, redesigned the navbar with a grouped Reference dropdown, and fixed `docs-pages` GTK4/Libadwaita headers.
- **Final dependency maintenance (`PR #129`–`PR #135`):** consolidated final Rust (`windows` `0.101`, `notify` `9.0`) and dev-tooling (`oxlint`, `oxfmt`, `oxc-parser`, `postcss`, `@typescript-eslint/eslint-plugin`) updates to conclude the active learning case study cleanly.

## [0.10.0] - 2026-12-07

### Phase 21–23 OS Integration, `<ng-canvas>` GPU Surface, `@ng-desktop/testing`, `@ng-desktop/grid` & Angular 22 `@Service()` (`v0.10.0`)

- **Phase 21 OS integration & HTML-first DX (`PR #81`, `PR #82`, `PR #83`, `PR #84`, `PR #85`, `PR #87`, `PR #88`):** connect physical OS system tray & native app menu, FFI native clipboard & outgoing drag-and-drop (`[ngNativeDragSource]`), HTML-first tag morphing & rich-text formatting, `@ng-desktop/builders` ESLint/Oxlint rules (`no-unsupported-html-tag`, `no-unsupported-html-attr`, `no-browser-only-globals`), granular tree-shakeable `Ng*` widget directives, single-instance lock / deep links (`provideNativeDeepLinkRouting`) / file associations, global OS shortcuts, rich actionable notifications, and IME/undo helpers.
- **Phase 22 `<ng-canvas>` 2D/3D GPU surface engine (`PR #90`, `PR #91`, `PR #92`, `PR #93`):** add `<ng-canvas>` 2D vector surface & batched draw buffer (`NativeCanvasContext2D`), cross-OS surface contracts (`CanvasSurfaceRegistry`, `NativeSurfaceHandle`), GPU/WGSL command buffer, frame pacer (`CanvasFramePacer`), 3D host adapter (`createNativeCanvasHostAdapter`), and optional `wgpu` swapchain backend (`--features gpu-wgpu`).
- **Phase 23 ecosystem packages & showcase (`PR #94`, `PR #96`, `PR #97`, `PR #98`, `PR #101`):** ship `@ng-desktop/testing` (`provideNativeTesting`, `createNativeTestHarness`, `NativeSceneTree`, deterministic OS fakes), `@ng-desktop/grid` (`<ng-data-grid>` virtualized data grid + TanStack Table adapter), `@ngrx/signals` / `@ngrx/store` SQLite persistence & TanStack Query native adapters, and `examples/enterprise-grid-app` (`ng-enterprise-grid`) showcase.
- **Quality, architecture & Angular 22 DI (`PR #86`, `PR #89`, `PR #99`, `PR #100`, `PR #102`, `PR #103`):** add auto-generated `llms.txt` / `llms-full.txt` / `docs/ai-catalog.json`, expand TS & Rust unit test coverage above 90%, organize `@ng-desktop/platform`, `@ng-desktop/desktop`, and `@ng-desktop/builders` by domain, and migrate `@ng-desktop/*` services to Angular 22 `@Service()`.

## [0.9.0] - 2026-12-03

### Fine-Grained Security, Streaming, Performance Patterns, Repo Reorganization & CI Hardening (`v0.9.0`)

- **Phase 20 OS capabilities & wake-lock/multi-monitor parity (`PR #75`, `PR #76`, `PR #77`, `PR #78`):** add scoped `networkAllowHosts` / `fsAllowPaths` capability rules, OS keychain storage (`NativeSecureStorageService`), adaptive idle event loop, cooperative `AbortSignal` HTTP/SSE streaming & RFC 6455 WebSockets (`NativeWebSocketService`), live `power-changed` push events, cross-OS `WakeLockManager` (`acquireWakeLock`), multi-monitor enumeration (`listMonitors`), and off-screen `window-state.json` recovery (`clamp_window_geometry_to_monitors`).
- **Six performance & architecture patterns (`PR #78`):** isolate long-lived streams with Bulkhead `IoWorkerPool::submit_stream` (`MAX_CONCURRENT_STREAMS = 32`), add `CondvarWaker` (`EventLoopWaker`) + dev-only HMR `stat()`, introduce `CommandCodec` (`TextNgbCodec` / `BinaryOpCodec`), guard GTK4 CSS reloads with `fnv1a_64` Flyweight hashing, add `nextTimerDueAt` + single-listener fast-path dispatch in `ng_native_bootstrap.js`, and memoize `parseRuntimeStyles` with a bounded 512-entry Flyweight cache in `@ng-desktop/platform`.
- **Level-1 repository reorganization (`PR #78`):** organize `src/platforms/` into `core/`, `linux/`, `macos/`, `windows/` and `src/desktop/` into `net/`, `storage/`, `os/` with backwards-compatible re-exports; relocate `examples/counter-app` `tsconfig.{app,spec}.json`, add `rootDir: "."` + `pnpm run typecheck`, rename workspace to `ng-desktop-workspace`, and remove unused `prettier`.
- **CI/CD hardening & expanded test suites (`PR #78`):** bump Rust MSRV to `1.88` (Edition 2024 let-chains), deduplicate `cargo llvm-cov` and `docker-e2e.yml` (`ubuntu-gtk4` skipped on PRs), add `msrv-and-audit` (`cargo audit` + `pnpm audit --prod`), add pre-release tests/`test:pack`/binary `--version` smoke gates in `release.yml`, eliminate silent `jsc_runtime` skips via `preferred_runtime` (`jsc` -> `quickjs` fallback) + strict `NG_E2E_REQUIRE_FULL=1`, and add unit tests for `@ng-desktop/router`, `ng-desktop` CLI, `http_codec.rs`, and `BinaryOpCodec`.

## [0.8.0] - 2026-12-01

### Desktop Workbench, Unified OS Push Events & Full-Stack Modularization (`v0.8.0`)

- **GtkGrid reflow & virtual scroll (`PR #59`):** fix `GtkGrid` dynamic child reflow (`sync_grid_children` with `g_object_ref`/`g_object_unref`), emit `clientWidth` in `scroll_metrics_json`, and queue `pendingLoadMore` in `PokedexService`.
- **CI actions & devDependencies (`PR #70`):** consolidate Dependabot devDependency updates and upgrade `docs-pages.yml` and `docker-e2e.yml` actions.
- **Desktop Workbench (`PR #71`, `PR #72`, `PR #73`):** add `examples/workbench-app` (`ng-desktop-workbench`) exercising multi-window (`inspector_win` close-sync), modal `<ng-dialog>` close guards, drag-and-drop + XDG disk persistence (`New`, `Open...`, `Save As...`), 10k variable-height `<ng-virtual-list>`, `NativeComputeService` fuzzy search, `<ng-popover>`, `<ng-stack>` page switching, range/select/password widgets, multi-project `dev-server.mjs`, and `tests/test_workbench_e2e.rs` across Linux, Windows, macOS, and Docker E2E CI.
- **Unified OS-to-Angular push events & GTK4 polish (`PR #73`):** push kernel `fs-changed`, live OS `theme-changed` (`AdwStyleManager`), real OS `clipboard-changed` (`wl-copy`/`xclip`/`pbcopy`), live `network-changed` (`GNetworkMonitor`/`WinInet`), window `display-changed` DPI scale, `resize`/`focus`/`blur`, `keydown` shortcuts, and `menu-action`/`tray-action` via `HostBridge::drain_host_events` + `JsRuntime::tick()`, with `.asReadonly()` signals and `DestroyRef` auto-cleanup in `@ng-desktop/desktop`; fix GTK4 `GtkTextView` repaint invalidation, programmatic callback suppression, `display: flex` horizontal default, popover sibling ordering, and `GtkScrolledWindow` scroll-to adjustment reapply.
- **Rust, Angular & Builders modularization (`PR #73`, `v0.8.0`):** extract `ng_native_bootstrap.js` via `include_str!`; split `host_bridge/` (`mod.rs`, `io_pool.rs`, `net_and_data.rs`, `desktop_ui.rs`), `linux_gtk/` (`mod.rs`, `commands.rs`, `widget_factory.rs`, `hierarchy.rs`), `@ng-desktop/platform` (`bridge-types.ts`, `directives/*`, `renderer-events.ts`, `native-renderer-factory.ts`), `@ng-desktop/desktop` (`bridge-events.ts`, `desktop-types.ts`), and `@ng-desktop/builders` (`template-pipes.mjs`, `style-declarations.mjs`).

## [0.7.1] - 2026-11-26

### Developer Experience, JSON Schemas & Angular 22 Signal Directives (`v0.7.1`)

- **release workflow & docs alignment (`PR #57`):** specify `ng-linux-counter` for `ng build` in `.github/workflows/release.yml` and align `ROADMAP.md`, `docs/GETTING_STARTED.md`, and `docs-site` architecture guide with `v0.7.0`+.
- **builder JSON schemas (`@ng-desktop/builders`):** fix `packageFormats` (`msix`), add `gpu`, `appId`, `displayName`, `icon`, `iconSearchDir`, `window`, `server`, `hmr`, canonical `permissions.allow`/`deny` capability enums, and IDE `markdownDescription`/`examples`/`defaultSnippets` in `native-builder-schema.json`; remove monorepo-only `$ref` in `angular-native-schema.json`; add `runtime-manifest-schema.json` and `ng-add` `gpu` option.
- **ergonomic desktop & bootstrap APIs + Pokédex cleanup:** make `bootstrapNativeApplication` `PromiseLike`, add `[backdrop]`/`[theme]` to `NativeWindowDirective`, add `setAppMenu(..., { registerShortcuts: true })`, `bindShortcut(..., destroyRef?)`, and `provideNativeDesktop({ persistWindowGeometry: true })`, and simplify `examples/counter-app`.
- **100% Signal `input()` / `host` compliance:** migrate all remaining `@Input` setters in `NATIVE_UI_DIRECTIVES` (`native-directives.ts`) onto Signal `input()` + `bindSignalInputs` and move `@HostListener` in `docs-site/src/app/app.ts` to `host` metadata.

## [0.7.0] - 2026-11-26

### Coverage Shielding, Architectural Refactor & Phase 18 GPU/Composition (`v0.7.0`)

- **coverage gate, GPU docs & docs-site brand icon (`PR #53`):** align `docs-site` navbar `.brand-badge` with `favicon.svg`, document `NG_DESKTOP_GPU_BACKEND` in `README.md` + `docs-site`, add edge-case unit tests (`preview.rs`, `widget_attrs.rs`, `gtk4_styling.rs`, `http_native.rs`), and raise `cargo-llvm-cov --fail-under-lines` from `60` to `75` in `.github/workflows/ci.yml`.
- **architectural pattern consolidation (`PR #54`):** introduce canonical exhaustive `WidgetTag` enum (`src/platforms/widget_tag.rs`), extract `RetainedSceneBackend<D: RetainedNativeDriver>` (`src/platforms/retained_backend.rs`) using Bridge + Template Method across `WinUiBackend` and `MacOsAppKitBackend`, unify `PlatformBackend` lifecycle methods + `dispatch_backend!`, share `combine_eval_and_drain` across `JscEngine` and `QuickJsEngine`, and replace `WorkerJsVm` with `AnyJsEngine` in `server_worker.rs`.
- **Phase 18 GPU/composition parity (`PR #55`):** add declarative `gpu` / `gpuBackend` config in `AngularNativeConfig` + `--gpu` CLI flag + `gpuBackend` runtime manifest emission, lock-free `AtomicU8` `GpuRendererPreference` fallback, startup GPU compositor telemetry across all backends, macOS Core Animation `CALayer` GPU styling (`border-radius`, `opacity`, `border-width`, `overflow: hidden`), and Windows 11 DWM corner preference, system backdrop, and dark-mode attribute hooks.

## [0.6.0] - 2026-11-25

### Features, Virtualization, CSS Completeness & Real Installers (`v0.6.0`)

- **retrospective runtime, security & Pokédex modernization (`PR #39`):** unlock bundled `QuickJS-NG` + `NativeServerWorker` startup in `src/main.rs`, add lazy `QuickJsEngine` initialization, enforce XDG sandbox containment (`src/desktop/fs_watcher.rs`, `src/runtime/host_bridge.rs`), isolate `AppPermissions.network` + lock-free `JscSys` HTTP dispatch, switch `curl` mutations to `--data-raw`, fix UTF-8 byte framing & `http_codec` reuse (`src/ipc/mod.rs`), fix multi-class padding/spacing & live viewport/grid sizing (`layout_solver.rs`), and modernize `examples/counter-app` onto Angular 22 Signal Forms, single router ownership, and `<Control>f`.
- **variable-height Fenwick & 2D `<ng-virtual-grid>` (`PR #40`):** add `FenwickTree` prefix-sum index and `computeVirtualGridRange` in `@ng-desktop/platform`, export `<ng-virtual-grid>` (`NativeVirtualGridComponent`) with variable-height `<ng-virtual-list>`, migrate Pokédex catalog onto responsive 2D `<ng-virtual-grid>` + instant local fuzzy search, and remove redundant explicit `ChangeDetectionStrategy.OnPush` across Pokédex components (Angular 22 defaults to `OnPush`).
- **complete CSS engine, `ViewEncapsulation.Emulated` & reactive `SetTheme` (`PR #41`):** support `:hover`/`:focus`/`:active`/`:disabled`, CSS custom properties (`--var`/`var()`) with automatic light/dark `@media` synthesis, responsive `@media` (`prefers-color-scheme`, `min-width`, `max-width`), `opacity`, `transition`, and `_ngcontent-*`/`_nghost-*` scoping across `style-compiler.mjs`, `css-style-parser.ts`, and `NativeRenderer2`, alongside `RenderCommand::SetTheme`, 4-tier GTK4 CSS cascade + `AdwStyleManager`, and Pokédex theme switcher (`<Control>t`).
- **real compiled multi-OS installers (`PR #42`):** add `src/packager/builders.rs` + `src/packager/png.rs`, strict `--installer=<deb|appimage|flatpak|msix|dmg|auto|all>` & `--strict-installer` flags (`src/main.rs`, `ng-desktop`), Debian `Installed-Size` + permissions hardening, XSD-compliant `AppxManifest.xml` + pure-Rust icon fallbacks, macOS Hardened Runtime `codesign` + `hdiutil` `.dmg`, 3-OS CI installer validation, and GitHub Release installer publishing across **233 automated tests** (`101` Vitest across `17` suites, `86` Rust unit, `46` Rust integration across `8` suites).

## [0.5.0] - 2026-11-24

### Features & Multi-OS Runtime Parity (`v0.5.0`)

- **multi-OS ES2024+ JavaScript execution (`PR #35`):** implement zero-dependency portable Apple/WebKit `JavaScriptCore` C API loader (`src/runtime/jsc_sys.rs`) targeting `JavaScriptCore.framework` on macOS and `libjavascriptcoregtk-6.0.so.1` on Linux, and embed `QuickJS-NG` (`rquickjs` `0.14.0`) in `QuickJsEngine` (`src/runtime/quickjs_engine.rs`) + `WorkerJsVm` (`src/runtime/server_worker.rs`) with `FinalizationRegistry`/`WeakRef` shims and multi-OS SQLite shared library loading (`winsqlite3.dll`, `libsqlite3.dylib`, `libsqlite3.so.0`) so compiled Angular 22.3 Ivy bundles and `@ng-desktop/server` workers run natively across Linux, Windows 11, and macOS.
- **shared layout solver & Win32 / AppKit event callbacks (`PR #36`):** add shared Flexbox/Grid/Paned/Clamp layout solver (`src/platforms/layout_solver.rs`) with parent-relative and Cocoa bottom-up Y-flipped bounds (`compute_parent_relative_bounds`) and `NativeSceneNode::source_tag` clamp parity; wire `SetWindowPos`, container `NG_WIN32_CLASS_NAME` propagation, and `WM_COMMAND` translation in `WinUiBackend` (`win32_sys.rs`), alongside `setFrame:` positioning and `NgAppKitEventTarget` callbacks (`onControlAction:`, `controlTextDidChange:`, `textDidChange:`, `windowShouldClose:`, `windowDidResize:`) in `MacOsAppKitBackend` (`appkit_sys.rs`).
- **multi-OS desktop portals, kernel watchers & cross-platform HMR IPC (`PR #37`):** add `OsDesktopPortalBackend`, OS portal probing, and Windows Registry `AppsUseLightTheme` detection (`src/desktop/os_portals.rs`), Windows (`GetUserDefaultLocaleName`, `InternetGetConnectedState`) & macOS `CoreFoundation` locale/timezone probes (`src/desktop/system_env.rs`), macOS `kqueue` (`EVFILT_VNODE`) & Windows `FindFirstChangeNotificationW` watchers (`src/desktop/fs_watcher.rs`), OS HTTP driver probes (`src/desktop/http_native.rs`), and cross-platform HMR IPC (`src/ipc/mod.rs` + `packages/builders-native/src/hmr-client.mjs`) supporting loopback `tcp://127.0.0.1:<port>` pointer files on Windows alongside Unix domain sockets across **211 automated tests** (`91` Vitest + `74` Rust unit + `46` Rust integration).

## [0.4.1] - 2026-11-24

### Features & Improvements (`v0.4.1`)

- **first-class Angular 22 Signal Forms (`@ng-desktop/forms` + `@ng-desktop/platform`):** add `NativeTextFieldControl` (`FormValueControl<string>`), `NativeBooleanFieldControl` (`FormCheckboxControl`), `NativeNumberFieldControl` (`FormValueControl<number>`), shared `bindNativeSignalUiEffects()`, and `NATIVE_SIGNAL_FORM_DIRECTIVES` supporting `<ng-*>` widgets and mapped HTML controls (`<input>`, `<textarea>`, `<select>`) alongside classic `ControlValueAccessor` directives in `NATIVE_FORM_DIRECTIVES`; move `min`/`max`/`step` out of `NativeInputWidgetDirective` into `NativeNumericRangeDirective` to avoid `strictTemplates` conflicts on boolean toggles.
- **documentation & external onboarding:** add `docs/GETTING_STARTED.md` external Angular 22+ & Nx integration tutorial, per-package `README.md` pages bundled into all 7 `@ng-desktop/*` tarballs, and update `README.md`, `ROADMAP.md`, `CONTRIBUTING.md`, `SECURITY.md`, `SUPPORT.md`, and `docs/ECOSYSTEM_COMPATIBILITY.md`.
- **dependencies & CI:** upgrade workspace atomically to `@angular/*` `22.3.0`, `angular-eslint` / `@angular-eslint/*` `22.8.0`, and `vitest` `5.1.1`, and group Angular packages in `.github/dependabot.yml`.
- **release & OIDC publishing hardening:** include `@ng-desktop/server` in `scripts/bootstrap-npm-packages.mjs` (plus offline `npm pack --dry-run` checks), publish libraries before engine binaries in `.github/workflows/release.yml` with per-package failure tracking, add idempotent `crates.io` existence checks before `cargo publish`, and derive default version dynamically from `package.json` in `scripts/generate-release-notes.mjs`.

## [0.4.0] - 2026-11-22

### Features & Architecture (`v0.4.0`)

- **CSS Flexbox/Grid translator & unified extensions:** add `css-style-parser.ts` in `@ng-desktop/platform` and share `formatParsedStyleExtensions` with `@ng-desktop/builders` (`style-compiler.mjs`, `build-bundle.mjs`) so `display: flex`, `display: grid`, `flex-direction`, `flex-wrap`, `gap`, `min-width`, `min-height`, and `border-radius` project directly onto `GtkFlowBox`, `GtkBox`, and `GtkGrid` layout rules without browser CSS overhead.
- **scalable events & `(closeRequest)`/`(beforeunload)` lifecycle:** add bitflag `EventMask`, per-frame continuous-event coalescing (`coalesce_frame_events`), lazy OS event controller attachment (`click`, `contextmenu`, `motion`, `focus`, `keyboard`, `wheel`, `close-request`), scroll edge/position telemetry (`scrollTop`, `scrollBottom`, `scrollEdge`), and `(closeRequest)` / `(beforeunload)` hooks with `prevent-close` and `close-window` attributes across GTK4, Win32/WinUI, and AppKit.
- **zero-`CUSTOM_ELEMENTS_SCHEMA` Angular DX:** add `NATIVE_UI_DIRECTIVES` (`NativeElementDirective`, `NativeWindowDirective`, `NativeContainerDirective`, `NativeTextWidgetDirective`, `NativeMediaAndMeterDirective`, `NativeInputWidgetDirective`, `NativeListDirective`, `NativePopoverDirective`) and 1:1 `HTML_TO_NATIVE_TAG` mappings (`div` -> `ng-box`, `p`/`span`/`h1`..`h6` -> `ng-label`, `button` -> `ng-button`, `img` -> `ng-image`, `table` -> `ng-list`, `menu` -> `ng-popover`, `dialog` -> `ng-dialog`, etc.).
- **routing, dialogs & multi-window:** refactor `examples/counter-app` to real `<router-outlet />` navigation (`CatalogRouteComponent`, `DetailRouteComponent` with `withComponentInputBinding`); add native `<ng-dialog>` (`AdwDialog` / `ContentDialog` / `NSPanel`) with `modal`, `transient-for`, multi-window lifecycle, `confirmDialog` host service, and `OnceLock`-serialized `gtk_init_check`/`adw_init`.
- **live Windows Win32/WinUI & macOS AppKit drivers:** implement dynamic `user32.dll`/`kernel32.dll` (`Win32Sys`) and Objective-C runtime (`AppKitSys`) live window/control realization, recursive `HWND` cleanup (`IsWindow`), non-blocking event pumping, and CI/headless worker-thread safety guards, verified on `windows-latest` and `macos-latest` CI runners.
- **virtualized lists & anchored popovers:** add `WidgetKind::ListView` (`ng-list`/`ng-table` -> `GtkListBox` / `ListView` / `NSTableView`) with `GtkListBoxRow` wrapper handling, `WidgetKind::Popover` (`ng-popover`/`ng-menu` -> `GtkPopover` / `Flyout` / `NSPopover`) across 29 native primitives, and standalone `<ng-virtual-list>` (`NativeVirtualListComponent` + `computeVirtualSliceRange`) in `@ng-desktop/platform`.
- **CI packaging hardening:** wire `pnpm run build:packages` and `pnpm run test:pack` into `.github/workflows/ci.yml` to validate all 7 published `@ng-desktop/*` APF/esm tarballs continuously.

### Refactoring (Phase 1 — Decouple Generic Engine, Packages, Tests, and Release Pipeline from Showcase App)

- **engine & packages:** replace `/tmp/ng_native_pokedex` and `'ng-linux-counter'` defaults with app-scoped cache directories (`NativeSystemEnv::detect_for_app`, `resolveDefaultAppId()`), embed a self-contained neutral `src/engine/default_icon.ico` instead of referencing `examples/counter-app/public/favicon.ico` in `Cargo.toml`, add generic `<ng-window>` resolution via `JsRuntime::resolve_primary_window()`, remove the batch-mode `'btn'` simulation, guard the legacy `PokedexController` hook in `src/main.rs`, and remove the `standalone_pokedex.ngb` copy step from `packages/builders-native/src/build-bundle.mjs`.
- **tests, fixtures & ci/release:** add self-contained `tests/fixtures/sample-app/` fixtures so Rust unit/integration tests and TypeScript specs run without depending on `examples/counter-app` or Pokémon literals, and focus `.github/workflows/release.yml`, `scripts/generate-release-notes.mjs`, templates, and docs exclusively on `ng-desktop-engine` + `@ng-desktop/*` packages.

### Security & CI (Tokenless OIDC Trusted Publishing + SLSA Attestations)

- **release & publishing:** migrate `publish-npm` and `publish-crates` in `.github/workflows/release.yml` from long-lived `NPM_TOKEN` / `CARGO_REGISTRY_TOKEN` secrets to pure **OIDC Trusted Publishing** (`npm >= 11.5.1` without `registry-url`/`NODE_AUTH_TOKEN`, `rust-lang/crates-io-auth-action@v1`) scoped to protected `v*` / `main` GitHub Environments (`npm-publish`, `crates-publish`) and gated on `vars.NPM_TRUSTED_PUBLISHING` / `vars.CRATES_TRUSTED_PUBLISHING`; add Sigstore SLSA build provenance attestations (`actions/attest@v4`) for release binaries/tarballs and `scripts/bootstrap-npm-packages.mjs` (`pnpm run publish:bootstrap`) for one-time initial package creation on npmjs.org.

### Refactoring (npm Package Scope -> `@ng-desktop/*`)

- **packages & release:** rename the npm package scope across all 6 Angular libraries (`@ng-desktop/platform`, `@ng-desktop/forms`, `@ng-desktop/router`, `@ng-desktop/http`, `@ng-desktop/desktop`, `@ng-desktop/builders`) and all 5 prebuilt native engine packages (`@ng-desktop/engine-*`), updating builder/schematic identifiers (`@ng-desktop/builders:application`), AST permission analyzer (while preserving `@ng-native/http` as a backward-compatible import alias), `test:pack` assertions, release notes, and GitHub Release / npm publishing globs.

### Features (Phase 12 — Prebuilt Engine Binaries, External `npm pack` E2E & npm/`crates.io` Publishing)

- **prebuilt binaries (`@ng-native/builders`):** add `packages/builders-native/src/resolve-engine-binary.mjs` + `.d.mts` (`resolveEngineBinaryPath` & `ENGINE_BINARY_PACKAGES` mapping `linux-x64`, `linux-arm64`, `win32-x64`, `darwin-arm64`, `darwin-x64`) with env -> `optionalDependencies` -> local Cargo target -> `cargo run` resolution order; integrate into `dev-server.mjs` and `ng-desktop` CLI (`run` / `package`), add `builders.json`, and run `ngc.js`/`tsc` directly via `process.execPath` for seamless Windows/Linux/macOS APF builds.
- **publishing & e2e verification:** add `scripts/build-engine-packages.mjs` (`build:engine-packages`) and `scripts/test-external-pack.mjs` (`test:pack`) verifying tarball contents and out-of-repo execution; add `crates.io` metadata (`Cargo.toml` `0.3.0`), full npm `repository`/`publishConfig`/`README.md` metadata in `scripts/build-packages.mjs`, and `publish-npm` + `publish-crates` jobs to `.github/workflows/release.yml` across **121 automated tests** (51 Vitest + 50 Rust unit + 20 Rust integration).

### Features (Phase 11 — Workspace-Agnostic Config, Least-Privilege Permissions, Ecosystem Bridges & APF Packaging)

- **config & runtime:** eliminate hardcoded `"ng-linux-counter"`, `"angular.json"`, and `"0.2.0"` defaults across `src/config/mod.rs`, `src/main.rs`, `src/desktop/mod.rs`, `src/platforms/{gtk4_sys,linux_gtk,mod}.rs`, `src/runtime/{bootstrap_js,mod}.rs`, and `packages/builders-native/src/workspace-resolver.mjs`; add support for **Angular CLI (`angular.json`)**, **Nx (`project.json` / `nx.json`)**, `ng-desktop.runtime.json`, `--version`, `--permissions-report`, and `NG_DESKTOP_*` overrides.
- **security & permissions:** add build-time AST capability analysis (`packages/builders-native/src/permission-analyzer.mjs` via `oxc-parser`) + `src/config/permissions.rs` (`AppPermissions`) with `mode: 'auto' | 'strict'` and `allow`/`deny` overrides; enforce network, dialog, clipboard, and notification capabilities in `DesktopServices`; remove default Windows `runFullTrust` and unrestricted host capabilities in `src/packager/mod.rs`, emitting least-privilege `AppxManifest.xml`, macOS `Entitlements.plist` (`app-sandbox`), Linux `AppArmor` profiles, and Flatpak manifests.
- **ecosystem:** extend `NativeElementNode` with WAI-ARIA/DOM attributes, focus tracking, `classList`, `contains()`, and event listeners; add `NativeStorage`, `NativeAriaAnnouncer`, `NativeDevToolsHook`, `createNativeDocument()`, and `provideNativeEcosystemCompat()` in `@ng-native/platform`; publish compatibility & Material gap guide in `docs/ECOSYSTEM_COMPATIBILITY.md`.
- **packaging & cli:** add Angular Package Format (APF) partial-Ivy compiler pipeline (`tsconfig.lib.json`, `scripts/build-packages.mjs`, `pnpm run build:packages`), `ng-desktop` CLI (`packages/builders-native/bin/ng-desktop.mjs`), and `ng add @ng-native/builders` schematic (`packages/builders-native/schematics/ng-add`); update `.github/workflows/release.yml` to pack compiled APF bundles and least-privilege installers across **118 automated tests** (50 Rust unit + 20 Rust integration + 48 Vitest).

### Features & Governance (Security Policy, Third-Party Collaboration, & Automated Auditing)

- **governance & security:** add `SECURITY.md` (supported versions, 48h/7d SLAs, private vulnerability reporting, & Rust FFI/Arena threat model), `CONTRIBUTING.md` (SOLID, safe Rust, cross-OS parity & `>=22.0.0` Angular guidelines), `CODE_OF_CONDUCT.md` (Contributor Covenant v2.1), `SUPPORT.md`, and `LICENSE` (MIT).
- **github templates & automation:** add structured `.github/ISSUE_TEMPLATE/{config,bug_report,feature_request,platform_parity}.yml` forms, `.github/PULL_REQUEST_TEMPLATE.md`, `.github/CODEOWNERS`, and weekly `.github/dependabot.yml` updates for `cargo`, `npm`, and `github-actions`.

### Features (Phase 10 / Nivel 3 — Multithreaded Compute Pool, XDG & `inotify` Watcher, Native Drag & Drop, Cross-Platform Parity, & Multi-Container Testing)

- **compute & fs (Nivel 3):** add `src/desktop/compute_pool.rs` (`NativeComputePool` multithreaded fuzzy search + 64-bit FNV-1a hashing), `src/desktop/fs_watcher.rs` (`NativeFsManager` with XDG Base Directory traversal validation, atomic file writes, and non-blocking Linux `inotify` kernel watcher via `libc.so.6`), `packages/desktop-native/src/compute-service.ts` (`NativeComputeService`), `packages/desktop-native/src/fs-service.ts` (`NativeFileSystemService`), and `packages/desktop-native/src/drop-target.directive.ts` (`NativeDropTargetDirective`).
- **cross-platform & solid:** extract `src/platforms/gtk4_controls.rs` from `gtk4_widgets.rs` (SRP); map all 27 primitives in `PlatformBackend::map_native_widget`; synchronize `drop-target`, `scroll-to`, `scroll-anchor`, and native event queuing across `GtkLinuxBackend`, `WinUiBackend`, and `MacOsAppKitBackend` (`NativeSceneState`); add explicit OS service driver enums (`OsFileWatcherBackend`, `OsSqliteBackend`, `OsSystemEnvBackend`, `OsHttpPlatform`).
- **containers & ci:** add multi-container test harness (`docker/Dockerfile.ubuntu-gtk4`, `docker/Dockerfile.fedora-gtk4`, `docker/Dockerfile.windows-wine`, `docker/Dockerfile.macos-cross`, `docker/docker-compose.kvm-os.yml`, `scripts/test-containers.sh`), extend `src/packager/mod.rs` with Windows `WinUI 3` (`AppxManifest.xml`) and macOS `AppKit` (`.app/Contents/Info.plist`) distribution packagers (`--package-all`), run `ubuntu-24.04` + `windows-latest` + `macos-latest` matrix in `.github/workflows/ci.yml`, add automated multi-OS GitHub Release workflow (`.github/workflows/release.yml`), and expand test suite to **102 passing tests** (40 Rust unit + 19 Rust integration + 43 Vitest).

### Features (Phase 9 — OS-Native HTTP/2, `@ng-native/builders`, Reactive Control Flow, SQLite FFI, & Angular Platform Integration)

- **http:** add OS-native `libsoup-3.0` HTTP/2 transport (`src/desktop/libsoup_sys.rs`, `src/desktop/http_native.rs`, `src/desktop/http_codec.rs`), JSC FFI callbacks (`__NG_NATIVE_HOST_HTTP__`, `__NG_NATIVE_HOST_HTTP_CONFIG__`), `provideHttpClient(...)` Angular feature mapping + `createNativeHttpResource` in `@ng-native/http`, and parallel HTTP/2 batch transfers.
- **builders:** extract compiler toolchain (`ast-metadata-extractor`, `template-compiler`, `style-compiler`, `icon-compiler`, `build-bundle`, `dev-server`, `hmr-client`) from `examples/counter-app` into `@ng-native/builders`; add minimal OS/CPU `angular-native-schema.json` + `native-builder-schema.json`; migrate Angular pipes (`uppercase`, `lowercase`, `titlecase`, `number`, `currency`, `percent`, `slice`, `json`, `default`), control flow (`@let`, `@for`/`@empty`, `@switch`, `@defer`/`@error`), `computed()`, `linkedSignal()`, `input()`, `model()`, `output()`, `httpResource()`, and runtime `bind_visible`/`bind_attr` opcodes.
- **desktop & platform (Nivel 1 & Nivel 2):** add `libsqlite3.so.0` FFI engine (`src/desktop/sqlite_sys.rs`) + `NativeSqliteService` (`liveQuery`), `GNetworkMonitor` + `GLib` locale/timezone probe (`src/desktop/system_env.rs`) + `NativeNetworkService`, `provideNativeImageLoader` (`IMAGE_LOADER`), `NativeTitleService` (`Title`) + `NativeTitleStrategy` (`TitleStrategy`), `NativeStackRouteReuseStrategy` (`RouteReuseStrategy`), `NativeViewportScroller` (`ViewportScroller`), `NativeKeyEventsPlugin` (`EVENT_MANAGER_PLUGINS`), `provideSystemLocale` (`LOCALE_ID` + `DATE_PIPE_DEFAULT_TIMEZONE`), and `NativeSystemErrorHandler` (`ErrorHandler`).
- **pokedex & ci:** wire `PokedexService` (`examples/counter-app/src/app/pokedex.service.ts`) with SQLite favorites, native window titles, and HTTP batching; install Linux native shared libraries (`libgtk-4-1`, `libadwaita-1-0`, `libjavascriptcoregtk-6.0-1`, `libsoup-3.0-0`, `libsqlite3-0`) and Vitest in `.github/workflows/ci.yml`; expand test coverage to 93 tests (38 Rust unit + 16 Rust integration + 39 Vitest).

### Features (Phase 8 — Advanced Layout Containers, Extended Primitives, & Pokédex Split View)

- **widgets:** add `<ng-paned>` (`GtkPaned` / `SplitView` / `NSSplitView`), `<ng-stack>` (`GtkStack` / `NavigationView` / `NSTabView`), `<ng-expander>` (`GtkExpander` / `Expander` / `NSDisclosureButton`), `<ng-text-view>` (`GtkTextView` / `RichEditBox` / `NSTextView`), `<ng-password-entry>` (`GtkPasswordEntry` / `PasswordBox` / `NSSecureTextField`), `<ng-search-entry>` (`GtkSearchEntry` / `AutoSuggestBox` / `NSSearchField`), `<ng-spin-button>` (`GtkSpinButton` / `NumberBox` / `NSStepper`), and `<ng-clamp>` (`AdwClamp` / `Grid` / `NSBox`) across `WidgetKind`, `widget_attrs.rs`, `preview.rs`, `Gtk4Sys`, `GtkLinuxBackend`, `WinUiBackend`, and `MacOsAppKitBackend`.
- **forms:** extend `NativeTextValueAccessor` (`<ng-search-entry>`, `<ng-password-entry>`, `<ng-text-view>`) and `NativeNumberValueAccessor` (`<ng-spin-button>`) in `@ng-native/forms`.
- **pokedex:** upgrade `examples/counter-app` and `PokedexController` with `<ng-clamp>`, `<ng-search-entry>`, `<ng-spin-button>` ID stepper, `<ng-paned>` master-detail split layout, collapsible `<ng-expander>` panels, and `<ng-text-view>` trainer notes.
- **testing:** add unit, `@ng-native/forms`, cross-platform, and scene-graph/pipeline E2E tests for all 27 primitives, bringing total coverage to 70 automated tests (27 Rust unit tests + 15 Rust E2E tests + 28 Vitest tests).

### Features (Phase 7 — AST-Driven Toolchain, Real-Time Socket HMR, & SRP Hardening)

- **ipc:** create `src/ipc/mod.rs` implementing non-blocking Unix Domain Socket `HmrIpcServer` & `HmrIpcClient` with framed JSON messages (`HmrMessage::Reload`, `HmrMessage::Eval`, `HmrMessage::Ping`) and automatic cleanup of stale socket files.
- **hmr:** add `examples/counter-app/hmr-client.mjs` and wire live bundle push directly into `build-bundle.mjs` and `dev-server.mjs`, eliminating file-system polling race conditions during development.
- **compiler:** implement `ast-metadata-extractor.mjs` using Rust-based `oxc-parser` (`parseSync`) for TypeScript 6.0 AST extraction, `template-compiler.mjs` using `@angular/compiler`'s official `parseTemplate` AST, and `style-compiler.mjs` using `postcss` AST (zero regex parsing).
- **styles:** extend `StyleRule` and GTK4 CSS generator with `border-radius`, `font-size`, and `font-weight`, maintaining 100% backward compatibility with legacy 6-token style instructions.
- **platforms:** extract DRY cross-platform state machine `src/platforms/scene_state.rs` (`NativeSceneState` + `NativeSceneNode`) shared by `WinUiBackend` and `MacOsAppKitBackend`.
- **runtime:** refactor `src/runtime/mod.rs` into `js_bridge.rs` (JS eval & event routing), `reactivity.rs` (Signal propagation, text bindings & `set_signal`), and `scene_exec.rs` (scene instruction execution).
- **engine:** extract layout and interactive attribute mutators into `src/engine/widget_attrs.rs`.
- **widgets:** add `<ng-spinner>` (`GtkSpinner`), standalone `<ng-progress-bar>` (`GtkProgressBar` with fraction clamping and indeterminate pulsing), `<ng-image>` (`GtkPicture`), `<ng-level-bar>` (`GtkLevelBar`), and `<ng-flow>` (`GtkFlowBox`) across `WidgetKind`, `GtkLinuxBackend`, `WinUiBackend`, and `MacOsAppKitBackend`.
- **desktop:** implement live PokéAPI HTTP client (`src/desktop/pokedex.rs`) and async `PokedexController` (`src/desktop/pokedex_ui.rs`) with worker-thread HTTP requests, 500ms search debounce, `<ng-spinner>` loading indicator, and `JsRuntime::set_signal`.
- **compiler:** support modular Angular components with `<ng-content>` projection and shared `idState` counter in `template-compiler.mjs` (`template-compiler.d.mts` + `template-compiler.spec.ts`) so auto-generated node IDs never collide across nested component expansions.
- **testing:** split integration tests into 5 modular suites under `tests/` (`test_scene_graph.rs`, `test_pipeline_and_hmr.rs`, `test_forms_and_desktop.rs`, `test_js_engines.rs`, `test_cross_platform.rs`) and expand coverage to 66 automated tests (25 Rust unit tests + 14 Rust E2E tests + 27 Vitest tests).

### Features (Phase 6 — `@ng-native/builders`, Linux Distribution Packager, & Stateful Cross-Platform Backends)

- **packager:** add `src/packager/mod.rs` (`stage_linux_distribution`, `generate_debian_control`, `generate_desktop_entry`, `generate_appimage_apprun`, `generate_flatpak_manifest`) and `--package` CLI flag (`pnpm run package:linux`).
- **builders:** create `@ng-native/builders` (`packages/builders-native`) providing `createNativeTargetConfig` and `executeNativeBuilder` for Angular 22 CLI Architect integration.
- **platforms:** upgrade `WinUiBackend` (`NativeWinUiControl`) and `MacOsAppKitBackend` (`NativeAppKitView`) to maintain full stateful native widget trees and attributes.
- **compiler:** modularize `examples/counter-app/build-bundle.mjs` by extracting `examples/counter-app/icon-compiler.mjs` and adding Phase 4 interactive event mappings (`change` -> `toggled`, `valueChange` -> `value-changed`).

### Features (Angular 22 Upgrade & Post-Phase 5 Hardening)

- **angular:** upgrade workspace and all `@ng-native/*` packages (`platform`, `forms`, `router`, `http`, `desktop`) to **Angular 22 (`22.2.5`)**, `@angular/build` `22.2.6` (powered by Rust `rolldown` `1.2.16` + `oxc-parser` `0.156.0` + `vite` `8.3.5`), and `typescript` `6.0.3` (removing deprecated `baseUrl` in `tsconfig.json` for TS 6/7 compatibility).
- **runtime:** synchronize `DesktopServices` directly inside `JsRuntime` (`theme` & `clipboard` opcodes), extract `src/runtime/bootstrap_js.rs`, and extract GTK4 CSS/attribute styling into `src/platforms/gtk4_styling.rs` (`8d4aab9`).

### Features (Phase 5 — `@ng-native/router`, `@ng-native/http`, & `@ng-native/desktop`)

- **router:** create `@ng-native/router` (`packages/router-native`) implementing DOM-free `NativePlatformLocation` (in-memory URL/state history stack, `pushState`, `replaceState`, `back`, `forward`, `onPopState`) and `provideNativeRouter()`.
- **http:** create `@ng-native/http` (`packages/http-native`) implementing `NativeHttpBackend` and `provideNativeHttpClient()`, compatible with `HttpClient`, `withInterceptors()`, and `httpResource()`.
- **desktop:** create `src/desktop/mod.rs` (`DesktopServices`) and `@ng-native/desktop` (`packages/desktop-native`) providing `NativeDesktopService` with reactive `theme` Signal (`'dark' | 'light'`), clipboard access, desktop notifications, and file dialogs.
- **platforms:** extract GTK4 C signal trampolines into `src/platforms/gtk4_callbacks.rs`, extract `QuickJsEngine` into `src/runtime/quickjs_engine.rs`, and wire live GTK4 widget getters (`gtk_editable_get_text`, `gtk_switch_get_active`, `gtk_check_button_get_active`, `gtk_range_get_value`, `gtk_drop_down_get_selected`, `gtk_string_list_new`) into `GtkLinuxBackend` (`8e467a7`).

### Features (Phase 4 — Interactive Controls & `@ng-native/forms`)

- **widgets:** add `<ng-entry>` (`GtkEntry`), `<ng-switch>` (`GtkSwitch`), `<ng-checkbox>` (`GtkCheckButton`), `<ng-slider>` (`GtkScale`), and `<ng-select>` (`GtkDropDown`) across `WidgetKind`, `RenderEngine` preview, `Gtk4Sys`, `GtkLinuxBackend`, `WinUiBackend`, and `MacOsAppKitBackend`.
- **forms:** create `@ng-native/forms` (`packages/forms-native`) providing `NativeTextValueAccessor`, `NativeBooleanValueAccessor`, and `NativeNumberValueAccessor` (`ControlValueAccessor` directives) for two-way reactive and template-driven Angular forms over `NativeRenderer2`.
- **events:** support typed `EventPayload` (`None`, `Text`, `Bool`, `Int`) across `EventRegistry`, `JsRuntime`, and `JsEngineBackend` (`__dispatchEvent`).

### Features (Phase 3 — Pluggable JS Engines & `@ng-native/platform`)

- **runtime:** add hexagonal `JsEngineBackend` trait (`src/runtime/js_engine.rs`) with dual adapters: Apple/WebKit **JavaScriptCore (`JscEngine`)** via isolated dynamic FFI (`src/runtime/jsc_sys.rs`, `libjavascriptcoregtk-6.0.so.1` 4-tier JIT) and portable **QuickJS (`QuickJsEngine`)**, selectable via `angular.json` (`"jsEngine": "jsc" | "quickjs"`).
- **platform:** create `@ng-native/platform` (`packages/platform-native`) implementing `NativeRenderer2`, `NativeRendererFactory2`, `NativeElementNode`, `provideNativePlatform()`, and `bootstrapNativeApplication()`.

### Features (Phase 2 — Scene Graph Completeness & Layout Primitives)

- **engine:** add `Anchor` / `Comment` nodes, `insert_before`, `remove_child`, and `set_attribute` / `get_attribute` to `RenderEngine`, `WidgetKind`, and `RenderCommand`.
- **widgets:** expand cross-platform and GTK4 FFI catalog (`Gtk4Sys` & `GtkLinuxBackend`) with `<ng-header-bar>`, `<ng-scroll>`, `<ng-grid>`, and `<ng-separator>`.
- **architecture:** extract scene graph diagnostic preview into `src/engine/preview.rs` and decouple `.ngb` syntax parsing into `src/runtime/parser.rs` (`Instruction` IR).
- **dx:** emit HTML layout attributes automatically from `build-bundle.mjs`, auto-compile missing `.ngb` bundles on `cargo run`, and add unified `pnpm run check` / `pnpm run format:all` scripts.

---

## [0.1.0] - 2026-11-08

### Features

- **dev:** add state-preserving live Hot Reload (`JsRuntime::hot_reload`), non-blocking 60 FPS `mtime` watcher in the native GTK4 loop, `--watch` mode in `build-bundle.mjs`, and `pnpm run dev` (`examples/counter-app/dev-server.mjs`).
- **icons:** support multi-resolution Angular `favicon.ico` (`16x16`, `32x32`, `48x48`) in `WindowIconAsset`, generate Freedesktop `hicolor` PNG pyramid (`16x16`..`256x256`), and wire Wayland/KDE Plasma `app_id` (`g_set_prgname`) + `GtkIconTheme` taskbar integration (`0af3563`).
- **angular:** replace mock setup with an official **Angular 21** CLI workspace (`@angular/core` 21.2, `CUSTOM_ELEMENTS_SCHEMA`, `signal()`) and a declarative template/CSS/event compiler (`build-bundle.mjs`) (`974b95b`).
- **engine:** implement dynamic Linux GTK4 native window driver (`Gtk4Sys` loading `libgtk-4.so.1`, `libgobject-2.0.so.0`, `libgio-2.0.so.0`, `libglib-2.0.so.0`), real `GtkCssProvider` styling, and reactive Signal/event dispatch in `JsRuntime` (`d535518`).
- **core:** initialize `ng-native-engine` with Generational `Arena`, runtime `BorrowState` checker, `CommandQueue`, `StyleRegistry`, and cross-platform `PlatformBackend` adapters (`GtkLinuxBackend`, `WinUiBackend`, `MacOsAppKitBackend`, `HeadlessBackend`) (`3642561`).

### Tooling & CI

- **tooling:** configure `oxfmt`, `oxlint`, `eslint` with `angular-eslint` and `eslint-plugin-oxlint`, and `.vscode/settings.json` format-on-save (`02a915d`).
- **ci:** configure GitHub Actions (`ubuntu-24.04`, Node 24, `pnpm`, `oxfmt`, `oxlint`, `eslint`, `rustfmt`, `clippy`, and `cargo test` with `HeadlessBackend`) (`dc94445`).
