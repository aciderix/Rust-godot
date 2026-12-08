//! Port of `core/math/math_defs.h` — math constants, epsilons, `real_t` and the
//! small enums shared by the math and GUI code.
// @godot-unit: core/math/math_defs

/// C++ `namespace Math` constants (gathered with the other `Math::` items in
/// [`crate::math::Math`]).
pub mod Math {
    // Literals copied verbatim from the C++ header; rustc and the C++ compiler
    // round them to the same f64 (checked bit for bit against the oracle).
    #[allow(clippy::excessive_precision, clippy::approx_constant)]
    mod lit {
        pub const SQRT2: f64 = 1.4142135623730950488016887242;
        pub const SQRT3: f64 = 1.7320508075688772935274463415059;
        pub const SQRT12: f64 = 0.7071067811865475244008443621048490;
        pub const SQRT13: f64 = 0.57735026918962576450914878050196;
        pub const LN2: f64 = 0.6931471805599453094172321215;
        pub const TAU: f64 = 6.2831853071795864769252867666;
        pub const PI: f64 = 3.1415926535897932384626433833;
        pub const E: f64 = 2.7182818284590452353602874714;
    }
    // @godot-symbol: Math::SQRT2
    pub const SQRT2: f64 = lit::SQRT2;
    // @godot-symbol: Math::SQRT3
    pub const SQRT3: f64 = lit::SQRT3;
    // @godot-symbol: Math::SQRT12
    pub const SQRT12: f64 = lit::SQRT12;
    // @godot-symbol: Math::SQRT13
    pub const SQRT13: f64 = lit::SQRT13;
    // @godot-symbol: Math::LN2
    pub const LN2: f64 = lit::LN2;
    // @godot-symbol: Math::TAU
    pub const TAU: f64 = lit::TAU;
    // @godot-symbol: Math::PI
    pub const PI: f64 = lit::PI;
    // @godot-symbol: Math::E
    pub const E: f64 = lit::E;
    // @godot-symbol: Math::INF
    pub const INF: f64 = f64::INFINITY;
    /// `std::numeric_limits<double>::quiet_NaN()` (bits 0x7ff8000000000000 on x86_64/arm64).
    // @godot-symbol: Math::NaN
    pub const NaN: f64 = f64::from_bits(0x7ff8_0000_0000_0000);

    // @godot-na: Math::int_alt_t -- selects whichever of long/long long is not int64_t for C++ overload sets; Rust has one 64-bit integer type (ADR-0014)
    // @godot-na: Math::uint_alt_t -- selects whichever of unsigned long/unsigned long long is not uint64_t; Rust has one 64-bit unsigned type (ADR-0014)
}

// @godot-symbol: CMP_EPSILON
pub const CMP_EPSILON: f64 = 0.00001;
// @godot-symbol: CMP_EPSILON2
pub const CMP_EPSILON2: f64 = CMP_EPSILON * CMP_EPSILON;
// @godot-symbol: CMP_NORMALIZE_TOLERANCE
pub const CMP_NORMALIZE_TOLERANCE: f64 = 0.000001;
// @godot-symbol: CMP_POINT_IN_PLANE_EPSILON
pub const CMP_POINT_IN_PLANE_EPSILON: f64 = 0.00001;

/// `#ifdef DEBUG_ENABLED #define MATH_CHECKS` — feature `debug-features` (port/BUILD_OPTIONS.md).
/// Use as `if MATH_CHECKS { … }` or `#[cfg(feature = "debug-features")]`.
// @godot-symbol: #define MATH_CHECKS
pub const MATH_CHECKS: bool = cfg!(feature = "debug-features");

/// Epsilon for values related to a unit size (scalar or vector length);
/// `PRECISE_MATH_CHECKS` (feature `precise-math-checks`) makes it 100× stricter.
// @godot-symbol: UNIT_EPSILON
pub const UNIT_EPSILON: f64 = if cfg!(feature = "precise-math-checks") {
    0.00001
} else {
    0.001
};

/// `((m_usec) / 1000000.0)` — the C++ macro divides in `double` whatever the
/// argument type; call sites convert the argument with `as f64`.
// @godot-symbol: #define USEC_TO_SEC
#[inline(always)]
pub const fn USEC_TO_SEC(usec: f64) -> f64 {
    usec / 1000000.0
}

// @godot-symbol: ClockDirection
#[repr(i32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ClockDirection {
    // @godot-symbol: ClockDirection::CLOCKWISE
    Clockwise = 0,
    // @godot-symbol: ClockDirection::COUNTERCLOCKWISE
    Counterclockwise = 1,
}

// @godot-symbol: Orientation
#[repr(i32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Orientation {
    // @godot-symbol: Orientation::HORIZONTAL
    Horizontal = 0,
    // @godot-symbol: Orientation::VERTICAL
    Vertical = 1,
}

// @godot-symbol: HorizontalAlignment
#[repr(i32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HorizontalAlignment {
    // @godot-symbol: HorizontalAlignment::HORIZONTAL_ALIGNMENT_LEFT
    HorizontalAlignmentLeft = 0,
    // @godot-symbol: HorizontalAlignment::HORIZONTAL_ALIGNMENT_CENTER
    HorizontalAlignmentCenter = 1,
    // @godot-symbol: HorizontalAlignment::HORIZONTAL_ALIGNMENT_RIGHT
    HorizontalAlignmentRight = 2,
    // @godot-symbol: HorizontalAlignment::HORIZONTAL_ALIGNMENT_FILL
    HorizontalAlignmentFill = 3,
}

// @godot-symbol: VerticalAlignment
#[repr(i32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum VerticalAlignment {
    // @godot-symbol: VerticalAlignment::VERTICAL_ALIGNMENT_TOP
    VerticalAlignmentTop = 0,
    // @godot-symbol: VerticalAlignment::VERTICAL_ALIGNMENT_CENTER
    VerticalAlignmentCenter = 1,
    // @godot-symbol: VerticalAlignment::VERTICAL_ALIGNMENT_BOTTOM
    VerticalAlignmentBottom = 2,
    // @godot-symbol: VerticalAlignment::VERTICAL_ALIGNMENT_FILL
    VerticalAlignmentFill = 3,
}

/// `enum InlineAlignment` — a bit set (image point | text point) whose
/// enumerators share values (e.g. `TOP_TO == TO_TOP == TOP == 0`), so it is a
/// transparent integer newtype with associated constants instead of a Rust enum.
// @godot-symbol: InlineAlignment
#[repr(transparent)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub struct InlineAlignment(pub i32);

impl InlineAlignment {
    // Image alignment points.
    // @godot-symbol: InlineAlignment::INLINE_ALIGNMENT_TOP_TO
    pub const InlineAlignmentTopTo: Self = Self(0b0000);
    // @godot-symbol: InlineAlignment::INLINE_ALIGNMENT_CENTER_TO
    pub const InlineAlignmentCenterTo: Self = Self(0b0001);
    // @godot-symbol: InlineAlignment::INLINE_ALIGNMENT_BASELINE_TO
    pub const InlineAlignmentBaselineTo: Self = Self(0b0011);
    // @godot-symbol: InlineAlignment::INLINE_ALIGNMENT_BOTTOM_TO
    pub const InlineAlignmentBottomTo: Self = Self(0b0010);
    // @godot-symbol: InlineAlignment::INLINE_ALIGNMENT_IMAGE_MASK
    pub const InlineAlignmentImageMask: Self = Self(0b0011);

    // Text alignment points.
    // @godot-symbol: InlineAlignment::INLINE_ALIGNMENT_TO_TOP
    pub const InlineAlignmentToTop: Self = Self(0b0000);
    // @godot-symbol: InlineAlignment::INLINE_ALIGNMENT_TO_CENTER
    pub const InlineAlignmentToCenter: Self = Self(0b0100);
    // @godot-symbol: InlineAlignment::INLINE_ALIGNMENT_TO_BASELINE
    pub const InlineAlignmentToBaseline: Self = Self(0b1000);
    // @godot-symbol: InlineAlignment::INLINE_ALIGNMENT_TO_BOTTOM
    pub const InlineAlignmentToBottom: Self = Self(0b1100);
    // @godot-symbol: InlineAlignment::INLINE_ALIGNMENT_TEXT_MASK
    pub const InlineAlignmentTextMask: Self = Self(0b1100);

    // Presets.
    // @godot-symbol: InlineAlignment::INLINE_ALIGNMENT_TOP
    pub const InlineAlignmentTop: Self =
        Self(Self::InlineAlignmentTopTo.0 | Self::InlineAlignmentToTop.0);
    // @godot-symbol: InlineAlignment::INLINE_ALIGNMENT_CENTER
    pub const InlineAlignmentCenter: Self =
        Self(Self::InlineAlignmentCenterTo.0 | Self::InlineAlignmentToCenter.0);
    // @godot-symbol: InlineAlignment::INLINE_ALIGNMENT_BOTTOM
    pub const InlineAlignmentBottom: Self =
        Self(Self::InlineAlignmentBottomTo.0 | Self::InlineAlignmentToBottom.0);
}

impl core::ops::BitOr for InlineAlignment {
    type Output = Self;
    fn bitor(self, rhs: Self) -> Self {
        Self(self.0 | rhs.0)
    }
}

impl core::ops::BitAnd for InlineAlignment {
    type Output = Self;
    fn bitand(self, rhs: Self) -> Self {
        Self(self.0 & rhs.0)
    }
}

// @godot-symbol: Side
#[repr(i32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Side {
    // @godot-symbol: Side::SIDE_LEFT
    SideLeft = 0,
    // @godot-symbol: Side::SIDE_TOP
    SideTop = 1,
    // @godot-symbol: Side::SIDE_RIGHT
    SideRight = 2,
    // @godot-symbol: Side::SIDE_BOTTOM
    SideBottom = 3,
}

// @godot-symbol: Corner
#[repr(i32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Corner {
    // @godot-symbol: Corner::CORNER_TOP_LEFT
    CornerTopLeft = 0,
    // @godot-symbol: Corner::CORNER_TOP_RIGHT
    CornerTopRight = 1,
    // @godot-symbol: Corner::CORNER_BOTTOM_RIGHT
    CornerBottomRight = 2,
    // @godot-symbol: Corner::CORNER_BOTTOM_LEFT
    CornerBottomLeft = 3,
}

/// `enum class EulerOrder` (underlying type `int`).
// @godot-symbol: EulerOrder
#[repr(i32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EulerOrder {
    // @godot-symbol: EulerOrder::XYZ
    Xyz = 0,
    // @godot-symbol: EulerOrder::XZY
    Xzy = 1,
    // @godot-symbol: EulerOrder::YXZ
    Yxz = 2,
    // @godot-symbol: EulerOrder::YZX
    Yzx = 3,
    // @godot-symbol: EulerOrder::ZXY
    Zxy = 4,
    // @godot-symbol: EulerOrder::ZYX
    Zyx = 5,
}

/// The "Real" type: `float`, or `double` with `REAL_T_IS_DOUBLE`
/// (feature `double-precision`).
// @godot-symbol: real_t
#[cfg(not(feature = "double-precision"))]
pub type real_t = f32;
#[cfg(feature = "double-precision")]
pub type real_t = f64;
