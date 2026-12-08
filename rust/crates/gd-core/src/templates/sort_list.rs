//! Port of `core/templates/sort_list.h` — stable merge sort of an intrusive
//! doubly-linked list (used by `List`, `HashMap`, `SelfList`).
//!
//! The C++ template takes the element type and three *member pointers* (`value`,
//! `prev`, `next`); in Rust they are bundled in a [`SortListAccess`] type, so one
//! element type can still be sorted through different links or keys.
//! Lists are raw pointers, exactly as in the C++ containers: sorting is `unsafe`.
// @godot-unit: core/templates/sort_list

use crate::typedefs::{Comparator, Compare};
use core::marker::PhantomData;
use core::ptr;

/// The member pointers `T Element::*value, Element *Element::*prev, Element *Element::*next`.
///
/// # Safety
/// The accessors are called on non-null pointers to live elements of the list being
/// sorted; implementations must only read/write the designated fields.
pub unsafe trait SortListAccess {
    type Element;
    type Value: ?Sized;
    /// `p_element->*value`.
    ///
    /// # Safety
    /// `element` is non-null and valid for the returned lifetime.
    unsafe fn value<'a>(element: *mut Self::Element) -> &'a Self::Value;
    /// `p_element->*prev`.
    ///
    /// # Safety
    /// `element` is non-null and valid.
    unsafe fn prev(element: *mut Self::Element) -> *mut Self::Element;
    /// `p_element->*prev = p`.
    ///
    /// # Safety
    /// `element` is non-null and valid.
    unsafe fn set_prev(element: *mut Self::Element, p: *mut Self::Element);
    /// `p_element->*next`.
    ///
    /// # Safety
    /// `element` is non-null and valid.
    unsafe fn next(element: *mut Self::Element) -> *mut Self::Element;
    /// `p_element->*next = p`.
    ///
    /// # Safety
    /// `element` is non-null and valid.
    unsafe fn set_next(element: *mut Self::Element, p: *mut Self::Element);
}

/// `template <typename Element, typename T, T Element::*value, Element *Element::*prev,
/// Element *Element::*next, typename Comparator = Comparator<T>> class SortList`.
// @godot-symbol: SortList
pub struct SortList<A: SortListAccess, C = Comparator<<A as SortListAccess>::Value>> {
    // @godot-symbol: SortList::compare
    pub compare: C,
    _access: PhantomData<A>,
}

impl<A: SortListAccess, C: Default> Default for SortList<A, C> {
    fn default() -> Self {
        SortList {
            compare: C::default(),
            _access: PhantomData,
        }
    }
}

type E<A> = *mut <A as SortListAccess>::Element;

impl<A: SortListAccess, C: Compare<A::Value>> SortList<A, C> {
    pub const fn new(compare: C) -> Self {
        SortList {
            compare,
            _access: PhantomData,
        }
    }

    #[inline(always)]
    unsafe fn less(&self, a: E<A>, b: E<A>) -> bool {
        // SAFETY: callers pass valid, non-null elements.
        unsafe { self.compare.compare(A::value(a), A::value(b)) }
    }

    /// Sorts the sub-list `head..=tail` (stable), reconnecting it to the elements
    /// before `head` / after `tail` if any, and updates `head`/`tail`.
    ///
    /// # Safety
    /// `head` and `tail` are both null, or `tail` is reachable from `head` through
    /// `next` links of valid elements whose `prev`/`next` links are consistent.
    // @godot-symbol: SortList::sort(Element *&, Element *&)
    pub unsafe fn sort(&mut self, head: &mut E<A>, tail: &mut E<A>) {
        unsafe {
            let mut sorted_until = ptr::null_mut();
            if self._is_sorted(*head, *tail, &mut sorted_until) {
                return;
            }

            // In case we're sorting only part of a larger list.
            let head_prev = A::prev(*head);
            A::set_prev(*head, ptr::null_mut());
            let tail_next = A::next(*tail);
            A::set_next(*tail, ptr::null_mut());

            // Sort unsorted section and merge.
            let mut head2 = A::next(sorted_until);
            Self::_split(sorted_until, head2);
            self._merge_sort(&mut head2, tail);
            let (h, t) = (*head, *tail);
            self._merge(h, sorted_until, head2, t, head, tail);

            // Reconnect to larger list if needed.
            if !head_prev.is_null() {
                Self::_connect(head_prev, *head);
            }
            if !tail_next.is_null() {
                Self::_connect(*tail, tail_next);
            }
        }
    }

    // @godot-symbol: SortList::_is_sorted(Element *, Element *, Element *&)
    unsafe fn _is_sorted(&self, head: E<A>, tail: E<A>, sorted_until: &mut E<A>) -> bool {
        unsafe {
            *sorted_until = head;
            while *sorted_until != tail {
                if self.less(A::next(*sorted_until), *sorted_until) {
                    return false;
                }

                *sorted_until = A::next(*sorted_until);
            }

            true
        }
    }

    // @godot-symbol: SortList::_merge_sort(Element *&, Element *&)
    unsafe fn _merge_sort(&self, head: &mut E<A>, tail: &mut E<A>) {
        unsafe {
            if *head == *tail {
                return;
            }

            let mut tail1 = Self::_get_mid(*head);
            let mut head2 = A::next(tail1);
            Self::_split(tail1, head2);

            self._merge_sort(head, &mut tail1);
            self._merge_sort(&mut head2, tail);
            let (h, t) = (*head, *tail);
            self._merge(h, tail1, head2, t, head, tail);
        }
    }

    // @godot-symbol: SortList::_merge(Element *, Element *, Element *, Element *, Element *&, Element *&)
    #[allow(clippy::too_many_arguments)]
    unsafe fn _merge(
        &self,
        mut head1: E<A>,
        tail1: E<A>,
        mut head2: E<A>,
        tail2: E<A>,
        r_head: &mut E<A>,
        r_tail: &mut E<A>,
    ) {
        unsafe {
            if self.less(head2, head1) {
                *r_head = head2;
                head2 = A::next(head2);
            } else {
                *r_head = head1;
                head1 = A::next(head1);
            }

            let mut curr = *r_head;
            while !head1.is_null() && !head2.is_null() {
                if self.less(head2, head1) {
                    Self::_connect(curr, head2);
                    head2 = A::next(head2);
                } else {
                    Self::_connect(curr, head1);
                    head1 = A::next(head1);
                }
                curr = A::next(curr);
            }

            if !head1.is_null() {
                Self::_connect(curr, head1);
                *r_tail = tail1;
            } else {
                Self::_connect(curr, head2);
                *r_tail = tail2;
            }
        }
    }

    // @godot-symbol: SortList::_get_mid(Element *)
    unsafe fn _get_mid(head: E<A>) -> E<A> {
        unsafe {
            let mut end = head;
            let mut mid = head;
            while !A::next(end).is_null() && !A::next(A::next(end)).is_null() {
                end = A::next(A::next(end));
                mid = A::next(mid);
            }

            mid
        }
    }

    // @godot-symbol: SortList::_connect(Element *, Element *)
    #[inline(always)]
    unsafe fn _connect(a: E<A>, b: E<A>) {
        unsafe {
            A::set_next(a, b);
            A::set_prev(b, a);
        }
    }

    // @godot-symbol: SortList::_split(Element *, Element *)
    #[inline(always)]
    unsafe fn _split(a: E<A>, b: E<A>) {
        unsafe {
            A::set_next(a, ptr::null_mut());
            A::set_prev(b, ptr::null_mut());
        }
    }
}
