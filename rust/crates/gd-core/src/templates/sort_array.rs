//! Port of `core/templates/sort_array.h`: `SortArray`, the engine's introsort (unstable:
//! the final order of equivalent elements is the one this exact algorithm produces, which
//! scripts observe through `Array.sort_custom`).
//!
//! The C++ methods take `T *p_array` and `int64_t` indices; here `array: &mut [T]` with
//! the same indices. With `Validate` (`DEBUG_ENABLED`), `ERR_BAD_COMPARE` stops the
//! scans at the array bounds when the comparator is not a strict weak ordering; without
//! it the C++ reads out of the array (undefined behavior: `unguarded_linear_insert` walks
//! down to `p_array[-1]` and below), and the slice indexing panics here instead (ADR-0024).
//! Element lifecycle as in C++, measured with the oracle (`lifecycle`): an element passed by
//! value (`T p_value`, from an element or from a by-value parameter) is a copy, `Clone::clone`,
//! destroyed when the callee returns; an assignment (`p_array[i] = p_array[j]`,
//! `p_array[i] = p_value`) is a copy assignment, `Clone::clone_from`; `SWAP` moves
//! (`<[T]>::swap`).
// @godot-unit: core/templates/sort_array

use crate::typedefs::{Comparator, Compare};
use core::marker::PhantomData;

/// `#define ERR_BAD_COMPARE(cond)`: prints "bad comparison function; sorting will be
/// broken" and leaves the enclosing loop (`break`) when `cond` holds.
// @godot-symbol: #define ERR_BAD_COMPARE
#[macro_export]
macro_rules! err_bad_compare {
    ($cond:expr $(,)?) => {
        if $crate::typedefs::unlikely($cond) {
            $crate::err_print!("bad comparison function; sorting will be broken");
            break;
        }
    };
}

/// `true` with `DEBUG_ENABLED` (feature `debug-features`): the default `Validate`.
// @godot-symbol: #define SORT_ARRAY_VALIDATE_ENABLED
pub const SORT_ARRAY_VALIDATE_ENABLED: bool = cfg!(feature = "debug-features");

/// `template <typename T, typename Comparator = Comparator<T>, bool Validate =
/// SORT_ARRAY_VALIDATE_ENABLED> class SortArray`.
// @godot-symbol: SortArray
pub struct SortArray<T, C = Comparator<T>, const Validate: bool = { SORT_ARRAY_VALIDATE_ENABLED }> {
    // @godot-symbol: SortArray::compare
    pub compare: C,
    _t: PhantomData<fn(&T)>,
}

impl<T, C, const Validate: bool> SortArray<T, C, Validate> {
    /// A sorter with the comparator `compare`.
    pub const fn new(compare: C) -> Self {
        SortArray {
            compare,
            _t: PhantomData,
        }
    }
}

impl<T, C: Default, const Validate: bool> Default for SortArray<T, C, Validate> {
    fn default() -> Self {
        Self::new(C::default())
    }
}

impl<T: Clone, C: Compare<T>, const Validate: bool> SortArray<T, C, Validate> {
    // @godot-symbol: SortArray::INTROSORT_THRESHOLD
    const INTROSORT_THRESHOLD: i64 = 16;

    #[inline(always)]
    fn cmp(&self, a: &T, b: &T) -> bool {
        self.compare.compare(a, b)
    }

    // @godot-symbol: SortArray::median_of_3_index(const T *, int64_t, int64_t, int64_t) const
    #[inline]
    pub fn median_of_3_index(&self, ptr: &[T], a_index: i64, b_index: i64, c_index: i64) -> i64 {
        let a = &ptr[a_index as usize];
        let b = &ptr[b_index as usize];
        let c = &ptr[c_index as usize];
        if self.cmp(a, b) {
            if self.cmp(b, c) {
                b_index
            } else if self.cmp(a, c) {
                c_index
            } else {
                a_index
            }
        } else if self.cmp(a, c) {
            a_index
        } else if self.cmp(b, c) {
            c_index
        } else {
            b_index
        }
    }

    /// `floor(log2(n))` for `n >= 1` (loops forever otherwise, as in C++).
    // @godot-symbol: SortArray::bitlog(int64_t) const
    #[inline]
    pub fn bitlog(&self, mut n: i64) -> i64 {
        let mut k = 0;
        while n != 1 {
            k += 1;
            n >>= 1;
        }
        k
    }

    /* Heap / Heapsort functions */

    /// `p_array[dst] = p_array[src]`: a copy assignment, `Clone::clone_from`. The algorithm
    /// never assigns an element to itself; if it did, the source would be copied first.
    #[inline(always)]
    fn assign(array: &mut [T], dst: usize, src: usize) {
        if dst < src {
            let (l, r) = array.split_at_mut(src);
            l[dst].clone_from(&r[0]);
        } else if dst > src {
            let (l, r) = array.split_at_mut(dst);
            r[0].clone_from(&l[src]);
        } else {
            let copy = array[src].clone();
            array[dst].clone_from(&copy);
        }
    }

    // @godot-symbol: SortArray::push_heap(int64_t, int64_t, int64_t, T, T *) const
    #[inline]
    pub fn push_heap(
        &self,
        first: i64,
        mut hole_idx: i64,
        top_index: i64,
        value: T,
        array: &mut [T],
    ) {
        let mut parent = (hole_idx - 1) / 2;
        while hole_idx > top_index && self.cmp(&array[(first + parent) as usize], &value) {
            Self::assign(
                array,
                (first + hole_idx) as usize,
                (first + parent) as usize,
            );
            hole_idx = parent;
            parent = (hole_idx - 1) / 2;
        }
        array[(first + hole_idx) as usize].clone_from(&value);
    }

    /// `pop_heap(int64_t p_first, int64_t p_last, int64_t p_result, T p_value, T *p_array)`.
    // @godot-symbol: SortArray::pop_heap(int64_t, int64_t, int64_t, T, T *) const
    #[inline]
    pub fn pop_heap_to(&self, first: i64, last: i64, result: i64, value: T, array: &mut [T]) {
        Self::assign(array, result as usize, first as usize);
        // `p_value` (an lvalue) is passed by value: a copy.
        self.adjust_heap(first, 0, last - first, value.clone(), array);
    }

    /// `pop_heap(int64_t p_first, int64_t p_last, T *p_array)`.
    // @godot-symbol: SortArray::pop_heap(int64_t, int64_t, T *) const
    #[inline]
    pub fn pop_heap(&self, first: i64, last: i64, array: &mut [T]) {
        let value = array[(last - 1) as usize].clone();
        self.pop_heap_to(first, last - 1, last - 1, value, array);
    }

    // @godot-symbol: SortArray::adjust_heap(int64_t, int64_t, int64_t, T, T *) const
    #[inline]
    pub fn adjust_heap(&self, first: i64, mut hole_idx: i64, len: i64, value: T, array: &mut [T]) {
        let top_index = hole_idx;
        let mut second_child = 2 * hole_idx + 2;

        while second_child < len {
            if self.cmp(
                &array[(first + second_child) as usize],
                &array[(first + (second_child - 1)) as usize],
            ) {
                second_child -= 1;
            }

            Self::assign(
                array,
                (first + hole_idx) as usize,
                (first + second_child) as usize,
            );
            hole_idx = second_child;
            second_child = 2 * (second_child + 1);
        }

        if second_child == len {
            Self::assign(
                array,
                (first + hole_idx) as usize,
                (first + (second_child - 1)) as usize,
            );
            hole_idx = second_child - 1;
        }
        // `p_value` (an lvalue) is passed by value: a copy.
        self.push_heap(first, hole_idx, top_index, value.clone(), array);
    }

    // @godot-symbol: SortArray::sort_heap(int64_t, int64_t, T *) const
    #[inline]
    pub fn sort_heap(&self, first: i64, mut last: i64, array: &mut [T]) {
        while last - first > 1 {
            self.pop_heap(first, last, array);
            last -= 1;
        }
    }

    // @godot-symbol: SortArray::make_heap(int64_t, int64_t, T *) const
    #[inline]
    pub fn make_heap(&self, first: i64, last: i64, array: &mut [T]) {
        if last - first < 2 {
            return;
        }
        let len = last - first;
        let mut parent = (len - 2) / 2;

        loop {
            let value = array[(first + parent) as usize].clone();
            self.adjust_heap(first, parent, len, value, array);
            if parent == 0 {
                return;
            }
            parent -= 1;
        }
    }

    // @godot-symbol: SortArray::partial_sort(int64_t, int64_t, int64_t, T *) const
    #[inline]
    pub fn partial_sort(&self, first: i64, last: i64, middle: i64, array: &mut [T]) {
        self.make_heap(first, middle, array);
        for i in middle..last {
            if self.cmp(&array[i as usize], &array[first as usize]) {
                let value = array[i as usize].clone();
                self.pop_heap_to(first, middle, i, value, array);
            }
        }
        self.sort_heap(first, middle, array);
    }

    // @godot-symbol: SortArray::partial_select(int64_t, int64_t, int64_t, T *) const
    #[inline]
    pub fn partial_select(&self, first: i64, last: i64, middle: i64, array: &mut [T]) {
        self.make_heap(first, middle, array);
        for i in middle..last {
            if self.cmp(&array[i as usize], &array[first as usize]) {
                let value = array[i as usize].clone();
                self.pop_heap_to(first, middle, i, value, array);
            }
        }
    }

    /// The C++ tracks the pivot by address (`pivot_element_location`), moved along with
    /// the swaps; here by index.
    // @godot-symbol: SortArray::partitioner(int64_t, int64_t, int64_t, T *) const
    #[inline]
    pub fn partitioner(&self, mut first: i64, mut last: i64, pivot: i64, array: &mut [T]) -> i64 {
        let unmodified_first = first;
        let unmodified_last = last;
        let mut pivot_element_location = pivot;

        loop {
            while first != pivot
                && self.cmp(
                    &array[first as usize],
                    &array[pivot_element_location as usize],
                )
            {
                if Validate {
                    crate::err_bad_compare!(first == unmodified_last - 1);
                }
                first += 1;
            }
            last -= 1;
            while last != pivot
                && self.cmp(
                    &array[pivot_element_location as usize],
                    &array[last as usize],
                )
            {
                if Validate {
                    crate::err_bad_compare!(last == unmodified_first);
                }
                last -= 1;
            }

            if first >= last {
                return first;
            }

            if pivot_element_location == first {
                pivot_element_location = last;
            } else if pivot_element_location == last {
                pivot_element_location = first;
            }
            array.swap(first as usize, last as usize);
            first += 1;
        }
    }

    // @godot-symbol: SortArray::introsort(int64_t, int64_t, T *, int64_t) const
    #[inline]
    pub fn introsort(&self, first: i64, mut last: i64, array: &mut [T], mut max_depth: i64) {
        while last - first > Self::INTROSORT_THRESHOLD {
            if max_depth == 0 {
                self.partial_sort(first, last, last, array);
                return;
            }

            max_depth -= 1;

            let median = self.median_of_3_index(array, first, first + (last - first) / 2, last - 1);
            let cut = self.partitioner(first, last, median, array);

            self.introsort(cut, last, array, max_depth);
            last = cut;
        }
    }

    // @godot-symbol: SortArray::introselect(int64_t, int64_t, int64_t, T *, int64_t) const
    #[inline]
    pub fn introselect(
        &self,
        mut first: i64,
        nth: i64,
        mut last: i64,
        array: &mut [T],
        mut max_depth: i64,
    ) {
        while last - first > 3 {
            if max_depth == 0 {
                self.partial_select(first, last, nth + 1, array);
                array.swap(first as usize, nth as usize);
                return;
            }

            max_depth -= 1;

            let median = self.median_of_3_index(array, first, first + (last - first) / 2, last - 1);
            let cut = self.partitioner(first, last, median, array);

            if cut <= nth {
                first = cut;
            } else {
                last = cut;
            }
        }

        self.insertion_sort(first, last, array);
    }

    // @godot-symbol: SortArray::unguarded_linear_insert(int64_t, T, T *) const
    #[inline]
    pub fn unguarded_linear_insert(&self, mut last: i64, value: T, array: &mut [T]) {
        let mut next = last - 1;
        while self.cmp(&value, &array[next as usize]) {
            if Validate {
                crate::err_bad_compare!(next == 0);
            }
            Self::assign(array, last as usize, next as usize);
            last = next;
            next -= 1;
        }
        array[last as usize].clone_from(&value);
    }

    // @godot-symbol: SortArray::linear_insert(int64_t, int64_t, T *) const
    #[inline]
    pub fn linear_insert(&self, first: i64, last: i64, array: &mut [T]) {
        let val = array[last as usize].clone();
        if self.cmp(&val, &array[first as usize]) {
            let mut i = last;
            while i > first {
                Self::assign(array, i as usize, (i - 1) as usize);
                i -= 1;
            }

            array[first as usize].clone_from(&val);
        } else {
            // `val` (an lvalue) is passed by value: a copy.
            self.unguarded_linear_insert(last, val.clone(), array);
        }
    }

    // @godot-symbol: SortArray::insertion_sort(int64_t, int64_t, T *) const
    #[inline]
    pub fn insertion_sort(&self, first: i64, last: i64, array: &mut [T]) {
        if first == last {
            return;
        }
        let mut i = first + 1;
        while i != last {
            self.linear_insert(first, i, array);
            i += 1;
        }
    }

    // @godot-symbol: SortArray::unguarded_insertion_sort(int64_t, int64_t, T *) const
    #[inline]
    pub fn unguarded_insertion_sort(&self, first: i64, last: i64, array: &mut [T]) {
        let mut i = first;
        while i != last {
            let value = array[i as usize].clone();
            self.unguarded_linear_insert(i, value, array);
            i += 1;
        }
    }

    // @godot-symbol: SortArray::final_insertion_sort(int64_t, int64_t, T *) const
    #[inline]
    pub fn final_insertion_sort(&self, first: i64, last: i64, array: &mut [T]) {
        if last - first > Self::INTROSORT_THRESHOLD {
            self.insertion_sort(first, first + Self::INTROSORT_THRESHOLD, array);
            self.unguarded_insertion_sort(first + Self::INTROSORT_THRESHOLD, last, array);
        } else {
            self.insertion_sort(first, last, array);
        }
    }

    // @godot-symbol: SortArray::sort_range(int64_t, int64_t, T *) const
    #[inline]
    pub fn sort_range(&self, first: i64, last: i64, array: &mut [T]) {
        if first != last {
            self.introsort(first, last, array, self.bitlog(last - first) * 2);
            self.final_insertion_sort(first, last, array);
        }
    }

    /// Sorts the first `len` elements of `array`.
    // @godot-symbol: SortArray::sort(T *, int64_t) const
    #[inline]
    pub fn sort(&self, array: &mut [T], len: i64) {
        self.sort_range(0, len, array);
    }

    /// Partially sorts `[first, last)` so that `nth` holds the element a full sort would put
    /// there, with no greater element before it and no smaller one after it.
    // @godot-symbol: SortArray::nth_element(int64_t, int64_t, int64_t, T *) const
    #[inline]
    pub fn nth_element(&self, first: i64, last: i64, nth: i64, array: &mut [T]) {
        if first == last || nth == last {
            return;
        }
        self.introselect(first, nth, last, array, self.bitlog(last - first) * 2);
    }
}
