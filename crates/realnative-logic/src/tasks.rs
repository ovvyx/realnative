//! Background tasks and timers on a fixed set of threads: [`spawn`] runs a future on a small pool,
//! [`sleep`] is served by one timer thread. Nothing starts a thread per call, so a burst of work
//! (or a bug that repeats it) costs queued tasks, not thousands of threads.
use std::collections::{BinaryHeap, VecDeque};
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Condvar, LazyLock, Mutex};
use std::task::{Context, Poll, Wake, Waker};
use std::time::{Duration, Instant};

/// Threads that poll tasks. A task occupies one only while it runs; awaiting native I/O (a
/// request, speech) it holds none.
const WORKERS: usize = 4;

type BoxFuture = Pin<Box<dyn Future<Output = ()> + Send>>;

struct Task {
    future: Mutex<Option<BoxFuture>>,
    /// Woken while it was running or queued: polled again once, not once per wake.
    queued: Mutex<bool>,
}

struct Pool {
    queue: Mutex<VecDeque<Arc<Task>>>,
    ready: Condvar,
}

static POOL: LazyLock<Arc<Pool>> = LazyLock::new(|| {
    let pool = Arc::new(Pool { queue: Mutex::new(VecDeque::new()), ready: Condvar::new() });
    for i in 0..WORKERS {
        let p = Arc::clone(&pool);
        std::thread::Builder::new()
            .name(format!("realnative-task-{i}"))
            .spawn(move || p.work())
            .expect("start a task thread");
    }
    pool
});

impl Pool {
    fn push(&self, task: Arc<Task>) {
        self.queue.lock().unwrap().push_back(task);
        self.ready.notify_one();
    }

    fn work(&self) {
        loop {
            let task = {
                let mut q = self.queue.lock().unwrap();
                loop {
                    if let Some(t) = q.pop_front() {
                        break t;
                    }
                    q = self.ready.wait(q).unwrap();
                }
            };
            *task.queued.lock().unwrap() = false;
            let waker = Waker::from(Arc::clone(&task));
            let mut slot = task.future.lock().unwrap();
            if let Some(f) = slot.as_mut() {
                let done = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    f.as_mut().poll(&mut Context::from_waker(&waker)).is_ready()
                }))
                // A panicking task ends; the worker keeps serving the others.
                .unwrap_or(true);
                if done {
                    *slot = None;
                }
            }
        }
    }
}

impl Wake for Task {
    fn wake(self: Arc<Self>) {
        {
            let mut queued = self.queued.lock().unwrap();
            if *queued {
                return;
            }
            *queued = true;
        }
        POOL.push(self);
    }
}

/// Runs `future` in the background on the shared task threads (a fetch, a reading, a sync).
pub fn spawn(future: impl Future<Output = ()> + Send + 'static) {
    let task = Arc::new(Task { future: Mutex::new(Some(Box::pin(future))), queued: Mutex::new(true) });
    POOL.push(task);
}

// ---------------------------------------------------------------------------------------------
// Timers

struct Timer {
    at: Instant,
    waker: Waker,
}

impl PartialEq for Timer {
    fn eq(&self, other: &Self) -> bool {
        self.at == other.at
    }
}
impl Eq for Timer {}
impl PartialOrd for Timer {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for Timer {
    // The earliest first in the max-heap.
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        other.at.cmp(&self.at)
    }
}

struct Timers {
    heap: Mutex<BinaryHeap<Timer>>,
    changed: Condvar,
}

static TIMERS: LazyLock<Arc<Timers>> = LazyLock::new(|| {
    let t = Arc::new(Timers { heap: Mutex::new(BinaryHeap::new()), changed: Condvar::new() });
    let tt = Arc::clone(&t);
    std::thread::Builder::new()
        .name("realnative-timer".into())
        .spawn(move || {
            let mut heap = tt.heap.lock().unwrap();
            loop {
                let now = Instant::now();
                while heap.peek().is_some_and(|t| t.at <= now) {
                    heap.pop().unwrap().waker.wake();
                }
                heap = match heap.peek().map(|t| t.at - now) {
                    Some(wait) => tt.changed.wait_timeout(heap, wait).unwrap().0,
                    None => tt.changed.wait(heap).unwrap(),
                };
            }
        })
        .expect("start the timer thread");
    t
});

/// Completes after `duration` (pauses inside an async `handle` or a background task: between spoken
/// phrases, before a retry). Served by one timer thread for the whole app.
pub fn sleep(duration: Duration) -> impl Future<Output = ()> + Send {
    struct Sleep {
        until: Instant,
        started: bool,
    }
    impl Future for Sleep {
        type Output = ();
        fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
            if Instant::now() >= self.until {
                return Poll::Ready(());
            }
            if !self.started {
                self.started = true;
                TIMERS.heap.lock().unwrap().push(Timer { at: self.until, waker: cx.waker().clone() });
                TIMERS.changed.notify_one();
            }
            Poll::Pending
        }
    }
    Sleep { until: Instant::now() + duration, started: false }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    #[test]
    fn many_tasks_and_sleeps_run_on_a_few_threads() {
        static DONE: AtomicU32 = AtomicU32::new(0);
        let threads = || std::fs::read_dir("/proc/self/task").map(|d| d.count()).ok();
        for i in 0..2000 {
            spawn(async move {
                sleep(Duration::from_millis(10 + i % 20)).await;
                DONE.fetch_add(1, Ordering::SeqCst);
            });
        }
        let t = Instant::now();
        while DONE.load(Ordering::SeqCst) < 2000 {
            assert!(t.elapsed() < Duration::from_secs(5), "tasks did not finish");
            std::thread::sleep(Duration::from_millis(5));
        }
        // Where the platform shows its threads (Linux, Android): no thread per task or timer.
        if let Some(n) = threads() {
            assert!(n < 64, "{n} threads");
        }
    }

    #[test]
    fn a_panicking_task_does_not_stop_the_others() {
        static RAN: AtomicU32 = AtomicU32::new(0);
        for _ in 0..WORKERS * 2 {
            spawn(async { panic!("task failed") });
        }
        spawn(async {
            RAN.fetch_add(1, Ordering::SeqCst);
        });
        let t = Instant::now();
        while RAN.load(Ordering::SeqCst) == 0 {
            assert!(t.elapsed() < Duration::from_secs(2), "the pool stopped");
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}
