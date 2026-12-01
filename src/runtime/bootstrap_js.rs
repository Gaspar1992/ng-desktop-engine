//! Embedded Angular Ivy & Native DOM bootstrap script injected into the JS runtime.

/// Standard `globalThis.__NG_NATIVE__` + Web/Host globals (`console`, `queueMicrotask`,
/// `setTimeout`, `fetch`) injected into every JS engine context.
/// `@ng-desktop/platform` (`NativeRenderer2`), `@ng-desktop/forms`, `@ng-desktop/http`, and
/// `@ng-desktop/desktop` call this object to queue frame-batched scene/desktop commands,
/// configure OS-native HTTP transports, and register live JS event listener closures.
pub const NG_NATIVE_BOOTSTRAP_JS: &str = include_str!("ng_native_bootstrap.js");
