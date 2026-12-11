//! Parity tests for unit core/os/condition_variable.
//! Goldens: port/golden/core__os__condition_variable/ from the standalone C++ oracle
//! port/oracle/standalone/core__os__condition_variable.cpp (THREADS_ENABLED) and its variant
//! without THREADS_ENABLED core__os__condition_variable.nothreads.cpp (`nothreads.json`:
//! `cargo test -p gd-core --no-default-features --test core__os__condition_variable`).
//! The C++ tree has no doctest TEST_CASE for this unit.
//!
//! Each case replays the oracle's thread interleaving; the waiters loop on a predicate kept
//! under the mutex (atomics accessed only while holding it), as the engine does.
// @godot-unit: core/os/condition_variable

use gd_core::os::condition_variable::ConditionVariable;
use gd_core::os::mutex::{BinaryMutex, MutexLock};
use gd_core::os::safe_binary_mutex::{
    MutexLock_SafeBinaryMutex, SafeBinaryMutex, SafeBinaryMutex_TLSData,
};
use gd_parity::{Value, as_list, as_string, golden};

const UNIT: &str = "core/os/condition_variable";

fn value(case: &str) -> Value {
    golden(UNIT, case)["value"].clone()
}

thread_local! {
    static tls_data: SafeBinaryMutex_TLSData<1> = SafeBinaryMutex_TLSData::new(&SM);
}
static SM: SafeBinaryMutex<1> = SafeBinaryMutex::new(&tls_data);

#[cfg(feature = "threads")]
mod threaded {
    use super::*;
    use gd_parity::as_int;
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicBool, AtomicI64, Ordering::Relaxed};
    use std::time::Duration;

    fn sleep_ms(ms: u64) {
        std::thread::sleep(Duration::from_millis(ms));
    }

    /// Locks `m` until `ready()` holds (checked under the mutex): the waiters set it under
    /// the mutex and only release the mutex inside `wait()`, so they are all waiting by then.
    fn lock_when(m: &BinaryMutex, ready: impl Fn() -> bool) {
        loop {
            {
                let _lock = MutexLock::new(m);
                if ready() {
                    return;
                }
            }
            sleep_ms(1);
        }
    }

    fn strings(v: &Value) -> Vec<String> {
        as_list(v).iter().map(as_string).collect()
    }

    fn ints(v: &Value) -> Vec<i64> {
        as_list(v).iter().map(as_int).collect()
    }

    #[test]
    fn wait_releases_mutex_matches_cpp() {
        let m = BinaryMutex::new();
        let cv = ConditionVariable::new();
        let (ready, done, wakeups) = (
            AtomicBool::new(false),
            AtomicBool::new(false),
            AtomicI64::new(0),
        );
        let log = Mutex::new(Vec::<String>::new());
        let push = |s: String| log.lock().unwrap().push(s);
        std::thread::scope(|s| {
            s.spawn(|| {
                let lock = MutexLock::new(&m);
                ready.store(true, Relaxed);
                while !done.load(Relaxed) {
                    cv.wait(&lock);
                    wakeups.fetch_add(1, Relaxed);
                }
                push(format!(
                    "W: returned from wait(), the lock holds the mutex: {}",
                    lock._get_lock().owns_lock()
                ));
            });
            lock_when(&m, || ready.load(Relaxed));
            {
                let _lock = MutexLock::new(&m);
                push("main: took the mutex while W waits".into());
                done.store(true, Relaxed);
                cv.notify_one();
                push("main: notified, still holding the mutex".into());
            }
        });
        let v = as_list(&value("wait_releases_mutex")).clone();
        assert_eq!(*log.lock().unwrap(), strings(&v[0]));
        assert_eq!(wakeups.load(Relaxed), as_int(&v[1]));
    }

    #[test]
    fn notify_one_wakes_one_matches_cpp() {
        let m = BinaryMutex::new();
        let cv = ConditionVariable::new();
        let (waiting, permits, wakeups) = (AtomicI64::new(0), AtomicI64::new(0), AtomicI64::new(0));
        let waiter = || {
            let lock = MutexLock::new(&m);
            waiting.fetch_add(1, Relaxed);
            while permits.load(Relaxed) == 0 {
                cv.wait(&lock);
                wakeups.fetch_add(1, Relaxed);
            }
            permits.fetch_sub(1, Relaxed);
        };
        let first = std::thread::scope(|s| {
            s.spawn(waiter);
            s.spawn(waiter);
            lock_when(&m, || waiting.load(Relaxed) == 2);
            {
                let _lock = MutexLock::new(&m);
                permits.fetch_add(1, Relaxed);
                cv.notify_one();
            }
            sleep_ms(100);
            let _lock = MutexLock::new(&m);
            let first = wakeups.load(Relaxed);
            permits.fetch_add(1, Relaxed);
            cv.notify_one();
            first
        });
        assert_eq!(
            vec![first, wakeups.load(Relaxed)],
            ints(&value("notify_one_wakes_one"))
        );
    }

    #[test]
    fn notify_all_wakes_all_matches_cpp() {
        let m = BinaryMutex::new();
        let cv = ConditionVariable::new();
        let (waiting, go, wakeups) = (AtomicI64::new(0), AtomicBool::new(false), AtomicI64::new(0));
        let waiter = || {
            let lock = MutexLock::new(&m);
            waiting.fetch_add(1, Relaxed);
            while !go.load(Relaxed) {
                cv.wait(&lock);
                wakeups.fetch_add(1, Relaxed);
            }
        };
        let after = std::thread::scope(|s| {
            s.spawn(waiter);
            s.spawn(waiter);
            s.spawn(waiter);
            lock_when(&m, || waiting.load(Relaxed) == 3);
            {
                let _lock = MutexLock::new(&m);
                go.store(true, Relaxed);
                cv.notify_all();
            }
            sleep_ms(100);
            let _lock = MutexLock::new(&m);
            wakeups.load(Relaxed)
        });
        assert_eq!(
            vec![after, wakeups.load(Relaxed)],
            ints(&value("notify_all_wakes_all"))
        );
    }

    #[test]
    fn notify_without_waiter_matches_cpp() {
        let m = BinaryMutex::new();
        let cv = ConditionVariable::new();
        cv.notify_one();
        cv.notify_all();
        let (ready, go, wakeups) = (
            AtomicBool::new(false),
            AtomicBool::new(false),
            AtomicI64::new(0),
        );
        let before = std::thread::scope(|s| {
            s.spawn(|| {
                let lock = MutexLock::new(&m);
                ready.store(true, Relaxed);
                while !go.load(Relaxed) {
                    cv.wait(&lock);
                    wakeups.fetch_add(1, Relaxed);
                }
            });
            lock_when(&m, || ready.load(Relaxed));
            sleep_ms(100);
            let _lock = MutexLock::new(&m);
            let before = wakeups.load(Relaxed);
            go.store(true, Relaxed);
            cv.notify_one();
            before
        });
        assert_eq!(
            vec![before, wakeups.load(Relaxed)],
            ints(&value("notify_without_waiter"))
        );
    }

    /// W holds the SafeBinaryMutex twice and waits: the mutex is released all the same.
    #[test]
    fn safe_binary_mutex_matches_cpp() {
        let cv = ConditionVariable::new();
        let (ready, done, wakeups) = (
            AtomicBool::new(false),
            AtomicBool::new(false),
            AtomicI64::new(0),
        );
        let log = Mutex::new(Vec::<String>::new());
        let push = |s: String| log.lock().unwrap().push(s);
        std::thread::scope(|s| {
            s.spawn(|| {
                let lock = MutexLock_SafeBinaryMutex::new(&SM);
                SM.lock(); // count 2
                ready.store(true, Relaxed);
                while !done.load(Relaxed) {
                    cv.wait_safe_binary_mutex(&lock);
                    wakeups.fetch_add(1, Relaxed);
                }
                push(format!(
                    "W: returned from wait(), its unique_lock holds the mutex: {}",
                    SM._get_lock(|l| l.owns_lock())
                ));
                SM.unlock();
            });
            loop {
                {
                    let _lock = MutexLock_SafeBinaryMutex::new(&SM);
                    if ready.load(Relaxed) {
                        push("main: took the mutex while W (count 2) waits".into());
                        done.store(true, Relaxed);
                        cv.notify_all();
                        push("main: notified, still holding the mutex".into());
                        break;
                    }
                }
                sleep_ms(1);
            }
        });
        let free = SM._get_lock(|l| {
            let mx = l.mutex();
            let free = mx.try_lock();
            if free {
                mx.unlock();
            }
            free
        });
        push(format!("main: W ended, the mutex is free: {free}"));
        let v = as_list(&value("safe_binary_mutex")).clone();
        assert_eq!(*log.lock().unwrap(), strings(&v[0]));
        assert_eq!(wakeups.load(Relaxed), as_int(&v[1]));
    }

    /// Waiting without holding the mutex is undefined behavior in C++: a panic (ADR-0015).
    #[test]
    #[should_panic(expected = "wait() without holding the mutex")]
    fn wait_after_temp_unlock_panics() {
        let m = BinaryMutex::new();
        let cv = ConditionVariable::new();
        let lock = MutexLock::new(&m);
        lock.temp_unlock();
        cv.wait(&lock);
    }

    /// The same with a lock moved to another thread (the mutex belongs to this one).
    #[test]
    fn wait_on_a_lock_of_another_thread_panics() {
        let m = BinaryMutex::new();
        let cv = ConditionVariable::new();
        let lock = MutexLock::new(&m);
        let cv = &cv;
        let message = std::thread::scope(|s| {
            s.spawn(move || {
                let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| cv.wait(&lock)));
                std::mem::forget(lock); // its owner is the other thread
                let e = r.expect_err("wait() must panic");
                e.downcast_ref::<&str>()
                    .map(|s| s.to_string())
                    .or_else(|| e.downcast_ref::<String>().cloned())
                    .unwrap()
            })
            .join()
            .unwrap()
        });
        m.unlock(); // this thread still holds the mutex
        assert!(
            message.contains("wait() without holding the mutex"),
            "{message}"
        );
        assert!(m.try_lock(), "the mutex is free again");
        m.unlock();
    }
}

#[test]
#[cfg(not(feature = "threads"))]
fn nothreads_matches_cpp() {
    let m = BinaryMutex::new();
    let cv = ConditionVariable::new();
    let mut rows = Vec::new();
    {
        let lock = MutexLock::new(&m);
        cv.wait(&lock);
        cv.wait(&lock);
        rows.push("wait(MutexLock<BinaryMutex>) returned".to_owned());
    }
    cv.notify_one();
    cv.notify_all();
    {
        let lock = MutexLock_SafeBinaryMutex::new(&SM);
        cv.wait_safe_binary_mutex(&lock);
        rows.push("wait(MutexLock<SafeBinaryMutex<1>>) returned".to_owned());
    }
    let exp: Vec<String> = as_list(&value("nothreads")).iter().map(as_string).collect();
    assert_eq!(rows, exp);
}
