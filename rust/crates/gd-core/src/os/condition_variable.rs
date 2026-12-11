//! Port of `core/os/condition_variable.h`: `ConditionVariable` (`std::condition_variable`),
//! built on `parking_lot_core` with the mutexes of `core/os/mutex` (ADR-0015).
//!
//! `wait()` takes the `std::unique_lock` of a `MutexLock<BinaryMutex>` (`_get_lock()`), or
//! the per-thread one of a `SafeBinaryMutex` (`wait_safe_binary_mutex`, ADR-0005 overload
//! suffix): both are a `MutexLock<PlainMutex>` (ADR-0015). As `pthread_cond_wait`, it
//! releases the mutex and starts waiting in one step — the thread is queued before the
//! mutex is released, so a notification sent by whoever takes the mutex next is never lost
//! — and takes the mutex back before returning; the lock still holds it. Waiting without
//! holding the mutex is undefined behavior in C++: a panic here (ADR-0015).
//!
//! Without `THREADS_ENABLED` (feature `threads` off) every operation does nothing.
// @godot-unit: core/os/condition_variable

// @godot-na: #define THREADING_NAMESPACE -- selects std:: vs mingw_stdthread:: in C++; Rust threads are portable (ADR-0014)
// @godot-na: #define MINGW_STDTHREAD_REDUNDANCY_WARNING -- mingw-std-threads configuration, no Rust equivalent needed (ADR-0014)

#[cfg(feature = "threads")]
mod imp {
    use crate::os::mutex::{MutexLock, PlainMutex, StdMutex};
    use crate::os::safe_binary_mutex::MutexLock_SafeBinaryMutex;
    use core::sync::atomic::{AtomicUsize, Ordering};
    use parking_lot_core::{DEFAULT_PARK_TOKEN, DEFAULT_UNPARK_TOKEN};

    /// `class ConditionVariable`.
    // @godot-symbol: ConditionVariable
    #[derive(Debug, Default)]
    pub struct ConditionVariable {
        /// `std::condition_variable`: the number of threads waiting on it. Its address is
        /// the `parking_lot_core` key they wait on.
        // @godot-symbol: ConditionVariable::condition
        condition: AtomicUsize,
    }

    impl ConditionVariable {
        pub const fn new() -> Self {
            ConditionVariable {
                condition: AtomicUsize::new(0),
            }
        }

        #[inline(always)]
        fn key(&self) -> usize {
            &self.condition as *const AtomicUsize as usize
        }

        /// `std::condition_variable::wait(std::unique_lock<std::mutex> &)`.
        fn wait_unique_lock(&self, lock: &MutexLock<'_, PlainMutex>) {
            let mutex: &PlainMutex = lock.mutex().std_mutex();
            assert!(
                lock.owns_lock() && mutex.owned_by_current_thread(),
                "ConditionVariable: wait() without holding the mutex (undefined behavior in C++, ADR-0015)"
            );
            // SAFETY: the key is the address of a field of this object. `validate` and
            // `before_sleep` neither panic nor park; `before_sleep` may unlock (which may
            // unpark a thread waiting for the mutex): the current thread owns the mutex
            // (checked above) and nothing else can release it meanwhile.
            unsafe {
                parking_lot_core::park(
                    self.key(),
                    || {
                        self.condition.fetch_add(1, Ordering::Relaxed);
                        true
                    },
                    || mutex.unlock(),
                    |_, _| {},
                    DEFAULT_PARK_TOKEN,
                    None,
                );
            }
            mutex.lock();
        }

        /// `template <typename BinaryMutexT> void wait(const MutexLock<BinaryMutexT> &p_lock)
        /// const { condition.wait(p_lock._get_lock()); }` — `_get_lock()` exists only for
        /// binary mutexes, so only `MutexLock<BinaryMutex>` is accepted.
        // @godot-symbol: ConditionVariable::wait(const MutexLock<BinaryMutexT> &) const
        #[inline(always)]
        pub fn wait(&self, lock: &MutexLock<'_, PlainMutex>) {
            self.wait_unique_lock(lock._get_lock());
        }

        /// `template <int Tag> void wait(const MutexLock<SafeBinaryMutex<Tag>> &p_lock) const
        /// { condition.wait(p_lock.mutex._get_lock()); }` — waits on this thread's
        /// `std::unique_lock` of the mutex: the mutex is released whatever this thread's
        /// lock count, then taken back.
        // @godot-symbol: ConditionVariable::wait(const MutexLock<SafeBinaryMutex<Tag>> &) const
        #[inline(always)]
        pub fn wait_safe_binary_mutex<const Tag: i32>(
            &self,
            lock: &MutexLock_SafeBinaryMutex<'_, Tag>,
        ) {
            lock.mutex()
                ._get_lock(|unique_lock| self.wait_unique_lock(unique_lock));
        }

        /// Wakes one waiting thread, if any.
        // @godot-symbol: ConditionVariable::notify_one() const
        #[inline(always)]
        pub fn notify_one(&self) {
            // A waiter is counted before it releases its mutex: a thread that changed the
            // condition under that mutex sees it.
            if self.condition.load(Ordering::Relaxed) == 0 {
                return;
            }
            // SAFETY: the key is the address of a field of this object; the callback
            // neither panics nor calls into parking_lot.
            unsafe {
                parking_lot_core::unpark_one(self.key(), |result| {
                    self.condition
                        .fetch_sub(result.unparked_threads, Ordering::Relaxed);
                    DEFAULT_UNPARK_TOKEN
                });
            }
        }

        /// Wakes every waiting thread.
        // @godot-symbol: ConditionVariable::notify_all() const
        #[inline(always)]
        pub fn notify_all(&self) {
            if self.condition.load(Ordering::Relaxed) == 0 {
                return;
            }
            // SAFETY: the key is the address of a field of this object.
            let unparked =
                unsafe { parking_lot_core::unpark_all(self.key(), DEFAULT_UNPARK_TOKEN) };
            self.condition.fetch_sub(unparked, Ordering::Relaxed);
        }
    }
}

// Without threads (C++ `#else // No threads.`): nothing to wait for.
#[cfg(not(feature = "threads"))]
mod imp {
    use crate::os::mutex::{MutexLock, PlainMutex};
    use crate::os::safe_binary_mutex::MutexLock_SafeBinaryMutex;

    #[derive(Debug, Default)]
    pub struct ConditionVariable;

    impl ConditionVariable {
        pub const fn new() -> Self {
            ConditionVariable
        }

        pub fn wait(&self, _lock: &MutexLock<'_, PlainMutex>) {}

        pub fn wait_safe_binary_mutex<const Tag: i32>(
            &self,
            _lock: &MutexLock_SafeBinaryMutex<'_, Tag>,
        ) {
        }

        pub fn notify_one(&self) {}

        pub fn notify_all(&self) {}
    }
}

pub use imp::ConditionVariable;
