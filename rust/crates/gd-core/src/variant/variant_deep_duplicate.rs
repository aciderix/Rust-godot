//! Port of `core/variant/variant_deep_duplicate.h`: `ResourceDeepDuplicateMode` (declared
//! outside `Variant` to avoid circular includes; exposed through `Resource`).
//!
//! A C++ unscoped enum may hold values outside its enumerators: a `#[repr(transparent)]`
//! newtype over its underlying type, measured by the oracle (`unsigned int`), with the
//! enumerators as constants (names: ADR-0005). It hashes as its underlying integer in the
//! hash containers (ADR-0014 §4).
// @godot-unit: core/variant/variant_deep_duplicate

/// `enum ResourceDeepDuplicateMode`.
// @godot-symbol: ResourceDeepDuplicateMode
#[repr(transparent)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct ResourceDeepDuplicateMode(pub u32);

impl ResourceDeepDuplicateMode {
    // @godot-symbol: ResourceDeepDuplicateMode::RESOURCE_DEEP_DUPLICATE_NONE
    pub const ResourceDeepDuplicateNone: ResourceDeepDuplicateMode = ResourceDeepDuplicateMode(0);
    // @godot-symbol: ResourceDeepDuplicateMode::RESOURCE_DEEP_DUPLICATE_INTERNAL
    pub const ResourceDeepDuplicateInternal: ResourceDeepDuplicateMode =
        ResourceDeepDuplicateMode(1);
    // @godot-symbol: ResourceDeepDuplicateMode::RESOURCE_DEEP_DUPLICATE_ALL
    pub const ResourceDeepDuplicateAll: ResourceDeepDuplicateMode = ResourceDeepDuplicateMode(2);
    // @godot-symbol: ResourceDeepDuplicateMode::RESOURCE_DEEP_DUPLICATE_MAX
    pub const ResourceDeepDuplicateMax: ResourceDeepDuplicateMode = ResourceDeepDuplicateMode(3);
}

crate::hash_map_hasher_default_enum!(ResourceDeepDuplicateMode => u32, |value| value.0);
crate::hash_map_comparator_default_eq!(ResourceDeepDuplicateMode);
