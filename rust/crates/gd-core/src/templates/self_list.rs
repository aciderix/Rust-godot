//! Port of `core/templates/self_list.h`: `SelfList<T>`, a doubly linked list implemented by
//! storing the previous and next pointer in each element rather than a separate allocation.
//!
//! This class is not trivially relocatable (GH-100509): an element must not move while it
//! is in a list, nor a list while it holds elements. As in C++, the links are raw pointers,
//! so the operations that follow them are `unsafe`.
//!
//! Naming (ADR-0005): the nested classes `SelfList<T>::List`, `List::Iterator` and
//! `List::ConstIterator` are [`SelfList_List`], [`SelfList_List_Iterator`] and
//! [`SelfList_List_ConstIterator`]; `self()` is `self_()` (`self` is a Rust keyword); the
//! `const` overloads that return the same pointer are one function, and those that return
//! another type (`begin() const`) get the `_const` suffix; `operator++` / `operator--` of
//! the iterators are `inc` / `dec`.
// @godot-unit: core/templates/self_list

use crate::error::error_macros::{
    _err_flush_stdout, _err_print_error, DEV_ENABLED, ErrorHandlerType, GENERATE_TRAP,
};
use crate::templates::sort_list::{SortList, SortListAccess};
use crate::typedefs::{Comparator, Compare, unlikely};
use core::marker::PhantomData;
use core::ptr::null_mut;

/// `template <typename T> class SelfList`: an element of a [`SelfList_List`], pointing at
/// its owner `T` (`_self`).
// @godot-symbol: SelfList
pub struct SelfList<T> {
    // @godot-symbol: SelfList::_root
    _root: *mut SelfList_List<T>,
    // @godot-symbol: SelfList::_self
    _self: *mut T,
    // @godot-symbol: SelfList::_next
    _next: *mut SelfList<T>,
    // @godot-symbol: SelfList::_prev
    _prev: *mut SelfList<T>,
}

// Forbid copying, which has broken behavior: no Clone / Copy.
// @godot-na: SelfList::operator=(const SelfList<T> &) -- deleted copy assignment: a Rust type is not copied without Clone (ADR-0013)

impl<T> core::fmt::Debug for SelfList<T> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("SelfList")
            .field("_root", &self._root)
            .field("_self", &self._self)
            .field("_next", &self._next)
            .field("_prev", &self._prev)
            .finish()
    }
}

impl<T> SelfList<T> {
    /// `SelfList(T *p_self)`: not in a list.
    // @godot-symbol: SelfList::SelfList<T>(T *)
    #[inline]
    pub const fn new(self_: *mut T) -> Self {
        SelfList {
            _root: null_mut(),
            _self: self_,
            _next: null_mut(),
            _prev: null_mut(),
        }
    }

    // @godot-symbol: SelfList::in_list() const
    #[inline]
    pub fn in_list(&self) -> bool {
        !self._root.is_null()
    }

    /// Removes the element from its list, if any.
    // @godot-symbol: SelfList::remove_from_list()
    #[inline]
    pub fn remove_from_list(&mut self) {
        if !self._root.is_null() {
            // SAFETY: an element in a list points at that list, alive (type invariant).
            unsafe { (*self._root).remove(self) };
        }
    }

    // @godot-symbol: SelfList::next()
    // @godot-symbol: SelfList::next() const
    #[inline]
    pub fn next(&self) -> *mut SelfList<T> {
        self._next
    }

    // @godot-symbol: SelfList::prev()
    // @godot-symbol: SelfList::prev() const
    #[inline]
    pub fn prev(&self) -> *mut SelfList<T> {
        self._prev
    }

    /// `self()`: the owner.
    // @godot-symbol: SelfList::self() const
    #[inline]
    pub fn self_(&self) -> *mut T {
        self._self
    }
}

impl<T> Drop for SelfList<T> {
    /// `~SelfList()`: leaves its list.
    // @godot-symbol: SelfList::~SelfList<T>()
    fn drop(&mut self) {
        if !self._root.is_null() {
            // SAFETY: an element in a list points at that list, alive (type invariant).
            unsafe { (*self._root).remove(self) };
        }
    }
}

/// The member pointers `_self_ref`, `_prev_ref` and `_next_ref` given to `SortList`
/// ("Specify pointers in variables to work around a VS 2022 bug (GH-121326)").
struct SelfListAccess<T>(PhantomData<T>);

// SAFETY: the accessors only read / write `_self`, `_prev` and `_next`.
unsafe impl<T> SortListAccess for SelfListAccess<T> {
    type Element = SelfList<T>;
    type Value = *mut T;
    // @godot-symbol: SelfList::_self_ref
    #[inline(always)]
    unsafe fn value<'a>(element: *mut SelfList<T>) -> &'a *mut T {
        // SAFETY: caller's contract.
        unsafe { &(*element)._self }
    }
    // @godot-symbol: SelfList::_prev_ref
    #[inline(always)]
    unsafe fn prev(element: *mut SelfList<T>) -> *mut SelfList<T> {
        // SAFETY: caller's contract.
        unsafe { (*element)._prev }
    }
    #[inline(always)]
    unsafe fn set_prev(element: *mut SelfList<T>, p: *mut SelfList<T>) {
        // SAFETY: caller's contract.
        unsafe { (*element)._prev = p };
    }
    // @godot-symbol: SelfList::_next_ref
    #[inline(always)]
    unsafe fn next(element: *mut SelfList<T>) -> *mut SelfList<T> {
        // SAFETY: caller's contract.
        unsafe { (*element)._next }
    }
    #[inline(always)]
    unsafe fn set_next(element: *mut SelfList<T>, p: *mut SelfList<T>) {
        // SAFETY: caller's contract.
        unsafe { (*element)._next = p };
    }
}

/// `struct PtrComparator { C compare; bool operator()(const T *p_a, const T *p_b) const {
/// return compare(*p_a, *p_b); } }` of `sort_custom`.
#[derive(Default)]
struct PtrComparator<C>(C);

impl<T, C: Compare<T>> Compare<*mut T> for PtrComparator<C> {
    #[inline(always)]
    fn compare(&self, a: &*mut T, b: &*mut T) -> bool {
        // SAFETY: the owners of the elements being sorted are alive (type invariant).
        unsafe { self.0.compare(&**a, &**b) }
    }
}

/// `class SelfList<T>::List`.
// @godot-symbol: SelfList::List
pub struct SelfList_List<T> {
    // @godot-symbol: SelfList::List::_first
    _first: *mut SelfList<T>,
    // @godot-symbol: SelfList::List::_last
    _last: *mut SelfList<T>,
}

// Forbid copying, which has broken behavior: no Clone / Copy.
// @godot-na: SelfList::List::operator=(const List &) -- deleted copy assignment: a Rust type is not copied without Clone (ADR-0013)

impl<T> core::fmt::Debug for SelfList_List<T> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("SelfList_List")
            .field("_first", &self._first)
            .field("_last", &self._last)
            .finish()
    }
}

impl<T> Default for SelfList_List<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> SelfList_List<T> {
    /// An empty list.
    #[inline]
    pub const fn new() -> Self {
        SelfList_List {
            _first: null_mut(),
            _last: null_mut(),
        }
    }

    /// Inserts `elem` first (error if it is already in a list).
    ///
    /// # Safety
    /// `elem` is valid and stays at its address while in the list; so does the list.
    // @godot-symbol: SelfList::List::add(SelfList<T> *)
    pub unsafe fn add(&mut self, elem: *mut SelfList<T>) {
        // SAFETY: caller's contract; the other elements are in this list.
        unsafe {
            crate::err_fail_cond!(!(*elem)._root.is_null() => "p_elem->_root");

            (*elem)._root = self;
            (*elem)._next = self._first;
            (*elem)._prev = null_mut();

            if !self._first.is_null() {
                (*self._first)._prev = elem;
            } else {
                self._last = elem;
            }

            self._first = elem;
        }
    }

    /// Inserts `elem` last (error if it is already in a list).
    ///
    /// # Safety
    /// As [`SelfList_List::add`].
    // @godot-symbol: SelfList::List::add_last(SelfList<T> *)
    pub unsafe fn add_last(&mut self, elem: *mut SelfList<T>) {
        // SAFETY: caller's contract; the other elements are in this list.
        unsafe {
            crate::err_fail_cond!(!(*elem)._root.is_null() => "p_elem->_root");

            (*elem)._root = self;
            (*elem)._next = null_mut();
            (*elem)._prev = self._last;

            if !self._last.is_null() {
                (*self._last)._next = elem;
            } else {
                self._first = elem;
            }

            self._last = elem;
        }
    }

    /// Removes `elem` (error if it is not in this list).
    ///
    /// # Safety
    /// `elem` is valid.
    // @godot-symbol: SelfList::List::remove(SelfList<T> *)
    pub unsafe fn remove(&mut self, elem: *mut SelfList<T>) {
        // SAFETY: caller's contract; its neighbours are in this list.
        unsafe {
            crate::err_fail_cond!(!core::ptr::eq((*elem)._root, self) => "p_elem->_root != this");
            if !(*elem)._next.is_null() {
                (*(*elem)._next)._prev = (*elem)._prev;
            }

            if !(*elem)._prev.is_null() {
                (*(*elem)._prev)._next = (*elem)._next;
            }

            if self._first == elem {
                self._first = (*elem)._next;
            }

            if self._last == elem {
                self._last = (*elem)._prev;
            }

            (*elem)._next = null_mut();
            (*elem)._prev = null_mut();
            (*elem)._root = null_mut();
        }
    }

    // @godot-symbol: SelfList::List::clear()
    pub fn clear(&mut self) {
        while !self._first.is_null() {
            // SAFETY: the elements of the list are valid (type invariant).
            unsafe { self.remove(self._first) };
        }
    }

    /// Stable sort of the elements by their owners (`Comparator<T>`: `<`).
    // @godot-symbol: SelfList::List::sort()
    pub fn sort(&mut self)
    where
        T: PartialOrd,
    {
        self.sort_custom::<Comparator<T>>();
    }

    /// Stable sort with the comparator `C` (default-constructed, as in C++).
    // @godot-symbol: SelfList::List::sort_custom()
    pub fn sort_custom<C: Compare<T> + Default>(&mut self) {
        if self._first == self._last {
            return;
        }

        let mut sorter: SortList<SelfListAccess<T>, PtrComparator<C>> = SortList::default();
        // SAFETY: `_first` .. `_last` is a consistent list of valid elements.
        unsafe { sorter.sort(&mut self._first, &mut self._last) };
    }

    // @godot-symbol: SelfList::List::begin()
    #[inline]
    pub fn begin(&mut self) -> SelfList_List_Iterator<T> {
        SelfList_List_Iterator::new(self.first())
    }

    // @godot-symbol: SelfList::List::end()
    #[inline]
    pub fn end(&mut self) -> SelfList_List_Iterator<T> {
        SelfList_List_Iterator::new(null_mut())
    }

    // @godot-symbol: SelfList::List::begin() const
    #[inline]
    pub fn begin_const(&self) -> SelfList_List_ConstIterator<T> {
        SelfList_List_ConstIterator::new(self.first())
    }

    // @godot-symbol: SelfList::List::end() const
    #[inline]
    pub fn end_const(&self) -> SelfList_List_ConstIterator<T> {
        SelfList_List_ConstIterator::new(core::ptr::null())
    }

    // @godot-symbol: SelfList::List::first()
    // @godot-symbol: SelfList::List::first() const
    #[inline]
    pub fn first(&self) -> *mut SelfList<T> {
        self._first
    }
}

impl<T> Drop for SelfList_List<T> {
    /// `~List()`: `DEV_ASSERT(_first == nullptr)` — a self list must be empty on destruction.
    /// The `DEV_ASSERT` is written out to name the function `~List`, as the C++
    /// `FUNCTION_STR` does (ADR-0012).
    // @godot-symbol: SelfList::List::~List()
    fn drop(&mut self) {
        // A self list must be empty on destruction.
        if DEV_ENABLED && unlikely(!self._first.is_null()) {
            _err_print_error(
                "~List",
                file!(),
                line!() as i32,
                "FATAL: DEV_ASSERT failed  \"_first == nullptr\" is false.",
                "",
                false,
                ErrorHandlerType::ErrHandlerError,
            );
            _err_flush_stdout();
            GENERATE_TRAP();
        }
    }
}

/// `struct SelfList<T>::List::Iterator`: an element pointer.
// @godot-symbol: SelfList::List::Iterator
pub struct SelfList_List_Iterator<T> {
    // @godot-symbol: SelfList::List::Iterator::E
    E: *mut SelfList<T>,
}

impl<T> Clone for SelfList_List_Iterator<T> {
    /// `Iterator(const Iterator &p_it)`.
    // @godot-symbol: SelfList::List::Iterator::Iterator(const Iterator &)
    fn clone(&self) -> Self {
        *self
    }
}
impl<T> Copy for SelfList_List_Iterator<T> {}

impl<T> core::fmt::Debug for SelfList_List_Iterator<T> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("SelfList_List_Iterator")
            .field("E", &self.E)
            .finish()
    }
}

impl<T> Default for SelfList_List_Iterator<T> {
    /// `Iterator()`: null.
    // @godot-symbol: SelfList::List::Iterator::Iterator()
    fn default() -> Self {
        Self::new(null_mut())
    }
}

impl<T> SelfList_List_Iterator<T> {
    // @godot-symbol: SelfList::List::Iterator::Iterator(SelfList<T> *)
    #[inline]
    pub const fn new(elem: *mut SelfList<T>) -> Self {
        SelfList_List_Iterator { E: elem }
    }

    /// `operator*`: the owner.
    ///
    /// # Safety
    /// The iterator points at a valid element whose owner is alive and not otherwise
    /// borrowed for `'a`.
    // @godot-symbol: SelfList::List::Iterator::operator*() const
    #[inline]
    pub unsafe fn get<'a>(&self) -> &'a mut T {
        // SAFETY: caller's contract.
        unsafe { &mut *(*self.E).self_() }
    }

    /// `operator->`: the owner's address.
    ///
    /// # Safety
    /// The iterator points at a valid element.
    // @godot-symbol: SelfList::List::Iterator::operator->() const
    #[inline]
    pub unsafe fn ptr(&self) -> *mut T {
        // SAFETY: caller's contract.
        unsafe { (*self.E).self_() }
    }

    /// `operator++`: the next element.
    ///
    /// # Safety
    /// The iterator points at a valid element.
    // @godot-symbol: SelfList::List::Iterator::operator++()
    #[inline]
    pub unsafe fn inc(&mut self) -> &mut Self {
        // SAFETY: caller's contract.
        self.E = unsafe { (*self.E).next() };
        self
    }

    /// `operator--`: the previous element.
    ///
    /// # Safety
    /// The iterator points at a valid element.
    // @godot-symbol: SelfList::List::Iterator::operator--()
    #[inline]
    pub unsafe fn dec(&mut self) -> &mut Self {
        // SAFETY: caller's contract.
        self.E = unsafe { (*self.E).prev() };
        self
    }
}

/// `operator==` / `operator!=`: the same element.
impl<T> PartialEq for SelfList_List_Iterator<T> {
    // @godot-symbol: SelfList::List::Iterator::operator==(const Iterator &) const
    // @godot-symbol: SelfList::List::Iterator::operator!=(const Iterator &) const
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        self.E == other.E
    }
}
impl<T> Eq for SelfList_List_Iterator<T> {}

impl<T> From<SelfList_List_Iterator<T>> for SelfList_List_ConstIterator<T> {
    /// `operator ConstIterator() const`.
    // @godot-symbol: SelfList::List::Iterator::operator ConstIterator() const
    #[inline]
    fn from(it: SelfList_List_Iterator<T>) -> Self {
        SelfList_List_ConstIterator::new(it.E)
    }
}

/// `struct SelfList<T>::List::ConstIterator`: a `const` element pointer.
// @godot-symbol: SelfList::List::ConstIterator
pub struct SelfList_List_ConstIterator<T> {
    // @godot-symbol: SelfList::List::ConstIterator::E
    E: *const SelfList<T>,
}

impl<T> Clone for SelfList_List_ConstIterator<T> {
    /// `ConstIterator(const ConstIterator &p_it)`.
    // @godot-symbol: SelfList::List::ConstIterator::ConstIterator(const ConstIterator &)
    fn clone(&self) -> Self {
        *self
    }
}
impl<T> Copy for SelfList_List_ConstIterator<T> {}

impl<T> core::fmt::Debug for SelfList_List_ConstIterator<T> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("SelfList_List_ConstIterator")
            .field("E", &self.E)
            .finish()
    }
}

impl<T> Default for SelfList_List_ConstIterator<T> {
    /// `ConstIterator()`: null.
    // @godot-symbol: SelfList::List::ConstIterator::ConstIterator()
    fn default() -> Self {
        Self::new(core::ptr::null())
    }
}

impl<T> SelfList_List_ConstIterator<T> {
    // @godot-symbol: SelfList::List::ConstIterator::ConstIterator(const SelfList<T> *)
    #[inline]
    pub const fn new(elem: *const SelfList<T>) -> Self {
        SelfList_List_ConstIterator { E: elem }
    }

    /// `operator*`: the owner.
    ///
    /// # Safety
    /// The iterator points at a valid element whose owner is alive for `'a`.
    // @godot-symbol: SelfList::List::ConstIterator::operator*() const
    #[inline]
    pub unsafe fn get<'a>(&self) -> &'a T {
        // SAFETY: caller's contract.
        unsafe { &*(*self.E).self_() }
    }

    /// `operator->`: the owner's address.
    ///
    /// # Safety
    /// The iterator points at a valid element.
    // @godot-symbol: SelfList::List::ConstIterator::operator->() const
    #[inline]
    pub unsafe fn ptr(&self) -> *const T {
        // SAFETY: caller's contract.
        unsafe { (*self.E).self_() }
    }

    /// `operator++`.
    ///
    /// # Safety
    /// The iterator points at a valid element.
    // @godot-symbol: SelfList::List::ConstIterator::operator++()
    #[inline]
    pub unsafe fn inc(&mut self) -> &mut Self {
        // SAFETY: caller's contract.
        self.E = unsafe { (*self.E).next() };
        self
    }

    /// `operator--`.
    ///
    /// # Safety
    /// The iterator points at a valid element.
    // @godot-symbol: SelfList::List::ConstIterator::operator--()
    #[inline]
    pub unsafe fn dec(&mut self) -> &mut Self {
        // SAFETY: caller's contract.
        self.E = unsafe { (*self.E).prev() };
        self
    }
}

/// `operator==` / `operator!=`: the same element.
impl<T> PartialEq for SelfList_List_ConstIterator<T> {
    // @godot-symbol: SelfList::List::ConstIterator::operator==(const ConstIterator &) const
    // @godot-symbol: SelfList::List::ConstIterator::operator!=(const ConstIterator &) const
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        self.E == other.E
    }
}
impl<T> Eq for SelfList_List_ConstIterator<T> {}
