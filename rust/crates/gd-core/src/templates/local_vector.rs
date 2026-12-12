//! Port of `core/templates/local_vector.h`: `LocalVector<T, U, force_trivial, tight>`, an
//! array-like container with unique ownership (no copy-on-write).
//!
//! - **Memory**: the elements live in one block of `Memory::realloc_static(…, false)`
//!   (`memrealloc`, no header: not counted by the memory statistics, as in C++, ADR-0020),
//!   freed by `Memory::free_static` (`memfree`). They are relocated by memory moves (the C++
//!   assumes trivially relocatable elements, GH-100509; every Rust value is).
//! - **Template parameters**: `U` is the index type ([`LocalVectorIndex`]: `uint32_t` by
//!   default, `uint64_t` in the engine), with the wrapping arithmetic of an unsigned C++
//!   integer. `force_trivial` is omitted: a `static_assert` rejects `true`, so `false` is its
//!   only value. `tight` is the const parameter `TIGHT`.
//! - **Moves** (`data[i] = std::move(data[i + 1])` in `remove_at`, `insert`…): the C++ move
//!   assignment releases the target's value and takes the source's; the Rust drops the
//!   target, then relocates the source bytes, which is the same sequence of releases.
//!   Copies (`push_back(const T &)`, `operator=(Span)`) are `Clone::clone` /
//!   `Clone::clone_from`, in the C++ order.
//! - **Uninitialized elements** (`resize` of a trivially constructible `T`,
//!   `resize_uninitialized`): initialized in Rust (ADR-0025). `resize_uninitialized` keeps
//!   its C++ requirement: a `T` without drop glue (compile-time error otherwise).
//! - **Waiting** (ADR-0019): `reserve` warns with `WARN_VERBOSE` when asked for less than the
//!   size, and `is_print_verbose_enabled()` waits for OS. `push_back`, `_resize` and the
//!   constructors call it with a size above the current one, where that warning is
//!   unreachable (ADR-0027): they use the rest of `reserve` (`_reserve_growing`).
//! - **Overloads** (ADR-0005): `push_back(T &&)` is [`LocalVector::push_back`] and
//!   `push_back(const T &)` [`LocalVector::push_back_copy`]; the `const` overloads of `ptr`,
//!   `begin`, `end` are `ptr_const`, `begin_const`, `end_const`; the assignments are
//!   `assign_span`, `assign` (also `Clone::clone_from`), `assign_move`, `assign_vector`; the
//!   move constructor is `take`, the `initializer_list` and `Span` constructors are
//!   `from_init_list` and `from_span`.
// @godot-unit: core/templates/local_vector

use crate::os::memory::{
    Memory, is_trivially_constructible, is_trivially_copyable, memnew_arr_placement, memnew_result,
};
use crate::templates::sort_array::SortArray;
use crate::templates::span::Span;
use crate::templates::vector::{PlainBytes, Vector};
use crate::typedefs::{Comparator, Compare, is_zero_constructible, unlikely};
use core::ffi::c_void;
use core::marker::PhantomData;
use core::ops::{Index, IndexMut};
use core::ptr;

/// The index type `U` of a `LocalVector`: an unsigned C++ integer, whose arithmetic wraps.
pub trait LocalVectorIndex:
    Copy + Ord + Default + core::fmt::Debug + crate::error::error_macros::CppInt + 'static
{
    const ZERO: Self;
    const ONE: Self;
    const TWO: Self;
    /// The value as an array index (`usize`).
    fn to_usize(self) -> usize;
    /// The value as `uint64_t`.
    fn to_u64(self) -> u64;
    /// The implicit C++ conversion from `uint64_t` (modulo 2^bits).
    fn from_u64(v: u64) -> Self;
    fn wrapping_add(self, rhs: Self) -> Self;
    fn wrapping_sub(self, rhs: Self) -> Self;
    /// `>> 1`.
    fn shr1(self) -> Self;
    /// `/ 2`.
    fn half(self) -> Self;
}
macro_rules! local_vector_index {
    ($($t:ty),*) => { $(
        impl LocalVectorIndex for $t {
            const ZERO: Self = 0;
            const ONE: Self = 1;
            const TWO: Self = 2;
            #[inline(always)]
            fn to_usize(self) -> usize {
                self as usize
            }
            #[inline(always)]
            fn to_u64(self) -> u64 {
                self as u64
            }
            #[inline(always)]
            fn from_u64(v: u64) -> Self {
                v as $t
            }
            #[inline(always)]
            fn wrapping_add(self, rhs: Self) -> Self {
                <$t>::wrapping_add(self, rhs)
            }
            #[inline(always)]
            fn wrapping_sub(self, rhs: Self) -> Self {
                <$t>::wrapping_sub(self, rhs)
            }
            #[inline(always)]
            fn shr1(self) -> Self {
                self >> 1
            }
            #[inline(always)]
            fn half(self) -> Self {
                self / 2
            }
        }
    )* };
}
local_vector_index!(u32, u64);

/// `template <typename T, typename U = uint32_t, bool force_trivial = false, bool tight =
/// false> class LocalVector`. `TIGHT` disables the exponential growth (the capacity is the
/// requested size).
// @godot-symbol: LocalVector
pub struct LocalVector<T, U: LocalVectorIndex = u32, const TIGHT: bool = false> {
    // @godot-symbol: LocalVector::count
    count: U,
    // @godot-symbol: LocalVector::capacity
    capacity: U,
    // @godot-symbol: LocalVector::data
    data: *mut T,
    _marker: PhantomData<T>,
}

/// `template <typename T, typename U = uint32_t> using TightLocalVector = LocalVector<T, U,
/// false, true>;`
// @godot-symbol: TightLocalVector
pub type TightLocalVector<T, U = u32> = LocalVector<T, U, true>;

// SAFETY: the vector owns its elements, as a `Vec` does.
unsafe impl<T: Send, U: LocalVectorIndex, const TIGHT: bool> Send for LocalVector<T, U, TIGHT> {}
// SAFETY: as above.
unsafe impl<T: Sync, U: LocalVectorIndex, const TIGHT: bool> Sync for LocalVector<T, U, TIGHT> {}

/// `struct Iterator` of `LocalVector` (a pointer to an element).
// @godot-symbol: LocalVector::Iterator
pub struct LocalVector_Iterator<T> {
    // @godot-symbol: LocalVector::Iterator::elem_ptr
    elem_ptr: *mut T,
}

impl<T> LocalVector_Iterator<T> {
    // @godot-symbol: LocalVector::Iterator::Iterator(T *)
    #[inline(always)]
    pub fn new(ptr: *mut T) -> Self {
        LocalVector_Iterator { elem_ptr: ptr }
    }

    /// `operator*`.
    ///
    /// # Safety
    /// The iterator points to a live element, which outlives `'a`.
    // @godot-symbol: LocalVector::Iterator::operator*() const
    #[inline(always)]
    pub unsafe fn get<'a>(&self) -> &'a mut T {
        // SAFETY: caller's contract.
        unsafe { &mut *self.elem_ptr }
    }

    // @godot-symbol: LocalVector::Iterator::operator->() const
    #[inline(always)]
    pub fn as_ptr(&self) -> *mut T {
        self.elem_ptr
    }

    // @godot-symbol: LocalVector::Iterator::operator++()
    #[inline(always)]
    pub fn inc(&mut self) -> &mut Self {
        self.elem_ptr = self.elem_ptr.wrapping_add(1);
        self
    }

    // @godot-symbol: LocalVector::Iterator::operator--()
    #[inline(always)]
    pub fn dec(&mut self) -> &mut Self {
        self.elem_ptr = self.elem_ptr.wrapping_sub(1);
        self
    }
}

impl<T> Default for LocalVector_Iterator<T> {
    // @godot-symbol: LocalVector::Iterator::Iterator()
    #[inline(always)]
    fn default() -> Self {
        LocalVector_Iterator {
            elem_ptr: ptr::null_mut(),
        }
    }
}

impl<T> Clone for LocalVector_Iterator<T> {
    // @godot-symbol: LocalVector::Iterator::Iterator(const Iterator &)
    #[inline(always)]
    fn clone(&self) -> Self {
        LocalVector_Iterator {
            elem_ptr: self.elem_ptr,
        }
    }
}

impl<T> PartialEq for LocalVector_Iterator<T> {
    // @godot-symbol: LocalVector::Iterator::operator==(const Iterator &) const
    #[inline(always)]
    fn eq(&self, other: &Self) -> bool {
        self.elem_ptr == other.elem_ptr
    }
    // @godot-symbol: LocalVector::Iterator::operator!=(const Iterator &) const
    #[inline(always)]
    #[allow(clippy::partialeq_ne_impl)]
    fn ne(&self, other: &Self) -> bool {
        self.elem_ptr != other.elem_ptr
    }
}

/// `struct ConstIterator` of `LocalVector` (a pointer to an element).
// @godot-symbol: LocalVector::ConstIterator
pub struct LocalVector_ConstIterator<T> {
    // @godot-symbol: LocalVector::ConstIterator::elem_ptr
    elem_ptr: *const T,
}

impl<T> LocalVector_ConstIterator<T> {
    // @godot-symbol: LocalVector::ConstIterator::ConstIterator(const T *)
    #[inline(always)]
    pub fn new(ptr: *const T) -> Self {
        LocalVector_ConstIterator { elem_ptr: ptr }
    }

    /// `operator*`.
    ///
    /// # Safety
    /// The iterator points to a live element, which outlives `'a`.
    // @godot-symbol: LocalVector::ConstIterator::operator*() const
    #[inline(always)]
    pub unsafe fn get<'a>(&self) -> &'a T {
        // SAFETY: caller's contract.
        unsafe { &*self.elem_ptr }
    }

    // @godot-symbol: LocalVector::ConstIterator::operator->() const
    #[inline(always)]
    pub fn as_ptr(&self) -> *const T {
        self.elem_ptr
    }

    // @godot-symbol: LocalVector::ConstIterator::operator++()
    #[inline(always)]
    pub fn inc(&mut self) -> &mut Self {
        self.elem_ptr = self.elem_ptr.wrapping_add(1);
        self
    }

    // @godot-symbol: LocalVector::ConstIterator::operator--()
    #[inline(always)]
    pub fn dec(&mut self) -> &mut Self {
        self.elem_ptr = self.elem_ptr.wrapping_sub(1);
        self
    }
}

impl<T> Default for LocalVector_ConstIterator<T> {
    // @godot-symbol: LocalVector::ConstIterator::ConstIterator()
    #[inline(always)]
    fn default() -> Self {
        LocalVector_ConstIterator {
            elem_ptr: ptr::null(),
        }
    }
}

impl<T> Clone for LocalVector_ConstIterator<T> {
    // @godot-symbol: LocalVector::ConstIterator::ConstIterator(const ConstIterator &)
    #[inline(always)]
    fn clone(&self) -> Self {
        LocalVector_ConstIterator {
            elem_ptr: self.elem_ptr,
        }
    }
}

impl<T> PartialEq for LocalVector_ConstIterator<T> {
    // @godot-symbol: LocalVector::ConstIterator::operator==(const ConstIterator &) const
    #[inline(always)]
    fn eq(&self, other: &Self) -> bool {
        self.elem_ptr == other.elem_ptr
    }
    // @godot-symbol: LocalVector::ConstIterator::operator!=(const ConstIterator &) const
    #[inline(always)]
    #[allow(clippy::partialeq_ne_impl)]
    fn ne(&self, other: &Self) -> bool {
        self.elem_ptr != other.elem_ptr
    }
}

impl<T, U: LocalVectorIndex, const TIGHT: bool> LocalVector<T, U, TIGHT> {
    /// `LocalVector() = default`: empty, no block.
    // @godot-symbol: LocalVector::LocalVector<T, U, force_trivial, tight>()
    #[inline(always)]
    pub const fn new() -> Self {
        LocalVector {
            count: U::ZERO,
            capacity: U::ZERO,
            data: ptr::null_mut(),
            _marker: PhantomData,
        }
    }

    /// `LocalVector(LocalVector &&p_from)`: takes the block and leaves `from` empty.
    // @godot-symbol: LocalVector::LocalVector<T, U, force_trivial, tight>(LocalVector<T, U, force_trivial, tight> &&)
    #[inline]
    pub fn take(from: &mut Self) -> Self {
        let v = LocalVector {
            count: from.count,
            capacity: from.capacity,
            data: from.data,
            _marker: PhantomData,
        };

        from.data = ptr::null_mut();
        from.count = U::ZERO;
        from.capacity = U::ZERO;
        v
    }

    /// The live elements.
    #[inline(always)]
    fn _elements(&self) -> &[T] {
        if self.data.is_null() {
            &[]
        } else {
            // SAFETY: `count` live elements in our block.
            unsafe { core::slice::from_raw_parts(self.data, self.count.to_usize()) }
        }
    }

    /// The live elements, writable.
    #[inline(always)]
    fn _elements_mut(&mut self) -> &mut [T] {
        if self.data.is_null() {
            &mut []
        } else {
            // SAFETY: `count` live elements in our block, which we own.
            unsafe { core::slice::from_raw_parts_mut(self.data, self.count.to_usize()) }
        }
    }

    /// The live elements, as a slice (Rust iteration).
    #[inline(always)]
    pub fn as_slice(&self) -> &[T] {
        self._elements()
    }

    /// The live elements, writable, as a slice (Rust iteration).
    #[inline(always)]
    pub fn as_mut_slice(&mut self) -> &mut [T] {
        self._elements_mut()
    }

    // @godot-symbol: LocalVector::ptr() [[clang::lifetimebound]]
    #[inline(always)]
    pub fn ptr(&mut self) -> *mut T {
        self.data
    }

    // @godot-symbol: LocalVector::ptr() const [[clang::lifetimebound]]
    #[inline(always)]
    pub fn ptr_const(&self) -> *const T {
        self.data
    }

    // @godot-symbol: LocalVector::size() const
    #[inline(always)]
    pub fn size(&self) -> U {
        self.count
    }

    // @godot-symbol: LocalVector::span() const [[clang::lifetimebound]]
    #[inline(always)]
    pub fn span(&self) -> Span<'_, T> {
        // SAFETY: `count` live elements (or null and 0).
        unsafe { Span::from_raw(self.data, self.count.to_u64()) }
    }

    /// `operator Span<T>() const`: `span()`.
    // @godot-symbol: LocalVector::operator Span<type-parameter-0-0>() const [[clang::lifetimebound]]
    #[inline(always)]
    pub fn as_span(&self) -> Span<'_, T> {
        self.span()
    }

    // @godot-symbol: LocalVector::_clear()
    fn _clear(&mut self) {
        if core::mem::needs_drop::<T>() {
            for i in 0..self.count.to_usize() {
                // SAFETY: element `i` is live; `count` is reset below.
                unsafe { ptr::drop_in_place(self.data.add(i)) };
            }
        }
        self.count = U::ZERO;
    }

    // @godot-symbol: LocalVector::clear()
    #[inline(always)]
    pub fn clear(&mut self) {
        self._clear();
    }

    /// `clear()`, then frees the block.
    // @godot-symbol: LocalVector::reset()
    #[inline]
    pub fn reset(&mut self) {
        self.clear();
        if !self.data.is_null() {
            // SAFETY: our block of `Memory::realloc_static(…, false)`, without live elements.
            unsafe { Memory::free_static(self.data.cast::<c_void>(), false) };
            self.data = ptr::null_mut();
            self.capacity = U::ZERO;
        }
    }

    // @godot-symbol: LocalVector::is_empty() const
    #[inline(always)]
    pub fn is_empty(&self) -> bool {
        self.count == U::ZERO
    }

    // @godot-symbol: LocalVector::get_capacity() const
    #[inline(always)]
    pub fn get_capacity(&self) -> U {
        self.capacity
    }

    /// `reserve(p_size)` without its `WARN_VERBOSE` branch (`p_size < count`), for callers
    /// that ask for more than the size (ADR-0027; `reserve` itself waits for OS).
    fn _reserve_growing(&mut self, size: U) {
        if size > self.capacity {
            if TIGHT {
                self.capacity = size;
            } else {
                // Try 1.5x the current capacity.
                // This ratio was chosen because it is close to the ideal growth rate of the golden ratio.
                // See https://archive.ph/Z2R8w for details.
                self.capacity = U::TWO.max(
                    self.capacity
                        .wrapping_add(U::ONE.wrapping_add(self.capacity).shr1()),
                );
                // If 1.5x growth isn't enough, just use the needed size exactly.
                if size > self.capacity {
                    self.capacity = size;
                }
            }
            // `capacity * sizeof(T)`: a size in bytes that overflows `size_t` makes the C++
            // allocate a wrapped (too small) block and write past it; the Rust panics
            // (ADR-0024).
            let bytes = (self.capacity.to_u64() as usize)
                .checked_mul(size_of::<T>())
                .unwrap_or_else(|| {
                    panic!(
                        "LocalVector: the size in bytes of {:?} elements overflows size_t",
                        self.capacity
                    )
                });
            // SAFETY: our block (or null) of `Memory::realloc_static(…, false)`; the elements
            // are relocated bytewise, as every Rust value can be.
            self.data = unsafe { Memory::realloc_static(self.data.cast::<c_void>(), bytes, false) }
                .cast::<T>();
            crate::crash_cond_msg!(self.data.is_null() => "!data", "Out of memory");
        }
    }

    /// After `reserve(count + 1)`: when `count + 1` wraps (`count` is the largest `U`), the
    /// capacity does not grow and the C++ writes past the block; the Rust panics (ADR-0024).
    #[inline(always)]
    fn _check_room(&self) {
        if self.count >= self.capacity {
            panic!(
                "LocalVector: no room for element {:?} (capacity {:?})",
                self.count, self.capacity
            );
        }
    }

    /// The default `find(p_val)`: `find(p_val, 0)`.
    #[inline(always)]
    fn _find_from_start(&self, val: &T) -> i64
    where
        T: PartialEq,
    {
        self.find(val, 0)
    }

    // @godot-symbol: LocalVector::push_back(T &&)
    #[inline]
    pub fn push_back(&mut self, elem: T) {
        if unlikely(self.count == self.capacity) {
            // STL states that p_elem should never be a self-insertion: in Rust, an element of
            // the vector cannot be moved out of it.
            let local_copy = elem;
            self._reserve_growing(self.count.wrapping_add(U::ONE));
            self._check_room();
            // SAFETY: the slot after the last element (capacity for one more).
            unsafe { ptr::write(self.data.add(self.count.to_usize()), local_copy) };
        } else {
            // SAFETY: as above.
            unsafe { ptr::write(self.data.add(self.count.to_usize()), elem) };
        }
        self.count = self.count.wrapping_add(U::ONE);
    }

    /// `push_back(const T &)`: appends a copy (taken first, see GH-31736).
    // @godot-symbol: LocalVector::push_back(const T &)
    #[inline]
    pub fn push_back_copy(&mut self, elem: &T)
    where
        T: Clone,
    {
        if unlikely(self.count == self.capacity) {
            // Must take a copy instead of a reference (see GH-31736).
            let local_copy = elem.clone();
            self._reserve_growing(self.count.wrapping_add(U::ONE));
            self._check_room();
            // SAFETY: the slot after the last element (capacity for one more).
            unsafe { ptr::write(self.data.add(self.count.to_usize()), local_copy) };
        } else {
            let copy = elem.clone();
            // SAFETY: as above.
            unsafe { ptr::write(self.data.add(self.count.to_usize()), copy) };
        }
        self.count = self.count.wrapping_add(U::ONE);
    }

    /// Removes the element at `p_index`; the following ones move down.
    // @godot-symbol: LocalVector::remove_at(U)
    pub fn remove_at(&mut self, index: U) {
        crate::err_fail_unsigned_index!(index => "p_index", self.count => "count");
        self.count = self.count.wrapping_sub(U::ONE);
        let (i, n) = (index.to_usize(), self.count.to_usize());
        // SAFETY: `data[i] = std::move(data[i + 1])` for each following element: the removed
        // element is released, the others relocated; `data[count]` is then a moved-from slot,
        // whose destruction does nothing.
        unsafe {
            ptr::drop_in_place(self.data.add(i));
            ptr::copy(self.data.add(i + 1), self.data.add(i), n - i);
        }
    }

    /// Removes the item copying the last value into the position of the one to remove. It's
    /// generally faster than `remove_at`.
    // @godot-symbol: LocalVector::remove_at_unordered(U)
    pub fn remove_at_unordered(&mut self, index: U) {
        crate::err_fail_unsigned_index!(index => "p_index", self.count => "count");
        self.count = self.count.wrapping_sub(U::ONE);
        let (i, n) = (index.to_usize(), self.count.to_usize());
        // SAFETY: `data[p_index] = std::move(data[count])` when the removed element is not the
        // last (released, then the last relocated into its slot), then `data[count].~T()`:
        // the moved-from slot, or the removed element when it was the last.
        unsafe {
            ptr::drop_in_place(self.data.add(i));
            if n > i {
                ptr::copy(self.data.add(n), self.data.add(i), 1);
            }
        }
    }

    /// Removes the first element equal to `p_val`; whether there was one.
    // @godot-symbol: LocalVector::erase(const T &)
    #[inline]
    pub fn erase(&mut self, val: &T) -> bool
    where
        T: PartialEq,
    {
        let idx = self._find_from_start(val);
        if idx >= 0 {
            self.remove_at(U::from_u64(idx as u64));
            return true;
        }
        false
    }

    /// Like [`LocalVector::erase`], with `remove_at_unordered`.
    // @godot-symbol: LocalVector::erase_unordered(const T &)
    pub fn erase_unordered(&mut self, val: &T) -> bool
    where
        T: PartialEq,
    {
        let idx = self._find_from_start(val);
        if idx >= 0 {
            self.remove_at_unordered(U::from_u64(idx as u64));
            return true;
        }
        false
    }

    /// Removes every element equal to `p_val` (unordered); how many.
    // @godot-symbol: LocalVector::erase_multiple_unordered(const T &)
    pub fn erase_multiple_unordered(&mut self, val: &T) -> U
    where
        T: PartialEq,
    {
        let mut from = U::ZERO;
        let mut occurrences = U::ZERO;
        loop {
            let idx = self.find(val, from.to_u64() as i64);

            if idx == -1 {
                break;
            }
            self.remove_at_unordered(U::from_u64(idx as u64));
            from = U::from_u64(idx as u64);
            occurrences = occurrences.wrapping_add(U::ONE);
        }
        occurrences
    }

    // @godot-symbol: LocalVector::reverse()
    pub fn reverse(&mut self) {
        let count = self.count.to_usize();
        let half = self.count.half().to_usize();
        let elems = self._elements_mut();
        for i in 0..half {
            elems.swap(i, count - i - 1);
        }
    }

    /// Deprecated alias of [`LocalVector::reverse`] (`#ifndef DISABLE_DEPRECATED`).
    // @godot-symbol: LocalVector::invert()
    #[cfg(feature = "deprecated")]
    #[deprecated(note = "Use reverse() instead")]
    pub fn invert(&mut self) {
        self.reverse();
    }

    /// The first position `>= p_from` of `p_val` (a negative `p_from` counts from the end), or
    /// `-1`.
    // @godot-symbol: LocalVector::find(const T &, int64_t) const
    pub fn find(&self, val: &T, from: i64) -> i64
    where
        T: PartialEq,
    {
        let mut from = from;
        if from < 0 {
            from = (self.size().to_u64() as i64).wrapping_add(from);
        }
        if from < 0 || !crate::error::error_macros::_cpp_lt(from, self.size()) {
            return -1;
        }
        self.span().find(val, from as u64)
    }

    // @godot-symbol: LocalVector::has(const T &) const
    pub fn has(&self, val: &T) -> bool
    where
        T: PartialEq,
    {
        self._find_from_start(val) != -1
    }

    /// Sorts with a default-constructed comparator `C` (`SortArray<T, C>`).
    // @godot-symbol: LocalVector::sort_custom()
    pub fn sort_custom<C: Compare<T> + Default>(&mut self)
    where
        T: Clone,
    {
        let len = self.count;
        if len == U::ZERO {
            return;
        }

        let sorter = SortArray::<T, C>::default();
        let len = len.to_u64() as i64;
        sorter.sort(self._elements_mut(), len);
    }

    /// `sort_custom<Comparator<T>>()` (`operator<`).
    // @godot-symbol: LocalVector::sort()
    pub fn sort(&mut self)
    where
        T: Clone + PartialOrd,
    {
        self.sort_custom::<Comparator<T>>();
    }

    // @godot-symbol: LocalVector::begin() [[clang::lifetimebound]]
    #[inline(always)]
    pub fn begin(&mut self) -> LocalVector_Iterator<T> {
        LocalVector_Iterator::new(self.data)
    }

    // @godot-symbol: LocalVector::end() [[clang::lifetimebound]]
    #[inline(always)]
    pub fn end(&mut self) -> LocalVector_Iterator<T> {
        LocalVector_Iterator::new(self.data.wrapping_add(self.size().to_usize()))
    }

    // @godot-symbol: LocalVector::begin() const [[clang::lifetimebound]]
    #[inline(always)]
    pub fn begin_const(&self) -> LocalVector_ConstIterator<T> {
        LocalVector_ConstIterator::new(self.ptr_const())
    }

    // @godot-symbol: LocalVector::end() const [[clang::lifetimebound]]
    #[inline(always)]
    pub fn end_const(&self) -> LocalVector_ConstIterator<T> {
        LocalVector_ConstIterator::new(self.ptr_const().wrapping_add(self.size().to_usize()))
    }

    /// `operator=(LocalVector &&p_from)`: frees our block and takes `from`'s (nothing when
    /// it is this vector, which a `&mut` cannot be in Rust).
    // @godot-symbol: LocalVector::operator=(LocalVector<T, U, force_trivial, tight> &&)
    pub fn assign_move(&mut self, from: &mut Self) {
        self.reset();

        self.data = from.data;
        self.count = from.count;
        self.capacity = from.capacity;

        from.data = ptr::null_mut();
        from.count = U::ZERO;
        from.capacity = U::ZERO;
    }

    /// The bytes of the elements (`memcpy`), as a `Vector<uint8_t>` (useful to pass stuff
    /// to the GPU or to Variant).
    // @godot-symbol: LocalVector::to_byte_array() const
    pub fn to_byte_array(&self) -> Vector<u8>
    where
        T: PlainBytes,
    {
        let mut ret = Vector::<u8>::new();
        let _ = ret.resize((self.count.to_u64() as usize).wrapping_mul(size_of::<T>()) as i64);
        let w = ret.ptrw();
        if !w.is_null() {
            // SAFETY: `ret` holds `count * sizeof(T)` bytes; the elements are plain bytes.
            unsafe {
                ptr::copy_nonoverlapping(
                    self.data.cast::<u8>(),
                    w,
                    size_of::<T>() * self.count.to_usize(),
                )
            };
        }
        ret
    }
}

impl<T: is_zero_constructible + Default + memnew_result, U: LocalVectorIndex, const TIGHT: bool>
    LocalVector<T, U, TIGHT>
{
    /// Resizes to `p_size` elements: the removed ones are destroyed, the new ones constructed
    /// (`P_INIT`), or, where the C++ leaves them uninitialized, initialized the same way
    /// (ADR-0025).
    // @godot-symbol: LocalVector::_resize(U)
    fn _resize<const P_INIT: bool>(&mut self, size: U) {
        if size < self.count {
            if core::mem::needs_drop::<T>() {
                for i in size.to_usize()..self.count.to_usize() {
                    // SAFETY: element `i` is live; `count` shrinks below.
                    unsafe { ptr::drop_in_place(self.data.add(i)) };
                }
            }
            self.count = size;
        } else if size > self.count {
            self._reserve_growing(size);
            // `memnew_arr_placement` (P_INIT), or uninitialized in C++ (ADR-0025). The C++
            // `static_assert` of the uninitialized branch (a trivially destructible `T`) is
            // checked by `resize_uninitialized`; `resize` takes that branch only for a trivially
            // constructible `T`, which has no drop glue (`is_trivially_constructible`).
            // SAFETY: the new slots after the last element (capacity for `p_size`).
            unsafe {
                memnew_arr_placement(
                    self.data.add(self.count.to_usize()),
                    size.wrapping_sub(self.count).to_usize(),
                )
            };
            self.count = size;
        }
    }

    /// Resize the vector. Elements are initialized (or not) depending on what the default C++
    /// behavior for `T` is: new elements of a trivially constructible `T` are `0` in Rust
    /// (ADR-0025).
    // @godot-symbol: LocalVector::resize(U)
    pub fn resize(&mut self, size: U)
    where
        T: is_trivially_constructible,
    {
        // Don't init when trivially constructible.
        if <T as is_trivially_constructible>::VALUE {
            self._resize::<false>(size);
        } else {
            self._resize::<true>(size);
        }
    }

    /// Resize and set new values to 0 / false / nullptr.
    // @godot-symbol: LocalVector::resize_initialized(U)
    #[inline(always)]
    pub fn resize_initialized(&mut self, size: U) {
        self._resize::<true>(size);
    }

    /// Resize; in C++ the new elements are uninitialized (only for a trivially destructible
    /// `T`), in Rust they are initialized (ADR-0025).
    // @godot-symbol: LocalVector::resize_uninitialized(U)
    #[inline(always)]
    pub fn resize_uninitialized(&mut self, size: U) {
        const {
            assert!(
                !core::mem::needs_drop::<T>(),
                "T must be trivially destructible to resize uninitialized"
            )
        };
        self._resize::<false>(size);
    }

    /// Inserts `p_val` at `p_pos` (`p_pos == size()` appends).
    // @godot-symbol: LocalVector::insert(U, T)
    pub fn insert(&mut self, pos: U, val: T)
    where
        T: is_trivially_constructible,
    {
        crate::err_fail_unsigned_index!(pos => "p_pos", self.count.wrapping_add(U::ONE) => "count + 1");
        if pos == self.count {
            self.push_back(val);
        } else {
            self.resize(self.count.wrapping_add(U::ONE));
            let (p, n) = (pos.to_usize(), self.count.to_usize());
            // SAFETY: `data[i] = std::move(data[i - 1])` from the new last slot down to
            // `p_pos + 1`: the element that `resize` constructed there is released, the others
            // relocated; then `data[p_pos] = std::move(p_val)` fills the moved-from slot.
            unsafe {
                ptr::drop_in_place(self.data.add(n - 1));
                ptr::copy(self.data.add(p), self.data.add(p + 1), n - 1 - p);
                ptr::write(self.data.add(p), val);
            }
        }
    }

    /// Inserts `p_val` at its sorted position (`span().bisect(p_val, false)`).
    // @godot-symbol: LocalVector::ordered_insert(T)
    pub fn ordered_insert(&mut self, val: T)
    where
        T: PartialOrd + is_trivially_constructible,
    {
        let idx = U::from_u64(self.span().bisect_default(&val, false));
        self.insert(idx, val);
    }

    /// `operator=(Span<T> p_from)`: `resize`, then copy assignments.
    // @godot-symbol: LocalVector::operator=(Span<T>)
    pub fn assign_span(&mut self, from: Span<'_, T>)
    where
        T: Clone + is_trivially_constructible,
    {
        self.resize(U::from_u64(from.size()));
        let src = from.as_slice();
        for (dst, s) in self._elements_mut().iter_mut().zip(src) {
            dst.clone_from(s);
        }
    }

    /// `operator=(const LocalVector &p_vector)`: `operator=(p_vector.span())`.
    // @godot-symbol: LocalVector::operator=(const LocalVector<T, U, force_trivial, tight> &)
    pub fn assign(&mut self, vector: &Self)
    where
        T: Clone + is_trivially_constructible,
    {
        self.assign_span(vector.span());
    }

    /// `operator=(Vector<T> &&p_from)`: `resize`, then `data[i] = std::move(p_from[i])`.
    /// `Vector::operator[]` is `const`, so `std::move` gives a `const T &&` and the C++ copies
    /// each element (`clone_from`): `p_from` keeps its elements, and its caller destroys it
    /// later. Hence a reference here.
    // @godot-symbol: LocalVector::operator=(Vector<T> &&)
    pub fn assign_vector(&mut self, from: &Vector<T>)
    where
        T: Clone + is_trivially_constructible,
    {
        self.resize(U::from_u64(from.size() as u64));
        for i in 0..self.count.to_usize() {
            self._elements_mut()[i].clone_from(&from[i as i64]);
        }
    }
}

impl<T: Clone, U: LocalVectorIndex, const TIGHT: bool> LocalVector<T, U, TIGHT> {
    /// `LocalVector(std::initializer_list<T> p_init)`: copies of the elements.
    // @godot-symbol: LocalVector::LocalVector<T, U, force_trivial, tight>(std::initializer_list<T>)
    pub fn from_init_list(init: &[T]) -> Self {
        let mut v = Self::new();
        v._reserve_growing(U::from_u64(init.len() as u64));
        for (i, value) in init.iter().enumerate() {
            // SAFETY: slot `i < capacity`.
            unsafe { ptr::write(v.data.add(i), value.clone()) };
        }
        v.count = U::from_u64(init.len() as u64);
        v
    }

    /// `explicit LocalVector(Span<T> p_span)`: copies of the elements.
    // @godot-symbol: LocalVector::LocalVector<T, U, force_trivial, tight>(Span<T>)
    pub fn from_span(span: Span<'_, T>) -> Self {
        let mut v = Self::new();
        v._reserve_growing(U::from_u64(span.size()));
        for (i, value) in span.as_slice().iter().enumerate() {
            // SAFETY: slot `i < capacity`.
            unsafe { ptr::write(v.data.add(i), value.clone()) };
        }
        v.count = U::from_u64(span.size());
        v
    }
}

// `reserve` warns with `WARN_VERBOSE`, which reads `is_print_verbose_enabled()`
// (core/string/print_string, itself waiting for `OS::is_stdout_verbose()`).
// @godot-wait: LocalVector::reserve(U) -- core/string/print_string, core/os/os : WARN_VERBOSE when p_size < count

impl<T, U: LocalVectorIndex, const TIGHT: bool> Default for LocalVector<T, U, TIGHT> {
    #[inline(always)]
    fn default() -> Self {
        Self::new()
    }
}

/// `explicit LocalVector(const LocalVector &p_vector)`: `LocalVector(p_vector.span())`.
impl<
    T: Clone + is_trivially_constructible + is_zero_constructible + Default + memnew_result,
    U: LocalVectorIndex,
    const TIGHT: bool,
> Clone for LocalVector<T, U, TIGHT>
{
    // @godot-symbol: LocalVector::LocalVector<T, U, force_trivial, tight>(const LocalVector<T, U, force_trivial, tight> &)
    fn clone(&self) -> Self {
        Self::from_span(self.span())
    }

    /// `operator=(const LocalVector &)`.
    fn clone_from(&mut self, source: &Self) {
        self.assign(source);
    }
}

/// `~LocalVector()`: `reset()` when there is a block.
impl<T, U: LocalVectorIndex, const TIGHT: bool> Drop for LocalVector<T, U, TIGHT> {
    // @godot-symbol: LocalVector::~LocalVector<T, U, force_trivial, tight>()
    fn drop(&mut self) {
        if !self.data.is_null() {
            self.reset();
        }
    }
}

/// `CRASH_BAD_UNSIGNED_INDEX(p_index, count)` of both `operator[]`, written out to name the
/// function `operator[]` as the C++ `FUNCTION_STR` does (ADR-0012).
#[inline(always)]
fn _crash_bad_unsigned_index<U: LocalVectorIndex>(index: U, count: U) {
    if unlikely(crate::error::error_macros::_unsigned_index_out_of_bounds(
        index, count,
    )) {
        crate::error::error_macros::_err_print_index_error(
            "operator[]",
            file!(),
            line!() as i32,
            crate::error::error_macros::_as_i64(index),
            crate::error::error_macros::_as_i64(count),
            "p_index",
            "count",
            "",
            false,
            true,
        );
        crate::error::error_macros::_err_flush_stdout();
        crate::error::error_macros::GENERATE_TRAP();
    }
}

/// `const T &operator[](U p_index) const`: `CRASH_BAD_UNSIGNED_INDEX`.
impl<T, U: LocalVectorIndex, const TIGHT: bool> Index<U> for LocalVector<T, U, TIGHT> {
    type Output = T;
    // @godot-symbol: LocalVector::operator[](U) const [[clang::lifetimebound]]
    #[inline(always)]
    fn index(&self, index: U) -> &T {
        _crash_bad_unsigned_index(index, self.count);
        // SAFETY: a live element, checked above.
        unsafe { &*self.data.add(index.to_usize()) }
    }
}

/// `T &operator[](U p_index)`: `CRASH_BAD_UNSIGNED_INDEX`.
impl<T, U: LocalVectorIndex, const TIGHT: bool> IndexMut<U> for LocalVector<T, U, TIGHT> {
    // @godot-symbol: LocalVector::operator[](U) [[clang::lifetimebound]]
    #[inline(always)]
    fn index_mut(&mut self, index: U) -> &mut T {
        _crash_bad_unsigned_index(index, self.count);
        // SAFETY: a live element, checked above.
        unsafe { &mut *self.data.add(index.to_usize()) }
    }
}

impl<'a, T, U: LocalVectorIndex, const TIGHT: bool> From<&'a LocalVector<T, U, TIGHT>>
    for Span<'a, T>
{
    #[inline(always)]
    fn from(v: &'a LocalVector<T, U, TIGHT>) -> Span<'a, T> {
        v.span()
    }
}

impl<T: core::fmt::Debug, U: LocalVectorIndex, const TIGHT: bool> core::fmt::Debug
    for LocalVector<T, U, TIGHT>
{
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_list().entries(self._elements()).finish()
    }
}

// SAFETY: zero-constructing a LocalVector initializes count, capacity and data to 0 (empty).
// @godot-symbol: is_zero_constructible<LocalVector<T, U, force_trivial, tight>>
unsafe impl<T, U: LocalVectorIndex, const TIGHT: bool> is_zero_constructible
    for LocalVector<T, U, TIGHT>
{
    const VALUE: bool = true;
}
// SAFETY: not trivially copyable (it owns its block).
unsafe impl<T, U: LocalVectorIndex, const TIGHT: bool> is_trivially_copyable
    for LocalVector<T, U, TIGHT>
{
    const VALUE: bool = false;
}
// SAFETY: not trivially constructible (it has drop glue).
unsafe impl<T, U: LocalVectorIndex, const TIGHT: bool> is_trivially_constructible
    for LocalVector<T, U, TIGHT>
{
    const VALUE: bool = false;
}
