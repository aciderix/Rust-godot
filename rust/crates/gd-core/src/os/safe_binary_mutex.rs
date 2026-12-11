//! Port of `core/os/safe_binary_mutex.h`: `SafeBinaryMutex<Tag>`, a binary mutex (so it
//! can be used with a condition variable) whose recursion is simulated by a lock count
//! kept per thread, and its `MutexLock` specialization (ADR-0005:
//! `MutexLock<SafeBinaryMutex<Tag>>` → `MutexLock_SafeBinaryMutex<'a, Tag>`).
//!
//! In C++ the per-thread data is a `static thread_local TLSData tls_data` member of the
//! template that every user defines for its `Tag`, bound to the one object of that `Tag`:
//! `template <> thread_local SafeBinaryMutex<T>::TLSData SafeBinaryMutex<T>::tls_data(obj);`.
//! Rust has no generic statics (ADR-0014 §6): the user declares the `thread_local!`
//! (initialized with `SafeBinaryMutex_TLSData::new(&OBJ)`) and gives it to the constructor
//! (`SafeBinaryMutex::new(&TLS)`), which keeps a reference to it. As in C++, every
//! operation goes through that thread-local data: the lock count, and a deferred
//! `std::unique_lock` (`MutexLock::new_deferred`, ADR-0015) on the mutex of the object the
//! data was bound to — whatever object of the same `Tag` it is called on.
//!
//! Without `THREADS_ENABLED` (feature `threads` off) every operation does nothing and
//! there is no `_get_lock()`, as in the C++ `#else` branch.
// @godot-unit: core/os/safe_binary_mutex

#[cfg(feature = "threads")]
mod imp {
    use crate::error::error_macros::{
        _err_flush_stdout, _err_print_error, DEV_ENABLED, ErrorHandlerType, GENERATE_TRAP,
    };
    use crate::os::mutex::{MutexImpl, MutexLock, PlainMutex};
    use crate::typedefs::unlikely;
    use core::cell::Cell;
    use std::thread::LocalKey;

    /// `using StdMutexType = THREADING_NAMESPACE::mutex;` (`std::mutex`).
    // @godot-symbol: SafeBinaryMutex::StdMutexType
    pub type SafeBinaryMutex_StdMutexType = PlainMutex;

    /// `template <int Tag> class SafeBinaryMutex`.
    ///
    /// Only one object of each `Tag` may exist (its thread-local data is shared by every
    /// object of the `Tag`): tags must be unique in the engine.
    // @godot-symbol: SafeBinaryMutex
    pub struct SafeBinaryMutex<const Tag: i32> {
        /// The `std::mutex`, held in the `MutexImpl` wrapper that `MutexLock` (the Rust
        /// model of `std::unique_lock`) is bound to.
        // @godot-symbol: SafeBinaryMutex::mutex
        mutex: MutexImpl<SafeBinaryMutex_StdMutexType>,
        /// The `static thread_local TLSData tls_data` of this `Tag`, declared by the user.
        // @godot-symbol: SafeBinaryMutex::tls_data
        tls_data: &'static LocalKey<SafeBinaryMutex_TLSData<Tag>>,
    }

    /// `struct SafeBinaryMutex<Tag>::TLSData`: the state of the mutex for one thread.
    // @godot-symbol: SafeBinaryMutex::TLSData
    pub struct SafeBinaryMutex_TLSData<const Tag: i32> {
        /// `std::unique_lock<std::mutex>`, created unlocked (`std::defer_lock`). When the
        /// thread ends while it owns the mutex, dropping it unlocks the mutex, as the
        /// `std::unique_lock` destructor does.
        // @godot-symbol: SafeBinaryMutex::TLSData::lock
        lock: MutexLock<'static, SafeBinaryMutex_StdMutexType>,
        /// `uint32_t count = 0`: wraps around like the C++ `uint32_t`.
        // @godot-symbol: SafeBinaryMutex::TLSData::count
        count: Cell<u32>,
    }

    impl<const Tag: i32> SafeBinaryMutex_TLSData<Tag> {
        /// `TLSData(SafeBinaryMutex<Tag> &p_mutex) : lock(p_mutex.mutex, defer_lock) {}`.
        // @godot-symbol: SafeBinaryMutex::TLSData::TLSData(SafeBinaryMutex<Tag> &)
        pub const fn new(mutex: &'static SafeBinaryMutex<Tag>) -> Self {
            SafeBinaryMutex_TLSData {
                lock: MutexLock::new_deferred(&mutex.mutex),
                count: Cell::new(0),
            }
        }
    }

    impl<const Tag: i32> SafeBinaryMutex<Tag> {
        /// `SafeBinaryMutex()`. `tls_data` is the thread-local the user declared for this
        /// `Tag` (the C++ static member, defined by explicit specialization).
        // @godot-symbol: SafeBinaryMutex::SafeBinaryMutex<Tag>()
        #[inline(always)]
        pub const fn new(tls_data: &'static LocalKey<SafeBinaryMutex_TLSData<Tag>>) -> Self {
            SafeBinaryMutex {
                mutex: MutexImpl::new(),
                tls_data,
            }
        }

        /// `if (++tls_data.count == 1) { tls_data.lock.lock(); }`
        // @godot-symbol: SafeBinaryMutex::lock() const
        #[inline(always)]
        pub fn lock(&self) {
            self.tls_data.with(|tls_data| {
                let count = tls_data.count.get().wrapping_add(1);
                tls_data.count.set(count);
                if count == 1 {
                    // std::unique_lock::lock()
                    tls_data.lock.temp_relock();
                }
            });
        }

        /// `DEV_ASSERT(tls_data.count); if (--tls_data.count == 0) { tls_data.lock.unlock(); }`
        // @godot-symbol: SafeBinaryMutex::unlock() const
        #[inline(always)]
        pub fn unlock(&self) {
            let count = self.tls_data.with(|tls_data| tls_data.count.get());
            crate::dev_assert!(count != 0 => "tls_data.count");
            self.tls_data.with(|tls_data| {
                let count = tls_data.count.get().wrapping_sub(1);
                tls_data.count.set(count);
                if count == 0 {
                    // std::unique_lock::unlock()
                    tls_data.lock.temp_unlock();
                }
            });
        }

        /// `_get_lock()`: this thread's `std::unique_lock` on the mutex (for condition
        /// variables and `WorkerThreadPool`). Thread-local data cannot be lent out of its
        /// accessor in Rust: the lock is given to `f` (ADR-0014 §6).
        // @godot-symbol: SafeBinaryMutex::_get_lock() const
        #[inline(always)]
        pub fn _get_lock<R>(
            &self,
            f: impl FnOnce(&MutexLock<'static, SafeBinaryMutex_StdMutexType>) -> R,
        ) -> R {
            self.tls_data.with(|tls_data| f(&tls_data.lock))
        }
    }

    impl<const Tag: i32> Drop for SafeBinaryMutex<Tag> {
        /// `~SafeBinaryMutex()`: `DEV_ASSERT(!tls_data.count)` — the destroying thread must
        /// not hold the mutex. Written out to name the function `~SafeBinaryMutex`, as the
        /// C++ `FUNCTION_STR` does (ADR-0012).
        // @godot-symbol: SafeBinaryMutex::~SafeBinaryMutex<Tag>()
        fn drop(&mut self) {
            let count = self.tls_data.with(|tls_data| tls_data.count.get());
            if DEV_ENABLED && unlikely(count != 0) {
                _err_print_error(
                    "~SafeBinaryMutex",
                    file!(),
                    line!() as i32,
                    "FATAL: DEV_ASSERT failed  \"!tls_data.count\" is false.",
                    "",
                    false,
                    ErrorHandlerType::ErrHandlerError,
                );
                _err_flush_stdout();
                GENERATE_TRAP();
            }
        }
    }

    /// `template <int Tag> class MutexLock<SafeBinaryMutex<Tag>>`: locks the mutex in its
    /// constructor and unlocks it in its destructor, through the count of the mutex (it
    /// does not track whether it holds the mutex: after `temp_unlock()`, the destructor
    /// still unlocks, as in C++).
    // @godot-symbol: MutexLock<SafeBinaryMutex<Tag>>
    #[must_use = "the lock is released at once if it is not bound to a variable"]
    pub struct MutexLock_SafeBinaryMutex<'a, const Tag: i32> {
        // @godot-symbol: MutexLock<SafeBinaryMutex<Tag>>::mutex
        mutex: &'a SafeBinaryMutex<Tag>,
    }

    impl<'a, const Tag: i32> MutexLock_SafeBinaryMutex<'a, Tag> {
        // @godot-symbol: MutexLock<SafeBinaryMutex<Tag>>::MutexLock<SafeBinaryMutex<Tag> >(const SafeBinaryMutex<Tag> &)
        pub fn new(mutex: &'a SafeBinaryMutex<Tag>) -> Self {
            mutex.lock();
            MutexLock_SafeBinaryMutex { mutex }
        }

        // @godot-symbol: MutexLock<SafeBinaryMutex<Tag>>::temp_relock() const
        #[inline(always)]
        pub fn temp_relock(&self) {
            self.mutex.lock();
        }

        // @godot-symbol: MutexLock<SafeBinaryMutex<Tag>>::temp_unlock() const
        #[inline(always)]
        pub fn temp_unlock(&self) {
            self.mutex.unlock();
        }

        /// The mutex (C++: a private member read by the friend `ConditionVariable`).
        pub fn mutex(&self) -> &'a SafeBinaryMutex<Tag> {
            self.mutex
        }
    }

    impl<const Tag: i32> Drop for MutexLock_SafeBinaryMutex<'_, Tag> {
        // @godot-symbol: MutexLock<SafeBinaryMutex<Tag>>::~MutexLock<SafeBinaryMutex<Tag> >()
        fn drop(&mut self) {
            self.mutex.unlock();
        }
    }
}

// Without threads (C++ `#else // No threads.`): no mutex, no count, no destructors and no
// `_get_lock()`; the thread-local data has only its constructor. Same construction calls
// as with threads, so user code is identical in both configurations.
#[cfg(not(feature = "threads"))]
mod imp {
    use core::marker::PhantomData;
    use std::thread::LocalKey;

    pub struct SafeBinaryMutex<const Tag: i32>;

    pub struct SafeBinaryMutex_TLSData<const Tag: i32>;

    impl<const Tag: i32> SafeBinaryMutex_TLSData<Tag> {
        pub const fn new(_mutex: &'static SafeBinaryMutex<Tag>) -> Self {
            SafeBinaryMutex_TLSData
        }
    }

    impl<const Tag: i32> SafeBinaryMutex<Tag> {
        pub const fn new(_tls_data: &'static LocalKey<SafeBinaryMutex_TLSData<Tag>>) -> Self {
            SafeBinaryMutex
        }

        pub fn lock(&self) {}

        pub fn unlock(&self) {}
    }

    #[must_use = "the lock is released at once if it is not bound to a variable"]
    pub struct MutexLock_SafeBinaryMutex<'a, const Tag: i32>(PhantomData<&'a SafeBinaryMutex<Tag>>);

    impl<'a, const Tag: i32> MutexLock_SafeBinaryMutex<'a, Tag> {
        pub fn new(_mutex: &'a SafeBinaryMutex<Tag>) -> Self {
            MutexLock_SafeBinaryMutex(PhantomData)
        }

        pub fn temp_relock(&self) {}

        pub fn temp_unlock(&self) {}
    }
}

#[cfg(feature = "threads")]
pub use imp::SafeBinaryMutex_StdMutexType;
pub use imp::{MutexLock_SafeBinaryMutex, SafeBinaryMutex, SafeBinaryMutex_TLSData};
