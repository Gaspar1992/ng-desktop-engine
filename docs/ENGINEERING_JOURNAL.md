# Engineering Journal: Building `ng-desktop-engine` as a Learning Case Study

`ng-desktop-engine` is an open systems-engineering and learning project investigating a single question: **can Angular 22+ Ivy drive 100% native OS widgets across Linux, Windows, and macOS through a safe Rust core—without shipping Chromium or embedding a WebView?**

This journal documents the ecosystem landscape, honest boundaries, and five core engineering lessons learned along the way. For the narrative series with code walkthroughs, visit the interactive [**Engineering Blog (`/blog`)**](https://gaspar1992.github.io/ng-desktop-engine/blog).

---

## Why This Project Exists

Most frontend engineers never need to cross the boundary between a reactive component framework and an operating system's native widget tree. Building a custom renderer from scratch forces you to confront problems that browsers normally hide:

- Managing memory lifetimes across an asynchronous JavaScript ↔ native boundary.
- Batching UI mutations per frame instead of mutating OS controls one property at a time.
- Parsing templates and stylesheets via ASTs rather than fragile regular expressions.
- Designing a hexagonal platform abstraction (`PlatformBackend`) over toolkits that disagree on layout, coordinates, and threading.

The goal of this repository is **not** to compete with Tauri or Electron as a drop-in production runtime, but to serve as a real, inspectable laboratory for those systems-level tradeoffs.

---

## Ecosystem Landscape & General Alternatives

Before committing to a native-widget architecture in production, compare how general (framework-agnostic or multi-language) engines solve cross-platform desktop UI:

| Approach                                              | Representative Projects                         | What It Optimizes For                                                                                    | Key Tradeoff vs. `ng-desktop-engine`                                                                                     |
| :---------------------------------------------------- | :---------------------------------------------- | :------------------------------------------------------------------------------------------------------- | :----------------------------------------------------------------------------------------------------------------------- |
| **Framework-agnostic + custom renderer (no WebView)** | **Lynx** (ByteDance)                            | High-performance core, real CSS, multi-framework support (React, Vue), mobile + desktop (macOS/Windows). | Uses its own renderer rather than 1:1 GTK4 / WinUI / AppKit widgets; Linux desktop is still early.                       |
| **Rust native engine + JS/TS bindings**               | **Slint**                                       | Mature, actively maintained desktop & embedded toolkit with JS/TS, Rust, C++, and Python bindings.       | Requires authoring UI in `.slint` DSL rather than reusing an existing web framework like Angular.                        |
| **JS/TS → native desktop widgets**                    | **NodeGUI** (Qt6), **libyue** (GTK/Cocoa/Win32) | Closest conceptual match in desktop without a WebView.                                                   | Niche ecosystems; NodeGUI targets Qt6 rather than GTK4/WinUI/AppKit directly, and **Proton Native** is largely inactive. |
| **Framework-agnostic → native widgets (mobile)**      | **NativeScript**                                | Runs Angular, Vue, React, Svelte, and Solid directly on real native controls.                            | Officially focused on **iOS and Android**, not multi-OS desktop.                                                         |
| **HTML/CSS native renderer in Rust (no JS)**          | **Dioxus Native (Blitz)**                       | Renders HTML/CSS natively using Taffy, Stylo, and WGPU/Vello with no WebView.                            | Eliminates JavaScript completely; apps are written in Rust.                                                              |
| **WebView / Chromium shells (industry default)**      | **Tauri**, **Neutralino**, **Electron**         | Framework-agnostic, full CSS/DOM compatibility, massive ecosystems across all 3 desktop OSs.             | Renders inside a system WebView or bundled Chromium instead of real native OS widgets.                                   |

**Why almost no one maps 1:1 native OS widgets across 3 desktop toolkits:** maintaining visual and behavioral parity across GTK4, WinUI 3, and AppKit quickly runs into the _lowest-common-denominator_ problem. That maintenance cost is why the industry overwhelmingly picks either **WebViews** (for full web standards) or **custom GPU renderers** (for pixel-perfect portability).

---

## What Works End-to-End vs. Known Boundaries

| Status                     | Area                    | Details                                                                                                                                                  |
| :------------------------- | :---------------------- | :------------------------------------------------------------------------------------------------------------------------------------------------------- |
| **Solid / End-to-End**     | Core Rust engine        | Generational `Arena` + `NodeId` handles, runtime `BorrowState`, frame-batched `RenderCommand` buffer, and `EventMask` coalescing.                        |
| **Solid / End-to-End**     | Linux desktop runtime   | Live GTK4 / Libadwaita backend driven by Angular 22 Ivy, embedded JSC / QuickJS-NG, native HTTP/SQLite/FS drivers, and Unix Domain Socket HMR.           |
| **Solid / End-to-End**     | Compiler & packages     | AST pipeline (`oxc-parser` + `@angular/compiler` + `postcss`), 9 `@ng-desktop/*` packages, and headless CI testing via `HeadlessBackend`.                |
| **Experimental / Partial** | Windows & macOS parity  | Live Win32/WinUI and AppKit FFI adapters exist with a shared Flexbox/Grid solver, but full widget polish and platform quirks lag behind Linux GTK4.      |
| **Structural Limit**       | Web CSS & widget parity | Native OS widgets only expose a subset of CSS layout, styling, and pseudo-states; complex web layouts cannot be projected 1:1 without a custom renderer. |

---

## Five Core Engineering Lessons

### 1. Never Give JavaScript Raw OS Pointers

Passing raw widget pointers across FFI invites use-after-free bugs the moment a reactive framework unmounts a component while an OS callback is in flight. `ng-desktop-engine` isolates every widget inside a **Generational Arena** (`index` + `generation`) and guards asynchronous event dispatch with a runtime **Borrow Checker** (`BorrowState::Shared(usize)` / `Exclusive`).

- Explore: [`src/engine/arena.rs`](../src/engine/arena.rs), [`src/engine/node.rs`](../src/engine/node.rs)

### 2. Batch Mutations Like a Game Engine, Coalesce Events Like a Browser

Calling into GTK4/Win32/AppKit synchronously on every signal update causes layout thrashing and redundant reflows. Recording OS-agnostic `RenderCommand` operations per tick and flushing them atomically—while coalescing noisy scroll and motion events via `EventMask`—keeps the UI thread predictable and testable via `HeadlessBackend`.

- Explore: [`src/engine/commands.rs`](../src/engine/commands.rs), [`src/engine/events.rs`](../src/engine/events.rs)

### 3. Use Real ASTs, Never Regex, for Templates and Styles

Regex-based template parsing breaks immediately on nested control flow (`@if`, `@for`, `@switch`, `@defer`), pipes, and scoped styles. Combining Rust-based `oxc-parser` for TypeScript metadata with official `@angular/compiler` `parseTemplate` and `postcss` eliminated an entire class of brittle edge cases.

- Explore: [`packages/builders-native/src/compiler/`](../packages/builders-native/src/compiler/)

### 4. Isolate Platform FFI Behind a Hexagonal Port

Keeping `RenderEngine<B: PlatformBackend>` generic over a trait—rather than leaking toolkit types into the scene graph—made it possible to add a deterministic `HeadlessBackend` for CI and progressively migrate raw Linux/Windows FFI layers toward safer official crates (`gtk4-rs`, `libadwaita`, `windows`).

- Explore: [`src/engine/mod.rs`](../src/engine/mod.rs), [`src/platforms/`](../src/platforms/)

### 5. Know When _Not_ to Build This for Production

Every hour spent translating a web layout rule onto three different native toolkits reinforces why WebView shells (Tauri) and custom GPU renderers (Slint, Flutter, Lynx) dominate real-world cross-platform apps. Building this engine sharpened our understanding of both worlds: native widget fidelity is fantastic when you embrace a single toolkit's conventions, and expensive the moment you try to abstract three of them behind web semantics.

---

## Suggested Reading Path

1. Start with [`src/engine/arena.rs`](../src/engine/arena.rs) and [`src/engine/commands.rs`](../src/engine/commands.rs) to understand the OS-agnostic core.
2. Inspect [`packages/platform-native/`](../packages/platform-native/) to see how Angular's `Renderer2` connects to the Rust bridge.
3. Read [`src/platforms/`](../src/platforms/) to compare how `GTK4`, `Win32/WinUI`, `AppKit`, and `HeadlessBackend` implement `PlatformBackend`.
4. Walk through the full 5-part series on the [Engineering Blog (`/blog`)](https://gaspar1992.github.io/ng-desktop-engine/blog).
