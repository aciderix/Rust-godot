//! Parity tests for unit core/templates/hashfuncs.
//! Goldens: port/golden/core__templates__hashfuncs/ from the standalone C++ oracle
//! port/oracle/standalone/core__templates__hashfuncs.cpp (single precision) and its
//! REAL_T_IS_DOUBLE variant core__templates__hashfuncs.double.cpp
//! (`double_murmur3_one_real.json`: `cargo test -p gd-core --features double-precision
//! --test core__templates__hashfuncs`).
//! The C++ tree has no doctest TEST_CASE for this unit.
//!
//! The goldens hold their inputs: each test recomputes every row from them.
// @godot-unit: core/templates/hashfuncs

use core::ffi::CStr;
use gd_core::templates::hashfuncs::*;
use gd_core::templates::pair::Pair;
use gd_core::{
    hash_map_comparator_default_eq, hash_map_comparator_default_self, hash_map_hasher_default_enum,
    hash_map_hasher_default_self,
};
use gd_parity::{Value, as_int, as_list, as_string, as_u64, golden};
use std::ffi::CString;

const UNIT: &str = "core/templates/hashfuncs";

fn rows(case: &str) -> Vec<Vec<Value>> {
    as_list(&golden(UNIT, case)["value"])
        .iter()
        .map(|r| as_list(r).clone())
        .collect()
}

fn u32_of(v: &Value) -> u32 {
    u32::try_from(as_u64(v)).unwrap()
}

fn bytes_of(v: &Value) -> Vec<u8> {
    as_list(v)
        .iter()
        .map(|b| u8::try_from(as_u64(b)).unwrap())
        .collect()
}

#[test]
fn djb2_matches_cpp() {
    let rows = rows("djb2");
    assert_eq!(rows.len(), 7);
    for r in rows {
        let s = CString::new(bytes_of(&r[0])).unwrap();
        assert_eq!(hash_djb2(&s), u32_of(&r[1]), "{s:?}");
    }
}

#[test]
fn djb2_buffer_matches_cpp() {
    for r in rows("djb2_buffer") {
        let b = bytes_of(&r[0]);
        assert_eq!(hash_djb2_buffer(&b, u32_of(&r[1])), u32_of(&r[2]), "{b:?}");
    }
}

#[test]
fn murmur3_buffer_matches_cpp() {
    let rows = rows("murmur3_buffer");
    assert_eq!(rows.len(), 14 * 5);
    for r in rows {
        let b = bytes_of(&r[0]);
        assert_eq!(
            hash_murmur3_buffer(&b, u32_of(&r[1])),
            u32_of(&r[2]),
            "{b:?}"
        );
    }
}

#[test]
fn scalar_hashes_match_cpp() {
    for r in rows("djb2_one_32") {
        assert_eq!(
            hash_djb2_one_32(u32_of(&r[0]), u32_of(&r[1])),
            u32_of(&r[2])
        );
    }
    for r in rows("one_uint64") {
        assert_eq!(hash_one_uint64(as_u64(&r[0])), u32_of(&r[1]));
    }
    for r in rows("murmur3_64") {
        assert_eq!(
            hash64_murmur3_64(as_u64(&r[0]), as_u64(&r[1])),
            as_u64(&r[2])
        );
    }
    for r in rows("murmur3_one_32") {
        assert_eq!(
            hash_murmur3_one_32(u32_of(&r[0]), u32_of(&r[1])),
            u32_of(&r[2])
        );
    }
    for r in rows("murmur3_one_64") {
        assert_eq!(
            hash_murmur3_one_64(as_u64(&r[0]), u32_of(&r[1])),
            u32_of(&r[2])
        );
    }
    for r in rows("fmix32") {
        assert_eq!(hash_fmix32(u32_of(&r[0])), u32_of(&r[1]));
    }
    for r in rows("djb2_one_64") {
        assert_eq!(
            hash_djb2_one_64(as_u64(&r[0]), as_u64(&r[1])),
            as_u64(&r[2])
        );
    }
    let rot = rows("rotl32");
    assert_eq!(rot.len(), 10 * 31);
    for r in rot {
        let n = i8::try_from(as_int(&r[1])).unwrap();
        assert_eq!(hash_rotl32(u32_of(&r[0]), n), u32_of(&r[2]));
    }
}

#[test]
fn float_hashes_match_cpp() {
    for r in rows("murmur3_one_float") {
        let f = f32::from_bits(u32_of(&r[0]));
        assert_eq!(
            hash_murmur3_one_float(f, u32_of(&r[1])),
            u32_of(&r[2]),
            "{:#x}",
            f.to_bits()
        );
    }
    for r in rows("murmur3_one_double") {
        let d = f64::from_bits(as_u64(&r[0]));
        assert_eq!(
            hash_murmur3_one_double(d, u32_of(&r[1])),
            u32_of(&r[2]),
            "{:#x}",
            d.to_bits()
        );
    }
    for r in rows("djb2_one_float") {
        let d = f64::from_bits(as_u64(&r[0]));
        assert_eq!(
            hash_djb2_one_float(d, u32_of(&r[1])),
            u32_of(&r[2]),
            "{:#x}",
            d.to_bits()
        );
    }
    for r in rows("djb2_one_float_64") {
        let d = f64::from_bits(as_u64(&r[0]));
        assert_eq!(
            hash_djb2_one_float_64(d, as_u64(&r[1])),
            as_u64(&r[2]),
            "{:#x}",
            d.to_bits()
        );
    }
}

#[test]
#[cfg(not(feature = "double-precision"))]
fn murmur3_one_real_matches_cpp() {
    for r in rows("murmur3_one_real") {
        let f = f32::from_bits(u32_of(&r[0]));
        assert_eq!(hash_murmur3_one_real(f, u32_of(&r[1])), u32_of(&r[2]));
    }
}

#[test]
#[cfg(feature = "double-precision")]
fn murmur3_one_real_matches_cpp_double() {
    for r in rows("double_murmur3_one_real") {
        let d = f64::from_bits(as_u64(&r[0]));
        assert_eq!(hash_murmur3_one_real(d, u32_of(&r[1])), u32_of(&r[2]));
    }
}

// --- default hasher, comparator ------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Debug)]
struct SmallEnum(i8);
impl SmallEnum {
    const A: SmallEnum = SmallEnum(-1);
    const B: SmallEnum = SmallEnum(7);
}
#[derive(Clone, Copy, PartialEq, Debug)]
struct BigEnum(u64);
impl BigEnum {
    const X: BigEnum = BigEnum(0xffffffffffffffff);
    const Y: BigEnum = BigEnum(3);
}
hash_map_hasher_default_enum!(SmallEnum => i8, |value| value.0);
hash_map_hasher_default_enum!(BigEnum => u64, |value| value.0);
hash_map_comparator_default_eq!(SmallEnum);

struct SelfHash {
    v: u32,
}
impl SelfHash {
    fn hash(&self) -> u32 {
        self.v.wrapping_mul(3).wrapping_add(1)
    }
}
hash_map_hasher_default_self!(SelfHash);

struct SelfSame {
    v: i32,
}
impl SelfSame {
    fn is_same(&self, o: &SelfSame) -> bool {
        self.v % 10 == o.v % 10
    }
}
hash_map_comparator_default_self!(SelfSame);

fn labelled(case: &str) -> Vec<(String, u64)> {
    rows(case)
        .iter()
        .map(|r| (as_string(&r[0]), as_u64(&r[1])))
        .collect()
}

fn float_bits() -> Vec<u32> {
    // The oracle's F32_BITS (its labels are checked against the golden).
    vec![
        0x00000000, 0x80000000, 0x7fc00000, 0xffc00000, 0x7f800001, 0x7fffffff, 0x7f800000,
        0xff800000, 0x00000001, 0x3fc00000, 0xbfc00000, 0x3f800000, 0x4049999a, 0xc2f6e979,
    ]
}

fn double_bits() -> Vec<u64> {
    vec![
        0x0000000000000000,
        0x8000000000000000,
        0x7ff8000000000000,
        0xfff8000000000000,
        0x7ff0000000000001,
        0x7fffffffffffffff,
        0x7ff0000000000000,
        0xfff0000000000000,
        0x0000000000000001,
        0x3ff8000000000000,
        0xbff8000000000000,
        0x3ff0000000000000,
        0x400921fb54442d18,
        0xc05edd2f1a9fbe77,
    ]
}

#[test]
fn hasher_default_matches_cpp() {
    type H = HashMapHasherDefault;
    let mut got: Vec<(String, u64)> = Vec::new();
    let mut row = |label: &str, h: u32| got.push((label.to_owned(), h as u64));
    row("uint8_t 0", H::hash(&0u8));
    row("uint8_t 255", H::hash(&255u8));
    row("int8_t -1", H::hash(&-1i8));
    row("int8_t 127", H::hash(&127i8));
    row("uint16_t 65535", H::hash(&65535u16));
    row("int16_t -2", H::hash(&-2i16));
    row("uint32_t deadbeef", H::hash(&0xdeadbeefu32));
    row("int32_t -5", H::hash(&-5i32));
    row("uint64_t deadbeefcafebabe", H::hash(&0xdeadbeefcafebabeu64));
    row("int64_t -1", H::hash(&-1i64));
    // char16_t is u16, char32_t is u32, wchar_t is i32 (Linux).
    row("char16_t e9", H::hash(&0xe9u16));
    row("char16_t ffff", H::hash(&0xffffu16));
    row("char32_t 1f600", H::hash(&0x1f600u32));
    row("char32_t ffffffff", H::hash(&0xffffffffu32));
    row("wchar_t 97", H::hash(&97i32));
    row("wchar_t -1", H::hash(&-1i32));
    for bits in float_bits() {
        row(&format!("float {bits:08x}"), H::hash(&f32::from_bits(bits)));
    }
    for bits in double_bits() {
        row(
            &format!("double {bits:016x}"),
            H::hash(&f64::from_bits(bits)),
        );
    }
    row(
        "pointer 1234",
        H::hash(&core::ptr::without_provenance::<i32>(0x1234)),
    );
    row(
        "pointer deadbeef00",
        H::hash(&core::ptr::without_provenance_mut::<core::ffi::c_void>(
            0xdeadbeef00,
        )),
    );
    row("C string Godot", H::hash(c"Godot"));
    row("C string empty", H::hash(c""));
    row("SmallEnum A", H::hash(&SmallEnum::A));
    row("SmallEnum B", H::hash(&SmallEnum::B));
    row("BigEnum X", H::hash(&BigEnum::X));
    row("BigEnum Y", H::hash(&BigEnum::Y));
    row(
        "Pair<int32_t, float> -3 1.5",
        H::hash(&Pair::new(-3i32, 1.5f32)),
    );
    row(
        "Pair<uint64_t, SmallEnum> 7 B",
        H::hash(&Pair::new(7u64, SmallEnum::B)),
    );
    row("SelfHash 5", H::hash(&SelfHash { v: 5 }));
    // A reference decays to the referred type.
    let s: &CStr = c"Godot";
    assert_eq!(H::hash(&s), H::hash(s));
    assert_eq!(got, labelled("hasher_default"));
}

#[test]
fn hash_hasher_matches_cpp() {
    let got = vec![
        ("int32_t -1".to_owned(), HashHasher::hash_i32(-1) as u64),
        (
            "uint32_t deadbeef".to_owned(),
            HashHasher::hash_u32(0xdeadbeef) as u64,
        ),
        ("int64_t -2".to_owned(), HashHasher::hash_i64(-2)),
        (
            "uint64_t deadbeefcafebabe".to_owned(),
            HashHasher::hash_u64(0xdeadbeefcafebabe),
        ),
    ];
    assert_eq!(got, labelled("hash_hasher"));
}

#[test]
fn comparator_default_matches_cpp() {
    let fnan = f32::from_bits(0x7fc00000);
    let fnan2 = f32::from_bits(0xffc00001);
    let dnan = f64::from_bits(0x7ff8000000000000);
    let dnan2 = f64::from_bits(0xfff0000000000001);
    let a: &CStr = c"Godot";
    let b = CString::new("Godot").unwrap();
    let (x, y) = (0i32, 0i32);
    let mut got: Vec<(String, u64)> = Vec::new();
    let mut row = |label: &str, r: bool| got.push((label.to_owned(), r as u64));
    row("int 1 1", HashMapComparatorDefault::<i32>::compare(&1, &1));
    row("int 1 2", HashMapComparatorDefault::<i32>::compare(&1, &2));
    row(
        "bool true true",
        HashMapComparatorDefault::<bool>::compare(&true, &true),
    );
    row(
        "bool true false",
        HashMapComparatorDefault::<bool>::compare(&true, &false),
    );
    row(
        "float NaN NaN",
        HashMapComparatorDefault::<f32>::compare(&fnan, &fnan),
    );
    row(
        "float NaN other NaN",
        HashMapComparatorDefault::<f32>::compare(&fnan, &fnan2),
    );
    row(
        "float 0 -0",
        HashMapComparatorDefault::<f32>::compare(&0.0, &-0.0),
    );
    row(
        "float 1 2",
        HashMapComparatorDefault::<f32>::compare(&1.0, &2.0),
    );
    row(
        "float 1 NaN",
        HashMapComparatorDefault::<f32>::compare(&1.0, &fnan),
    );
    row(
        "double NaN other NaN",
        HashMapComparatorDefault::<f64>::compare(&dnan, &dnan2),
    );
    row(
        "double 0 -0",
        HashMapComparatorDefault::<f64>::compare(&0.0, &-0.0),
    );
    row(
        "double 1.5 1.5",
        HashMapComparatorDefault::<f64>::compare(&1.5, &1.5),
    );
    row(
        "double 1 NaN",
        HashMapComparatorDefault::<f64>::compare(&1.0, &dnan),
    );
    row(
        "C string same pointer",
        HashMapComparatorDefault::<CStr>::compare(a, a),
    );
    row(
        "C string same content",
        HashMapComparatorDefault::<CStr>::compare(a, &b),
    );
    row(
        "pointer same",
        HashMapComparatorDefault::<*const i32>::compare(&(&raw const x), &(&raw const x)),
    );
    row(
        "pointer different",
        HashMapComparatorDefault::<*const i32>::compare(&(&raw const x), &(&raw const y)),
    );
    row(
        "Pair<float, float> NaN 1",
        HashMapComparatorDefault::<Pair<f32, f32>>::compare(
            &Pair::new(fnan, 1.0),
            &Pair::new(fnan, 1.0),
        ),
    );
    row(
        "Pair<int, int> 1 2",
        HashMapComparatorDefault::<Pair<i32, i32>>::compare(&Pair::new(1, 2), &Pair::new(1, 2)),
    );
    row(
        "SmallEnum A A",
        HashMapComparatorDefault::<SmallEnum>::compare(&SmallEnum::A, &SmallEnum::A),
    );
    row(
        "SmallEnum A B",
        HashMapComparatorDefault::<SmallEnum>::compare(&SmallEnum::A, &SmallEnum::B),
    );
    row(
        "SelfSame 13 23",
        HashMapComparatorDefault::<SelfSame>::compare(&SelfSame { v: 13 }, &SelfSame { v: 23 }),
    );
    row(
        "SelfSame 13 14",
        HashMapComparatorDefault::<SelfSame>::compare(&SelfSame { v: 13 }, &SelfSame { v: 14 }),
    );
    assert_eq!(got, labelled("comparator_default"));
}

#[test]
fn primes_and_fastmod_match_cpp() {
    let p = as_list(&golden(UNIT, "primes")["value"]).clone();
    assert_eq!(HASH_TABLE_SIZE_MAX as u64, as_u64(&p[0]));
    let primes: Vec<u32> = as_list(&p[1]).iter().map(u32_of).collect();
    let inv: Vec<u64> = as_list(&p[2]).iter().map(as_u64).collect();
    assert_eq!(hash_table_size_primes.to_vec(), primes);
    assert_eq!(hash_table_size_primes_inv.to_vec(), inv);
    let rows = rows("fastmod");
    assert_eq!(rows.len(), 29 * 9);
    for r in rows {
        let i = as_u64(&r[0]) as usize;
        let n = u32_of(&r[1]);
        let d = hash_table_size_primes[i];
        assert_eq!(
            fastmod(n, hash_table_size_primes_inv[i], d),
            u32_of(&r[2]),
            "{i} {n}"
        );
        assert_eq!(n % d, u32_of(&r[3]));
    }
}

/// A buffer longer than `INT_MAX` gives a negative block count: the C++ reads the tail before
/// the buffer (undefined behavior), the Rust panics instead (ADR-0024). The zeroed 2 GiB
/// buffer is never touched (the block loop runs 0 times), so no page is committed.
#[cfg(target_pointer_width = "64")]
#[test]
#[should_panic(
    expected = "range start index 18446744071562067968 out of range for slice of length 2147483648"
)]
fn buffer_longer_than_int_max_panics() {
    let key = vec![0u8; 1 << 31];
    let _ = hash_murmur3_buffer(&key, HASH_MURMUR3_SEED);
}
