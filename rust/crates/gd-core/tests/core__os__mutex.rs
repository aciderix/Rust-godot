//! Behavioural tests for unit core/os/mutex (std::recursive_mutex / std::mutex /
//! std::unique_lock semantics, misuse handling per ADR-0015).
//! The C++ tree has no doctest TEST_CASE for this unit; thread scheduling is not
//! reproducible, so the contract is checked behaviourally (V2, ADR-0003).
// @godot-unit: core/os/mutex
#![cfg(feature = "threads")]

use gd_core::os::mutex::{BinaryMutex, Mutex, MutexLock};
use std::sync::Arc;

fn other_thread_try_lock<M: Send + Sync + 'static>(m: &Arc<M>, f: fn(&M) -> bool) -> bool {
    let m = m.clone();
    std::thread::spawn(move || f(&m)).join().unwrap()
}

fn try_then_unlock_mutex(m: &Mutex) -> bool {
    let ok = m.try_lock();
    if ok {
        m.unlock();
    }
    ok
}

fn try_then_unlock_binary(m: &BinaryMutex) -> bool {
    let ok = m.try_lock();
    if ok {
        m.unlock();
    }
    ok
}

#[test]
fn mutex_is_recursive() {
    let m = Arc::new(Mutex::new());
    m.lock();
    m.lock();
    assert!(m.try_lock(), "recursive try_lock by the owner succeeds");
    m.unlock();
    m.unlock();
    assert!(
        !other_thread_try_lock(&m, try_then_unlock_mutex),
        "still held once"
    );
    m.unlock();
    assert!(
        other_thread_try_lock(&m, try_then_unlock_mutex),
        "fully released"
    );
}

#[test]
fn binary_mutex_excludes_and_try_lock_fails_when_held() {
    let m = Arc::new(BinaryMutex::new());
    assert!(m.try_lock());
    assert!(!m.try_lock(), "std::mutex::try_lock by the owner fails");
    assert!(!other_thread_try_lock(&m, try_then_unlock_binary));
    m.unlock();
    assert!(other_thread_try_lock(&m, try_then_unlock_binary));
}

#[test]
fn mutual_exclusion_under_contention() {
    let m = Arc::new(BinaryMutex::new());
    let counter = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let inside = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let threads: Vec<_> = (0..8)
        .map(|_| {
            let (m, counter, inside) = (m.clone(), counter.clone(), inside.clone());
            std::thread::spawn(move || {
                for _ in 0..1000 {
                    let _l = MutexLock::new(&*m);
                    assert!(!inside.swap(true, std::sync::atomic::Ordering::SeqCst));
                    counter.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    inside.store(false, std::sync::atomic::Ordering::SeqCst);
                }
            })
        })
        .collect();
    for t in threads {
        t.join().unwrap();
    }
    assert_eq!(counter.load(std::sync::atomic::Ordering::Relaxed), 8000);
}

#[test]
fn mutex_lock_is_raii_with_temp_unlock_relock() {
    let m = Arc::new(Mutex::new());
    {
        let l = MutexLock::new(&*m);
        assert!(l.owns_lock());
        assert!(!other_thread_try_lock(&m, try_then_unlock_mutex));
        l.temp_unlock();
        assert!(!l.owns_lock());
        assert!(other_thread_try_lock(&m, try_then_unlock_mutex));
        l.temp_relock();
        assert!(!other_thread_try_lock(&m, try_then_unlock_mutex));
        assert!(std::ptr::eq(l.mutex(), &*m));
    }
    assert!(
        other_thread_try_lock(&m, try_then_unlock_mutex),
        "released on drop"
    );
    {
        let l = MutexLock::new(&*m);
        l.temp_unlock();
    } // dropped while temporarily unlocked: must not unlock again
    assert!(other_thread_try_lock(&m, try_then_unlock_mutex));
}

#[test]
fn binary_mutex_lock_exposes_get_lock() {
    let m = BinaryMutex::new();
    let l = MutexLock::new(&m);
    assert!(std::ptr::eq(l._get_lock(), &l));
}

#[test]
#[should_panic(expected = "does not own")]
fn unlock_without_owning_panics() {
    Mutex::new().unlock();
}

#[test]
#[should_panic(expected = "does not own")]
fn unlock_from_other_thread_panics() {
    let m = Arc::new(BinaryMutex::new());
    m.lock();
    let m2 = m.clone();
    let r = std::thread::spawn(move || m2.unlock()).join();
    m.unlock();
    std::panic::resume_unwind(r.unwrap_err());
}

#[test]
#[should_panic(expected = "already owns")]
fn binary_relock_by_owner_panics() {
    let m = BinaryMutex::new();
    m.lock();
    m.lock();
}

#[test]
#[should_panic(expected = "temp_relock() while already locked")]
fn temp_relock_while_locked_panics() {
    let m = Mutex::new();
    let l = MutexLock::new(&m);
    l.temp_relock();
}

#[test]
#[should_panic(expected = "temp_unlock() while not locked")]
fn temp_unlock_twice_panics() {
    let m = Mutex::new();
    let l = MutexLock::new(&m);
    l.temp_unlock();
    l.temp_unlock();
}

/// `MutexLock::new_deferred` (`std::unique_lock(m, std::defer_lock)`, used by
/// `SafeBinaryMutex`): bound without locking; `temp_relock()` locks; dropping unlocks only
/// when it holds the mutex.
#[test]
fn deferred_mutex_lock_starts_unlocked() {
    let m = Arc::new(BinaryMutex::new());
    {
        let l = MutexLock::new_deferred(&*m);
        assert!(!l.owns_lock());
        assert!(
            other_thread_try_lock(&m, try_then_unlock_binary),
            "not locked"
        );
        l.temp_relock();
        assert!(l.owns_lock());
        assert!(!other_thread_try_lock(&m, try_then_unlock_binary), "locked");
    }
    assert!(
        other_thread_try_lock(&m, try_then_unlock_binary),
        "unlocked on drop"
    );
    {
        let _l = MutexLock::new_deferred(&*m);
    }
    assert!(
        other_thread_try_lock(&m, try_then_unlock_binary),
        "never locked"
    );
}

#[test]
#[should_panic(expected = "temp_unlock() while not locked")]
fn deferred_mutex_lock_unlock_panics() {
    let m = BinaryMutex::new();
    let l = MutexLock::new_deferred(&m);
    l.temp_unlock();
}
