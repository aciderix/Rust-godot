//! Port of `core/templates/list.h`: `List<T, A>`, ordered storage implemented as a doubly
//! linked list (elements are pointer-stable).
//!
//! As in C++, the list owns a `_Data` block (first, last, size), allocated with the first
//! element and freed when `List::erase` removes the last one (`Element::erase` and
//! `Element::transfer_to_back` keep it), and every element points at the `_Data` of its
//! list, which checks that an element belongs to the list.
//!
//! API (ADR-0005): `const Element *` results are `Option<&List_Element<T, A>>`; the
//! `Element *` results of non-`const` methods are raw pointers (`*mut`), which callers keep
//! across later calls on the list exactly as the C++ code keeps `Element *` (the C++ tests do);
//! the methods that take an `Element *` are `unsafe` (the pointer must be null or a live
//! element). `Element::operator*` / `operator->` are `Deref` / `DerefMut` to the value;
//! `Element::erase()` and `transfer_to_back()` take the element pointer, since they free or
//! move the element. Copy and move: `Clone`, `assign`, `from_moved`, `assign_move`.
// @godot-unit: core/templates/list

use crate::error::error_macros::{_err_print_error, ErrorHandlerType};
use crate::memnew_allocator;
use crate::os::memory::{Allocator, DefaultAllocator, memdelete_allocator};
use crate::templates::sort_list::{SortList, SortListAccess};
use crate::typedefs::{Comparator, Compare, unlikely};
use core::ffi::c_void;
use core::marker::PhantomData;
use core::ptr::null_mut;

/// `class List<T, A>::Element`.
// @godot-symbol: List::Element
pub struct List_Element<T, A: Allocator = DefaultAllocator> {
    // @godot-symbol: List::Element::value
    value: T,
    // @godot-symbol: List::Element::next_ptr
    next_ptr: *mut List_Element<T, A>,
    // @godot-symbol: List::Element::prev_ptr
    prev_ptr: *mut List_Element<T, A>,
    // @godot-symbol: List::Element::data
    data: *mut List_Data<T, A>,
}

crate::memnew_result_primary!(impl<T, A: Allocator> List_Element<T, A>);

impl<T: Default, A: Allocator> List_Element<T, A> {
    /// The member initializers: a default `T`, null pointers.
    fn new() -> Self {
        List_Element {
            value: T::default(),
            next_ptr: null_mut(),
            prev_ptr: null_mut(),
            data: null_mut(),
        }
    }
}

impl<T, A: Allocator> List_Element<T, A> {
    /// Get NEXT Element iterator, for constant lists.
    // @godot-symbol: List::Element::next() const
    #[inline(always)]
    pub fn next(&self) -> Option<&List_Element<T, A>> {
        // SAFETY: null or an element of the same list, borrowed with it.
        unsafe { self.next_ptr.as_ref() }
    }

    /// Get NEXT Element iterator.
    // @godot-symbol: List::Element::next()
    #[inline(always)]
    pub fn next_mut(&mut self) -> *mut List_Element<T, A> {
        self.next_ptr
    }

    /// Get PREV Element iterator, for constant lists.
    // @godot-symbol: List::Element::prev() const
    #[inline(always)]
    pub fn prev(&self) -> Option<&List_Element<T, A>> {
        // SAFETY: null or an element of the same list, borrowed with it.
        unsafe { self.prev_ptr.as_ref() }
    }

    /// Get PREV Element iterator.
    // @godot-symbol: List::Element::prev()
    #[inline(always)]
    pub fn prev_mut(&mut self) -> *mut List_Element<T, A> {
        self.prev_ptr
    }

    /// Get the value stored in this element, for constant lists.
    // @godot-symbol: List::Element::get() const
    #[inline(always)]
    pub fn get(&self) -> &T {
        &self.value
    }

    /// Get the value stored in this element.
    // @godot-symbol: List::Element::get()
    #[inline(always)]
    pub fn get_mut(&mut self) -> &mut T {
        &mut self.value
    }

    /// Erases this element from its list (`data->erase(this)`: the `_Data` of the list is
    /// kept even when it becomes empty).
    ///
    /// # Safety
    /// `this` is a live element of a live list, not borrowed.
    // @godot-symbol: List::Element::erase()
    pub unsafe fn erase(this: *mut Self) {
        // SAFETY: caller's contract: `data` is the `_Data` of its list.
        unsafe { (*(*this).data).erase(this) };
    }

    /// Moves this element to the back of `dst_list`.
    ///
    /// # Safety
    /// `this` is a live element of a live list, not borrowed.
    // @godot-symbol: List::Element::transfer_to_back(List<T, A> *)
    pub unsafe fn transfer_to_back(this: *mut Self, dst_list: &mut List<T, A>) {
        // SAFETY: caller's contract; the other pointers are elements and `_Data` of lists.
        unsafe {
            let data = (*this).data;

            // Detach from current.

            if (*data).first == this {
                (*data).first = (*(*data).first).next_ptr;
            }
            if (*data).last == this {
                (*data).last = (*(*data).last).prev_ptr;
            }
            if !(*this).prev_ptr.is_null() {
                (*(*this).prev_ptr).next_ptr = (*this).next_ptr;
            }
            if !(*this).next_ptr.is_null() {
                (*(*this).next_ptr).prev_ptr = (*this).prev_ptr;
            }
            (*data).size_cache -= 1;
        }

        // Attach to the back of the new one.

        if dst_list._data.is_null() {
            dst_list._data = memnew_allocator!(List_Data::<T, A>::new(), A);
            // SAFETY: a new `_Data`; `this` (caller's contract).
            unsafe {
                (*dst_list._data).first = this;
                (*dst_list._data).last = null_mut();
                (*dst_list._data).size_cache = 0;
                (*this).prev_ptr = null_mut();
            }
        } else {
            // SAFETY: the `_Data` of `dst_list`; `this` (caller's contract).
            unsafe {
                let last = (*dst_list._data).last;
                // A `_Data` without element (emptied by `Element::erase`): the C++
                // dereferences a null pointer (ADR-0016).
                assert!(
                    !last.is_null(),
                    "List::Element::transfer_to_back(): the destination list has a `_Data` without element (null dereference in C++)"
                );
                (*last).next_ptr = this;
                (*this).prev_ptr = last;
            }
        }
        // SAFETY: the `_Data` of `dst_list`; `this` (caller's contract).
        unsafe {
            (*dst_list._data).last = this;
            (*this).next_ptr = null_mut();

            (*this).data = dst_list._data;
            (*dst_list._data).size_cache += 1;
        }
    }
}

impl<T: Clone, A: Allocator> List_Element<T, A> {
    /// Set the value stored in this element (copy assignment).
    // @godot-symbol: List::Element::set(const T &)
    #[inline(always)]
    pub fn set(&mut self, value: &T) {
        self.value.clone_from(value);
    }
}

/// `operator*` / `operator->`, for using an element as an iterator.
impl<T, A: Allocator> core::ops::Deref for List_Element<T, A> {
    type Target = T;
    // @godot-symbol: List::Element::operator*() const
    // @godot-symbol: List::Element::operator->() const
    #[inline(always)]
    fn deref(&self) -> &T {
        &self.value
    }
}

impl<T, A: Allocator> core::ops::DerefMut for List_Element<T, A> {
    // @godot-symbol: List::Element::operator*()
    // @godot-symbol: List::Element::operator->()
    #[inline(always)]
    fn deref_mut(&mut self) -> &mut T {
        &mut self.value
    }
}

/// `typedef T ValueType;`
// @godot-symbol: List::ValueType
pub type List_ValueType<T> = T;

/// `struct List<T, A>::ConstIterator`: a `const` element pointer.
// @godot-symbol: List::ConstIterator
pub struct List_ConstIterator<T, A: Allocator = DefaultAllocator> {
    // @godot-symbol: List::ConstIterator::E
    E: *const List_Element<T, A>,
}

impl<T, A: Allocator> Clone for List_ConstIterator<T, A> {
    // @godot-symbol: List::ConstIterator::ConstIterator(const ConstIterator &)
    fn clone(&self) -> Self {
        *self
    }
}

impl<T, A: Allocator> Copy for List_ConstIterator<T, A> {}

impl<T, A: Allocator> core::fmt::Debug for List_ConstIterator<T, A> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_tuple("List_ConstIterator").field(&self.E).finish()
    }
}

impl<T, A: Allocator> Default for List_ConstIterator<T, A> {
    // @godot-symbol: List::ConstIterator::ConstIterator()
    fn default() -> Self {
        List_ConstIterator {
            E: core::ptr::null(),
        }
    }
}

impl<T, A: Allocator> List_ConstIterator<T, A> {
    // @godot-symbol: List::ConstIterator::ConstIterator(const Element *)
    #[inline(always)]
    pub const fn new(element: *const List_Element<T, A>) -> Self {
        List_ConstIterator { E: element }
    }

    /// `const T &operator*() const`.
    ///
    /// # Safety
    /// The iterator points at a live element, not mutated for `'a`.
    // @godot-symbol: List::ConstIterator::operator*() const
    #[inline(always)]
    pub unsafe fn get<'a>(&self) -> &'a T {
        // SAFETY: caller's contract.
        unsafe { &(*self.E).value }
    }

    /// `const T *operator->() const`.
    ///
    /// # Safety
    /// The iterator points at a live element.
    // @godot-symbol: List::ConstIterator::operator->() const
    #[inline(always)]
    pub unsafe fn ptr(&self) -> *const T {
        // SAFETY: caller's contract.
        unsafe { &raw const (*self.E).value }
    }

    /// `++`.
    ///
    /// # Safety
    /// The iterator points at a live element.
    // @godot-symbol: List::ConstIterator::operator++()
    #[inline(always)]
    pub unsafe fn inc(&mut self) -> &mut Self {
        // SAFETY: caller's contract.
        self.E = unsafe { (*self.E).next_ptr };
        self
    }

    /// `--`.
    ///
    /// # Safety
    /// The iterator points at a live element.
    // @godot-symbol: List::ConstIterator::operator--()
    #[inline(always)]
    pub unsafe fn dec(&mut self) -> &mut Self {
        // SAFETY: caller's contract.
        self.E = unsafe { (*self.E).prev_ptr };
        self
    }
}

impl<T, A: Allocator> PartialEq for List_ConstIterator<T, A> {
    // @godot-symbol: List::ConstIterator::operator==(const ConstIterator &) const
    // @godot-symbol: List::ConstIterator::operator!=(const ConstIterator &) const
    #[inline(always)]
    fn eq(&self, other: &Self) -> bool {
        core::ptr::eq(self.E, other.E)
    }
}

/// `struct List<T, A>::Iterator`: an element pointer.
// @godot-symbol: List::Iterator
pub struct List_Iterator<T, A: Allocator = DefaultAllocator> {
    // @godot-symbol: List::Iterator::E
    E: *mut List_Element<T, A>,
}

impl<T, A: Allocator> Clone for List_Iterator<T, A> {
    // @godot-symbol: List::Iterator::Iterator(const Iterator &)
    fn clone(&self) -> Self {
        *self
    }
}

impl<T, A: Allocator> Copy for List_Iterator<T, A> {}

impl<T, A: Allocator> core::fmt::Debug for List_Iterator<T, A> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_tuple("List_Iterator").field(&self.E).finish()
    }
}

impl<T, A: Allocator> Default for List_Iterator<T, A> {
    // @godot-symbol: List::Iterator::Iterator()
    fn default() -> Self {
        List_Iterator { E: null_mut() }
    }
}

impl<T, A: Allocator> List_Iterator<T, A> {
    // @godot-symbol: List::Iterator::Iterator(Element *)
    #[inline(always)]
    pub const fn new(element: *mut List_Element<T, A>) -> Self {
        List_Iterator { E: element }
    }

    /// `T &operator*() const`.
    ///
    /// # Safety
    /// The iterator points at a live element, not aliased for `'a`.
    // @godot-symbol: List::Iterator::operator*() const
    #[inline(always)]
    pub unsafe fn get<'a>(&self) -> &'a mut T {
        // SAFETY: caller's contract.
        unsafe { &mut (*self.E).value }
    }

    /// `T *operator->() const`.
    ///
    /// # Safety
    /// The iterator points at a live element.
    // @godot-symbol: List::Iterator::operator->() const
    #[inline(always)]
    pub unsafe fn ptr(&self) -> *mut T {
        // SAFETY: caller's contract.
        unsafe { &raw mut (*self.E).value }
    }

    /// `++`.
    ///
    /// # Safety
    /// The iterator points at a live element.
    // @godot-symbol: List::Iterator::operator++()
    #[inline(always)]
    pub unsafe fn inc(&mut self) -> &mut Self {
        // SAFETY: caller's contract.
        self.E = unsafe { (*self.E).next_ptr };
        self
    }

    /// `--`.
    ///
    /// # Safety
    /// The iterator points at a live element.
    // @godot-symbol: List::Iterator::operator--()
    #[inline(always)]
    pub unsafe fn dec(&mut self) -> &mut Self {
        // SAFETY: caller's contract.
        self.E = unsafe { (*self.E).prev_ptr };
        self
    }
}

impl<T, A: Allocator> PartialEq for List_Iterator<T, A> {
    // @godot-symbol: List::Iterator::operator==(const Iterator &) const
    // @godot-symbol: List::Iterator::operator!=(const Iterator &) const
    #[inline(always)]
    fn eq(&self, other: &Self) -> bool {
        self.E == other.E
    }
}

impl<T, A: Allocator> From<List_Iterator<T, A>> for List_ConstIterator<T, A> {
    // @godot-symbol: List::Iterator::operator ConstIterator() const
    #[inline(always)]
    fn from(it: List_Iterator<T, A>) -> Self {
        List_ConstIterator::new(it.E)
    }
}

/// `struct List<T, A>::_Data`.
// @godot-symbol: List::_Data
pub struct List_Data<T, A: Allocator = DefaultAllocator> {
    // @godot-symbol: List::_Data::first
    first: *mut List_Element<T, A>,
    // @godot-symbol: List::_Data::last
    last: *mut List_Element<T, A>,
    // @godot-symbol: List::_Data::size_cache
    size_cache: i32,
}

crate::memnew_result_primary!(impl<T, A: Allocator> List_Data<T, A>);

impl<T, A: Allocator> List_Data<T, A> {
    fn new() -> Self {
        List_Data {
            first: null_mut(),
            last: null_mut(),
            size_cache: 0,
        }
    }

    /// Unlinks and deletes `element`, which must belong to this list.
    // @godot-symbol: List::_Data::erase(Element *)
    fn erase(&mut self, element: *mut List_Element<T, A>) -> bool {
        crate::err_fail_null_v!(element => "p_element", false);
        // SAFETY: a live element (callers' contract).
        unsafe {
            crate::err_fail_cond_v!(!core::ptr::eq((*element).data, self) => "p_element->data != this", false);

            if self.first == element {
                self.first = (*element).next_ptr;
            }

            if self.last == element {
                self.last = (*element).prev_ptr;
            }

            if !(*element).prev_ptr.is_null() {
                (*(*element).prev_ptr).next_ptr = (*element).next_ptr;
            }

            if !(*element).next_ptr.is_null() {
                (*(*element).next_ptr).prev_ptr = (*element).prev_ptr;
            }

            memdelete_allocator::<List_Element<T, A>, A>(element);
        }
        self.size_cache -= 1;

        true
    }
}

/// `template <typename T, typename A = DefaultAllocator> class List`.
// @godot-symbol: List
#[must_use]
pub struct List<T, A: Allocator = DefaultAllocator> {
    // @godot-symbol: List::_data
    _data: *mut List_Data<T, A>,
}

// SAFETY: a list owns its elements and `_Data`; nothing is shared with other lists.
unsafe impl<T: Send, A: Allocator> Send for List<T, A> {}
// SAFETY: as above; `&List` only reads.
unsafe impl<T: Sync, A: Allocator> Sync for List<T, A> {}

impl<T, A: Allocator> Default for List<T, A> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T, A: Allocator> List<T, A> {
    // @godot-symbol: List::List<T, A>()
    #[inline(always)]
    pub const fn new() -> Self {
        List { _data: null_mut() }
    }

    /// `List(List &&p_list)`: takes the elements of `list`, which is left empty.
    // @godot-symbol: List::List<T, A>(List<T, A> &&)
    pub fn from_moved(list: &mut Self) -> Self {
        let s = List { _data: list._data };
        list._data = null_mut();
        s
    }

    /// `void operator=(List &&p_list)`: clears this list (a `_Data` that it keeps after that
    /// is overwritten, as in C++), then takes the elements of `list`, left empty.
    // @godot-symbol: List::operator=(List<T, A> &&)
    pub fn assign_move(&mut self, list: &mut Self) {
        if unlikely(core::ptr::eq(self, list)) {
            return;
        }

        self.clear();
        self._data = list._data;
        list._data = null_mut();
    }

    /// Return a const iterator to the beginning of the list.
    // @godot-symbol: List::front() const [[clang::lifetimebound]]
    #[inline(always)]
    pub fn front(&self) -> Option<&List_Element<T, A>> {
        // SAFETY: null or an element of this list, borrowed with it.
        unsafe { self.front_mut_ptr().as_ref() }
    }

    #[inline(always)]
    fn front_mut_ptr(&self) -> *mut List_Element<T, A> {
        if self._data.is_null() {
            null_mut()
        } else {
            // SAFETY: the `_Data` of this list.
            unsafe { (*self._data).first }
        }
    }

    /// Return an iterator to the beginning of the list.
    // @godot-symbol: List::front() [[clang::lifetimebound]]
    #[inline(always)]
    pub fn front_mut(&mut self) -> *mut List_Element<T, A> {
        self.front_mut_ptr()
    }

    /// Return a const iterator to the last member of the list.
    // @godot-symbol: List::back() const [[clang::lifetimebound]]
    #[inline(always)]
    pub fn back(&self) -> Option<&List_Element<T, A>> {
        // SAFETY: null or an element of this list, borrowed with it.
        unsafe { self.back_mut_ptr().as_ref() }
    }

    #[inline(always)]
    fn back_mut_ptr(&self) -> *mut List_Element<T, A> {
        if self._data.is_null() {
            null_mut()
        } else {
            // SAFETY: the `_Data` of this list.
            unsafe { (*self._data).last }
        }
    }

    /// Return an iterator to the last member of the list.
    // @godot-symbol: List::back() [[clang::lifetimebound]]
    #[inline(always)]
    pub fn back_mut(&mut self) -> *mut List_Element<T, A> {
        self.back_mut_ptr()
    }

    // @godot-symbol: List::pop_back()
    pub fn pop_back(&mut self) {
        if !self._data.is_null() {
            // SAFETY: the `_Data` of this list; its last element.
            unsafe {
                if !(*self._data).last.is_null() {
                    self.erase_element((*self._data).last);
                }
            }
        }
    }

    // @godot-symbol: List::pop_front()
    pub fn pop_front(&mut self) {
        if !self._data.is_null() {
            // SAFETY: the `_Data` of this list; its first element.
            unsafe {
                if !(*self._data).first.is_null() {
                    self.erase_element((*self._data).first);
                }
            }
        }
    }

    /// Find an element in the list (`it->value == p_val`).
    // @godot-symbol: List::find(const T_v &) const [[clang::lifetimebound]]
    pub fn find<V: ?Sized>(&self, val: &V) -> Option<&List_Element<T, A>>
    where
        T: PartialEq<V>,
    {
        let mut it = self.front();
        while let Some(e) = it {
            if e.value == *val {
                return Some(e);
            }
            it = e.next();
        }

        None
    }

    /// Find an element in the list (`it->value == p_val`); null if none.
    // @godot-symbol: List::find(const T_v &) [[clang::lifetimebound]]
    pub fn find_mut<V: ?Sized>(&mut self, val: &V) -> *mut List_Element<T, A>
    where
        T: PartialEq<V>,
    {
        let mut it = self.front_mut_ptr();
        // SAFETY: elements of this list.
        unsafe {
            while !it.is_null() {
                if (*it).value == *val {
                    return it;
                }
                it = (*it).next_ptr;
            }
        }

        null_mut()
    }

    /// Erase an element in the list, by iterator pointing to it. Return true if it was
    /// found/erased (the `_Data` is freed with the last element).
    ///
    /// # Safety
    /// `element` is null or a live element (of any list: an element of another list is an
    /// error, as in C++), not borrowed.
    // @godot-symbol: List::erase(Element *)
    pub unsafe fn erase_element(&mut self, element: *mut List_Element<T, A>) -> bool {
        if !self._data.is_null() && !element.is_null() {
            // SAFETY: the `_Data` of this list; `element`: caller's contract.
            unsafe {
                let ret = (*self._data).erase(element);

                if (*self._data).size_cache == 0 {
                    memdelete_allocator::<List_Data<T, A>, A>(self._data);
                    self._data = null_mut();
                }

                return ret;
            }
        }

        false
    }

    /// Erase the first element in the list, that contains value.
    // @godot-symbol: List::erase(const T &)
    pub fn erase(&mut self, value: &T) -> bool
    where
        T: PartialEq,
    {
        let i = self.find_mut(value);
        // SAFETY: null or an element of this list.
        unsafe { self.erase_element(i) }
    }

    /// Return whether the list is empty.
    // @godot-symbol: List::is_empty() const
    #[inline(always)]
    pub fn is_empty(&self) -> bool {
        // SAFETY: the `_Data` of this list.
        self._data.is_null() || unsafe { (*self._data).size_cache } == 0
    }

    /// Clear the list.
    // @godot-symbol: List::clear()
    pub fn clear(&mut self) {
        while !self.front_mut_ptr().is_null() {
            let f = self.front_mut_ptr();
            // SAFETY: the first element of this list.
            unsafe { self.erase_element(f) };
        }
    }

    // @godot-symbol: List::size() const
    #[inline(always)]
    pub fn size(&self) -> i32 {
        if self._data.is_null() {
            0
        } else {
            // SAFETY: the `_Data` of this list.
            unsafe { (*self._data).size_cache }
        }
    }

    /// Swaps two elements of this list.
    ///
    /// # Safety
    /// `left` and `right` are null or live elements (of any list: an element of another
    /// list is an error, as in C++), not borrowed.
    // @godot-symbol: List::swap(Element *, Element *)
    pub unsafe fn swap(&mut self, left: *mut List_Element<T, A>, right: *mut List_Element<T, A>) {
        crate::err_fail_cond!(left.is_null() || right.is_null() => "!p_left || !p_right");
        // SAFETY: live elements (caller's contract); the `_Data` of this list.
        unsafe {
            crate::err_fail_cond!((*left).data != self._data => "p_left->data != _data");
            crate::err_fail_cond!((*right).data != self._data => "p_right->data != _data");

            if left == right {
                return;
            }
            let a_prev = (*left).prev_ptr;
            let a_next = (*left).next_ptr;
            let b_prev = (*right).prev_ptr;
            let b_next = (*right).next_ptr;

            if !a_prev.is_null() {
                (*a_prev).next_ptr = right;
            } else {
                (*self._data).first = right;
            }
            if !b_prev.is_null() {
                (*b_prev).next_ptr = left;
            } else {
                (*self._data).first = left;
            }
            if !a_next.is_null() {
                (*a_next).prev_ptr = right;
            } else {
                (*self._data).last = right;
            }
            if !b_next.is_null() {
                (*b_next).prev_ptr = left;
            } else {
                (*self._data).last = left;
            }
            (*left).prev_ptr = if a_next == right { right } else { b_prev };
            (*left).next_ptr = if b_next == left { right } else { b_next };
            (*right).prev_ptr = if b_next == left { left } else { a_prev };
            (*right).next_ptr = if a_next == right { left } else { a_next };
        }
    }

    /// Random access to elements, use with care, do not use for iteration.
    // @godot-symbol: List::get(int) const [[clang::lifetimebound]]
    pub fn get(&self, index: i32) -> &T {
        crate::crash_bad_index!(index => "p_index", self.size() => "size()");

        let mut i = self.front_mut_ptr();
        let mut c = 0;
        // SAFETY: `index` elements follow the first one (checked above).
        unsafe {
            while c < index {
                i = (*i).next_ptr;
                c += 1;
            }

            &(*i).value
        }
    }

    /// Random access to elements, use with care, do not use for iteration.
    // @godot-symbol: List::get(int) [[clang::lifetimebound]]
    pub fn get_mut(&mut self, index: i32) -> &mut T {
        // The `CRASH_BAD_INDEX` reports the C++ function name, `get`.
        fn get<T, A: Allocator>(list: &List<T, A>, index: i32) -> *mut List_Element<T, A> {
            crate::crash_bad_index!(index => "p_index", list.size() => "size()");

            let mut i = list.front_mut_ptr();
            let mut c = 0;
            // SAFETY: `index` elements follow the first one (checked above).
            unsafe {
                while c < index {
                    i = (*i).next_ptr;
                    c += 1;
                }
            }
            i
        }
        // SAFETY: an element of this list, borrowed (uniquely) with it.
        unsafe { &mut (*get(self, index)).value }
    }

    /// Moves an element of this list to its back.
    ///
    /// # Safety
    /// `element` is a live element (of any list: an element of another list is an error, as
    /// in C++), not borrowed.
    // @godot-symbol: List::move_to_back(Element *)
    pub unsafe fn move_to_back(&mut self, element: *mut List_Element<T, A>) {
        // SAFETY: a live element (caller's contract); the `_Data` and elements of this list.
        unsafe {
            crate::err_fail_cond!((*element).data != self._data => "p_element->data != _data");
            if (*element).next_ptr.is_null() {
                return;
            }

            if (*self._data).first == element {
                (*self._data).first = (*element).next_ptr;
            }

            if (*self._data).last == element {
                (*self._data).last = (*element).prev_ptr;
            }

            if !(*element).prev_ptr.is_null() {
                (*(*element).prev_ptr).next_ptr = (*element).next_ptr;
            }

            (*(*element).next_ptr).prev_ptr = (*element).prev_ptr;

            (*(*self._data).last).next_ptr = element;
            (*element).prev_ptr = (*self._data).last;
            (*element).next_ptr = null_mut();
            (*self._data).last = element;
        }
    }

    /// Reverses the order of the values (the elements stay in place).
    // @godot-symbol: List::reverse()
    pub fn reverse(&mut self) {
        let s = self.size() / 2;
        let mut f = self.front_mut_ptr();
        let mut b = self.back_mut_ptr();
        // SAFETY: `s` pairs of distinct elements of this list.
        unsafe {
            for _ in 0..s {
                core::ptr::swap(&raw mut (*f).value, &raw mut (*b).value);
                f = (*f).next_ptr;
                b = (*b).prev_ptr;
            }
        }
    }

    /// Moves an element of this list to its front.
    ///
    /// # Safety
    /// As [`List::move_to_back`].
    // @godot-symbol: List::move_to_front(Element *)
    pub unsafe fn move_to_front(&mut self, element: *mut List_Element<T, A>) {
        // SAFETY: as `move_to_back`.
        unsafe {
            crate::err_fail_cond!((*element).data != self._data => "p_element->data != _data");
            if (*element).prev_ptr.is_null() {
                return;
            }

            if (*self._data).first == element {
                (*self._data).first = (*element).next_ptr;
            }

            if (*self._data).last == element {
                (*self._data).last = (*element).prev_ptr;
            }

            (*(*element).prev_ptr).next_ptr = (*element).next_ptr;

            if !(*element).next_ptr.is_null() {
                (*(*element).next_ptr).prev_ptr = (*element).prev_ptr;
            }

            (*(*self._data).first).prev_ptr = element;
            (*element).next_ptr = (*self._data).first;
            (*element).prev_ptr = null_mut();
            (*self._data).first = element;
        }
    }

    /// Moves `value` before `where_` (null: to the back). No check, as in C++.
    ///
    /// # Safety
    /// `value` is a live element of this list, `where_` null or a live element of this list,
    /// neither borrowed.
    // @godot-symbol: List::move_before(Element *, Element *)
    pub unsafe fn move_before(
        &mut self,
        value: *mut List_Element<T, A>,
        where_: *mut List_Element<T, A>,
    ) {
        // SAFETY: caller's contract.
        unsafe {
            if !(*value).prev_ptr.is_null() {
                (*(*value).prev_ptr).next_ptr = (*value).next_ptr;
            } else {
                (*self._data).first = (*value).next_ptr;
            }
            if !(*value).next_ptr.is_null() {
                (*(*value).next_ptr).prev_ptr = (*value).prev_ptr;
            } else {
                (*self._data).last = (*value).prev_ptr;
            }

            (*value).next_ptr = where_;
            if where_.is_null() {
                (*value).prev_ptr = (*self._data).last;
                (*self._data).last = value;
                return;
            }

            (*value).prev_ptr = (*where_).prev_ptr;

            if !(*where_).prev_ptr.is_null() {
                (*(*where_).prev_ptr).next_ptr = value;
            } else {
                (*self._data).first = value;
            }

            (*where_).prev_ptr = value;
        }
    }

    // @godot-symbol: List::sort()
    pub fn sort(&mut self)
    where
        T: PartialOrd,
    {
        self.sort_custom::<Comparator<T>>();
    }

    /// Merge sort of the elements (`SortList`), stable.
    // @godot-symbol: List::sort_custom()
    pub fn sort_custom<C: Compare<T> + Default>(&mut self) {
        if self.size() < 2 {
            return;
        }

        let mut sorter: SortList<List_Access<T, A>, C> = SortList::default();
        // SAFETY: the elements of this list, linked from first to last.
        unsafe { sorter.sort(&mut (*self._data).first, &mut (*self._data).last) };
    }

    /// `const void *id() const`: the address of the `_Data` (null when there is none).
    // @godot-symbol: List::id() const
    #[inline(always)]
    pub fn id(&self) -> *const c_void {
        self._data as *const c_void
    }

    // @godot-symbol: List::begin()
    #[inline(always)]
    pub fn begin(&mut self) -> List_Iterator<T, A> {
        List_Iterator::new(self.front_mut_ptr())
    }

    // @godot-symbol: List::end()
    #[inline(always)]
    pub fn end(&mut self) -> List_Iterator<T, A> {
        List_Iterator::new(null_mut())
    }

    // @godot-symbol: List::begin() const
    #[inline(always)]
    pub fn begin_const(&self) -> List_ConstIterator<T, A> {
        List_ConstIterator::new(self.front_mut_ptr())
    }

    // @godot-symbol: List::end() const
    #[inline(always)]
    pub fn end_const(&self) -> List_ConstIterator<T, A> {
        List_ConstIterator::new(core::ptr::null())
    }

    /// The values in order (C++ range-for over `begin() const` / `end() const`).
    #[inline(always)]
    pub fn iter(&self) -> List_Iter<'_, T, A> {
        List_Iter {
            e: self.front_mut_ptr(),
            _list: PhantomData,
        }
    }
}

impl<T: Default + Clone, A: Allocator> List<T, A> {
    /// A new `_Data` (first element of the list).
    fn _ensure_data(&mut self) {
        if self._data.is_null() {
            self._data = memnew_allocator!(List_Data::<T, A>::new(), A);
            // SAFETY: a new `_Data`.
            unsafe {
                (*self._data).first = null_mut();
                (*self._data).last = null_mut();
                (*self._data).size_cache = 0;
            }
        }
    }

    /// A new element holding a copy of `value` (a default `T` assigned from it, as in C++).
    fn _new_element(value: &T) -> *mut List_Element<T, A> {
        let n = memnew_allocator!(List_Element::<T, A>::new(), A);
        // SAFETY: a new element.
        unsafe { (*n).value.clone_from(value) };
        n
    }

    /// Store a new element at the end of the list.
    // @godot-symbol: List::push_back(const T &) [[clang::lifetimebound]]
    pub fn push_back(&mut self, value: &T) -> *mut List_Element<T, A> {
        self._ensure_data();

        let n = Self::_new_element(value);

        // SAFETY: a new element; the `_Data` and elements of this list.
        unsafe {
            (*n).prev_ptr = (*self._data).last;
            (*n).next_ptr = null_mut();
            (*n).data = self._data;

            if !(*self._data).last.is_null() {
                (*(*self._data).last).next_ptr = n;
            }

            (*self._data).last = n;

            if (*self._data).first.is_null() {
                (*self._data).first = n;
            }

            (*self._data).size_cache += 1;
        }

        n
    }

    /// Store a new element at the beginning of the list.
    // @godot-symbol: List::push_front(const T &) [[clang::lifetimebound]]
    pub fn push_front(&mut self, value: &T) -> *mut List_Element<T, A> {
        self._ensure_data();

        let n = Self::_new_element(value);
        // SAFETY: as `push_back`.
        unsafe {
            (*n).prev_ptr = null_mut();
            (*n).next_ptr = (*self._data).first;
            (*n).data = self._data;

            if !(*self._data).first.is_null() {
                (*(*self._data).first).prev_ptr = n;
            }

            (*self._data).first = n;

            if (*self._data).last.is_null() {
                (*self._data).last = n;
            }

            (*self._data).size_cache += 1;
        }

        n
    }

    /// Inserts `value` after `element` (null: at the back).
    ///
    /// # Safety
    /// `element` is null or a live element (of any list: an element of another list
    /// crashes, as in C++), not borrowed.
    // @godot-symbol: List::insert_after(Element *, const T &) [[clang::lifetimebound]]
    pub unsafe fn insert_after(
        &mut self,
        element: *mut List_Element<T, A>,
        value: &T,
    ) -> *mut List_Element<T, A> {
        // SAFETY: a live element (caller's contract).
        crate::crash_cond!(!element.is_null() && (self._data.is_null() || unsafe { (*element).data } != self._data) => "p_element && (!_data || p_element->data != _data)");

        if element.is_null() {
            return self.push_back(value);
        }

        let n = Self::_new_element(value);
        // SAFETY: a new element; `element` and the `_Data` of this list.
        unsafe {
            (*n).prev_ptr = element;
            (*n).next_ptr = (*element).next_ptr;
            (*n).data = self._data;

            if (*element).next_ptr.is_null() {
                (*self._data).last = n;
            } else {
                (*(*element).next_ptr).prev_ptr = n;
            }

            (*element).next_ptr = n;

            (*self._data).size_cache += 1;
        }

        n
    }

    /// Inserts `value` before `element` (null: at the back).
    ///
    /// # Safety
    /// As [`List::insert_after`].
    // @godot-symbol: List::insert_before(Element *, const T &) [[clang::lifetimebound]]
    pub unsafe fn insert_before(
        &mut self,
        element: *mut List_Element<T, A>,
        value: &T,
    ) -> *mut List_Element<T, A> {
        // SAFETY: a live element (caller's contract).
        crate::crash_cond!(!element.is_null() && (self._data.is_null() || unsafe { (*element).data } != self._data) => "p_element && (!_data || p_element->data != _data)");

        if element.is_null() {
            return self.push_back(value);
        }

        let n = Self::_new_element(value);
        // SAFETY: as `insert_after`.
        unsafe {
            (*n).prev_ptr = (*element).prev_ptr;
            (*n).next_ptr = element;
            (*n).data = self._data;

            if (*element).prev_ptr.is_null() {
                (*self._data).first = n;
            } else {
                (*(*element).prev_ptr).next_ptr = n;
            }

            (*element).prev_ptr = n;

            (*self._data).size_cache += 1;
        }

        n
    }

    /// Copy the list: `void operator=(const List &p_list)` (clears first; no
    /// self-assignment check in C++, which Rust cannot express anyway).
    // @godot-symbol: List::operator=(const List<T, A> &)
    pub fn assign(&mut self, list: &Self) {
        self.clear();
        let mut it = list.front();
        while let Some(e) = it {
            self.push_back(e.get());
            it = e.next();
        }
    }

    /// `List(std::initializer_list<T> p_init)`.
    // @godot-symbol: List::List<T, A>(std::initializer_list<T>)
    pub fn from_slice(init: &[T]) -> Self {
        let mut s = Self::new();
        for e in init {
            s.push_back(e);
        }
        s
    }
}

impl<T: Default + Clone, A: Allocator> Clone for List<T, A> {
    /// `explicit List(const List &p_list)`.
    // @godot-symbol: List::List<T, A>(const List<T, A> &)
    fn clone(&self) -> Self {
        let mut s = Self::new();
        let mut it = self.front();
        while let Some(e) = it {
            s.push_back(e.get());
            it = e.next();
        }
        s
    }

    fn clone_from(&mut self, source: &Self) {
        self.assign(source);
    }
}

impl<T, A: Allocator> Drop for List<T, A> {
    /// Clears, then deletes the `_Data` (`ERR_FAIL_COND(_data->size_cache)`, written out to
    /// name the function `~List`, ADR-0012).
    // @godot-symbol: List::~List<T, A>()
    fn drop(&mut self) {
        self.clear();
        if !self._data.is_null() {
            // SAFETY: the `_Data` of this list.
            if unlikely(unsafe { (*self._data).size_cache } != 0) {
                _err_print_error(
                    "~List",
                    file!(),
                    line!() as i32,
                    "Condition \"_data->size_cache\" is true.",
                    "",
                    false,
                    ErrorHandlerType::ErrHandlerError,
                );
                return;
            }
            // SAFETY: the `_Data` of this list, without elements.
            unsafe { memdelete_allocator::<List_Data<T, A>, A>(self._data) };
        }
    }
}

/// The `SortList` accessors of `List` elements: `&Element::value`, `&Element::prev_ptr`,
/// `&Element::next_ptr`.
struct List_Access<T, A: Allocator>(PhantomData<(T, A)>);

// SAFETY: the accessors read and write the members of live elements.
unsafe impl<T, A: Allocator> SortListAccess for List_Access<T, A> {
    type Element = List_Element<T, A>;
    type Value = T;
    #[inline(always)]
    unsafe fn value<'a>(element: *mut List_Element<T, A>) -> &'a T {
        // SAFETY: caller's contract.
        unsafe { &(*element).value }
    }
    #[inline(always)]
    unsafe fn prev(element: *mut List_Element<T, A>) -> *mut List_Element<T, A> {
        // SAFETY: caller's contract.
        unsafe { (*element).prev_ptr }
    }
    #[inline(always)]
    unsafe fn set_prev(element: *mut List_Element<T, A>, p: *mut List_Element<T, A>) {
        // SAFETY: caller's contract.
        unsafe { (*element).prev_ptr = p };
    }
    #[inline(always)]
    unsafe fn next(element: *mut List_Element<T, A>) -> *mut List_Element<T, A> {
        // SAFETY: caller's contract.
        unsafe { (*element).next_ptr }
    }
    #[inline(always)]
    unsafe fn set_next(element: *mut List_Element<T, A>, p: *mut List_Element<T, A>) {
        // SAFETY: caller's contract.
        unsafe { (*element).next_ptr = p };
    }
}

/// The values of a [`List`] in order (C++ range-for).
pub struct List_Iter<'a, T, A: Allocator = DefaultAllocator> {
    e: *mut List_Element<T, A>,
    _list: PhantomData<&'a List_Element<T, A>>,
}

impl<'a, T, A: Allocator> Iterator for List_Iter<'a, T, A> {
    type Item = &'a T;

    #[inline(always)]
    fn next(&mut self) -> Option<&'a T> {
        if self.e.is_null() {
            return None;
        }
        // SAFETY: an element of the borrowed list.
        unsafe {
            let v = &(*self.e).value;
            self.e = (*self.e).next_ptr;
            Some(v)
        }
    }
}

impl<'a, T, A: Allocator> IntoIterator for &'a List<T, A> {
    type Item = &'a T;
    type IntoIter = List_Iter<'a, T, A>;

    fn into_iter(self) -> List_Iter<'a, T, A> {
        self.iter()
    }
}
