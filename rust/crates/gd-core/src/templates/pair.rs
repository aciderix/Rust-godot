//! Port of `core/templates/pair.h` — `Pair<F, S>` and `KeyValue<K, V>`.
//!
//! The comparison operators are the exact C++ expressions
//! (`first == other.first ? second < other.second : first < other.first`), which
//! differ from a lexicographic `partial_cmp` when values are unordered (NaN):
//! `lt`/`le`/`gt`/`ge` are overridden one by one to keep them.
// @godot-unit: core/templates/pair

use crate::typedefs::{Compare, is_zero_constructible};

/// `template <typename F, typename S> struct Pair`.
// @godot-symbol: Pair
#[derive(Clone, Copy, Debug, Default)]
pub struct Pair<F, S> {
    // @godot-symbol: Pair::first
    pub first: F,
    // @godot-symbol: Pair::second
    pub second: S,
}

// `constexpr Pair() = default;` with `F first{}; S second{};` → `Default`.
// @godot-symbol: Pair::Pair<F, S>()

impl<F, S> Pair<F, S> {
    // @godot-symbol: Pair::Pair<F, S>(const F &, const S &)
    #[inline]
    pub const fn new(first: F, second: S) -> Self {
        Pair { first, second }
    }
}

impl<F: PartialEq, S: PartialEq> PartialEq for Pair<F, S> {
    // @godot-symbol: Pair::operator==(const Pair<F, S> &) const
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        self.first == other.first && self.second == other.second
    }
    // @godot-symbol: Pair::operator!=(const Pair<F, S> &) const
    #[allow(clippy::partialeq_ne_impl)]
    #[inline]
    fn ne(&self, other: &Self) -> bool {
        self.first != other.first || self.second != other.second
    }
}

impl<F: Eq, S: Eq> Eq for Pair<F, S> {}

impl<F: PartialOrd, S: PartialOrd> PartialOrd for Pair<F, S> {
    fn partial_cmp(&self, other: &Self) -> Option<core::cmp::Ordering> {
        use core::cmp::Ordering::*;
        if self == other {
            Some(Equal)
        } else if self < other {
            Some(Less)
        } else if self > other {
            Some(Greater)
        } else {
            None
        }
    }
    // @godot-symbol: Pair::operator<(const Pair<F, S> &) const
    #[inline]
    fn lt(&self, other: &Self) -> bool {
        if self.first == other.first {
            self.second < other.second
        } else {
            self.first < other.first
        }
    }
    // @godot-symbol: Pair::operator<=(const Pair<F, S> &) const
    #[inline]
    fn le(&self, other: &Self) -> bool {
        if self.first == other.first {
            self.second <= other.second
        } else {
            self.first < other.first
        }
    }
    // @godot-symbol: Pair::operator>(const Pair<F, S> &) const
    #[inline]
    fn gt(&self, other: &Self) -> bool {
        if self.first == other.first {
            self.second > other.second
        } else {
            self.first > other.first
        }
    }
    // @godot-symbol: Pair::operator>=(const Pair<F, S> &) const
    #[inline]
    fn ge(&self, other: &Self) -> bool {
        if self.first == other.first {
            self.second >= other.second
        } else {
            self.first > other.first
        }
    }
}

/// For totally ordered members the C++ operators are exactly the lexicographic order.
impl<F: Ord, S: Ord> Ord for Pair<F, S> {
    fn cmp(&self, other: &Self) -> core::cmp::Ordering {
        self.first
            .cmp(&other.first)
            .then_with(|| self.second.cmp(&other.second))
    }
}

/// `template <typename F, typename S> struct PairSort` — `p_lhs < p_rhs`.
// @godot-symbol: PairSort
#[derive(Clone, Copy, Debug, Default)]
pub struct PairSort;

impl<F: PartialOrd, S: PartialOrd> Compare<Pair<F, S>> for PairSort {
    // @godot-symbol: PairSort::operator()(const Pair<F, S> &, const Pair<F, S> &) const
    #[inline]
    fn compare(&self, lhs: &Pair<F, S>, rhs: &Pair<F, S>) -> bool {
        lhs < rhs
    }
}

/// "Pair is zero-constructible if and only if both constrained types are zero-constructible."
// @godot-symbol: is_zero_constructible<Pair<F, S>>
// SAFETY: both members are zero-constructible exactly when VALUE is true.
unsafe impl<F: is_zero_constructible, S: is_zero_constructible> is_zero_constructible
    for Pair<F, S>
{
    const VALUE: bool = F::VALUE && S::VALUE;
}

/// `template <typename K, typename V> struct KeyValue` — `const K key`: the key is
/// private and read through [`KeyValue::key`], so it can never be changed in place.
// @godot-symbol: KeyValue
#[derive(Clone, Debug)]
pub struct KeyValue<K, V> {
    // @godot-symbol: KeyValue::key
    key: K,
    // @godot-symbol: KeyValue::value
    pub value: V,
}

// @godot-na: KeyValue::KeyValue<K, V>(const KeyValue<K, V> &) -- `= default` copy constructor, Rust Clone (ADR-0013)
// @godot-na: KeyValue::KeyValue<K, V>(KeyValue<K, V> &&) -- `= default` move constructor, Rust move (ADR-0013)
// @godot-na: KeyValue::operator=(const KeyValue<K, V> &) -- `= delete`d (no behaviour); the key stays immutable because the field is private (ADR-0013 cat. 2)
// @godot-na: KeyValue::operator=(KeyValue<K, V> &&) -- `= delete`d (no behaviour); the key stays immutable because the field is private (ADR-0013 cat. 2)

impl<K, V> KeyValue<K, V> {
    // @godot-symbol: KeyValue::KeyValue<K, V>(const K &, const V &)
    #[inline]
    pub const fn new(key: K, value: V) -> Self {
        KeyValue { key, value }
    }

    /// `const K key` (read-only).
    #[inline]
    pub const fn key(&self) -> &K {
        &self.key
    }

    /// Splits into `(key, value)` (consumes the element, the key is not modified).
    #[inline]
    pub fn into_parts(self) -> (K, V) {
        (self.key, self.value)
    }
}

impl<K, V> From<Pair<K, V>> for KeyValue<K, V> {
    // @godot-symbol: KeyValue::KeyValue<K, V>(const Pair<K, V> &)
    #[inline]
    fn from(pair: Pair<K, V>) -> Self {
        KeyValue {
            key: pair.first,
            value: pair.second,
        }
    }
}

impl<K: PartialEq, V: PartialEq> PartialEq for KeyValue<K, V> {
    // @godot-symbol: KeyValue::operator==(const KeyValue<K, V> &) const
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        self.key == other.key && self.value == other.value
    }
    // @godot-symbol: KeyValue::operator!=(const KeyValue<K, V> &) const
    #[allow(clippy::partialeq_ne_impl)]
    #[inline]
    fn ne(&self, other: &Self) -> bool {
        self.key != other.key || self.value != other.value
    }
}

impl<K: Eq, V: Eq> Eq for KeyValue<K, V> {}

impl<K: PartialOrd, V: PartialOrd> PartialOrd for KeyValue<K, V> {
    fn partial_cmp(&self, other: &Self) -> Option<core::cmp::Ordering> {
        use core::cmp::Ordering::*;
        if self == other {
            Some(Equal)
        } else if self < other {
            Some(Less)
        } else if self > other {
            Some(Greater)
        } else {
            None
        }
    }
    // @godot-symbol: KeyValue::operator<(const KeyValue<K, V> &) const
    #[inline]
    fn lt(&self, other: &Self) -> bool {
        if self.key == other.key {
            self.value < other.value
        } else {
            self.key < other.key
        }
    }
    // @godot-symbol: KeyValue::operator<=(const KeyValue<K, V> &) const
    #[inline]
    fn le(&self, other: &Self) -> bool {
        if self.key == other.key {
            self.value <= other.value
        } else {
            self.key < other.key
        }
    }
    // @godot-symbol: KeyValue::operator>(const KeyValue<K, V> &) const
    #[inline]
    fn gt(&self, other: &Self) -> bool {
        if self.key == other.key {
            self.value > other.value
        } else {
            self.key > other.key
        }
    }
    // @godot-symbol: KeyValue::operator>=(const KeyValue<K, V> &) const
    #[inline]
    fn ge(&self, other: &Self) -> bool {
        if self.key == other.key {
            self.value >= other.value
        } else {
            self.key > other.key
        }
    }
}

impl<K: Ord, V: Ord> Ord for KeyValue<K, V> {
    fn cmp(&self, other: &Self) -> core::cmp::Ordering {
        self.key
            .cmp(&other.key)
            .then_with(|| self.value.cmp(&other.value))
    }
}

/// `template <typename K, typename V> struct KeyValueSort` — compares keys only.
// @godot-symbol: KeyValueSort
#[derive(Clone, Copy, Debug, Default)]
pub struct KeyValueSort;

impl<K: PartialOrd, V> Compare<KeyValue<K, V>> for KeyValueSort {
    // @godot-symbol: KeyValueSort::operator()(const KeyValue<K, V> &, const KeyValue<K, V> &) const
    #[inline]
    fn compare(&self, lhs: &KeyValue<K, V>, rhs: &KeyValue<K, V>) -> bool {
        lhs.key < rhs.key
    }
}

/// "KeyValue is zero-constructible if and only if both constrained types are zero-constructible."
// @godot-symbol: is_zero_constructible<KeyValue<K, V>>
// SAFETY: both members are zero-constructible exactly when VALUE is true.
unsafe impl<K: is_zero_constructible, V: is_zero_constructible> is_zero_constructible
    for KeyValue<K, V>
{
    const VALUE: bool = K::VALUE && V::VALUE;
}
