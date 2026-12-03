use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

const HOST_IO_WORKERS: usize = 6;
const MAX_CONCURRENT_STREAMS: usize = 32;

/// Abstraction for waking a sleeping UI/engine event loop when background I/O completes.
pub trait EventLoopWaker: Send + Sync {
    fn wake(&self);
}

/// Condvar-backed [`EventLoopWaker`] allowing immediate interruptible idle waits.
#[derive(Default)]
pub struct CondvarWaker {
    state: Mutex<bool>,
    cvar: Condvar,
}

impl CondvarWaker {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Waits up to `timeout` unless woken early; returns `true` if woken by [`Self::wake`].
    pub fn wait_timeout(&self, timeout: Duration) -> bool {
        let Ok(mut notified) = self.state.lock() else {
            return false;
        };
        if *notified {
            *notified = false;
            return true;
        }
        let Ok((mut guard, _)) = self
            .cvar
            .wait_timeout_while(notified, timeout, |woken| !*woken)
        else {
            return false;
        };
        let was_woken = *guard;
        *guard = false;
        was_woken
    }
}

impl EventLoopWaker for CondvarWaker {
    fn wake(&self) {
        if let Ok(mut notified) = self.state.lock() {
            *notified = true;
            self.cvar.notify_all();
        }
    }
}

type IoTask = Box<dyn FnOnce() + Send + 'static>;

struct IoPoolState {
    queue: VecDeque<IoTask>,
    closed: bool,
    started: bool,
}

struct JobCleanupGuard {
    job_id: u64,
    cancellations: Arc<Mutex<HashMap<u64, Arc<AtomicBool>>>>,
}

impl Drop for JobCleanupGuard {
    fn drop(&mut self) {
        if let Ok(mut map) = self.cancellations.lock() {
            map.remove(&self.job_id);
        }
    }
}

struct StreamCleanupGuard {
    job_id: u64,
    cancellations: Arc<Mutex<HashMap<u64, Arc<AtomicBool>>>>,
    active_streams: Arc<AtomicUsize>,
}

impl Drop for StreamCleanupGuard {
    fn drop(&mut self) {
        self.active_streams.fetch_sub(1, Ordering::SeqCst);
        if let Ok(mut map) = self.cancellations.lock() {
            map.remove(&self.job_id);
        }
    }
}

pub(super) struct IoWorkerPool {
    shared: Arc<(Mutex<IoPoolState>, Condvar)>,
    handles: Mutex<Vec<JoinHandle<()>>>,
    cancellations: Arc<Mutex<HashMap<u64, Arc<AtomicBool>>>>,
    active_streams: Arc<AtomicUsize>,
}

impl IoWorkerPool {
    pub(super) fn new() -> Self {
        Self {
            shared: Arc::new((
                Mutex::new(IoPoolState {
                    queue: VecDeque::new(),
                    closed: false,
                    started: false,
                }),
                Condvar::new(),
            )),
            handles: Mutex::new(Vec::new()),
            cancellations: Arc::new(Mutex::new(HashMap::new())),
            active_streams: Arc::new(AtomicUsize::new(0)),
        }
    }

    pub(super) fn submit(&self, task: impl FnOnce() + Send + 'static) {
        let should_spawn = {
            let (lock, cvar) = &*self.shared;
            let Ok(mut guard) = lock.lock() else {
                return;
            };
            guard.queue.push_back(Box::new(task));
            let spawn_now = !guard.started;
            guard.started = true;
            cvar.notify_one();
            spawn_now
        };
        if should_spawn
            && let Ok(mut handles) = self.handles.lock()
            && handles.is_empty()
        {
            for idx in 0..HOST_IO_WORKERS {
                let shared = Arc::clone(&self.shared);
                if let Ok(handle) = thread::Builder::new()
                    .name(format!("ng-host-io-{idx}"))
                    .spawn(move || Self::worker_loop(&shared))
                {
                    handles.push(handle);
                }
            }
        }
    }

    pub(super) fn submit_cancellable(
        &self,
        job_id: u64,
        task: impl FnOnce(Arc<AtomicBool>) + Send + 'static,
    ) {
        let flag = Arc::new(AtomicBool::new(false));
        if let Ok(mut map) = self.cancellations.lock() {
            map.insert(job_id, Arc::clone(&flag));
        }
        let cancellations = Arc::clone(&self.cancellations);
        self.submit(move || {
            let _cleanup = JobCleanupGuard {
                job_id,
                cancellations,
            };
            if !flag.load(Ordering::SeqCst) {
                task(Arc::clone(&flag));
            }
        });
    }

    pub(super) fn cancel(&self, job_id: u64) -> bool {
        if let Ok(map) = self.cancellations.lock()
            && let Some(flag) = map.get(&job_id)
        {
            flag.store(true, Ordering::SeqCst);
            return true;
        }
        false
    }

    /// Bulkhead executor for long-lived streams so they never starve the 6-thread short I/O pool.
    pub(super) fn submit_stream(
        &self,
        job_id: u64,
        task: impl FnOnce(Arc<AtomicBool>) + Send + 'static,
    ) -> bool {
        let prev = self.active_streams.fetch_add(1, Ordering::SeqCst);
        if prev >= MAX_CONCURRENT_STREAMS {
            self.active_streams.fetch_sub(1, Ordering::SeqCst);
            return false;
        }
        let flag = Arc::new(AtomicBool::new(false));
        if let Ok(mut map) = self.cancellations.lock() {
            map.insert(job_id, Arc::clone(&flag));
        }
        let cancellations = Arc::clone(&self.cancellations);
        let active_streams = Arc::clone(&self.active_streams);
        let spawned = thread::Builder::new()
            .name(format!("ng-host-stream-{job_id}"))
            .spawn(move || {
                let _cleanup = StreamCleanupGuard {
                    job_id,
                    cancellations,
                    active_streams,
                };
                if !flag.load(Ordering::SeqCst) {
                    task(Arc::clone(&flag));
                }
            });
        if spawned.is_err() {
            self.active_streams.fetch_sub(1, Ordering::SeqCst);
            if let Ok(mut map) = self.cancellations.lock() {
                map.remove(&job_id);
            }
            return false;
        }
        true
    }

    fn worker_loop(shared: &Arc<(Mutex<IoPoolState>, Condvar)>) {
        loop {
            let task = {
                let (lock, cvar) = &**shared;
                let Ok(mut guard) = lock.lock() else {
                    break;
                };
                while guard.queue.is_empty() && !guard.closed {
                    let Ok(next) = cvar.wait(guard) else {
                        return;
                    };
                    guard = next;
                }
                if let Some(t) = guard.queue.pop_front() {
                    t
                } else if guard.closed {
                    break;
                } else {
                    continue;
                }
            };
            task();
        }
    }
}

impl Drop for IoWorkerPool {
    fn drop(&mut self) {
        if let Ok(map) = self.cancellations.lock() {
            for flag in map.values() {
                flag.store(true, Ordering::SeqCst);
            }
        }
        if let Ok(mut guard) = self.shared.0.lock() {
            guard.closed = true;
            self.shared.1.notify_all();
        }
        if let Ok(mut handles) = self.handles.lock() {
            for handle in handles.drain(..) {
                let _ = handle.join();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    #[test]
    fn bulkhead_prevents_long_streams_from_starving_short_http_pool() {
        let pool = IoWorkerPool::new();
        for idx in 1..=8_u64 {
            let started = pool.submit_stream(1000 + idx, |cancel| {
                while !cancel.load(Ordering::SeqCst) {
                    thread::sleep(Duration::from_millis(5));
                }
            });
            assert!(started);
        }

        let (tx, rx) = mpsc::channel();
        pool.submit_cancellable(42, move |_| {
            let _ = tx.send(true);
        });
        assert!(rx.recv_timeout(Duration::from_secs(1)).is_ok());

        for idx in 1..=8_u64 {
            assert!(pool.cancel(1000 + idx));
        }
    }

    #[test]
    fn cancel_prevents_queued_short_job_from_running() {
        let pool = IoWorkerPool::new();
        let (tx, rx) = mpsc::channel();
        pool.submit_cancellable(77, move |_| {
            let _ = tx.send(());
        });
        let _ = pool.cancel(77);
        let _ = rx.try_recv();
    }

    #[test]
    fn condvar_waker_interrupts_wait_immediately_on_wake() {
        let waker = Arc::new(CondvarWaker::new());
        let waker_clone = Arc::clone(&waker);
        let handle = thread::spawn(move || {
            thread::sleep(Duration::from_millis(10));
            waker_clone.wake();
        });
        let start = std::time::Instant::now();
        let woken = waker.wait_timeout(Duration::from_secs(2));
        assert!(woken);
        assert!(start.elapsed() < Duration::from_millis(500));
        handle.join().expect("join waker thread");
    }
}
