//! Parity tests for unit core/math/math_defs.
//! Goldens: port/golden/core__math__math_defs/ (standalone C++ oracle
//! port/oracle/standalone/core__math__math_defs.cpp, engine build flags).
//! The C++ tree has no doctest TEST_CASE for this unit.
// @godot-unit: core/math/math_defs

use gd_core::math::Math;
use gd_core::math::math_defs::*;
use gd_parity::{as_bool, as_float, as_int, as_list, as_string, assert_f64_bits, golden};
use std::collections::HashMap;

const UNIT: &str = "core/math/math_defs";

fn named(case: &str) -> Vec<(String, gd_parity::Value)> {
    as_list(&golden(UNIT, case)["value"])
        .iter()
        .map(|r| {
            let r = as_list(r);
            (as_string(&r[0]), r[1].clone())
        })
        .collect()
}

#[test]
fn constants_match_cpp_bit_for_bit() {
    let rust: HashMap<&str, f64> = HashMap::from([
        ("Math::SQRT2", Math::SQRT2),
        ("Math::SQRT3", Math::SQRT3),
        ("Math::SQRT12", Math::SQRT12),
        ("Math::SQRT13", Math::SQRT13),
        ("Math::LN2", Math::LN2),
        ("Math::TAU", Math::TAU),
        ("Math::PI", Math::PI),
        ("Math::E", Math::E),
        ("Math::INF", Math::INF),
        ("Math::NaN", Math::NaN),
        ("CMP_EPSILON", CMP_EPSILON),
        ("CMP_EPSILON2", CMP_EPSILON2),
        ("CMP_NORMALIZE_TOLERANCE", CMP_NORMALIZE_TOLERANCE),
        ("CMP_POINT_IN_PLANE_EPSILON", CMP_POINT_IN_PLANE_EPSILON),
    ]);
    let g = named("constants");
    for (name, v) in &g {
        if name == "UNIT_EPSILON" {
            // The oracle build has no PRECISE_MATH_CHECKS.
            if !cfg!(feature = "precise-math-checks") {
                assert_f64_bits(UNIT_EPSILON, as_float(v), name);
            }
            continue;
        }
        let r = rust
            .get(name.as_str())
            .unwrap_or_else(|| panic!("constant {name} not ported"));
        assert_f64_bits(*r, as_float(v), name);
    }
    assert_eq!(g.len(), rust.len() + 1, "every C++ constant is checked");
}

#[test]
fn enum_values_match_cpp() {
    let ia = |a: InlineAlignment| a.0 as i64;
    let rust: HashMap<&str, i64> = HashMap::from([
        ("CLOCKWISE", ClockDirection::Clockwise as i64),
        ("COUNTERCLOCKWISE", ClockDirection::Counterclockwise as i64),
        ("HORIZONTAL", Orientation::Horizontal as i64),
        ("VERTICAL", Orientation::Vertical as i64),
        (
            "HORIZONTAL_ALIGNMENT_LEFT",
            HorizontalAlignment::HorizontalAlignmentLeft as i64,
        ),
        (
            "HORIZONTAL_ALIGNMENT_CENTER",
            HorizontalAlignment::HorizontalAlignmentCenter as i64,
        ),
        (
            "HORIZONTAL_ALIGNMENT_RIGHT",
            HorizontalAlignment::HorizontalAlignmentRight as i64,
        ),
        (
            "HORIZONTAL_ALIGNMENT_FILL",
            HorizontalAlignment::HorizontalAlignmentFill as i64,
        ),
        (
            "VERTICAL_ALIGNMENT_TOP",
            VerticalAlignment::VerticalAlignmentTop as i64,
        ),
        (
            "VERTICAL_ALIGNMENT_CENTER",
            VerticalAlignment::VerticalAlignmentCenter as i64,
        ),
        (
            "VERTICAL_ALIGNMENT_BOTTOM",
            VerticalAlignment::VerticalAlignmentBottom as i64,
        ),
        (
            "VERTICAL_ALIGNMENT_FILL",
            VerticalAlignment::VerticalAlignmentFill as i64,
        ),
        (
            "INLINE_ALIGNMENT_TOP_TO",
            ia(InlineAlignment::InlineAlignmentTopTo),
        ),
        (
            "INLINE_ALIGNMENT_CENTER_TO",
            ia(InlineAlignment::InlineAlignmentCenterTo),
        ),
        (
            "INLINE_ALIGNMENT_BASELINE_TO",
            ia(InlineAlignment::InlineAlignmentBaselineTo),
        ),
        (
            "INLINE_ALIGNMENT_BOTTOM_TO",
            ia(InlineAlignment::InlineAlignmentBottomTo),
        ),
        (
            "INLINE_ALIGNMENT_IMAGE_MASK",
            ia(InlineAlignment::InlineAlignmentImageMask),
        ),
        (
            "INLINE_ALIGNMENT_TO_TOP",
            ia(InlineAlignment::InlineAlignmentToTop),
        ),
        (
            "INLINE_ALIGNMENT_TO_CENTER",
            ia(InlineAlignment::InlineAlignmentToCenter),
        ),
        (
            "INLINE_ALIGNMENT_TO_BASELINE",
            ia(InlineAlignment::InlineAlignmentToBaseline),
        ),
        (
            "INLINE_ALIGNMENT_TO_BOTTOM",
            ia(InlineAlignment::InlineAlignmentToBottom),
        ),
        (
            "INLINE_ALIGNMENT_TEXT_MASK",
            ia(InlineAlignment::InlineAlignmentTextMask),
        ),
        (
            "INLINE_ALIGNMENT_TOP",
            ia(InlineAlignment::InlineAlignmentTop),
        ),
        (
            "INLINE_ALIGNMENT_CENTER",
            ia(InlineAlignment::InlineAlignmentCenter),
        ),
        (
            "INLINE_ALIGNMENT_BOTTOM",
            ia(InlineAlignment::InlineAlignmentBottom),
        ),
        ("SIDE_LEFT", Side::SideLeft as i64),
        ("SIDE_TOP", Side::SideTop as i64),
        ("SIDE_RIGHT", Side::SideRight as i64),
        ("SIDE_BOTTOM", Side::SideBottom as i64),
        ("CORNER_TOP_LEFT", Corner::CornerTopLeft as i64),
        ("CORNER_TOP_RIGHT", Corner::CornerTopRight as i64),
        ("CORNER_BOTTOM_RIGHT", Corner::CornerBottomRight as i64),
        ("CORNER_BOTTOM_LEFT", Corner::CornerBottomLeft as i64),
        ("EulerOrder::XYZ", EulerOrder::Xyz as i64),
        ("EulerOrder::XZY", EulerOrder::Xzy as i64),
        ("EulerOrder::YXZ", EulerOrder::Yxz as i64),
        ("EulerOrder::YZX", EulerOrder::Yzx as i64),
        ("EulerOrder::ZXY", EulerOrder::Zxy as i64),
        ("EulerOrder::ZYX", EulerOrder::Zyx as i64),
        ("sizeof(ClockDirection)", size_of::<ClockDirection>() as i64),
        (
            "sizeof(InlineAlignment)",
            size_of::<InlineAlignment>() as i64,
        ),
        ("sizeof(EulerOrder)", size_of::<EulerOrder>() as i64),
    ]);
    let g = named("enums");
    for (name, v) in &g {
        if name == "sizeof(real_t)" {
            // The oracle build is single precision.
            if !cfg!(feature = "double-precision") {
                assert_eq!(size_of::<real_t>() as i64, as_int(v));
            }
            continue;
        }
        let r = rust
            .get(name.as_str())
            .unwrap_or_else(|| panic!("enumerator {name} not ported"));
        assert_eq!(*r, as_int(v), "{name}");
    }
    assert_eq!(g.len(), rust.len() + 1, "every C++ enumerator is checked");
}

#[test]
fn usec_to_sec_matches_cpp() {
    for r in as_list(&golden(UNIT, "usec_to_sec")["value"]) {
        let r = as_list(r);
        let usec = as_int(&r[0]);
        assert_f64_bits(
            USEC_TO_SEC(usec as f64),
            as_float(&r[1]),
            &format!("USEC_TO_SEC({usec})"),
        );
    }
}

#[test]
fn build_dependent_definitions() {
    // Oracle build = editor target (DEBUG_ENABLED) => MATH_CHECKS defined.
    assert_eq!(MATH_CHECKS, cfg!(feature = "debug-features"));
    if cfg!(feature = "debug-features") {
        assert_eq!(MATH_CHECKS, as_bool(&golden(UNIT, "math_checks")["value"]));
    }
    if cfg!(feature = "precise-math-checks") {
        assert_eq!(UNIT_EPSILON, 0.00001);
    }
    if cfg!(feature = "double-precision") {
        assert_eq!(size_of::<real_t>(), 8);
    } else {
        assert_eq!(size_of::<real_t>(), 4);
    }
    let a = InlineAlignment::InlineAlignmentCenter;
    assert_eq!(
        a & InlineAlignment::InlineAlignmentImageMask,
        InlineAlignment::InlineAlignmentCenterTo
    );
    assert_eq!(
        InlineAlignment::InlineAlignmentBottomTo | InlineAlignment::InlineAlignmentToBottom,
        InlineAlignment::InlineAlignmentBottom
    );
}
