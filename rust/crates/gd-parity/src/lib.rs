//! Parity test support for the Godot → Rust port.
//!
//! Goldens are JSON files produced by the **C++ reference engine** (the oracle,
//! see `port/oracle/README.md`) under `port/golden/<unit-slug>/<case>.json`.
//! They are never written by hand and never edited to make a test pass.
//!
//! Every value is encoded with an explicit type tag so that comparisons are
//! exact (floats travel as their IEEE-754 bit pattern):
//!
//! | Godot type | encoding |
//! |---|---|
//! | `null` | `{"t":"nil"}` |
//! | `bool` | `{"t":"bool","v":true}` |
//! | `int` (i64) | `{"t":"int","v":"-42"}` (decimal string, no precision loss) |
//! | `float` (f64) | `{"t":"float","v":"<16 hex digits, little-endian bytes>","s":"<display only>"}` |
//! | `String` / `StringName` / `NodePath` | `{"t":"String","v":"..."}` |
//! | math structs (`Vector2`, `Color`, …) | `{"t":"Vector2","v":[<float>,<float>]}` (components in declaration order) |
//! | `Array`, `Packed*Array` | `{"t":"Array","v":[...]}` |
//! | `Dictionary` | `{"t":"Dictionary","v":[[k,v],...]}` (insertion order) |
//! | anything else | `{"t":"<type_string>","v":"<var_to_str>"}` |

pub mod stream;

pub use serde_json::Value;
use std::path::PathBuf;

/// Repository root (`rust/crates/gd-parity` → `../../..`).
pub fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../..")
        .canonicalize()
        .expect("repo root")
}

/// `core/math/vector2` → `core__math__vector2` (same rule as `port/tools/port.py`).
pub fn slug(unit: &str) -> String {
    unit.replace('/', "__")
}

/// Load `port/golden/<slug(unit)>/<case>.json`. Panics with an actionable
/// message when the golden is missing (run the oracle, do not invent data).
pub fn golden(unit: &str, case: &str) -> Value {
    let path = repo_root()
        .join("port/golden")
        .join(slug(unit))
        .join(format!("{case}.json"));
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| {
        panic!(
            "missing golden {}: {e}\nGenerate it with the C++ oracle: python3 port/oracle/run.py {}",
            path.display(),
            unit
        )
    });
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("invalid golden {}: {e}", path.display()))
}

/// Type tag of an encoded value.
pub fn tag(v: &Value) -> &str {
    v.get("t")
        .and_then(Value::as_str)
        .unwrap_or_else(|| panic!("not an encoded value: {v}"))
}

fn expect_tag<'a>(v: &'a Value, t: &str) -> &'a Value {
    assert_eq!(tag(v), t, "golden type mismatch in {v}");
    v.get("v").unwrap_or(&Value::Null)
}

pub fn as_bool(v: &Value) -> bool {
    expect_tag(v, "bool").as_bool().expect("bool")
}

pub fn as_int(v: &Value) -> i64 {
    expect_tag(v, "int")
        .as_str()
        .expect("int as string")
        .parse()
        .expect("i64")
}

/// Unsigned 64-bit integers (C++-side oracle only: GDScript ints are i64).
pub fn as_u64(v: &Value) -> u64 {
    expect_tag(v, "int")
        .as_str()
        .expect("int as string")
        .parse()
        .expect("u64")
}

/// Exact f64 from its little-endian hex bit pattern.
pub fn as_float(v: &Value) -> f64 {
    let hex = expect_tag(v, "float").as_str().expect("float hex");
    assert_eq!(hex.len(), 16, "float must be 8 bytes of hex: {hex}");
    let mut b = [0u8; 8];
    for (i, byte) in b.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).expect("hex");
    }
    f64::from_le_bytes(b)
}

pub fn as_string(v: &Value) -> String {
    let t = tag(v);
    assert!(
        matches!(t, "String" | "StringName" | "NodePath"),
        "expected a string type, got {t}"
    );
    v["v"].as_str().expect("string").to_owned()
}

/// Items of an encoded Array / Packed*Array / math struct.
pub fn as_list(v: &Value) -> &Vec<Value> {
    v.get("v")
        .and_then(Value::as_array)
        .unwrap_or_else(|| panic!("expected a list value: {v}"))
}

/// Bit-exact float comparison. NaN == NaN only if the payload is identical.
#[track_caller]
pub fn assert_f64_bits(actual: f64, expected: f64, ctx: &str) {
    assert!(
        actual.to_bits() == expected.to_bits(),
        "{ctx}: float mismatch: rust={actual:?} ({:#018x}) c++={expected:?} ({:#018x})",
        actual.to_bits(),
        expected.to_bits()
    );
}

/// For `real_t` = f32 values: the oracle exported them widened to f64, which is exact.
#[track_caller]
pub fn assert_f32_bits(actual: f32, expected: f64, ctx: &str) {
    let e = expected as f32;
    assert!(
        (e as f64).to_bits() == expected.to_bits(),
        "{ctx}: golden value {expected:?} is not representable as f32: wrong precision build?"
    );
    assert!(
        actual.to_bits() == e.to_bits(),
        "{ctx}: float mismatch: rust={actual:?} ({:#010x}) c++={e:?} ({:#010x})",
        actual.to_bits(),
        e.to_bits()
    );
}

/// `lhs == doctest::Approx(value)` of a ported doctest `CHECK`, with doctest's defaults
/// (thirdparty/doctest/doctest.h:6534-6557, doctest 2.5.3): epsilon
/// `(double)std::numeric_limits<float>::epsilon() * 100`, scale `1.0`, and
/// `std::fabs(lhs - value) < epsilon * (scale + std::max<double>(std::fabs(lhs),
/// std::fabs(value)))`. Both operands are `double` there: a `float` result is widened
/// first, as `static_cast<double>` does.
pub fn doctest_approx(lhs: f64, value: f64) -> bool {
    let epsilon = f32::EPSILON as f64 * 100.0;
    let scale = 1.0;
    let (a, b) = (lhs.abs(), value.abs());
    // `std::max<double>(a, b)`: `(a < b) ? b : a`.
    let max = if a < b { b } else { a };
    (lhs - value).abs() < epsilon * (scale + max)
}

/// `CHECK(lhs == doctest::Approx(value))` (see [`doctest_approx`]).
#[track_caller]
pub fn check_approx(lhs: f64, value: f64) {
    assert!(
        doctest_approx(lhs, value),
        "CHECK({lhs:?} == doctest::Approx({value:?})) failed"
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn float_hex_roundtrip() {
        let v: Value = serde_json::json!({"t":"float","v": hex_le(0.1f64)});
        assert_f64_bits(as_float(&v), 0.1, "0.1");
    }

    fn hex_le(x: f64) -> String {
        x.to_le_bytes().iter().map(|b| format!("{b:02x}")).collect()
    }
}
