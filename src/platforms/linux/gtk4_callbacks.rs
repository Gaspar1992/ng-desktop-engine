use crate::engine::{EventPayload, NativeEvent, NodeId, coalesce_frame_events};
#[cfg(target_os = "linux")]
use std::borrow::Cow;
#[cfg(any(target_os = "linux", test))]
use std::cell::Cell;
use std::cell::RefCell;
use std::collections::HashSet;
use std::sync::{Mutex, OnceLock};

static DESTROYED_WINDOWS: OnceLock<Mutex<HashSet<usize>>> = OnceLock::new();

fn destroyed_windows_set() -> &'static Mutex<HashSet<usize>> {
    DESTROYED_WINDOWS.get_or_init(|| Mutex::new(HashSet::new()))
}

#[cfg(any(target_os = "linux", test))]
pub(super) fn mark_window_destroyed(packed: usize) {
    if let Ok(mut set) = destroyed_windows_set().lock() {
        set.insert(packed);
    }
}

pub(super) fn is_window_destroyed(packed: usize) -> bool {
    destroyed_windows_set()
        .lock()
        .is_ok_and(|set| set.contains(&packed))
}

pub(super) fn clear_window_destroyed(packed: usize) {
    if let Ok(mut set) = destroyed_windows_set().lock() {
        set.remove(&packed);
    }
}

thread_local! {
    static PENDING_EVENTS: RefCell<Vec<NativeEvent>> = const { RefCell::new(Vec::new()) };
    static PREVENT_CLOSE_WINDOWS: RefCell<HashSet<usize>> = RefCell::new(HashSet::new());
    #[cfg(any(target_os = "linux", test))]
    static SUPPRESS_PROGRAMMATIC_INPUT: Cell<u32> = const { Cell::new(0) };
}

#[cfg(any(target_os = "linux", test))]
struct ProgrammaticInputGuard;

#[cfg(any(target_os = "linux", test))]
impl Drop for ProgrammaticInputGuard {
    fn drop(&mut self) {
        SUPPRESS_PROGRAMMATIC_INPUT.with(|depth| {
            depth.set(depth.get().saturating_sub(1));
        });
    }
}

#[cfg(any(target_os = "linux", test))]
pub(super) fn with_suppressed_programmatic_input<R>(f: impl FnOnce() -> R) -> R {
    SUPPRESS_PROGRAMMATIC_INPUT.with(|depth| {
        depth.set(depth.get().saturating_add(1));
    });
    let _guard = ProgrammaticInputGuard;
    f()
}

#[cfg(any(target_os = "linux", test))]
pub(super) fn enqueue_if_not_suppressed(packed: usize, event_name: &str) {
    if SUPPRESS_PROGRAMMATIC_INPUT.with(Cell::get) > 0 {
        return;
    }
    enqueue_event(packed, event_name);
}

pub fn set_window_prevent_close(packed: usize, prevent: bool) {
    PREVENT_CLOSE_WINDOWS.with(|set| {
        let mut guard = set.borrow_mut();
        if prevent {
            guard.insert(packed);
        } else {
            guard.remove(&packed);
        }
    });
}

#[must_use]
pub fn is_window_prevent_close(packed: usize) -> bool {
    PREVENT_CLOSE_WINDOWS.with(|set| set.borrow().contains(&packed))
}

pub const fn pack_node_id(id: NodeId) -> usize {
    (id.index << 32) | (id.generation as usize)
}

#[allow(clippy::cast_possible_truncation)]
pub const fn unpack_node_id(packed: usize) -> NodeId {
    NodeId {
        index: packed >> 32,
        generation: (packed & 0xFFFF_FFFF) as u32,
    }
}

#[cfg(any(target_os = "linux", test))]
pub(super) fn enqueue_event(packed: usize, event_name: &str) {
    enqueue_event_with_payload(packed, event_name, EventPayload::None);
}

pub fn enqueue_event_with_payload(packed: usize, event_name: &str, payload: EventPayload) {
    let node = unpack_node_id(packed);
    PENDING_EVENTS.with(|queue| {
        queue.borrow_mut().push(NativeEvent {
            node,
            event_name: String::from(event_name),
            payload,
        });
    });
}

pub fn drain_pending_events() -> Vec<NativeEvent> {
    coalesce_frame_events(PENDING_EVENTS.with(|q| std::mem::take(&mut *q.borrow_mut())))
}

#[cfg(any(target_os = "linux", test))]
pub(super) fn handle_window_close_request(packed: usize) -> bool {
    let preventable = is_window_prevent_close(packed);
    enqueue_event_with_payload(
        packed,
        "close-request",
        EventPayload::Text(format!(r#"{{"preventable":{preventable}}}"#)),
    );
    preventable
}

#[cfg(target_os = "linux")]
fn format_keyval_name(keyval: u32) -> Cow<'static, str> {
    match keyval {
        0xff08 => Cow::Borrowed("Backspace"),
        0xff09 | 0xfe20 => Cow::Borrowed("Tab"),
        0xff0d | 0xff8d => Cow::Borrowed("Enter"),
        0xff1b => Cow::Borrowed("Escape"),
        0xff20 | 0x0020 => Cow::Borrowed("Space"),
        0xffff => Cow::Borrowed("Delete"),
        0xff50 => Cow::Borrowed("Home"),
        0xff51 => Cow::Borrowed("ArrowLeft"),
        0xff52 => Cow::Borrowed("ArrowUp"),
        0xff53 => Cow::Borrowed("ArrowRight"),
        0xff54 => Cow::Borrowed("ArrowDown"),
        0xff55 => Cow::Borrowed("PageUp"),
        0xff56 => Cow::Borrowed("PageDown"),
        0xff57 => Cow::Borrowed("End"),
        0xffbe..=0xffc9 => Cow::Owned(format!("F{}", keyval - 0xffbd)),
        0x0021..=0x007e => match u8::try_from(keyval) {
            Ok(b) if b != b'"' && b != b'\\' => Cow::Owned(String::from(char::from(b))),
            Ok(b'\\') => Cow::Borrowed("Backslash"),
            Ok(b'"') => Cow::Borrowed("Quote"),
            _ => Cow::Owned(format!("Key({keyval})")),
        },
        _ => Cow::Owned(format!("Key({keyval})")),
    }
}

#[cfg(target_os = "linux")]
pub(super) fn push_key_event(
    event_name: &str,
    keyval: u32,
    keycode: u32,
    state: u32,
    packed: usize,
) {
    let key = format_keyval_name(keyval);
    let shift = (state & 1) != 0;
    let ctrl = (state & 4) != 0;
    let alt = (state & 8) != 0;
    let meta = (state & 0x1400_0000) != 0;
    let payload = format!(
        r#"{{"key":"{key}","keyval":{keyval},"keycode":{keycode},"ctrlKey":{ctrl},"shiftKey":{shift},"altKey":{alt},"metaKey":{meta}}}"#
    );
    enqueue_event_with_payload(packed, event_name, EventPayload::Text(payload));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packs_unpacks_and_drains_native_gtk_callback_events() {
        let _ = drain_pending_events();
        let original = NodeId {
            index: 42,
            generation: 7,
        };
        let packed = pack_node_id(original);
        assert_eq!(unpack_node_id(packed), original);

        enqueue_event(packed, "clicked");
        enqueue_if_not_suppressed(packed, "input");
        enqueue_if_not_suppressed(packed, "toggled");

        let events = drain_pending_events();
        assert_eq!(events.len(), 3);
        assert_eq!(events[0].node, original);
        assert_eq!(events[0].event_name, "clicked");
        assert_eq!(events[1].event_name, "input");
        assert_eq!(events[2].event_name, "toggled");
        assert_eq!(drain_pending_events(), Vec::<NativeEvent>::new());

        set_window_prevent_close(packed, false);
        assert!(!handle_window_close_request(packed));

        set_window_prevent_close(packed, true);
        assert!(handle_window_close_request(packed));

        let close_events = drain_pending_events();
        assert_eq!(close_events.len(), 2);
        assert_eq!(close_events[0].event_name, "close-request");
        assert_eq!(
            close_events[0].payload,
            EventPayload::Text(String::from(r#"{"preventable":false}"#))
        );
        assert_eq!(
            close_events[1].payload,
            EventPayload::Text(String::from(r#"{"preventable":true}"#))
        );
        set_window_prevent_close(packed, false);
    }

    #[test]
    fn suppresses_programmatic_entry_changed_events_with_panic_safe_guard() {
        let id = NodeId {
            index: 7,
            generation: 1,
        };
        let packed = pack_node_id(id);
        let _ = drain_pending_events();

        with_suppressed_programmatic_input(|| {
            enqueue_if_not_suppressed(packed, "input");
            enqueue_if_not_suppressed(packed, "toggled");
            enqueue_if_not_suppressed(packed, "value-changed");
        });
        assert_eq!(drain_pending_events(), Vec::<NativeEvent>::new());

        enqueue_if_not_suppressed(packed, "input");
        enqueue_if_not_suppressed(packed, "toggled");
        enqueue_if_not_suppressed(packed, "value-changed");
        let drained = drain_pending_events();
        assert_eq!(drained.len(), 3);
        assert_eq!(drained[0].event_name, "input");
        assert_eq!(drained[1].event_name, "toggled");
        assert_eq!(drained[2].event_name, "value-changed");
    }

    #[test]
    fn tracks_and_clears_destroyed_windows_on_destroy_signal() {
        let id = NodeId {
            index: 99,
            generation: 2,
        };
        let packed = pack_node_id(id);
        clear_window_destroyed(packed);
        assert!(!is_window_destroyed(packed));
        mark_window_destroyed(packed);
        assert!(is_window_destroyed(packed));
        clear_window_destroyed(packed);
        assert!(!is_window_destroyed(packed));
    }
}
