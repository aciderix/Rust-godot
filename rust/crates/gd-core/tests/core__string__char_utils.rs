//! Parity tests for unit core/string/char_utils.
//! Goldens: port/golden/core__string__char_utils/ (standalone C++ oracle
//! port/oracle/standalone/core__string__char_utils.cpp): every predicate on every
//! code point 0..=0x10FFFF plus out-of-range 32-bit values.
//! The C++ tree has no doctest TEST_CASE for this unit.
// @godot-unit: core/string/char_utils

use gd_core::string::char_utils::*;
use gd_parity::{as_bool, as_int, as_list, as_string, as_u64, golden};

const UNIT: &str = "core/string/char_utils";

fn check(name: &str, f: fn(u32) -> bool) {
    let g = golden(UNIT, name);
    let v = as_list(&g["value"]);
    let mut expected = vec![false; 0x110000];
    for r in as_list(&v[0]) {
        let r = as_list(r);
        for c in as_u64(&r[0])..=as_u64(&r[1]) {
            expected[c as usize] = true;
        }
    }
    for (c, &e) in expected.iter().enumerate() {
        assert_eq!(f(c as u32), e, "{name}(U+{c:04X})");
    }
    for x in as_list(&v[1]) {
        let x = as_list(x);
        let c = as_u64(&x[0]) as u32;
        assert_eq!(f(c), as_bool(&x[1]), "{name}({c:#x})");
    }
}

macro_rules! parity {
    ($($f:ident),* $(,)?) => { $(
        #[test]
        fn $f() {
            check(stringify!($f), gd_core::string::char_utils::$f);
        }
    )* };
}

parity!(
    is_unicode_identifier_start,
    is_unicode_identifier_continue,
    is_unicode_upper_case,
    is_unicode_lower_case,
    is_unicode_letter,
    is_ascii_upper_case,
    is_ascii_lower_case,
    is_digit,
    is_hex_digit,
    is_binary_digit,
    is_ascii_alphabet_char,
    is_ascii_alphanumeric_char,
    is_ascii_identifier_char,
    is_symbol,
    is_control,
    is_whitespace,
    is_linebreak,
    is_punct,
    is_underscore,
    is_hyphen,
);

#[test]
fn hex_char_tables_match_cpp() {
    let g = golden(UNIT, "hex_char_tables");
    let v = as_list(&g["value"]);
    assert_eq!(hex_char_table_upper.as_slice(), as_string(&v[0]).as_bytes());
    assert_eq!(hex_char_table_lower.as_slice(), as_string(&v[1]).as_bytes());
}

#[test]
fn table_sizes_match_cpp() {
    let g = golden(UNIT, "table_sizes");
    let v: Vec<i64> = as_list(&g["value"]).iter().map(as_int).collect();
    assert_eq!(
        v,
        [
            xid_start_size,
            xid_continue_size,
            uppercase_letter_size,
            lowercase_letter_size,
            unicode_letter_size
        ]
        .map(i64::from)
    );
    assert_eq!(xid_start.len() as i32, xid_start_size);
}
