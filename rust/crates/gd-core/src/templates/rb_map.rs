//! Port of `core/templates/rb_map.h`: `RBMap<K, V, C, A>`, a key-value container (aka
//! dictionary) ordered by key with a red-black tree (comparator `C`, `<` by default;
//! key-values are pointer-stable until removed). Same tree as `RBSet` (core/templates/rb_set),
//! ported separately as in C++.
//!
//! Elements are `RBMap_Element<K, V>` (ADR-0005), `#[repr(C)]` with the C++ member order: their
//! first members (`color`, `right`, `left`, `parent`) are those of `_GlobalNil`
//! (core/os/memory), the sentinel shared by every tree (C++: `(Element *)&_GlobalNilClass::_nil`).
//! Links and colors are always accessed through that common prefix, valid for the sentinel
//! as for an element; `_next`, `_prev` and `_data` are only accessed on elements. The
//! sentinel is never written: `_set_color(nil, BLACK)`, the only write the C++ can make to it
//! (with the color it already has), is skipped, so that trees used by different threads do
//! not race on it. The branch `GLOBALNIL_DISABLED` (one sentinel per tree), which no build
//! option defines, is not ported (ADR-0011).
//!
//! API (ADR-0005): the `const Element *` results are `Option<&RBMap_Element<K, V>>`, the
//! `Element *` ones of non-`const` overloads `Option<&mut …>` (`find_mut`, `insert`, …);
//! `Element::next()` / `prev()` (non-`const`) give raw pointers, since `&mut` links between
//! elements would alias. `erase(Element *)` is `unsafe` (`erase_element`). Copy and move
//! constructors / assignments: `Clone`, `assign`, `from_moved`, `assign_move`. The two
//! `operator[]` differ (the `const` one crashes on a missing key, the other inserts a
//! default value): they are the methods `index` and `index_mut`, not `Index` / `IndexMut`,
//! whose choice would follow the use of the result instead of the constness of the map.
// @godot-unit: core/templates/rb_map

use crate::error::error_macros::{
    _err_flush_stdout, _err_print_error, ErrorHandlerType, GENERATE_TRAP,
};
use crate::memnew_allocator;
use crate::os::memory::{
    _GlobalNil, _GlobalNilClass, Allocator, DefaultAllocator, memdelete_allocator,
};
use crate::templates::pair::KeyValue;
use crate::typedefs::{Comparator, Compare, unlikely};
use core::marker::PhantomData;
use core::ptr::null_mut;

/// `enum Color { RED, BLACK }` (private).
// @godot-symbol: RBMap::Color
#[repr(i32)]
#[derive(Clone, Copy)]
enum RBMap_Color {
    // @godot-symbol: RBMap::Color::RED
    Red = 0,
    // @godot-symbol: RBMap::Color::BLACK
    Black = 1,
}

const RED: i32 = RBMap_Color::Red as i32;
const BLACK: i32 = RBMap_Color::Black as i32;

/// `class RBMap<K, V, C, A>::Element`.
// @godot-symbol: RBMap::Element
#[repr(C)]
pub struct RBMap_Element<K, V> {
    // @godot-symbol: RBMap::Element::color
    color: i32,
    // @godot-symbol: RBMap::Element::right
    right: *mut RBMap_Element<K, V>,
    // @godot-symbol: RBMap::Element::left
    left: *mut RBMap_Element<K, V>,
    // @godot-symbol: RBMap::Element::parent
    parent: *mut RBMap_Element<K, V>,
    // @godot-symbol: RBMap::Element::_next
    _next: *mut RBMap_Element<K, V>,
    // @godot-symbol: RBMap::Element::_prev
    _prev: *mut RBMap_Element<K, V>,
    // @godot-symbol: RBMap::Element::_data
    _data: KeyValue<K, V>,
}

crate::memnew_result_primary!(impl<K, V> RBMap_Element<K, V>);

impl<K, V> RBMap_Element<K, V> {
    /// `Element(const KeyValue<K, V> &p_data) : _data(p_data) {}` (the other members: `RED`,
    /// null links).
    // @godot-symbol: RBMap::Element::Element(const KeyValue<K, V> &)
    fn new(data: KeyValue<K, V>) -> Self {
        RBMap_Element {
            color: RED,
            right: null_mut(),
            left: null_mut(),
            parent: null_mut(),
            _next: null_mut(),
            _prev: null_mut(),
            _data: data,
        }
    }
}

impl<K, V> RBMap_Element<K, V> {
    // @godot-symbol: RBMap::Element::next() const
    #[inline]
    pub fn next(&self) -> Option<&RBMap_Element<K, V>> {
        // SAFETY: null or an element of the same map, borrowed with it.
        unsafe { self._next.as_ref() }
    }

    /// The next element (null after the last one).
    // @godot-symbol: RBMap::Element::next()
    #[inline]
    pub fn next_mut(&mut self) -> *mut RBMap_Element<K, V> {
        self._next
    }

    // @godot-symbol: RBMap::Element::prev() const
    #[inline]
    pub fn prev(&self) -> Option<&RBMap_Element<K, V>> {
        // SAFETY: null or an element of the same map, borrowed with it.
        unsafe { self._prev.as_ref() }
    }

    /// The previous element (null before the first one).
    // @godot-symbol: RBMap::Element::prev()
    #[inline]
    pub fn prev_mut(&mut self) -> *mut RBMap_Element<K, V> {
        self._prev
    }

    // @godot-symbol: RBMap::Element::key_value() const
    #[inline]
    pub fn key_value(&self) -> &KeyValue<K, V> {
        &self._data
    }

    /// The key-value (its key cannot be changed).
    // @godot-symbol: RBMap::Element::key_value()
    #[inline]
    pub fn key_value_mut(&mut self) -> &mut KeyValue<K, V> {
        &mut self._data
    }

    // @godot-symbol: RBMap::Element::key() const
    #[inline]
    pub fn key(&self) -> &K {
        self._data.key()
    }

    // @godot-symbol: RBMap::Element::value() const
    #[inline]
    pub fn value(&self) -> &V {
        &self._data.value
    }

    // @godot-symbol: RBMap::Element::value()
    #[inline]
    pub fn value_mut(&mut self) -> &mut V {
        &mut self._data.value
    }

    // @godot-symbol: RBMap::Element::get() const
    #[inline]
    pub fn get(&self) -> &V {
        &self._data.value
    }

    // @godot-symbol: RBMap::Element::get()
    #[inline]
    pub fn get_mut(&mut self) -> &mut V {
        &mut self._data.value
    }
}

// --- links through the `_GlobalNil` prefix (valid for the sentinel and the elements) ---

#[inline(always)]
fn hdr<K, V>(n: *mut RBMap_Element<K, V>) -> *mut _GlobalNil {
    n.cast()
}
/// # Safety
/// `n` is the sentinel or a live element.
#[inline(always)]
unsafe fn color<K, V>(n: *mut RBMap_Element<K, V>) -> i32 {
    // SAFETY: caller's contract.
    unsafe { (*hdr(n)).color }
}
/// # Safety
/// As [`color`].
#[inline(always)]
unsafe fn left<K, V>(n: *mut RBMap_Element<K, V>) -> *mut RBMap_Element<K, V> {
    // SAFETY: caller's contract.
    unsafe { (*hdr(n)).left.cast() }
}
/// # Safety
/// As [`color`].
#[inline(always)]
unsafe fn right<K, V>(n: *mut RBMap_Element<K, V>) -> *mut RBMap_Element<K, V> {
    // SAFETY: caller's contract.
    unsafe { (*hdr(n)).right.cast() }
}
/// # Safety
/// As [`color`].
#[inline(always)]
unsafe fn parent<K, V>(n: *mut RBMap_Element<K, V>) -> *mut RBMap_Element<K, V> {
    // SAFETY: caller's contract.
    unsafe { (*hdr(n)).parent.cast() }
}
/// # Safety
/// `n` is a live element (never the sentinel).
#[inline(always)]
unsafe fn set_left<K, V>(n: *mut RBMap_Element<K, V>, v: *mut RBMap_Element<K, V>) {
    // SAFETY: caller's contract.
    unsafe { (*hdr(n)).left = v.cast() }
}
/// # Safety
/// As [`set_left`].
#[inline(always)]
unsafe fn set_right<K, V>(n: *mut RBMap_Element<K, V>, v: *mut RBMap_Element<K, V>) {
    // SAFETY: caller's contract.
    unsafe { (*hdr(n)).right = v.cast() }
}
/// # Safety
/// As [`set_left`].
#[inline(always)]
unsafe fn set_parent<K, V>(n: *mut RBMap_Element<K, V>, v: *mut RBMap_Element<K, V>) {
    // SAFETY: caller's contract.
    unsafe { (*hdr(n)).parent = v.cast() }
}

/// `typedef KeyValue<K, V> ValueType;`
// @godot-symbol: RBMap::ValueType
pub type RBMap_ValueType<K, V> = KeyValue<K, V>;

/// `struct RBMap<K, V, C, A>::Iterator`: an element pointer.
// @godot-symbol: RBMap::Iterator
pub struct RBMap_Iterator<K, V> {
    // @godot-symbol: RBMap::Iterator::E
    E: *mut RBMap_Element<K, V>,
}

impl<K, V> Clone for RBMap_Iterator<K, V> {
    // @godot-symbol: RBMap::Iterator::Iterator(const Iterator &)
    fn clone(&self) -> Self {
        *self
    }
}

/// Assignment copies the element pointer (`Iterator &operator=(const Iterator &p_it)`).
// @godot-symbol: RBMap::Iterator::operator=(const Iterator &)
impl<K, V> Copy for RBMap_Iterator<K, V> {}

impl<K, V> core::fmt::Debug for RBMap_Iterator<K, V> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_tuple("RBMap_Iterator").field(&self.E).finish()
    }
}

impl<K, V> Default for RBMap_Iterator<K, V> {
    // @godot-symbol: RBMap::Iterator::Iterator()
    fn default() -> Self {
        RBMap_Iterator { E: null_mut() }
    }
}

impl<K, V> RBMap_Iterator<K, V> {
    // @godot-symbol: RBMap::Iterator::Iterator(Element *)
    #[inline]
    pub const fn new(element: *mut RBMap_Element<K, V>) -> Self {
        RBMap_Iterator { E: element }
    }

    /// `KeyValue<K, V> &operator*() const`.
    ///
    /// # Safety
    /// The iterator points at a live element, not aliased for `'a`.
    // @godot-symbol: RBMap::Iterator::operator*() const
    #[inline]
    pub unsafe fn get<'a>(&self) -> &'a mut KeyValue<K, V> {
        // SAFETY: caller's contract.
        unsafe { &mut (*self.E)._data }
    }

    /// `KeyValue<K, V> *operator->() const`.
    ///
    /// # Safety
    /// The iterator points at a live element.
    // @godot-symbol: RBMap::Iterator::operator->() const
    #[inline]
    pub unsafe fn ptr(&self) -> *mut KeyValue<K, V> {
        // SAFETY: caller's contract.
        unsafe { &raw mut (*self.E)._data }
    }

    /// `++`: the next element.
    ///
    /// # Safety
    /// The iterator points at a live element.
    // @godot-symbol: RBMap::Iterator::operator++()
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
    // @godot-symbol: RBMap::Iterator::operator--()
    #[inline]
    pub unsafe fn dec(&mut self) -> &mut Self {
        // SAFETY: caller's contract.
        self.E = unsafe { (*self.E)._prev };
        self
    }

    /// `explicit operator bool() const`.
    // @godot-symbol: RBMap::Iterator::operator bool() const
    #[inline]
    pub fn is_valid(&self) -> bool {
        !self.E.is_null()
    }
}

impl<K, V> PartialEq for RBMap_Iterator<K, V> {
    // @godot-symbol: RBMap::Iterator::operator==(const Iterator &) const
    // @godot-symbol: RBMap::Iterator::operator!=(const Iterator &) const
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        self.E == other.E
    }
}

/// `struct RBMap<K, V, C, A>::ConstIterator`: a `const` element pointer.
// @godot-symbol: RBMap::ConstIterator
pub struct RBMap_ConstIterator<K, V> {
    // @godot-symbol: RBMap::ConstIterator::E
    E: *const RBMap_Element<K, V>,
}

impl<K, V> Clone for RBMap_ConstIterator<K, V> {
    // @godot-symbol: RBMap::ConstIterator::ConstIterator(const ConstIterator &)
    fn clone(&self) -> Self {
        *self
    }
}

/// Assignment copies the element pointer (`ConstIterator &operator=(const ConstIterator &p_it)`).
// @godot-symbol: RBMap::ConstIterator::operator=(const ConstIterator &)
impl<K, V> Copy for RBMap_ConstIterator<K, V> {}

impl<K, V> core::fmt::Debug for RBMap_ConstIterator<K, V> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_tuple("RBMap_ConstIterator").field(&self.E).finish()
    }
}

impl<K, V> Default for RBMap_ConstIterator<K, V> {
    // @godot-symbol: RBMap::ConstIterator::ConstIterator()
    fn default() -> Self {
        RBMap_ConstIterator {
            E: core::ptr::null(),
        }
    }
}

impl<K, V> RBMap_ConstIterator<K, V> {
    // @godot-symbol: RBMap::ConstIterator::ConstIterator(const Element *)
    #[inline]
    pub const fn new(element: *const RBMap_Element<K, V>) -> Self {
        RBMap_ConstIterator { E: element }
    }

    /// `const KeyValue<K, V> &operator*() const`.
    ///
    /// # Safety
    /// The iterator points at a live element, not mutated for `'a`.
    // @godot-symbol: RBMap::ConstIterator::operator*() const
    #[inline]
    pub unsafe fn get<'a>(&self) -> &'a KeyValue<K, V> {
        // SAFETY: caller's contract.
        unsafe { &(*self.E)._data }
    }

    /// `const KeyValue<K, V> *operator->() const`.
    ///
    /// # Safety
    /// The iterator points at a live element.
    // @godot-symbol: RBMap::ConstIterator::operator->() const
    #[inline]
    pub unsafe fn ptr(&self) -> *const KeyValue<K, V> {
        // SAFETY: caller's contract.
        unsafe { &raw const (*self.E)._data }
    }

    /// `++`: the next element.
    ///
    /// # Safety
    /// The iterator points at a live element.
    // @godot-symbol: RBMap::ConstIterator::operator++()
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
    // @godot-symbol: RBMap::ConstIterator::operator--()
    #[inline]
    pub unsafe fn dec(&mut self) -> &mut Self {
        // SAFETY: caller's contract.
        self.E = unsafe { (*self.E)._prev };
        self
    }

    /// `explicit operator bool() const`.
    // @godot-symbol: RBMap::ConstIterator::operator bool() const
    #[inline]
    pub fn is_valid(&self) -> bool {
        !self.E.is_null()
    }
}

impl<K, V> PartialEq for RBMap_ConstIterator<K, V> {
    // @godot-symbol: RBMap::ConstIterator::operator==(const ConstIterator &) const
    // @godot-symbol: RBMap::ConstIterator::operator!=(const ConstIterator &) const
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        core::ptr::eq(self.E, other.E)
    }
}

/// `struct RBMap<K, V, C, A>::_Data`.
// @godot-symbol: RBMap::_Data
struct RBMap_Data<K, V, A: Allocator> {
    // @godot-symbol: RBMap::_Data::_root
    _root: *mut RBMap_Element<K, V>,
    // @godot-symbol: RBMap::_Data::_nil
    _nil: *mut RBMap_Element<K, V>,
    // @godot-symbol: RBMap::_Data::size_cache
    size_cache: i32,
    _allocator: PhantomData<A>,
}

impl<K, V, A: Allocator> RBMap_Data<K, V, A> {
    /// `_Data()`: the shared sentinel (`GLOBALNIL_DISABLED` is never defined).
    // @godot-symbol: RBMap::_Data::_Data()
    #[inline]
    fn new() -> Self {
        RBMap_Data {
            _root: null_mut(),
            _nil: _GlobalNilClass::_nil().cast(),
            size_cache: 0,
            _allocator: PhantomData,
        }
    }

    // @godot-symbol: RBMap::_Data::_free_root()
    fn _free_root(&mut self) {
        if !self._root.is_null() {
            // SAFETY: the root comes from `_create_root` (`memnew_allocator!` with `A`).
            unsafe { memdelete_allocator::<RBMap_Element<K, V>, A>(self._root) };
            self._root = null_mut();
        }
    }
}

impl<K: Default, V: Default, A: Allocator> RBMap_Data<K, V, A> {
    // @godot-symbol: RBMap::_Data::_create_root()
    fn _create_root(&mut self) {
        self._root = memnew_allocator!(
            RBMap_Element::<K, V>::new(KeyValue::new(K::default(), V::default())),
            A
        );
        // SAFETY: a new element.
        unsafe {
            set_parent(self._root, self._nil);
            set_left(self._root, self._nil);
            set_right(self._root, self._nil);
            (*hdr(self._root)).color = BLACK;
        }
    }
}

impl<K, V, A: Allocator> Drop for RBMap_Data<K, V, A> {
    // @godot-symbol: RBMap::_Data::~_Data()
    fn drop(&mut self) {
        self._free_root();
    }
}

/// `template <typename K, typename V, typename C = Comparator<K>, typename A = DefaultAllocator> class
/// RBMap`.
// @godot-symbol: RBMap
#[must_use]
pub struct RBMap<K, V, C = Comparator<K>, A: Allocator = DefaultAllocator> {
    // @godot-symbol: RBMap::_data
    _data: RBMap_Data<K, V, A>,
    _comparator: PhantomData<C>,
}

// SAFETY: a map owns its elements; the shared sentinel is never written (see the module
// documentation), so maps may be sent to and shared between threads like their values.
unsafe impl<K: Send, V: Send, C, A: Allocator> Send for RBMap<K, V, C, A> {}
// SAFETY: as above; `&RBMap` only reads.
unsafe impl<K: Sync, V: Sync, C, A: Allocator> Sync for RBMap<K, V, C, A> {}

impl<K, V, C, A: Allocator> Default for RBMap<K, V, C, A> {
    fn default() -> Self {
        Self::new()
    }
}

impl<K, V, C, A: Allocator> RBMap<K, V, C, A> {
    // @godot-symbol: RBMap::RBMap<K, V, C, A>()
    #[inline]
    pub fn new() -> Self {
        RBMap {
            _data: RBMap_Data::new(),
            _comparator: PhantomData,
        }
    }

    /// `RBMap(RBMap &&p_map)`: takes the elements of `map`, which is left empty.
    // @godot-symbol: RBMap::RBMap<K, V, C, A>(RBMap<K, V, C, A> &&)
    pub fn from_moved(map: &mut Self) -> Self {
        let mut s = Self::new();
        s._data._root = map._data._root;
        s._data.size_cache = map._data.size_cache;

        map._data._root = null_mut();
        map._data.size_cache = 0;
        s
    }

    /// `void operator=(RBMap &&p_map)`: swaps the elements (`map` gets the old ones).
    // @godot-symbol: RBMap::operator=(RBMap<K, V, C, A> &&)
    pub fn assign_move(&mut self, map: &mut Self) {
        if core::ptr::eq(self, map) {
            return;
        }

        core::mem::swap(&mut self._data._root, &mut map._data._root);
        core::mem::swap(&mut self._data.size_cache, &mut map._data.size_cache);
    }

    // @godot-symbol: RBMap::_set_color(Element *, int)
    #[doc(hidden)]
    /// Sets a color; the sentinel cannot become red (error). Public for the parity tests.
    ///
    /// # Safety
    /// `node` is the sentinel or a live element of this map.
    pub unsafe fn _set_color(&mut self, node: *mut RBMap_Element<K, V>, color: i32) {
        crate::err_fail_cond!(node == self._data._nil && color == RED => "p_node == _data._nil && p_color == RED");
        if node == self._data._nil {
            return; // already BLACK: the shared sentinel is never written
        }
        // SAFETY: a live element (caller's contract).
        unsafe { (*hdr(node)).color = color };
    }

    // @godot-symbol: RBMap::_rotate_left(Element *)
    fn _rotate_left(&mut self, node: *mut RBMap_Element<K, V>) {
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

    // @godot-symbol: RBMap::_rotate_right(Element *)
    fn _rotate_right(&mut self, node: *mut RBMap_Element<K, V>) {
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

    // @godot-symbol: RBMap::_successor(Element *) const
    fn _successor(&self, p_node: *mut RBMap_Element<K, V>) -> *mut RBMap_Element<K, V> {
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

    // @godot-symbol: RBMap::_predecessor(Element *) const
    fn _predecessor(&self, p_node: *mut RBMap_Element<K, V>) -> *mut RBMap_Element<K, V> {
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

    // @godot-symbol: RBMap::_insert_rb_fix(Element *)
    fn _insert_rb_fix(&mut self, new_node: *mut RBMap_Element<K, V>) {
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

    // @godot-symbol: RBMap::_erase_fix_rb(Element *)
    fn _erase_fix_rb(&mut self, p_node: *mut RBMap_Element<K, V>) {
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

    // @godot-symbol: RBMap::_erase(Element *)
    fn _erase(&mut self, p_node: *mut RBMap_Element<K, V>) {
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

            memdelete_allocator::<RBMap_Element<K, V>, A>(p_node);
            self._data.size_cache -= 1;
            crate::err_fail_cond!(color(self._data._nil) == RED => "_data._nil->color == RED");
        }
    }

    // @godot-symbol: RBMap::_calculate_depth(Element *, int &, int) const
    fn _calculate_depth(&self, element: *mut RBMap_Element<K, V>, max_d: &mut i32, d: i32) {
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

    // @godot-symbol: RBMap::_cleanup_tree(Element *)
    fn _cleanup_tree(&mut self, element: *mut RBMap_Element<K, V>) {
        if element == self._data._nil {
            return;
        }

        // SAFETY: an element of this tree, deleted after its subtrees.
        unsafe {
            self._cleanup_tree(left(element));
            self._cleanup_tree(right(element));
            memdelete_allocator::<RBMap_Element<K, V>, A>(element);
        }
    }

    /// `Element *front() const`, as a pointer.
    fn _front(&self) -> *mut RBMap_Element<K, V> {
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
    fn _back(&self) -> *mut RBMap_Element<K, V> {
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
    /// `element` is null or a live element of this map, reached through a mutable access
    /// (`insert`, `find_mut`, `next_mut`, an `RBMap_Iterator`).
    // @godot-symbol: RBMap::erase(Element *)
    pub unsafe fn erase_element(&mut self, element: *mut RBMap_Element<K, V>) {
        if self._data._root.is_null() || element.is_null() {
            return;
        }

        self._erase(element);
        if self._data.size_cache == 0 && !self._data._root.is_null() {
            self._data._free_root();
        }
    }

    // @godot-symbol: RBMap::front() const
    #[inline]
    pub fn front(&self) -> Option<&RBMap_Element<K, V>> {
        // SAFETY: null or an element of this map, borrowed with it.
        unsafe { self._front().as_ref() }
    }

    // @godot-symbol: RBMap::back() const
    #[inline]
    pub fn back(&self) -> Option<&RBMap_Element<K, V>> {
        // SAFETY: as `front`.
        unsafe { self._back().as_ref() }
    }

    // @godot-symbol: RBMap::is_empty() const
    #[inline]
    pub fn is_empty(&self) -> bool {
        self._data.size_cache == 0
    }

    // @godot-symbol: RBMap::size() const
    #[inline]
    pub fn size(&self) -> i32 {
        self._data.size_cache
    }

    /// Used for debug mostly.
    // @godot-symbol: RBMap::calculate_depth() const
    pub fn calculate_depth(&self) -> i32 {
        if self._data._root.is_null() {
            return 0;
        }

        let mut max_d = 0;
        // SAFETY: the root.
        self._calculate_depth(unsafe { left(self._data._root) }, &mut max_d, 0);
        max_d
    }

    // @godot-symbol: RBMap::clear()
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

    // @godot-symbol: RBMap::begin()
    #[inline]
    pub fn begin(&mut self) -> RBMap_Iterator<K, V> {
        RBMap_Iterator::new(self._front())
    }

    // @godot-symbol: RBMap::end()
    #[inline]
    pub fn end(&mut self) -> RBMap_Iterator<K, V> {
        RBMap_Iterator::new(null_mut())
    }

    // @godot-symbol: RBMap::begin() const
    #[inline]
    pub fn begin_const(&self) -> RBMap_ConstIterator<K, V> {
        RBMap_ConstIterator::new(self._front())
    }

    // @godot-symbol: RBMap::end() const
    #[inline]
    pub fn end_const(&self) -> RBMap_ConstIterator<K, V> {
        RBMap_ConstIterator::new(core::ptr::null())
    }

    /// The key-values in key order (C++ range-for over `begin() const` / `end() const`).
    #[inline]
    pub fn iter(&self) -> RBMap_Iter<'_, K, V> {
        RBMap_Iter {
            e: self._front(),
            _map: PhantomData,
        }
    }

    /// The tree in pre-order, `None` for the sentinel: `(key, color)` (`0` red, `1` black).
    /// Not in C++: for the parity tests, which compare the shape of the tree.
    #[doc(hidden)]
    pub fn _test_shape(&self) -> Vec<Option<(&K, i32)>> {
        fn walk<'a, K, V: 'a>(
            nil: *mut RBMap_Element<K, V>,
            e: *mut RBMap_Element<K, V>,
            out: &mut Vec<Option<(&'a K, i32)>>,
        ) {
            if e == nil {
                out.push(None);
                return;
            }
            // SAFETY: an element of the tree, borrowed with the map.
            unsafe {
                out.push(Some(((*e)._data.key(), color(e))));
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

    /// `void remove(const Iterator &p_iter) { return erase(p_iter.E); }`
    ///
    /// # Safety
    /// As [`RBMap::erase_element`] for the element of `iter`.
    // @godot-symbol: RBMap::remove(const Iterator &)
    #[inline]
    pub unsafe fn remove(&mut self, iter: &RBMap_Iterator<K, V>) {
        // SAFETY: caller's contract.
        unsafe { self.erase_element(iter.E) }
    }
}

impl<K, V, C: Compare<K> + Default, A: Allocator> RBMap<K, V, C, A> {
    // @godot-symbol: RBMap::_find(const K &) const
    fn _find(&self, key: &K) -> *mut RBMap_Element<K, V> {
        let nil = self._data._nil;
        let less = C::default();
        // SAFETY: the root, elements of this tree and the sentinel.
        unsafe {
            let mut node = left(self._data._root);

            while node != nil {
                if less.compare(key, (*node)._data.key()) {
                    node = left(node);
                } else if less.compare((*node)._data.key(), key) {
                    node = right(node);
                } else {
                    return node; // found
                }
            }
        }

        null_mut()
    }

    /// The element of the greatest key not greater than `key`.
    // @godot-symbol: RBMap::_find_closest(const K &) const
    fn _find_closest(&self, key: &K) -> *mut RBMap_Element<K, V> {
        let nil = self._data._nil;
        let less = C::default();
        // SAFETY: as `_find`.
        unsafe {
            let mut node = left(self._data._root);
            let mut prev: *mut RBMap_Element<K, V> = null_mut();

            while node != nil {
                prev = node;

                if less.compare(key, (*node)._data.key()) {
                    node = left(node);
                } else if less.compare((*node)._data.key(), key) {
                    node = right(node);
                } else {
                    return node; // found
                }
            }

            if prev.is_null() {
                return null_mut(); // tree empty
            }

            if less.compare(key, (*prev)._data.key()) {
                prev = (*prev)._prev;
            }

            prev
        }
    }

    /// The element of the smallest key not less than `key`.
    // @godot-symbol: RBMap::_lower_bound(const K &) const
    fn _lower_bound(&self, key: &K) -> *mut RBMap_Element<K, V> {
        let nil = self._data._nil;
        let less = C::default();
        // SAFETY: as `_find`.
        unsafe {
            let mut node = left(self._data._root);
            let mut result: *mut RBMap_Element<K, V> = null_mut();

            while node != nil {
                if !less.compare((*node)._data.key(), key) {
                    result = node;
                    node = left(node);
                } else {
                    node = right(node);
                }
            }

            result
        }
    }

    // @godot-symbol: RBMap::find(const K &) const
    pub fn find(&self, key: &K) -> Option<&RBMap_Element<K, V>> {
        if self._data._root.is_null() {
            return None;
        }

        // SAFETY: null or an element of this map, borrowed with it.
        unsafe { self._find(key).as_ref() }
    }

    // @godot-symbol: RBMap::find(const K &)
    pub fn find_mut(&mut self, key: &K) -> Option<&mut RBMap_Element<K, V>> {
        if self._data._root.is_null() {
            return None;
        }

        // SAFETY: null or an element of this map, borrowed (uniquely) with it.
        unsafe { self._find(key).as_mut() }
    }

    // @godot-symbol: RBMap::find_closest(const K &) const
    pub fn find_closest(&self, key: &K) -> Option<&RBMap_Element<K, V>> {
        if self._data._root.is_null() {
            return None;
        }

        // SAFETY: as `find`.
        unsafe { self._find_closest(key).as_ref() }
    }

    // @godot-symbol: RBMap::find_closest(const K &)
    pub fn find_closest_mut(&mut self, key: &K) -> Option<&mut RBMap_Element<K, V>> {
        if self._data._root.is_null() {
            return None;
        }

        // SAFETY: as `find_mut`.
        unsafe { self._find_closest(key).as_mut() }
    }

    // @godot-symbol: RBMap::lower_bound(const K &)
    pub fn lower_bound_mut(&mut self, key: &K) -> Option<&mut RBMap_Element<K, V>> {
        if self._data._root.is_null() {
            return None;
        }
        // SAFETY: as `find_mut`.
        unsafe { self._lower_bound(key).as_mut() }
    }

    // @godot-symbol: RBMap::lower_bound(const K &) const
    pub fn lower_bound(&self, key: &K) -> Option<&RBMap_Element<K, V>> {
        if self._data._root.is_null() {
            return None;
        }
        // SAFETY: as `find`.
        unsafe { self._lower_bound(key).as_ref() }
    }

    // @godot-symbol: RBMap::has(const K &) const
    pub fn has(&self, key: &K) -> bool {
        self.find(key).is_some()
    }

    // @godot-symbol: RBMap::erase(const K &)
    pub fn erase(&mut self, key: &K) -> bool {
        if self._data._root.is_null() {
            return false;
        }

        let e = self._find(key);
        if e.is_null() {
            return false;
        }

        self._erase(e);
        if self._data.size_cache == 0 && !self._data._root.is_null() {
            self._data._free_root();
        }
        true
    }

    /// `const V &operator[](const K &p_key) const`: crashes (`CRASH_COND`) when the map is
    /// empty or has no `key`. The `CRASH_COND`s are written out to name the function
    /// `operator[]`, as the C++ `FUNCTION_STR` does (ADR-0012).
    // @godot-symbol: RBMap::operator[](const K &) const
    #[allow(clippy::should_implement_trait)] // not `Index`: see the module documentation
    pub fn index(&self, key: &K) -> &V {
        if unlikely(self._data._root.is_null()) {
            _err_print_error(
                "operator[]",
                file!(),
                line!() as i32,
                "FATAL: Condition \"!_data._root\" is true.",
                "",
                false,
                ErrorHandlerType::ErrHandlerError,
            );
            _err_flush_stdout();
            GENERATE_TRAP();
        }
        let e = self.find(key);
        match e {
            Some(e) => &e._data.value,
            None => {
                _err_print_error(
                    "operator[]",
                    file!(),
                    line!() as i32,
                    "FATAL: Condition \"!e\" is true.",
                    "",
                    false,
                    ErrorHandlerType::ErrHandlerError,
                );
                _err_flush_stdout();
                GENERATE_TRAP();
            }
        }
    }
}

impl<K: Default + Clone, V: Default + Clone, C: Compare<K> + Default, A: Allocator>
    RBMap<K, V, C, A>
{
    /// Inserts `key` with `value`, or assigns `value` to the existing element of `key`:
    /// returns the element.
    // @godot-symbol: RBMap::_insert(const K &, const V &)
    fn _insert(&mut self, key: &K, value: &V) -> *mut RBMap_Element<K, V> {
        let nil = self._data._nil;
        let less = C::default();
        let mut new_parent = self._data._root;
        // SAFETY: the root, elements of this tree and the sentinel.
        unsafe {
            let mut node = left(self._data._root);

            while node != nil {
                new_parent = node;

                if less.compare(key, (*node)._data.key()) {
                    node = left(node);
                } else if less.compare((*node)._data.key(), key) {
                    node = right(node);
                } else {
                    (*node)._data.value.clone_from(value);
                    return node; // Return existing node with new value
                }
            }
        }

        // `Element(KV(p_key, p_value))`.
        let new_node = memnew_allocator!(
            RBMap_Element::<K, V>::new(KeyValue::new(key.clone(), value.clone())),
            A
        );
        // SAFETY: a new element, its parent (an element or the root), elements of this tree.
        unsafe {
            set_parent(new_node, new_parent);
            set_right(new_node, nil);
            set_left(new_node, nil);

            if new_parent == self._data._root || less.compare(key, (*new_parent)._data.key()) {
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

    // @godot-symbol: RBMap::insert(const K &, const V &)
    pub fn insert(&mut self, key: &K, value: &V) -> &mut RBMap_Element<K, V> {
        if self._data._root.is_null() {
            self._data._create_root();
        }
        // SAFETY: an element of this map, borrowed (uniquely) with it.
        unsafe { &mut *self._insert(key, value) }
    }

    /// `V &operator[](const K &p_key)`: the value of `key`, inserted with a default value
    /// when missing.
    // @godot-symbol: RBMap::operator[](const K &)
    #[allow(clippy::should_implement_trait)] // not `IndexMut`: see the module documentation
    pub fn index_mut(&mut self, key: &K) -> &mut V {
        if self._data._root.is_null() {
            self._data._create_root();
        }

        let mut e = self._find(key);
        if e.is_null() {
            e = self.insert(key, &V::default());
        }

        // SAFETY: an element of this map, borrowed (uniquely) with it.
        unsafe { &mut (*e)._data.value }
    }

    /// Clears, then inserts the key-values of `map` in order.
    // @godot-symbol: RBMap::_copy_from(const RBMap<K, V, C, A> &)
    fn _copy_from(&mut self, map: &Self) {
        self.clear();
        // not the fastest way, but safeset to write.
        for kv in map.iter() {
            self.insert(kv.key(), &kv.value);
        }
    }

    /// `void operator=(const RBMap &p_map)`.
    // @godot-symbol: RBMap::operator=(const RBMap<K, V, C, A> &)
    pub fn assign(&mut self, map: &Self) {
        if core::ptr::eq(self, map) {
            return;
        }

        self._copy_from(map);
    }

    /// `RBMap(std::initializer_list<KeyValue<K, V>> p_init)`.
    // @godot-symbol: RBMap::RBMap<K, V, C, A>(std::initializer_list<KeyValue<K, V>>)
    pub fn from_slice(init: &[KeyValue<K, V>]) -> Self {
        let mut s = Self::new();
        for e in init {
            s.insert(e.key(), &e.value);
        }
        s
    }
}

impl<K: Default + Clone, V: Default + Clone, C: Compare<K> + Default, A: Allocator> Clone
    for RBMap<K, V, C, A>
{
    /// `explicit RBMap(const RBMap &p_map)`.
    // @godot-symbol: RBMap::RBMap<K, V, C, A>(const RBMap<K, V, C, A> &)
    fn clone(&self) -> Self {
        let mut s = Self::new();
        s._copy_from(self);
        s
    }

    fn clone_from(&mut self, source: &Self) {
        self.assign(source);
    }
}

impl<K, V, C, A: Allocator> Drop for RBMap<K, V, C, A> {
    // @godot-symbol: RBMap::~RBMap<K, V, C, A>()
    fn drop(&mut self) {
        self.clear();
    }
}

/// The key-values of an [`RBMap`] in key order (C++ range-for).
pub struct RBMap_Iter<'a, K, V> {
    e: *mut RBMap_Element<K, V>,
    _map: PhantomData<&'a RBMap_Element<K, V>>,
}

impl<'a, K, V> Iterator for RBMap_Iter<'a, K, V> {
    type Item = &'a KeyValue<K, V>;

    #[inline]
    fn next(&mut self) -> Option<&'a KeyValue<K, V>> {
        if self.e.is_null() {
            return None;
        }
        // SAFETY: an element of the borrowed map.
        unsafe {
            let kv = &(*self.e)._data;
            self.e = (*self.e)._next;
            Some(kv)
        }
    }
}

impl<'a, K, V, C, A: Allocator> IntoIterator for &'a RBMap<K, V, C, A> {
    type Item = &'a KeyValue<K, V>;
    type IntoIter = RBMap_Iter<'a, K, V>;

    fn into_iter(self) -> RBMap_Iter<'a, K, V> {
        self.iter()
    }
}
