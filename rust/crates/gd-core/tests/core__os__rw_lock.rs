//! Behavioural tests for unit core/os/rw_lock (std::shared_mutex semantics on the
//! reference platform, misuse handling per ADR-0015). The C++ tree has no doctest
//! TEST_CASE for this unit; scheduling is not reproducible, so the contract is
//! checked behaviourally (V2, ADR-0003).
// @godot-unit: core/os/rw_lock

use gd_core::os::rw_lock::{RWLock, RWLockRead, RWLockWrite};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;

fn from_other_thread<R: Send + 'static>(l: &Arc<RWLock>, f: fn(&RWLock) -> R) -> R {
    let l = l.clone();
    std::thread::spawn(move || f(&l)).join().unwrap()
}

fn try_read(l: &RWLock) -> bool {
    let ok = l.read_try_lock();
    if ok {
        l.read_unlock();
    }
    ok
}

fn try_write(l: &RWLock) -> bool {
    let ok = l.write_try_lock();
    if ok {
        l.write_unlock();
    }
    ok
}

#[test]
fn readers_share_writers_exclude() {
    let l = Arc::new(RWLock::new());
    l.read_lock();
    assert!(from_other_thread(&l, try_read), "readers share");
    assert!(
        !from_other_thread(&l, try_write),
        "a reader excludes writers"
    );
    l.read_unlock();
    assert!(from_other_thread(&l, try_write));

    l.write_lock();
    assert!(
        !from_other_thread(&l, try_read),
        "a writer excludes readers"
    );
    assert!(
        !from_other_thread(&l, try_write),
        "a writer excludes writers"
    );
    assert!(
        !l.read_try_lock(),
        "read_try_lock by the writer fails (glibc EDEADLK)"
    );
    assert!(
        !l.write_try_lock(),
        "write_try_lock by the writer fails (glibc EBUSY)"
    );
    l.write_unlock();
    assert!(from_other_thread(&l, try_read));
}

#[test]
fn recursive_read_does_not_block_behind_waiting_writer() {
    let l = Arc::new(RWLock::new());
    l.read_lock();
    let started = Arc::new(AtomicBool::new(false));
    let (l2, s2) = (l.clone(), started.clone());
    let writer = std::thread::spawn(move || {
        s2.store(true, Ordering::SeqCst);
        l2.write_lock();
        l2.write_unlock();
    });
    while !started.load(Ordering::SeqCst) {
        std::thread::yield_now();
    }
    std::thread::sleep(Duration::from_millis(50)); // writer is now waiting
    l.read_lock(); // reader-preferring like glibc: must not deadlock
    assert!(l.read_try_lock());
    l.read_unlock();
    l.read_unlock();
    l.read_unlock();
    writer.join().unwrap();
}

#[test]
fn writers_are_mutually_exclusive_under_contention() {
    let l = Arc::new(RWLock::new());
    let inside = Arc::new(AtomicUsize::new(0));
    let count = Arc::new(AtomicUsize::new(0));
    let threads: Vec<_> = (0..8)
        .map(|i| {
            let (l, inside, count) = (l.clone(), inside.clone(), count.clone());
            std::thread::spawn(move || {
                for _ in 0..500 {
                    if i % 2 == 0 {
                        let _w = RWLockWrite::new(&l);
                        assert_eq!(inside.fetch_add(1000, Ordering::SeqCst), 0, "writer alone");
                        count.fetch_add(1, Ordering::Relaxed);
                        inside.fetch_sub(1000, Ordering::SeqCst);
                    } else {
                        let _r = RWLockRead::new(&l);
                        assert!(
                            inside.fetch_add(1, Ordering::SeqCst) < 1000,
                            "no writer while reading"
                        );
                        inside.fetch_sub(1, Ordering::SeqCst);
                    }
                }
            })
        })
        .collect();
    for t in threads {
        t.join().unwrap();
    }
    assert_eq!(count.load(Ordering::Relaxed), 2000);
}

#[test]
fn raii_holders_release_on_drop() {
    let l = Arc::new(RWLock::new());
    {
        let _r = RWLockRead::new(&l);
        let _r2 = RWLockRead::new(&l);
        assert!(!from_other_thread(&l, try_write));
    }
    assert!(from_other_thread(&l, try_write));
    {
        let _w = RWLockWrite::new(&l);
        assert!(!from_other_thread(&l, try_read));
    }
    assert!(from_other_thread(&l, try_read));
}

#[test]
fn lock_is_real_without_threads_feature_too() {
    // C++ RWLock has no THREADS_ENABLED branch: it always locks.
    let l = RWLock::default();
    l.write_lock();
    assert!(!l.write_try_lock());
    l.write_unlock();
    assert!(l.write_try_lock());
    l.write_unlock();
}

#[test]
#[should_panic(expected = "write_lock() by the thread already holding it")]
fn recursive_write_lock_panics() {
    let l = RWLock::new();
    l.write_lock();
    l.write_lock();
}

#[test]
#[should_panic(expected = "read_lock() by the thread holding the write lock")]
fn read_lock_by_writer_panics() {
    let l = RWLock::new();
    l.write_lock();
    l.read_lock();
}

#[test]
#[should_panic(expected = "write_unlock() by a thread that does not hold")]
fn write_unlock_without_lock_panics() {
    RWLock::new().write_unlock();
}

#[test]
#[should_panic(expected = "read_unlock() without a read lock held")]
fn read_unlock_without_lock_panics() {
    RWLock::new().read_unlock();
}
