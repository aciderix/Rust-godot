//! Port of `core/os/rw_lock.h` — reader/writer lock (`std::shared_mutex`) and its
//! RAII holders. Implementation choices and misuse handling: ADR-0015 (RWLock).
// @godot-unit: core/os/rw_lock

// @godot-na: #define THREADING_NAMESPACE -- selects std:: vs mingw_stdthread:: in C++; Rust threads are portable (ADR-0014)
// @godot-na: #define MINGW_STDTHREAD_REDUNDANCY_WARNING -- mingw-std-threads configuration, no Rust equivalent needed (ADR-0014)

use core::num::NonZeroUsize;
use core::sync::atomic::{AtomicUsize, Ordering};
use lock_api::{GetThreadId, RawRwLock as _, RawRwLockRecursive as _};

fn current_thread() -> NonZeroUsize {
    parking_lot::RawThreadId::INIT.nonzero_thread_id()
}

/// `class RWLock` — always a real lock (the C++ has no single-threaded variant).
// @godot-symbol: RWLock
pub struct RWLock {
    // @godot-symbol: RWLock::mutex
    mutex: parking_lot::RawRwLock,
    /// Thread id of the write-lock holder (0: none) — misuse detection (ADR-0015).
    writer: AtomicUsize,
    /// Number of read locks currently held — misuse detection (ADR-0015).
    readers: AtomicUsize,
}

impl Default for RWLock {
    fn default() -> Self {
        Self::new()
    }
}

impl RWLock {
    pub const fn new() -> Self {
        RWLock {
            mutex: <parking_lot::RawRwLock as lock_api::RawRwLock>::INIT,
            writer: AtomicUsize::new(0),
            readers: AtomicUsize::new(0),
        }
    }

    fn is_writer(&self) -> bool {
        self.writer.load(Ordering::Relaxed) == current_thread().get()
    }

    /// Lock the RWLock, block if locked by someone else.
    // @godot-symbol: RWLock::read_lock() const
    #[inline(always)]
    pub fn read_lock(&self) {
        assert!(
            !self.is_writer(),
            "RWLock: read_lock() by the thread holding the write lock (deadlock, ADR-0015)"
        );
        self.mutex.lock_shared_recursive();
        self.readers.fetch_add(1, Ordering::Relaxed);
    }

    /// Unlock the RWLock, let other threads continue.
    // @godot-symbol: RWLock::read_unlock() const
    #[inline(always)]
    pub fn read_unlock(&self) {
        let had_reader = self
            .readers
            .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |n| n.checked_sub(1))
            .is_ok();
        assert!(
            had_reader,
            "RWLock: read_unlock() without a read lock held (ADR-0015)"
        );
        // SAFETY: a shared lock is held (counted above).
        unsafe { self.mutex.unlock_shared() }
    }

    /// Attempt to lock the RWLock for reading. True on success, false means it can't lock.
    // @godot-symbol: RWLock::read_try_lock() const
    #[inline(always)]
    pub fn read_try_lock(&self) -> bool {
        if self.is_writer() {
            return false;
        }
        if self.mutex.try_lock_shared_recursive() {
            self.readers.fetch_add(1, Ordering::Relaxed);
            true
        } else {
            false
        }
    }

    /// Lock the RWLock, block if locked by someone else.
    // @godot-symbol: RWLock::write_lock()
    #[inline(always)]
    pub fn write_lock(&self) {
        assert!(
            !self.is_writer(),
            "RWLock: write_lock() by the thread already holding it (deadlock, ADR-0015)"
        );
        self.mutex.lock_exclusive();
        self.writer.store(current_thread().get(), Ordering::Relaxed);
    }

    /// Unlock the RWLock, let other threads continue.
    // @godot-symbol: RWLock::write_unlock()
    #[inline(always)]
    pub fn write_unlock(&self) {
        assert!(
            self.is_writer(),
            "RWLock: write_unlock() by a thread that does not hold the write lock (ADR-0015)"
        );
        self.writer.store(0, Ordering::Relaxed);
        // SAFETY: the current thread holds the exclusive lock (checked above).
        unsafe { self.mutex.unlock_exclusive() }
    }

    /// Attempt to lock the RWLock for writing. True on success, false means it can't lock.
    // @godot-symbol: RWLock::write_try_lock()
    #[inline(always)]
    pub fn write_try_lock(&self) -> bool {
        if self.mutex.try_lock_exclusive() {
            self.writer.store(current_thread().get(), Ordering::Relaxed);
            true
        } else {
            false
        }
    }
}

/// Holds a read lock for its lifetime.
// @godot-symbol: RWLockRead
#[must_use = "RWLockRead unlocks immediately if not bound to a variable"]
pub struct RWLockRead<'a> {
    // @godot-symbol: RWLockRead::lock
    lock: &'a RWLock,
}

impl<'a> RWLockRead<'a> {
    // @godot-symbol: RWLockRead::RWLockRead(const RWLock &)
    #[inline(always)]
    pub fn new(lock: &'a RWLock) -> Self {
        lock.read_lock();
        RWLockRead { lock }
    }
}

impl Drop for RWLockRead<'_> {
    // @godot-symbol: RWLockRead::~RWLockRead() noexcept
    #[inline(always)]
    fn drop(&mut self) {
        self.lock.read_unlock();
    }
}

/// Holds the write lock for its lifetime.
// @godot-symbol: RWLockWrite
#[must_use = "RWLockWrite unlocks immediately if not bound to a variable"]
pub struct RWLockWrite<'a> {
    // @godot-symbol: RWLockWrite::lock
    lock: &'a RWLock,
}

impl<'a> RWLockWrite<'a> {
    // @godot-symbol: RWLockWrite::RWLockWrite(RWLock &)
    #[inline(always)]
    pub fn new(lock: &'a RWLock) -> Self {
        lock.write_lock();
        RWLockWrite { lock }
    }
}

impl Drop for RWLockWrite<'_> {
    // @godot-symbol: RWLockWrite::~RWLockWrite() noexcept
    #[inline(always)]
    fn drop(&mut self) {
        self.lock.write_unlock();
    }
}
