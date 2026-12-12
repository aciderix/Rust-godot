//! Port of `core/templates/rid.h`: `RID`, a resource id (`uint64_t`; its low 32 bits are the
//! local index in its owner). `RID_AllocBase` (core/templates/rid_owner), a C++ friend, sets
//! the id directly: the field is visible to the crate. `RID` hashes with its `hash()` method
//! and compares with `==` in the hash containers, as the C++ specializations select
//! (ADR-0014 §4).
// @godot-unit: core/templates/rid

use crate::templates::hashfuncs::HashMapHasherDefault;
use crate::typedefs::is_zero_constructible;

/// `class RID`.
// @godot-symbol: RID
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RID {
    // @godot-symbol: RID::_id
    pub(crate) _id: u64,
}

// `operator==` / `operator!=` are the derived `PartialEq` (`_id == p_rid._id`).
// @godot-symbol: RID::operator==(const RID &) const
// @godot-symbol: RID::operator!=(const RID &) const
impl PartialOrd for RID {
    /// `<`, `<=`, `>`, `>=` on `_id`.
    // @godot-symbol: RID::operator<(const RID &) const
    // @godot-symbol: RID::operator<=(const RID &) const
    // @godot-symbol: RID::operator>(const RID &) const
    // @godot-symbol: RID::operator>=(const RID &) const
    #[inline(always)]
    fn partial_cmp(&self, other: &Self) -> Option<core::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

/// The order of the 64-bit id is total.
impl Ord for RID {
    #[inline(always)]
    fn cmp(&self, other: &Self) -> core::cmp::Ordering {
        self._id.cmp(&other._id)
    }
}

impl RID {
    /// The null RID (C++ default construction).
    #[inline(always)]
    pub const fn new() -> Self {
        RID { _id: 0 }
    }

    // @godot-symbol: RID::is_valid() const
    #[inline(always)]
    pub const fn is_valid(&self) -> bool {
        self._id != 0
    }

    // @godot-symbol: RID::is_null() const
    #[inline(always)]
    pub const fn is_null(&self) -> bool {
        self._id == 0
    }

    /// `_id & 0xFFFFFFFF`.
    // @godot-symbol: RID::get_local_index() const
    #[inline(always)]
    pub const fn get_local_index(&self) -> u32 {
        (self._id & 0xFFFFFFFF) as u32
    }

    // @godot-symbol: RID::from_uint64(uint64_t)
    #[inline(always)]
    pub const fn from_uint64(id: u64) -> RID {
        RID { _id: id }
    }

    // @godot-symbol: RID::get_id() const
    #[inline(always)]
    pub const fn get_id(&self) -> u64 {
        self._id
    }

    /// `HashMapHasherDefault::hash(_id)`.
    // @godot-symbol: RID::hash() const
    #[inline]
    pub fn hash(&self) -> u32 {
        HashMapHasherDefault::hash(&self._id)
    }
}

// SAFETY: the zero id is the default value.
// @godot-symbol: is_zero_constructible<RID>
unsafe impl is_zero_constructible for RID {
    const VALUE: bool = true;
}

crate::hash_map_hasher_default_self!(RID);
crate::hash_map_comparator_default_eq!(RID);
