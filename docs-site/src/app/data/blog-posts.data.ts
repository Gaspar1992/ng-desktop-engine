export type BlogCategory = 'Architecture' | 'Rust & FFI' | 'Compiler & IR' | 'Lessons Learned';

export interface BlogSection {
  readonly heading: string;
  readonly paragraphs: readonly string[];
  readonly codeLabel?: string;
  readonly code?: string;
  readonly callout?: string;
  readonly bullets?: readonly string[];
}

export interface BlogPost {
  readonly slug: string;
  readonly seriesOrder: number;
  readonly title: string;
  readonly subtitle: string;
  readonly date: string;
  readonly readingTime: string;
  readonly category: BlogCategory;
  readonly tags: readonly string[];
  readonly summary: string;
  readonly relatedModules: readonly string[];
  readonly sections: readonly BlogSection[];
}

export const BLOG_POSTS: readonly BlogPost[] = [
  {
    slug: 'why-i-built-an-angular-native-desktop-engine',
    seriesOrder: 1,
    title: 'Why I Built an Angular Native Desktop Engine (Without a WebView)',
    subtitle:
      'Framing ng-desktop-engine as an open learning laboratory—and comparing it honestly against Tauri, Electron, Lynx, Slint, NodeGUI, NativeScript, and Dioxus Blitz.',
    date: '2026-12-21',
    readingTime: '6 min read',
    category: 'Lessons Learned',
    tags: ['Angular 22', 'Rust', 'Cross-Platform', 'Case Study'],
    summary:
      'What happens when you replace @angular/platform-browser with GTK4, WinUI, and AppKit? Why I chose to frame this project around learning and architectural tradeoffs rather than competing with Tauri.',
    relatedModules: [
      'README.md',
      'docs/ENGINEERING_JOURNAL.md',
      'ROADMAP.md',
      'packages/platform-native',
    ],
    sections: [
      {
        heading: 'The question that started it all',
        paragraphs: [
          'Modern desktop tooling for web developers almost always falls into one of two camps: bundle Chromium (Electron) or embed the OS WebView (Tauri, Neutralino). Both are great engineering choices, but both leave a browser engine standing between your code and the operating system.',
          'I wanted to learn what lies underneath that abstraction by asking a simple question: can Angular 22 Ivy drive real native OS widgets—GTK4 / Libadwaita on Linux, Win32 / WinUI on Windows, and AppKit on macOS—through a Rust core with zero WebView?',
        ],
        callout:
          'This repository is an open learning and systems-engineering case study, not a claim that every team should abandon Tauri or Electron in production.',
      },
      {
        heading: 'How general (non-Angular) alternatives compare',
        paragraphs: [
          'Before writing a blog series about this engine, I surveyed the broader ecosystem of framework-agnostic and multi-language desktop UI solutions. Interestingly, almost none occupy the exact same niche of mapping an existing web framework 1:1 onto three native desktop widget toolkits.',
        ],
        bullets: [
          'Lynx (ByteDance): framework-agnostic core with real CSS and multi-framework support (React, Vue), but uses its own renderer instead of GTK4/WinUI/AppKit widgets.',
          'Slint: mature Rust GUI toolkit with JS/TS, C++, and Python bindings and no WebView, but asks you to write UI in the .slint DSL rather than Angular.',
          'NodeGUI (Qt6) and libyue (GTK/Cocoa/Win32): the closest desktop matches for JS driving native widgets, though both remain niche (and Proton Native is largely inactive).',
          'NativeScript: genuinely framework-agnostic over real native widgets, but focused officially on iOS and Android rather than multi-OS desktop.',
          'Dioxus Native (Blitz): renders HTML/CSS natively via Taffy, Stylo, and WGPU/Vello without a WebView, but drops JavaScript completely in favor of Rust.',
          'Tauri, Neutralino, and Electron: the pragmatic production standard—framework-agnostic across all three desktop OSs, powered by WebView or Chromium.',
        ],
      },
      {
        heading: 'Why documenting tradeoffs matters more than hype',
        paragraphs: [
          'Building ng-desktop-engine taught me more about memory safety, compiler design, event loops, and FFI than a dozen tutorial apps combined. Writing those lessons down openly—including the parts that are hard to maintain or intentionally limited—makes the project far more useful to both Angular and Rust engineers.',
          'In the next three posts of this series, we will walk through the safe JS-to-Rust boundary, the frame-batched command pipeline and AST compiler, and the reality of targeting three desktop widget toolkits from one hexagonal trait.',
        ],
      },
    ],
  },
  {
    slug: 'safe-js-rust-boundary-generational-arena',
    seriesOrder: 2,
    title: 'A Safe JS ↔ Rust Boundary with a Generational Arena',
    subtitle:
      'Why JavaScript must never hold raw OS widget pointers, and how NodeId generations plus a runtime BorrowState catch invalid mutations before they segfault.',
    date: '2026-12-21',
    readingTime: '7 min read',
    category: 'Rust & FFI',
    tags: ['Rust', 'Generational Arena', 'Memory Safety', 'FFI'],
    summary:
      'A deep dive into replacing raw C pointers with generational handles and enforcing Rust aliasing rules across asynchronous UI events.',
    relatedModules: [
      'src/engine/arena.rs',
      'src/engine/node.rs',
      'src/runtime/js_bridge.rs',
      'src/runtime/ng_native_bootstrap.js',
    ],
    sections: [
      {
        heading: 'The use-after-free trap in hybrid UI engines',
        paragraphs: [
          'In a browser, the DOM hides object lifetimes behind garbage collection. In a native widget engine, JavaScript calls into Rust while OS toolkits fire callbacks asynchronously—for example, a button click firing right as Angular tears down an @if branch.',
          'If JavaScript held raw C pointers to GtkWidget or HWND instances, a stale handle would immediately become a use-after-free vulnerability. Even wrapping pointers in Rc/Arc alone does not prevent re-entrant mutation bugs during event dispatch.',
        ],
      },
      {
        heading: 'Handles instead of pointers: NodeId { index, generation }',
        paragraphs: [
          'The core engine stores every semantic widget node in a Rust generational Arena. When a slot is freed and later reused for a new widget, its generation counter increments. Any stale handle still floating around in JavaScript fails cleanly with an error instead of touching the wrong widget.',
        ],
        codeLabel: 'Conceptual handle shape in src/engine/node.rs',
        code: `#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct NodeId {
  pub index: u32,
  pub generation: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BorrowState {
  Free,
  Shared(usize),
  Exclusive,
}`,
      },
      {
        heading: 'Runtime borrow checking across async UI events',
        paragraphs: [
          'BorrowState mirrors Rust aliasing rules at runtime across the JS boundary. While an event listener is actively borrowing a widget node, attempts to destroy or exclusively mutate that same node are blocked explicitly rather than corrupting toolkit state.',
          'This design also simplified testing: because the scene graph only manipulates typed NodeId handles, the entire arena invariant suite runs deterministically in unit tests without needing a display server.',
        ],
        bullets: [
          'Stale handles return typed EngineError values instead of crashing the process.',
          'Anchor / comment nodes live in the same arena so Angular @if, @for, and @switch have stable insertion points.',
          'Zero raw pointers ever cross into globalThis.__NG_NATIVE__.',
        ],
      },
    ],
  },
  {
    slug: 'command-queue-and-ast-compilation',
    seriesOrder: 3,
    title: 'Frame-Batched Command Queues & AST Compilation (No Regex)',
    subtitle:
      'Turning Angular 22 templates, signals, and scoped CSS into OS-agnostic RenderCommand batches using oxc-parser, @angular/compiler, and postcss.',
    date: '2026-12-21',
    readingTime: '8 min read',
    category: 'Compiler & IR',
    tags: ['Angular Compiler', 'oxc-parser', 'PostCSS', 'Render Loop'],
    summary:
      'How the build pipeline moved past brittle regex parsing and why batching mutations into a game-engine style command queue keeps native UI responsive.',
    relatedModules: [
      'src/engine/commands.rs',
      'src/engine/events.rs',
      'packages/builders-native/src/compiler/',
      'packages/platform-native/src/renderer/css-style-parser.ts',
    ],
    sections: [
      {
        heading: 'Why regex parsing breaks immediately',
        paragraphs: [
          'Early prototypes of any template compiler tempt you to reach for regular expressions. That works for a single <button> counter and collapses the moment a real Angular component uses nested @if/@else, @for/@empty, @switch, @let, pipes, or multiline expressions.',
          'Moving to real ASTs fixed an entire class of edge cases overnight: Rust-based oxc-parser extracts TypeScript metadata (signals, computed, input, model, output), the official @angular/compiler parseTemplate compiles template syntax, and postcss projects supported CSS properties into native style rules.',
        ],
      },
      {
        heading: 'Batching mutations like a game engine',
        paragraphs: [
          'During an Angular zoneless change-detection tick, dozens of attribute, text, and child operations can fire back to back. Calling into GTK4 or Win32 synchronously on every single call causes unnecessary layout passes.',
          'Instead, mutations append OS-agnostic RenderCommand instructions to a frame buffer and flush atomically once per tick. On the input side, EventMask lazily attaches OS event controllers only when a listener is registered, and continuous streams like scroll or motion are coalesced per frame.',
        ],
        codeLabel: 'Simplified per-frame pipeline',
        code: `Angular Signal Update
  -> NativeRenderer2 emits RenderCommand ops
  -> CommandQueue buffers mutations for the current tick
  -> RenderEngine::flush_frame() dispatches to PlatformBackend
  -> EventMask coalesces scroll/motion back into JS microtasks`,
      },
      {
        heading: 'Deterministic testing via HeadlessBackend',
        paragraphs: [
          'One unexpected bonus of the command-queue architecture is testability. Swapping in HeadlessBackend lets CI record every emitted RenderCommand batch in memory and assert exact scene-graph updates across Linux, Windows, and macOS without spinning up a window manager.',
        ],
      },
    ],
  },
  {
    slug: 'native-widgets-across-three-operating-systems',
    seriesOrder: 4,
    title: 'Native Widgets Across GTK4, WinUI, and AppKit: What I Learned',
    subtitle:
      'Designing a hexagonal PlatformBackend trait, migrating raw FFI toward safe Rust crates, and confronting the lowest-common-denominator problem.',
    date: '2026-12-21',
    readingTime: '7 min read',
    category: 'Architecture',
    tags: ['GTK4', 'WinUI', 'AppKit', 'Hexagonal Architecture'],
    summary:
      'Practical lessons from abstracting three very different OS toolkits behind one Rust trait—and why industry frameworks usually choose WebViews or custom GPU renderers.',
    relatedModules: [
      'src/engine/mod.rs',
      'src/platforms/mod.rs',
      'src/platforms/core/layout_solver.rs',
      'src/platforms/linux/',
      'src/platforms/windows/',
      'src/platforms/macos/',
    ],
    sections: [
      {
        heading: 'Hexagonal boundaries keep the core clean',
        paragraphs: [
          'The single best architectural decision in ng-desktop-engine was making RenderEngine<B: PlatformBackend> completely ignorant of concrete OS toolkits. Linux (GTK4 / Libadwaita), Windows (Win32 / WinUI), macOS (Cocoa / AppKit), and HeadlessBackend all sit behind the same trait boundary.',
          'When we later migrated the Linux GTK4 layer and Windows Win32 modules away from hand-rolled C FFI toward safer official Rust crates (gtk4-rs, libadwaita, windows), the core scene graph and Angular packages barely had to change.',
        ],
      },
      {
        heading: 'Where the three toolkits disagree',
        paragraphs: [
          'Abstracting three native toolkits quickly exposes subtle mismatches that browsers normally erase for you:',
        ],
        bullets: [
          'Coordinate systems: AppKit defaults to a bottom-left origin, requiring Y-flipped layout positioning relative to GTK4 and Win32.',
          'Layout semantics: Flexbox and CSS Grid do not map 1:1 to native container widgets, which motivated a shared Rust layout_solver.rs for non-GTK backends.',
          'Styling & theming: Pseudo-states, CSS variables, and border radii behave differently across GTK CSS, WinUI styles, and AppKit layers.',
          'Event routing: Signals (GObject), window messages (WM_COMMAND), and Objective-C delegates each demand a different trampoline design.',
        ],
      },
      {
        heading: 'The real takeaway',
        paragraphs: [
          'If you want an app to look and behave identically across platforms with arbitrary CSS, a WebView (Tauri) or a custom GPU renderer (Slint, Flutter, Lynx) will almost always beat a 1:1 native widget bridge on maintenance cost.',
          'Still, as a learning journey, building the bridge yourself is unbeatable. It demystifies how browsers, game engines, and GUI toolkits actually work beneath the framework layer—and gives you sharper architectural instincts when choosing tools for production.',
        ],
        callout:
          'Start exploring the code in src/engine/arena.rs, then follow the trait boundary into src/platforms/ to see every backend side by side.',
      },
    ],
  },
  {
    slug: 'closing-the-experiment-v0-11-0-final-learning-edition',
    seriesOrder: 5,
    title:
      'Closing the Experiment at v0.11.0: Hardening, Honest Boundaries, and What Stays With Me',
    subtitle:
      'Why ng-desktop-engine concludes as v0.11.0 (Final Learning Edition) instead of chasing v1.0.0—covering the 69.5% Rust unsafe reduction, final performance/security sprint, and engineering takeaways.',
    date: '2026-12-22',
    readingTime: '7 min read',
    category: 'Lessons Learned',
    tags: ['v0.11.0', 'Safe Rust', 'Performance', 'Security', 'Retrospective'],
    summary:
      'The closing epilogue of the series: why shipping v0.11.0 as the Final Learning Edition is more honest than v1.0.0, what went into the last hardening sprint, and the mental models worth carrying into production.',
    relatedModules: [
      'docs/ENGINEERING_JOURNAL.md',
      'CHANGELOG.md',
      'ROADMAP.md',
      'src/platforms/',
      'src/desktop/net/http_native.rs',
      'src/desktop/storage/',
    ],
    sections: [
      {
        heading: 'Why v0.11.0 instead of v1.0.0',
        paragraphs: [
          'When a learning project reaches a clean stopping point, it is tempting to tag v1.0.0 to signal completion. In practice, v1.0.0 carries a contract: frozen public APIs, commercial code-signing, full native OS accessibility trees (AT-SPI, UI Automation, NSAccessibility), and complete parity across Linux, Windows, and macOS.',
          'ng-desktop-engine was never meant to pretend to be a drop-in replacement for Tauri, Electron, or Slint. Shipping v0.11.0 as the Final Learning Edition keeps SemVer honest while still publishing every improvement made after v0.10.0—instead of leaving the final chapter stranded on main.',
        ],
      },
      {
        heading: 'The final hardening sprint: safe Rust, security, and engine performance',
        paragraphs: [
          'Before closing the repository, we spent one focused sprint making the architecture safer, faster, and cleaner to read:',
        ],
        bullets: [
          '69.5% less unsafe Rust: migrated Linux GTK4/Libadwaita and Windows Win32 layers away from hand-rolled C FFI onto official crates (gtk4-rs, libadwaita, windows), bumped MSRV to 1.92, and upgraded rquickjs to 0.15.0.',
          'Security hardening: centralized network_allow_hosts enforcement inside NativeHttpEngine and hardened key validation and keychain subprocess handling in NativeSecureStorage.',
          'Engine and UI performance: added a shared incremental VirtualHeightStore, reverse indexes for constant-time widget teardown, a pre-sorted class-to-style index, dirty-flag gated layout solves with native bounds diffing, asynchronous RFC 6455 WebSocket handshakes, and parallel outbound HTTP batch execution.',
          'Clean dependency closure: consolidated the final Rust (windows 0.101, notify 9.0) and dev-tooling (oxlint, oxfmt, oxc-parser, postcss, @typescript-eslint/eslint-plugin) updates and fixed the release pipeline GTK4/Libadwaita headers for crates.io publishing.',
        ],
      },
      {
        heading: 'Final snapshot of the laboratory',
        paragraphs: [
          'Everything published under v0.11.0 is reproducible, tested, and verifiable from a single tag:',
        ],
        bullets: [
          '9 @ng-desktop/* Angular packages and 5 prebuilt @ng-desktop/engine-* binary packages published to npm via OIDC Trusted Publishing.',
          'ng-native-engine 0.11.0 published to crates.io via OIDC after adding Linux dev headers to the publish-crates job.',
          '4 showcase applications (ng-linux-counter, ng-desktop-workbench, ng-canvas-studio, ng-enterprise-grid) exercising layout, routing, forms, virtualization, and desktop APIs.',
          '278 Rust tests across 13 suites plus 5 Vitest suites, green multi-OS CI, and 0 open PRs or issues.',
          'An interactive docs portal with grouped navigation, accessibility primitives, API references, and this 5-part engineering blog.',
        ],
      },
      {
        heading: 'What stays with me for production engineering',
        paragraphs: [
          'The biggest payoff of building a native rendering engine is not the engine itself—it is the clarity it gives you about every abstraction you use afterward. Once you have implemented a generational arena, a frame-batched command queue, an AST compiler pipeline, and a hexagonal PlatformBackend trait across three disagreeing OS toolkits, browsers and frameworks stop feeling like magic.',
          'Just as importantly, knowing when to stop an experiment is an engineering skill. Documenting honest boundaries—why native 1:1 widget parity across three desktop OSs costs far more than WebViews or custom GPU renderers—turns a finished prototype into a lasting case study.',
        ],
        callout:
          'Read docs/ENGINEERING_JOURNAL.md for the full ecosystem comparison and CHANGELOG.md for the complete v0.11.0 release notes.',
      },
    ],
  },
];
