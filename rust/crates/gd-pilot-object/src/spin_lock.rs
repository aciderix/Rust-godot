//! The `SpinLock` of core/os/spin_lock.h, branch of the platforms other than Apple: a
//! `std::atomic<bool>` taken with `compare_exchange_weak(acquire, relaxed)`, then spinning
//! on relaxed loads with the CPU pause hint while it is held; released with a release store.
//! Without THREADS_ENABLED (feature `threads` off) the C++ class does nothing, and neither
//! does this one (ADR-0015). Local to the pilot: core/os/spin_lock is not ported yet (Apple's
//! `os_unfair_lock` branch belongs to that port).

use core::sync::atomic::{AtomicBool, Ordering};

/// `class SpinLock`: the C++ pads it to a cache line (`char aligner[CACHE_LINE_BYTES]`).
#[repr(align(64))]
pub struct SpinLock {
    locked: AtomicBool,
}

impl SpinLock {
    pub const fn new() -> Self {
        SpinLock {
            locked: AtomicBool::new(false),
        }
    }

    #[inline(always)]
    pub fn lock(&self) {
        if !cfg!(feature = "threads") {
            return;
        }
        loop {
            if self
                .locked
                .compare_exchange_weak(false, true, Ordering::Acquire, Ordering::Relaxed)
                .is_ok()
            {
                break;
            }
            // `do { _cpu_pause(); } while (locked.load(std::memory_order_relaxed));`
            loop {
                core::hint::spin_loop();
                if !self.locked.load(Ordering::Relaxed) {
                    break;
                }
            }
        }
    }

    #[inline(always)]
    pub fn unlock(&self) {
        if !cfg!(feature = "threads") {
            return;
        }
        self.locked.store(false, Ordering::Release);
    }
}

impl Default for SpinLock {
    fn default() -> Self {
        Self::new()
    }
}
