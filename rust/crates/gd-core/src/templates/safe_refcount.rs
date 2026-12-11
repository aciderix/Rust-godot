//! Port of `core/templates/safe_refcount.h` — explicit atomics: `SafeNumeric<T>`,
//! `SafeFlag`, `SafeRefCount`.
//!
//! Design goals kept from the C++:
//! - no automatic conversions or arithmetic operators, to keep explicit the use of
//!   atomics everywhere;
//! - the first initialization (`new`) is performed without release semantics.
//!
//! `SafeNumeric<T>` is a C++ template over any `T` whose `std::atomic<T>` is always
//! lock-free; one of its methods exists for `T` only if its body compiles for `T`
//! (the engine is built with `-std=gnu++17`):
//! - integers: every method;
//! - `float` / `double`: constructor, `set`, `get`, `exchange_if_greater`,
//!   `conditional_increment` (`std::atomic<float>::fetch_add` is C++20);
//! - enums: constructor, `set`, `get`, `exchange_if_greater`.
//!
//! The traits [`SafeNumericType`], [`SafeNumericCount`] and [`SafeNumericInt`] give the
//! same availability. The arithmetic done on the returned values (`fetch_add(..) + x`)
//! wraps like the reference build, including for signed types (ADR-0016).
// @godot-unit: core/templates/safe_refcount

use core::marker::PhantomData;
use core::mem::ManuallyDrop;
use core::sync::atomic::{
    AtomicBool, AtomicI8, AtomicI16, AtomicI32, AtomicI64, AtomicIsize, AtomicU8, AtomicU16,
    AtomicU32, AtomicU64, AtomicUsize, Ordering,
};

/// Primitive integer that a `std::atomic<T>` stores (the object representation of `T`),
/// with its Rust atomic.
pub trait AtomicRepr: Copy + Eq {
    /// The lock-free atomic of this primitive.
    type Atomic: Send + Sync;
    fn atomic_load(atomic: &Self::Atomic, order: Ordering) -> Self;
    fn atomic_store(atomic: &Self::Atomic, value: Self, order: Ordering);
    /// Compares object representations, as `std::atomic::compare_exchange_weak` does.
    fn atomic_compare_exchange_weak(
        atomic: &Self::Atomic,
        current: Self,
        new: Self,
        success: Ordering,
        failure: Ordering,
    ) -> Result<Self, Self>;
}

macro_rules! atomic_repr {
    ($($t:ty => $a:ty),* $(,)?) => { $(
        impl AtomicRepr for $t {
            type Atomic = $a;
            #[inline(always)]
            fn atomic_load(atomic: &$a, order: Ordering) -> $t {
                atomic.load(order)
            }
            #[inline(always)]
            fn atomic_store(atomic: &$a, value: $t, order: Ordering) {
                atomic.store(value, order)
            }
            #[inline(always)]
            fn atomic_compare_exchange_weak(
                atomic: &$a,
                current: $t,
                new: $t,
                success: Ordering,
                failure: Ordering,
            ) -> Result<$t, $t> {
                atomic.compare_exchange_weak(current, new, success, failure)
            }
        }
    )* };
}
atomic_repr!(
    u8 => AtomicU8, i8 => AtomicI8, u16 => AtomicU16, i16 => AtomicI16,
    u32 => AtomicU32, i32 => AtomicI32, u64 => AtomicU64, i64 => AtomicI64,
    usize => AtomicUsize, isize => AtomicIsize,
);

/// A `T` of `SafeNumeric<T>`: constructor, `set`, `get` (and `exchange_if_greater` if
/// `T: PartialOrd`). Implemented for the integer and floating-point primitives; an enum
/// ported as a Rust `enum` implements it with its `#[repr]` integer.
///
/// `exchange_if_greater` compares with the `PartialOrd` of `T`, which must order like the
/// C++ `>=` on `T`: for an enum, by the value of the underlying integer, which is what
/// `#[derive(PartialOrd)]` does (it orders variants by discriminant value).
///
/// # Safety
/// `Self` and `Self::Repr` must have the same size, `to_repr` must return the object
/// representation of `self` (its bytes, read as `Repr`), and `from_repr` must accept every
/// value `to_repr` returns. [`SafeNumeric::new`] relies on it: it stores the bytes of `T`
/// in the atomic, as `std::atomic<T>` does.
pub unsafe trait SafeNumericType: Copy {
    /// The primitive the atomic stores.
    type Repr: AtomicRepr;
    /// `static_cast<T>(0)`, the default value of the constructor.
    const ZERO: Self;
    fn to_repr(self) -> Self::Repr;
    fn from_repr(repr: Self::Repr) -> Self;
}

/// `T` for which `c == 0` and `c + 1` compile: integers and floating-point numbers
/// (`SafeNumeric::conditional_increment`).
pub trait SafeNumericCount: SafeNumericType + PartialEq {
    /// `c + 1` as the reference build computes it (integers wrap, ADR-0016).
    fn plus_one(self) -> Self;
}

/// Integer `T`: `std::atomic<T>` has `fetch_add`, `fetch_sub`, `fetch_or`, `fetch_and`,
/// `fetch_xor` (wrapping, as C++ atomics are), and the result arithmetic wraps (ADR-0016).
pub trait SafeNumericInt: SafeNumericCount + SafeNumericType<Repr = Self> + AtomicRepr {
    const ONE: Self;
    fn atomic_fetch_add(atomic: &Self::Atomic, value: Self, order: Ordering) -> Self;
    fn atomic_fetch_sub(atomic: &Self::Atomic, value: Self, order: Ordering) -> Self;
    fn atomic_fetch_or(atomic: &Self::Atomic, value: Self, order: Ordering) -> Self;
    fn atomic_fetch_and(atomic: &Self::Atomic, value: Self, order: Ordering) -> Self;
    fn atomic_fetch_xor(atomic: &Self::Atomic, value: Self, order: Ordering) -> Self;
    fn plus(self, value: Self) -> Self;
    fn minus(self, value: Self) -> Self;
}

macro_rules! safe_numeric_int {
    ($($t:ty),* $(,)?) => { $(
        // SAFETY: an integer is its own object representation.
        unsafe impl SafeNumericType for $t {
            type Repr = $t;
            const ZERO: $t = 0;
            #[inline(always)]
            fn to_repr(self) -> $t {
                self
            }
            #[inline(always)]
            fn from_repr(repr: $t) -> $t {
                repr
            }
        }
        impl SafeNumericCount for $t {
            #[inline(always)]
            fn plus_one(self) -> $t {
                self.wrapping_add(1)
            }
        }
        impl SafeNumericInt for $t {
            const ONE: $t = 1;
            #[inline(always)]
            fn atomic_fetch_add(atomic: &Self::Atomic, value: $t, order: Ordering) -> $t {
                atomic.fetch_add(value, order)
            }
            #[inline(always)]
            fn atomic_fetch_sub(atomic: &Self::Atomic, value: $t, order: Ordering) -> $t {
                atomic.fetch_sub(value, order)
            }
            #[inline(always)]
            fn atomic_fetch_or(atomic: &Self::Atomic, value: $t, order: Ordering) -> $t {
                atomic.fetch_or(value, order)
            }
            #[inline(always)]
            fn atomic_fetch_and(atomic: &Self::Atomic, value: $t, order: Ordering) -> $t {
                atomic.fetch_and(value, order)
            }
            #[inline(always)]
            fn atomic_fetch_xor(atomic: &Self::Atomic, value: $t, order: Ordering) -> $t {
                atomic.fetch_xor(value, order)
            }
            #[inline(always)]
            fn plus(self, value: $t) -> $t {
                self.wrapping_add(value)
            }
            #[inline(always)]
            fn minus(self, value: $t) -> $t {
                self.wrapping_sub(value)
            }
        }
    )* };
}
safe_numeric_int!(u8, i8, u16, i16, u32, i32, u64, i64, usize, isize);

macro_rules! safe_numeric_float {
    ($($t:ty => $bits:ty),* $(,)?) => { $(
        // SAFETY: `to_bits` is the object representation of the float, of the same size.
        unsafe impl SafeNumericType for $t {
            type Repr = $bits;
            const ZERO: $t = 0.0;
            #[inline(always)]
            fn to_repr(self) -> $bits {
                self.to_bits()
            }
            #[inline(always)]
            fn from_repr(repr: $bits) -> $t {
                <$t>::from_bits(repr)
            }
        }
        impl SafeNumericCount for $t {
            #[inline(always)]
            fn plus_one(self) -> $t {
                self + 1.0
            }
        }
    )* };
}
safe_numeric_float!(f32 => u32, f64 => u64);

/// The `std::atomic<T>` of a `SafeNumeric<T>`.
pub type AtomicOf<T> = <<T as SafeNumericType>::Repr as AtomicRepr>::Atomic;

/// Reinterprets the bytes of `a` as a `B` in a `const` context.
///
/// # Safety
/// `A` and `B` have the same size and the bytes of `a` are a valid `B`.
const unsafe fn pun<A, B>(a: A) -> B {
    #[repr(C)]
    union Pun<A, B> {
        a: ManuallyDrop<A>,
        b: ManuallyDrop<B>,
    }
    const { assert!(core::mem::size_of::<A>() == core::mem::size_of::<B>()) };
    // SAFETY: same size (checked above); the caller guarantees the bytes are a valid `B`.
    ManuallyDrop::into_inner(unsafe {
        Pun {
            a: ManuallyDrop::new(a),
        }
        .b
    })
}

/// `#define SAFE_NUMERIC_TYPE_PUN_GUARANTEES(m_type)`: these are used in very specific
/// areas of the engine where it's critical that these guarantees are held.
// @godot-symbol: #define SAFE_NUMERIC_TYPE_PUN_GUARANTEES
#[macro_export]
macro_rules! safe_numeric_type_pun_guarantees {
    ($t:ty) => {
        const _: () = {
            use $crate::templates::safe_refcount::{AtomicOf, SafeNumeric};
            assert!(core::mem::size_of::<SafeNumeric<$t>>() == core::mem::size_of::<$t>());
            assert!(core::mem::align_of::<SafeNumeric<$t>>() == core::mem::align_of::<$t>());
            assert!(!core::mem::needs_drop::<AtomicOf<$t>>());
        };
    };
}

/// `#define SAFE_FLAG_TYPE_PUN_GUARANTEES`.
// @godot-symbol: #define SAFE_FLAG_TYPE_PUN_GUARANTEES
#[macro_export]
macro_rules! safe_flag_type_pun_guarantees {
    () => {
        const _: () = {
            use $crate::templates::safe_refcount::SafeFlag;
            assert!(core::mem::size_of::<SafeFlag>() == core::mem::size_of::<bool>());
            assert!(core::mem::align_of::<SafeFlag>() == core::mem::align_of::<bool>());
        };
    };
}

/// `template <typename T> class SafeNumeric` (`static_assert(std::atomic<T>::is_always_lock_free)`:
/// the Rust atomics only exist where they are lock-free).
// @godot-symbol: SafeNumeric
#[repr(transparent)]
pub struct SafeNumeric<T: SafeNumericType> {
    // @godot-symbol: SafeNumeric::value
    value: AtomicOf<T>,
    _t: PhantomData<T>,
}

impl<T: SafeNumericType> SafeNumeric<T> {
    /// `explicit constexpr SafeNumeric(T p_value = static_cast<T>(0))` (the default is
    /// [`Default`]). No release semantics on this first initialization.
    // @godot-symbol: SafeNumeric::SafeNumeric<T>(T)
    #[inline(always)]
    pub const fn new(value: T) -> Self {
        // SAFETY: `SafeNumericType` guarantees that `T` has the size of its `Repr` and that
        // its bytes are a valid `Repr`; each Rust atomic has the size and bit validity of
        // its primitive. `pun` checks the sizes.
        let value = unsafe { pun::<T, AtomicOf<T>>(value) };
        Self {
            value,
            _t: PhantomData,
        }
    }

    // @godot-symbol: SafeNumeric::set(T)
    #[inline(always)]
    pub fn set(&self, value: T) {
        T::Repr::atomic_store(&self.value, value.to_repr(), Ordering::Release);
    }

    // @godot-symbol: SafeNumeric::get() const
    #[inline(always)]
    pub fn get(&self) -> T {
        T::from_repr(T::Repr::atomic_load(&self.value, Ordering::Acquire))
    }
}

impl<T: SafeNumericType> Default for SafeNumeric<T> {
    /// `SafeNumeric()`: `static_cast<T>(0)`.
    #[inline(always)]
    fn default() -> Self {
        Self::new(T::ZERO)
    }
}

impl<T: SafeNumericType + PartialOrd> SafeNumeric<T> {
    /// Stores `value` if it is greater than the current value; returns the value held
    /// afterwards.
    // @godot-symbol: SafeNumeric::exchange_if_greater(T)
    #[inline(always)]
    pub fn exchange_if_greater(&self, value: T) -> T {
        let mut tmp = T::from_repr(T::Repr::atomic_load(&self.value, Ordering::Acquire));
        loop {
            if tmp >= value {
                return tmp; // already greater, or equal
            }
            // `compare_exchange_weak(tmp, p_value, acq_rel)`: the failure order is acquire.
            match T::Repr::atomic_compare_exchange_weak(
                &self.value,
                tmp.to_repr(),
                value.to_repr(),
                Ordering::AcqRel,
                Ordering::Acquire,
            ) {
                Ok(_) => return value,
                Err(current) => tmp = T::from_repr(current),
            }
        }
    }
}

impl<T: SafeNumericCount> SafeNumeric<T> {
    /// Increments unless the value is zero; returns the new value (zero if it was zero).
    // @godot-symbol: SafeNumeric::conditional_increment()
    #[inline(always)]
    pub fn conditional_increment(&self) -> T {
        let mut c = T::from_repr(T::Repr::atomic_load(&self.value, Ordering::Acquire));
        loop {
            if c == T::ZERO {
                return T::ZERO;
            }
            match T::Repr::atomic_compare_exchange_weak(
                &self.value,
                c.to_repr(),
                c.plus_one().to_repr(),
                Ordering::AcqRel,
                Ordering::Acquire,
            ) {
                Ok(_) => return c.plus_one(),
                Err(current) => c = T::from_repr(current),
            }
        }
    }
}

impl<T: SafeNumericInt> SafeNumeric<T> {
    // @godot-symbol: SafeNumeric::increment()
    #[inline(always)]
    pub fn increment(&self) -> T {
        T::atomic_fetch_add(&self.value, T::ONE, Ordering::AcqRel).plus(T::ONE)
    }

    /// Returns the original value instead of the new one.
    // @godot-symbol: SafeNumeric::postincrement()
    #[inline(always)]
    pub fn postincrement(&self) -> T {
        T::atomic_fetch_add(&self.value, T::ONE, Ordering::AcqRel)
    }

    // @godot-symbol: SafeNumeric::decrement()
    #[inline(always)]
    pub fn decrement(&self) -> T {
        T::atomic_fetch_sub(&self.value, T::ONE, Ordering::AcqRel).minus(T::ONE)
    }

    /// Returns the original value instead of the new one.
    // @godot-symbol: SafeNumeric::postdecrement()
    #[inline(always)]
    pub fn postdecrement(&self) -> T {
        T::atomic_fetch_sub(&self.value, T::ONE, Ordering::AcqRel)
    }

    // @godot-symbol: SafeNumeric::add(T)
    #[inline(always)]
    pub fn add(&self, value: T) -> T {
        T::atomic_fetch_add(&self.value, value, Ordering::AcqRel).plus(value)
    }

    /// Returns the original value instead of the new one.
    // @godot-symbol: SafeNumeric::postadd(T)
    #[inline(always)]
    pub fn postadd(&self, value: T) -> T {
        T::atomic_fetch_add(&self.value, value, Ordering::AcqRel)
    }

    // @godot-symbol: SafeNumeric::sub(T)
    #[inline(always)]
    pub fn sub(&self, value: T) -> T {
        T::atomic_fetch_sub(&self.value, value, Ordering::AcqRel).minus(value)
    }

    /// Returns the original value.
    // @godot-symbol: SafeNumeric::bit_or(T)
    #[inline(always)]
    pub fn bit_or(&self, value: T) -> T {
        T::atomic_fetch_or(&self.value, value, Ordering::AcqRel)
    }

    /// Returns the original value.
    // @godot-symbol: SafeNumeric::bit_and(T)
    #[inline(always)]
    pub fn bit_and(&self, value: T) -> T {
        T::atomic_fetch_and(&self.value, value, Ordering::AcqRel)
    }

    /// Returns the original value.
    // @godot-symbol: SafeNumeric::bit_xor(T)
    #[inline(always)]
    pub fn bit_xor(&self, value: T) -> T {
        T::atomic_fetch_xor(&self.value, value, Ordering::AcqRel)
    }

    /// Returns the original value instead of the new one.
    // @godot-symbol: SafeNumeric::postsub(T)
    #[inline(always)]
    pub fn postsub(&self, value: T) -> T {
        T::atomic_fetch_sub(&self.value, value, Ordering::AcqRel)
    }
}

/// `class SafeFlag` (`static_assert(std::atomic_bool::is_always_lock_free)`).
// @godot-symbol: SafeFlag
#[repr(transparent)]
pub struct SafeFlag {
    // @godot-symbol: SafeFlag::flag
    flag: AtomicBool,
}

impl SafeFlag {
    /// `explicit constexpr SafeFlag(bool p_value = false)` (the default is [`Default`]).
    // @godot-symbol: SafeFlag::SafeFlag(bool)
    #[inline(always)]
    pub const fn new(value: bool) -> Self {
        Self {
            flag: AtomicBool::new(value),
        }
    }

    // @godot-symbol: SafeFlag::is_set() const
    #[inline(always)]
    pub fn is_set(&self) -> bool {
        self.flag.load(Ordering::Acquire)
    }

    // @godot-symbol: SafeFlag::set()
    #[inline(always)]
    pub fn set(&self) {
        self.flag.store(true, Ordering::Release);
    }

    // @godot-symbol: SafeFlag::set_if_clear()
    #[inline(always)]
    pub fn set_if_clear(&self) -> bool {
        !self.flag.swap(true, Ordering::AcqRel)
    }

    // @godot-symbol: SafeFlag::clear()
    #[inline(always)]
    pub fn clear(&self) {
        self.flag.store(false, Ordering::Release);
    }

    // @godot-symbol: SafeFlag::clear_if_set()
    #[inline(always)]
    pub fn clear_if_set(&self) -> bool {
        self.flag.swap(false, Ordering::AcqRel)
    }

    // @godot-symbol: SafeFlag::set_to(bool)
    #[inline(always)]
    pub fn set_to(&self, value: bool) {
        self.flag.store(value, Ordering::Release);
    }
}

impl Default for SafeFlag {
    /// `SafeFlag()`: `false`.
    #[inline(always)]
    fn default() -> Self {
        Self::new(false)
    }
}

/// `class SafeRefCount` (a `uint32_t` in memory, like the C++ class).
// @godot-symbol: SafeRefCount
#[derive(Default)]
#[repr(transparent)]
pub struct SafeRefCount {
    // @godot-symbol: SafeRefCount::count
    count: SafeNumeric<u32>,
}

impl SafeRefCount {
    /// The implicit default constructor (count 0), usable in `const` contexts.
    #[inline(always)]
    pub const fn new() -> Self {
        Self {
            count: SafeNumeric::new(0),
        }
    }

    /// `DEV_ENABLED` only. This won't catch every misuse, but it's better than nothing.
    #[cfg(feature = "dev")]
    #[inline(always)]
    fn _check_unref_safety(&self) {
        crate::crash_cond_msg!(
            self.count.get() == 0 => "count.get() == 0",
            "Trying to unreference a SafeRefCount which is already zero is wrong and a symptom of it being misused.\nUpon a SafeRefCount reaching zero any object whose lifetime is tied to it, as well as the ref count itself, must be destroyed.\nMoreover, to guarantee that, no multiple threads should be racing to do the final unreferencing to zero."
        );
    }

    /// `ref()`; `true` on success. The C++ name is a Rust keyword: raw identifier.
    // @godot-symbol: SafeRefCount::ref()
    #[inline(always)]
    pub fn r#ref(&self) -> bool {
        self.count.conditional_increment() != 0
    }

    /// Non-zero on success.
    // @godot-symbol: SafeRefCount::refval()
    #[inline(always)]
    pub fn refval(&self) -> u32 {
        self.count.conditional_increment()
    }

    /// `true` if must be disposed of.
    // @godot-symbol: SafeRefCount::unref()
    #[inline(always)]
    pub fn unref(&self) -> bool {
        #[cfg(feature = "dev")]
        self._check_unref_safety();
        self.count.decrement() == 0
    }

    /// 0 if must be disposed of.
    // @godot-symbol: SafeRefCount::unrefval()
    #[inline(always)]
    pub fn unrefval(&self) -> u32 {
        #[cfg(feature = "dev")]
        self._check_unref_safety();
        self.count.decrement()
    }

    // @godot-symbol: SafeRefCount::get() const
    #[inline(always)]
    pub fn get(&self) -> u32 {
        self.count.get()
    }

    /// `init(uint32_t p_value = 1)`: the C++ default argument is 1.
    // @godot-symbol: SafeRefCount::init(uint32_t)
    #[inline(always)]
    pub fn init(&self, value: u32) {
        self.count.set(value);
    }
}
