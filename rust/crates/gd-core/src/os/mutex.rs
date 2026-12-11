//! Port of `core/os/mutex.h` + `core/os/mutex.cpp`.
//!
//! `Mutex` (recursive, `std::recursive_mutex`) and `BinaryMutex` (non-recursive,
//! `std::mutex`), with explicit `lock()`/`unlock()` as in Godot, and the scoped
//! `MutexLock` (`std::unique_lock`) with `temp_unlock()`/`temp_relock()`.
//! Implementation choices and the handling of C++ undefined behaviour: ADR-0015.
// @godot-unit: core/os/mutex

// @godot-na: #define THREADING_NAMESPACE -- selects std:: vs mingw_stdthread:: in C++; Rust threads are portable (ADR-0014)
// @godot-na: #define MINGW_STDTHREAD_REDUNDANCY_WARNING -- mingw-std-threads configuration, no Rust equivalent needed (ADR-0014)

#[cfg(feature = "threads")]
mod imp {
    use core::num::NonZeroUsize;
    use core::sync::atomic::{AtomicUsize, Ordering};
    use lock_api::{GetThreadId, RawMutex as _};

    fn current_thread() -> NonZeroUsize {
        parking_lot::RawThreadId::INIT.nonzero_thread_id()
    }

    /// The underlying lock of a `MutexImpl` (C++ template parameter `StdMutexT`).
    ///
    /// # Safety
    /// Implementations must provide mutual exclusion; `unlock` is only called by
    /// `MutexImpl` after it has verified that the current thread owns the lock.
    pub unsafe trait StdMutex: Sync + Send {
        const INIT: Self;
        fn lock(&self);
        fn try_lock(&self) -> bool;
        fn owned_by_current_thread(&self) -> bool;
        /// # Safety
        /// The current thread must own the lock.
        unsafe fn unlock(&self);
    }

    /// `std::recursive_mutex`.
    pub struct RecursiveMutex(
        lock_api::RawReentrantMutex<parking_lot::RawMutex, parking_lot::RawThreadId>,
    );

    // SAFETY: RawReentrantMutex provides mutual exclusion with per-thread recursion.
    unsafe impl StdMutex for RecursiveMutex {
        const INIT: Self = RecursiveMutex(lock_api::RawReentrantMutex::INIT);
        fn lock(&self) {
            self.0.lock();
        }
        fn try_lock(&self) -> bool {
            self.0.try_lock()
        }
        fn owned_by_current_thread(&self) -> bool {
            self.0.is_owned_by_current_thread()
        }
        unsafe fn unlock(&self) {
            // SAFETY: caller guarantees ownership (checked by MutexImpl::unlock).
            unsafe { self.0.unlock() }
        }
    }

    /// `std::mutex` (non-recursive). The owner is tracked so that misuse is
    /// detected instead of being undefined behaviour (ADR-0015).
    pub struct PlainMutex {
        raw: parking_lot::RawMutex,
        owner: AtomicUsize,
    }

    // SAFETY: parking_lot::RawMutex provides mutual exclusion; `owner` is only
    // written by the thread holding the lock.
    unsafe impl StdMutex for PlainMutex {
        const INIT: Self = PlainMutex {
            raw: <parking_lot::RawMutex as lock_api::RawMutex>::INIT,
            owner: AtomicUsize::new(0),
        };
        fn lock(&self) {
            if self.owned_by_current_thread() {
                // std::mutex::lock by the owner: undefined behaviour / deadlock in C++.
                panic!(
                    "BinaryMutex: lock() called by the thread that already owns it (deadlock, ADR-0015)"
                );
            }
            self.raw.lock();
            self.owner.store(current_thread().get(), Ordering::Relaxed);
        }
        fn try_lock(&self) -> bool {
            if self.raw.try_lock() {
                self.owner.store(current_thread().get(), Ordering::Relaxed);
                true
            } else {
                false
            }
        }
        fn owned_by_current_thread(&self) -> bool {
            self.owner.load(Ordering::Relaxed) == current_thread().get()
        }
        unsafe fn unlock(&self) {
            self.owner.store(0, Ordering::Relaxed);
            // SAFETY: caller guarantees ownership.
            unsafe { self.raw.unlock() }
        }
    }
}

#[cfg(not(feature = "threads"))]
mod imp {
    /// Without threads every lock is a no-op (C++ `#else // No threads.` branch).
    ///
    /// # Safety
    /// Trivially safe: nothing is shared between threads in this configuration.
    pub unsafe trait StdMutex: Sync + Send {
        const INIT: Self;
    }
    pub struct RecursiveMutex;
    pub struct PlainMutex;
    // SAFETY: no threads.
    unsafe impl StdMutex for RecursiveMutex {
        const INIT: Self = RecursiveMutex;
    }
    // SAFETY: no threads.
    unsafe impl StdMutex for PlainMutex {
        const INIT: Self = PlainMutex;
    }
}

pub use imp::{PlainMutex, RecursiveMutex, StdMutex};

/// `template <typename StdMutexT> class MutexImpl`.
// @godot-symbol: MutexImpl
// @godot-symbol: MutexImpl::StdMutexType
pub struct MutexImpl<StdMutexType: StdMutex> {
    // @godot-symbol: MutexImpl::mutex
    #[cfg_attr(not(feature = "threads"), allow(dead_code))] // C++ keeps the member too
    mutex: StdMutexType,
}

impl<StdMutexType: StdMutex> Default for MutexImpl<StdMutexType> {
    fn default() -> Self {
        Self::new()
    }
}

impl<StdMutexType: StdMutex> MutexImpl<StdMutexType> {
    pub const fn new() -> Self {
        MutexImpl {
            mutex: StdMutexType::INIT,
        }
    }

    // @godot-symbol: MutexImpl::lock() const
    #[inline(always)]
    pub fn lock(&self) {
        #[cfg(feature = "threads")]
        self.mutex.lock();
    }

    /// Panics if the current thread does not own the mutex (undefined behaviour in
    /// C++, ADR-0015).
    // @godot-symbol: MutexImpl::unlock() const
    #[inline(always)]
    pub fn unlock(&self) {
        #[cfg(feature = "threads")]
        {
            assert!(
                self.mutex.owned_by_current_thread(),
                "Mutex: unlock() called by a thread that does not own the mutex (ADR-0015)"
            );
            // SAFETY: ownership checked just above.
            unsafe { self.mutex.unlock() }
        }
    }

    /// The `std::` mutex itself, for `ConditionVariable` (core/os/condition_variable): in
    /// C++, `std::condition_variable::wait` reaches it through the `std::unique_lock`.
    #[cfg(feature = "threads")]
    #[inline(always)]
    pub(crate) fn std_mutex(&self) -> &StdMutexType {
        &self.mutex
    }

    // @godot-symbol: MutexImpl::try_lock() const
    #[inline(always)]
    pub fn try_lock(&self) -> bool {
        #[cfg(feature = "threads")]
        {
            self.mutex.try_lock()
        }
        #[cfg(not(feature = "threads"))]
        {
            true
        }
    }
}

/// `using Mutex = MutexImpl<std::recursive_mutex>; // Recursive, for general use`
// @godot-symbol: Mutex
pub type Mutex = MutexImpl<RecursiveMutex>;

/// `using BinaryMutex = MutexImpl<std::mutex>; // Non-recursive, handle with care`
// @godot-symbol: BinaryMutex
pub type BinaryMutex = MutexImpl<PlainMutex>;

/// `template <typename MutexT> class [[nodiscard]] MutexLock` — holds the mutex
/// for its lifetime, like `std::unique_lock`.
// @godot-symbol: MutexLock
#[must_use = "MutexLock unlocks immediately if not bound to a variable"]
pub struct MutexLock<'a, StdMutexType: StdMutex> {
    // @godot-symbol: MutexLock::lock
    lock: &'a MutexImpl<StdMutexType>,
    #[cfg(feature = "threads")]
    owns: core::cell::Cell<bool>,
}

impl<'a, StdMutexType: StdMutex> MutexLock<'a, StdMutexType> {
    // @godot-symbol: MutexLock::MutexLock<MutexT>(const MutexT &)
    pub fn new(mutex: &'a MutexImpl<StdMutexType>) -> Self {
        mutex.lock();
        MutexLock {
            lock: mutex,
            #[cfg(feature = "threads")]
            owns: core::cell::Cell::new(true),
        }
    }

    /// `std::unique_lock(mutex, std::defer_lock)`: bound to `mutex` without locking it
    /// (`temp_relock()` locks it). Not a constructor of the Godot `MutexLock`: it models the
    /// deferred `std::unique_lock` that `SafeBinaryMutex` keeps per thread
    /// (`core/os/safe_binary_mutex`, ADR-0015).
    pub const fn new_deferred(mutex: &'a MutexImpl<StdMutexType>) -> Self {
        MutexLock {
            lock: mutex,
            #[cfg(feature = "threads")]
            owns: core::cell::Cell::new(false),
        }
    }

    /// `std::unique_lock::lock()`; relocking an owned lock terminates in C++ (ADR-0015).
    // @godot-symbol: MutexLock::temp_relock() const
    #[inline(always)]
    pub fn temp_relock(&self) {
        #[cfg(feature = "threads")]
        {
            assert!(
                !self.owns.get(),
                "MutexLock: temp_relock() while already locked (resource_deadlock_would_occur, ADR-0015)"
            );
            self.lock.lock();
            self.owns.set(true);
        }
    }

    /// `std::unique_lock::unlock()`; unlocking a non-owned lock terminates in C++ (ADR-0015).
    // @godot-symbol: MutexLock::temp_unlock() const
    #[inline(always)]
    pub fn temp_unlock(&self) {
        #[cfg(feature = "threads")]
        {
            assert!(
                self.owns.get(),
                "MutexLock: temp_unlock() while not locked (operation_not_permitted, ADR-0015)"
            );
            self.lock.unlock();
            self.owns.set(false);
        }
    }

    /// Whether the lock currently holds its mutex (`std::unique_lock::owns_lock`).
    #[cfg(feature = "threads")]
    pub fn owns_lock(&self) -> bool {
        self.owns.get()
    }

    /// The mutex guarded by this lock.
    pub fn mutex(&self) -> &'a MutexImpl<StdMutexType> {
        self.lock
    }
}

impl<'a> MutexLock<'a, PlainMutex> {
    /// Exists only for binary mutexes, like the C++ `enable_if`: gives condition
    /// variables access to the underlying lock (`std::unique_lock<std::mutex>`).
    // @godot-symbol: MutexLock::_get_lock(typename std::enable_if<std::is_same<T, std::mutex>::value> *) const
    #[inline(always)]
    pub fn _get_lock(&self) -> &Self {
        self
    }
}

impl<StdMutexType: StdMutex> Drop for MutexLock<'_, StdMutexType> {
    fn drop(&mut self) {
        #[cfg(feature = "threads")]
        if self.owns.get() {
            self.lock.unlock();
        }
    }
}

/// `static Mutex _global_mutex;` (mutex.cpp) — used by `_global_lock()` /
/// `_global_unlock()` declared in typedefs.h.
// @godot-symbol: _global_mutex
pub(crate) static _global_mutex: Mutex = Mutex::new();
