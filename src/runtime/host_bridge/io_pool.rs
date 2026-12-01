use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};

const HOST_IO_WORKERS: usize = 6;

type IoTask = Box<dyn FnOnce() + Send + 'static>;

struct IoPoolState {
    queue: VecDeque<IoTask>,
    closed: bool,
    started: bool,
}

pub(super) struct IoWorkerPool {
    shared: Arc<(Mutex<IoPoolState>, Condvar)>,
    handles: Mutex<Vec<JoinHandle<()>>>,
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
