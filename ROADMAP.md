# 🗺️ NgDesktop Engine (`ng-desktop-engine`) — Architectural Roadmap to 100% Angular Compatibility

This document defines the deep technical analysis and phased engineering roadmap required to run **100% of the Angular 22+ ecosystem** (`@angular/core`, `@angular/common`, `@angular/forms`, `@angular/router`, `@angular/common/http`, `@angular/animations`, and `@angular/cdk`) natively on **Linux (GTK4 / Libadwaita)**, and progressively on **Windows (WinUI 3)** and **macOS (AppKit)**.

---

## 📍 Current Status Snapshot (`v0.11.0`)

> **Final Learning Edition (`v0.11.0`):** This release concludes the active learning case study. See [**docs/ENGINEERING_JOURNAL.md**](./docs/ENGINEERING_JOURNAL.md) for architectural takeaways, ecosystem tradeoffs, and honest boundaries. Phases 24–25 below remain documented as intentional boundaries rather than active commitments.

**At a glance:** Final release **`v0.11.0`** (`Final Learning Edition — Safe Rust Refactor, Engine Performance, Security Hardening & Engineering Journal`) | **`29` native widget primitives + `<ng-anchor>` + `<ng-canvas>`** | **`4` showcase apps (`ng-linux-counter`, `ng-desktop-workbench`, `ng-canvas-studio`, `ng-enterprise-grid`)** | **`9` `@ng-desktop/*` npm packages + `5` prebuilt `@ng-desktop/engine-*` binaries** | **`149+` Rust unit + `207+` Rust integration tests (`>= 75%` CI gate) + `5` Vitest suites**

### Platform Maturity Matrix (`v0.11.0`)

| Area                   | Linux (`GTK4 / Libadwaita`)                                                                                                 | Windows (`Win32 / WinUI`)                                                                                                                               | macOS (`AppKit`)                                                                                                              |
| :--------------------- | :-------------------------------------------------------------------------------------------------------------------------- | :------------------------------------------------------------------------------------------------------------------------------------------------------ | :---------------------------------------------------------------------------------------------------------------------------- |
| **Embedded JS Engine** | Full Angular 22 Ivy runtime via `libjavascriptcoregtk-6.0.so.1` (`JscCApi`) + embedded `QuickJS-NG`                         | Full Angular 22 Ivy runtime & `NativeServerWorker` via embedded `QuickJS-NG` (`rquickjs` `0.15.0`)                                                      | Full Angular 22 Ivy runtime via `JavaScriptCore.framework` (`JscCApi`) + embedded `QuickJS-NG`                                |
| **Native UI & Layout** | 29 primitives + Fenwick `<ng-virtual-list>` / 2D `<ng-virtual-grid>` + `:hover`/`:focus`/CSS vars/`@media`/Emulated scoping | Live `user32.dll` window/control FFI + shared Flexbox/Grid/`@media` solver + Fenwick 2D virtualization & `SetTheme` scene state                         | Live Objective-C runtime FFI + shared Y-flipped Cocoa layout/`@media` solver + `NgAppKitEventTarget` & `SetTheme` scene state |
| **OS Services**        | `libsoup-3.0`, `libsqlite3.so.0`, `inotify`, `GNetworkMonitor` + `AdwStyleManager` theme sync                               | `winsqlite3.dll`, `winhttp.dll` probe, `FindFirstChangeNotificationW`, `GetUserDefaultLocaleName` / `wininet.dll`, `RegGetValueW` theme & Win32 portals | `libsqlite3.dylib`, `CFNetwork` probe, `kqueue` (`EVFILT_VNODE`), `CoreFoundation` locale/timezone, `AppKit` Cocoa portals    |
| **HMR IPC**            | Non-blocking Unix Domain Socket (`src/ipc/mod.rs` + `hmr-client.mjs`)                                                       | Non-blocking loopback TCP pointer file (`tcp://127.0.0.1:<port>` across `src/ipc/mod.rs` & `hmr-client.mjs`)                                            | Non-blocking Unix Domain Socket (`src/ipc/mod.rs` + `hmr-client.mjs`)                                                         |
| **Build & Release**    | Green 3-OS CI + real `.deb` compilation (`dpkg-deb`) + `AppImage`/`Flatpak` + npm/crates OIDC                               | Green 3-OS CI + real `.msix` compilation (`makeappx.exe`) + npm `@ng-desktop/engine-win32-x64-msvc`                                                     | Green 3-OS CI + real `.dmg` compilation (`hdiutil create`) + npm `@ng-desktop/engine-darwin-*`                                |

---

## 🧠 Deep Technical Gap Analysis: What Angular Needs Without a Browser

When `@angular/platform-browser` is removed, Angular's Ivy runtime still requires **seven foundational pillars** to operate at 100% parity:

### 1. Embedded JavaScript Engine + Unified Event Loop (`rquickjs` / V8 + `glib::MainContext`)

- **Why:** To execute real compiled Angular bundles (`main.js` output by `@angular/build:application`), the Rust binary must embed a spec-compliant ES2024+ JS engine (QuickJS-NG via `rquickjs` or V8 via `deno_core`).
- **Event Loop Unification:** Angular Zoneless change detection schedules UI refreshes via `queueMicrotask`, `Promise.then`, and `setTimeout` / `requestAnimationFrame`. The JS engine's job queue must be hooked directly into GTK4's `glib::MainContext` (`g_idle_add` / `g_timeout_add`), ensuring every microtask checkpoint flushes `RenderEngine::flush_frame()` on the main thread without race conditions.

### 2. Custom Angular Platform (`@ng-desktop/platform`) & `RendererFactory2`

- **Why:** Angular's component tree interacts with the host environment exclusively through `PlatformRef`, `RendererFactory2`, `Renderer2`, `Sanitizer`, `ErrorHandler`, and `ApplicationRef`.
- **What Must Be Implemented in TypeScript (`packages/platform-native`):**
  - `bootstrapNativeApplication(AppComponent, appConfig)`: Bootstraps Angular in **Zoneless mode** (`provideZonelessChangeDetection()`).
  - `NativeRendererFactory2` & `NativeRenderer2`: Implements all 19 methods of `Renderer2` (`createElement`, `createComment`, `createText`, `appendChild`, `insertBefore`, `removeChild`, `selectRootElement`, `parentNode`, `nextSibling`, `setAttribute`, `removeAttribute`, `addClass`, `removeClass`, `setStyle`, `removeStyle`, `setProperty`, `setValue`, `listen`) by calling the Rust FFI bridge (`globalThis.__NG_NATIVE__`) using generational `NodeId` handles.
  - **Anchor & Comment Nodes (`createComment` / `insertBefore`):** Essential for Angular's built-in control flow (`@if`, `@for`, `@switch`, `@defer`) and `<ng-container>` / `ViewContainerRef`, which rely on invisible anchor nodes in the scene graph to insert and remove dynamic views at exact child indices.

### 3. Complete Template Control Flow, Lifecycle, & Content Projection

- **Structural Directives & Control Flow (`@if`, `@for`, `@switch`, `@defer`):** Requires `insertBefore(parent, newChild, refChild)`, `removeChild(parent, oldChild)`, and virtual comment/anchor nodes in `Arena`.
- **Component Hierarchy & Content Projection (`<ng-content>`):** Nested custom components (`<app-header>`, `<app-card>`) must act as logical pass-through containers or `GtkBox` wrappers in the Rust scene graph while preserving multi-slot projection.
- **Lifecycle & Queries:** `ngOnInit`, `ngOnDestroy`, `afterNextRender`, `afterRenderEffect`, `viewChild()`, `viewChildren()`, `contentChild()`, and `ElementRef<NativeElementProxy>`.

### 4. Forms Ecosystem (`@angular/forms` + Signal Forms)

- **Why:** Angular `FormsModule` and `ReactiveFormsModule` (`FormControl`, `FormGroup`, `Validators`) do not depend on HTML `<input>` directly — they depend on **`ControlValueAccessor` (`CVA`)** directives.
- **What Must Be Implemented:**
  - Native input widgets in Rust/GTK4: `<ng-entry>` (`GtkEntry` / `GtkPasswordEntry`), `<ng-switch>` (`GtkSwitch`), `<ng-check>` (`GtkCheckButton`), `<ng-slider>` (`GtkScale`), `<ng-dropdown>` (`GtkDropDown`), `<ng-text-view>` (`GtkTextView`).
  - Default `ControlValueAccessor` directives in `@ng-desktop/forms` that listen to native GTK4 signals (`notify::text`, `notify::active`, `notify::selected`) and call `onChange` / `onTouched`.

### 5. Navigation & Multi-Window Routing (`@angular/router`)

- **Why:** `@angular/router` defaults to `BrowserPlatformLocation` (`window.location` / `history.pushState`).
- **What Must Be Implemented:**
  - `MemoryPlatformLocation` / `NativePlatformLocation`: An in-memory URL state machine backed by Rust so `RouterLink`, `<router-outlet>`, route guards (`canActivate`, `canDeactivate`), lazy-loaded routes (`loadComponent`, `loadChildren`), and `ActivatedRoute` signals work 100% unchanged.
  - Native Linux navigation integration with `AdwNavigationView` / `AdwNavigationSplitView` / `GtkStack` transitions.

### 6. Network, Storage, & System I/O (`@angular/common/http` + OS Bridges)

- **Why:** `HttpClient` delegates network calls to the abstract `HttpBackend` token (which in browsers uses `HttpXhrBackend` or `FetchBackend`).
- **What Must Be Implemented:**
  - `NativeHttpBackend` (or global `fetch` polyfill backed by Rust/libgio/curl): Enables `HttpClient`, `httpResource()`, `rxResource()`, and all functional `HttpInterceptorFn` pipelines to execute natively off the UI thread and resolve back onto the main loop.
  - **Linux Desktop Integration (Freedesktop / XDG Portals / DBus):** Native file chooser dialogs (`GtkFileDialog`), system notifications (`GNotification`), clipboard (`GdkClipboard`), system tray (StatusNotifierItem), dark/light theme reactivity (`AdwStyleManager`), and secure keyring storage (`libsecret`).

### 7. Layout, Styling, & Animation System

- **Layout:** Support full GTK4 layout attributes (`orientation`, `spacing`, `hexpand`, `vexpand`, `halign`, `valign`, `margin-*`) plus `GtkGrid`, `GtkPaned`, `GtkScrolledWindow`, `AdwHeaderBar`, `AdwToolbarView`, and `AdwClamp`.
- **Styling:** Full component-scoped CSS encapsulation (`ViewEncapsulation.Emulated` via `.nghost-*` / `.ngcontent-*` class rewriting into `GtkCssProvider`) and CSS custom properties (`--var`).
- **Animations:** Bridge `@angular/animations` and CSS transitions into GTK4's frame clock (`GdkFrameClock`) and native `AdwTimedAnimation` / `AdwSpringAnimation`.

---

## 📋 Phased Implementation Roadmap

### Phase 1: Core Engine Foundations & Native GTK4 MVP (Completed ✅)

- [x] Generational `Arena` with `NodeId { index, generation }` and runtime `BorrowState` (`Shared` / `Exclusive`) checker.
- [x] Frame-batched `CommandQueue` and OS-agnostic `RenderCommand` pipeline.
- [x] SOLID `PlatformBackend` trait + `AnyPlatformBackend` factory (`LinuxGtkBackend`, `WinUiBackend`, `MacOsAppKitBackend`, `HeadlessBackend`).
- [x] Isolated C FFI dynamic loader (`Gtk4Sys`) for `libgtk-4.so.1`, `libgobject-2.0.so.0`, `libgio-2.0.so.0`, and `libglib-2.0.so.0`.
- [x] Official Angular 21 workspace (`@angular/core`, `@angular/cli`, `oxfmt`, `oxlint`, `angular-eslint`, `vitest`).
- [x] Multi-resolution `.ico` parser (`WindowIconAsset`) + Freedesktop `hicolor` (`16x16`..`256x256`) & Wayland/KDE Plasma taskbar integration.
- [x] Declarative template compiler (`build-bundle.mjs`) supporting initial Signals (`signal()`, `.update()`, `.set()`) and `(click)` events.

### Phase 2: Scene Graph Completeness & Layout Primitives (Completed ✅)

- [x] **Scene Graph Anchor & Sibling Operations:** Add `Comment` / `Anchor` nodes, `insert_before(parent, new_child, ref_child)`, and `remove_child(parent, child)` to `Arena`, `WidgetKind`, `RenderCommand`, and `GtkLinuxBackend`.
- [x] **Attribute & Property Pipeline (`setAttribute` / `setProperty`):** Support layout attributes directly from Angular templates (`orientation="horizontal"`, `spacing="16"`, `hexpand="true"`, `vexpand="true"`, `halign="center"`, `valign="center"`, `margin="12"`).
- [x] **Expanded GTK4 / Libadwaita Container Catalog:**
  - [x] `<ng-header-bar>` (`GtkHeaderBar` / `AdwHeaderBar`)
  - [x] `<ng-scroll>` (`GtkScrolledWindow`)
  - [x] `<ng-grid>` (`GtkGrid`)
  - [x] `<ng-separator>` (`GtkSeparator`)

### Phase 3: Embedded JS Engine & Custom `@ng-desktop/platform` (Completed ✅)

- [x] **Decoupled JS Engine Architecture (`JsEngineBackend`):** Support both Apple/WebKit **JavaScriptCore (`JscEngine` via `libjavascriptcoregtk-6.0.so.1`)** with 4-tier JIT and portable **QuickJS (`QuickJsEngine`)**, selectable via `angular.json` (`"jsEngine": "jsc" | "quickjs"`).
- [x] **Bridge `glib::MainContext` + JS Microtask & Event Queue:** Wire `setTimeout`, `clearTimeout`, `queueMicrotask`, `console.*`, and live event closures (`__dispatchEvent`) in Rust so `provideZonelessChangeDetection()` runs natively.
- [x] **Create `@ng-desktop/platform` TypeScript Package (`packages/platform-native`):**
  - [x] Implement `NativeRendererFactory2` and `NativeRenderer2` (all 19 `Renderer2` methods) over `globalThis.__NG_NATIVE__`.
  - [x] Support Angular `@if`, `@for`, `@switch`, and `@defer` blocks using `insert_before` and comment/anchor nodes.
  - [x] Provide `provideNativePlatform()` and `bootstrapNativeApplication()`.

### Phase 4: Interactive Controls & `@angular/forms` Compatibility (Completed ✅)

- [x] **Native Input Widgets in `GtkLinuxBackend`:**
  - [x] `<ng-entry>` (`GtkEntry` with `changed` / `notify::text` signals)
  - [x] `<ng-switch>` (`GtkSwitch` with `state-set` / `notify::active` signals)
  - [x] `<ng-checkbox>` (`GtkCheckButton` with `toggled` signal)
  - [x] `<ng-slider>` (`GtkScale` with `value-changed` signal)
  - [x] `<ng-select>` (`GtkDropDown` with `notify::selected` signal)
- [x] **`@ng-desktop/forms` ControlValueAccessors (`packages/forms-native`):**
  - [x] Implement `NativeTextValueAccessor`, `NativeBooleanValueAccessor`, and `NativeNumberValueAccessor` for native widgets.
  - [x] Full compatibility with `FormsModule` (`[(ngModel)]`), `ReactiveFormsModule` (`formControl`, `formGroup`, `Validators`), and Angular Signal Forms.

### Phase 5: `@angular/router`, `@angular/common/http`, & Desktop OS APIs (Completed ✅)

- [x] **`@ng-desktop/router` (`NativePlatformLocation` — `packages/router-native`):**
  - [x] Support `<router-outlet>`, `routerLink`, route guards, resolvers, and lazy loading without `window.location`.
- [x] **`@ng-desktop/http` (`NativeHttpBackend` — `packages/http-native`):**
  - [x] Implement HTTP client bridge in Rust (`DesktopServices` & `__NG_NATIVE__.httpRequest`) feeding `HttpClient`, `HttpInterceptorFn`, and `httpResource()`.
- [x] **Linux Desktop System Services (`@ng-desktop/desktop` — `packages/desktop-native`):**
  - [x] Native File Dialogs (`openFileDialog` / `saveFileDialog`).
  - [x] Desktop Notifications (`notify`) & System Clipboard (`getClipboardText` / `setClipboardText`).
  - [x] System Dark/Light Theme Signal (`theme` WritableSignal) synchronized with `DesktopServices`.

### Phase 6: Packaging & Cross-Platform Native Backends (Windows & macOS) (Completed ✅)

- [x] **Angular 22 CLI Builder (`@ng-desktop/builders` — `packages/builders-native`):** `createNativeTargetConfig` and `executeNativeBuilder` integration with `ng build` / `pnpm run package:linux`.
- [x] **Linux Distribution Bundler (`src/packager/mod.rs`):** Generate self-contained `.deb` (`DEBIAN/control` + Freedesktop `.desktop`), `AppImage` (`AppRun`), and `Flatpak` (`.yml`) distribution artifacts with `hicolor` icon sets (`cargo run -- --package`).
- [x] **Windows Native Backend (`WinUiBackend`):** Stateful `NativeWinUiControl` scene tree (`Microsoft.UI.Xaml.*`) and command processor.
- [x] **macOS Native Backend (`MacOsAppKitBackend`):** Stateful `NativeAppKitView` scene tree (`NSWindow` / `NSStackView` / `NSTextField` / `NSButton`) and command processor.

### Phase 7: Post-Phase 6 Hardening, Modern AST Toolchain, & Real-Time IPC (Completed ✅)

- [x] **AST-Driven Compilation Pipeline (Zero Regex Parsing):**
  - [x] **TypeScript 6.0 AST:** Implemented `ast-metadata-extractor.mjs` using Rust-based `oxc-parser` (`parseSync`) to extract component metadata, signals, and updater methods directly from the syntax tree.
  - [x] **Angular Template AST:** Implemented `template-compiler.mjs` using `@angular/compiler`'s official `parseTemplate` AST, resolving control flow (`@if`), dynamic inputs, reactive text bindings, and events.
  - [x] **Native CSS AST:** Implemented `style-compiler.mjs` using `postcss` to parse standard CSS (`padding`, `gap`, `border-radius`, `font-size`, `font-weight`) into typed `StyleRule` definitions.
- [x] **Cross-Platform Retaining Scene State (`src/platforms/scene_state.rs`):**
  - [x] Extracted DRY `NativeSceneState` and `NativeSceneNode` shared between `WinUiBackend` and `MacOsAppKitBackend`, reducing adapter size by ~50% and supporting styles and window icons.
- [x] **Real-Time Unix Domain Socket HMR IPC (`src/ipc/mod.rs` & `hmr-client.mjs`):**
  - [x] Non-blocking IPC server in Rust handling `HmrMessage::Reload`, `HmrMessage::Eval`, and `HmrMessage::Ping` over local Unix domain sockets (`dist/<project>/hmr.sock`).
  - [x] Node.js IPC client pushing live `.ngb` bundles and evaluating JS closures directly in the running GTK4 window without file-polling latency or window restarts.
- [x] **Single Responsibility Principle (SRP) Modularization:**
  - [x] Split `src/engine/widget.rs` by extracting `src/engine/widget_attrs.rs`.
  - [x] Split `src/runtime/mod.rs` into `js_bridge.rs`, `reactivity.rs`, and `scene_exec.rs`.
- [x] **Angular 22 & TypeScript 6.0 Workspace Upgrade:**
  - [x] Upgraded root workspace and all packages to `@angular/*@22.2.5`, `@angular/build@22.2.6`, and `typescript@6.0.3`.
- [x] **Media, Meter, Feedback, & Responsive Flow Primitives:**
  - [x] Added `<ng-image>` (`GtkPicture`), `<ng-level-bar>` (`GtkLevelBar`), `<ng-flow>` (`GtkFlowBox`), `<ng-spinner>` (`GtkSpinner`), and `<ng-progress-bar>` (`GtkProgressBar` with indeterminate pulsing).
- [x] **Modular Angular Components & Content Projection:**
  - [x] Support nested custom components (`<app-pokemon-card>`, `<app-type-badge>`) with `<ng-content>` projection and collision-free `idState` generation across expansions.
- [x] **Live Pokédex Desktop Showcase (`PokedexController`):**
  - [x] Non-blocking worker-thread PokéAPI client (`src/desktop/pokedex.rs` & `src/desktop/pokedex_ui.rs`) with 500ms search debounce, `<ng-spinner>` loading feedback, and `JsRuntime::set_signal`.
- [x] **Comprehensive Automated Test Coverage:**
  - [x] 66 automated tests passing (25 Rust unit tests + 14 Rust E2E integration tests + 27 Angular Vitest tests).

### Phase 8: Advanced Layout Containers & Extended Primitives (Completed ✅)

- [x] **Priority Layout & Container Primitives:**
  - [x] `<ng-paned>` (`GtkPaned` / `Microsoft.UI.Xaml.Controls.SplitView` / `NSSplitView`): Resizable two-pane split container supporting `orientation` (`horizontal` | `vertical`), divider `position` (px), and start/end child slots.
  - [x] `<ng-stack>` (`GtkStack` / `Microsoft.UI.Xaml.Controls.NavigationView` / `NSTabView`): Multi-page view container supporting indexed named child views (`page_0`...), `visible-child` / `active-page` switching, and `transition` / `transition-type`.
  - [x] `<ng-expander>` (`GtkExpander` / `Microsoft.UI.Xaml.Controls.Expander` / `NSDisclosureButton`): Collapsible disclosure/accordion container supporting `label` / `title`, `expanded` / `open` state attribute, and `notify::expanded` signal emission.
- [x] **Extended Form & Adaptive Primitives:**
  - [x] `<ng-text-view>` (`GtkTextView` multi-line text editor with `editable`, `monospace`, and `NativeTextValueAccessor` support)
  - [x] `<ng-password-entry>` (`GtkPasswordEntry` with `show-peek-icon` / `peek` and `NativeTextValueAccessor` support)
  - [x] `<ng-spin-button>` (`GtkSpinButton` numeric stepper with `min`, `max`, `step`, `value`, and `NativeNumberValueAccessor` support)
  - [x] `<ng-search-entry>` (`GtkSearchEntry` with native search icon, `placeholder`, and `NativeTextValueAccessor` support)
  - [x] `<ng-clamp>` (`AdwClamp` responsive maximum-width container with `max-size` / `maximum-size`)
- [x] **Pokédex Master-Detail Split Upgrade (`examples/counter-app` & `PokedexController`):**
  - [x] Upgraded the showcase to use `<ng-clamp>`, `<ng-search-entry>`, `<ng-spin-button>`, `<ng-paned>` master-detail layout, collapsible `<ng-expander>` sections, and `<ng-text-view>` trainer notes.
- [x] **Automated Test Coverage:** 70 automated tests passing (27 Rust unit tests + 15 Rust E2E integration tests + 28 Angular Vitest tests).

---

### Phase 9: OS-Native HTTP/2, `@ng-desktop/builders` Toolchain, SQLite FFI, & Full Angular Platform Integration (Completed ✅)

- [x] **OS-Native HTTP/2 & `provideHttpClient` Parity (`@ng-desktop/http` + `src/desktop/http_native.rs`):**
  - [x] `libsoup-3.0.so.0` FFI session (`libsoup_sys.rs`) with persistent TLS/HTTP2 sockets, `http_codec.rs` JSON bridge separation (SRP), parallel HTTP/2 batch transfers, and `createNativeHttpResource()`.
  - [x] JSC C callbacks (`__NG_NATIVE_HOST_HTTP__`, `__NG_NATIVE_HOST_HTTP_CONFIG__`) wired to Angular `provideHttpClient(...)` (`withFetch`, `withInterceptors`, `withXsrfConfiguration`, `withHttpCaching`, `withParallelBatching`).
- [x] **Toolchain Extraction & Minimal `angular.json` Schema (`@ng-desktop/builders`):**
  - [x] Extracted all AST compilers, HMR client, and dev-server out of `examples/counter-app` into `packages/builders-native/`, leaving `examples/counter-app` as a pure Angular 22 project.
  - [x] Added `angular-native-schema.json`, `native-builder-schema.json`, and minimal `{ os, arch, cpu }` config derivation in `builder.ts` and `src/config/mod.rs`.
- [x] **Runtime Reactive Control Flow & Angular 22 Reactivity:**
  - [x] Implemented `.ngb` opcodes `bind_visible` and `bind_attr` across `parser.rs`, `reactivity.rs`, `bootstrap_js.rs`, `bridge.ts`, and `quickjs_engine.rs` for reactive `@if`/`@else`, `@switch`, `[visible]`, `[attr]`, and parent-child input/output forwarding.
  - [x] Migrated Angular Pipes, `@let`, `@for`/`@empty`, `@defer`/`@error`, `computed()`, `linkedSignal()`, `input()`, `model()`, `output()`, and `httpResource()`.
- [x] **Nivel 1 & Nivel 2 OS/Angular Integrations:**
  - [x] **SQLite3 FFI & Live Queries (`src/desktop/sqlite_sys.rs`, `@ng-desktop/desktop`):** `NativeSqliteDatabase` (`libsqlite3.so.0`, WAL mode) + Signal-based `NativeSqliteService.liveQuery()`.
  - [x] **OS Environment & Network Monitor (`src/desktop/system_env.rs`, `@ng-desktop/desktop`):** `GNetworkMonitor` (`NativeNetworkService`), `GLib` locale/timezone (`provideSystemLocale()`), disk image cache (`provideNativeImageLoader()`), `NativeTitleService` (`Title`), `NativeTitleStrategy` (`TitleStrategy`), `NativeStackRouteReuseStrategy` (`RouteReuseStrategy`), `NativeViewportScroller` (`ViewportScroller`), `NativeKeyEventsPlugin` (`EVENT_MANAGER_PLUGINS`), and `NativeSystemErrorHandler` (`ErrorHandler`).
- [x] **CI & Coverage:** Green GitHub Actions CI with Linux native shared libraries (`libgtk-4-1`, `libadwaita-1-0`, `libjavascriptcoregtk-6.0-1`, `libsoup-3.0-0`, `libsqlite3-0`) and 93 automated tests passing (38 Rust unit + 16 Rust integration + 39 Vitest).

---

### Phase 10 (Nivel 3): Multithreaded Compute Pool, Zero-Copy File System & Kernel Watcher (`inotify`), Native Drag & Drop, and Multi-Container Testing (Completed ✅)

- [x] **Multithreaded Rust Compute Pool (`src/desktop/compute_pool.rs` + `packages/desktop-native/src/compute-service.ts`):**
  - [x] Implemented `NativeComputePool` using `std::thread::scope` parallel worker chunks for off-UI-thread fuzzy filtering (`fuzzy_filter`, `fuzzy_filter_json`) and 64-bit FNV-1a hashing (`fnv1a_hex`), exposed via `DesktopServices` and `__NG_NATIVE__` (`computeFuzzyFilter`, `computeHash`).
  - [x] Implemented Angular `NativeComputeService` with `fuzzyFilter<T>()`, `fuzzyFilterStrings()`, and `hash()`.
- [x] **XDG File System, Atomic I/O & Kernel File Watcher (`src/desktop/fs_watcher.rs` + `packages/desktop-native/src/fs-service.ts`):**
  - [x] Implemented `NativeFsManager` with XDG base dir resolution (`XdgDirKind::{Config, Data, Cache}` + traversal protection), atomic file writes (`write_text_atomic` via `.tmp.<pid>` + `fs::rename`), and Linux `inotify` (`inotify_init1(IN_NONBLOCK)` + `inotify_add_watch` via `libc.so.6` dynamic FFI) with cross-platform `OsFileWatcherBackend` tracking (`LinuxInotify`, `WindowsReadDirectoryChanges`, `MacOsFsEvents`).
  - [x] Exposed `fsResolvePath`, `fsReadText`, `fsWriteText`, `fsWatchFile`, and `fsPollChangedFiles` on `NgNativeBridge` (`bridge.ts` + `bridge-fs-compute.ts` + `bootstrap_js.rs` + `quickjs_engine.rs`) and wrapped in Angular `NativeFileSystemService` (`resolveXdgPath`, `readText`, `writeText`, `readJson`, `writeJson`, `watchFile`, `watchJson`).
- [x] **Native Drag & Drop (`GtkDropTarget` + `NativeDropTargetDirective`) & Cross-Platform Parity:**
  - [x] Extracted `src/platforms/gtk4_controls.rs` from `gtk4_widgets.rs` (SRP) and completed all 27 widget mappings in `PlatformBackend::map_native_widget`.
  - [x] Synchronized `drop-target`, `scroll-to`, and `scroll-anchor` attributes + native event queues across `GtkLinuxBackend`, `WinUiBackend`, and `MacOsAppKitBackend` (`NativeSceneState`), and added explicit OS driver enums (`OsHttpPlatform`, `OsFileWatcherBackend`, `OsSqliteBackend`, `OsSystemEnvBackend`).
  - [x] Created `NativeDropTargetDirective` (`[ngNativeDropTarget]`, `fileDrop = output<string[]>()`) in `packages/desktop-native/src/drop-target.directive.ts` and wired `PokedexService` (`exportFavoritesToDisk`, `importFavoritesFromFile`, `filterCatalog`).
- [x] **Multi-Container & Xvfb CI Testing Infrastructure + Automated Multi-OS GitHub Releases:**
  - [x] Added `docker/Dockerfile.ubuntu-gtk4` (Ubuntu 24.04), `docker/Dockerfile.fedora-gtk4` (Fedora 41), `docker/Dockerfile.windows-wine` (Windows x86_64 `.exe` cross-compile + `wine64` execution), `docker/Dockerfile.macos-cross` (macOS Apple Silicon & Intel target checks), `docker/docker-compose.kvm-os.yml` (`dockurr/windows` & `dockurr/macos` KVM desktop VMs), and `scripts/test-containers.sh` (`pnpm run test:containers`).
  - [x] Added multi-OS distribution staging (`stage_windows_distribution`, `stage_macos_distribution`, `stage_all_distributions`) in `src/packager/mod.rs` (`pnpm run package:all`).
  - [x] Configured multi-OS CI matrix (`ubuntu-24.04`, `windows-latest`, `macos-latest`) in `.github/workflows/ci.yml` and automated GitHub Release generation (`ng-linux-counter-linux-x86_64-gtk4.tar.gz`, `ng-linux-counter-windows-x86_64-winui3.zip`, `ng-linux-counter-macos-arm64-appkit.tar.gz`, `SHA256SUMS.txt`) in `.github/workflows/release.yml`.
  - [x] Expanded automated coverage to **102 passing tests** (40 Rust unit + 19 Rust integration + 43 Vitest) with zero warnings across Linux, Windows, and macOS targets.

---

### Phase 11: Zero Hardcoded Literals, Nx + Least-Privilege Permissions, APF Libraries & Ecosystem Compatibility (Completed ✅)

- [x] **Workspace-Agnostic Configuration & Zero Hardcoded Literals (`src/config/mod.rs` + `packages/builders-native/src/workspace-resolver.mjs`):**
  - [x] Removed hardcoded `"ng-linux-counter"`, `"angular.json"`, and `"0.2.0"` defaults across `src/main.rs`, `src/desktop/mod.rs`, `src/platforms/gtk4_sys.rs`, `src/platforms/linux_gtk.rs`, `src/runtime/bootstrap_js.rs`, and `packages/builders-native/src/build-bundle.mjs`.
  - [x] Added transparent config resolution supporting **Angular CLI (`angular.json`)**, **Nx (`nx.json` / `project.json`)**, runtime manifests (`ng-desktop.runtime.json`), CLI flags (`--config`, `--project`, `--version`, `--output-path`, `--target-platform`), and `NG_DESKTOP_*` env vars.
- [x] **Static Build-Time Permission Analysis & Least-Privilege Sandboxing (`src/config/permissions.rs` + `packages/builders-native/src/permission-analyzer.mjs`):**
  - [x] Added AST static analyzer powered by `oxc-parser` to infer OS capabilities (`network`, `sqlite`, `filesystem:xdg`, `filesystem:dialogs`, `filesystem:drop`, `clipboard`, `notifications`, `compute-threads`) with `mode: 'auto' | 'strict'` and `allow`/`deny` overrides in `angular.json` / `project.json`.
  - [x] Removed unconditional Windows `<rescap:Capability Name="runFullTrust" />` and unrestricted host capabilities unless explicitly opted into (`fullSystemAccess: true`), emitting minimal Windows `AppxManifest.xml`, macOS `Entitlements.plist` (`com.apple.security.app-sandbox`), Linux `AppArmor` profiles, and Flatpak manifests alongside runtime enforcement in `DesktopServices`.
- [x] **Ecosystem Compatibility Bridges (`@ng-desktop/platform` + `docs/ECOSYSTEM_COMPATIBILITY.md`):**
  - [x] Extended `NativeElementNode` with WAI-ARIA/DOM attributes, focus tracking, `classList`, `contains()`, event listeners, and `getBoundingClientRect()` for `@angular/aria` and `@angular/cdk/a11y`.
  - [x] Added `NativeStorage` (`Storage` over SQLite), `NativeAriaAnnouncer` (`LiveAnnouncer`), `NativeDevToolsHook` (`__REDUX_DEVTOOLS_EXTENSION__`), `createNativeDocument()`, and `provideNativeEcosystemCompat()` for `@ngrx/signals`, `@ngrx/store`, `@ngrx/store-devtools`, and headless CDK/Aria libraries, plus documented `@angular/material` rendering gaps.
- [x] **Angular Package Format (`APF`) Build Pipeline, `ng-desktop` CLI & `ng add` Schematic (`pnpm run build:packages`):**
  - [x] Added `tsconfig.lib.json` (`compilationMode: "partial"`) and `scripts/build-packages.mjs` compiling all 6 `@ng-desktop/*` packages into `dist/packages/*` ESM + `.d.ts` APF bundles packed in `.github/workflows/release.yml`.
  - [x] Added `ng-desktop` CLI (`packages/builders-native/bin/ng-desktop.mjs`) and `ng add @ng-desktop/builders` schematic (`packages/builders-native/schematics/ng-add`) supporting both Angular CLI and Nx.

---

### Phase 12: Automated npm / `crates.io` Publishing & Prebuilt Native Binary Distribution (Completed ✅)

- [x] **Prebuilt Cross-Platform Rust Engine Binaries & Resolver (`packages/builders-native/src/resolve-engine-binary.mjs` + `scripts/build-engine-packages.mjs`):**
  - [x] Staged platform binary npm packages (`@ng-desktop/engine-linux-x64-gnu`, `@ng-desktop/engine-linux-arm64-gnu`, `@ng-desktop/engine-win32-x64-msvc`, `@ng-desktop/engine-darwin-arm64`, `@ng-desktop/engine-darwin-x64`) pinned in `optionalDependencies` of `@ng-desktop/builders`.
  - [x] Implemented `resolveEngineBinaryPath()` (`NG_DESKTOP_ENGINE_BIN` -> installed `@ng-desktop/engine-*` package -> local Cargo target -> `cargo run --` fallback) integrated across `dev-server.mjs`, `ng-desktop run`, `ng-desktop package`, and `builders.json` (`--noEmit` APF cross-OS `process.execPath` build fix).
- [x] **External `npm pack` Verification & Automated Publishing (`scripts/test-external-pack.mjs`, `Cargo.toml`, `.github/workflows/release.yml`):**
  - [x] Enriched `Cargo.toml` metadata for `crates.io` (`description`, `license`, `repository`, `documentation`, `keywords`, `categories`, scoped `include`) and APF npm manifests (`repository`, `publishConfig`, `README.md`, `LICENSE`).
  - [x] Added `pnpm run test:pack` verifying tarball contents and out-of-monorepo import execution of packed `@ng-desktop/builders` across **121 passing tests** (51 Vitest + 50 Rust unit + 20 Rust integration).
  - [x] Added `publish-npm` (tokenless OIDC Trusted Publishing `--provenance` inside `npm-publish` environment), `publish-crates` (`rust-lang/crates-io-auth-action@v1` inside `crates-publish` environment), SLSA artifact attestations (`actions/attest@v4`), and `scripts/bootstrap-npm-packages.mjs` (`pnpm run publish:bootstrap`).

---

### Phase 13 (`v0.4.0`): Full Ivy Runtime, Flexbox/Grid CSS, Scalable Events, Zero-`CUSTOM_ELEMENTS_SCHEMA` DX, Live Win32/AppKit FFI, Virtualized Lists, Popovers, `@ng-desktop/server`, & Consolidated Release Pipeline (Completed ✅)

- [x] **Full Ivy Runtime Bridge & `@ng-desktop/server` (`src/runtime/host_bridge.rs`, `src/runtime/server_worker.rs`, `packages/server-native`):** Added host bridge primitives for compiled Angular Ivy execution and an in-process worker supporting Analog/Nitro-style local server routes and event handlers.
- [x] **CSS Flexbox/Grid Translator (`packages/platform-native/src/css-style-parser.ts`, `packages/builders-native/src/style-compiler.mjs`):** Unified `formatParsedStyleExtensions` between the platform renderer and build compiler so `display: flex`, `display: grid`, `flex-direction`, `flex-wrap`, `gap`, `min-width`, `min-height`, and `border-radius` project directly onto `GtkFlowBox`, `GtkBox`, and `GtkGrid`.
- [x] **Scalable `EventMask`, Frame Coalescing & `(closeRequest)` / `(beforeunload)` Lifecycle (`src/engine/events.rs`, `src/platforms/gtk4_callbacks.rs`):** Added bitflag `EventMask`, `coalesce_frame_events`, lazy OS controller attachment (`click`, `contextmenu`, `motion`, `focus`, `keyboard`, `wheel`, `close-request`), scroll edge/position telemetry (`scrollTop`, `scrollBottom`, `scrollEdge`), and `(closeRequest)`/`(beforeunload)` hooks with `prevent-close` and `close-window`.
- [x] **Zero-`CUSTOM_ELEMENTS_SCHEMA` Angular DX (`packages/platform-native/src/native-directives.ts`, `native-renderer.ts`):** Added `NATIVE_UI_DIRECTIVES` and 1:1 `HTML_TO_NATIVE_TAG` mappings (`div` -> `ng-box`, `p`/`span`/`h1`..`h6` -> `ng-label`, `button` -> `ng-button`, `img` -> `ng-image`, `table` -> `ng-list`, `menu` -> `ng-popover`, `dialog` -> `ng-dialog`, etc.).
- [x] **Real `<router-outlet />`, Native `<ng-dialog>` & Multi-Window Lifecycle (`examples/counter-app`, `@ng-desktop/desktop`):** Migrated the showcase app to real `<router-outlet />` navigation (`CatalogRouteComponent`, `DetailRouteComponent` with `withComponentInputBinding`), added native `<ng-dialog>` (`AdwDialog` / `ContentDialog` / `NSPanel`) with `modal` and `transient-for`, added `confirmDialog` host service, and serialized GTK/Adwaita initialization with `OnceLock`.
- [x] **Live Windows Win32 & macOS AppKit FFI Drivers (`src/platforms/win32_sys.rs`, `src/platforms/appkit_sys.rs`):** Implemented dynamic `user32.dll`/`kernel32.dll` (`Win32Sys`) and Objective-C runtime (`AppKitSys`) live window/control realization with recursive `IsWindow` `HWND` cleanup, non-blocking event pumping, and headless CI guards across `windows-latest` and `macos-latest`.
- [x] **29 Primitives, `<ng-anchor>`, Virtualized Lists & Anchored Popovers (`src/engine/widget.rs`, `packages/platform-native/src/virtual-list.component.ts`):** Added `<ng-list>`/`<ng-table>` (`WidgetKind::ListView` with `GtkListBoxRow` wrapper handling), `<ng-popover>`/`<ng-menu>` (`WidgetKind::Popover`), and standalone `<ng-virtual-list>` (`NativeVirtualListComponent` + `computeVirtualSliceRange`).
- [x] **Generic Engine Decoupling, CI Packaging & Consolidated OIDC Release (`src/engine/default_icon.ico`, `tests/fixtures/sample-app/`, `.github/workflows/release.yml`):** Replaced showcase defaults with `resolve_primary_window()` and self-contained test fixtures, wired `build:packages` + `test:pack` into `.github/workflows/ci.yml`, and consolidated all 5 engine targets, 7 `@ng-desktop/*` packages, and `crates.io` publishing under OIDC Trusted Publishing + SLSA attestations across **195 passing tests** (`87` Vitest + `65` Rust unit + `43` Rust integration).

---

## 🔍 Remaining Architectural Gaps (`v0.7.0+`)

Following the completion of Phase 16 (`v0.6.0`) and Phase 17 (`v0.7.0`, GitHub Pages docs portal & automated TypeScript/Rust API reference), one focused engineering item remains for store distribution:

1. **Commercial Code-Signing & Store Submission Certificates:** Wire external Authenticode (`signtool.exe`) and Apple Developer ID notarization (`notarytool`) secrets into `release.yml` on top of the ad-hoc / `NG_DESKTOP_MACOS_IDENTITY` signing hooks.

---

## 🚀 Milestones & Roadmap

### Phase 14 (`v0.4.x`): Documentation Refresh, External-App Tutorial, Signal Forms & OIDC Release Bootstrap (Completed ✅)

- [x] **First-Class Angular Signal Forms (`@ng-desktop/forms` + `@ng-desktop/platform`):** Implemented `NativeTextFieldControl` (`FormValueControl<string>`), `NativeBooleanFieldControl` (`FormCheckboxControl`), and `NativeNumberFieldControl` (`FormValueControl<number>`) exported via `NATIVE_SIGNAL_FORM_DIRECTIVES` and `NATIVE_FORM_DIRECTIVES`, alongside `NativeNumericRangeDirective` ISP separation for strict `[formField]` type safety on boolean toggles.
- [x] **Refresh Core Repository Documentation & External Tutorial (`README.md`, `docs/GETTING_STARTED.md`, `packages/*/README.md`):** Brought docs in sync with `v0.4.x`, added the external Angular 22+ / Nx guide, and added npm READMEs to all 7 packages.
- [x] **Release & Bootstrap Hardening (`.github/workflows/release.yml`, `scripts/bootstrap-npm-packages.mjs`):** Added `@ng-desktop/server` to `bootstrap-npm-packages.mjs` (plus offline `npm pack --dry-run`), ordered `publish-npm` library-first with per-package error collection, and made `publish-crates` idempotent against existing crate versions.
- [x] **Initial Package Registration for OIDC:** Published `0.4.1` packages on npm and `ng-native-engine` on `crates.io` and bound Trusted Publishers for automated `release.yml` runs.

### Phase 15 (`v0.5.0`): Cross-Platform Runtime Parity — Windows & macOS (Completed ✅)

- [x] **Multi-OS ES2024+ JavaScript Engine (`PR #35`):** Wired Apple/WebKit `JavaScriptCore.framework` C API (`src/runtime/jsc_sys.rs`) on macOS, embedded `QuickJS-NG` (`rquickjs` `0.14.0` in `src/runtime/quickjs_engine.rs` & `WorkerJsVm` in `src/runtime/server_worker.rs`) for Windows and portable builds, and multi-OS SQLite loading (`winsqlite3.dll`, `libsqlite3.dylib`, `libsqlite3.so.0`).
- [x] **Shared Native Layout Engine & Full Win32 / AppKit Event Callbacks (`PR #36`):** Added shared Flexbox/Grid/Paned/Clamp solver (`src/platforms/layout_solver.rs`, parent-relative & Cocoa Y-flipped bounds, `source_tag` clamp parity) feeding `WinUiBackend` (`SetWindowPos`) and `MacOsAppKitBackend` (`setFrame:`), plus Win32 container `WM_COMMAND` routing and Cocoa `NgAppKitEventTarget` / `NSWindowDelegate` callbacks.
- [x] **Native OS Service Portals & Drivers (`PR #37`):** Added `OsDesktopPortalBackend` + Windows Registry `AppsUseLightTheme` detection (`src/desktop/os_portals.rs`), Windows & `CoreFoundation` locale/timezone/network probes (`src/desktop/system_env.rs`), macOS `kqueue` & Windows `FindFirstChangeNotificationW` watchers (`src/desktop/fs_watcher.rs`), and OS HTTP driver probes (`src/desktop/http_native.rs`).
- [x] **Cross-Platform HMR IPC (`PR #37`):** Added Windows loopback TCP pointer files (`tcp://127.0.0.1:<port>`) alongside Unix Domain Sockets in `src/ipc/mod.rs` and `packages/builders-native/src/hmr-client.mjs` across **211 automated tests**.

### Phase 16 (`v0.6.0`): High-Density UI, CSS Completeness & Real Multi-OS Installers (Completed ✅)

- [x] **Variable-Height & 2D Virtualization (`PR #40`):** Extended `<ng-virtual-list>` (`FenwickTree` prefix-sum index) with measured variable row heights and shipped `<ng-virtual-grid>` (`NativeVirtualGridComponent`, `computeVirtualGridRange`), upgrading Pokédex onto virtualized 2D catalog scrolling + local fuzzy search and removing redundant explicit `OnPush` decorators (Angular 22 default).
- [x] **Complete CSS & Animation Parity (`PR #41`):** Added `:hover`, `:focus`, `:active`, and `:disabled` pseudo-classes, CSS custom properties (`--var`/`var()`) with automatic light/dark `@media` synthesis, responsive `@media` (`prefers-color-scheme`, `min-width`, `max-width`), `opacity`, `transition`, `ViewEncapsulation.Emulated` scoping (`_ngcontent-*`, `_nghost-*`), reactive `RenderCommand::SetTheme`, and Pokédex theme toggle (`<Control>t`).
- [x] **Compiled Native Multi-OS Installers (`PR #39`, `PR #42`):** Upgraded `src/packager/` (`builders.rs`, `png.rs`), `ng-desktop`, 3-OS CI, and `release.yml` to compile real `.deb`, `AppImage`, `Flatpak`, `.msix`, and `.dmg` packages alongside retrospective engine hardening across **233 automated tests**.

### Phase 17 (`v0.7.0`): Official Interactive Documentation Website on GitHub Pages (Completed ✅)

1. **Pre-Phase 17 Retrospective Hardening & API Readiness (`PR #44`):**
   - [x] Tightened Rust safety/docs across `src/lib.rs`, `packager`, `engine`, `platforms`, and `runtime` (zero `clippy` and `rustdoc` warnings) alongside `@ng-desktop/*` Fenwick virtualization hoists, Signal Forms, reactive `httpResource`, JSDoc coverage, and Pokédex theme consistency.
2. **Angular 22 Interactive Docs Portal (`docs-site/` -> `dist/ng-desktop-docs`, `PR #45`):**
   - [x] Built the `ng-desktop-docs` Angular 22 application (`--base-href /ng-desktop-engine/`) featuring an interactive 29-primitive explorer, live `.ngb` template compiler playground backed by `@ng-desktop/platform`, system-first dark/light mode, `Ctrl+K` quick-search dialog, architecture guides, and Vitest specs.
3. **Automated TypeScript & Rust API Reference (`scripts/build-api-docs.mjs`, `PR #46`):**
   - [x] Bundled `@ng-desktop/*` TypeScript API reference (`/api-ts/` across all 7 packages), `cargo doc --no-deps` Rust engine documentation (`/api-rust/`), `.nojekyll`, and `404.html` SPA routing fallback into `dist/ng-desktop-docs/browser`.
4. **GitHub Pages Continuous Deployment (`.github/workflows/docs-pages.yml`):**
   - [x] Configured continuous build and deployment of `dist/ng-desktop-docs/browser` to `https://gaspar1992.github.io/ng-desktop-engine/` via `actions/configure-pages@v5`, `upload-pages-artifact@v3`, and `deploy-pages@v4`, with CI verification in `.github/workflows/ci.yml`.

### Phase 18 (`v0.7.0` / `v0.7.x+`): GPU-Accelerated Rendering Parity & Commercial Signing (GPU Parity Completed ✅ / Signing Pending 🎯)

Following our cross-OS rendering backend audit (`src/platforms/`):

| OS Backend                       | Current Rendering Path                        | GPU Status Today                                                                                  | Target Hardening & Phase 18 Enhancement                                                                                                                         |
| :------------------------------- | :-------------------------------------------- | :------------------------------------------------------------------------------------------------ | :-------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| **Linux (GTK4 / Libadwaita)**    | `AdwApplicationWindow` + GSK (`libgtk-4`)     | **GPU-accelerated by default** (`vulkan` / `ngl` / `gl`; CPU `cairo` in Xvfb headless)            | Declarative `gpu` / `gpuBackend` config (`angular.json` / `--gpu` / `NG_DESKTOP_GPU_BACKEND`) + startup GPU compositor telemetry (`v0.7.0` ✅).                 |
| **macOS (AppKit Cocoa)**         | `NSWindow` + `NSView` (`WindowServer`)        | **Layer-backed `CALayer` Metal compositing** (`setWantsLayer:YES` + `apply_layer_style`)          | `CALayer` GPU styling (`border-radius`, `opacity`, `border-width`, `overflow: hidden`) wired in `appkit_sys.rs` / `macos_appkit.rs` (`v0.7.0` ✅).              |
| **Windows (Win32 `user32.dll`)** | Classic GDI `HWND` (`STATIC`/`BUTTON`/`EDIT`) | **DWM-composited HWNDs** (`dwmapi.dll` dark mode, corner preference & system backdrop attributes) | Immediate DWM corner/backdrop/dark-mode hooks wired (`v0.7.0` ✅); full Direct2D + DirectComposition / WinUI 3 XAML Islands upgrade remains future (`v0.7.x+`). |

- [x] **Cross-OS GPU Backend Configuration (`PR #55`):** Added declarative `"gpu"` / `"gpuBackend"` configuration in `angular.json` / `AngularNativeConfig`, `--gpu` CLI flag, lock-free `AtomicU8` fallback, and startup GPU compositor telemetry across all backends.
- [x] **macOS `CALayer` & Core Animation Pipeline (`PR #55`):** Enabled `wantsLayer = YES` and live `CALayer` GPU styling (`border-radius`, `opacity`, `border-width`, `masksToBounds`) in `appkit_sys.rs` and `macos_appkit.rs`.
- [x] **Windows DWM Composition Hooks (`PR #55`):** Added `DWMWA_WINDOW_CORNER_PREFERENCE`, `DWMWA_SYSTEMBACKDROP_TYPE`, and `theme`/`dark-mode` live attributes in `win32_sys.rs` and `windows_winui.rs`.
- [x] **Architectural Pattern Consolidation (`PR #54`):** Unified `WidgetTag`, `RetainedSceneBackend<D: RetainedNativeDriver>` (`WinUiBackend` & `MacOsAppKitBackend`), `PlatformBackend` lifecycle methods, and `AnyJsEngine` worker dispatch.
- [ ] **Windows Direct2D / XAML Islands & Commercial Signing (`v0.8.x+`):** Upgrade child controls to Direct2D + DirectComposition / WinUI 3 XAML Islands and wire Authenticode (`signtool.exe`) and Apple Developer ID (`notarytool` + `stapler`) secrets into `.github/workflows/release.yml`.

---

### Phase 19 (`v0.8.0`): Desktop Workbench, Unified OS Push Events & Full-Stack Modularization (Released ✅)

- [x] **GtkGrid Reflow & Virtual Scroll Ergonomics (`PR #59`):** Fixed dynamic `GtkGrid` child reflow (`sync_grid_children` with `g_object_ref`/`g_object_unref`), added `clientWidth` to `scroll_metrics_json`, and queued `pendingLoadMore` in `PokedexService`.
- [x] **CI Actions & Tooling Sync (`PR #70`):** Consolidated Dependabot devDependencies (`@types/node`, `eslint`, `@typescript-eslint/*`, `oxlint`, `oxc-parser`) and upgraded `docs-pages.yml` and `docker-e2e.yml` GitHub Actions.
- [x] **Desktop Workbench Example (`PR #71`):** Built `examples/workbench-app` (`ng-desktop-workbench`) exercising multi-window (`<ng-window id="inspector_win">`), modal `<ng-dialog [transientFor]="'win'">` + `(closeRequest)`/`[preventClose]`, drag-and-drop (`ngNativeDropTarget`) + kernel FS watcher, 10,000-row variable-height `<ng-virtual-list>` (`FenwickOffsetTree`) + `NativeComputeService` fuzzy filtering, `<ng-popover>`, `<ng-stack>`, `<ng-slider>`, `<ng-dropdown>`, `<ng-checkbox>`, `<ng-password-entry>`, `<ng-progress-bar>`, HTML tags, `setAppMenu(..., { registerShortcuts: true })`, and `bindShortcut`.
- [x] **Multi-Project Dev Server, Native Bundling & Rust E2E (`PR #72`):** Added `--project`/`--config` flags to `dev-server.mjs`, `workbench:build:native` / `workbench:dev` scripts, `tests/test_workbench_e2e.rs` running the real compiled Angular Ivy Workbench bundle inside `ng-native-engine`, and Docker/3-OS CI wiring.
- [x] **Unified OS Push Events, GTK4 Polish & Full-Stack Modularization (`PR #73`, `v0.8.0`):** Decomposed `src/runtime/bootstrap_js.rs`, `src/runtime/host_bridge/`, `src/platforms/linux_gtk/`, `@ng-desktop/platform`, `@ng-desktop/desktop`, and `@ng-desktop/builders` into focused submodules; pushed kernel `fs-changed`, OS `theme-changed`, real OS `clipboard-changed`, `network-changed`, `display-changed` DPI, window `resize`/`focus`/`blur`, `keydown` shortcuts, and `menu-action`/`tray-action` into `@ng-desktop/desktop` with `.asReadonly()` signals and `DestroyRef` auto-cleanup.

---

### Phase 20 (`v0.9.0`): Fine-Grained Security, OS Keychain, Performance Patterns & Resource-Efficient Runtime (Released ✅)

- [x] **Scoped Capability Permissions (`PR #75`):** Upgraded binary permissions into host/port allowlists (`networkAllowHosts`) for HTTP/WebSockets and directory scopes (`fsAllowPaths`) for filesystem I/O.
- [x] **OS Keychain & Encrypted Storage (`PR #76` — `NativeSecureStorageService`):** Bound `libsecret` (`secret-tool` / KWallet) on Linux, `Keychain` (`security`) on macOS, and Windows Credential Manager / DPAPI with in-memory test/headless isolation.
- [x] **Event-Driven 0%-CPU Idle Loop (`PR #75` + `CondvarWaker`):** Replaced the fixed polling loop with an adaptive idle event loop + `CondvarWaker` immediate wakeup on async I/O/host events and dev-only HMR `stat()`.
- [x] **Streaming Network, WebSockets & Cancellation (`PR #77` + Bulkhead `IoWorkerPool::submit_stream`):** Added cooperative `AbortSignal` cancellation, isolated SSE/HTTP streams (`MAX_CONCURRENT_STREAMS = 32`), chunked streaming (`http_stream.rs`), and native RFC 6455 WebSockets (`websocket.rs`, `NativeWebSocketService`).
- [x] **Power, Battery, Multi-Monitor, Performance Patterns & CI Hardening (`PR #78`, `v0.9.0`):** Live `power-changed` push events, cross-OS `WakeLockManager` (`acquireWakeLock`), multi-monitor enumeration (`listMonitors`), off-screen `window-state.json` clamping, `CommandCodec` (`BinaryOpCodec`), GTK4 `fnv1a_64` CSS Flyweight guard, JS `nextTimerDueAt` + single-listener fast-path, TS `parseRuntimeStyles` Flyweight cache, Level-1 `platforms/` & `desktop/` reorganization, Rust `1.88` MSRV + `msrv-and-audit`, and `@ng-desktop/router` + CLI + codec tests.

---

### Phase 21 (`v0.10.0`): First-Class OS Desktop Integration & UX Parity (Released ✅)

- [x] **Physical OS System Tray & Native App Menu (`PR #81`):** Connected `traySetState` and `menuSetItems` to real OS widgets (`StatusNotifierItem` D-Bus / `NSStatusItem` & `NSMenu` / Win32 `Shell_NotifyIconW`) wired to `menu-action` / `tray-action`.
- [x] **FFI Native Clipboard (Text, Images, Files) & Outgoing Drag-and-Drop (`PR #82`):** Replaced subprocess clipboard helpers with direct `GdkClipboard`, `NSPasteboard`, and Win32 clipboard APIs (`CF_UNICODETEXT` / `CF_HDROP`), and added `startDrag()` + `NativeDragSourceDirective` (`[ngNativeDragSource]`).
- [x] **HTML-First Ergonomics (`PR #83` — `HtmlTagResolver` Registry & `RichTextFormatter` Strategy):** Dynamically upgrade `<input type="checkbox|range|password|search|number|switch">` and `<div>` (`display: grid` → `ng-grid`, `overflow: auto` → `ng-scroll`) in `NativeRenderer2` + `template-compiler.mjs`, and collapse inline `<strong>`/`<em>`/`<code>`/`<a>` inside `<p>`/`<span>` into Pango markup (`gtk_label_set_markup`).
- [x] **First-Party ESLint & Oxlint Native Rules (`PR #84`):** Shipped `@ng-desktop/builders/eslint` and `@ng-desktop/builders/oxlint` (`no-unsupported-html-tag`, `no-unsupported-html-attr`, `no-browser-only-globals`) backed by a shared capability contract so developers and AI agents get immediate IDE/CI diagnostics with exact `@ng-desktop/*` replacements.
- [x] **Single-Instance Lock, Deep Links & File Associations (`PR #87`):** Cross-OS single-instance IPC lock (`src/desktop/os/single_instance.rs`) forwarding secondary launches to the primary instance, `open-url`/`open-file`/`second-instance` events in `HostBridge` + `NativeDesktopService`, `provideNativeDeepLinkRouting` in `@ng-desktop/router`, and `urlSchemes`/`fileAssociations` manifest generation across `.desktop`, `Info.plist`, and `AppxManifest.xml`.
- [x] **Global OS Shortcuts, Rich Notifications & IME/Text Polish (`PR #88`):** Added system-wide `NativeGlobalShortcutController` + `registerGlobalShortcut()` / `onGlobalShortcut()`, actionable `NativeNotificationController` with button/inline-reply callbacks (`sendRichNotification()`, `onNotificationAction()`, `onNotificationClosed()`), `compositionstart`/`compositionupdate`/`compositionend` + `NativeImeCompositionTracker`, and bounded `NativeTextUndoStack`.

---

### Phase 22 (`v0.10.0`): `<ng-canvas>` 2D/3D GPU Surface Engine (Released ✅)

- [x] **Cross-OS 2D Vector Surface Primitive (`<ng-canvas>` — Slice 1):** Added `WidgetTag::Canvas`, shared `CanvasDrawCommand` / CSS color parser, real `GtkDrawingArea` + dynamic `libcairo.so.2` FFI rendering on Linux, `NSView` / `WinUI Canvas` mappings, `canvas-resize` structured events, `NativeCanvasContext2D` fluent builder, and granular `NgCanvas` directive.
- [x] **GPU 3D Surface, WGSL Command Buffer & Frame Pacer (Slice 2):** Standardized `CanvasSurfaceRegistry` / `Canvas2DPainter` / `NativeSurfaceHandle` / `CanvasGpuSurfaceBackend` contracts, added `GpuCommand` / `RetainedGpuSurfaceBackend` / `CanvasFramePacer` (`src/platforms/core/canvas_gpu.rs`), `NativeCanvasGpuContext` + `createNativeCanvasHostAdapter()` for `Three.js` / `angular-three`, and `[gpuCommands]` on `NgCanvas`.
- [x] **Hardware `wgpu` Swapchain Backend (`--features gpu-wgpu` — Slice 3):** Implemented `WgpuSurfaceBackend` over `CanvasGpuSurfaceBackend` + `NativeSurfaceHandle` (`GtkGLArea`/Wayland/X11, `CAMetalLayer`, `DXGI` + headless offscreen render target) behind an optional Cargo feature (`--features gpu-wgpu`) so default builds remain zero-bloat.

---

### Phase 23 (`v0.10.x`): Angular Web-to-Desktop Ecosystem Adapters (In Progress 🚧)

- [x] **Zero-Friction State & Async Data Parity:** Shipped `createNativeSqliteStateStore()` (`@ngrx/signals` SQLite persistence), `createNativeStoreMetaReducer()` (`@ngrx/store` + `NativeStorage`), and `connectTanStackQueryToNative()` (`@tanstack/angular-query` `onlineManager` + `focusManager` backed by `NativeNetworkService` and `NativeDesktopService`), plus documentation in `docs/ECOSYSTEM_COMPATIBILITY.md`.
- [x] **Enterprise Data Grid (`@ng-desktop/grid`) & TanStack Table Adapter:** Provide a virtualized multi-column native data table (sorting, pinning, column resize, inline editing, keyboard nav) built on `FenwickOffsetTree` with a clean migration guide from **AG Grid** / **TanStack Table**.
- [ ] **Familiar UI & Headless Accessibility (`@ng-desktop/ui` + Angular Aria):** Ship higher-level desktop presets (DataTable, CommandPalette, Tabs, Toast, SplitLayout) and bind `@angular/aria` / `cdk/a11y` focus-trap/listbox patterns to native primitives.
- [ ] **3D & Visualization Bridge (`angular-three` / `Three.js` / ECharts):** Provide a WebGL2/WebGPU surface adapter targeting `<ng-canvas>` so web Angular 3D/chart libraries render natively without a WebView.
- [ ] **Web-to-Native Migration Linter & Schematic:** Expand the first-party ESLint/Oxlint rules shipped in `PR #84` (`@ng-desktop/builders/eslint` & `@ng-desktop/builders/oxlint`) with automated `ng add` wiring, `ng build` diagnostic hints, and codemod schematics.
- [x] **First-Party App Testing Toolkit (`@ng-desktop/testing`):** Shipped `provideNativeTesting()`, `createNativeTestHarness()`, in-memory `NativeSceneTree` queries (`getByTag`/`getById`/`getByText`/`debugTree`), interaction helpers (`click`/`type`/`toggle`/`select`), and deterministic fakes (`FakeNativeFsService`, `FakeNativeSecureStorageService`, `FakeNativeDesktopService`, `FakeNativeHttpController`).

---

### Phase 24 (`v0.10.x`): Windows Direct2D/WinUI Parity & Unified CSS Compiler (Planned 🎯)

- [ ] **Windows Direct2D / WinUI 3 XAML Islands:** Upgrade child controls from classic GDI `HWND`s to modern hardware-composited controls with crisp HiDPI scaling.
- [ ] **Unified CSS Engine:** Consolidate CSS rule/layout/token parsing shared between `packages/platform-native/src/css-style-parser.ts` and `packages/builders-native/src/style-declarations.mjs` into one single source of truth.

---

### Phase 25 (`v1.0.0`): Accessibility, Commercial Signing, DevTools & Production Hardening (Target 🎯)

- [ ] **Native OS Accessibility (A11y):** Map `aria-label`, `role`, live regions, and `Tab` focus order to `AT-SPI` (Linux), `UI Automation` (Windows), and `NSAccessibility` (macOS).
- [ ] **Built-in Native DevTools & Crash Recovery:** Live `Arena` inspector overlay, frame-time profiler, structured crash reporter, and signed Auto-Updater over GitHub Releases.
- [ ] **Commercial Signing & Public Benchmarks:** Wire Authenticode (`signtool.exe`) and Apple Developer ID (`notarytool` + `stapler`) into `.github/workflows/release.yml`, publish reproducible RAM/startup/10k-scroll benchmarks, and freeze `v1.0.0` public APIs.
