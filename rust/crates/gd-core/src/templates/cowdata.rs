//! Port of `core/templates/cowdata.h`: `CowData<T>`, the array with copy-on-write semantics
//! behind `Vector` and `String` (not intended for direct use).
//!
//! - **Layout**: one block of `Memory::alloc_static(…, false)` (no `Memory` header, so it
//!   is not counted by the memory statistics, as in C++):
//!   `[SafeNumeric<USize> refcount][USize capacity][USize size][padding to MAX_ALIGN][T…]`
//!   at the offsets `REF_COUNT_OFFSET`, `CAPACITY_OFFSET`, `SIZE_OFFSET`, `DATA_OFFSET`
//!   (measured by the oracle). `_ptr` points at the data, or is null for an empty array.
//! - **Elements** are relocated by memory moves (`ptr::copy`). The C++ assumes that every
//!   element is trivially relocatable (GH-100509), and every Rust value is.
//! - **Copies** go through `copy_arr_placement` (`memcpy` for a trivially copyable `T`, else
//!   `Clone`), destructions through `destruct_arr_placement`, in the order of the C++.
//! - **Overloads** (ADR-0005): the copy and move assignments are `assign` and
//!   `assign_move`. The move constructor is `take` (it leaves the source empty, as in
//!   C++; a plain Rust move does the same without a source left behind). The
//!   `initializer_list` and `Span` constructors are `from_init_list` and `from_span`.
//!   `append(const CowData &)` is `append_cowdata`. The 2-argument
//!   `_insert_uninitialized` is `_insert_uninitialized_next_capacity`; the 3-argument one
//!   keeps the C++ name, which its `DEV_ASSERT` prints.
//! - **Uninitialized elements** (`resize<false>`): initialized in Rust (ADR-0025, proposed).
//! - **Divergences on undefined behavior**: a capacity whose size in bytes overflows
//!   `size_t` makes the C++ allocate a wrapped (too small) block and write past it; the Rust
//!   panics instead (ADR-0024). `insert` / `push_back` take the element by value: when they
//!   fail, the element is dropped there, where the C++ caller still holds its unmoved
//!   object until its own scope ends (only on an invalid position or an allocation failure).
//! - `ASAN_ENABLED` (`use_asan=yes`, feature `asan`): `_unref` poisons the `CowData` while
//!   the elements are destroyed and skips the `DEBUG_ENABLED` check, as in C++. The feature
//!   needs the address sanitizer runtime (`RUSTFLAGS=-Zsanitizer=address`).
// @godot-unit: core/templates/cowdata

use crate::error::Error;
use crate::error::error_macros::{
    _err_flush_stdout, _err_print_error, ErrorHandlerType, GENERATE_TRAP,
};
use crate::os::memory::{
    Memory, copy_arr_placement, destruct_arr_placement, is_trivially_copyable,
    memnew_arr_placement, memnew_result,
};
use crate::templates::safe_refcount::SafeNumeric;
use crate::templates::span::Span;
use crate::typedefs::{MAX, is_zero_constructible, unlikely};
use core::ffi::c_void;
use core::marker::PhantomData;
use core::ptr::null_mut;

/// `typedef int64_t Size`.
// @godot-symbol: CowData::Size
pub type CowData_Size = i64;
/// `typedef uint64_t USize`.
// @godot-symbol: CowData::USize
pub type CowData_USize = u64;

type Size = CowData_Size;
type USize = CowData_USize;

#[cfg(feature = "asan")]
unsafe extern "C" {
    fn __asan_poison_memory_region(addr: *const c_void, size: usize);
    fn __asan_unpoison_memory_region(addr: *const c_void, size: usize);
}

/// `template <typename T> class CowData`.
// @godot-symbol: CowData
pub struct CowData<T> {
    /// `mutable T *_ptr`: the first element, `DATA_OFFSET` bytes into the block; null when
    /// the array is empty.
    // @godot-symbol: CowData::_ptr
    _ptr: *mut T,
    _marker: PhantomData<T>,
}

// SAFETY: as in C++, handles on one buffer share it through an atomic reference count, and
// each handle owns elements that other threads may read: the elements must be `Send + Sync`.
unsafe impl<T: Send + Sync> Send for CowData<T> {}
// SAFETY: as above.
unsafe impl<T: Send + Sync> Sync for CowData<T> {}

impl<T> CowData<T> {
    // @godot-symbol: CowData::MAX_INT
    pub const MAX_INT: USize = i64::MAX as u64;

    // @godot-symbol: CowData::REF_COUNT_OFFSET
    pub const REF_COUNT_OFFSET: usize = 0;
    // @godot-symbol: CowData::CAPACITY_OFFSET
    pub const CAPACITY_OFFSET: usize = Memory::get_aligned_address(
        Self::REF_COUNT_OFFSET + size_of::<SafeNumeric<USize>>(),
        align_of::<USize>(),
    );
    // @godot-symbol: CowData::SIZE_OFFSET
    pub const SIZE_OFFSET: usize = Memory::get_aligned_address(
        Self::CAPACITY_OFFSET + size_of::<USize>(),
        align_of::<USize>(),
    );
    // @godot-symbol: CowData::DATA_OFFSET
    pub const DATA_OFFSET: usize =
        Memory::get_aligned_address(Self::SIZE_OFFSET + size_of::<USize>(), Memory::MAX_ALIGN);

    /// 1.5x the given size, at least 2 (close to the ideal growth rate of the golden ratio).
    /// The additions wrap, as the C++ `USize` arithmetic does.
    // @godot-symbol: CowData::grow_capacity(USize)
    #[inline(always)]
    pub fn grow_capacity(previous_capacity: USize) -> USize {
        MAX(
            2,
            previous_capacity.wrapping_add(1u64.wrapping_add(previous_capacity) >> 1),
        )
    }

    /// The capacity for `p_size` elements: unchanged if large enough, else grown.
    // @godot-symbol: CowData::next_capacity(USize, USize)
    #[inline(always)]
    pub fn next_capacity(previous_capacity: USize, size: USize) -> USize {
        if previous_capacity < size {
            return MAX(Self::grow_capacity(previous_capacity), size);
        }
        previous_capacity
    }

    /// The capacity after shrinking to `p_size` elements: reduced only below a quarter.
    // @godot-symbol: CowData::smaller_capacity(USize, USize)
    #[inline(always)]
    pub fn smaller_capacity(previous_capacity: USize, size: USize) -> USize {
        if size < previous_capacity >> 2 {
            return Self::grow_capacity(size);
        }
        previous_capacity
    }

    // @godot-symbol: CowData::_get_data_ptr(uint8_t *)
    #[inline(always)]
    fn _get_data_ptr(ptr: *mut u8) -> *mut T {
        ptr.wrapping_add(Self::DATA_OFFSET) as *mut T
    }

    /// Note: Assumes `_ptr != nullptr`.
    // @godot-symbol: CowData::_get_refcount() const
    #[inline(always)]
    fn _get_refcount(&self) -> &SafeNumeric<USize> {
        // SAFETY: `_ptr` is the data of a live block, whose header holds the count.
        unsafe {
            &*((self._ptr as *mut u8)
                .sub(Self::DATA_OFFSET)
                .add(Self::REF_COUNT_OFFSET) as *const SafeNumeric<USize>)
        }
    }

    /// Note: Assumes `_ptr != nullptr`.
    // @godot-symbol: CowData::_get_size() const
    #[inline(always)]
    fn _get_size(&self) -> *mut USize {
        (self._ptr as *mut u8)
            .wrapping_sub(Self::DATA_OFFSET)
            .wrapping_add(Self::SIZE_OFFSET) as *mut USize
    }

    /// Note: Assumes `_ptr != nullptr`.
    // @godot-symbol: CowData::_get_capacity() const
    #[inline(always)]
    fn _get_capacity(&self) -> *mut USize {
        (self._ptr as *mut u8)
            .wrapping_sub(Self::DATA_OFFSET)
            .wrapping_add(Self::CAPACITY_OFFSET) as *mut USize
    }

    /// `p_capacity * sizeof(T) + DATA_OFFSET`: the C++ computes it in `size_t` and wraps,
    /// then writes past the (too small) block; the Rust panics instead (ADR-0024).
    #[inline(always)]
    fn _block_bytes(capacity: USize) -> usize {
        (capacity as usize)
            .checked_mul(size_of::<T>())
            .and_then(|b| b.checked_add(Self::DATA_OFFSET))
            .unwrap_or_else(|| {
                panic!("CowData: the size in bytes of {capacity} elements overflows size_t")
            })
    }

    /// Decrements the reference count; destroys the elements and frees the block when it was
    /// the last reference. After this function, `_ptr` is null.
    // @godot-symbol: CowData::_unref()
    fn _unref(&mut self) {
        if self._ptr.is_null() {
            return;
        }

        if self._get_refcount().decrement() > 0 {
            // Data is still in use elsewhere.
            self._ptr = null_mut();
            return;
        }
        // We had the only reference; destroy the data.

        // First, invalidate our own reference.
        // NOTE: It is required to do so immediately because it must not be observable outside of this
        //       function after refcount has already been reduced to 0.
        // WARNING: It must be done before calling the destructors, because one of them may otherwise
        //          observe it through a reference to us. In this case, it may try to access the buffer,
        //          which is illegal after some of the elements in it have already been destructed, and
        //          may lead to a segmentation fault.
        let current_size = self.size() as USize;
        let prev_ptr = self._ptr;
        self._ptr = null_mut();

        #[cfg(feature = "asan")]
        // SAFETY: `self` is a live object; the sanitizer runtime is linked with this feature.
        unsafe {
            // Access during destruction is illegal in C++, and results in undefined behavior.
            // In address sanitizer builds, we can poison ourselves (_ptr) to catch this.
            __asan_poison_memory_region(self as *const Self as *const c_void, size_of::<Self>());
        }

        // SAFETY: the block held `current_size` live elements and was the last reference.
        unsafe {
            destruct_arr_placement(prev_ptr, current_size as usize);

            // Free Memory.
            Memory::free_static(
                (prev_ptr as *mut u8).sub(Self::DATA_OFFSET) as *mut c_void,
                false,
            );
        }

        #[cfg(feature = "asan")]
        // SAFETY: as above.
        unsafe {
            __asan_unpoison_memory_region(self as *const Self as *const c_void, size_of::<Self>());
        }
        #[cfg(all(not(feature = "asan"), feature = "debug-features"))]
        {
            // In a non-asan build, the best we can do is catch if elements were added during destruction.
            crate::err_fail_cond_msg!(
                !self._ptr.is_null() => "_ptr != nullptr",
                "Internal bug, please report: CowData was modified during destruction."
            );
        }
    }

    /// Shares the buffer of `p_from` (if it can still be referenced), releasing ours.
    // @godot-symbol: CowData::_ref(const CowData<T> &)
    fn _ref(&mut self, from: &CowData<T>) {
        if self._ptr == from._ptr {
            return; // self assign, do nothing.
        }

        // Keep _ptr valid at all times. old_data will unref as it goes out of scope.
        // This isn't strictly necessary but makes us a bit more resilient to multithread misuse.
        let mut old_data = CowData::<T>::new();
        old_data._ptr = self._ptr;

        if !from._ptr.is_null() && from._get_refcount().conditional_increment() > 0 {
            self._ptr = from._ptr;
        } else {
            // New data is null or we cannot copy.
            self._ptr = null_mut();
        }
    }

    /// Allocates a backing array of the given capacity. The reference count is initialized to
    /// 1, size to 0. It is the responsibility of the caller to:
    /// - Ensure _ptr == nullptr
    /// - Ensure p_capacity > 0
    // @godot-symbol: CowData::_alloc_exact(USize)
    fn _alloc_exact(&mut self, capacity: USize) -> Error {
        crate::dev_assert!(self._ptr.is_null() => "!_ptr");

        // SAFETY: the size does not wrap (`_block_bytes`).
        let mem_new = unsafe { Memory::alloc_static::<false>(Self::_block_bytes(capacity), false) }
            as *mut u8;
        crate::err_fail_null_v!(mem_new, Error::ErrOutOfMemory);

        self._ptr = Self::_get_data_ptr(mem_new);

        // SAFETY: the header of the new block (`MAX_ALIGN`-aligned, `DATA_OFFSET` bytes).
        unsafe {
            // If we alloc, we're guaranteed to be the only reference.
            ((self._get_refcount() as *const SafeNumeric<USize>) as *mut SafeNumeric<USize>)
                .write(SafeNumeric::new(1));
            *self._get_size() = 0;
            // The actual capacity is whatever we can stuff into the alloc_size.
            *self._get_capacity() = capacity;
        }

        Error::Ok
    }

    /// Re-allocates the backing array to the given capacity. It is the responsibility of the
    /// caller to:
    /// - Ensure we are the only owner of the backing array
    /// - Ensure p_capacity > 0
    // @godot-symbol: CowData::_realloc_exact(USize)
    fn _realloc_exact(&mut self, capacity: USize) -> Error {
        crate::dev_assert!(!self._ptr.is_null() => "_ptr");

        // SAFETY: our block (sole owner), resized without `Memory` header as allocated; the
        // size does not wrap (`_block_bytes`).
        let mem_new = unsafe {
            Memory::realloc_static(
                (self._ptr as *mut u8).sub(Self::DATA_OFFSET) as *mut c_void,
                Self::_block_bytes(capacity),
                false,
            )
        } as *mut u8;
        crate::err_fail_null_v!(mem_new, Error::ErrOutOfMemory);

        self._ptr = Self::_get_data_ptr(mem_new);

        // If we realloc, we're guaranteed to be the only reference.
        // So the reference was 1 and was copied to be 1 again.
        crate::dev_assert!(self._get_refcount().get() == 1 => "_get_refcount()->get() == 1");
        // The size was also copied from the previous allocation.
        // The actual capacity is whatever we can stuff into the alloc_size.
        // SAFETY: the header of the block.
        unsafe { *self._get_capacity() = capacity };

        Error::Ok
    }

    /// `void operator=(const CowData<T> &p_from)`: `_ref(p_from)`.
    // @godot-symbol: CowData::operator=(const CowData<T> &)
    #[inline]
    pub fn assign(&mut self, from: &CowData<T>) {
        self._ref(from);
    }

    /// `void operator=(CowData<T> &&p_from)`: takes the buffer of `p_from`, which becomes
    /// empty (unless both already share it: then nothing changes).
    // @godot-symbol: CowData::operator=(CowData<T> &&)
    pub fn assign_move(&mut self, from: &mut CowData<T>) {
        if self._ptr == from._ptr {
            return;
        }

        self._unref();
        self._ptr = from._ptr;
        from._ptr = null_mut();
    }

    // @godot-symbol: CowData::ptr() const [[clang::lifetimebound]]
    #[inline(always)]
    pub fn ptr(&self) -> *const T {
        self._ptr
    }

    // @godot-symbol: CowData::size() const
    #[inline(always)]
    pub fn size(&self) -> Size {
        if self._ptr.is_null() {
            0
        } else {
            // SAFETY: the header of a live block.
            unsafe { *self._get_size() as Size }
        }
    }

    // @godot-symbol: CowData::capacity() const
    #[inline(always)]
    pub fn capacity(&self) -> USize {
        if self._ptr.is_null() {
            0
        } else {
            // SAFETY: the header of a live block.
            unsafe { *self._get_capacity() }
        }
    }

    /// The number of handles sharing the buffer (0 when empty). In C++ this method is
    /// ill-formed once instantiated (`!_ptr ? 0 : *_get_refcount()` mixes `int` and
    /// `SafeNumeric<USize>`, measured with the oracle), so no engine code calls it; the Rust
    /// version returns the count, which no C++ program can observe.
    // @godot-symbol: CowData::refcount() const
    #[inline(always)]
    pub fn refcount(&self) -> USize {
        if self._ptr.is_null() {
            0
        } else {
            self._get_refcount().get()
        }
    }

    /// `_unref()`: releases the buffer.
    // @godot-symbol: CowData::clear()
    #[inline(always)]
    pub fn clear(&mut self) {
        self._unref();
    }

    // @godot-symbol: CowData::is_empty() const
    #[inline(always)]
    pub fn is_empty(&self) -> bool {
        self.size() == 0
    }

    /// The element at `p_index`; `CRASH_BAD_INDEX` outside `[0, size())`.
    // @godot-symbol: CowData::get(Size) const [[clang::lifetimebound]]
    #[inline(always)]
    pub fn get(&self, index: Size) -> &T {
        crate::crash_bad_index!(index => "p_index", self.size() => "size()");

        // SAFETY: an element of the live array (checked above).
        unsafe { &*self._ptr.add(index as usize) }
    }

    /// `operator Span<T>() const`.
    // @godot-symbol: CowData::operator Span<type-parameter-0-0>() const [[clang::lifetimebound]]
    #[inline(always)]
    pub fn as_span(&self) -> Span<'_, T> {
        // SAFETY: `size()` elements from `ptr()` (null and 0 when empty), alive while `self` is.
        unsafe { Span::from_raw(self.ptr(), self.size() as u64) }
    }

    /// `operator Span<T>()`.
    // @godot-symbol: CowData::span() const [[clang::lifetimebound]]
    #[inline(always)]
    pub fn span(&self) -> Span<'_, T> {
        self.as_span()
    }

    /// `constexpr CowData()`: empty, no buffer.
    // @godot-symbol: CowData::CowData<T>()
    #[inline(always)]
    pub const fn new() -> Self {
        CowData {
            _ptr: null_mut(),
            _marker: PhantomData,
        }
    }

    /// `CowData(CowData<T> &&p_from)`: takes the buffer of `p_from`, which becomes empty.
    // @godot-symbol: CowData::CowData<T>(CowData<T> &&)
    #[inline(always)]
    pub fn take(from: &mut CowData<T>) -> Self {
        let c = CowData {
            _ptr: from._ptr,
            _marker: PhantomData,
        };
        from._ptr = null_mut();
        c
    }

    /// `CRASH_COND(_alloc_exact(...))` of the two constructors (`cond`: its C++ text), written
    /// out to name the function `CowData` as the C++ `FUNCTION_STR` does in a constructor
    /// (ADR-0012).
    fn _crash_alloc_in_constructor(&mut self, capacity: USize, cond: &str) {
        if unlikely(self._alloc_exact(capacity) != Error::Ok) {
            _err_print_error(
                "CowData",
                file!(),
                line!() as i32,
                &format!("FATAL: Condition \"{cond}\" is true."),
                "",
                false,
                ErrorHandlerType::ErrHandlerError,
            );
            _err_flush_stdout();
            GENERATE_TRAP();
        }
    }
}

impl<T: is_trivially_copyable + Clone + memnew_result> CowData<T> {
    /// Adds a gap of `p_count` new elements at `p_index`, with the capacity `p_capacity`.
    /// After the call, this CowData is the only owner of the buffer, so the new elements are
    /// ready to initialize. Does not modify the size.
    // @godot-symbol: CowData::_insert_uninitialized(USize, USize, USize)
    fn _insert_uninitialized(&mut self, index: USize, count: USize, capacity: USize) -> Error {
        crate::dev_assert!(capacity >= (self.size() as USize).wrapping_add(count) => "p_capacity >= (USize)size() + p_count");

        if self._ptr.is_null() {
            return self._alloc_exact(capacity);
        } else if self._get_refcount().get() == 1 {
            if self.capacity() < capacity {
                // Need to grow.
                crate::return_if_error!(self._realloc_exact(capacity));
            }

            // Relocate elements up (assumes trivial relocatability; see GH-100509).
            if index != self.size() as USize {
                // SAFETY: the block holds `capacity >= size + count` slots; the moved
                // elements stay live, their old slots form the gap.
                unsafe {
                    core::ptr::copy(
                        self._ptr.add(index as usize),
                        self._ptr.add((index + count) as usize),
                        (self.size() as USize - index) as usize,
                    )
                };
            }
        } else {
            // Insert new element by forking.
            // Initialize the data elsewhere first and only swap when it's ready.
            let mut new_data = CowData::<T>::new();

            crate::return_if_error!(new_data._alloc_exact(capacity));

            // SAFETY: the new block holds `capacity >= size + count` slots; ours holds `size`
            // live elements, shared (they are copied, not moved).
            unsafe {
                // Copy over elements.
                copy_arr_placement(new_data._ptr, self._ptr, index as usize);
                copy_arr_placement(
                    new_data._ptr.add((index + count) as usize),
                    self._ptr.add(index as usize),
                    (self.size() as USize - index) as usize,
                );

                *new_data._get_size() = self.size() as USize;
            }
            core::mem::swap(&mut self._ptr, &mut new_data._ptr);
        }

        Error::Ok
    }

    /// `_insert_uninitialized(p_index, p_count, next_capacity(capacity(), size() + p_count))`.
    // @godot-symbol: CowData::_insert_uninitialized(USize, USize)
    #[inline]
    fn _insert_uninitialized_next_capacity(&mut self, index: USize, count: USize) -> Error {
        let capacity =
            Self::next_capacity(self.capacity(), (self.size() as USize).wrapping_add(count));
        self._insert_uninitialized(index, count, capacity)
    }

    /// Removes `p_count` elements at `p_index`, moving the elements behind to accommodate.
    /// After the call, this CowData is the only owner of the buffer.
    // @godot-symbol: CowData::_remove(USize, USize)
    fn _remove(&mut self, index: USize, count: USize) -> Error {
        crate::dev_assert!(!self._ptr.is_null() => "_ptr");
        crate::dev_assert!(index.wrapping_add(count) <= self.size() as USize => "p_index + p_count <= (USize)size()");

        let prev_size = self.size();
        if prev_size as USize == count {
            // Removing all elements.
            self._unref();
            return Error::Ok;
        }

        let new_size = prev_size as USize - count;

        if self._get_refcount().get() == 1 {
            // We're the only owner; remove in-place.

            // SAFETY: elements `[p_index, p_index + p_count)` are live (sole owner); the rest
            // are moved down over them.
            unsafe {
                // Destruct the elements, then relocate the rest down.
                destruct_arr_placement(self._ptr.add(index as usize), count as usize);
                if index != prev_size as USize - count {
                    core::ptr::copy(
                        self._ptr.add((index + count) as usize),
                        self._ptr.add(index as usize),
                        (new_size - index) as usize,
                    );
                }
            }

            // Shrink to fit if necessary.
            let new_capacity = Self::smaller_capacity(self.capacity(), new_size);
            if new_capacity < self.capacity() {
                let err = self._realloc_exact(new_capacity);
                crate::crash_cond!(err != Error::Ok => "err");
            }
        } else {
            // Remove by forking.
            let mut new_data = CowData::<T>::new();

            crate::return_if_error!(
                new_data._alloc_exact(Self::smaller_capacity(self.capacity(), new_size))
            );

            // SAFETY: the new block holds `new_size` slots; ours holds `size` live (shared)
            // elements, copied.
            unsafe {
                // Copy over elements.
                copy_arr_placement(new_data._ptr, self._ptr, index as usize);
                copy_arr_placement(
                    new_data._ptr.add(index as usize),
                    self._ptr.add((index + count) as usize),
                    (self.size() as USize - index - count) as usize,
                );
            }

            core::mem::swap(&mut self._ptr, &mut new_data._ptr);
        }

        // SAFETY: the header of our (sole) block.
        unsafe { *self._get_size() = new_size };

        Error::Ok
    }

    /// Ensures we are the only owners of the backing buffer.
    // @godot-symbol: CowData::_copy_on_write()
    fn _copy_on_write(&mut self) -> Error {
        if self._ptr.is_null() || self._get_refcount().get() == 1 {
            // Nothing to do.
            return Error::Ok;
        }

        // Fork to become the only reference.
        self._insert_uninitialized(self.size() as USize, 0, self.capacity())
    }

    /// The data, writable: forks a shared buffer first (if forking fails, we can only crash).
    // @godot-symbol: CowData::ptrw() [[clang::lifetimebound]]
    #[inline(always)]
    pub fn ptrw(&mut self) -> *mut T {
        // If forking fails, we can only crash.
        crate::crash_cond!(self._copy_on_write() != Error::Ok => "_copy_on_write()");
        self._ptr
    }

    /// `_ptr[p_index] = p_elem`: a copy assignment, `Clone::clone_from` in Rust.
    // @godot-symbol: CowData::set(Size, const T &)
    #[inline(always)]
    pub fn set(&mut self, index: Size, elem: &T) {
        crate::err_fail_index!(index => "p_index", self.size() => "size()");
        // TODO Returning the error would be more appropriate.
        crate::crash_cond!(self._copy_on_write() != Error::Ok => "_copy_on_write()");
        // SAFETY: an element of our live (sole) array, checked above.
        unsafe { (*self._ptr.add(index as usize)).clone_from(elem) };
    }

    /// The element at `p_index`, writable: `CRASH_BAD_INDEX`, then forks a shared buffer.
    // @godot-symbol: CowData::get_m(Size) [[clang::lifetimebound]]
    #[inline(always)]
    pub fn get_m(&mut self, index: Size) -> &mut T {
        crate::crash_bad_index!(index => "p_index", self.size() => "size()");
        // If we fail to fork, all we can do is crash,
        // since the caller may write incorrectly to the unforked array.
        crate::crash_cond!(self._copy_on_write() != Error::Ok => "_copy_on_write()");
        // SAFETY: an element of our live (sole) array, checked above.
        unsafe { &mut *self._ptr.add(index as usize) }
    }

    // @godot-symbol: CowData::remove_at(Size)
    #[inline(always)]
    pub fn remove_at(&mut self, index: Size) {
        crate::err_fail_index!(index => "p_index", self.size() => "size()");
        crate::crash_cond!(self._remove(index as USize, 1) != Error::Ok => "_remove(p_index, 1)");
    }

    /// Inserts `p_val` at `p_pos` (`p_pos == size()` appends).
    // @godot-symbol: CowData::insert(Size, T &&)
    pub fn insert(&mut self, pos: Size, val: T) -> Error {
        let new_size = self.size() + 1;
        crate::err_fail_index_v!(pos => "p_pos", new_size => "new_size", Error::ErrInvalidParameter);

        crate::return_if_error!(self._insert_uninitialized_next_capacity(pos as USize, 1));

        // SAFETY: the gap at `p_pos` (sole owner, capacity for `new_size`).
        unsafe {
            // Create the new element at the given index.
            crate::memnew_placement!(self._ptr.add(pos as usize), val);
            *self._get_size() = new_size as USize;
        }

        Error::Ok
    }

    /// Appends `p_val`. The caller is required to ensure p_val is not in the buffer
    /// (see GH-31736): in Rust, an element of the buffer cannot be moved out of it.
    // @godot-symbol: CowData::push_back(T &&)
    pub fn push_back(&mut self, val: T) -> Error {
        crate::return_if_error!(self._insert_uninitialized_next_capacity(self.size() as USize, 1));

        // SAFETY: the slot after the last element (sole owner, capacity for one more).
        unsafe {
            crate::memnew_placement!(self._ptr.add(self.size() as usize), val);
            *self._get_size() = self.size() as USize + 1;
        }

        Error::Ok
    }

    /// `append(const CowData<T> &p_data)`: an empty array takes a CoW copy of `p_data`.
    // @godot-symbol: CowData::append(const CowData<T> &)
    pub fn append_cowdata(&mut self, data: &CowData<T>) -> Error {
        if self._ptr.is_null() {
            // Grow by making a CoW copy.
            self.assign(data);
            return Error::Ok;
        }
        self.append(data.span())
    }

    /// Appends copies of the elements of `p_span`, which may point inside this array.
    // @godot-symbol: CowData::append(Span<T>)
    pub fn append(&mut self, span: Span<'_, T>) -> Error {
        if span.is_empty() {
            return Error::Ok;
        }
        // If the span points inside our buffer, we need to resolve the index now.
        // Otherwise it might be invalidated on growth.
        let span_in_self = !self._ptr.is_null()
            && span.ptr() >= self._ptr as *const T
            && span.ptr() < self._ptr.wrapping_add(self.size() as usize) as *const T;
        let idx_in_self: Size = if span_in_self {
            // SAFETY: both point into our block.
            unsafe { span.ptr().offset_from(self._ptr) as Size }
        } else {
            -1
        };

        crate::return_if_error!(
            self._insert_uninitialized_next_capacity(self.size() as USize, span.size())
        );
        let span_ptr: *const T = if span_in_self {
            self._ptr.wrapping_add(idx_in_self as usize)
        } else {
            span.ptr()
        };
        // SAFETY: room for `span.size()` elements after the last one (sole owner); the source
        // elements are live (resolved again if they are ours).
        unsafe {
            copy_arr_placement(
                self._ptr.add(self.size() as usize),
                span_ptr,
                span.size() as usize,
            );
            *self._get_size() = self.size() as USize + span.size();
        }
        Error::Ok
    }

    /// `CowData(std::initializer_list<T> p_init)`: copies of the elements.
    // @godot-symbol: CowData::CowData<T>(std::initializer_list<T>)
    pub fn from_init_list(init: &[T]) -> Self {
        let mut c = Self::new();
        if init.is_empty() {
            return c;
        }
        c._crash_alloc_in_constructor(init.len() as USize, "_alloc_exact(p_init.size())");

        // SAFETY: the new block holds `init.len()` slots.
        unsafe {
            copy_arr_placement(c._ptr, init.as_ptr(), init.len());
            *c._get_size() = init.len() as USize;
        }
        c
    }

    /// `explicit CowData(Span<T> p_span)`: copies of the elements.
    // @godot-symbol: CowData::CowData<T>(Span<T>)
    pub fn from_span(span: Span<'_, T>) -> Self {
        let mut c = Self::new();
        if span.is_empty() {
            return c;
        }
        c._crash_alloc_in_constructor(span.size(), "_alloc_exact(p_span.size())");

        // SAFETY: the new block holds `span.size()` slots; the span's elements are live.
        unsafe {
            copy_arr_placement(c._ptr, span.ptr(), span.size() as usize);
            *c._get_size() = span.size();
        }
        c
    }
}

impl<T: is_trivially_copyable + is_zero_constructible + Clone + Default + memnew_result>
    CowData<T>
{
    /// Resizes to `p_size` elements. New elements are constructed with `T()` (`P_INITIALIZE`),
    /// or, where the C++ leaves them uninitialized (`resize<false>`), initialized the same way
    /// (ADR-0025, proposed).
    // @godot-symbol: CowData::resize(Size)
    pub fn resize<const P_INITIALIZE: bool>(&mut self, size: Size) -> Error {
        crate::err_fail_cond_v!(size < 0 => "p_size < 0", Error::ErrInvalidParameter => "ERR_INVALID_PARAMETER");

        let prev_size = self.size();
        if size == prev_size {
            // Caller wants to stay the same size, so we do nothing.
            return Error::Ok;
        }

        if size > prev_size {
            // Caller wants to grow.

            crate::return_if_error!(self._insert_uninitialized_next_capacity(
                prev_size as USize,
                (size - prev_size) as USize
            ));

            // Construct new elements. `resize<false>` leaves them uninitialized in C++; the
            // Rust initializes them as `resize<true>` does (ADR-0025).
            // SAFETY: the new slots after the last element (sole owner, capacity for `p_size`).
            unsafe {
                memnew_arr_placement(
                    self._ptr.add(prev_size as usize),
                    (size - prev_size) as usize,
                );
                *self._get_size() = size as USize;
            }

            Error::Ok
        } else {
            // Caller wants to shrink.
            self._remove(size as USize, (prev_size - size) as USize)
        }
    }
}

// `reserve` warns with `WARN_VERBOSE`, which reads `is_print_verbose_enabled()`
// (core/string/print_string, itself waiting for `OS::is_stdout_verbose()`).
// @godot-wait: CowData::reserve(USize) -- core/error/error_macros, core/string/print_string, core/os/os : WARN_VERBOSE when p_min_capacity < size()
// @godot-wait: CowData::reserve_exact(USize) -- core/error/error_macros, core/string/print_string, core/os/os : reserve<true>(p_capacity)

impl<T> Default for CowData<T> {
    #[inline(always)]
    fn default() -> Self {
        Self::new()
    }
}

/// `CowData(const CowData<T> &p_from)`: `_ref(p_from)` (shares the buffer).
impl<T> Clone for CowData<T> {
    // @godot-symbol: CowData::CowData<T>(const CowData<T> &)
    #[inline(always)]
    fn clone(&self) -> Self {
        let mut c = Self::new();
        c._ref(self);
        c
    }
}

/// `~CowData()`: `_unref()`.
impl<T> Drop for CowData<T> {
    // @godot-symbol: CowData::~CowData<T>()
    #[inline(always)]
    fn drop(&mut self) {
        self._unref();
    }
}

/// `operator Span<T>() const`.
impl<'a, T> From<&'a CowData<T>> for Span<'a, T> {
    #[inline(always)]
    fn from(c: &'a CowData<T>) -> Span<'a, T> {
        c.as_span()
    }
}

// SAFETY: zero-constructing CowData initializes _ptr to nullptr (and thus empty).
// @godot-symbol: is_zero_constructible<CowData<T>>
unsafe impl<T> is_zero_constructible for CowData<T> {
    const VALUE: bool = true;
}
