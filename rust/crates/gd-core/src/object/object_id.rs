//! Port of `core/object/object_id.h`: `ObjectID`, the id of an object, stored as a
//! `uint64_t` (compatible with the `int64` of `Variant`), only convertible to 64-bit
//! integers explicitly. The top bit marks reference-counted objects.
//!
//! The overloaded C++ constructors and assignments are `from_u64` / `from_i64` (also
//! `From<u64>` / `From<i64>`) and `assign_u64` / `assign_i64` (ADR-0005); the conversion
//! operators are `From<ObjectID>` for `u64` and `i64`. `ObjectID` hashes with its `hash()`
//! method and compares with `==` in the hash containers, as the C++ specializations select
//! (ADR-0014 §4).
// @godot-unit: core/object/object_id

use crate::templates::hashfuncs::HashMapHasherDefault;
use crate::typedefs::is_zero_constructible;

/// `class ObjectID`.
// @godot-symbol: ObjectID
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ObjectID {
    // @godot-symbol: ObjectID::id
    id: u64,
}

impl ObjectID {
    /// `ObjectID()`: the null id.
    // @godot-symbol: ObjectID::ObjectID()
    #[inline(always)]
    pub const fn new() -> Self {
        ObjectID { id: 0 }
    }

    /// `explicit ObjectID(const uint64_t p_id)`.
    // @godot-symbol: ObjectID::ObjectID(const uint64_t)
    #[inline(always)]
    pub const fn from_u64(id: u64) -> Self {
        ObjectID { id }
    }

    /// `explicit ObjectID(const int64_t p_id)`: the two's complement bits.
    // @godot-symbol: ObjectID::ObjectID(const int64_t)
    #[inline(always)]
    pub const fn from_i64(id: i64) -> Self {
        ObjectID { id: id as u64 }
    }

    // @godot-symbol: ObjectID::is_ref_counted() const
    #[inline(always)]
    pub const fn is_ref_counted(&self) -> bool {
        (self.id & (1u64 << 63)) != 0
    }

    // @godot-symbol: ObjectID::is_valid() const
    #[inline(always)]
    pub const fn is_valid(&self) -> bool {
        self.id != 0
    }

    // @godot-symbol: ObjectID::is_null() const
    #[inline(always)]
    pub const fn is_null(&self) -> bool {
        self.id == 0
    }

    /// `void operator=(int64_t p_int64)`.
    // @godot-symbol: ObjectID::operator=(int64_t)
    #[inline(always)]
    pub fn assign_i64(&mut self, int64: i64) {
        self.id = int64 as u64;
    }

    /// `void operator=(uint64_t p_uint64)`.
    // @godot-symbol: ObjectID::operator=(uint64_t)
    #[inline(always)]
    pub fn assign_u64(&mut self, uint64: u64) {
        self.id = uint64;
    }

    /// `HashMapHasherDefault::hash(id)`.
    // @godot-symbol: ObjectID::hash() const
    #[inline]
    pub fn hash(&self) -> u32 {
        HashMapHasherDefault::hash(&self.id)
    }
}

// `operator==` / `operator!=` are the derived `PartialEq` (`id == p_id.id`).
// @godot-symbol: ObjectID::operator==(const ObjectID &) const
// @godot-symbol: ObjectID::operator!=(const ObjectID &) const
impl PartialOrd for ObjectID {
    /// `operator<`: `id < p_id.id` (the other comparisons follow from the order of `id`).
    // @godot-symbol: ObjectID::operator<(const ObjectID &) const
    #[inline(always)]
    fn partial_cmp(&self, other: &Self) -> Option<core::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

/// The order of the 64-bit id is total.
impl Ord for ObjectID {
    #[inline(always)]
    fn cmp(&self, other: &Self) -> core::cmp::Ordering {
        self.id.cmp(&other.id)
    }
}

impl From<u64> for ObjectID {
    #[inline(always)]
    fn from(id: u64) -> Self {
        Self::from_u64(id)
    }
}

impl From<i64> for ObjectID {
    #[inline(always)]
    fn from(id: i64) -> Self {
        Self::from_i64(id)
    }
}

impl From<ObjectID> for u64 {
    /// `operator uint64_t() const`.
    // @godot-symbol: ObjectID::operator unsigned long() const
    #[inline(always)]
    fn from(id: ObjectID) -> u64 {
        id.id
    }
}

impl From<ObjectID> for i64 {
    /// `operator int64_t() const`: `(int64_t)id`.
    // @godot-symbol: ObjectID::operator long() const
    #[inline(always)]
    fn from(id: ObjectID) -> i64 {
        id.id as i64
    }
}

// SAFETY: the zero id is the default value.
// @godot-symbol: is_zero_constructible<ObjectID>
unsafe impl is_zero_constructible for ObjectID {
    const VALUE: bool = true;
}

crate::hash_map_hasher_default_self!(ObjectID);
crate::hash_map_comparator_default_eq!(ObjectID);
