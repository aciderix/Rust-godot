//! Port of `core/os/semaphore.h`: `Semaphore` (a counter, a mutex and a condition
//! variable; ADR-0015: `parking_lot`). Without `THREADS_ENABLED` (feature `threads` off)
//! the C++ class does nothing and `try_wait()` returns `true`: same here.
//!
//! With `DEBUG_ENABLED`, the destructor warns when threads still wait on the semaphore (the
//! C++ also leaks its condition variable then, a countermeasure against undefined behavior
//! that a `parking_lot::Condvar`, without destructor, does not need). In safe Rust a
//! waiting thread holds a borrow of the semaphore, so it cannot be dropped meanwhile; the
//! check is kept for unsafe code.
// @godot-unit: core/os/semaphore
// @godot-na: #define THREADING_NAMESPACE -- selects std:: vs mingw_stdthread:: in C++; Rust threads are portable (ADR-0014)
// @godot-na: #define MINGW_STDTHREAD_REDUNDANCY_WARNING -- mingw-std-threads configuration, no Rust equivalent needed (ADR-0014)

#[cfg(feature = "threads")]
mod imp {
    #[cfg(feature = "debug-features")]
    use crate::error::error_macros::{_err_print_error, ErrorHandlerType};

    /// The fields guarded by `mutex`.
    #[derive(Debug, Default)]
    struct Guarded {
        // @godot-symbol: Semaphore::count
        count: u32, // Initialized as locked.
        // @godot-symbol: Semaphore::awaiters
        #[cfg(feature = "debug-features")]
        awaiters: u32,
    }

    /// `class Semaphore`.
    // @godot-symbol: Semaphore
    #[derive(Debug, Default)]
    pub struct Semaphore {
        // @godot-symbol: Semaphore::mutex
        mutex: parking_lot::Mutex<Guarded>,
        // @godot-symbol: Semaphore::condition
        condition: parking_lot::Condvar,
    }

    impl Semaphore {
        /// A semaphore with a count of 0 (locked).
        pub const fn new() -> Self {
            Semaphore {
                mutex: parking_lot::const_mutex(Guarded {
                    count: 0,
                    #[cfg(feature = "debug-features")]
                    awaiters: 0,
                }),
                condition: parking_lot::Condvar::new(),
            }
        }

        /// `post(uint32_t p_count = 1)`: adds `count` (modulo 2^32, as the C++ `uint32_t`)
        /// and wakes one waiter per unit.
        // @godot-symbol: Semaphore::post(uint32_t) const
        #[inline(always)]
        pub fn post(&self, count: u32) {
            let mut lock = self.mutex.lock();
            lock.count = lock.count.wrapping_add(count);
            for _ in 0..count {
                // `notify_one()` per unit. Once it wakes nobody, the remaining calls would
                // not either: a thread can only start waiting with the mutex, held here.
                if !self.condition.notify_one() {
                    break;
                }
            }
        }

        /// Blocks until the count is non-zero, then decrements it.
        // @godot-symbol: Semaphore::wait() const
        #[inline(always)]
        pub fn wait(&self) {
            let mut lock = self.mutex.lock();
            #[cfg(feature = "debug-features")]
            {
                lock.awaiters += 1;
            }
            while lock.count == 0 {
                // Handle spurious wake-ups.
                self.condition.wait(&mut lock);
            }
            lock.count -= 1;
            #[cfg(feature = "debug-features")]
            {
                lock.awaiters -= 1;
            }
        }

        /// Decrements the count if it is non-zero.
        // @godot-symbol: Semaphore::try_wait() const
        #[inline(always)]
        pub fn try_wait(&self) -> bool {
            let mut lock = self.mutex.lock();
            if lock.count != 0 {
                lock.count -= 1;
                true
            } else {
                false
            }
        }

        /// Test support: counts one more waiter without waiting, to reach the warning of the
        /// destructor, which only unsafe code could otherwise reach in Rust (a waiting thread
        /// borrows the semaphore).
        #[cfg(feature = "debug-features")]
        #[doc(hidden)]
        pub fn _test_add_awaiter(&self) {
            self.mutex.lock().awaiters += 1;
        }

        /// The `DEBUG_ENABLED` destructor body.
        #[cfg(feature = "debug-features")]
        fn destroy(&mut self) {
            // Destroying a condition variable when not all threads waiting on it have been
            // notified invokes undefined behavior (C++ comment): there should not be any
            // threads at any stage of the waiting by the time the semaphore is destroyed.
            let awaiters = self.mutex.get_mut().awaiters;
            if awaiters != 0 {
                // `WARN_PRINT` in `~Semaphore`: FUNCTION_STR is "~Semaphore" (ADR-0012).
                _err_print_error(
                    "~Semaphore",
                    file!(),
                    line!() as i32,
                    "A Semaphore object is being destroyed while one or more threads are still waiting on it.\nPlease call post() on it as necessary to prevent such a situation and so ensure correct cleanup.",
                    "",
                    false,
                    ErrorHandlerType::ErrHandlerWarning,
                );
                // And now, the hacky countermeasure (i.e., leak the condition variable): the
                // C++ re-constructs it in place so that its destructor never runs. A
                // `parking_lot::Condvar` has no destructor: there is nothing to leak.
            }
        }
    }

    #[cfg(feature = "debug-features")]
    impl Drop for Semaphore {
        // @godot-symbol: Semaphore::~Semaphore() noexcept
        fn drop(&mut self) {
            self.destroy();
        }
    }
}

#[cfg(not(feature = "threads"))]
mod imp {
    /// `class Semaphore` without `THREADS_ENABLED`: no state, no effect (the symbols are
    /// marked on the threaded version above).
    #[derive(Debug, Default)]
    pub struct Semaphore;

    impl Semaphore {
        pub const fn new() -> Self {
            Semaphore
        }
        /// `void post(uint32_t p_count = 1) const {}`.
        pub fn post(&self, _count: u32) {}
        /// `void wait() const {}`.
        pub fn wait(&self) {}
        /// `bool try_wait() const { return true; }`.
        pub fn try_wait(&self) -> bool {
            true
        }
    }
}

pub use imp::Semaphore;
