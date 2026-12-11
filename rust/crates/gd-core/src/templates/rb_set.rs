//! Port of `core/templates/rb_set.h`: `RBSet<T, C, A>`, a set ordered by a red-black tree
//! (comparator `C`, `<` by default; elements are pointer-stable until removed).
//!
//! Elements are `RBSet_Element<T>` (ADR-0005), `#[repr(C)]` with the C++ member order: their
//! first members (`color`, `right`, `left`, `parent`) are those of `_GlobalNil`
//! (core/os/memory), the sentinel shared by every tree (C++: `(Element *)&_GlobalNilClass::_nil`).
//! Links and colors are always accessed through that common prefix, valid for the sentinel
//! as for an element; `_next`, `_prev` and `value` are only accessed on elements. The
//! sentinel is never written: `_set_color(nil, BLACK)`, the only write the C++ can make to it
//! (with the color it already has), is skipped, so that trees used by different threads do
//! not race on it. The branch `GLOBALNIL_DISABLED` (one sentinel per tree), which no build
//! option defines, is not ported (ADR-0011).
//!
//! API (ADR-0005): the `const Element *` results are `Option<&RBSet_Element<T>>`, the
//! `Element *` ones of non-`const` overloads `Option<&mut …>` (`find_mut`, `insert`);
//! `Element::next()` / `prev()` (non-`const`) give raw pointers, since `&mut` links between
//! elements would alias. `erase(Element *)` is `unsafe` (`erase_element`). Copy and move
//! constructors / assignments: `Clone`, `assign`, `from_moved`, `assign_move`.
// @godot-unit: core/templates/rb_set

use crate::memnew_allocator;
use crate::os::memory::{
    _GlobalNil, _GlobalNilClass, Allocator, DefaultAllocator, memdelete_allocator,
};
use crate::typedefs::{Comparator, Compare};
use core::marker::PhantomData;
use core::ptr::null_mut;

/// `enum Color { RED, BLACK }` (private).
// @godot-symbol: RBSet::Color
#[repr(i32)]
#[derive(Clone, Copy)]
enum RBSet_Color {
    // @godot-symbol: RBSet::Color::RED
    Red = 0,
    // @godot-symbol: RBSet::Color::BLACK
    Black = 1,
}

const RED: i32 = RBSet_Color::Red as i32;
const BLACK: i32 = RBSet_Color::Black as i32;

/// `class RBSet<T, C, A>::Element`.
// @godot-symbol: RBSet::Element
#[repr(C)]
pub struct RBSet_Element<T> {
    // @godot-symbol: RBSet::Element::color
    color: i32,
    // @godot-symbol: RBSet::Element::right
    right: *mut RBSet_Element<T>,
    // @godot-symbol: RBSet::Element::left
    left: *mut RBSet_Element<T>,
    // @godot-symbol: RBSet::Element::parent
    parent: *mut RBSet_Element<T>,
    // @godot-symbol: RBSet::Element::_next
    _next: *mut RBSet_Element<T>,
    // @godot-symbol: RBSet::Element::_prev
    _prev: *mut RBSet_Element<T>,
    // @godot-symbol: RBSet::Element::value
    value: T,
}

crate::memnew_result_primary!(impl<T> RBSet_Element<T>);

impl<T: Default> RBSet_Element<T> {
    /// The member initializers: `RED`, null links, a default `T`.
    fn new() -> Self {
        RBSet_Element {
            color: RED,
            right: null_mut(),
            left: null_mut(),
            parent: null_mut(),
            _next: null_mut(),
            _prev: null_mut(),
            value: T::default(),
        }
    }
}

impl<T> RBSet_Element<T> {
    // @godot-symbol: RBSet::Element::next() const
    #[inline]
    pub fn next(&self) -> Option<&RBSet_Element<T>> {
        // SAFETY: null or an element of the same set, borrowed with it.
        unsafe { self._next.as_ref() }
    }

    /// The next element (null after the last one).
    // @godot-symbol: RBSet::Element::next()
    #[inline]
    pub fn next_mut(&mut self) -> *mut RBSet_Element<T> {
        self._next
    }

    // @godot-symbol: RBSet::Element::prev() const
    #[inline]
    pub fn prev(&self) -> Option<&RBSet_Element<T>> {
        // SAFETY: null or an element of the same set, borrowed with it.
        unsafe { self._prev.as_ref() }
    }

    /// The previous element (null before the first one).
    // @godot-symbol: RBSet::Element::prev()
    #[inline]
    pub fn prev_mut(&mut self) -> *mut RBSet_Element<T> {
        self._prev
    }

    // @godot-symbol: RBSet::Element::get() const
    #[inline]
    pub fn get(&self) -> &T {
        &self.value
    }

    /// The value (changing how it compares breaks the set, as in C++).
    // @godot-symbol: RBSet::Element::get()
    #[inline]
    pub fn get_mut(&mut self) -> &mut T {
        &mut self.value
    }
}

// --- links through the `_GlobalNil` prefix (valid for the sentinel and the elements) ---

#[inline(always)]
fn hdr<T>(n: *mut RBSet_Element<T>) -> *mut _GlobalNil {
    n.cast()
}
/// # Safety
/// `n` is the sentinel or a live element.
#[inline(always)]
unsafe fn color<T>(n: *mut RBSet_Element<T>) -> i32 {
    // SAFETY: caller's contract.
    unsafe { (*hdr(n)).color }
}
/// # Safety
/// As [`color`].
#[inline(always)]
unsafe fn left<T>(n: *mut RBSet_Element<T>) -> *mut RBSet_Element<T> {
    // SAFETY: caller's contract.
    unsafe { (*hdr(n)).left.cast() }
}
/// # Safety
/// As [`color`].
#[inline(always)]
unsafe fn right<T>(n: *mut RBSet_Element<T>) -> *mut RBSet_Element<T> {
    // SAFETY: caller's contract.
    unsafe { (*hdr(n)).right.cast() }
}
/// # Safety
/// As [`color`].
#[inline(always)]
unsafe fn parent<T>(n: *mut RBSet_Element<T>) -> *mut RBSet_Element<T> {
    // SAFETY: caller's contract.
    unsafe { (*hdr(n)).parent.cast() }
}
/// # Safety
/// `n` is a live element (never the sentinel).
#[inline(always)]
unsafe fn set_left<T>(n: *mut RBSet_Element<T>, v: *mut RBSet_Element<T>) {
    // SAFETY: caller's contract.
    unsafe { (*hdr(n)).left = v.cast() }
}
/// # Safety
/// As [`set_left`].
#[inline(always)]
unsafe fn set_right<T>(n: *mut RBSet_Element<T>, v: *mut RBSet_Element<T>) {
    // SAFETY: caller's contract.
    unsafe { (*hdr(n)).right = v.cast() }
}
/// # Safety
/// As [`set_left`].
#[inline(always)]
unsafe fn set_parent<T>(n: *mut RBSet_Element<T>, v: *mut RBSet_Element<T>) {
    // SAFETY: caller's contract.
    unsafe { (*hdr(n)).parent = v.cast() }
}

/// `typedef T ValueType;`
// @godot-symbol: RBSet::ValueType
pub type RBSet_ValueType<T> = T;

/// `struct RBSet<T, C, A>::Iterator`: an element pointer.
// @godot-symbol: RBSet::Iterator
pub struct RBSet_Iterator<T> {
    // @godot-symbol: RBSet::Iterator::E
    E: *mut RBSet_Element<T>,
}

impl<T> Clone for RBSet_Iterator<T> {
    // @godot-symbol: RBSet::Iterator::Iterator(const Iterator &)
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for RBSet_Iterator<T> {}

impl<T> core::fmt::Debug for RBSet_Iterator<T> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_tuple("RBSet_Iterator").field(&self.E).finish()
    }
}

impl<T> Default for RBSet_Iterator<T> {
    // @godot-symbol: RBSet::Iterator::Iterator()
    fn default() -> Self {
        RBSet_Iterator { E: null_mut() }
    }
}

impl<T> RBSet_Iterator<T> {
    // @godot-symbol: RBSet::Iterator::Iterator(Element *)
    #[inline]
    pub const fn new(element: *mut RBSet_Element<T>) -> Self {
        RBSet_Iterator { E: element }
    }

    /// `T &operator*() const`.
    ///
    /// # Safety
    /// The iterator points at a live element, not aliased for `'a`.
    // @godot-symbol: RBSet::Iterator::operator*() const
    #[inline]
    pub unsafe fn get<'a>(&self) -> &'a mut T {
        // SAFETY: caller's contract.
        unsafe { &mut (*self.E).value }
    }

    /// `T *operator->() const`.
    ///
    /// # Safety
    /// The iterator points at a live element.
    // @godot-symbol: RBSet::Iterator::operator->() const
    #[inline]
    pub unsafe fn ptr(&self) -> *mut T {
        // SAFETY: caller's contract.
        unsafe { &raw mut (*self.E).value }
    }

    /// `++`: the next element.
    ///
    /// # Safety
    /// The iterator points at a live element.
    // @godot-symbol: RBSet::Iterator::operator++()
    #[inline]
    pub unsafe fn inc(&mut self) -> &mut Self {
        // SAFETY: caller's contract.
        self.E = unsafe { (*self.E)._next };
        self
    }

    /// `--`: the previous element.
    ///
    /// # Safety
    /// The iterator points at a live element.
    // @godot-symbol: RBSet::Iterator::operator--()
    #[inline]
    pub unsafe fn dec(&mut self) -> &mut Self {
        // SAFETY: caller's contract.
        self.E = unsafe { (*self.E)._prev };
        self
    }

    /// `explicit operator bool() const`.
    // @godot-symbol: RBSet::Iterator::operator bool() const
    #[inline]
    pub fn is_valid(&self) -> bool {
        !self.E.is_null()
    }
}

impl<T> PartialEq for RBSet_Iterator<T> {
    // @godot-symbol: RBSet::Iterator::operator==(const Iterator &) const
    // @godot-symbol: RBSet::Iterator::operator!=(const Iterator &) const
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        self.E == other.E
    }
}

/// `struct RBSet<T, C, A>::ConstIterator`: a `const` element pointer.
// @godot-symbol: RBSet::ConstIterator
pub struct RBSet_ConstIterator<T> {
    // @godot-symbol: RBSet::ConstIterator::E
    E: *const RBSet_Element<T>,
}

impl<T> Clone for RBSet_ConstIterator<T> {
    // @godot-symbol: RBSet::ConstIterator::ConstIterator(const ConstIterator &)
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for RBSet_ConstIterator<T> {}

impl<T> core::fmt::Debug for RBSet_ConstIterator<T> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_tuple("RBSet_ConstIterator").field(&self.E).finish()
    }
}

impl<T> Default for RBSet_ConstIterator<T> {
    // @godot-symbol: RBSet::ConstIterator::ConstIterator()
    fn default() -> Self {
        RBSet_ConstIterator {
            E: core::ptr::null(),
        }
    }
}

impl<T> RBSet_ConstIterator<T> {
    // @godot-symbol: RBSet::ConstIterator::ConstIterator(const Element *)
    #[inline]
    pub const fn new(element: *const RBSet_Element<T>) -> Self {
        RBSet_ConstIterator { E: element }
    }

    /// `const T &operator*() const`.
    ///
    /// # Safety
    /// The iterator points at a live element, not mutated for `'a`.
    // @godot-symbol: RBSet::ConstIterator::operator*() const
    #[inline]
    pub unsafe fn get<'a>(&self) -> &'a T {
        // SAFETY: caller's contract.
        unsafe { &(*self.E).value }
    }

    /// `const T *operator->() const`.
    ///
    /// # Safety
    /// The iterator points at a live element.
    // @godot-symbol: RBSet::ConstIterator::operator->() const
    #[inline]
    pub unsafe fn ptr(&self) -> *const T {
        // SAFETY: caller's contract.
        unsafe { &raw const (*self.E).value }
    }

    /// `++`: the next element.
    ///
    /// # Safety
    /// The iterator points at a live element.
    // @godot-symbol: RBSet::ConstIterator::operator++()
    #[inline]
    pub unsafe fn inc(&mut self) -> &mut Self {
        // SAFETY: caller's contract.
        self.E = unsafe { (*self.E)._next };
        self
    }

    /// `--`: the previous element.
    ///
    /// # Safety
    /// The iterator points at a live element.
    // @godot-symbol: RBSet::ConstIterator::operator--()
    #[inline]
    pub unsafe fn dec(&mut self) -> &mut Self {
        // SAFETY: caller's contract.
        self.E = unsafe { (*self.E)._prev };
        self
    }

    /// `explicit operator bool() const`.
    // @godot-symbol: RBSet::ConstIterator::operator bool() const
    #[inline]
    pub fn is_valid(&self) -> bool {
        !self.E.is_null()
    }
}

impl<T> PartialEq for RBSet_ConstIterator<T> {
    // @godot-symbol: RBSet::ConstIterator::operator==(const ConstIterator &) const
    // @godot-symbol: RBSet::ConstIterator::operator!=(const ConstIterator &) const
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        core::ptr::eq(self.E, other.E)
    }
}

/// `struct RBSet<T, C, A>::_Data`.
// @godot-symbol: RBSet::_Data
struct RBSet_Data<T, A: Allocator> {
    // @godot-symbol: RBSet::_Data::_root
    _root: *mut RBSet_Element<T>,
    // @godot-symbol: RBSet::_Data::_nil
    _nil: *mut RBSet_Element<T>,
    // @godot-symbol: RBSet::_Data::size_cache
    size_cache: i32,
    _allocator: PhantomData<A>,
}

impl<T, A: Allocator> RBSet_Data<T, A> {
    /// `_Data()`: the shared sentinel (`GLOBALNIL_DISABLED` is never defined).
    // @godot-symbol: RBSet::_Data::_Data()
    #[inline]
    fn new() -> Self {
        RBSet_Data {
            _root: null_mut(),
            _nil: _GlobalNilClass::_nil().cast(),
            size_cache: 0,
            _allocator: PhantomData,
        }
    }

    // @godot-symbol: RBSet::_Data::_free_root()
    fn _free_root(&mut self) {
        if !self._root.is_null() {
            // SAFETY: the root comes from `_create_root` (`memnew_allocator!` with `A`).
            unsafe { memdelete_allocator::<RBSet_Element<T>, A>(self._root) };
            self._root = null_mut();
        }
    }
}

impl<T: Default, A: Allocator> RBSet_Data<T, A> {
    // @godot-symbol: RBSet::_Data::_create_root()
    fn _create_root(&mut self) {
        self._root = memnew_allocator!(RBSet_Element::<T>::new(), A);
        // SAFETY: a new element.
        unsafe {
            set_parent(self._root, self._nil);
            set_left(self._root, self._nil);
            set_right(self._root, self._nil);
            (*hdr(self._root)).color = BLACK;
        }
    }
}

impl<T, A: Allocator> Drop for RBSet_Data<T, A> {
    // @godot-symbol: RBSet::_Data::~_Data()
    fn drop(&mut self) {
        self._free_root();
    }
}

/// `template <typename T, typename C = Comparator<T>, typename A = DefaultAllocator> class
/// RBSet`.
// @godot-symbol: RBSet
#[must_use]
pub struct RBSet<T, C = Comparator<T>, A: Allocator = DefaultAllocator> {
    // @godot-symbol: RBSet::_data
    _data: RBSet_Data<T, A>,
    _comparator: PhantomData<C>,
}

// SAFETY: a set owns its elements; the shared sentinel is never written (see the module
// documentation), so sets may be sent to and shared between threads like their values.
unsafe impl<T: Send, C, A: Allocator> Send for RBSet<T, C, A> {}
// SAFETY: as above; `&RBSet` only reads.
unsafe impl<T: Sync, C, A: Allocator> Sync for RBSet<T, C, A> {}

impl<T, C, A: Allocator> Default for RBSet<T, C, A> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T, C, A: Allocator> RBSet<T, C, A> {
    // @godot-symbol: RBSet::RBSet<T, C, A>()
    #[inline]
    pub fn new() -> Self {
        RBSet {
            _data: RBSet_Data::new(),
            _comparator: PhantomData,
        }
    }

    /// `RBSet(RBSet &&p_set)`: takes the elements of `set`, which is left empty.
    // @godot-symbol: RBSet::RBSet<T, C, A>(RBSet<T, C, A> &&)
    pub fn from_moved(set: &mut Self) -> Self {
        let mut s = Self::new();
        s._data._root = set._data._root;
        s._data.size_cache = set._data.size_cache;

        set._data._root = null_mut();
        set._data.size_cache = 0;
        s
    }

    /// `void operator=(RBSet &&p_set)`: swaps the elements (`set` gets the old ones).
    // @godot-symbol: RBSet::operator=(RBSet<T, C, A> &&)
    pub fn assign_move(&mut self, set: &mut Self) {
        if core::ptr::eq(self, set) {
            return;
        }

        core::mem::swap(&mut self._data._root, &mut set._data._root);
        core::mem::swap(&mut self._data.size_cache, &mut set._data.size_cache);
    }

    // @godot-symbol: RBSet::_set_color(Element *, int)
    #[doc(hidden)]
    /// Sets a color; the sentinel cannot become red (error). Public for the parity tests.
    ///
    /// # Safety
    /// `node` is the sentinel or a live element of this set.
    pub unsafe fn _set_color(&mut self, node: *mut RBSet_Element<T>, color: i32) {
        crate::err_fail_cond!(node == self._data._nil && color == RED => "p_node == _data._nil && p_color == RED");
        if node == self._data._nil {
            return; // already BLACK: the shared sentinel is never written
        }
        // SAFETY: a live element (caller's contract).
        unsafe { (*hdr(node)).color = color };
    }

    // @godot-symbol: RBSet::_rotate_left(Element *)
    fn _rotate_left(&mut self, node: *mut RBSet_Element<T>) {
        let nil = self._data._nil;
        // SAFETY: `node` and its right child are elements of this tree; its parent is an
        // element or the root.
        unsafe {
            let r = right(node);
            set_right(node, left(r));
            if left(r) != nil {
                set_parent(left(r), node);
            }
            set_parent(r, parent(node));
            if node == left(parent(node)) {
                set_left(parent(node), r);
            } else {
                set_right(parent(node), r);
            }

            set_left(r, node);
            set_parent(node, r);
        }
    }

    // @godot-symbol: RBSet::_rotate_right(Element *)
    fn _rotate_right(&mut self, node: *mut RBSet_Element<T>) {
        let nil = self._data._nil;
        // SAFETY: as `_rotate_left`.
        unsafe {
            let l = left(node);
            set_left(node, right(l));
            if right(l) != nil {
                set_parent(right(l), node);
            }
            set_parent(l, parent(node));
            if node == right(parent(node)) {
                set_right(parent(node), l);
            } else {
                set_left(parent(node), l);
            }

            set_right(l, node);
            set_parent(node, l);
        }
    }

    // @godot-symbol: RBSet::_successor(Element *) const
    fn _successor(&self, p_node: *mut RBSet_Element<T>) -> *mut RBSet_Element<T> {
        let nil = self._data._nil;
        let mut node = p_node;
        // SAFETY: elements of this tree, its root and the sentinel.
        unsafe {
            if right(node) != nil {
                node = right(node);
                while left(node) != nil {
                    /* returns the minimum of the right subtree of node */
                    node = left(node);
                }
                node
            } else {
                while node == right(parent(node)) {
                    node = parent(node);
                }

                if parent(node) == self._data._root {
                    return null_mut(); // No successor, as p_node = last node
                }
                parent(node)
            }
        }
    }

    // @godot-symbol: RBSet::_predecessor(Element *) const
    fn _predecessor(&self, p_node: *mut RBSet_Element<T>) -> *mut RBSet_Element<T> {
        let nil = self._data._nil;
        let mut node = p_node;
        // SAFETY: as `_successor`.
        unsafe {
            if left(node) != nil {
                node = left(node);
                while right(node) != nil {
                    /* returns the minimum of the left subtree of node */
                    node = right(node);
                }
                node
            } else {
                while node == left(parent(node)) {
                    node = parent(node);
                }

                if node == self._data._root {
                    return null_mut(); // No predecessor, as p_node = first node.
                }
                parent(node)
            }
        }
    }

    // @godot-symbol: RBSet::_insert_rb_fix(Element *)
    fn _insert_rb_fix(&mut self, new_node: *mut RBSet_Element<T>) {
        // SAFETY: elements of this tree, its root and the sentinel.
        unsafe {
            let mut node = new_node;
            let mut nparent = parent(node);
            let mut ngrand_parent;

            while color(nparent) == RED {
                ngrand_parent = parent(nparent);

                if nparent == left(ngrand_parent) {
                    if color(right(ngrand_parent)) == RED {
                        self._set_color(nparent, BLACK);
                        self._set_color(right(ngrand_parent), BLACK);
                        self._set_color(ngrand_parent, RED);
                        node = ngrand_parent;
                        nparent = parent(node);
                    } else {
                        if node == right(nparent) {
                            self._rotate_left(nparent);
                            node = nparent;
                            nparent = parent(node);
                        }
                        self._set_color(nparent, BLACK);
                        self._set_color(ngrand_parent, RED);
                        self._rotate_right(ngrand_parent);
                    }
                } else if color(left(ngrand_parent)) == RED {
                    self._set_color(nparent, BLACK);
                    self._set_color(left(ngrand_parent), BLACK);
                    self._set_color(ngrand_parent, RED);
                    node = ngrand_parent;
                    nparent = parent(node);
                } else {
                    if node == left(nparent) {
                        self._rotate_right(nparent);
                        node = nparent;
                        nparent = parent(node);
                    }
                    self._set_color(nparent, BLACK);
                    self._set_color(ngrand_parent, RED);
                    self._rotate_left(ngrand_parent);
                }
            }

            self._set_color(left(self._data._root), BLACK);
        }
    }

    // @godot-symbol: RBSet::_erase_fix_rb(Element *)
    fn _erase_fix_rb(&mut self, p_node: *mut RBSet_Element<T>) {
        // SAFETY: elements of this tree, its root and the sentinel.
        unsafe {
            let root = left(self._data._root);
            let mut node = self._data._nil;
            let mut sibling = p_node;
            let mut parent_ = parent(sibling);

            while node != root {
                // If red node found, will exit at a break
                if color(sibling) == RED {
                    self._set_color(sibling, BLACK);
                    self._set_color(parent_, RED);
                    if sibling == right(parent_) {
                        sibling = left(sibling);
                        self._rotate_left(parent_);
                    } else {
                        sibling = right(sibling);
                        self._rotate_right(parent_);
                    }
                }
                if (color(left(sibling)) == BLACK) && (color(right(sibling)) == BLACK) {
                    self._set_color(sibling, RED);
                    if color(parent_) == RED {
                        self._set_color(parent_, BLACK);
                        break;
                    } else {
                        // loop: haven't found any red nodes yet
                        node = parent_;
                        parent_ = parent(node);
                        sibling = if node == left(parent_) {
                            right(parent_)
                        } else {
                            left(parent_)
                        };
                    }
                } else if sibling == right(parent_) {
                    if color(right(sibling)) == BLACK {
                        self._set_color(left(sibling), BLACK);
                        self._set_color(sibling, RED);
                        self._rotate_right(sibling);
                        sibling = parent(sibling);
                    }
                    self._set_color(sibling, color(parent_));
                    self._set_color(parent_, BLACK);
                    self._set_color(right(sibling), BLACK);
                    self._rotate_left(parent_);
                    break;
                } else {
                    if color(left(sibling)) == BLACK {
                        self._set_color(right(sibling), BLACK);
                        self._set_color(sibling, RED);
                        self._rotate_left(sibling);
                        sibling = parent(sibling);
                    }

                    self._set_color(sibling, color(parent_));
                    self._set_color(parent_, BLACK);
                    self._set_color(left(sibling), BLACK);
                    self._rotate_right(parent_);
                    break;
                }
            }

            crate::err_fail_cond!(color(self._data._nil) != BLACK => "_data._nil->color != BLACK");
        }
    }

    // @godot-symbol: RBSet::_erase(Element *)
    fn _erase(&mut self, p_node: *mut RBSet_Element<T>) {
        let nil = self._data._nil;
        // SAFETY: `p_node` is an element of this tree (callers' contract); the others are
        // elements of this tree, its root and the sentinel.
        unsafe {
            let rp = if (left(p_node) == nil) || (right(p_node) == nil) {
                p_node
            } else {
                (*p_node)._next
            };
            let node = if left(rp) == nil { right(rp) } else { left(rp) };

            let sibling = if rp == left(parent(rp)) {
                set_left(parent(rp), node);
                right(parent(rp))
            } else {
                set_right(parent(rp), node);
                left(parent(rp))
            };

            if color(node) == RED {
                set_parent(node, parent(rp));
                self._set_color(node, BLACK);
            } else if color(rp) == BLACK && parent(rp) != self._data._root {
                self._erase_fix_rb(sibling);
            }

            if rp != p_node {
                crate::err_fail_cond!(rp == nil => "rp == _data._nil");

                set_left(rp, left(p_node));
                set_right(rp, right(p_node));
                set_parent(rp, parent(p_node));
                (*hdr(rp)).color = color(p_node);
                if left(p_node) != nil {
                    set_parent(left(p_node), rp);
                }
                if right(p_node) != nil {
                    set_parent(right(p_node), rp);
                }

                if p_node == left(parent(p_node)) {
                    set_left(parent(p_node), rp);
                } else {
                    set_right(parent(p_node), rp);
                }
            }

            if !(*p_node)._next.is_null() {
                (*(*p_node)._next)._prev = (*p_node)._prev;
            }
            if !(*p_node)._prev.is_null() {
                (*(*p_node)._prev)._next = (*p_node)._next;
            }

            memdelete_allocator::<RBSet_Element<T>, A>(p_node);
            self._data.size_cache -= 1;
            crate::err_fail_cond!(color(self._data._nil) == RED => "_data._nil->color == RED");
        }
    }

    // @godot-symbol: RBSet::_calculate_depth(Element *, int &, int) const
    fn _calculate_depth(&self, element: *mut RBSet_Element<T>, max_d: &mut i32, d: i32) {
        if element == self._data._nil {
            return;
        }

        // SAFETY: an element of this tree.
        unsafe {
            self._calculate_depth(left(element), max_d, d + 1);
            self._calculate_depth(right(element), max_d, d + 1);
        }

        if d > *max_d {
            *max_d = d;
        }
    }

    // @godot-symbol: RBSet::_cleanup_tree(Element *)
    fn _cleanup_tree(&mut self, element: *mut RBSet_Element<T>) {
        if element == self._data._nil {
            return;
        }

        // SAFETY: an element of this tree, deleted after its subtrees.
        unsafe {
            self._cleanup_tree(left(element));
            self._cleanup_tree(right(element));
            memdelete_allocator::<RBSet_Element<T>, A>(element);
        }
    }

    /// `Element *front() const`, as a pointer.
    fn _front(&self) -> *mut RBSet_Element<T> {
        if self._data._root.is_null() {
            return null_mut();
        }

        // SAFETY: the root, elements of this tree and the sentinel.
        unsafe {
            let mut e = left(self._data._root);
            if e == self._data._nil {
                return null_mut();
            }

            while left(e) != self._data._nil {
                e = left(e);
            }

            e
        }
    }

    /// `Element *back() const`, as a pointer.
    fn _back(&self) -> *mut RBSet_Element<T> {
        if self._data._root.is_null() {
            return null_mut();
        }

        // SAFETY: as `_front`.
        unsafe {
            let mut e = left(self._data._root);
            if e == self._data._nil {
                return null_mut();
            }

            while right(e) != self._data._nil {
                e = right(e);
            }

            e
        }
    }

    /// `void erase(Element *p_element)`: removes an element (null: nothing).
    ///
    /// # Safety
    /// `element` is null or a live element of this set, reached through a mutable access
    /// (`insert`, `find_mut`, `next_mut`, an `RBSet_Iterator`).
    // @godot-symbol: RBSet::erase(Element *)
    pub unsafe fn erase_element(&mut self, element: *mut RBSet_Element<T>) {
        if self._data._root.is_null() || element.is_null() {
            return;
        }

        self._erase(element);
        if self._data.size_cache == 0 && !self._data._root.is_null() {
            self._data._free_root();
        }
    }

    // @godot-symbol: RBSet::front() const
    #[inline]
    pub fn front(&self) -> Option<&RBSet_Element<T>> {
        // SAFETY: null or an element of this set, borrowed with it.
        unsafe { self._front().as_ref() }
    }

    // @godot-symbol: RBSet::back() const
    #[inline]
    pub fn back(&self) -> Option<&RBSet_Element<T>> {
        // SAFETY: as `front`.
        unsafe { self._back().as_ref() }
    }

    // @godot-symbol: RBSet::is_empty() const
    #[inline]
    pub fn is_empty(&self) -> bool {
        self._data.size_cache == 0
    }

    // @godot-symbol: RBSet::size() const
    #[inline]
    pub fn size(&self) -> i32 {
        self._data.size_cache
    }

    /// Used for debug mostly.
    // @godot-symbol: RBSet::calculate_depth() const
    pub fn calculate_depth(&self) -> i32 {
        if self._data._root.is_null() {
            return 0;
        }

        let mut max_d = 0;
        // SAFETY: the root.
        self._calculate_depth(unsafe { left(self._data._root) }, &mut max_d, 0);
        max_d
    }

    // @godot-symbol: RBSet::clear()
    pub fn clear(&mut self) {
        if self._data._root.is_null() {
            return;
        }

        // SAFETY: the root.
        self._cleanup_tree(unsafe { left(self._data._root) });
        // SAFETY: the root.
        unsafe { set_left(self._data._root, self._data._nil) };
        self._data.size_cache = 0;
        self._data._free_root();
    }

    // @godot-symbol: RBSet::begin()
    #[inline]
    pub fn begin(&mut self) -> RBSet_Iterator<T> {
        RBSet_Iterator::new(self._front())
    }

    // @godot-symbol: RBSet::end()
    #[inline]
    pub fn end(&mut self) -> RBSet_Iterator<T> {
        RBSet_Iterator::new(null_mut())
    }

    // @godot-symbol: RBSet::begin() const
    #[inline]
    pub fn begin_const(&self) -> RBSet_ConstIterator<T> {
        RBSet_ConstIterator::new(self._front())
    }

    // @godot-symbol: RBSet::end() const
    #[inline]
    pub fn end_const(&self) -> RBSet_ConstIterator<T> {
        RBSet_ConstIterator::new(core::ptr::null())
    }

    /// The values in order (C++ range-for over `begin() const` / `end() const`).
    #[inline]
    pub fn iter(&self) -> RBSet_Iter<'_, T> {
        RBSet_Iter {
            e: self._front(),
            _set: PhantomData,
        }
    }

    /// The tree in pre-order, `None` for the sentinel: `(value, color)` (`0` red, `1`
    /// black). Not in C++: for the parity tests, which compare the shape of the tree.
    #[doc(hidden)]
    pub fn _test_shape(&self) -> Vec<Option<(&T, i32)>> {
        fn walk<T>(
            nil: *mut RBSet_Element<T>,
            e: *mut RBSet_Element<T>,
            out: &mut Vec<Option<(&T, i32)>>,
        ) {
            if e == nil {
                out.push(None);
                return;
            }
            // SAFETY: an element of the tree, borrowed with the set.
            unsafe {
                out.push(Some((&(*e).value, color(e))));
                walk(nil, left(e), out);
                walk(nil, right(e), out);
            }
        }
        let mut out = Vec::new();
        if !self._data._root.is_null() {
            // SAFETY: the root.
            walk(self._data._nil, unsafe { left(self._data._root) }, &mut out);
        }
        out
    }
}

impl<T, C: Compare<T> + Default, A: Allocator> RBSet<T, C, A> {
    // @godot-symbol: RBSet::_find(const T &) const
    fn _find(&self, value: &T) -> *mut RBSet_Element<T> {
        let nil = self._data._nil;
        let less = C::default();
        // SAFETY: the root, elements of this tree and the sentinel.
        unsafe {
            let mut node = left(self._data._root);

            while node != nil {
                if less.compare(value, &(*node).value) {
                    node = left(node);
                } else if less.compare(&(*node).value, value) {
                    node = right(node);
                } else {
                    return node; // found
                }
            }
        }

        null_mut()
    }

    // @godot-symbol: RBSet::_lower_bound(const T &) const
    fn _lower_bound(&self, value: &T) -> *mut RBSet_Element<T> {
        let nil = self._data._nil;
        let less = C::default();
        // SAFETY: as `_find`.
        unsafe {
            let mut node = left(self._data._root);
            let mut prev: *mut RBSet_Element<T> = null_mut();

            while node != nil {
                prev = node;

                if less.compare(value, &(*node).value) {
                    node = left(node);
                } else if less.compare(&(*node).value, value) {
                    node = right(node);
                } else {
                    return node; // found
                }
            }

            if prev.is_null() {
                return null_mut(); // tree empty
            }

            if less.compare(&(*prev).value, value) {
                prev = (*prev)._next;
            }

            prev
        }
    }

    // @godot-symbol: RBSet::find(const T &) const
    pub fn find(&self, value: &T) -> Option<&RBSet_Element<T>> {
        if self._data._root.is_null() {
            return None;
        }

        // SAFETY: null or an element of this set, borrowed with it.
        unsafe { self._find(value).as_ref() }
    }

    // @godot-symbol: RBSet::find(const T &)
    pub fn find_mut(&mut self, value: &T) -> Option<&mut RBSet_Element<T>> {
        if self._data._root.is_null() {
            return None;
        }

        // SAFETY: null or an element of this set, borrowed (uniquely) with it.
        unsafe { self._find(value).as_mut() }
    }

    // @godot-symbol: RBSet::lower_bound(const T &) const
    pub fn lower_bound(&self, value: &T) -> Option<&RBSet_Element<T>> {
        if self._data._root.is_null() {
            return None;
        }
        // SAFETY: as `find`.
        unsafe { self._lower_bound(value).as_ref() }
    }

    // @godot-symbol: RBSet::has(const T &) const
    pub fn has(&self, value: &T) -> bool {
        self.find(value).is_some()
    }

    // @godot-symbol: RBSet::erase(const T &)
    pub fn erase(&mut self, value: &T) -> bool {
        if self._data._root.is_null() {
            return false;
        }

        let e = self._find(value);
        if e.is_null() {
            return false;
        }

        self._erase(e);
        if self._data.size_cache == 0 && !self._data._root.is_null() {
            self._data._free_root();
        }
        true
    }
}

impl<T: Default + Clone, C: Compare<T> + Default, A: Allocator> RBSet<T, C, A> {
    /// Inserts `value` (a default `T` assigned from it, as in C++) unless an equal value is
    /// already there: returns the element of `value`.
    // @godot-symbol: RBSet::_insert(const T &)
    fn _insert(&mut self, value: &T) -> *mut RBSet_Element<T> {
        let nil = self._data._nil;
        let less = C::default();
        let mut new_parent = self._data._root;
        // SAFETY: the root, elements of this tree and the sentinel.
        unsafe {
            let mut node = left(self._data._root);

            while node != nil {
                new_parent = node;

                if less.compare(value, &(*node).value) {
                    node = left(node);
                } else if less.compare(&(*node).value, value) {
                    node = right(node);
                } else {
                    return node; // Return existing node
                }
            }
        }

        let new_node = memnew_allocator!(RBSet_Element::<T>::new(), A);
        // SAFETY: a new element, its parent (an element or the root), elements of this tree.
        unsafe {
            set_parent(new_node, new_parent);
            set_right(new_node, nil);
            set_left(new_node, nil);
            (*new_node).value.clone_from(value);

            if new_parent == self._data._root || less.compare(value, &(*new_parent).value) {
                set_left(new_parent, new_node);
            } else {
                set_right(new_parent, new_node);
            }

            (*new_node)._next = self._successor(new_node);
            (*new_node)._prev = self._predecessor(new_node);
            if !(*new_node)._next.is_null() {
                (*(*new_node)._next)._prev = new_node;
            }
            if !(*new_node)._prev.is_null() {
                (*(*new_node)._prev)._next = new_node;
            }

            self._data.size_cache += 1;
            self._insert_rb_fix(new_node);
            new_node
        }
    }

    // @godot-symbol: RBSet::insert(const T &)
    pub fn insert(&mut self, value: &T) -> &mut RBSet_Element<T> {
        if self._data._root.is_null() {
            self._data._create_root();
        }
        // SAFETY: an element of this set, borrowed (uniquely) with it.
        unsafe { &mut *self._insert(value) }
    }

    /// Clears, then inserts the values of `set` in order ("not the fastest way, but safest
    /// to write").
    // @godot-symbol: RBSet::_copy_from(const RBSet<T, C, A> &)
    fn _copy_from(&mut self, set: &Self) {
        self.clear();
        for value in set.iter() {
            self.insert(value);
        }
    }

    /// `void operator=(const RBSet &p_set)`.
    // @godot-symbol: RBSet::operator=(const RBSet<T, C, A> &)
    pub fn assign(&mut self, set: &Self) {
        if core::ptr::eq(self, set) {
            return;
        }

        self._copy_from(set);
    }

    /// `RBSet(std::initializer_list<T> p_init)`.
    // @godot-symbol: RBSet::RBSet<T, C, A>(std::initializer_list<T>)
    pub fn from_slice(init: &[T]) -> Self {
        let mut s = Self::new();
        for e in init {
            s.insert(e);
        }
        s
    }
}

impl<T: Default + Clone, C: Compare<T> + Default, A: Allocator> Clone for RBSet<T, C, A> {
    /// `explicit RBSet(const RBSet &p_set)`.
    // @godot-symbol: RBSet::RBSet<T, C, A>(const RBSet<T, C, A> &)
    fn clone(&self) -> Self {
        let mut s = Self::new();
        s._copy_from(self);
        s
    }

    fn clone_from(&mut self, source: &Self) {
        self.assign(source);
    }
}

impl<T, C, A: Allocator> Drop for RBSet<T, C, A> {
    // @godot-symbol: RBSet::~RBSet<T, C, A>()
    fn drop(&mut self) {
        self.clear();
    }
}

/// The values of an [`RBSet`] in order (C++ range-for).
pub struct RBSet_Iter<'a, T> {
    e: *mut RBSet_Element<T>,
    _set: PhantomData<&'a RBSet_Element<T>>,
}

impl<'a, T> Iterator for RBSet_Iter<'a, T> {
    type Item = &'a T;

    #[inline]
    fn next(&mut self) -> Option<&'a T> {
        if self.e.is_null() {
            return None;
        }
        // SAFETY: an element of the borrowed set.
        unsafe {
            let v = &(*self.e).value;
            self.e = (*self.e)._next;
            Some(v)
        }
    }
}

impl<'a, T, C, A: Allocator> IntoIterator for &'a RBSet<T, C, A> {
    type Item = &'a T;
    type IntoIter = RBSet_Iter<'a, T>;

    fn into_iter(self) -> RBSet_Iter<'a, T> {
        self.iter()
    }
}
