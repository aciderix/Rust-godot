//! Port of `core/templates/vector.h`: `Vector<T>`, the array with copy-on-write semantics
//! over [`CowData`], and `VectorWriteProxy`.
//!
//! - **Overloads** (ADR-0005): `get(Size) const` is `get` (a reference); the non-const
//!   `T get(Size)`, which returns a copy, is `get_owned`. `begin()` / `end()` are the
//!   non-const versions (they fork a shared buffer, `ptrw()`); `begin_const()` /
//!   `end_const()` are the const ones. The copy and move assignments are `assign` and
//!   `assign_move`, the move constructor `take`. The `initializer_list` and `Span`
//!   constructors are `from_init_list` and `from_span`. `append_array(Span<T>)` is
//!   `append_array_span`.
//! - **Default arguments** are passed explicitly: `find(val, 0)`, `rfind(val, -1)`,
//!   `slice(begin, CowData::<T>::MAX_INT as Size)`. `sort_custom` takes the comparator object
//!   (C++: built from `p_args`) and its `Validate` parameter.
//! - **`write`**: in C++, an empty member whose `operator[]` casts `this` back to the
//!   `Vector`. A Rust reference to a zero-sized field does not give access to the rest of
//!   the object, so `write()` returns a proxy that holds the vector.
//! - **Iterators** are the C++ pointer wrappers (`Vector_Iterator`, `Vector_ConstIterator`).
//!   Dereferencing one is `unsafe`, as in C++ the caller keeps it within `[begin, end)`.
//!   For Rust loops, `iter()` / `iter_mut()` / `&Vector` give slice iterators over the same
//!   elements (`iter_mut()` forks, like `begin()`).
//! - `resize` keeps the C++ choice between `resize<true>` and `resize<false>`. The new
//!   elements are initialized in both cases (ADR-0025).
//! - `to_byte_array` copies the bytes of the elements (`memcpy` in C++). In Rust it is
//!   limited to [`PlainBytes`] types, whose bytes are all initialized; a type with padding
//!   bytes would read uninitialized memory.
// @godot-unit: core/templates/vector

use crate::error::Error;
use crate::error::error_macros::{_err_flush_stdout, _err_print_index_error, GENERATE_TRAP};
use crate::os::memory::{is_trivially_constructible, is_trivially_constructible_v};
use crate::os::memory::{is_trivially_copyable, memnew_result};
use crate::templates::cowdata::{CowData, CowData_Size, CowData_USize};
use crate::templates::sort_array::{SORT_ARRAY_VALIDATE_ENABLED, SortArray};
use crate::templates::span::{Span, SpanEq};
use crate::typedefs::{CLAMP, Comparator, Compare, is_zero_constructible, unlikely};
use core::marker::PhantomData;
use core::ops::{Index, IndexMut};

/// `typedef typename CowData<T>::Size Size`.
// @godot-symbol: Vector::Size
pub type Vector_Size = CowData_Size;
/// `typedef typename CowData<T>::USize USize`.
// @godot-symbol: Vector::USize
pub type Vector_USize = CowData_USize;

type Size = Vector_Size;
type USize = Vector_USize;

/// Element types whose bytes are all initialized (no padding), which [`Vector::to_byte_array`]
/// copies as bytes.
///
/// # Safety
/// Every byte of every value of the type is initialized: no padding, no uninitialized bytes.
pub unsafe trait PlainBytes: Copy {}

macro_rules! plain_bytes {
    ($($t:ty),* $(,)?) => { $(
        // SAFETY: a primitive without padding.
        unsafe impl PlainBytes for $t {}
    )* };
}
plain_bytes!(
    bool, char, i8, i16, i32, i64, i128, isize, u8, u16, u32, u64, u128, usize, f32, f64
);

/// `template <typename T> class VectorWriteProxy`: `vector.write()[i]` gives the element
/// `i`, writable (the buffer is forked first if it is shared).
// @godot-symbol: VectorWriteProxy
pub struct VectorWriteProxy<'a, T> {
    vector: *mut Vector<T>,
    _vector: PhantomData<&'a mut Vector<T>>,
}

impl<T: is_trivially_copyable + Clone + memnew_result> VectorWriteProxy<'_, T> {
    /// `CRASH_BAD_INDEX(p_index, ((Vector<T> *)(this))->_cowdata.size())`, written out to name
    /// the function `operator[]` and print the C++ text of the size (ADR-0012).
    fn crash_bad_index(index: Size, size: Size) {
        if unlikely(index < 0 || index >= size) {
            _err_print_index_error(
                "operator[]",
                file!(),
                line!() as i32,
                index,
                size,
                "p_index",
                "((Vector<T> *)(this))->_cowdata.size()",
                "",
                false,
                true,
            );
            _err_flush_stdout();
            GENERATE_TRAP();
        }
    }

    /// `((Vector<T> *)(this))->_cowdata.ptrw()[p_index]` after the bounds check.
    fn element(&self, index: Size) -> *mut T {
        // SAFETY: the proxy holds the only (mutable) borrow of the vector for 'a.
        let vector = unsafe { &mut *self.vector };
        Self::crash_bad_index(index, vector._cowdata.size());

        // SAFETY: an element of the array (checked above), which `ptrw` made ours.
        unsafe { vector._cowdata.ptrw().add(index as usize) }
    }
}

impl<T: is_trivially_copyable + Clone + memnew_result> Index<Size> for VectorWriteProxy<'_, T> {
    type Output = T;
    /// Reading through the proxy forks a shared buffer too, as the C++ `operator[]` does.
    #[inline]
    fn index(&self, index: Size) -> &T {
        // SAFETY: see `element`.
        unsafe { &*self.element(index) }
    }
}

impl<T: is_trivially_copyable + Clone + memnew_result> IndexMut<Size> for VectorWriteProxy<'_, T> {
    // @godot-symbol: VectorWriteProxy::operator[](typename CowData<T>::Size)
    #[inline]
    fn index_mut(&mut self, index: Size) -> &mut T {
        // SAFETY: see `element`.
        unsafe { &mut *self.element(index) }
    }
}

/// `template <typename T> class Vector`.
// @godot-symbol: Vector
pub struct Vector<T> {
    // @godot-symbol: Vector::_cowdata
    _cowdata: CowData<T>,
}

/// `struct Vector::Iterator`: a pointer to an element, without a borrow (as in C++).
// @godot-symbol: Vector::Iterator
pub struct Vector_Iterator<T> {
    // @godot-symbol: Vector::Iterator::elem_ptr
    elem_ptr: *mut T,
}

impl<T> Vector_Iterator<T> {
    // @godot-symbol: Vector::Iterator::Iterator(T *)
    #[inline(always)]
    pub fn new(ptr: *mut T) -> Self {
        Vector_Iterator { elem_ptr: ptr }
    }

    /// `T &operator*() const`.
    ///
    /// # Safety
    /// The iterator points at a live element (within `[begin, end)` of a live vector that has
    /// not been modified since), and no other reference to it is in use.
    // @godot-symbol: Vector::Iterator::operator*() const
    #[inline(always)]
    pub unsafe fn get<'a>(&self) -> &'a mut T {
        // SAFETY: caller's contract.
        unsafe { &mut *self.elem_ptr }
    }

    /// `T *operator->() const`.
    // @godot-symbol: Vector::Iterator::operator->() const
    #[inline(always)]
    pub fn as_ptr(&self) -> *mut T {
        self.elem_ptr
    }

    /// `operator++()`.
    // @godot-symbol: Vector::Iterator::operator++()
    #[inline(always)]
    pub fn inc(&mut self) -> &mut Self {
        self.elem_ptr = self.elem_ptr.wrapping_add(1);
        self
    }

    /// `operator--()`.
    // @godot-symbol: Vector::Iterator::operator--()
    #[inline(always)]
    pub fn dec(&mut self) -> &mut Self {
        self.elem_ptr = self.elem_ptr.wrapping_sub(1);
        self
    }
}

/// `Iterator()`: a null pointer.
impl<T> Default for Vector_Iterator<T> {
    // @godot-symbol: Vector::Iterator::Iterator()
    #[inline(always)]
    fn default() -> Self {
        Vector_Iterator {
            elem_ptr: core::ptr::null_mut(),
        }
    }
}

impl<T> Clone for Vector_Iterator<T> {
    // @godot-symbol: Vector::Iterator::Iterator(const Iterator &)
    #[inline(always)]
    fn clone(&self) -> Self {
        Vector_Iterator {
            elem_ptr: self.elem_ptr,
        }
    }
}

impl<T> PartialEq for Vector_Iterator<T> {
    // @godot-symbol: Vector::Iterator::operator==(const Iterator &) const
    #[inline(always)]
    fn eq(&self, other: &Self) -> bool {
        self.elem_ptr == other.elem_ptr
    }
    // @godot-symbol: Vector::Iterator::operator!=(const Iterator &) const
    #[allow(clippy::partialeq_ne_impl)]
    #[inline(always)]
    fn ne(&self, other: &Self) -> bool {
        self.elem_ptr != other.elem_ptr
    }
}

/// `struct Vector::ConstIterator`: a pointer to a constant element, without a borrow.
// @godot-symbol: Vector::ConstIterator
pub struct Vector_ConstIterator<T> {
    // @godot-symbol: Vector::ConstIterator::elem_ptr
    elem_ptr: *const T,
}

impl<T> Vector_ConstIterator<T> {
    // @godot-symbol: Vector::ConstIterator::ConstIterator(const T *)
    #[inline(always)]
    pub fn new(ptr: *const T) -> Self {
        Vector_ConstIterator { elem_ptr: ptr }
    }

    /// `const T &operator*() const`.
    ///
    /// # Safety
    /// The iterator points at a live element (within `[begin, end)` of a live vector that has
    /// not been modified since).
    // @godot-symbol: Vector::ConstIterator::operator*() const
    #[inline(always)]
    pub unsafe fn get<'a>(&self) -> &'a T {
        // SAFETY: caller's contract.
        unsafe { &*self.elem_ptr }
    }

    /// `const T *operator->() const`.
    // @godot-symbol: Vector::ConstIterator::operator->() const
    #[inline(always)]
    pub fn as_ptr(&self) -> *const T {
        self.elem_ptr
    }

    /// `operator++()`.
    // @godot-symbol: Vector::ConstIterator::operator++()
    #[inline(always)]
    pub fn inc(&mut self) -> &mut Self {
        self.elem_ptr = self.elem_ptr.wrapping_add(1);
        self
    }

    /// `operator--()`.
    // @godot-symbol: Vector::ConstIterator::operator--()
    #[inline(always)]
    pub fn dec(&mut self) -> &mut Self {
        self.elem_ptr = self.elem_ptr.wrapping_sub(1);
        self
    }
}

/// `ConstIterator()`: a null pointer.
impl<T> Default for Vector_ConstIterator<T> {
    // @godot-symbol: Vector::ConstIterator::ConstIterator()
    #[inline(always)]
    fn default() -> Self {
        Vector_ConstIterator {
            elem_ptr: core::ptr::null(),
        }
    }
}

impl<T> Clone for Vector_ConstIterator<T> {
    // @godot-symbol: Vector::ConstIterator::ConstIterator(const ConstIterator &)
    #[inline(always)]
    fn clone(&self) -> Self {
        Vector_ConstIterator {
            elem_ptr: self.elem_ptr,
        }
    }
}

impl<T> PartialEq for Vector_ConstIterator<T> {
    // @godot-symbol: Vector::ConstIterator::operator==(const ConstIterator &) const
    #[inline(always)]
    fn eq(&self, other: &Self) -> bool {
        self.elem_ptr == other.elem_ptr
    }
    // @godot-symbol: Vector::ConstIterator::operator!=(const ConstIterator &) const
    #[allow(clippy::partialeq_ne_impl)]
    #[inline(always)]
    fn ne(&self, other: &Self) -> bool {
        self.elem_ptr != other.elem_ptr
    }
}

impl<T> Vector<T> {
    /// `Vector()`: empty.
    // @godot-symbol: Vector::Vector<T>()
    #[inline(always)]
    pub const fn new() -> Self {
        Vector {
            _cowdata: CowData::new(),
        }
    }

    /// The private `_cowdata` (read by the parity tests, as the C++ oracle does with
    /// `-fno-access-control`).
    #[doc(hidden)]
    #[inline(always)]
    pub fn _cowdata(&self) -> &CowData<T> {
        &self._cowdata
    }

    /// `Vector(Vector &&p_from) = default`: takes the buffer of `p_from`, which becomes empty.
    // @godot-symbol: Vector::Vector<T>(Vector<T> &&)
    #[inline(always)]
    pub fn take(from: &mut Vector<T>) -> Self {
        Vector {
            _cowdata: CowData::take(&mut from._cowdata),
        }
    }

    // @godot-symbol: Vector::ptr() const [[clang::lifetimebound]]
    #[inline(always)]
    pub fn ptr(&self) -> *const T {
        self._cowdata.ptr()
    }

    // @godot-symbol: Vector::size() const
    #[inline(always)]
    pub fn size(&self) -> Size {
        self._cowdata.size()
    }

    // @godot-symbol: Vector::capacity() const
    #[inline(always)]
    pub fn capacity(&self) -> USize {
        self._cowdata.capacity()
    }

    /// `operator Span<T>() const`.
    // @godot-symbol: Vector::operator Span<type-parameter-0-0>() const [[clang::lifetimebound]]
    #[inline(always)]
    pub fn as_span(&self) -> Span<'_, T> {
        self._cowdata.span()
    }

    // @godot-symbol: Vector::span() const [[clang::lifetimebound]]
    #[inline(always)]
    pub fn span(&self) -> Span<'_, T> {
        self._cowdata.span()
    }

    // @godot-symbol: Vector::clear()
    #[inline(always)]
    pub fn clear(&mut self) {
        self._cowdata.clear();
    }

    // @godot-symbol: Vector::is_empty() const
    #[inline(always)]
    pub fn is_empty(&self) -> bool {
        self._cowdata.is_empty()
    }

    /// `const T &get(Size p_index) const` (`CRASH_BAD_INDEX` outside `[0, size())`).
    // @godot-symbol: Vector::get(Size) const [[clang::lifetimebound]]
    #[inline(always)]
    pub fn get(&self, index: Size) -> &T {
        self._cowdata.get(index)
    }

    /// `void operator=(const Vector &p_from)`: shares the buffer of `p_from`.
    // @godot-symbol: Vector::operator=(const Vector<T> &)
    #[inline(always)]
    pub fn assign(&mut self, from: &Vector<T>) {
        self._cowdata.assign(&from._cowdata);
    }

    /// `void operator=(Vector &&p_from)`: takes the buffer of `p_from`.
    // @godot-symbol: Vector::operator=(Vector<T> &&)
    #[inline(always)]
    pub fn assign_move(&mut self, from: &mut Vector<T>) {
        self._cowdata.assign_move(&mut from._cowdata);
    }

    /// `return *this;`: a copy that shares the buffer (copy-on-write).
    // @godot-symbol: Vector::duplicate() const
    #[inline]
    pub fn duplicate(&self) -> Vector<T> {
        self.clone()
    }

    // @godot-symbol: Vector::begin() const [[clang::lifetimebound]]
    #[inline(always)]
    pub fn begin_const(&self) -> Vector_ConstIterator<T> {
        Vector_ConstIterator::new(self.ptr())
    }

    // @godot-symbol: Vector::end() const [[clang::lifetimebound]]
    #[inline(always)]
    pub fn end_const(&self) -> Vector_ConstIterator<T> {
        Vector_ConstIterator::new(self.ptr().wrapping_add(self.size() as usize))
    }

    /// The elements, as a slice (no fork): what `begin() const` .. `end() const` iterate.
    #[inline]
    pub fn as_slice(&self) -> &[T] {
        self.span().as_slice()
    }

    /// Iterates over the elements (`begin() const` .. `end() const`).
    #[inline]
    pub fn iter(&self) -> core::slice::Iter<'_, T> {
        self.as_slice().iter()
    }
}

impl<T: is_trivially_copyable + Clone + memnew_result> Vector<T> {
    /// Appends `p_elem`; returns `true` on failure (the C++ converts the `Error` to `bool`).
    /// Must take a copy instead of a reference (see GH-31736).
    // @godot-symbol: Vector::push_back(T)
    #[inline(always)]
    pub fn push_back(&mut self, elem: T) -> bool {
        self._cowdata.push_back(elem) != Error::Ok
    }

    /// Alias of [`Vector::push_back`].
    // @godot-symbol: Vector::append(T)
    #[inline(always)]
    pub fn append(&mut self, elem: T) -> bool {
        self._cowdata.push_back(elem) != Error::Ok
    }

    /// Assigns `p_elem` to every element (copy assignments).
    // @godot-symbol: Vector::fill(T)
    pub fn fill(&mut self, elem: T) {
        let p = self.ptrw();
        let mut i = 0;
        while i < self.size() {
            // SAFETY: element `i` of our (sole) array.
            unsafe { (*p.add(i as usize)).clone_from(&elem) };
            i += 1;
        }
    }

    // @godot-symbol: Vector::remove_at(Size)
    #[inline]
    pub fn remove_at(&mut self, index: Size) {
        self._cowdata.remove_at(index);
    }

    /// Reverses the order of the elements (`SWAP`: moves).
    // @godot-symbol: Vector::reverse()
    pub fn reverse(&mut self) {
        let p = self.ptrw();
        let mut i = 0;
        while i < self.size() / 2 {
            // SAFETY: two distinct elements of our (sole) array.
            unsafe { core::ptr::swap(p.add(i as usize), p.add((self.size() - i - 1) as usize)) };
            i += 1;
        }
    }

    /// The data, writable (forks a shared buffer).
    // @godot-symbol: Vector::ptrw() [[clang::lifetimebound]]
    #[inline(always)]
    pub fn ptrw(&mut self) -> *mut T {
        self._cowdata.ptrw()
    }

    /// `T get(Size p_index)` (the non-const overload): a copy of the element.
    // @godot-symbol: Vector::get(Size) [[clang::lifetimebound]]
    #[inline(always)]
    pub fn get_owned(&self, index: Size) -> T {
        self._cowdata.get(index).clone()
    }

    // @godot-symbol: Vector::set(Size, const T &)
    #[inline(always)]
    pub fn set(&mut self, index: Size, elem: &T) {
        self._cowdata.set(index, elem);
    }

    /// Must take a copy instead of a reference (see GH-31736).
    // @godot-symbol: Vector::insert(Size, T)
    #[inline]
    pub fn insert(&mut self, pos: Size, val: T) -> Error {
        self._cowdata.insert(pos, val)
    }

    /// `_cowdata.append(p_other._cowdata)` (its `Error` is discarded, as in C++).
    // @godot-symbol: Vector::append_array(const Vector<T> &)
    #[inline]
    pub fn append_array(&mut self, other: &Vector<T>) {
        let _ = self._cowdata.append_cowdata(&other._cowdata);
    }

    /// `_cowdata.append(p_other)` (its `Error` is discarded, as in C++).
    // @godot-symbol: Vector::append_array(Span<T>)
    #[inline]
    pub fn append_array_span(&mut self, other: Span<'_, T>) {
        let _ = self._cowdata.append(other);
    }

    /// Inserts a copy of `p_val` before the first greater element: `int idx =
    /// span().bisect(p_val, false)` (the index is narrowed to `int`, as in C++).
    // @godot-symbol: Vector::ordered_insert(const T &)
    pub fn ordered_insert(&mut self, val: &T)
    where
        T: PartialOrd,
    {
        let idx = self.span().bisect_default(val, false) as i32;
        let _ = self.insert(idx as Size, val.clone());
    }

    // @godot-symbol: Vector::begin() [[clang::lifetimebound]]
    #[inline(always)]
    pub fn begin(&mut self) -> Vector_Iterator<T> {
        Vector_Iterator::new(self.ptrw())
    }

    // @godot-symbol: Vector::end() [[clang::lifetimebound]]
    #[inline(always)]
    pub fn end(&mut self) -> Vector_Iterator<T> {
        Vector_Iterator::new(self.ptrw().wrapping_add(self.size() as usize))
    }

    /// The elements, as a mutable slice (forks a shared buffer, like `begin()`).
    #[inline]
    pub fn as_mut_slice(&mut self) -> &mut [T] {
        let len = self.size() as usize;
        let p = self.ptrw();
        if len == 0 {
            return &mut [];
        }
        // SAFETY: `len` live elements of our (sole) array, borrowed with `self`.
        unsafe { core::slice::from_raw_parts_mut(p, len) }
    }

    /// Iterates over the elements, writable (`begin()` .. `end()`: forks a shared buffer).
    #[inline]
    pub fn iter_mut(&mut self) -> core::slice::IterMut<'_, T> {
        self.as_mut_slice().iter_mut()
    }

    /// `vector.write[i]`: see [`VectorWriteProxy`].
    // @godot-symbol: Vector::write
    #[inline(always)]
    pub fn write(&mut self) -> VectorWriteProxy<'_, T> {
        VectorWriteProxy {
            vector: self,
            _vector: PhantomData,
        }
    }

    /// `Vector(std::initializer_list<T> p_init)`: copies of the elements.
    // @godot-symbol: Vector::Vector<T>(std::initializer_list<T>)
    #[inline]
    pub fn from_init_list(init: &[T]) -> Self {
        Vector {
            _cowdata: CowData::from_init_list(init),
        }
    }

    /// `explicit Vector(Span<T> p_span)`: copies of the elements.
    // @godot-symbol: Vector::Vector<T>(Span<T>)
    #[inline]
    pub fn from_span(span: Span<'_, T>) -> Self {
        Vector {
            _cowdata: CowData::from_span(span),
        }
    }

    /// Sorts with `Comparator<T>` (`p_a < p_b`) and the default validation.
    // @godot-symbol: Vector::sort()
    pub fn sort(&mut self)
    where
        T: PartialOrd,
    {
        self.sort_custom::<Comparator<T>, { SORT_ARRAY_VALIDATE_ENABLED }>(Comparator::new());
    }

    /// `sort_custom<Comparator, Validate>(p_args...)`: `SortArray<T, Comparator, Validate>`
    /// with the comparator `compare` (built from `p_args` in C++).
    // @godot-symbol: Vector::sort_custom(Args &&...)
    pub fn sort_custom<C: Compare<T>, const VALIDATE: bool>(&mut self, compare: C) {
        let len = self._cowdata.size();
        if len == 0 {
            return;
        }

        let data = self.ptrw();
        let sorter = SortArray::<T, C, VALIDATE>::new(compare);
        // SAFETY: `len` live elements of our (sole) array.
        sorter.sort(
            unsafe { core::slice::from_raw_parts_mut(data, len as usize) },
            len,
        );
    }
}

impl<T: PartialEq> Vector<T> {
    /// Removes the first element equal to `p_val`; `true` if one was found.
    // @godot-symbol: Vector::erase(const T &)
    #[inline]
    pub fn erase(&mut self, val: &T) -> bool
    where
        T: is_trivially_copyable + Clone + memnew_result,
    {
        let idx = self.find(val, 0);
        if idx >= 0 {
            self.remove_at(idx);
            return true;
        }
        false
    }

    /// The first index `>= p_from` holding `p_val`, or -1 (a negative `p_from` counts from
    /// the end). C++ default: `p_from = 0`.
    // @godot-symbol: Vector::find(const T &, Size) const
    pub fn find(&self, val: &T, mut from: Size) -> Size {
        if from < 0 {
            from += self.size();
        }
        if from < 0 || from >= self.size() {
            return -1;
        }
        self.span().find(val, from as u64)
    }

    /// The last index `<= p_from` holding `p_val`, or -1 (a negative `p_from` counts from the
    /// end). C++ default: `p_from = -1`.
    // @godot-symbol: Vector::rfind(const T &, Size) const
    pub fn rfind(&self, val: &T, mut from: Size) -> Size {
        if from < 0 {
            from += self.size();
        }
        if from < 0 || from >= self.size() {
            return -1;
        }
        self.span().rfind(val, from as u64)
    }

    // @godot-symbol: Vector::count(const T &) const
    #[inline]
    pub fn count(&self, val: &T) -> Size {
        self.span().count(val) as Size
    }

    // @godot-symbol: Vector::has(const T &) const
    #[inline(always)]
    pub fn has(&self, val: &T) -> bool {
        self.find(val, 0) != -1
    }
}

impl<T> Vector<T> {
    /// `bsearch_custom<Comparator<T>>(p_value, p_before)`.
    // @godot-symbol: Vector::bsearch(const T &, bool) const
    #[inline]
    pub fn bsearch(&self, value: &T, before: bool) -> Size
    where
        T: PartialOrd,
    {
        self.bsearch_custom(value, before, Comparator::<T>::new())
    }

    /// `span().bisect(p_value, p_before, Comparator{ p_args... })`.
    // @godot-symbol: Vector::bsearch_custom(const Value &, bool, Args &&...) const
    #[inline]
    pub fn bsearch_custom<C: Compare<T>>(&self, value: &T, before: bool, compare: C) -> Size {
        self.span().bisect(value, before, compare) as Size
    }
}

impl<
    T: is_trivially_copyable
        + is_trivially_constructible
        + is_zero_constructible
        + Clone
        + Default
        + memnew_result,
> Vector<T>
{
    /// Resizes the vector. Elements are initialized (or not) depending on what the default
    /// C++ behavior for this type is: `resize<!std::is_trivially_constructible_v<T>>`. The
    /// Rust initializes them in both cases (ADR-0025).
    // @godot-symbol: Vector::resize(Size)
    #[inline]
    pub fn resize(&mut self, size: Size) -> Error {
        if is_trivially_constructible_v::<T>() {
            self._cowdata.resize::<false>(size)
        } else {
            self._cowdata.resize::<true>(size)
        }
    }

    /// Resizes and sets new values to 0 / false / nullptr (`resize<true>`).
    // @godot-symbol: Vector::resize_initialized(Size)
    #[inline]
    pub fn resize_initialized(&mut self, size: Size) -> Error {
        self._cowdata.resize::<true>(size)
    }

    /// `resize<false>`: the C++ keeps the new elements uninitialized (an unknown value, to be
    /// set after the call); the Rust initializes them (ADR-0025).
    // @godot-symbol: Vector::resize_uninitialized(Size)
    #[inline]
    pub fn resize_uninitialized(&mut self, size: Size) -> Error {
        self._cowdata.resize::<false>(size)
    }

    /// The elements `[p_begin, p_end)` (negative indices count from the end, both clamped to
    /// `[-size(), size()]`); an error and an empty vector if `begin > end` after that.
    /// C++ default: `p_end = CowData<T>::MAX_INT`.
    // @godot-symbol: Vector::slice(Size, Size) const
    pub fn slice(&self, begin: Size, end: Size) -> Vector<T> {
        let mut result = Vector::<T>::new();

        let s = self.size();

        let mut begin = CLAMP(begin, -s, s);
        if begin < 0 {
            begin += s;
        }
        let mut end = CLAMP(end, -s, s);
        if end < 0 {
            end += s;
        }

        crate::err_fail_cond_v!(begin > end => "begin > end", result => "result");

        let result_size = end - begin;
        let _ = result.resize(result_size);

        let r = self.ptr();
        let w = result.ptrw();
        let mut i = 0;
        while i < result_size {
            // SAFETY: element `i` of the new (sole) array and element `begin + i` of ours.
            unsafe { (*w.add(i as usize)).clone_from(&*r.add((begin + i) as usize)) };
            i += 1;
        }

        result
    }
}

impl<T: PlainBytes + is_trivially_copyable + memnew_result> Vector<T> {
    /// The bytes of the elements (`memcpy`), as a `Vector<uint8_t>`.
    // @godot-symbol: Vector::to_byte_array() const
    pub fn to_byte_array(&self) -> Vector<u8> {
        let mut ret = Vector::<u8>::new();
        if self.is_empty() {
            return ret;
        }
        let alloc_size = (self.size() as usize).wrapping_mul(size_of::<T>());
        let _ = ret.resize(alloc_size as Size);
        if alloc_size != 0 {
            // ADR-0024: when `resize` fails, the C++ copies into a null buffer (UB); the Rust
            // panics instead.
            assert!(
                ret.size() as usize == alloc_size,
                "to_byte_array: the byte array could not be allocated"
            );
            // SAFETY: `alloc_size` bytes of initialized elements (`PlainBytes`) into the new
            // (sole) byte array of that size.
            unsafe {
                core::ptr::copy_nonoverlapping(self.ptr() as *const u8, ret.ptrw(), alloc_size)
            };
        }
        ret
    }
}

// `reserve` / `reserve_exact` call `CowData::reserve`, which waits for `WARN_VERBOSE`
// (`is_print_verbose_enabled()`, i.e. `OS::is_stdout_verbose()`).
// @godot-wait: Vector::reserve(Size) -- core/templates/cowdata, core/error/error_macros, core/string/print_string, core/os/os : ERR_FAIL_COND_V(p_size < 0), then _cowdata.reserve(p_size)
// @godot-wait: Vector::reserve_exact(Size) -- core/templates/cowdata, core/error/error_macros, core/string/print_string, core/os/os : ERR_FAIL_COND_V(p_size < 0), then _cowdata.reserve_exact(p_size)

/// `const T &operator[](Size p_index) const`: `_cowdata.get(p_index)`.
impl<T> Index<Size> for Vector<T> {
    type Output = T;
    // @godot-symbol: Vector::operator[](Size) const [[clang::lifetimebound]]
    #[inline(always)]
    fn index(&self, index: Size) -> &T {
        self._cowdata.get(index)
    }
}

/// `span() == p_arr.span()`.
impl<T: SpanEq<T>> PartialEq for Vector<T> {
    // @godot-symbol: Vector::operator==(const Vector<T> &) const
    #[inline]
    fn eq(&self, arr: &Vector<T>) -> bool {
        self.span() == arr.span()
    }
    // @godot-symbol: Vector::operator!=(const Vector<T> &) const
    #[allow(clippy::partialeq_ne_impl)]
    #[inline]
    fn ne(&self, arr: &Vector<T>) -> bool {
        self.span() != arr.span()
    }
}

impl<T> Default for Vector<T> {
    #[inline(always)]
    fn default() -> Self {
        Self::new()
    }
}

/// `Vector(const Vector &p_from) = default`: shares the buffer (copy-on-write).
impl<T> Clone for Vector<T> {
    // @godot-symbol: Vector::Vector<T>(const Vector<T> &)
    #[inline(always)]
    fn clone(&self) -> Self {
        Vector {
            _cowdata: self._cowdata.clone(),
        }
    }
}

impl<'a, T> IntoIterator for &'a Vector<T> {
    type Item = &'a T;
    type IntoIter = core::slice::Iter<'a, T>;
    #[inline]
    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

// SAFETY: zero-constructing Vector initializes CowData.ptr() to nullptr and thus empty.
// @godot-symbol: is_zero_constructible<Vector<T>>
unsafe impl<T> is_zero_constructible for Vector<T> {
    const VALUE: bool = true;
}
// SAFETY: `VALUE == false`: copied with `Clone` (the C++ copy constructor is not trivial).
unsafe impl<T> is_trivially_copyable for Vector<T> {
    const VALUE: bool = false;
}
// SAFETY: `VALUE == false`: constructed with `Default` (`Vector() {}` is user-provided).
unsafe impl<T> is_trivially_constructible for Vector<T> {
    const VALUE: bool = false;
}
crate::memnew_result_primary!(impl<T> Vector<T>);
