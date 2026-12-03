//! App-logic support for RealNative apps.
//!
//! - [`notify_ui`]: app logic tells the UI that data changed outside an event (a background fetch
//!   finished, a sync wrote to the database); visible screens read their view models again at once,
//!   the others when they are shown. Wired by [`setup!`].
//! - [`open_link`]: app logic opens a screen by one of the app's deep links (a tapped push, a
//!   finished sign-in flow).
//! - [`spawn`], [`sleep`]: background tasks and pauses on a few shared threads.
//! - [`Query`]: a cache of fetched data shared by screens (stale-while-revalidate): cached
//!   values, stale-while-revalidate, one request per key at a time, invalidation.
use std::collections::BTreeMap;
use std::future::Future;
use std::pin::Pin;
use std::sync::Mutex;
use std::task::{Context, Poll, Waker};
use std::time::{Duration, Instant};

// ---------------------------------------------------------------------------------------------
// UI change notifications

struct Changes {
    revision: u64,
    waiters: Vec<Waker>,
}

static CHANGES: Mutex<Changes> = Mutex::new(Changes {
    revision: 0,
    waiters: Vec::new(),
});

/// Data changed outside an event handler: visible screens call `view()` again now, hidden ones when
/// they are shown. Cheap; call it after every such change. (After an event, screens refresh anyway.)
pub fn notify_ui() {
    let waiters = {
        let mut c = CHANGES.lock().unwrap();
        c.revision += 1;
        std::mem::take(&mut c.waiters)
    };
    waiters.into_iter().for_each(Waker::wake);
}

static LINKS: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// Opens the screen of one of the app's deep links (`.link(..)` routes), as if the system had
/// delivered it: `open_link("myapp://projects/7")`. Links that match no route are ignored. For
/// navigation that app logic decides outside an event (a tapped push); after an event use
/// `.then_if(..)` in the UI.
pub fn open_link(url: impl Into<String>) {
    LINKS.lock().unwrap().push(url.into());
    notify_ui();
}

/// The next link [`open_link`] queued (the runtime's listener, see [`setup!`]).
#[doc(hidden)]
pub fn __take_link() -> Option<String> {
    let mut l = LINKS.lock().unwrap();
    (!l.is_empty()).then(|| l.remove(0))
}

/// Resolves when the change revision is past `after` (the runtime's listener, see [`setup!`]).
#[doc(hidden)]
pub fn __changes(after: u64) -> impl Future<Output = u64> + Send {
    struct Wait(u64);
    impl Future for Wait {
        type Output = u64;
        fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<u64> {
            let mut c = CHANGES.lock().unwrap();
            if c.revision > self.0 {
                Poll::Ready(c.revision)
            } else {
                c.waiters.push(cx.waker().clone());
                Poll::Pending
            }
        }
    }
    Wait(after)
}

/// Exports the function the generated UI listens on for [`notify_ui`] (once, in app logic).
///
/// ```ignore
/// realnative_logic::setup!();
/// ```
#[macro_export]
macro_rules! setup {
    () => {
        /// Completes when app logic called `notify_ui` after revision `after`; returns the new one.
        #[uniffi::export]
        pub async fn rn_changes(after: u64) -> u64 {
            $crate::__changes(after).await
        }

        /// The next link app logic opened with `open_link`, if any.
        #[uniffi::export]
        pub fn rn_take_link() -> Option<String> {
            $crate::__take_link()
        }

        /// The app's version and build, passed by the generated root at start.
        #[uniffi::export]
        pub fn rn_set_app_info(version: String, build: String) {
            $crate::__set_app_info(version, build)
        }
    };
}

// ---------------------------------------------------------------------------------------------
// App version

/// The installed app's version (`1.4.2`) and build (`57`): iOS `CFBundleShortVersionString` /
/// `CFBundleVersion`, Android `versionName` / `versionCode`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppVersion {
    pub version: String,
    pub build: String,
}

static APP_VERSION: std::sync::Mutex<Option<AppVersion>> = std::sync::Mutex::new(None);

/// The app's version, once the UI started (`None` in unit tests).
pub fn app_version() -> Option<AppVersion> {
    APP_VERSION.lock().unwrap().clone()
}

#[doc(hidden)]
pub fn __set_app_info(version: String, build: String) {
    *APP_VERSION.lock().unwrap() = Some(AppVersion { version, build });
}

// ---------------------------------------------------------------------------------------------
// Background tasks and timers

mod tasks;
pub use tasks::{sleep, spawn};

// ---------------------------------------------------------------------------------------------
// Query cache

/// What a screen shows for one query key.
#[derive(Debug, Clone, PartialEq)]
pub struct QueryState<T> {
    /// The last fetched value (kept while refetching and after an error).
    pub data: Option<T>,
    /// A fetch is running (first load or revalidation).
    pub loading: bool,
    /// The last fetch failed (cleared by the next success).
    pub error: Option<String>,
}

impl<T> QueryState<T> {
    /// Loading for the first time: nothing to show yet.
    pub fn is_initial_load(&self) -> bool {
        self.data.is_none() && self.loading
    }
}

struct Entry<T> {
    data: Option<T>,
    error: Option<String>,
    fetched: Option<Instant>,
    loading: bool,
    /// Invalidated: refetch on the next read even if fresh.
    stale: bool,
    /// When the last fetches started (at most [`BURST`]): a key fetched that often is held back.
    starts: std::collections::VecDeque<Instant>,
}

impl<T> Default for Entry<T> {
    fn default() -> Self {
        Self {
            data: None,
            error: None,
            fetched: None,
            loading: false,
            stale: false,
            starts: std::collections::VecDeque::new(),
        }
    }
}

/// At most this many fetches of one key per [`BURST_WINDOW`]: more is a loop (a read that starts a
/// fetch whose end makes the screens read again), not a user. The value stays stale and is fetched
/// once the window has passed.
const BURST: usize = 20;
const BURST_WINDOW: Duration = Duration::from_secs(10);

/// A cache of one kind of data by key (`"projects"`, `"project/7"`), shared by all screens:
///
/// ```ignore
/// static PROJECTS: Query<Vec<Project>> = Query::new(Duration::from_secs(60));
///
/// pub fn view(&self) -> ProjectsVm {
///     let q = PROJECTS.get("all", || async { API.get::<Vec<Project>>("projects").await });
///     ProjectsVm { loading: q.is_initial_load(), items: q.data.unwrap_or_default(), .. }
/// }
/// // after a change: PROJECTS.invalidate("all");
/// ```
///
/// `get` returns at once: the cached value, and starts a fetch in the background when there is none,
/// when it is older than `stale_after`, or after [`Query::invalidate`]. Only one fetch per key runs;
/// when it ends the visible screens read their view models again ([`notify_ui`]).
pub struct Query<T> {
    stale_after: Duration,
    entries: Mutex<BTreeMap<String, Entry<T>>>,
    /// Bumped by [`Query::clear`]: fetches started before it do not write their result.
    generation: std::sync::atomic::AtomicU64,
}

impl<T: Clone + Send + 'static> Query<T> {
    /// `stale_after`: how long a fetched value counts as fresh (`Duration::ZERO`: refetch on every
    /// read, still showing the cached value meanwhile).
    pub const fn new(stale_after: Duration) -> Self {
        Self {
            stale_after,
            entries: Mutex::new(BTreeMap::new()),
            generation: std::sync::atomic::AtomicU64::new(0),
        }
    }

    /// The cached state of `key`; starts `fetch` in the background when needed (see the type docs).
    pub fn get<F, Fut, E>(&'static self, key: &str, fetch: F) -> QueryState<T>
    where
        F: FnOnce() -> Fut,
        Fut: Future<Output = Result<T, E>> + Send + 'static,
        E: std::fmt::Display,
    {
        let start = {
            let mut entries = self.entries.lock().unwrap();
            let e = entries.entry(key.to_string()).or_default();
            let fresh = e.fetched.is_some_and(|t| t.elapsed() < self.stale_after) && !e.stale;
            // After a failure too: `fetched` is the last attempt, so a failing server is asked again
            // after `stale_after`, not on every read (each failure redraws the screens, which read
            // again: a request loop).
            let mut start = !e.loading && !fresh;
            if start && e.starts.len() >= BURST && e.starts.front().is_some_and(|t| t.elapsed() < BURST_WINDOW) {
                if e.starts.len() == BURST {
                    eprintln!("realnative: query `{key}` fetched {BURST} times in {BURST_WINDOW:?}, held back (a fetch loop?)");
                    // Logged once per burst; the screens read again (and fetch) after the window.
                    e.starts.push_back(Instant::now());
                    spawn(async {
                        sleep(BURST_WINDOW).await;
                        notify_ui();
                    });
                }
                start = false;
            }
            if start {
                e.loading = true;
                e.stale = false;
                e.starts.push_back(Instant::now());
                while e.starts.len() > BURST {
                    e.starts.pop_front();
                }
            }
            start
        };
        if start {
            // The state as this read left it (loading): a quick fetch may end on another thread
            // before `get` returns, and its result comes with the redraw it triggers.
            let state = self.peek(key);
            let fut = fetch();
            let key = key.to_string();
            let generation = self.generation();
            let fut = async move {
                let r = fut.await.map_err(|e| e.to_string());
                self.finish(&key, r, generation);
            };
            spawn(fut);
            return state;
        }
        self.peek(key)
    }

    /// Fetches now (waiting for the result), sharing the cache: for pull to refresh in an async
    /// `handle`. A fetch already running for `key` is not repeated.
    pub async fn refetch<Fut, E>(&self, key: &str, fetch: Fut) -> QueryState<T>
    where
        Fut: Future<Output = Result<T, E>>,
        E: std::fmt::Display,
    {
        let running = {
            let mut entries = self.entries.lock().unwrap();
            let e = entries.entry(key.to_string()).or_default();
            std::mem::replace(&mut e.loading, true)
        };
        if !running {
            let generation = self.generation();
            let r = fetch.await.map_err(|e| e.to_string());
            self.finish(key, r, generation);
        }
        self.peek(key)
    }

    /// The cached state without fetching.
    pub fn peek(&self, key: &str) -> QueryState<T> {
        let entries = self.entries.lock().unwrap();
        match entries.get(key) {
            Some(e) => QueryState {
                data: e.data.clone(),
                loading: e.loading,
                error: e.error.clone(),
            },
            None => QueryState {
                data: None,
                loading: false,
                error: None,
            },
        }
    }

    /// Marks `key` stale: the next read fetches again (showing the cached value meanwhile).
    pub fn invalidate(&self, key: &str) {
        if let Some(e) = self.entries.lock().unwrap().get_mut(key) {
            e.stale = true;
        }
        notify_ui();
    }

    /// [`Query::invalidate`] for every key.
    pub fn invalidate_all(&self) {
        self.entries
            .lock()
            .unwrap()
            .values_mut()
            .for_each(|e| e.stale = true);
        notify_ui();
    }

    /// Replaces the cached value (an optimistic update, or data a mutation returned).
    pub fn set(&self, key: &str, value: T) {
        {
            let mut entries = self.entries.lock().unwrap();
            let e = entries.entry(key.to_string()).or_default();
            e.data = Some(value);
            e.error = None;
            e.fetched = Some(Instant::now());
        }
        notify_ui();
    }

    /// Forgets `key` (sign out: no stale data of another user).
    pub fn remove(&self, key: &str) {
        self.entries.lock().unwrap().remove(key);
        notify_ui();
    }

    /// Forgets every key, and the results of fetches still running (sign out, account switch:
    /// nothing of the previous user is shown or written back).
    pub fn clear(&self) {
        let mut entries = self.entries.lock().unwrap();
        self.generation
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        entries.clear();
        drop(entries);
        notify_ui();
    }

    fn generation(&self) -> u64 {
        self.generation.load(std::sync::atomic::Ordering::SeqCst)
    }

    fn finish(&self, key: &str, r: Result<T, String>, generation: u64) {
        {
            let mut entries = self.entries.lock().unwrap();
            if generation != self.generation() {
                return; // cleared while fetching
            }
            let e = entries.entry(key.to_string()).or_default();
            e.loading = false;
            match r {
                Ok(v) => {
                    e.data = Some(v);
                    e.error = None;
                    e.fetched = Some(Instant::now());
                }
                Err(m) => {
                    e.error = Some(m);
                    e.fetched = Some(Instant::now());
                }
            }
        }
        notify_ui();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    fn wait_until(mut f: impl FnMut() -> bool) {
        for _ in 0..200 {
            if f() {
                return;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        panic!("condition not reached");
    }

    #[test]
    fn opened_links_reach_the_ui_in_order_and_wake_it() {
        let before = CHANGES.lock().unwrap().revision;
        open_link("app://a");
        open_link("app://b");
        assert!(CHANGES.lock().unwrap().revision >= before + 2);
        assert_eq!(__take_link().as_deref(), Some("app://a"));
        assert_eq!(__take_link().as_deref(), Some("app://b"));
        assert_eq!(__take_link(), None);
    }

    #[test]
    fn sleep_waits_at_least_the_duration() {
        let t = Instant::now();
        futures_lite::future::block_on(sleep(Duration::from_millis(30)));
        assert!(t.elapsed() >= Duration::from_millis(30));
    }

    #[test]
    fn clear_forgets_values_and_drops_fetches_in_flight() {
        static Q: Query<u32> = Query::new(Duration::from_secs(60));
        Q.set("a", 1);
        // A slow fetch of the previous user, still running when the cache is cleared.
        Q.get("slow", || async {
            std::thread::sleep(Duration::from_millis(50));
            Ok::<_, String>(7)
        });
        Q.clear();
        assert_eq!(Q.peek("a").data, None);
        std::thread::sleep(Duration::from_millis(120));
        assert_eq!(Q.peek("slow").data, None, "a result from before `clear` is not written");
    }

    #[test]
    fn get_fetches_once_caches_and_revalidates_after_invalidate() {
        static Q: Query<u32> = Query::new(Duration::from_secs(60));
        static CALLS: AtomicU32 = AtomicU32::new(0);
        // Slow enough that the second read below finds it still running.
        let fetch = || async {
            sleep(Duration::from_millis(50)).await;
            Ok::<_, String>(CALLS.fetch_add(1, Ordering::SeqCst) + 1)
        };
        let first = Q.get("k", fetch);
        assert!(first.is_initial_load());
        // A second read while loading does not start another fetch.
        assert!(Q.get("k", fetch).loading);
        wait_until(|| !Q.peek("k").loading);
        assert_eq!(Q.get("k", fetch).data, Some(1));
        assert_eq!(
            CALLS.load(Ordering::SeqCst),
            1,
            "fresh: served from the cache"
        );

        Q.invalidate("k");
        let s = Q.get("k", fetch);
        assert_eq!(
            (s.data, s.loading),
            (Some(1), true),
            "stale while revalidating"
        );
        wait_until(|| !Q.peek("k").loading);
        assert_eq!(Q.peek("k").data, Some(2));
    }

    #[test]
    fn errors_keep_the_last_value_and_do_not_loop() {
        static Q: Query<u32> = Query::new(Duration::ZERO);
        Q.set("k", 7);
        Q.get("k", || async { Err::<u32, _>("offline") });
        wait_until(|| !Q.peek("k").loading);
        let s = Q.peek("k");
        assert_eq!((s.data, s.error.as_deref()), (Some(7), Some("offline")));
    }

    #[test]
    fn a_failed_revalidation_waits_before_trying_again() {
        static Q: Query<u32> = Query::new(Duration::from_secs(60));
        static CALLS: AtomicU32 = AtomicU32::new(0);
        let fetch = || async {
            CALLS.fetch_add(1, Ordering::SeqCst);
            Err::<u32, _>("server error")
        };
        Q.set("k", 7);
        Q.invalidate("k");
        Q.get("k", fetch);
        wait_until(|| !Q.peek("k").loading);
        // The failure redraws the screens; their reads do not ask the server again at once.
        for _ in 0..5 {
            assert!(!Q.get("k", fetch).loading);
        }
        assert_eq!(CALLS.load(Ordering::SeqCst), 1);
        assert_eq!(Q.peek("k").data, Some(7));
        // An invalidation still asks again.
        Q.invalidate("k");
        Q.get("k", fetch);
        wait_until(|| !Q.peek("k").loading);
        assert_eq!(CALLS.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn a_key_fetched_in_a_loop_is_held_back() {
        // `Duration::ZERO`: every read fetches again, as a screen redrawn by each result would.
        static Q: Query<u32> = Query::new(Duration::ZERO);
        static CALLS: AtomicU32 = AtomicU32::new(0);
        let fetch = || async { Ok::<_, String>(CALLS.fetch_add(1, Ordering::SeqCst)) };
        for _ in 0..BURST * 3 {
            Q.get("k", fetch);
            wait_until(|| !Q.peek("k").loading);
        }
        assert_eq!(CALLS.load(Ordering::SeqCst) as usize, BURST);
        assert!(Q.peek("k").data.is_some());
    }

    #[test]
    fn changes_wake_the_listener() {
        let start = CHANGES.lock().unwrap().revision;
        let t = std::thread::spawn(move || futures_lite::future::block_on(__changes(start)));
        std::thread::sleep(Duration::from_millis(20));
        notify_ui();
        assert!(t.join().unwrap() > start);
    }
}
