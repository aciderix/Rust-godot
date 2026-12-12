//! Port of `core/templates/iterable.h`: `Iterable<I>`, a pair of iterators usable as a range.
// @godot-unit: core/templates/iterable

/// `template <typename I> class Iterable`.
// @godot-symbol: Iterable
#[derive(Clone, Debug)]
pub struct Iterable<I> {
    // @godot-symbol: Iterable::_begin
    _begin: I,
    // @godot-symbol: Iterable::_end
    _end: I,
}

impl<I> Iterable<I> {
    /// `Iterable(I &&p_begin, I &&p_end)`: takes the iterators.
    // @godot-symbol: Iterable::Iterable<I>(I &&, I &&)
    #[inline]
    pub fn new(begin: I, end: I) -> Self {
        Iterable {
            _begin: begin,
            _end: end,
        }
    }
}

impl<I: Clone> Iterable<I> {
    /// `Iterable(const I &p_begin, const I &p_end)`: copies the iterators.
    // @godot-symbol: Iterable::Iterable<I>(const I &, const I &)
    #[inline]
    pub fn from_refs(begin: &I, end: &I) -> Self {
        Iterable {
            _begin: begin.clone(),
            _end: end.clone(),
        }
    }

    /// A copy of the first iterator.
    // @godot-symbol: Iterable::begin()
    #[inline]
    pub fn begin(&mut self) -> I {
        self._begin.clone()
    }

    /// A copy of the end iterator.
    // @godot-symbol: Iterable::end()
    #[inline]
    pub fn end(&mut self) -> I {
        self._end.clone()
    }
}
