//! Parity tests for unit core/string/ustring, step (b): the base of `String`, `CharStringT`,
//! `CharProxy` and the C string utilities.
//!
//! Goldens: port/golden/core__string__ustring/, from the standalone C++ oracle
//! port/oracle/standalone/core__string__ustring.cpp, which compiles the real ustring.cpp and
//! which this file mirrors step for step (same inputs, same operations, same output tokens).
//! The C++ TEST_CASEs of tests/core/string/test_string.cpp are the `cpp_doctest_*` tests,
//! each after its test marker; those that call a function that waits (ADR-0019) carry a
//! wait marker instead.
//!
//! The oracle ran where `char` is signed (x86_64): the cases whose output depends on it (a
//! `char` converted to `char32_t` or printed) are compared only where `c_char` is signed,
//! as the C++ gives other values elsewhere.
// @godot-unit: core/string/ustring

use core::ffi::{CStr, c_char};
use gd_core::core_globals::CoreGlobals;
use gd_core::error::Error;
use gd_core::error::error_macros::{ErrorHandlerList, ErrorHandlerType, add_error_handler};
use gd_core::string::ustring::{
    _humanize_digits, Char16String, CharString, ETR, ETRN, FileNoCaseComparator,
    NaturalNoCaseComparator, NoCaseComparator, String, add_cstr_string, char16_t, cstr_chars,
    lower_case, str_compare, strlen_char16, strlen_char32, strlen_wchar, strnlen_char16,
    strnlen_char32, strnlen_wchar, wchar_t,
};
use gd_core::templates::sort_array::SORT_ARRAY_VALIDATE_ENABLED;
use gd_core::templates::span::Span;
use gd_core::templates::vector::Vector;
use gd_core::typedefs::{Compare, char32_t, is_zero_constructible};
use gd_parity::stream::{Out, Rng};
use gd_parity::{Value, as_bool, as_int, as_list, as_string, golden};
use std::ffi::CString;
use std::sync::Mutex;

const UNIT: &str = "core/string/ustring";

// --- errors -------------------------------------------------------------------------------

static ERRORS: Mutex<Vec<(std::thread::ThreadId, std::string::String)>> = Mutex::new(Vec::new());

#[allow(clippy::too_many_arguments)]
fn handler(
    _ud: *mut std::ffi::c_void,
    function: &str,
    _file: &str,
    _line: i32,
    error: &str,
    message: &str,
    ed: bool,
    t: ErrorHandlerType,
) {
    let rec = format!("{function}|{error}|{message}|{ed}|{}", t as i64);
    ERRORS
        .lock()
        .unwrap()
        .push((std::thread::current().id(), rec));
}

fn install() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        CoreGlobals::print_ready.store(true, std::sync::atomic::Ordering::Relaxed);
        let h = Box::leak(Box::new(ErrorHandlerList {
            errfunc: Some(handler),
            ..Default::default()
        }));
        // SAFETY: the handler entry is leaked, so it outlives its registration.
        unsafe { add_error_handler(h) };
    });
}

/// This thread's errors since the last call.
fn take_errors() -> Vec<std::string::String> {
    let me = std::thread::current().id();
    let mut log = ERRORS.lock().unwrap();
    let (mine, rest): (Vec<_>, Vec<_>) = log.drain(..).partition(|(t, _)| *t == me);
    *log = rest;
    mine.into_iter().map(|(_, e)| e).collect()
}

/// `[function, error, message, editor_notify, type]` records of a golden.
fn recs_of(v: &Value) -> Vec<std::string::String> {
    as_list(v)
        .iter()
        .map(|c| {
            let c = as_list(c);
            format!(
                "{}|{}|{}|{}|{}",
                as_string(&c[0]),
                as_string(&c[1]),
                as_string(&c[2]),
                as_bool(&c[3]),
                as_int(&c[4])
            )
        })
        .collect()
}

/// Whether `char` is signed here, as in the oracle build (x86_64).
fn char_is_signed() -> bool {
    c_char::MIN != 0
}

// --- inputs (the tables of the oracle) -----------------------------------------------------

/// Code point strings (built with `utf32_unchecked`).
fn pool() -> Vec<Vec<char32_t>> {
    vec![
        vec![],
        vec![0x61],
        vec![0x41],
        vec![0x62],
        vec![0x61, 0x62],
        vec![0x61, 0x62, 0x63],
        vec![0x61, 0x62, 0x64],
        vec![0x41, 0x42, 0x43],
        vec![0x61, 0x42, 0x63],
        vec![0x48, 0x65, 0x6c, 0x6c, 0x6f],
        vec![0x68, 0x65, 0x6c, 0x6c, 0x6f],
        vec![0x48, 0x45, 0x4c, 0x4c, 0x4f],
        vec![0x61, 0x62, 0xe9],
        vec![0xe9],
        vec![0xc9],
        vec![0xff],
        vec![0x80],
        vec![0x7f],
        vec![0x416],
        vec![0x436],
        vec![0x4e2d],
        vec![0x1f600],
        vec![0xfffd],
        vec![0xd7ff],
        vec![0xd800],
        vec![0xdfff],
        vec![0xe000],
        vec![0x10ffff],
        vec![0x110000],
        vec![0xffffffff],
        vec![0x80000000],
        vec![0x7fffffff],
        vec![0x61, 0, 0x62],
        vec![0x61, 0, 0x63],
        vec![0, 0x61],
        vec![0x61, 0],
        vec![
            0x61, 0x62, 0x63, 0x64, 0x65, 0x66, 0x67, 0x68, 0x69, 0x6a, 0x6b, 0x6c, 0x6d, 0x6e,
            0x6f, 0x70,
        ],
        vec![0x5f, 0x2e, 0x20, 0x7e],
        vec![0x7a, 0x5a],
        vec![0x1e9e],
        vec![0xdf],
        vec![0x130],
        vec![0x131],
    ]
}

/// Latin-1 C strings.
const CPOOL: &[&CStr] = &[
    c"",
    c"a",
    c"A",
    c"b",
    c"ab",
    c"abc",
    c"abd",
    c"ABC",
    c"aBc",
    c"Hello",
    c"hello",
    c"ab\xe9",
    c"\xe9",
    c"\xc9",
    c"\xff",
    c"\x80",
    c"\x7f",
    c"\x01",
    c"zZ",
    c"_. ~",
    c"abcdefghijklmnop",
];

/// Byte buffers with a length (NULs included).
const BYTES: &[&[u8]] = &[
    &[],
    &[0x61],
    &[0x61, 0, 0x62],
    &[0],
    &[0xff],
    &[0x80, 0x7f],
    &[0xe9, 0x61, 0, 0xe9],
    &[
        0x48, 0x65, 0x6c, 0x6c, 0x6f, 0x20, 0x57, 0x6f, 0x72, 0x6c, 0x64,
    ],
];

/// 32-bit C strings (`wchar_t` of this build, and `char32_t`), terminated inside the array.
const WIDE: &[&[u32]] = &[
    &[0],
    &[0x61, 0],
    &[0x61, 0x62, 0, 0x63, 0],
    &[0x7fffffff, 0],
    &[0x80000000, 0xffffffff, 0],
    &[0x1f600, 0xd800, 0],
    &[0x48, 0x65, 0x6c, 0x6c, 0x6f, 0],
];

/// 16-bit C strings, terminated inside the array.
const C16: &[&[char16_t]] = &[
    &[0],
    &[0x61, 0],
    &[0x61, 0x62, 0x63, 0],
    &[0xd800, 0xdc00, 0x61, 0],
    &[0xffff, 0],
    &[0x78, 0, 0x79, 0],
    &[0xe9, 0],
];

/// Random code points (random sequences).
const ALPHA: &[char32_t] = &[
    0x61, 0x62, 0x41, 0x42, 0x30, 0x5f, 0xe9, 0xc9, 0xff, 0x416, 0x436, 0x1f600, 0xd800, 0x110000,
    0xffffffff, 0,
];
/// Random bytes of C strings (no NUL).
const BALPHA: &[u8] = b"abAB0_\xe9\xc9\xff\x80\x01";

fn mk(cp: &[char32_t]) -> String {
    String::utf32_unchecked(Span::from_slice(cp))
}

/// A byte buffer as the C++ `const char *` sees it.
fn chars(b: &[u8]) -> &[c_char] {
    // SAFETY: `c_char` and `u8` have the same size and alignment.
    unsafe { core::slice::from_raw_parts(b.as_ptr().cast::<c_char>(), b.len()) }
}

fn wide(w: &[u32]) -> Vec<wchar_t> {
    // `wchar_t` is 32-bit outside Windows: the same values.
    #[allow(clippy::unnecessary_cast)]
    w.iter().map(|&c| c as wchar_t).collect()
}

// --- output helpers -----------------------------------------------------------------------

/// `size()`, then every character of the buffer (its terminating 0 included).
fn put_str(o: &mut Out, s: &String) {
    o.put(s.size());
    for i in 0..s.size() as usize {
        o.put(s.get_data_slice()[i]);
    }
}

fn put_cs(o: &mut Out, s: &CharString) {
    o.put(s.size());
    for i in 0..s.size() as usize {
        o.put(s.get_data_slice()[i] as i64);
    }
}

fn put_cs16(o: &mut Out, s: &Char16String) {
    o.put(s.size());
    for i in 0..s.size() as usize {
        o.put(s.get_data_slice()[i] as i64);
    }
}

fn rc<T>(c: &gd_core::templates::cowdata::CowData<T>) -> u64 {
    if c.ptr().is_null() { 0 } else { c.refcount() }
}

// --- cases --------------------------------------------------------------------------------

#[test]
fn layout_matches_cpp() {
    let g = golden(UNIT, "layout");
    let e = as_list(&g["value"]);
    let got: [i64; 12] = [
        size_of::<String>() as i64,
        size_of::<CharString>() as i64,
        size_of::<Char16String>() as i64,
        String::npos as i64,
        String::EMPTY.get_data_slice()[0] as i64,
        String::_replacement_char as i64,
        String::EMPTY.is_empty() as i64,
        String::EMPTY.size() as i64,
        <String as is_zero_constructible>::VALUE as i64,
        <CharString as is_zero_constructible>::VALUE as i64,
        <Char16String as is_zero_constructible>::VALUE as i64,
        size_of::<wchar_t>() as i64,
    ];
    // e[12] is MAX_DECIMALS, compared with the numbers (step d).
    let exp: Vec<i64> = e[..12]
        .iter()
        .map(|v| match v["t"].as_str() {
            Some("bool") => as_bool(v) as i64,
            _ => as_int(v),
        })
        .collect();
    assert_eq!(got.to_vec(), exp);
}

#[test]
fn base_matches_cpp() {
    install();
    take_errors();
    let mut o = Out::new(UNIT);
    let mut errors = 0;
    for cp in pool() {
        o.row(&cp);
        let s = mk(&cp);
        let c = &s;
        o.put(c.size());
        o.put(c.length());
        o.put(c.is_empty());
        o.put(c.hash());
        o.put(c.hash64());
        o.put(c.is_valid_string());
        for i in 0..=c.size() {
            o.put(c[i]);
        }
        o.put(c.get_data_slice()[0]);
        o.put(c.span().size());
        for i in -1..=c.length() {
            o.put(c.unicode_at(i));
        }
        let copy = s.clone();
        o.put(copy == s);
        o.put(copy.ptr() == s.ptr());
        errors += take_errors().len();
    }
    o.check("base", errors);
}

#[test]
fn compare_matches_cpp() {
    let mut o = Out::new(UNIT);
    let p = pool();
    for a in &p {
        for b in &p {
            o.row(&(a, b));
            let sa = mk(a);
            let sb = mk(b);
            o.put(sa == sb);
            o.put(sa != sb);
            o.put(sa < sb);
            o.put(sa <= sb);
            o.put(sa > sb);
            o.put(sa >= sb);
            o.put(sa.casecmp_to(&sb));
            o.put(sa.nocasecmp_to(&sb));
            o.put(sa == sb.span());
            o.put(sa.eq_char32(sb.get_data_slice()));
            o.put(sa.ne_char32(sb.get_data_slice()));
            o.put(sa.lt_char32(sb.get_data_slice()));
            o.put(NoCaseComparator.compare(&sa, &sb));
        }
    }
    o.check("compare", 0);
}

#[test]
fn compare_cstr_matches_cpp() {
    if !char_is_signed() {
        return; // `sa < c` converts the bytes 0x80-0xff of `c` as signed `char`s in the golden
    }
    let mut o = Out::new(UNIT);
    for a in pool() {
        for &c in CPOOL {
            o.row(&(&a, c));
            let sa = mk(&a);
            o.put(sa == c);
            o.put(sa != c);
            o.put(c == sa);
            o.put(c != sa);
            o.put(sa.lt_cstr(c));
        }
    }
    o.check("compare_cstr", 0);
}

#[test]
fn cstr_matches_cpp() {
    let mut o = Out::new(UNIT);
    let p = pool();
    for (k, &c) in CPOOL.iter().enumerate() {
        o.row(&c);
        let s = String::from_cstr(Some(c));
        put_str(&mut o, &s);
        let mut t = mk(&p[k % p.len()]);
        t.assign_cstr(Some(c));
        put_str(&mut o, &t);
    }
    let n = String::from_cstr(None);
    put_str(&mut o, &n);
    let mut m = String::from(c"abc");
    m.assign_cstr(None);
    put_str(&mut o, &m);
    o.check("cstr", 0);
}

#[test]
fn concat_matches_cpp() {
    let mut o = Out::new(UNIT);
    let p = pool();
    for a in &p {
        for b in &p {
            o.row(&(a, b));
            let sa = mk(a);
            let sb = mk(b);
            let r1 = &sa + &sb;
            put_str(&mut o, &r1);
            let mut r2 = sa.clone();
            r2 += &sb;
            put_str(&mut o, &r2);
            o.put(r2.ptr() == sb.ptr());
            put_str(&mut o, &sa);
        }
    }
    for a in &p {
        for &c in CPOOL {
            o.row(&(a, c));
            let sa = mk(a);
            put_str(&mut o, &(&sa + c));
            put_str(&mut o, &(c + &sa));
            let mut r = sa.clone();
            r += c;
            put_str(&mut o, &r);
        }
        o.row(&(a, "nullptr"));
        let sa = mk(a);
        put_str(&mut o, &sa.add_cstr(None));
        put_str(&mut o, &add_cstr_string(None, &sa));
        let mut r = sa.clone();
        r.add_assign_cstr(None);
        put_str(&mut o, &r);
    }
    o.check("concat", 0);
}

#[test]
fn hash_matches_cpp() {
    let mut o = Out::new(UNIT);
    for &c in CPOOL {
        o.row(&c);
        o.put(String::hash_cstr(c));
        o.put(CharString::from(c).hash());
    }
    for &b in BYTES {
        o.row(&b);
        o.put(String::hash_cstr_len(chars(b)));
    }
    for &w in WIDE {
        o.row(&w);
        let ww = wide(w);
        o.put(String::hash_wchar(&ww));
        o.put(String::hash_wchar_len(&ww));
        o.put(String::hash_char32(w));
        o.put(String::hash_char32_len(w));
    }
    o.check("hash", 0);
}

#[test]
fn c_strings_match_cpp() {
    if !char_is_signed() {
        return; // str_compare converts `char`s 0x80-0xff as signed in the golden
    }
    let mut o = Out::new(UNIT);
    for &a in C16 {
        o.row(&a);
        o.put(strlen_char16(a));
        for clip in 0..6 {
            o.put(strnlen_char16(a, clip));
        }
    }
    for &w in WIDE {
        o.row(&w);
        let ww = wide(w);
        o.put(strlen_char32(w));
        o.put(strlen_wchar(&ww));
        for clip in 0..6 {
            o.put(strnlen_char32(w, clip));
            o.put(strnlen_wchar(&ww, clip));
        }
    }
    for &ci in CPOOL {
        for &cj in CPOOL {
            o.row(&(ci, cj));
            o.put(str_compare(cstr_chars(ci), cstr_chars(cj)));
        }
    }
    for &w in WIDE {
        for &c in CPOOL {
            o.row(&(w, c));
            o.put(str_compare(w, cstr_chars(c)));
            o.put(str_compare(cstr_chars(c), w));
        }
        for &a in C16 {
            o.row(&(w, a));
            o.put(str_compare(a, w));
            o.put(str_compare(w, a));
        }
        for &v in WIDE {
            o.row(&(w, v));
            o.put(str_compare(w, v));
        }
    }
    for &a in C16 {
        for &b in C16 {
            o.row(&(a, b));
            o.put(str_compare(a, b));
        }
        for &c in CPOOL {
            o.row(&(a, c));
            o.put(str_compare(a, cstr_chars(c)));
        }
    }
    o.check("c_strings", 0);
}

#[test]
fn charstring_matches_cpp() {
    if !char_is_signed() {
        return; // the characters are printed as signed `char`s in the golden
    }
    let mut o = Out::new(UNIT);
    for &k in CPOOL {
        o.row(&k);
        let cs = CharString::from(k);
        let c = &cs;
        o.put(c.size());
        o.put(c.length());
        o.put(c.is_empty());
        o.put(c.hash());
        for i in 0..=c.size() {
            o.put(c[i] as i64);
        }
        o.put(c.get_data_slice()[0] as i64);
        o.put(c.span().size());
        let mut t = cs.clone();
        t += b'x' as c_char;
        t += 0xe9u8 as c_char;
        t += 0 as c_char;
        put_cs(&mut o, &t);
        put_cs(&mut o, &cs);
        o.put(t.hash());
    }
    for &ci in CPOOL {
        for &cj in CPOOL {
            o.row(&(ci, cj));
            let a = CharString::from(ci);
            let b = CharString::from(cj);
            o.put(a == b);
            o.put(a != b);
            o.put(a < b);
        }
    }
    let n = CharString::from_cstr(None);
    put_cs(&mut o, &n);
    let mut m = CharString::from(c"abc");
    m.assign_cstr(None);
    put_cs(&mut o, &m);
    let mut e = CharString::new();
    e.assign_cstr(Some(cstr_chars(c"xyz")));
    put_cs(&mut o, &e);
    // A string that starts with a NUL character, against the empty string.
    let mut z = CharString::new();
    z += 0 as c_char;
    let empty = CharString::new();
    put_cs(&mut o, &z);
    o.put(z < empty);
    o.put(empty < z);
    o.put(z == empty);
    for &a in C16 {
        o.row(&a);
        let s = Char16String::from_cstr(Some(a));
        put_cs16(&mut o, &s);
        let c = &s;
        o.put(c[c.size()] as i64);
        let mut t = s.clone();
        t += 0x263a;
        put_cs16(&mut o, &t);
        for &b in C16 {
            let u = Char16String::from_cstr(Some(b));
            o.put(s == u);
            o.put(s != u);
            o.put(s < u);
        }
    }
    o.check("charstring", 0);
}

#[test]
fn access_matches_cpp() {
    let mut o = Out::new(UNIT);
    for cp in pool() {
        o.row(&cp);
        let s = mk(&cp);
        for i in 0..s.length() {
            let mut t = s.clone();
            t.remove_at(i);
            put_str(&mut o, &t);
            put_str(&mut o, &s);
        }
        let mut t = s.clone();
        if t.length() > 0 {
            t.set(0, &('Z' as char32_t));
            o.put(t.get(0));
        }
        put_str(&mut o, &t);
        put_str(&mut o, &s);
        t.clear();
        put_str(&mut o, &t);
    }
    let mut r = String::new();
    o.put(r.resize_uninitialized(4) as i64);
    r.set(0, &('a' as char32_t));
    r.set(1, &('b' as char32_t));
    r.set(2, &('c' as char32_t));
    r.set(3, &0);
    put_str(&mut o, &r);
    o.put(r.resize_uninitialized(2) as i64);
    r.set(1, &0);
    put_str(&mut o, &r);
    o.put(r.resize_uninitialized(0) as i64);
    put_str(&mut o, &r);
    o.check("access", 0);
}

#[test]
fn proxy_matches_cpp() {
    if !char_is_signed() {
        return; // the CharString characters are printed as signed `char`s in the golden
    }
    let mut o = Out::new(UNIT);
    let mut a = String::from(c"Kugar Sane");
    a.proxy(0).set(&('S' as char32_t));
    a.proxy(6).set(&('C' as char32_t));
    put_str(&mut o, &a);
    o.put(a.proxy(1).get());
    let mut b = a.clone();
    b.proxy(0).assign(&a.proxy(6));
    put_str(&mut o, &a);
    put_str(&mut o, &b);
    let size = b.size();
    o.put(b.proxy(size).get());
    let p3 = b.proxy(3).as_ptr();
    // SAFETY: both point into the buffer of `b`.
    o.put(unsafe { p3.offset_from(b.ptr()) } as i64);
    {
        let p = b.proxy(2);
        let q = p.clone();
        q.set(&('Q' as char32_t));
        o.put(p.get());
        p.assign(&q);
        o.put(q.get());
    }
    put_str(&mut o, &b);
    let mut e = String::new();
    o.put(e.proxy(0).get());
    let mut cs = CharString::from(c"abc");
    cs.proxy(1).set(&(b'X' as c_char));
    let mut cs2 = cs.clone();
    cs2.proxy(0).assign(&cs.proxy(2));
    put_cs(&mut o, &cs);
    put_cs(&mut o, &cs2);
    let size = cs.size();
    o.put(cs.proxy(size).get() as i64);
    let p2 = cs.proxy(2).as_ptr();
    // SAFETY: both point into the buffer of `cs`.
    o.put(unsafe { p2.offset_from(cs.ptr()) } as i64);
    o.check("proxy", 0);
}

#[test]
fn error_messages_match_cpp() {
    install();
    take_errors();
    let g = golden(UNIT, "error_messages");
    let e = as_list(&g["value"]);
    let mut s = String::from(c"abc");
    let r0 = s.unicode_at(-1);
    let r1 = s.unicode_at(3);
    let em = String::new();
    let r2 = em.unicode_at(0);
    s.remove_at(5);
    s.set(-1, &('x' as char32_t));
    let r3 = s.resize_uninitialized(-1);
    let mut cs = CharString::from(c"abc");
    cs.set(4, &(b'x' as c_char));
    let r4 = cs.resize_uninitialized(-2);
    assert_eq!(
        [r0 as i64, r1 as i64, r2 as i64, r3 as i64, r4 as i64],
        [
            as_int(&e[0]),
            as_int(&e[1]),
            as_int(&e[2]),
            as_int(&e[3]),
            as_int(&e[4])
        ]
    );
    assert_eq!(take_errors(), recs_of(&e[5]));
    let _ = Error::Ok;
}

// --- random sequences on 4 String and 2 CharString handles ------------------------------

fn rnd_string(r: &mut Rng) -> String {
    let len = (r.next() % 7) as i32;
    let cp: Vec<char32_t> = (0..len)
        .map(|_| ALPHA[(r.next() % ALPHA.len() as u64) as usize])
        .collect();
    mk(&cp)
}

fn rnd_cstr(r: &mut Rng) -> CString {
    let len = (r.next() % 6) as i32;
    let bytes: Vec<u8> = (0..len)
        .map(|_| BALPHA[(r.next() % BALPHA.len() as u64) as usize])
        .collect();
    CString::new(bytes).unwrap()
}

fn random_op(
    o: &mut Out,
    h: &mut [String; 4],
    c: &mut [CharString; 2],
    r: &mut Rng,
    errors: &mut usize,
) {
    let op = (r.next() % 16) as i32;
    let x = (r.next() % 4) as usize;
    let y = (r.next() % 4) as usize;
    o.row(&(op, x, y));
    o.put(op);
    match op {
        0 => h[x] = rnd_string(r),
        1 => {
            let cs = rnd_cstr(r);
            h[x].assign_cstr(Some(&cs));
        }
        2 => {
            let t = h[y].clone();
            h[x].assign(&t);
        }
        3 => {
            // Through a copy, as in the oracle.
            let t = h[y].clone();
            h[x] += &t;
        }
        4 => {
            let res = &h[x] + &h[y];
            h[x] = res;
        }
        5 => {
            let cs = rnd_cstr(r);
            h[x] += cs.as_c_str();
        }
        6 => {
            let cs = rnd_cstr(r);
            let res = add_cstr_string(Some(&cs), &h[y]);
            h[x] = res;
        }
        7 => {
            let len = h[x].length();
            if len > 0 {
                let i = (r.next() % len as u64) as i32;
                let v = ALPHA[(r.next() % ALPHA.len() as u64) as usize];
                h[x].set(i, &v);
            }
        }
        8 => {
            let len = h[x].length();
            if len > 0 {
                h[x].remove_at((r.next() % len as u64) as i32);
            }
        }
        9 => {
            let len = h[x].length();
            if len > 0 {
                let i = (r.next() % len as u64) as i32;
                let j = if h[y].length() > 0 {
                    (r.next() % h[y].length() as u64) as i32
                } else {
                    h[y].size()
                };
                let v = h[y].proxy(j).get();
                h[x].proxy(i).set(&v);
            }
        }
        10 => h[x].clear(),
        11 => {
            o.put(h[x] == h[y]);
            o.put(h[x] < h[y]);
            o.put(h[x].casecmp_to(&h[y]));
            o.put(h[x].nocasecmp_to(&h[y]));
        }
        12 => {
            let cs = rnd_cstr(r);
            o.put(h[x] == cs.as_c_str());
            o.put(h[x].lt_cstr(&cs));
        }
        13 => {
            let cs = rnd_cstr(r);
            c[x % 2].assign_cstr(Some(cstr_chars(&cs)));
        }
        14 => {
            let b = BALPHA[(r.next() % BALPHA.len() as u64) as usize];
            c[x % 2] += b as c_char;
        }
        15 => {
            let t = c[y % 2].clone();
            c[x % 2].assign(&t);
            drop(t);
            o.put(c[0] == c[1]);
            o.put(c[0] < c[1]);
        }
        _ => unreachable!(),
    }
    for s in h.iter() {
        put_str(o, s);
        o.put(s.hash());
        o.put(rc(s._cowdata()));
        o.put(s._cowdata().capacity());
    }
    for s in c.iter() {
        put_cs(o, s);
        o.put(rc(s._cowdata()));
    }
    *errors += take_errors().len();
    o.put(*errors as i64);
}

#[test]
fn random_matches_cpp() {
    if !char_is_signed() {
        return; // CharString characters are printed as signed `char`s in the golden
    }
    install();
    take_errors();
    let mut o = Out::new(UNIT);
    let mut errors = 0;
    {
        let mut h: [String; 4] = Default::default();
        let mut c: [CharString; 2] = Default::default();
        let mut r = Rng(1203);
        for _ in 0..3000 {
            random_op(&mut o, &mut h, &mut c, &mut r, &mut errors);
        }
    }
    o.check("random", errors);
}

// --- C++ TEST_CASEs (tests/core/string/test_string.cpp) ----------------------------------

/// `u32scmp` of test_string.cpp: `*l - *r` at the first difference or NUL.
fn u32scmp(l: &[char32_t], r: &[char32_t]) -> i64 {
    let mut i = 0;
    loop {
        let (a, b) = (
            l.get(i).copied().unwrap_or(0),
            r.get(i).copied().unwrap_or(0),
        );
        if !(a == b && a != 0 && b != 0) {
            return a as i64 - b as i64;
        }
        i += 1;
    }
}

fn u32(text: &str) -> Vec<char32_t> {
    let mut v: Vec<char32_t> = text.chars().map(|c| c as char32_t).collect();
    v.push(0);
    v
}

// @godot-test: [String] Assign Latin-1 char string
#[test]
fn cpp_doctest_assign_latin1_char_string() {
    let s = String::from(c"Hello");
    assert!(u32scmp(s.get_data_slice(), &u32("Hello")) == 0);
}

// @godot-test: [String] Assign from Latin-1 char string (operator=)
#[test]
fn cpp_doctest_assign_from_latin1_char_string_operator_eq() {
    let s = String::from(c"Dolly");
    let t = &s;
    assert!(u32scmp(t.get_data_slice(), &u32("Dolly")) == 0);
}

// @godot-wait: [String] Assign from Latin-1 char string (copycon) -- core/variant/variant, core/string/print_string : String::latin1(Span("Sheep", 3)), whose span may hold a NUL character
// @godot-wait: [String] Assign from wchar_t string (operator=) -- core/variant/variant, core/string/print_string : String(const wchar_t *)
// @godot-wait: [String] Assign from wchar_t string (copycon) -- core/variant/variant, core/string/print_string : String(const wchar_t *)
// @godot-wait: [String] Assign from char32_t string (operator=) -- core/variant/variant, core/string/print_string : String(const char32_t *)
// @godot-wait: [String] Assign from char32_t string (copycon) -- core/variant/variant, core/string/print_string : String(const char32_t *)
// @godot-wait: [String] Comparisons (equal) -- core/variant/variant, core/string/print_string : s == L"Test Compare" (the wchar_t operator==)
// @godot-wait: [String] Comparisons (not equal) -- core/variant/variant, core/string/print_string : s != L"Coconut" (the wchar_t operator!=)
// @godot-wait: [String] Comparisons (operator <) -- core/variant/variant, core/string/print_string : s < L"Amber" (the wchar_t operator<)
// @godot-wait: [String] Concatenation -- core/variant/variant, core/string/print_string : s += ' ' and s + U"Nice" (the char32_t operators)

// @godot-test: [String] Testing size and length of string
#[test]
fn cpp_doctest_size_and_length() {
    // todo: expand this test to do more tests on size() as it is complicated under the hood.
    assert!(String::from(c"Mellon").size() == 7);
    assert!(String::from(c"Mellon1").size() == 8);

    // length works fine and is easier to test
    assert!(String::from(c"Mellon").length() == 6);
    assert!(String::from(c"Mellon1").length() == 7);
    assert!(String::from(c"Mellon2").length() == 7);
    assert!(String::from(c"Mellon3").length() == 7);
}

// @godot-test: [String] Testing for empty string
#[test]
fn cpp_doctest_empty_string() {
    assert!(!String::from(c"Mellon").is_empty());
    // do this more than once, to check for string corruption
    assert!(String::from(c"").is_empty());
    assert!(String::from(c"").is_empty());
    assert!(String::from(c"").is_empty());
}

// @godot-test: [String] Operator []
#[test]
fn cpp_doctest_operator_index() {
    let mut a = String::from(c"Kugar Sane");
    a.proxy(0).set(&('S' as char32_t));
    a.proxy(6).set(&('C' as char32_t));
    assert!(a == c"Sugar Cane");
    assert!(a.proxy(1).get() == 'u' as char32_t);
    assert!(a.unicode_at(1) == 'u' as char32_t);
}

// @godot-test: [String] Case compare function test
#[test]
fn cpp_doctest_case_compare() {
    let a = String::from(c"MoMoNgA");

    assert!(a.casecmp_to(&String::from(c"momonga")) != 0);
    assert!(a.nocasecmp_to(&String::from(c"momonga")) == 0);
}

// @godot-test: [String] hash
#[test]
fn cpp_doctest_hash() {
    let a = String::from(c"Test");
    let b = String::from(c"Test");
    let c = String::from(c"West");
    assert!(a.hash() == b.hash());
    assert!(a.hash() != c.hash());

    assert!(a.hash64() == b.hash64());
    assert!(a.hash64() != c.hash64());
}

// --- Rust-only behavior ----------------------------------------------------------------------

/// ADR-0026 §4: `From<&str>` holds the code points of the text (a leading U+FEFF is kept, as in
/// a C++ `U"..."` literal); `Display` writes them back as UTF-8, U+FFFD for an invalid one.
#[test]
fn from_str_and_display() {
    let s = String::from("h\u{e9}llo \u{1f600} \u{feff}x");
    assert_eq!(
        s.span().as_slice(),
        &[
            0x68, 0xe9, 0x6c, 0x6c, 0x6f, 0x20, 0x1f600, 0x20, 0xfeff, 0x78
        ]
    );
    assert_eq!(s.to_string(), "h\u{e9}llo \u{1f600} \u{feff}x");
    assert_eq!(
        format!("{s:?}"),
        format!("{:?}", "h\u{e9}llo \u{1f600} \u{feff}x")
    );
    let bom = String::from("\u{feff}");
    assert_eq!(bom.length(), 1);
    let bad = mk(&[0x61, 0xd800, 0x110000, 0x62]);
    assert_eq!(bad.to_string(), "a\u{fffd}\u{fffd}b");
    assert!(String::from("").is_empty());
    assert_eq!(String::from("").size(), 0);
}

#[test]
#[should_panic(expected = "a String cannot hold a NUL character")]
fn from_str_with_nul_panics() {
    let _ = String::from("a\0b");
}

/// ADR-0026 §3: a C string slice without a terminating `0` ends at the end of the slice, and
/// so does a buffer whose terminating `0` a caller overwrote (the C++ reads past it).
#[test]
fn bounded_c_strings() {
    assert_eq!(strlen_char32(&[0x61, 0x62]), 2);
    assert_eq!(strnlen_char16(&[0x61, 0x62], 5), 2);
    assert_eq!(
        str_compare::<char32_t, char32_t>(&[0x61], &[0x61, 0x62]),
        -0x62
    );
    assert_eq!(
        String::hash_char32(&[0x61]),
        String::hash_char32(&[0x61, 0])
    );
    let s = String::from(c"ab");
    assert!(s.eq_char32(&[0x61, 0x62]));
    assert!(!s.lt_char32(&[0x61, 0x62]));
    let cs = CharString::from_cstr(Some(&[b'a' as c_char, b'b' as c_char]));
    assert_eq!(cs.size(), 3);
    assert_eq!(cs.get_data_slice(), &[b'a' as c_char, b'b' as c_char, 0]);

    let mut t = String::from(c"ab");
    t.set(2, &(b'c' as char32_t));
    assert_eq!(t.hash(), String::from(c"abc").hash());
    let mut u = CharString::from(c"ab");
    u.set(2, &(b'c' as c_char));
    assert_eq!(u.hash(), CharString::from(c"abc").hash());
}

// --- ADR-0024: a write after a failed resize ------------------------------------------------

const CHILD_ENV: &str = "GD_USTRING_CHILD";

/// Lowers this process's address space limit to its current size plus `headroom` bytes, so
/// that a larger allocation fails (malloc returns null, as when memory is exhausted).
#[cfg(target_os = "linux")]
fn limit_address_space(headroom: u64) {
    let status = std::fs::read_to_string("/proc/self/status").unwrap();
    let vm_kb: u64 = status
        .lines()
        .find(|l| l.starts_with("VmSize:"))
        .unwrap()
        .split_whitespace()
        .nth(1)
        .unwrap()
        .parse()
        .unwrap();
    let limit = vm_kb * 1024 + headroom;
    unsafe extern "C" {
        fn setrlimit(resource: i32, rlim: *const [u64; 2]) -> i32;
    }
    const RLIMIT_AS: i32 = 9;
    // SAFETY: `struct rlimit { rlim_t rlim_cur, rlim_max; }` with a 64-bit `rlim_t`.
    let r = unsafe { setrlimit(RLIMIT_AS, &[limit, limit]) };
    assert_eq!(r, 0, "setrlimit");
}

/// Child side of `write_after_failed_resize_panics` (a no-op test in the normal run).
#[cfg(target_os = "linux")]
#[test]
fn child_write_after_failed_resize() {
    if std::env::var_os(CHILD_ENV).is_none() {
        return;
    }
    install();
    let big = CString::new(vec![b'a'; 64 << 20]).unwrap();
    limit_address_space(64 << 20);
    // `String(const char *)` needs 4 bytes per character: 256 MiB, more than the limit.
    let _s = String::from_cstr(Some(&big));
    println!("RETURNED");
}

/// ADR-0024 (module notes of ustring.rs): when `resize_uninitialized` fails, which only an
/// allocation failure does (CowData reports it first), the C++ still writes the characters
/// (here through the null `ptrw()` of an empty string: undefined behavior); the Rust writes
/// through a bounds-checked slice and panics.
#[cfg(target_os = "linux")]
#[test]
fn write_after_failed_resize_panics() {
    let out = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "child_write_after_failed_resize",
            "--nocapture",
            "--test-threads=1",
        ])
        .env(CHILD_ENV, "1")
        .output()
        .unwrap();
    let stdout = std::string::String::from_utf8_lossy(&out.stdout);
    let stderr = std::string::String::from_utf8_lossy(&out.stderr);
    assert!(
        !stdout.contains("RETURNED"),
        "must not return:\n{stdout}\n{stderr}"
    );
    // Memory then CowData report the allocation failure, then the write panics.
    let at = |text: &str| {
        stderr
            .find(text)
            .unwrap_or_else(|| panic!("missing {text:?} in:\n{stderr}"))
    };
    let memory = at("ERROR: Parameter \"mem\" is null.\n   at: alloc_static (");
    let cowdata = at("ERROR: Parameter \"mem_new\" is null.\n   at: _alloc_exact (");
    let panic = at("index out of bounds: the len is 0 but the index is 67108864");
    assert!(memory < cowdata && cowdata < panic, "order:\n{stderr}");
}

// --- step (c): search -------------------------------------------------------------------------

/// Strings to search in and to search for (code points).
fn spool() -> Vec<Vec<char32_t>> {
    vec![
        vec![],
        vec![0x61],
        vec![0x41],
        vec![0x61, 0x62],
        vec![0x61, 0x42],
        vec![0x62, 0x61],
        vec![0x61, 0x62, 0x61, 0x62],
        vec![0x61, 0x62, 0x61, 0x62, 0x61, 0x62],
        vec![0x61, 0x62, 0x63, 0x61, 0x62, 0x63],
        vec![0x61, 0x61, 0x61],
        vec![0x41, 0x61, 0x41],
        vec![
            0x68, 0x65, 0x6c, 0x6c, 0x6f, 0x20, 0x77, 0x6f, 0x72, 0x6c, 0x64,
        ],
        vec![
            0x48, 0x65, 0x6c, 0x6c, 0x6f, 0x20, 0x57, 0x6f, 0x72, 0x6c, 0x64,
        ],
        vec![0x6c, 0x6f],
        vec![0x68, 0xe9, 0x6c, 0x6c, 0x6f],
        vec![0x48, 0xc9, 0x4c, 0x4c, 0x4f],
        vec![0xe9],
        vec![0x436],
        vec![0x416],
        vec![0x61, 0, 0x62],
        vec![0, 0x62],
        vec![0x1f600, 0x61, 0x1f600],
        vec![0x78, 0x2e, 0x79],
        vec![0x22, 0x61, 0x22],
        vec![0x27, 0x27],
        vec![0x22],
    ]
}

/// Latin-1 C strings to search for.
const SCPOOL: &[&CStr] = &[
    c"", c"a", c"A", c"b", c"ab", c"AB", c"ba", c"aba", c"l", c"lo", c"LO", c"o w", c"\xe9",
    c"\xe9l", c"\xc9", c"xyz", c"\"",
];

const FROMS: &[i32] = &[
    i32::MIN,
    -100,
    -6,
    -3,
    -2,
    -1,
    0,
    1,
    2,
    3,
    5,
    6,
    100,
    i32::MAX,
];

const SCHARS: &[char32_t] = &[0x61, 0x41, 0x62, 0x6c, 0xe9, 0x416, 0x1f600, 0, 0xffffffe9];

/// Wildcard patterns.
fn patterns() -> Vec<Vec<char32_t>> {
    vec![
        vec![],
        vec![0x2a],
        vec![0x3f],
        vec![0x61, 0x2a],
        vec![0x2a, 0x62],
        vec![0x61, 0x3f, 0x62],
        vec![0x2a, 0x2e, 0x2a],
        vec![0x68, 0x2a, 0x64],
        vec![0x48, 0x2a, 0x44],
        vec![0x3f, 0x65, 0x6c, 0x6c, 0x6f, 0x2a],
        vec![0x2a, 0x2a, 0x61],
        vec![0x78, 0x3f, 0x79],
        vec![0x61, 0x62, 0x61, 0x62],
        vec![0x2a, 0xc9, 0x2a],
    ]
}

const BOUNDS: &[i32] = &[i32::MIN, -1, 0, 1, 2, 3, 4, 6, 11, 100, i32::MAX];

#[test]
fn search_matches_cpp() {
    if !char_is_signed() {
        return; // a one-character C string is searched as a sign-extended `char` in the golden
    }
    let mut o = Out::new(UNIT);
    let sp = spool();
    for a in &sp {
        let sa = mk(a);
        for b in &sp {
            let sb = mk(b);
            for &from in FROMS {
                o.row(&(a, b, from));
                o.put(sa.find(&sb, from));
                o.put(sa.findn(&sb, from));
                o.put(sa.rfind(&sb, from));
                o.put(sa.rfindn(&sb, from));
            }
        }
        for &k in SCPOOL {
            for &from in FROMS {
                o.row(&(a, k, from));
                o.put(sa.find_cstr(k, from));
                o.put(sa.findn_cstr(k, from));
                o.put(sa.rfind_cstr(k, from));
                o.put(sa.rfindn_cstr(k, from));
            }
        }
        for &c in SCHARS {
            for &from in FROMS {
                o.row(&(a, c, from));
                o.put(sa.find_char(c, from));
                o.put(sa.rfind_char(c, from));
            }
        }
    }
    o.check("search", 0);
}

#[test]
fn predicates_match_cpp() {
    if !char_is_signed() {
        return; // the `char`s of the C strings compare sign-extended in the golden
    }
    let mut o = Out::new(UNIT);
    let sp = spool();
    let pats = patterns();
    for a in &sp {
        let sa = mk(a);
        for b in &sp {
            o.row(&(a, b));
            let sb = mk(b);
            o.put(sa.begins_with(&sb));
            o.put(sa.ends_with(&sb));
            o.put(sa.is_enclosed_in(&sb));
            o.put(sa.is_subsequence_of(&sb));
            o.put(sa.is_subsequence_ofn(&sb));
            o.put(sa.contains(&sb));
            o.put(sa.containsn(&sb));
            o.put(sa.similarity(&sb));
        }
        for &k in SCPOOL {
            o.row(&(a, k));
            o.put(sa.begins_with_cstr(Some(k)));
            o.put(sa.ends_with_cstr(Some(k)));
            o.put(sa.contains_cstr(k));
            o.put(sa.containsn_cstr(k));
        }
        o.row(&(a, "nullptr"));
        o.put(sa.begins_with_cstr(None));
        o.put(sa.ends_with_cstr(None));
        for &c in SCHARS {
            o.put(sa.contains_char(c));
        }
        o.put(sa.is_quoted());
        o.put(sa.is_lowercase());
        for p in &pats {
            o.row(&(a, p));
            let spat = mk(p);
            o.put(sa.r#match(&spat));
            o.put(sa.matchn(&spat));
        }
        o.row(&(a, "bigrams"));
        let bg: Vector<String> = sa.bigrams();
        o.put(bg.size());
        for i in 0..bg.size() {
            put_str(&mut o, &bg[i]);
        }
    }
    for cp in pool() {
        o.row(&cp);
        o.put(mk(&cp).is_lowercase());
    }
    o.check("predicates", 0);
}

#[test]
fn count_matches_cpp() {
    if !char_is_signed() {
        return; // a one-character C string is searched as a sign-extended `char` in the golden
    }
    let mut o = Out::new(UNIT);
    let sp = spool();
    for a in &sp {
        let sa = mk(a);
        for &from in BOUNDS {
            for &to in BOUNDS {
                for b in &sp {
                    o.row(&(a, from, to, b));
                    let sb = mk(b);
                    o.put(sa.count(&sb, from, to));
                    o.put(sa.countn(&sb, from, to));
                }
                for &k in SCPOOL {
                    o.row(&(a, from, to, k));
                    o.put(sa.count_cstr(k, from, to));
                    o.put(sa.countn_cstr(k, from, to));
                }
            }
        }
    }
    o.check("count", 0);
}

#[test]
fn substr_matches_cpp() {
    let mut o = Out::new(UNIT);
    for a in spool() {
        let sa = mk(&a);
        for &from in FROMS {
            for &chars in FROMS {
                // `p_from + p_chars` past INT_MAX: see `substr_past_int_max_panics`.
                if from > 0 && from < sa.length() && chars > i32::MAX - from {
                    continue;
                }
                o.row(&(&a, from, chars));
                let r = sa.substr(from, chars);
                put_str(&mut o, &r);
                o.put(r.ptr() == sa.ptr());
            }
        }
    }
    o.check("substr", 0);
}

/// ADR-0024 (doc of `String::substr`): `p_from + p_chars` wraps past `INT_MAX`, so the C++
/// keeps `p_chars` and copies from past the end of the buffer (measured: a segmentation
/// fault); the Rust panics on the bounds of the slice.
#[test]
#[should_panic(expected = "range end index 2147483651 out of range for slice of length 5")]
fn substr_past_int_max_panics() {
    let _ = String::from(c"Hello").substr(4, i32::MAX);
}

#[test]
fn findmk_matches_cpp() {
    let mut o = Out::new(UNIT);
    let sp = spool();
    let n = sp.len();
    let mut key_sets: Vec<Vector<String>> = vec![Vector::new()];
    for i in 0..n {
        let mut keys = Vector::new();
        keys.push_back(mk(&sp[i]));
        keys.push_back(mk(&sp[(i * 7 + 3) % n]));
        keys.push_back(mk(&sp[(i * 5 + 1) % n]));
        key_sets.push(keys);
    }
    for a in &sp {
        let sa = mk(a);
        for (ks, keys) in key_sets.iter().enumerate() {
            for &from in FROMS {
                o.row(&(a, ks, from));
                let mut key = -7;
                o.put(sa.findmk(keys, from, Some(&mut key)));
                o.put(key);
                o.put(sa.findmk(keys, from, None));
            }
        }
    }
    o.check("findmk", 0);
}

// --- C++ TEST_CASEs of step (c) --------------------------------------------------------------

// @godot-test: [String] Contains
#[test]
fn cpp_doctest_contains() {
    let s = String::from(c"C:\\Godot\\project\\string_test.tscn");
    assert!(s.contains_cstr(c":\\"));
    assert!(s.contains_cstr(c"Godot"));
    assert!(s.contains(&String::from(c"project\\string_test")));
    assert!(s.contains(&String::from(c"\\string_test.tscn")));

    assert!(!s.contains_cstr(c"://"));
    assert!(!s.contains_cstr(c"Godoh"));
    assert!(!s.contains(&String::from(c"project\\string test")));
    assert!(!s.contains(&String::from(c"\\char_test.tscn")));
}

// @godot-test: [String] Contains case insensitive
#[test]
fn cpp_doctest_contains_case_insensitive() {
    let s = String::from(c"C:\\Godot\\project\\string_test.tscn");
    assert!(s.containsn_cstr(c"Godot"));
    assert!(s.containsn_cstr(c"godot"));
    assert!(s.containsn(&String::from(c"Project\\string_test")));
    assert!(s.containsn(&String::from(c"\\string_Test.tscn")));

    assert!(!s.containsn_cstr(c"Godoh"));
    assert!(!s.containsn_cstr(c"godoh"));
    assert!(!s.containsn(&String::from(c"project\\string test")));
    assert!(!s.containsn(&String::from(c"\\char_test.tscn")));
}

// @godot-test: [String] Substr
#[test]
fn cpp_doctest_substr() {
    let s = String::from(c"Killer Baby");
    assert!(s.substr(3, 4) == c"ler ");
    assert!(s.substr(3, -1) == c"ler Baby");
}

// @godot-wait: [String] Find -- core/variant/variant, core/string/print_string : MULTICHECK_STRING_EQ also searches U"..." and L"..." strings (String(const char32_t *), String(const wchar_t *))
// @godot-wait: [String] Find case insensitive -- core/variant/variant, core/string/print_string : MULTICHECK_STRING_EQ also searches U"..." and L"..." strings (String(const char32_t *), String(const wchar_t *))

// @godot-test: [String] Find character
#[test]
fn cpp_doctest_find_character() {
    let s = String::from(c"racecar");
    assert_eq!(s.find_char('r' as char32_t, 0), 0);
    assert_eq!(s.find_char('r' as char32_t, 1), 6);
    assert_eq!(s.find_char('e' as char32_t, 0), 3);
    assert_eq!(s.find_char('e' as char32_t, 4), -1);

    assert_eq!(s.rfind_char('r' as char32_t, -1), 6);
    assert_eq!(s.rfind_char('r' as char32_t, 5), 0);
    assert_eq!(s.rfind_char('e' as char32_t, -1), 3);
    assert_eq!(s.rfind_char('e' as char32_t, 2), -1);
}

// @godot-test: [String] Find MK
#[test]
fn cpp_doctest_find_mk() {
    let mut keys = Vector::<String>::new();
    keys.push_back(String::from(c"sty"));
    keys.push_back(String::from(c"tty"));
    keys.push_back(String::from(c"man"));

    let s = String::from(c"Pretty Woman");
    let mut key = 0;

    assert!(s.findmk(&keys, 0, Some(&mut key)) == 3);
    assert!(key == 1);

    assert!(s.findmk(&keys, 5, Some(&mut key)) == 9);
    assert!(key == 2);

    assert!(s.findmk(&keys, -1, Some(&mut key)) == -1);
    assert!(s.findmk(&keys, 1000, Some(&mut key)) == -1);
}

// @godot-wait: [String] Begins with -- core/variant/variant, core/string/print_string : MULTICHECK_STRING_EQ also passes U"..." and L"..." strings (String(const char32_t *), String(const wchar_t *))
// @godot-wait: [String] Ends with -- core/variant/variant, core/string/print_string : MULTICHECK_STRING_EQ also passes U"..." and L"..." strings (String(const char32_t *), String(const wchar_t *))

// @godot-test: [String] is_subsequence_of
#[test]
fn cpp_doctest_is_subsequence_of() {
    let a = String::from(c"is subsequence of");
    assert!(String::from(c"sub").is_subsequence_of(&a));
    assert!(!String::from(c"Sub").is_subsequence_of(&a));
    assert!(String::from(c"Sub").is_subsequence_ofn(&a));
}

// @godot-test: [String] is_lowercase
#[test]
fn cpp_doctest_is_lowercase() {
    assert!(String::from(c"abcd1234 !@#$%^&*()_-=+,.<>/\\|[]{};':\"`~").is_lowercase());
    assert!(String::from(c"").is_lowercase());
    assert!(!String::from(c"abc_ABC").is_lowercase());
}

// @godot-test: [String] match
#[test]
fn cpp_doctest_match() {
    assert!(String::from(c"img1.png").r#match(&String::from(c"*.png")));
    assert!(!String::from(c"img1.jpeg").r#match(&String::from(c"*.png")));
    assert!(!String::from(c"img1.Png").r#match(&String::from(c"*.png")));
    assert!(String::from(c"img1.Png").matchn(&String::from(c"*.png")));
}

// @godot-wait: [String] Count and countn functionality -- core/variant/variant, core/string/print_string : MULTICHECK_STRING_EQ also counts U"..." and L"..." strings (String(const char32_t *), String(const wchar_t *))

// @godot-test: [String] Bigrams
#[test]
fn cpp_doctest_bigrams() {
    let s = String::from(c"abcd");
    let bigr = s.bigrams();

    assert!(bigr.size() == 3);
    assert!(bigr[0] == c"ab");
    assert!(bigr[1] == c"bc");
    assert!(bigr[2] == c"cd");
}

// @godot-test: [String] Similarity
#[test]
fn cpp_doctest_similarity() {
    let a = String::from(c"Test");
    let b = String::from(c"West");
    let c = String::from(c"Toad");
    assert!(a.similarity(&b) > a.similarity(&c));
}

// --- step (c): edition ------------------------------------------------------------------------

/// Replacement strings (code points) and C strings.
fn with() -> Vec<Vec<char32_t>> {
    vec![
        vec![],
        vec![0x78],
        vec![0x58, 0x59, 0x5a],
        vec![0xe9, 0x1f600],
    ]
}
const WITH_C: &[&CStr] = &[c"", c"x", c"XYZ", c"\xe9"];
const WITH_CHARS: &[char32_t] = &[0x78, 0xe9, 0x1f600, 0];
const REPEATS: &[i32] = &[i32::MIN, -1, 0, 1, 2, 3, 5, 7];
const PADS: &[i32] = &[i32::MIN + 1000, -1, 0, 3, 5, 8, 12, 20];

/// Multi-line and whitespace strings (indent, dedent, strip_edges).
fn lines() -> Vec<Vec<char32_t>> {
    vec![
        vec![],
        vec![0x0a],
        vec![0x61, 0x0a, 0x62],
        vec![0x20, 0x20, 0x61, 0x0a, 0x20, 0x20, 0x62],
        vec![
            0x20, 0x20, 0x61, 0x0a, 0x20, 0x20, 0x20, 0x20, 0x62, 0x0a, 0x20, 0x20, 0x63,
        ],
        vec![0x09, 0x61, 0x0a, 0x09, 0x62, 0x0a],
        vec![0x20, 0x20, 0x61, 0x0a, 0x0a, 0x20, 0x20, 0x62],
        vec![0x0a, 0x20, 0x20, 0x78, 0x0a],
        vec![0x20, 0x20, 0x61, 0x0a, 0x20, 0x62],
        vec![0x20, 0x0a, 0x20, 0x20, 0x61],
        vec![0x20, 0x61, 0x20],
        vec![0x09, 0x0a, 0x61, 0x20, 0x62, 0x0d, 0x0a],
        vec![0x20, 0x20, 0x20],
        vec![0x01, 0x61, 0x1f],
        vec![0x20, 0x7f, 0x20],
        vec![0x20, 0xa0, 0x61, 0x3000],
    ]
}
fn prefixes() -> Vec<Vec<char32_t>> {
    vec![vec![], vec![0x09], vec![0x3e, 0x20], vec![0x1f600]]
}

fn put_edit_common(o: &mut Out, sa: &String, errors: &mut usize) {
    let sp = spool();
    let wi = with();
    for &at in FROMS {
        put_str(o, &sa.insert(at, &mk(&wi[2])));
    }
    put_str(o, &sa.insert(1, &String::new()));
    for &c in SCHARS {
        put_str(o, &sa.remove_char(c));
    }
    for b in &sp {
        o.row(&(sa, b));
        let sb = mk(b);
        put_str(o, &sa.remove_chars(&sb));
        put_str(o, &sa.lstrip(&sb));
        put_str(o, &sa.rstrip(&sb));
        put_str(o, &sa.trim_prefix(&sb));
        put_str(o, &sa.trim_suffix(&sb));
        for w in &wi {
            put_str(o, &sa.replace_first(&sb, &mk(w)));
        }
        for &w in WITH_CHARS {
            put_str(o, &sa.replace_chars(&sb, w));
        }
    }
    for &k in SCPOOL {
        o.row(&(sa, k));
        put_str(o, &sa.remove_chars_cstr(k));
        put_str(o, &sa.trim_prefix_cstr(Some(k)));
        put_str(o, &sa.trim_suffix_cstr(Some(k)));
        for &w in WITH_C {
            put_str(o, &sa.replace_first_cstr(k, w));
        }
        for &w in WITH_CHARS {
            put_str(o, &sa.replace_chars_cstr(k, w));
        }
    }
    o.row(&(sa, "nullptr"));
    put_str(o, &sa.trim_prefix_cstr(None));
    put_str(o, &sa.trim_suffix_cstr(None));
    for &k in SCHARS {
        for &w in WITH_CHARS {
            put_str(o, &sa.replace_char(k, w));
        }
    }
    for &n in REPEATS {
        put_str(o, &sa.repeat(n));
    }
    put_str(o, &sa.reverse());
    for &n in FROMS {
        put_str(o, &sa.left(n));
        put_str(o, &sa.right(n));
    }
    for &n in PADS {
        for w in &wi {
            put_str(o, &sa.lpad(n, &mk(w)));
            put_str(o, &sa.rpad(n, &mk(w)));
        }
    }
    for q in &wi {
        put_str(o, &sa.quote(&mk(q)));
    }
    put_str(o, &sa.quote(&String::from(c"\"")));
    put_str(o, &sa.unquote());
    for l in [false, true] {
        for r in [false, true] {
            put_str(o, &sa.strip_edges(l, r));
        }
    }
    for p in prefixes() {
        put_str(o, &sa.indent(&mk(&p)));
    }
    put_str(o, &sa.dedent());
    *errors += take_errors().len();
    o.put(*errors as i64);
}

#[test]
fn edit_matches_cpp() {
    if !char_is_signed() {
        return; // the `char`s of the C strings convert sign-extended in the golden
    }
    install();
    take_errors();
    let mut o = Out::new(UNIT);
    let mut errors = 0;
    for a in spool() {
        put_edit_common(&mut o, &mk(&a), &mut errors);
    }
    for a in lines() {
        put_edit_common(&mut o, &mk(&a), &mut errors);
    }
    o.check("edit", errors);
}

#[test]
fn edit_errors_match_cpp() {
    install();
    take_errors();
    let g = golden(UNIT, "edit_errors");
    let e = as_list(&g["value"]);
    let s = String::from(c"abc");
    let r0 = s.replace_char('a' as char32_t, 0);
    let r1 = s.replace_chars(&String::from(c"ab"), 0);
    let r2 = s.replace_chars_cstr(c"ab", 0);
    let r3 = s.repeat(-1);
    assert_eq!(r0.to_string(), as_string(&e[0]));
    assert_eq!(r1.to_string(), as_string(&e[1]));
    assert_eq!(r2.to_string(), as_string(&e[2]));
    assert_eq!(r3.size() as i64, as_int(&e[3]));
    assert_eq!(take_errors(), recs_of(&e[4]));
}

/// ADR-0024 (doc of `String::repeat`): `p_count * length() + 1` wraps past `INT_MAX`, so the
/// resize fails with CowData's error and the C++ copies past the buffer (measured: a crash);
/// the Rust reports the same error, then panics on the bounds of the slice.
#[test]
#[should_panic(expected = "dest is out of bounds")]
fn repeat_past_int_max_panics() {
    let _ = String::from(c"ab").repeat(1 << 30);
}

// --- C++ TEST_CASEs of step (c), edition ---------------------------------------------------

// @godot-test: [String] Insertion
#[test]
fn cpp_doctest_insertion() {
    let mut s = String::from(c"Who is Frederic?");
    s = s.insert(s.find_cstr(c"?", 0), &String::from(c" Chopin"));
    assert!(s == c"Who is Frederic Chopin?");

    s = String::from(c"foobar");
    assert!(s.insert(0, &String::from(c"X")) == c"Xfoobar");
    assert!(s.insert(-100, &String::from(c"X")) == c"foobar");
    assert!(s.insert(6, &String::from(c"X")) == c"foobarX");
    assert!(s.insert(100, &String::from(c"X")) == c"foobarX");
    assert!(s.insert(2, &String::from(c"")) == c"foobar");

    s = String::from(c"");
    assert!(s.insert(0, &String::from(c"abc")) == c"abc");
    assert!(s.insert(100, &String::from(c"abc")) == c"abc");
    assert!(s.insert(-100, &String::from(c"abc")) == c"");
    assert!(s.insert(0, &String::from(c"")) == c"");
}

// @godot-wait: [String] Erasing -- core/variant/variant : String::erase (vformat in its error messages)

// @godot-test: [String] remove_char
#[test]
fn cpp_doctest_remove_char() {
    let s = String::from(c"Banana");
    assert!(s.remove_char('a' as char32_t) == c"Bnn");
    assert!(s.remove_char(0) == c"Banana");
    assert!(s.remove_char('x' as char32_t) == c"Banana");
}

// @godot-test: [String] remove_chars
#[test]
fn cpp_doctest_remove_chars() {
    let s = String::from(c"Banana");
    assert!(s.remove_chars_cstr(c"Ba") == c"nn");
    assert!(s.remove_chars(&String::from(c"Ba")) == c"nn");
    assert!(s.remove_chars_cstr(c"") == c"Banana");
    assert!(s.remove_chars(&String::new()) == c"Banana");
    assert!(s.remove_chars_cstr(c"xy") == c"Banana");
    assert!(s.remove_chars(&String::from(c"xy")) == c"Banana");
}

// @godot-test: [String] replace_char
#[test]
fn cpp_doctest_replace_char() {
    use std::sync::atomic::Ordering;
    let s = String::from(c"Banana");
    assert!(s.replace_char('n' as char32_t, 'x' as char32_t) == c"Baxaxa");
    assert!(s.replace_char(0, 'x' as char32_t) == c"Banana");
    CoreGlobals::print_error_enabled.store(false, Ordering::Relaxed); // ERR_PRINT_OFF
    assert!(s.replace_char('n' as char32_t, 0) == c"Banana");
    CoreGlobals::print_error_enabled.store(true, Ordering::Relaxed); // ERR_PRINT_ON
}

// @godot-test: [String] replace_chars
#[test]
fn cpp_doctest_replace_chars() {
    use std::sync::atomic::Ordering;
    let s = String::from(c"Banana");
    assert!(s.replace_chars(&String::from(c"Bn"), 'x' as char32_t) == c"xaxaxa");
    assert!(s.replace_chars_cstr(c"Bn", 'x' as char32_t) == c"xaxaxa");
    assert!(s.replace_chars(&String::new(), 'x' as char32_t) == c"Banana");
    assert!(s.replace_chars_cstr(c"", 'x' as char32_t) == c"Banana");
    CoreGlobals::print_error_enabled.store(false, Ordering::Relaxed); // ERR_PRINT_OFF
    assert!(s.replace_chars(&String::from(c"Bn"), 0) == c"Banana");
    assert!(s.replace_chars_cstr(c"Bn", 0) == c"Banana");
    CoreGlobals::print_error_enabled.store(true, Ordering::Relaxed); // ERR_PRINT_ON
}

// @godot-wait: [String] Find and replace -- core/variant/variant, core/string/print_string : MULTICHECK_STRING_STRING_EQ also passes U"..." and L"..." strings (String(const char32_t *), String(const wchar_t *))
// @godot-wait: [String] lstrip and rstrip -- core/variant/variant, core/string/print_string : String::utf8("¿") (append_utf8 reports invalid UTF-8 through print_unicode_error)
// @godot-wait: [String] Strip escapes -- core/variant/variant, core/string/print_string : String::strip_escapes (append_utf32 of each kept character)

// @godot-test: [String] Strip edges
#[test]
fn cpp_doctest_strip_edges() {
    let s = String::from(c"\t Test Test   ");
    assert!(s.strip_edges(true, false) == c"Test Test   ");
    assert!(s.strip_edges(false, true) == c"\t Test Test");
    assert!(s.strip_edges(true, true) == c"Test Test");
}

// @godot-wait: [String] Trim -- core/variant/variant, core/string/print_string : MULTICHECK_STRING_EQ also passes U"..." and L"..." strings (String(const char32_t *), String(const wchar_t *))

// @godot-test: [String] Right/Left
#[test]
fn cpp_doctest_right_left() {
    let s = String::from(c"aaaTestbbb");
    //                ^
    assert!(s.right(6) == c"estbbb");
    assert!(s.right(-6) == c"tbbb");
    assert!(s.left(6) == c"aaaTes");
    assert!(s.left(-6) == c"aaaT");
}

// @godot-test: [String] Repeat
#[test]
fn cpp_doctest_repeat() {
    let s = String::from(c"abababab");
    let x = String::from(c"ab");
    let t = x.repeat(4);
    assert!(t == s);
}

// @godot-test: [String] Reverse
#[test]
fn cpp_doctest_reverse() {
    let s = String::from(c"Abcd");
    assert!(s.reverse() == c"dcbA");
}

// @godot-test: [String] indent
#[test]
fn cpp_doctest_indent() {
    let input: [&CStr; 4] = [c"", c"aaa\nbbb", c"\tcontains\n\tindent", c"empty\n\nline"];
    let expected: [&CStr; 4] = [
        c"",
        c"\taaa\n\tbbb",
        c"\t\tcontains\n\t\tindent",
        c"\tempty\n\n\tline",
    ];

    for i in 0..3 {
        assert!(String::from(input[i]).indent(&String::from(c"\t")) == expected[i]);
    }
}

// @godot-test: [String] dedent
#[test]
fn cpp_doctest_dedent() {
    let s = String::from(c"      aaa\n    bbb");
    let t = String::from(c"aaa\nbbb");
    assert!(s.dedent() == t);
}

// --- step (c): slices -------------------------------------------------------------------------

/// Strings to split (code points).
fn slpool() -> Vec<Vec<char32_t>> {
    vec![
        vec![],
        vec![0x61],
        vec![0x61, 0x62, 0x63],
        vec![0x61, 0x2c, 0x62, 0x2c, 0x2c, 0x63],
        vec![0x2c, 0x61, 0x2c],
        vec![0x2c, 0x2c],
        vec![0x61, 0x2c, 0x20, 0x62, 0x2c, 0x20, 0x63],
        vec![0x20, 0x61, 0x20, 0x20, 0x62, 0x20],
        vec![0x61, 0x20, 0x62, 0x09, 0x63, 0x0a, 0x64],
        vec![0x09, 0x0a, 0x20],
        vec![0x61, 0, 0x2c, 0x62],
        vec![0xe9, 0x2c, 0x436, 0x2c, 0x1f600],
        vec![0x61, 0x62, 0x61, 0x62],
    ]
}
fn splitters() -> Vec<Vec<char32_t>> {
    vec![
        vec![],
        vec![0x2c],
        vec![0x2c, 0x20],
        vec![0x61],
        vec![0x61, 0x62],
        vec![0x62],
        vec![0x20],
        vec![0x2c, 0x2c],
        vec![0xe9],
        vec![0],
    ]
}
const SPLITTERS_C: &[&CStr] = &[c"", c",", c", ", c"a", c"ab", c" ", c"\xe9"];
const MAXSPLITS: &[i32] = &[i32::MIN, -1, 0, 1, 2, 5];
const SLICE_CHARS: &[char32_t] = &[0x2c, 0x20, 0x61, 0];

fn put_vec(o: &mut Out, v: &Vector<String>) {
    o.put(v.size());
    for i in 0..v.size() {
        put_str(o, &v[i]);
    }
}

#[test]
fn slices_match_cpp() {
    if !char_is_signed() {
        return; // a one-character C splitter is searched as a sign-extended `char` in the golden
    }
    let mut o = Out::new(UNIT);
    for a in slpool() {
        let sa = mk(&a);
        for sp in splitters() {
            o.row(&(&a, &sp));
            let ss = mk(&sp);
            o.put(sa.get_slice_count(&ss));
            for i in -1..7 {
                put_str(&mut o, &sa.get_slice(&ss, i));
            }
            for allow in [false, true] {
                for &m in MAXSPLITS {
                    put_vec(&mut o, &sa.split(&ss, allow, m));
                    put_vec(&mut o, &sa.rsplit(&ss, allow, m));
                }
            }
        }
        for &sp in SPLITTERS_C {
            o.row(&(&a, sp));
            o.put(sa.get_slice_count_cstr(Some(sp)));
            for i in -1..7 {
                put_str(&mut o, &sa.get_slice_cstr(Some(sp), i));
            }
            for allow in [false, true] {
                for &m in MAXSPLITS {
                    put_vec(&mut o, &sa.split_cstr(sp, allow, m));
                    put_vec(&mut o, &sa.rsplit_cstr(sp, allow, m));
                }
            }
        }
        o.row(&(&a, "nullptr"));
        o.put(sa.get_slice_count_cstr(None));
        put_str(&mut o, &sa.get_slice_cstr(None, 0));
        for &c in SLICE_CHARS {
            for i in -1..5 {
                put_str(&mut o, &sa.get_slicec(c, i));
            }
        }
        for &m in MAXSPLITS {
            put_vec(&mut o, &sa.split_spaces(m));
        }
        for sep in with() {
            o.row(&(&a, &sep));
            let ssep = mk(&sep);
            let mut parts = Vector::<String>::new();
            put_str(&mut o, &ssep.join(&parts));
            parts.push_back(sa.clone());
            put_str(&mut o, &ssep.join(&parts));
            parts.push_back(String::from(c"x"));
            put_str(&mut o, &ssep.join(&parts));
            parts.push_back(String::new());
            parts.push_back(sa.clone());
            put_str(&mut o, &ssep.join(&parts));
        }
    }
    o.check("slices", 0);
}

// @godot-wait: [String] Slicing -- core/variant/variant, core/string/print_string : MULTICHECK_GET_SLICE also slices with U"..." and L"..." strings (String(const char32_t *), String(const wchar_t *))
// @godot-wait: [String] Splitting -- core/variant/variant, core/string/print_string : MULTICHECK_SPLIT also splits with U"..." and L"..." strings (String(const char32_t *), String(const wchar_t *)); split_floats / split_ints come with the numbers (step d)

// @godot-test: [String] Join
#[test]
fn cpp_doctest_join() {
    let comma = String::from(c", ");
    let empty = String::from(c"");
    let mut parts = Vector::<String>::new();

    assert!(comma.join(&parts) == c"");
    assert!(empty.join(&parts) == c"");

    parts.push_back(String::from(c"One"));
    assert!(comma.join(&parts) == c"One");
    assert!(empty.join(&parts) == c"One");

    parts.push_back(String::from(c"B"));
    parts.push_back(String::from(c"C"));
    assert!(comma.join(&parts) == c"One, B, C");
    assert!(empty.join(&parts) == c"OneBC");

    parts.push_back(String::from(c""));
    assert!(comma.join(&parts) == c"One, B, C, ");
    assert!(empty.join(&parts) == c"OneBC");
}

// --- step (c): replace (LocalVector) -----------------------------------------------------------

#[test]
fn replace_matches_cpp() {
    if !char_is_signed() {
        return; // a one-character C key is searched as a sign-extended `char` in the golden
    }
    let mut o = Out::new(UNIT);
    for pool in [spool(), lines()] {
        for a in &pool {
            let sa = mk(a);
            for b in spool() {
                for w in with() {
                    o.row(&(a, &b, &w));
                    put_str(&mut o, &sa.replace(&mk(&b), &mk(&w)));
                    put_str(&mut o, &sa.replacen(&mk(&b), &mk(&w)));
                }
            }
            for &k in SCPOOL {
                for &w in WITH_C {
                    o.row(&(a, k, w));
                    put_str(&mut o, &sa.replace_cstr(k, Some(w)));
                    put_str(&mut o, &sa.replacen_cstr(k, Some(w)));
                }
                o.row(&(a, k, "nullptr"));
                put_str(&mut o, &sa.replace_cstr(k, None));
                put_str(&mut o, &sa.replacen_cstr(k, None));
            }
        }
    }
    o.check("replace", 0);
}

// --- step (d): numbers ------------------------------------------------------------------------

const DECIMALS: &[i32] = &[-100, -1, 0, 1, 2, 3, 5, 9, 10, 14, 15, 20, 31, 32, 33, 100];
const BASES: &[i32] = &[-1, 0, 1, 2, 3, 8, 10, 16, 36, 37];

/// The doubles of the number cases (as the oracle draws them).
fn number_doubles() -> Vec<f64> {
    use gd_parity::stream::{pool_d, rnd_real};
    let mut ds = pool_d();
    ds.extend([
        9223372036854775808.0,
        -9223372036854775808.0,
        9223372036854774784.0,
        9007199254740993.0,
        1e22,
        1e23,
        0.3,
        2.675,
        1e308,
        -1.7976931348623157e308,
        123456789012345678.0,
        0.000001234,
        1e15 + 0.3,
        1e-300,
        99.99999999999999,
    ]);
    // Just below and above the powers of ten (log10 close to an integer).
    for k in -5..=22 {
        let p10 = 10f64.powi(k);
        ds.push(next_toward_zero_f64(p10));
        ds.push(next_up_f64(p10));
    }
    let mut r = Rng(4242);
    for _ in 0..300 {
        ds.push(f64::from_bits(r.next()));
    }
    let pd = pool_d();
    for _ in 0..300 {
        ds.push(rnd_real(&mut r, &pd));
    }
    ds
}

fn number_floats() -> Vec<f32> {
    use gd_parity::stream::pool_f;
    let mut fs = pool_f();
    fs.extend([
        9223372036854775808.0f32,
        -9223372036854775808.0,
        16777216.0,
        0.1,
        1e10,
        123.456,
    ]);
    // Just below and above the powers of ten (log10f close to an integer).
    for k in -3..=12 {
        let p10 = 10f64.powi(k) as f32;
        fs.push(f32::from_bits(p10.to_bits() - 1));
        fs.push(f32::from_bits(p10.to_bits() + 1));
    }
    let mut r = Rng(4343);
    for _ in 0..200 {
        fs.push(f32::from_bits(r.next() as u32));
    }
    fs
}

fn number_ints() -> Vec<i64> {
    let mut v = gd_parity::stream::I64.to_vec();
    v.extend([10, 99, 100, -10, 255, -255, 1000000007, -999999999999999999]);
    v
}

#[test]
fn numbers_match_cpp() {
    use gd_core::string::ustring::{itos, rtos, uitos};
    install();
    take_errors();
    let mut o = Out::new(UNIT);
    for d in number_doubles() {
        o.row(&d);
        for &dec in DECIMALS {
            put_str(&mut o, &String::num(d, dec));
        }
        put_str(&mut o, &String::num_real(d, true));
        put_str(&mut o, &String::num_real(d, false));
        put_str(&mut o, &rtos(d));
    }
    for f in number_floats() {
        o.row(&f);
        put_str(&mut o, &String::num_real_f32(f, true));
        put_str(&mut o, &String::num_real_f32(f, false));
    }
    for v in number_ints() {
        o.row(&v);
        for &base in BASES {
            for cap in [false, true] {
                put_str(&mut o, &String::num_int64(v, base, cap));
                put_str(&mut o, &String::num_uint64(v as u64, base, cap));
            }
        }
        put_str(&mut o, &itos(v));
        put_str(&mut o, &uitos(v as u64));
        o.put(String::num_characters(v));
    }
    let errors = take_errors().len();
    o.check("numbers", errors);
}

/// Latin-1 strings to parse (see the oracle).
const PARSE: &[&CStr] = &[
    c"",
    c"0",
    c"1",
    c"-1",
    c"+1",
    c"--5",
    c"-+5",
    c"+-5",
    c"007",
    c"123abc",
    c"abc123",
    c"1a2b3c",
    c"12.5",
    c"-12.5",
    c".5",
    c"5.",
    c"-.5",
    c"1e5",
    c"1E5",
    c"1e-5",
    c"1e+5",
    c"-1.5e-3",
    c"1e",
    c"1e+",
    c"e5",
    c" 42",
    c"\t\n 3.25",
    c"  -7",
    c"1.2.3",
    c"0x1F",
    c"0b101",
    c"9223372036854775807",
    c"9223372036854775808",
    c"-9223372036854775808",
    c"-9223372036854775809",
    c"99999999999999999999",
    c"-99999999999999999999",
    c"123456789012345678901234567890",
    c"0.000000000000000000000000000001",
    c"1e308",
    c"1e309",
    c"1e-324",
    c"1e-400",
    c"1e500",
    c"1e600",
    c"4.9e-324",
    c"2.2250738585072014e-308",
    c"1.7976931348623157e308",
    c"1e2147483647",
    c"1e-2147483647",
    c"1e4294967296",
    c"1e4294967306",
    c"3.14159265358979323846264338327950288",
    c"12345678901234567890.5",
    c"1-2",
    c"-0",
    c"+.e1",
    c".",
    c"-",
    c"+",
    c"1 2",
    c"\xb2",
    c"\xe9",
    c"12,5",
    c"1;2 4",
    c"1.2;2.3 4.5",
    c" -2.0        5",
    c",,1,,",
    c"10.10",
    c"-3.5",
    c"abc.de",
    c"+12.",
    c"0012.34000",
    c"123456789012345678",
    c"0.123456789012345678",
    c"999999999999999999",
    c"1e511",
    c"1e-511",
    c"1e512",
    c"1e+-5",
    c"1e--5",
    c"1e-+5",
    c"1e+5e",
    c"12.50",
    c"0.1234567890123456789e3",
];

/// `std::nextafter(x, 0.0)` for a positive finite `x`.
fn next_toward_zero_f64(x: f64) -> f64 {
    f64::from_bits(x.to_bits() - 1)
}
/// `std::nextafter(x, INFINITY)` for a positive finite `x`.
fn next_up_f64(x: f64) -> f64 {
    f64::from_bits(x.to_bits() + 1)
}
const PADS_D: &[i32] = &[-5, -1, 0, 1, 2, 3, 5, 10];

#[test]
fn parse_matches_cpp() {
    if !char_is_signed() {
        return; // the `char`s of the C strings convert sign-extended in the golden
    }
    install();
    take_errors();
    let mut o = Out::new(UNIT);
    for &c in PARSE {
        o.row(&c);
        let chars = cstr_chars(c);
        let len = c.to_bytes().len() as i32;
        for l in [-1, 0, 2, len] {
            if l <= len {
                o.put(String::to_int_cstr(chars, l));
            }
        }
        o.put(String::to_float_cstr(c));
        let s = String::from(c);
        let mut end = 0usize;
        o.put(String::to_float_char32(s.get_data_slice(), Some(&mut end)));
        o.put(end as i64);
        o.put(String::to_float_char32(s.get_data_slice(), None));
        let w: Vec<wchar_t> = c
            .to_bytes_with_nul()
            .iter()
            .map(|&b| b as wchar_t)
            .collect();
        let mut wend = 0usize;
        o.put(String::to_float_wchar(&w, Some(&mut wend)));
        o.put(wend as i64);
        o.put(s.to_float());
        o.put(s.is_numeric());
        o.put(s.is_valid_int());
        o.put(s.is_valid_hex_number(false));
        o.put(s.is_valid_hex_number(true));
        o.put(s.is_valid_float());
        for &d in PADS_D {
            put_str(&mut o, &s.pad_decimals(d));
            put_str(&mut o, &s.pad_zeros(d));
        }
        for sp in [c",", c";", c" ", c""] {
            for allow in [false, true] {
                let fl = s.split_floats(&String::from(sp), allow);
                o.put(fl.size());
                for i in 0..fl.size() {
                    o.put(fl[i]);
                }
            }
        }
        let mut keys = Vector::<String>::new();
        keys.push_back(String::from(c";"));
        keys.push_back(String::from(c" "));
        for allow in [false, true] {
            let fl = s.split_floats_mk(&keys, allow);
            o.put(fl.size());
            for i in 0..fl.size() {
                o.put(fl[i]);
            }
        }
    }
    let bytes: [u8; 16] = [
        0x00, 0x01, 0x10, 0x7f, 0x80, 0xab, 0xcd, 0xef, 0xff, 0x12, 0x34, 0x56, 0x78, 0x9a, 0xbc,
        0xde,
    ];
    for n in [0, 1, 3, 16] {
        put_str(&mut o, &String::hex_encode_buffer(&bytes[..n]));
    }
    put_str(&mut o, &String::md5(&bytes));
    let errors = take_errors().len();
    o.check("parse", errors);
}

#[test]
fn number_errors_match_cpp() {
    install();
    take_errors();
    let g = golden(UNIT, "number_errors");
    let e = as_list(&g["value"]);
    let r0 = String::num_int64(5, 1, false).size();
    let r1 = String::num_int64(5, 37, false).size();
    let r2 = String::num_uint64(5, 0, false).size();
    let r3 = String::to_int_cstr(cstr_chars(c"9223372036854775808"), -1);
    let r4 = String::to_int_cstr(cstr_chars(c"-9223372036854775809"), -1);
    let r5 = String::to_int_cstr(cstr_chars(c"x123456789012345678901-"), -1);
    let r6 = String::to_float_cstr(c"1e600");
    assert_eq!(
        [r0 as i64, r1 as i64, r2 as i64, r3, r4, r5],
        [
            as_int(&e[0]),
            as_int(&e[1]),
            as_int(&e[2]),
            as_int(&e[3]),
            as_int(&e[4]),
            as_int(&e[5])
        ]
    );
    assert_eq!(r6.to_bits(), gd_parity::as_float(&e[6]).to_bits());
    assert_eq!(take_errors(), recs_of(&e[7]));
}

/// ADR-0024 (doc of `built_in_strtod`): an exponent that ends at `INT_MIN` stays negative
/// after its negation; the C++ loop over the powers of ten then reads past its table without
/// end; the Rust panics on the bounds of the table.
#[test]
#[should_panic(expected = "index out of bounds: the len is 9 but the index is")]
fn strtod_exponent_int_min_panics() {
    let _ = String::to_float_cstr(c"1e2147483648");
}

// --- C++ TEST_CASEs of step (d) --------------------------------------------------------------

// @godot-wait: [String] String to integer -- core/variant/variant, core/string/print_string : String::to_int() (its overflow message holds *this, converted with utf8())
// @godot-wait: [String] Hex to integer -- core/variant/variant : String::hex_to_int (vformat in its error message)
// @godot-wait: [String] Bin to integer -- core/variant/variant, core/string/print_string : String::bin_to_int (its overflow message holds *this, converted with utf8())
// @godot-wait: [String] humanize_size -- core/string/translation_server : String::humanize_size (RTR)
// @godot-wait: [String] Is_* -- core/variant/variant, core/string/print_string : String::utf8(data[i]) (append_utf8 reports invalid UTF-8 through print_unicode_error)

// @godot-test: [String] String to float
#[test]
fn cpp_doctest_string_to_float() {
    use std::sync::atomic::Ordering;
    let nums: [&CStr; 12] = [
        c"-12348298412.2",
        c"0.05",
        c"2.0002",
        c" -0.0001",
        c"0",
        c"000",
        c"123",
        c"0.0",
        c"000.000",
        c"000.007",
        c"234__",
        c"3..14",
    ];
    let num: [f64; 12] = [
        -12348298412.2,
        0.05,
        2.0002,
        -0.0001,
        0.0,
        0.0,
        123.0,
        0.0,
        0.0,
        0.007,
        234.0,
        3.0,
    ];

    for i in 0..12 {
        assert!((String::from(nums[i]).to_float() - num[i]).abs() <= 0.00001);
    }

    // Invalid float strings should return 0.
    let invalid_nums: [&CStr; 6] = [
        c"qwerty",
        c"qwerty123",
        c"0xffff",
        c"0b1010",
        c"--3.13",
        c"__345",
    ];

    for s in invalid_nums {
        assert!(String::from(s).to_float() == 0.0);
    }

    // Very large exponents.
    assert!(String::from(c"1e308").to_float() == 1e308);
    assert!(String::from(c"-1e308").to_float() == -1e308);

    // Exponent is so high that value is INFINITY/-INFINITY.
    assert!(String::from(c"1e309").to_float() == f64::INFINITY);
    assert!(String::from(c"1e511").to_float() == f64::INFINITY);
    assert!(String::from(c"-1e309").to_float() == f64::NEG_INFINITY);
    assert!(String::from(c"-1e511").to_float() == f64::NEG_INFINITY);

    // Exponent is so high that a warning message is printed. Value is INFINITY/-INFINITY.
    CoreGlobals::print_error_enabled.store(false, Ordering::Relaxed); // ERR_PRINT_OFF
    assert!(String::from(c"1e512").to_float() == f64::INFINITY);
    assert!(String::from(c"-1e512").to_float() == f64::NEG_INFINITY);
    CoreGlobals::print_error_enabled.store(true, Ordering::Relaxed); // ERR_PRINT_ON
}

// @godot-test: [String] is_numeric
#[test]
fn cpp_doctest_is_numeric() {
    assert!(String::from(c"12").is_numeric());
    assert!(String::from(c"1.2").is_numeric());
    assert!(!String::from(c"AF").is_numeric());
    assert!(String::from(c"-12").is_numeric());
    assert!(String::from(c"-1.2").is_numeric());
}

// @godot-test: [String] hex_encode_buffer
#[test]
fn cpp_doctest_hex_encode_buffer() {
    let u8str: [u8; 6] = [0x45, 0xE3, 0x81, 0x8A, 0x8F, 0xE3];
    let s = String::hex_encode_buffer(&u8str);
    assert!(s.eq_char32(&u32("45e3818a8fe3")));
}

#[test]
fn scientific_matches_cpp() {
    use gd_core::string::ustring::rtoss;
    let mut o = Out::new(UNIT);
    let mut ds = number_doubles();
    let mut r = Rng(4444);
    for _ in 0..3000 {
        ds.push(f64::from_bits(r.next()));
    }
    for d in ds {
        o.row(&d);
        put_str(&mut o, &String::num_scientific(d));
        put_str(&mut o, &rtoss(d));
    }
    let mut fs = number_floats();
    for _ in 0..3000 {
        fs.push(f32::from_bits(r.next() as u32));
    }
    for f in fs {
        o.row(&f);
        put_str(&mut o, &String::num_scientific_f32(f));
    }
    o.check("scientific", 0);
}

// @godot-test: [String] Number to string
#[test]
#[allow(clippy::approx_constant)] // the literals of the C++ test (3.141593…), not π
fn cpp_doctest_number_to_string() {
    use gd_core::math::math_defs::real_t;
    use std::sync::atomic::Ordering;
    /// `String::num_real(real_t)`: the overload of the build's `real_t`.
    fn num_real_t(x: real_t) -> String {
        #[cfg(feature = "double-precision")]
        {
            String::num_real(x, true)
        }
        #[cfg(not(feature = "double-precision"))]
        {
            String::num_real_f32(x, true)
        }
    }

    assert!(String::num(0.0, -1) == c"0.0"); // The method takes double, so always add zeros.
    assert!(String::num(0.0, -1) == c"0.0");
    assert!(String::num(-0.0, -1) == c"-0.0"); // Includes sign even for zero.
    assert!(String::num(3.141593, -1) == c"3.141593");
    assert!(String::num(3.141593, 3) == c"3.142");
    assert!(String::num(42.100023, 4) == c"42.1"); // No trailing zeros.

    // String::num_int64 tests.
    assert!(String::num_int64(3141593, 10, false) == c"3141593");
    assert!(String::num_int64(-3141593, 10, false) == c"-3141593");
    assert!(String::num_int64(0xA141593, 16, false) == c"a141593");
    assert!(String::num_int64(0xA141593, 16, true) == c"A141593");
    CoreGlobals::print_error_enabled.store(false, Ordering::Relaxed); // ERR_PRINT_OFF
    assert!(String::num_int64(3141593, 1, false) == c""); // Invalid base < 2.
    assert!(String::num_int64(3141593, 37, false) == c""); // Invalid base > 36.
    CoreGlobals::print_error_enabled.store(true, Ordering::Relaxed); // ERR_PRINT_ON

    // String::num_uint64 tests.
    assert!(String::num_uint64(4294967295, 10, false) == c"4294967295");
    assert!(String::num_uint64(0xF141593, 16, false) == c"f141593");
    assert!(String::num_uint64(0xF141593, 16, true) == c"F141593");
    CoreGlobals::print_error_enabled.store(false, Ordering::Relaxed); // ERR_PRINT_OFF
    assert!(String::num_uint64(4294967295, 1, false) == c""); // Invalid base < 2.
    assert!(String::num_uint64(4294967295, 37, false) == c""); // Invalid base > 36.
    CoreGlobals::print_error_enabled.store(true, Ordering::Relaxed); // ERR_PRINT_ON

    // String::num_scientific tests.
    assert!(String::num_scientific(30000000.0) == c"30000000");
    assert!(String::num_scientific(1234567890.0) == c"1234567890");
    assert!(String::num_scientific(3e100) == c"3e+100");
    assert!(String::num_scientific(7e-100) == c"7e-100");
    assert!(String::num_scientific(std::f64::consts::TAU) == c"6.283185307179586");
    assert!(String::num_scientific(f64::INFINITY) == c"inf");
    assert!(String::num_scientific(-f64::INFINITY) == c"-inf");
    assert!(String::num_scientific(f64::NAN) == c"nan");
    assert!(String::num_scientific(2.0) == c"2");
    assert!(String::num_scientific(1.0) == c"1");
    assert!(String::num_scientific(0.0) == c"0");
    assert!(String::num_scientific(-0.0) == c"-0");

    // String::num_real tests.
    assert!(String::num_real(1.0, true) == c"1.0");
    assert!(String::num_real(1.0, false) == c"1");
    assert!(String::num_real(9.9, true) == c"9.9");
    assert!(String::num_real(9.99, true) == c"9.99");
    assert!(String::num_real(9.999, true) == c"9.999");
    assert!(String::num_real(9.9999, true) == c"9.9999");
    assert!(String::num_real(3.141593, true) == c"3.141593");
    assert!(String::num_real(3.141, true) == c"3.141"); // No trailing zeros.
    #[cfg(feature = "double-precision")]
    {
        assert!(
            num_real_t(123.456789 as real_t) == c"123.456789",
            "Prints the appropriate amount of digits for real_t = double."
        );
        assert!(
            num_real_t(-123.456789 as real_t) == c"-123.456789",
            "Prints the appropriate amount of digits for real_t = double."
        );
        assert!(
            num_real_t(std::f64::consts::PI as real_t) == c"3.14159265358979",
            "Prints the appropriate amount of digits for real_t = double."
        );
        assert!(
            num_real_t(3.1415f32 as real_t) == c"3.1414999961853",
            "Prints more digits of 32-bit float when real_t = double (ones that would be reliable for double) and no trailing zero."
        );
    }
    #[cfg(not(feature = "double-precision"))]
    {
        assert!(
            num_real_t(123.456789 as real_t) == c"123.4568",
            "Prints the appropriate amount of digits for real_t = float."
        );
        assert!(
            num_real_t(-123.456789 as real_t) == c"-123.4568",
            "Prints the appropriate amount of digits for real_t = float."
        );
        assert!(
            num_real_t(std::f64::consts::PI as real_t) == c"3.141593",
            "Prints the appropriate amount of digits for real_t = float."
        );
        assert!(
            num_real_t(3.1415f32 as real_t) == c"3.1415",
            "Prints only reliable digits of 32-bit float when real_t = float."
        );
    }

    // Checks doubles with many decimal places.
    assert!(String::num(0.0000012345432123454321, -1) == c"0.00000123454321"); // -1 uses 14 as sane default.
    assert!(String::num(0.0000012345432123454321, -1) == c"0.00000123454321"); // -1 is the default value.
    assert!(String::num(-0.0000012345432123454321, -1) == c"-0.00000123454321");
    assert!(String::num(-10000.0000012345432123454321, -1) == c"-10000.0000012345");
    assert!(String::num(0.0000000000012345432123454321, -1) == c"0.00000000000123");
    assert!(String::num(0.0000000000012345432123454321, 3) == c"0.0");

    // Note: When relevant (remainder > 0.5), the last digit gets rounded up,
    // which can also lead to not include a trailing zero, e.g. "...89" -> "...9".
    assert!(String::num(0.0000056789876567898765, -1) == c"0.00000567898766"); // Should round last digit.
    assert!(String::num(10000.000005678999999999, -1) == c"10000.000005679"); // We cut at ...789|99 which is rounded to ...79, so only 13 decimals.
    assert!(String::num(42.12999999, 6) == c"42.13"); // Also happens with lower decimals count.

    // 32 is MAX_DECIMALS. We can't reliably store that many so we can't compare against a string,
    // but we can check that the string length is 34 (32 + 2 for "0.").
    assert!(String::num(0.00000123456789987654321123456789987654321, 32).length() == 34);
    assert!(String::num(0.00000123456789987654321123456789987654321, 42).length() == 34); // Should enforce MAX_DECIMALS.
    assert!(String::num(10000.00000123456789987654321123456789987654321, 42).length() == 38); // 32 decimals + "10000.".
}

// --- step (e): case ---------------------------------------------------------------------------

/// Strings for the case conversions (see the oracle).
const CASES: &[&str] = &[
    "",
    " ",
    "_",
    "-",
    "a",
    "A",
    "HelloWorld",
    "helloWorld",
    "hello_world",
    "HELLO_WORLD",
    "Hello World",
    "hello-world",
    "  leading and trailing  ",
    "HTTPServer",
    "Mixed123Numbers45and6",
    "2D3D",
    "PascalCase",
    "camelCase",
    "snake_case_string",
    "kebab-case-string",
    "ÉtéÀÏ",
    "straße",
    "ΣΑΣ",
    "ǅungla",
    "İstanbul",
    "ı",
    "ŉ",
    "ﬀ",
    "😀Emoji😀",
    "a1b2c3",
    "ABC1def",
    "abc_DEF-ghi jkl",
    "__init__",
    "--x--",
    "\tTab\tSeparated",
    "Node2D",
    "AnimationPlayer3D",
    "XMLHttpRequest",
    "already lower",
    "ALL CAPS",
    "123",
    "2aa",
    "2Aa",
    "aA",
    "A2",
    "a2",
    "AAa",
    "Ǆǅǆ",
    "ꞫꞬ",
    "𐐀𐐨",
    "\u{a0}nbsp\u{3000}ideographic",
    "x\u{300}y",
    "словоСлово_слово слово",
    "λέξηΛέξη_λέξη λέξη",
    "բառԲառ_բառ բառ",
    "АБВГДЕЁЖЗИЙКЛМНОПРСТУФХЦЧШЩЪЫЬЭЮЯ",
    "абвгдеёжзийклмнопрстуфхцчшщъыьэюя",
    "2db",
    "HTML5 Html5 html5 html_5",
    "Node2D Node2d NODE2D NODE_2D node_2d",
    "Node2DPosition",
    "Number2Digits",
    "bytes2var",
    "linear2db",
    "vector3",
    "sha256",
    "PascalPascalCase",
    "snake_snake_case",
    "kebab-kebab-case",
    "sha256sum",
    "cat2dog",
    "function(name)",
    "snake_case_function(snake_case_arg)",
    "snake_case_function( snake_case_arg )",
    "kebab-case-function( kebab-case-arg )",
    "kebab_case_function( kebab_case_arg )",
    "RichTextLabel",
    "get_property_list",
    "get_camera_2d",
    "_physics_process",
    "Test TEST test",
];

#[test]
fn case_matches_cpp() {
    let mut o = Out::new(UNIT);
    for &c in CASES {
        o.row(&c);
        let s = String::from(c);
        put_str(&mut o, &s.to_upper());
        put_str(&mut o, &s.to_lower());
        put_str(&mut o, &s.capitalize());
        put_str(&mut o, &s.to_camel_case());
        put_str(&mut o, &s.to_pascal_case());
        put_str(&mut o, &s.to_snake_case());
        put_str(&mut o, &s.to_kebab_case());
    }
    for cp in spool() {
        if cp.contains(&0) {
            continue;
        }
        o.row(&cp);
        let s = mk(&cp);
        put_str(&mut o, &s.to_upper());
        put_str(&mut o, &s.to_lower());
        put_str(&mut o, &s.capitalize());
        put_str(&mut o, &s.to_snake_case());
    }
    for c in 0..0x2000u32 {
        o.put(String::char_uppercase(c));
        o.put(String::char_lowercase(c));
    }
    for c in [
        0x10400u32, 0x10428, 0x1E900, 0x1E922, 0xD800, 0x110000, 0xFFFFFFFF, 0x80000000,
    ] {
        o.put(String::char_uppercase(c));
        o.put(String::char_lowercase(c));
    }
    o.check("case", 0);
}

// Natural and file comparisons: the C++ NATURAL and NATURAL_CP tables.
const NATURAL: &[&str] = &[
    "",
    ".",
    "..",
    "...",
    ".a",
    ".b",
    ".A",
    "..a",
    ".1",
    ".10",
    ".2",
    ".img10.png",
    "a.",
    "a.b",
    "a..b",
    "_",
    "__",
    "_a",
    "__a",
    "_b",
    "_A",
    "_.",
    "._",
    "_1",
    "_10",
    "_2",
    "_img2.png",
    "a_b",
    "a_",
    "__init__",
    "_-",
    "-_",
    "0",
    "00",
    "000",
    "1",
    "01",
    "001",
    "2",
    "10",
    "010",
    "9",
    "09",
    "99",
    "100",
    "a",
    "A",
    "b",
    "B",
    "z",
    "Z",
    "[",
    "`",
    "~",
    " ",
    "!",
    "/",
    ":",
    "a b",
    "ab",
    "aB",
    "Ab",
    "a1",
    "a01",
    "a001",
    "a2",
    "a10",
    "a1b",
    "a01b",
    "a1c",
    "a10b",
    "a9",
    "a09",
    "A1",
    "a0",
    "a00",
    "a0b",
    "1a",
    "01a",
    "1b",
    "10a",
    "1.5",
    "1.05",
    "1.10",
    "x123y",
    "x0123y",
    "x124",
    "x123",
    "x1234",
    "x12a3",
    "x12b3",
    "img1.png",
    "img2.png",
    "img10.png",
    "img12.png",
    "img3.png",
    "Img2.png",
    "IMG10.PNG",
    "img02.png",
    "file_1",
    "file_01",
    "file-1",
    "file 1",
    "File1",
    "file1",
    "file1_",
    "file1.txt",
    "18446744073709551616",
    "18446744073709551615",
    "99999999999999999999999",
    "0000000000000000000001",
    "4294967296",
    "2147483648",
    "é",
    "É",
    "e",
    "E",
    "ж",
    "Ж",
    "ß",
    "ẞ",
    "i",
    "I",
    "İ",
    "ı",
    "٣",
    "a٣",
    "a3",
    "１",
    "😀",
    "😀1",
    "😀01",
    "ǅ",
    "ǆ",
    "Ǆ",
];
const NATURAL_CP: &[&[char32_t]] = &[
    &[0x80000000],
    &[0xffffffff],
    &[0x7fffffff],
    &[0x110000],
    &[0xd800],
    &[0x61, 0, 0x62],
    &[0, 0x61],
    &[0x61, 0x80000000],
    &[0x61, 0x31, 0, 0x32],
    &[0x2e, 0, 0x2e],
    &[0x5f, 0x80000000],
    &[0x5f, 0],
    &[0x2e, 0x2e, 0],
];

#[test]
fn natural_matches_cpp() {
    install();
    take_errors();
    let mut o = Out::new(UNIT);
    let mut all: Vector<String> = Vector::new();
    for &c in NATURAL {
        all.push_back(String::from(c));
    }
    for &cp in NATURAL_CP {
        all.push_back(mk(cp));
    }
    for i in 0..all.size() {
        for j in 0..all.size() {
            let (a, b) = (&all[i], &all[j]);
            o.row(&(i, j));
            o.put(a.naturalcasecmp_to(b));
            o.put(a.naturalnocasecmp_to(b));
            o.put(a.filecasecmp_to(b));
            o.put(a.filenocasecmp_to(b));
            o.put(NaturalNoCaseComparator.compare(a, b));
            o.put(FileNoCaseComparator.compare(a, b));
        }
    }
    let mut natural = all.clone();
    natural.sort_custom::<NaturalNoCaseComparator, { SORT_ARRAY_VALIDATE_ENABLED }>(
        NaturalNoCaseComparator,
    );
    put_vec(&mut o, &natural);
    let mut file = all.clone();
    file.sort_custom::<FileNoCaseComparator, { SORT_ARRAY_VALIDATE_ENABLED }>(FileNoCaseComparator);
    put_vec(&mut o, &file);
    o.check("natural", take_errors().len());
}

// @godot-test: [String] Natural compare function test
#[test]
fn cpp_doctest_natural_compare() {
    let a = String::from(c"img2.png");

    assert!(a.nocasecmp_to(&String::from(c"img10.png")) > 0);
    assert!(a.naturalnocasecmp_to(&String::from(c"img10.png")) < 0);
}

// @godot-test: [String] File compare function test
#[test]
fn cpp_doctest_file_compare() {
    let a = String::from(c"_img2.png");
    let b = String::from(c"img2.png");

    assert!(a.nocasecmp_to(&String::from(c"img10.png")) > 0);
    assert!(
        a.filenocasecmp_to(&String::from(c"img10.png")) < 0,
        "Should sort before letters."
    );
    assert!(
        a.filenocasecmp_to(&String::from(c".img10.png")) > 0,
        "Should sort after period."
    );
    assert!(b.filenocasecmp_to(&String::from(c"img3.png")) < 0);
}

// Paths: the C++ PATHS, DIRS, JOIN_FILES, EXTS_C and EXTS tables.
const PATHS: &[&str] = &[
    "",
    "/",
    "\\",
    "//",
    "\\\\",
    "///",
    "a",
    ".",
    "..",
    "...",
    "./",
    "../",
    "a/b",
    "a/b/",
    "a//b",
    "a///b//",
    "a/./b",
    "a/../b",
    "a/b/../../..",
    "/a/../..",
    "/../a",
    "/./a/.",
    "a\\b\\..\\c",
    "res://",
    "res://a/../b",
    "res://../../texture.png",
    "res://folder/../folder/../texture.png",
    "res://folder/sub/../../texture.png",
    "res://a//b",
    "res:///a",
    "user://a/b/c.png",
    "res://a::b",
    "res://a.tres::1",
    "res:/a",
    "res:a",
    "http://example.com/a/b.html",
    "ht-tp://x/y",
    "1a://b",
    "://x",
    "é://x",
    "a:b",
    "C:/",
    "C:\\",
    "C:",
    "C:/a/b",
    "c:\\a\\b\\",
    "C:/a:/b",
    "a/C:/b",
    "C:\\a/b",
    "//server/share/dir/file.txt",
    "\\\\server\\share\\file",
    "\\\\server",
    "//server",
    "//server/",
    "//server/share",
    "\\\\server/share\\x",
    "/a/b.c/d",
    "/a/b.c/d.e.f",
    "file.tar.gz",
    ".hidden",
    "a/.hidden",
    "noext",
    "dir.d/noext",
    "dir.d\\noext",
    "trailing.",
    "a.b\\c",
    "x/y.Z",
    "x.PNG",
    "x.png",
    "x.pNg",
    "x.png/",
    "é/ü.é",
    "😀/😀.😀",
    " a ",
    "a b",
    "a\tb",
    "\ta",
    "x:y",
    "a?b",
    "a*b",
    "a\"b",
    "a|b",
    "a%b",
    "a<b",
    "a>b",
    "test.tscn",
    "test://.xscn",
    "?tes*t.scn",
    "  ",
    "C:\\Godot\\project\\test.tscn",
    "/Godot/project/test.xscn",
    "../Godot/project/test.scn",
    "Godot\\test.doc",
    "C:\\test.",
    "res://test",
    "user://test",
    "/.test",
    "res://test.png",
    "res://test.PNG",
    "res://test.png/README",
    "res://test.",
    "a.tar.GZ",
];
const DIRS: &[&str] = &[
    "",
    ".",
    "..",
    "/",
    "/a",
    "/a/",
    "/a/b",
    "/a/b/c",
    "/a/c",
    "/x/y",
    "//a",
    "/a//b/",
    "a",
    "a/b",
    "a/b/c",
    "a/c",
    "b",
    "../a",
    "./a",
    "res://",
    "res://a",
    "res://a/b",
    "res://a/b/",
    "res://a/c",
    "res://x/y/z",
    "res://a/../b",
    "user://",
    "user://a",
    "user://a/b",
    "C:/",
    "C:/a",
    "C:/a/b",
    "C:\\a\\c",
    "D:/a",
    "c:/a",
    "//server/share",
    "//server/share/a",
    "http://x/a",
    "/a/b/file.txt",
    "res://a/file.png",
    "res://b/c/file.png",
    "user://file",
    "C:/a/file.txt",
    "file.txt",
    "a\\b",
];
const JOIN_FILES: &[&str] = &["", "f", "/f", "f/", "a/b.txt", "\\f", "..", "é"];
const EXTS_C: &[&CStr] = &[
    c"png", c"PNG", c"", c"gz", c"tar.gz", c"c", c"tscn", c"test", c"z",
];
const EXTS: &[&str] = &[
    "png", "PNG", "", "gz", "tar.gz", "c", "tscn", "test", "z", "é", "😀",
];

#[test]
fn paths_match_cpp() {
    install();
    take_errors();
    let mut o = Out::new(UNIT);
    for &c in PATHS {
        o.row(&c);
        let s = String::from(c);
        o.put(s.is_network_share_path());
        put_str(&mut o, &s.simplify_path());
        o.put(s.is_absolute_path());
        o.put(s.is_relative_path());
        o.put(s.is_resource_file());
        put_str(&mut o, &s.get_base_dir());
        put_str(&mut o, &s.get_file());
        put_str(&mut o, &s.get_extension());
        put_str(&mut o, &s.get_basename());
        o.put(s.is_valid_filename());
        put_str(&mut o, &s.validate_filename());
        for &e in EXTS_C {
            o.put(s.has_extension_cstr(e));
        }
        for &e in EXTS {
            o.put(s.has_extension(&String::from(e)));
        }
        for &f in JOIN_FILES {
            put_str(&mut o, &s.path_join(&String::from(f)));
        }
    }
    for &a in DIRS {
        for &b in DIRS {
            o.row(&(a, b));
            let (sa, sb) = (String::from(a), String::from(b));
            put_str(&mut o, &sa.path_to(&sb));
            put_str(&mut o, &sa.path_to_file(&sb));
            put_str(&mut o, &sa.path_join(&sb));
        }
    }
    o.check("paths", take_errors().len());
}

// @godot-test: [String] Path functions
#[test]
// The C++ test compares two Strings (`operator==(const String &)`), not a String and a C
// string: the Rust test builds the second String as well.
#[allow(clippy::cmp_owned)]
fn cpp_doctest_path_functions() {
    let path: [&CStr; 8] = [
        c"C:\\Godot\\project\\test.tscn",
        c"/Godot/project/test.xscn",
        c"../Godot/project/test.scn",
        c"Godot\\test.doc",
        c"C:\\test.",
        c"res://test",
        c"user://test",
        c"/.test",
    ];
    let base_dir: [&CStr; 8] = [
        c"C:\\Godot\\project",
        c"/Godot/project",
        c"../Godot/project",
        c"Godot",
        c"C:\\",
        c"res://",
        c"user://",
        c"/",
    ];
    let base_name: [&CStr; 8] = [
        c"C:\\Godot\\project\\test",
        c"/Godot/project/test",
        c"../Godot/project/test",
        c"Godot\\test",
        c"C:\\test",
        c"res://test",
        c"user://test",
        c"/",
    ];
    let ext: [&CStr; 8] = [c"tscn", c"xscn", c"scn", c"doc", c"", c"", c"", c"test"];
    let file: [&CStr; 8] = [
        c"test.tscn",
        c"test.xscn",
        c"test.scn",
        c"test.doc",
        c"test.",
        c"test",
        c"test",
        c".test",
    ];
    let simplified: [&CStr; 8] = [
        c"C:/Godot/project/test.tscn",
        c"/Godot/project/test.xscn",
        c"../Godot/project/test.scn",
        c"Godot/test.doc",
        c"C:/test.",
        c"res://test",
        c"user://test",
        c"/.test",
    ];
    let abs: [bool; 8] = [true, true, false, false, true, true, true, true];

    for i in 0..8 {
        assert!(String::from(path[i]).get_base_dir() == base_dir[i]);
        assert!(String::from(path[i]).get_basename() == base_name[i]);
        assert!(String::from(path[i]).get_extension() == ext[i]);
        assert!(String::from(path[i]).get_file() == file[i]);
        assert!(String::from(path[i]).is_absolute_path() == abs[i]);
        assert!(String::from(path[i]).is_relative_path() != abs[i]);
        assert!(String::from(path[i]).simplify_path() == String::from(simplified[i]));
        assert!(
            String::from(path[i])
                .simplify_path()
                .get_base_dir()
                .path_join(&String::from(file[i]))
                == String::from(path[i]).simplify_path()
        );
    }

    assert!(String::from(c"res://test.png").has_extension_cstr(c"png"));
    assert!(String::from(c"res://test.PNG").has_extension_cstr(c"png"));
    assert!(!String::from(c"res://test.png").has_extension_cstr(c"jpg"));
    assert!(!String::from(c"res://test.png/README").has_extension_cstr(c"png"));
    assert!(!String::from(c"res://test.").has_extension_cstr(c"png"));
    assert!(!String::from(c"res://test").has_extension_cstr(c"png"));

    let file_name: [&CStr; 3] = [c"test.tscn", c"test://.xscn", c"?tes*t.scn"];
    let valid: [bool; 3] = [true, false, false];
    for i in 0..3 {
        assert!(String::from(file_name[i]).is_valid_filename() == valid[i]);
    }

    assert!(
        String::from(c"res://texture.png")
            == String::from(c"res://folder/../folder/../texture.png").simplify_path()
    );
    assert!(
        String::from(c"res://texture.png")
            == String::from(c"res://folder/sub/../../texture.png").simplify_path()
    );
    assert!(
        String::from(c"res://../../texture.png")
            == String::from(c"res://../../texture.png").simplify_path()
    );
}

// Escapes and identifiers: the C++ ESCAPES and ESCAPES_CP tables.
const ESCAPES: &[&str] = &[
    "",
    " ",
    "a",
    "A",
    "_",
    "1",
    "!",
    "~",
    "=",
    ";",
    "[",
    "]",
    "\"",
    "'",
    "\\",
    "&",
    "<",
    ">",
    "?",
    "\x07",
    "\x08",
    "\x0c",
    "\n",
    "\r",
    "\t",
    "\x0b",
    "\\a",
    "\\b",
    "\\f",
    "\\n",
    "\\r",
    "\\t",
    "\\v",
    "\\'",
    "\\\"",
    "\\\\",
    "\\\\n",
    "\\\\\\n",
    "\\x",
    "x\\",
    "\\\\\\",
    "\\1\x072\x08\x0c3\n45\r6\t7\x0b8\'9?0\"",
    "&amp;",
    "&lt;&gt;",
    "&quot;&apos;",
    "\"Test\" <test@test&'test'>",
    "a=b",
    "key;value",
    "[section]",
    "with space",
    "tab\there",
    "line\nbreak",
    "é",
    "😀",
    "a😀",
    "_a",
    "a1",
    "1a",
    "_1",
    "A_B_c9",
    "a b",
    "a-b",
    "a.b",
    "$x",
    "Name with spaces",
    "12345",
    "Invalid characters:@*#&世界",
    "Name with kana ゴドツ",
    "Name with invalid characters :.@%removed!",
    "ゴドツ",
    "世界",
    "ℕ",
    "a·b",
    "·a",
    "٣a",
    "a٣",
    "ǅ",
    "Ⅻ",
    "a\u{200d}b",
    "\u{200d}a",
    "é1",
    "1é",
    "a:b",
    "a@b",
    "a/b",
    "a%b",
    "a\"b",
    "...",
    "%%",
    "@",
];
const ESCAPES_CP: &[&[char32_t]] = &[
    &[0x7f],
    &[0x20, 0x21, 0x7e],
    &[0x80],
    &[0x80000000],
    &[0xffffffff],
    &[0x110000],
    &[0xd800],
    &[0x61, 0, 0x62],
    &[0x61, 0, 0x3d],
    &[0x3d, 0, 0x61],
    &[0x2e, 0, 0x2e],
    &[0x61, 0, 0x2e],
    &[0, 0x2e],
    &[0x5c, 0, 0x6e],
    &[0x31, 0x80000000],
];

fn put_bytes(o: &mut Out, v: &Vector<u8>) {
    o.put(v.size());
    for i in 0..v.size() {
        o.put(v[i]);
    }
}

fn escape_row(o: &mut Out, s: &String) {
    put_str(o, &s.c_escape());
    put_str(o, &s.c_escape_multiline());
    put_str(o, &s.c_unescape());
    put_str(o, &s.c_escape().c_unescape());
    put_str(o, &s.json_escape());
    put_str(o, &s.xml_escape(false));
    put_str(o, &s.xml_escape(true));
    let pne = s.property_name_encode();
    put_str(o, &pne);
    o.put(pne.ptr() == s.ptr());
    put_str(o, &s.validate_ascii_identifier());
    put_str(o, &s.validate_unicode_identifier());
    let vnn = s.validate_node_name();
    put_str(o, &vnn);
    o.put(vnn.ptr() == s.ptr());
    o.put(s.is_valid_ascii_identifier());
    o.put(s.is_valid_unicode_identifier());
    o.put(s.is_valid_identifier());
    put_bytes(o, &s.to_utf32_buffer());
    put_str(o, &ETR(s, s));
    for n in [-1, 0, 1, 2] {
        put_str(
            o,
            &ETRN(s, &String::from(c"plural"), n, &String::from(c"context")),
        );
    }
}

#[test]
fn escapes_match_cpp() {
    install();
    take_errors();
    let mut o = Out::new(UNIT);
    for &c in ESCAPES {
        o.row(&c);
        escape_row(&mut o, &String::from(c));
    }
    for &cp in ESCAPES_CP {
        o.row(&cp);
        escape_row(&mut o, &mk(cp));
    }
    for c in 0..0x200u32 {
        o.put(lower_case(c));
    }
    for c in [
        0x10400u32, 0xD800, 0x110000, 0x7FFFFFFF, 0x80000000, 0xFFFFFFFF,
    ] {
        o.put(lower_case(c));
    }
    for n in [i32::MIN, -1, 0, 1, 99, 100, 101, 1023, 1024, 1025, i32::MAX] {
        o.put(_humanize_digits(n));
    }
    put_str(&mut o, &String::get_invalid_node_name_characters(false));
    put_str(&mut o, &String::get_invalid_node_name_characters(true));
    put_vec(&mut o, &gd_core::sarray![c"a"]);
    put_vec(
        &mut o,
        &gd_core::sarray![c"a", String::from(c"bc"), c"", c"d"],
    );
    o.check("escapes", take_errors().len());
}

// @godot-test: [String] c-escape/unescape
#[test]
fn cpp_doctest_c_escape_unescape() {
    // C++: "\\1\a2\b\f3\n45\r6\t7\v8\'9\?0\"" (Rust has no \a, \b, \f, \v or \? escape).
    let s = String::from(c"\\1\x072\x08\x0c3\n45\r6\t7\x0b8'9?0\"");
    assert!(s.c_escape().c_unescape() == s);
}

// @godot-test: [String] pad
#[test]
fn cpp_doctest_pad() {
    let mut s = String::from(c"test");
    assert!(
        s.lpad(10, &String::from(c"x"))
            .eq_char32(&u32("xxxxxxtest"))
    );
    assert!(
        s.rpad(10, &String::from(c"x"))
            .eq_char32(&u32("testxxxxxx"))
    );

    s = String::from(c"10.10");
    assert!(s.pad_decimals(4).eq_char32(&u32("10.1000")));
    assert!(s.pad_decimals(1).eq_char32(&u32("10.1")));
    assert!(s.pad_zeros(4).eq_char32(&u32("0010.10")));
    assert!(s.pad_zeros(1).eq_char32(&u32("10.10")));
}

// @godot-test: [String] Checking string is empty when it should be
#[test]
fn cpp_doctest_empty_string_indexing() {
    let mut state = true;

    let mut a = String::from(c"");
    let success = a.proxy(0).get() == 0;
    if !success {
        state = false;
    }
    let mut b = String::from(c"Godot");
    let size = b.size();
    let success = b.proxy(size).get() == 0;
    if !success {
        state = false;
    }
    let c = String::from(c"");
    let success = c[0] == 0;
    if !success {
        state = false;
    }

    let d = String::from(c"Godot");
    let success = d[d.size()] == 0;
    if !success {
        state = false;
    }

    assert!(state);
}

// @godot-wait: [String] xml_escape/unescape -- core/variant/variant, core/string/print_string : xml_unescape (through String::to_int(const char32_t *, int, bool)); its input is in the oracle's escapes golden
// @godot-wait: [String] xml_unescape -- core/variant/variant, core/string/print_string : xml_unescape (through String::to_int(const char32_t *, int, bool))
// @godot-wait: [String] uri_encode/unescape -- core/variant/variant, core/string/print_string : uri_encode / uri_decode go through utf8()
// @godot-wait: [String] SHA1/SHA256/MD5 -- core/crypto/crypto_core, core/variant/variant, core/string/print_string : CryptoCore of utf8()
// @godot-wait: [String] validate_node_name -- core/variant/variant, core/string/print_string : String(const char32_t *) of the kana input; every input is in the oracle's escapes golden
// @godot-wait: [String] validate_ascii_identifier -- core/variant/variant, core/string/print_string : String(const char32_t *) of its last input; every input is in the oracle's escapes golden
// @godot-wait: [String] validate_unicode_identifier -- core/variant/variant, core/string/print_string : String(const char32_t *) and operator==(const char32_t *) of U"..." literals; every input is in the oracle's escapes golden
// @godot-wait: [String] Test chr -- core/variant/variant, core/string/print_string : String::chr, whose invalid characters are reported by print_unicode_error
// @godot-wait: [String] Ensuring empty string into extend_utf8 passes empty string -- core/variant/variant, core/string/print_string : append_utf8(const char *, int)
// @godot-wait: [String] UTF8 -- core/variant/variant, core/string/print_string : utf8() and String::utf8
// @godot-wait: [String] UTF16 -- core/variant/variant, core/string/print_string : utf16() and String::utf16
// @godot-wait: [String] UTF8 with BOM -- core/variant/variant, core/string/print_string : String::utf8
// @godot-wait: [String] UTF16 with BOM -- core/variant/variant, core/string/print_string : String::utf16
// @godot-wait: [String] Invalid UTF8 (non shortest form sequence) -- core/variant/variant, core/string/print_string : append_utf8
// @godot-wait: [String] Invalid UTF8 (ill formed sequences for surrogates) -- core/variant/variant, core/string/print_string : append_utf8
// @godot-wait: [String] Invalid UTF8 (other ill formed sequences) -- core/variant/variant, core/string/print_string : append_utf8
// @godot-wait: [String] Invalid UTF8 (truncated sequences) -- core/variant/variant, core/string/print_string : append_utf8
// @godot-wait: [String] Invalid UTF16 (non-standard) -- core/variant/variant, core/string/print_string : append_utf16
// @godot-wait: [String] ASCII -- core/variant/variant, core/string/print_string : ascii() and String::ascii
// @godot-wait: [String] format -- core/variant/variant : String::format of Arrays and Dictionaries
// @godot-wait: [String] sprintf -- core/variant/variant : String::sprintf of Variants
// @godot-wait: [String] IPVX address to string -- core/io/ip_address : IPAddress and is_valid_ip_address
// @godot-wait: [String] Variant indexed get -- core/variant/variant : Variant::get_indexed
// @godot-wait: [String] Variant validated indexed get -- core/variant/variant : Variant::get_member_validated_indexed_getter
// @godot-wait: [String] Variant ptr indexed get -- core/variant/variant : Variant::get_member_ptr_indexed_getter
// @godot-wait: [String] Variant indexed set -- core/variant/variant : Variant::set_indexed
// @godot-wait: [String] Variant validated indexed set -- core/variant/variant : Variant::get_member_validated_indexed_setter
// @godot-wait: [String] Variant ptr indexed set -- core/variant/variant : Variant::get_member_ptr_indexed_setter
// @godot-wait: [String][URL] Parse URL -- core/variant/variant, core/string/print_string : String::parse_url (its port goes through to_int())

// @godot-test: [String] Case function test
#[test]
fn cpp_doctest_case_function() {
    let a = String::from(c"MoMoNgA");

    assert!(a.to_upper() == c"MOMONGA");
    assert!(a.to_lower() == c"momonga");
}

// @godot-wait: [String] Capitalize against many strings -- core/variant/variant, core/string/print_string : its last inputs are assigned from U"..." strings (operator=(const char32_t *)); every input is in the oracle's case golden
// @godot-wait: [String] Checking case conversion methods -- core/variant/variant, core/string/print_string : String(const char32_t *) of each input; every input is in the oracle's case golden
// @godot-wait: [String] Cyrillic to_lower() -- core/variant/variant, core/string/print_string : String(const char32_t *); both alphabets are in the oracle's case golden
