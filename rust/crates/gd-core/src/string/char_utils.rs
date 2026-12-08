//! Port of `core/string/char_utils.h` — character classification.
//!
//! Characters are `char32_t` ([`crate::typedefs::char32_t`], i.e. `u32`), not Rust
//! `char`: Godot strings may hold any 32-bit value (surrogates, values above
//! U+10FFFF), and every predicate is defined on all of them.
//! The Unicode tables (`xid_start`, …) are in [`super::char_range`].
// @godot-unit: core/string/char_utils

use crate::typedefs::char32_t;

// `extern const CharRange xid_start[]; extern const int xid_start_size;` … (defined in char_range.cpp)
// @godot-symbol: xid_start
// @godot-symbol: xid_start_size
// @godot-symbol: xid_continue
// @godot-symbol: xid_continue_size
// @godot-symbol: uppercase_letter
// @godot-symbol: uppercase_letter_size
// @godot-symbol: lowercase_letter
// @godot-symbol: lowercase_letter_size
// @godot-symbol: unicode_letter
// @godot-symbol: unicode_letter_size
pub use super::char_range::{
    lowercase_letter, lowercase_letter_size, unicode_letter, unicode_letter_size, uppercase_letter,
    uppercase_letter_size, xid_continue, xid_continue_size, xid_start, xid_start_size,
};

// @godot-symbol: hex_char_table_upper
pub const hex_char_table_upper: [u8; 16] = *b"0123456789ABCDEF";
// @godot-symbol: hex_char_table_lower
pub const hex_char_table_lower: [u8; 16] = *b"0123456789abcdef";

/// An inclusive range of code points.
// @godot-symbol: CharRange
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct CharRange {
    // @godot-symbol: CharRange::start
    pub start: char32_t,
    // @godot-symbol: CharRange::end
    pub end: char32_t,
}

/// `BSEARCH_CHAR_RANGE(m_array, m_size)`: binary search of `p_char` in sorted,
/// disjoint ranges, with the C++ `int` index arithmetic.
// @godot-symbol: #define BSEARCH_CHAR_RANGE
#[inline]
fn BSEARCH_CHAR_RANGE(array: &[CharRange], size: i32, ch: char32_t) -> bool {
    let mut low: i32 = 0;
    let mut high: i32 = size - 1;
    let mut middle: i32 = (low + high) / 2;

    while low <= high {
        let r = &array[middle as usize];
        if ch < r.start {
            high = middle - 1;
        } else if ch > r.end {
            low = middle + 1;
        } else {
            return true;
        }

        middle = (low + high) / 2;
    }

    false
}

// @godot-symbol: is_unicode_identifier_start(char32_t)
#[inline]
pub fn is_unicode_identifier_start(ch: char32_t) -> bool {
    BSEARCH_CHAR_RANGE(&xid_start, xid_start_size, ch)
}

// @godot-symbol: is_unicode_identifier_continue(char32_t)
#[inline]
pub fn is_unicode_identifier_continue(ch: char32_t) -> bool {
    BSEARCH_CHAR_RANGE(&xid_continue, xid_continue_size, ch)
}

// @godot-symbol: is_unicode_upper_case(char32_t)
#[inline]
pub fn is_unicode_upper_case(ch: char32_t) -> bool {
    BSEARCH_CHAR_RANGE(&uppercase_letter, uppercase_letter_size, ch)
}

// @godot-symbol: is_unicode_lower_case(char32_t)
#[inline]
pub fn is_unicode_lower_case(ch: char32_t) -> bool {
    BSEARCH_CHAR_RANGE(&lowercase_letter, lowercase_letter_size, ch)
}

// @godot-symbol: is_unicode_letter(char32_t)
#[inline]
pub fn is_unicode_letter(ch: char32_t) -> bool {
    BSEARCH_CHAR_RANGE(&unicode_letter, unicode_letter_size, ch)
}

const fn c(ch: u8) -> char32_t {
    ch as char32_t
}

// @godot-symbol: is_ascii_upper_case(char32_t)
#[inline]
pub const fn is_ascii_upper_case(ch: char32_t) -> bool {
    ch >= c(b'A') && ch <= c(b'Z')
}

// @godot-symbol: is_ascii_lower_case(char32_t)
#[inline]
pub const fn is_ascii_lower_case(ch: char32_t) -> bool {
    ch >= c(b'a') && ch <= c(b'z')
}

// @godot-symbol: is_digit(char32_t)
#[inline]
pub const fn is_digit(ch: char32_t) -> bool {
    ch >= c(b'0') && ch <= c(b'9')
}

// @godot-symbol: is_hex_digit(char32_t)
#[inline]
pub const fn is_hex_digit(ch: char32_t) -> bool {
    is_digit(ch) || (ch >= c(b'a') && ch <= c(b'f')) || (ch >= c(b'A') && ch <= c(b'F'))
}

// @godot-symbol: is_binary_digit(char32_t)
#[inline]
pub const fn is_binary_digit(ch: char32_t) -> bool {
    ch == c(b'0') || ch == c(b'1')
}

// @godot-symbol: is_ascii_alphabet_char(char32_t)
#[inline]
pub const fn is_ascii_alphabet_char(ch: char32_t) -> bool {
    (ch >= c(b'a') && ch <= c(b'z')) || (ch >= c(b'A') && ch <= c(b'Z'))
}

// @godot-symbol: is_ascii_alphanumeric_char(char32_t)
#[inline]
pub const fn is_ascii_alphanumeric_char(ch: char32_t) -> bool {
    (ch >= c(b'a') && ch <= c(b'z'))
        || (ch >= c(b'A') && ch <= c(b'Z'))
        || (ch >= c(b'0') && ch <= c(b'9'))
}

// @godot-symbol: is_ascii_identifier_char(char32_t)
#[inline]
pub const fn is_ascii_identifier_char(ch: char32_t) -> bool {
    (ch >= c(b'a') && ch <= c(b'z'))
        || (ch >= c(b'A') && ch <= c(b'Z'))
        || (ch >= c(b'0') && ch <= c(b'9'))
        || ch == c(b'_')
}

// @godot-symbol: is_symbol(char32_t)
#[inline]
pub const fn is_symbol(ch: char32_t) -> bool {
    ch != c(b'_')
        && ((ch >= c(b'!') && ch <= c(b'/'))
            || (ch >= c(b':') && ch <= c(b'@'))
            || (ch >= c(b'[') && ch <= c(b'`'))
            || (ch >= c(b'{') && ch <= c(b'~'))
            || ch == c(b'\t')
            || ch == c(b' '))
}

// @godot-symbol: is_control(char32_t)
#[inline]
pub const fn is_control(ch: char32_t) -> bool {
    ch <= 0x001f || (ch >= 0x007f && ch <= 0x009f)
}

// @godot-symbol: is_whitespace(char32_t)
#[inline]
pub const fn is_whitespace(ch: char32_t) -> bool {
    ch == c(b' ')
        || ch == 0x00a0
        || ch == 0x1680
        || (ch >= 0x2000 && ch <= 0x200b)
        || ch == 0x202f
        || ch == 0x205f
        || ch == 0x3000
        || ch == 0x2028
        || ch == 0x2029
        || (ch >= 0x0009 && ch <= 0x000d)
        || ch == 0x0085
}

// @godot-symbol: is_linebreak(char32_t)
#[inline]
pub const fn is_linebreak(ch: char32_t) -> bool {
    (ch >= 0x000a && ch <= 0x000d) || ch == 0x0085 || ch == 0x2028 || ch == 0x2029
}

// @godot-symbol: is_punct(char32_t)
#[inline]
pub const fn is_punct(ch: char32_t) -> bool {
    (ch >= c(b' ') && ch <= c(b'/'))
        || (ch >= c(b':') && ch <= c(b'@'))
        || (ch >= c(b'[') && ch <= c(b'^'))
        || ch == c(b'`')
        || (ch >= c(b'{') && ch <= c(b'~'))
        || (ch >= 0x2000 && ch <= 0x206f)
        || (ch >= 0x3000 && ch <= 0x303f)
}

// @godot-symbol: is_underscore(char32_t)
#[inline]
pub const fn is_underscore(ch: char32_t) -> bool {
    ch == c(b'_')
}

// @godot-symbol: is_hyphen(char32_t)
#[inline]
pub const fn is_hyphen(ch: char32_t) -> bool {
    ch == c(b'-') || ch == 0x2010 || ch == 0x2011
}
