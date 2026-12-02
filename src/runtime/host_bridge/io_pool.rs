use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};

const HOST_IO_WORKERS: usize = 6;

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

pub(super) struct IoWorkerPool {
    shared: Arc<(Mutex<IoPoolState>, Condvar)>,
    handles: Mutex<Vec<JoinHandle<()>>>,
    cancellations: Arc<Mutex<HashMap<u64, Arc<AtomicBool>>>>,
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
