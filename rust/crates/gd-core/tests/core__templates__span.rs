//! Parity tests for unit core/templates/span.
//! Goldens: port/golden/core__templates__span/ from the standalone C++ oracle
//! port/oracle/standalone/core__templates__span.cpp and its DEV_ENABLED variant
//! core__templates__span.dev.cpp (`dev_*.json`: run with `cargo test -p gd-core --features
//! dev --test core__templates__span`) and its variant without DEBUG_ENABLED
//! core__templates__span.release.cpp (`release_ctor.json`: `--no-default-features
//! --features threads`).
//! The doctest TEST_CASEs of tests/core/templates/test_span.cpp are the `cpp_doctest_*`
//! tests.
// @godot-unit: core/templates/span

use gd_core::core_globals::CoreGlobals;
use gd_core::error::error_macros::{
    DEV_ENABLED, ErrorHandlerList, ErrorHandlerType, add_error_handler,
};
use gd_core::templates::span::Span;
use gd_core::typedefs::{Compare, char32_t};
use gd_parity::{Value, as_bool, as_float, as_int, as_list, as_string, as_u64, golden, tag};
use std::sync::Mutex;

const UNIT: &str = "core/templates/span";
const CHILD_ENV: &str = "GD_SPAN_CHILD";
/// The data of the search cases.
const DATA: [i32; 11] = [3, 1, 4, 1, 5, 9, 2, 6, 5, 3, 5];

fn rows(case: &str) -> Vec<Value> {
    as_list(&golden(UNIT, case)["value"]).clone()
}

/// A C++ `U"..."` literal: the characters and the `\0` terminator, as `char32_t`.
const fn u32_literal<const N: usize>(s: &[u8; N]) -> [char32_t; N] {
    let mut out = [0; N];
    let mut i = 0;
    while i < N {
        out[i] = s[i] as char32_t;
        i += 1;
    }
    out
}

// --- errors -------------------------------------------------------------------------------

static ERRORS: Mutex<Vec<(std::thread::ThreadId, String)>> = Mutex::new(Vec::new());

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
    if std::env::var_os(CHILD_ENV).is_some() {
        use std::io::Write;
        let mut o = std::io::stdout().lock();
        let _ = writeln!(o, "REC {}", rec.replace('\n', "\\n"));
        let _ = o.flush();
    }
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
fn take_errors() -> Vec<String> {
    let me = std::thread::current().id();
    let mut log = ERRORS.lock().unwrap();
    let (mine, rest): (Vec<_>, Vec<_>) = log.drain(..).partition(|(t, _)| *t == me);
    *log = rest;
    mine.into_iter().map(|(_, e)| e).collect()
}

/// `[kind, function, error, message, editor_notify, type]` records; "flush" is dropped.
fn recs_of(v: &Value) -> Vec<String> {
    as_list(v)
        .iter()
        .filter(|c| !(tag(c) == "String" && as_string(c) == "flush"))
        .map(|c| {
            let c = as_list(c);
            format!(
                "{}|{}|{}|{}|{}",
                as_string(&c[1]),
                as_string(&c[2]),
                as_string(&c[3]),
                as_bool(&c[4]),
                as_int(&c[5])
            )
        })
        .collect()
}

// --- child processes (traps) ---------------------------------------------------------------

/// Runs `case` in a child copy of this test binary; returns its records and the
/// terminating signal (or -1).
fn in_child(case: &str) -> (Vec<String>, Vec<String>, i32) {
    use std::os::unix::process::ExitStatusExt;
    let out = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "child_case", "--nocapture", "--test-threads=1"])
        .env(CHILD_ENV, case)
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    let recs = text
        .lines()
        .filter_map(|l| l.find("REC ").map(|i| l[i + 4..].replace("\\n", "\n")))
        .collect();
    let returned = text
        .lines()
        .filter(|l| l.contains("RETURNED"))
        .map(str::to_owned)
        .collect();
    (recs, returned, out.status.signal().unwrap_or(-1))
}

/// Child side of [`in_child`] (a no-op test in the normal run).
#[test]
fn child_case() {
    let Some(case) = std::env::var_os(CHILD_ENV) else {
        return;
    };
    install();
    let s = Span::from_array(&DATA);
    match case.to_str().unwrap() {
        "index_out_of_bounds" => {
            const A: [i32; 3] = [1, 2, 3];
            let a = Span::from_array(&A);
            let i = std::hint::black_box(3u64);
            let _ = a[i];
        }
        "dev_rfind" => {
            let from = std::hint::black_box(s.size());
            let _ = s.rfind(&1, from);
        }
        "dev_rfind_sequence" => {
            const PAT: [i32; 2] = [5, 3];
            let from = std::hint::black_box(s.size() - 1);
            let _ = s.rfind_sequence(&Span::from_array(&PAT), from);
        }
        "dev_max" => {
            let e: Span<'_, i32> = Span::new();
            let _ = e.max();
        }
        c => panic!("unknown case {c}"),
    }
    println!("RETURNED");
}

#[track_caller]
fn check_trap(case: &str, v: &[Value]) {
    let (recs, returned, sig) = in_child(case);
    assert_eq!(recs, recs_of(&v[0]), "{case}: records before the trap");
    assert!(returned.is_empty(), "{case}: must not return");
    if cfg!(any(target_arch = "x86", target_arch = "x86_64")) {
        // The golden was produced on x86_64: same trap instruction, same signal.
        assert_eq!(sig as i64, as_int(&v[1]), "{case}: terminating signal");
    } else {
        assert_ne!(sig, -1, "{case}: must die from a signal");
    }
}

// --- constructors ------------------------------------------------------------------------

#[test]
fn ctor_matches_cpp() {
    install();
    static ONE: i32 = 7;
    let mut got = Vec::new();
    let mut row = |name: &str, s: Span<'_, i32>, ptr_ok: bool| {
        got.push(format!(
            "{name}|{ptr_ok}|{}|{}|{:?}",
            s.size(),
            s.is_empty(),
            take_errors()
        ));
    };
    let d: Span<'_, i32> = Span::new();
    row("Span()", d, d.ptr().is_null());
    // SAFETY: a null pointer (recovered as empty), then a valid one.
    let n: Span<'_, i32> = unsafe { Span::from_raw(core::ptr::null(), 5) };
    row("Span(nullptr, 5)", n, n.ptr().is_null());
    let z: Span<'_, i32> = unsafe { Span::from_raw(core::ptr::null(), 0) };
    row("Span(nullptr, 0)", z, z.ptr().is_null());
    let o = unsafe { Span::from_raw(&raw const ONE, 1) };
    row("Span(&one, 1)", o, o.ptr() == &raw const ONE);

    let case = if cfg!(feature = "debug-features") {
        "ctor"
    } else {
        "release_ctor"
    };
    let exp: Vec<String> = rows(case)
        .iter()
        .map(|r| {
            let r = as_list(r);
            format!(
                "{}|{}|{}|{}|{:?}",
                as_string(&r[0]),
                as_bool(&r[1]),
                as_u64(&r[2]),
                as_bool(&r[3]),
                recs_of(&r[4])
            )
        })
        .collect();
    assert_eq!(got, exp);
}

#[test]
fn from_array_matches_cpp() {
    // `from_array` for the C++ types that are not characters, `from_string_literal` for
    // `char`, `char16_t`, `char32_t` and `wchar_t` (string literals keep their `\0`).
    let got: Vec<(&str, u64)> = vec![
        ("int[6]", Span::from_array(&[0i32, 1, 2, 3, 4, 5]).size()),
        ("uint32_t{1, 2, 0}", Span::from_array(&[1u32, 2, 0]).size()),
        ("uint8_t{1, 0}", Span::from_array(&[1u8, 0]).size()),
        ("char \"abc\"", Span::from_string_literal(b"abc\0").size()),
        ("char \"\"", Span::from_string_literal(b"\0").size()),
        ("char{'a', 'b'}", Span::from_string_literal(b"ab").size()),
        ("char{'a', 0}", Span::from_string_literal(b"a\0").size()),
        (
            "char{'a', 0, 0}",
            Span::from_string_literal(b"a\0\0").size(),
        ),
        ("char{0}", Span::from_string_literal(b"\0").size()),
        (
            "char16_t u\"ab\"",
            Span::from_string_literal(&[b'a' as u16, b'b' as u16, 0]).size(),
        ),
        (
            "char32_t U\"122345\"",
            Span::from_string_literal(&u32_literal(b"122345\0")).size(),
        ),
        (
            "char32_t U\"\"",
            Span::from_string_literal(&u32_literal(b"\0")).size(),
        ),
        (
            "wchar_t L\"ab\"",
            Span::from_string_literal(&u32_literal(b"ab\0")).size(),
        ),
    ];
    let exp: Vec<(String, u64)> = rows("from_array")
        .iter()
        .map(|r| {
            let r = as_list(r);
            (as_string(&r[0]), as_u64(&r[1]))
        })
        .collect();
    let got: Vec<(String, u64)> = got.into_iter().map(|(n, v)| (n.to_owned(), v)).collect();
    assert_eq!(got, exp);
}

// --- algorithms ----------------------------------------------------------------------------

#[test]
fn find_matches_cpp() {
    let s = Span::from_array(&DATA);
    let rows = rows("find");
    assert_eq!(rows.len(), 5 * 9);
    for r in &rows {
        let r = as_list(r);
        let (v, f) = (as_int(&r[0]) as i32, as_u64(&r[1]));
        assert_eq!(s.find(&v, f), as_int(&r[2]), "find({v}, {f})");
    }
}

/// The oracle's patterns.
fn patterns() -> Vec<Vec<i32>> {
    vec![
        vec![1, 5],
        vec![5, 3, 5],
        vec![3],
        vec![],
        vec![9, 2, 6],
        vec![4, 1, 5, 9],
        DATA.to_vec(),
        vec![7],
        vec![5],
    ]
}

#[test]
fn find_sequence_matches_cpp() {
    let s = Span::from_array(&DATA);
    let pats = patterns();
    let rows = rows("find_sequence");
    assert_eq!(rows.len(), pats.len() * 8);
    for r in &rows {
        let r = as_list(r);
        let (p, f) = (as_u64(&r[0]) as usize, as_u64(&r[1]));
        let pat = Span::from_slice(&pats[p]);
        assert_eq!(
            s.find_sequence(&pat, f),
            as_int(&r[2]),
            "pattern {p} from {f}"
        );
    }
}

#[test]
fn rfind_matches_cpp() {
    let s = Span::from_array(&DATA);
    let rows = rows("rfind");
    assert_eq!(rows.len(), 5 * 12 + 1);
    for r in &rows {
        let r = as_list(r);
        let v = as_int(&r[0]) as i32;
        let got = if tag(&r[1]) == "int" {
            s.rfind(&v, as_u64(&r[1]))
        } else if as_string(&r[1]) == "rfind(val)" {
            s.rfind_from_end(&v)
        } else {
            assert_eq!(as_string(&r[1]), "empty rfind(val)");
            if DEV_ENABLED {
                // `rfind(p_val, size() - 1)` on an empty span fails `DEV_ASSERT(p_from <
                // size())`: the oracle build has no DEV_ENABLED (see `dev_rfind`).
                continue;
            }
            Span::<i32>::new().rfind_from_end(&v)
        };
        assert_eq!(got, as_int(&r[2]), "{r:?}");
    }
}

#[test]
fn rfind_sequence_matches_cpp() {
    let s = Span::from_array(&DATA);
    let pats = patterns();
    let rows = rows("rfind_sequence");
    let mut n = 0;
    for r in &rows {
        let r = as_list(r);
        if tag(&r[0]) == "String" {
            assert_eq!(as_string(&r[0]), "longer");
            let longer = [3, 1, 4, 1, 5, 9, 2, 6, 5, 3, 5, 8];
            let got = s.rfind_sequence_from_end(&Span::from_array(&longer));
            assert_eq!(got, as_int(&r[2]), "longer pattern");
            continue;
        }
        let p = as_u64(&r[0]) as usize;
        let pat = Span::from_slice(&pats[p]);
        let got = if tag(&r[1]) == "int" {
            s.rfind_sequence(&pat, as_u64(&r[1]))
        } else {
            s.rfind_sequence_from_end(&pat)
        };
        assert_eq!(got, as_int(&r[2]), "{r:?}");
        n += 1;
    }
    assert!(n > pats.len());
}

#[test]
fn count_matches_cpp() {
    let s = Span::from_array(&DATA);
    let rows = rows("count");
    assert_eq!(rows.len(), 12);
    for r in &rows {
        let r = as_list(r);
        let got = if tag(&r[0]) == "int" {
            s.count(&(as_int(&r[0]) as i32))
        } else {
            Span::<i32>::new().count(&1)
        };
        assert_eq!(got, as_u64(&r[1]), "{r:?}");
    }
}

struct Greater;
impl Compare<i32> for Greater {
    fn compare(&self, a: &i32, b: &i32) -> bool {
        a > b
    }
}

#[test]
fn bisect_matches_cpp() {
    const ASC: [i32; 9] = [1, 2, 2, 2, 3, 5, 8, 8, 13];
    const DESC: [i32; 9] = [13, 8, 8, 5, 3, 2, 2, 2, 1];
    let rows = rows("bisect");
    assert_eq!(rows.len(), 8 * 2 * 2 + 1);
    for r in &rows {
        let r = as_list(r);
        let (kind, v, before) = (as_string(&r[0]), as_int(&r[1]) as i32, as_bool(&r[2]));
        let got = match kind.as_str() {
            "default" => Span::from_array(&ASC).bisect_default(&v, before),
            "greater" => Span::from_array(&DESC).bisect(&v, before, Greater),
            "empty" => Span::<i32>::new().bisect_default(&v, before),
            k => panic!("{k}"),
        };
        assert_eq!(got, as_u64(&r[3]), "{r:?}");
    }
}

#[test]
fn max_matches_cpp() {
    let v = rows("max");
    assert_eq!(
        Span::from_array(&[3, 9, 2, 9, -1]).max() as i64,
        as_int(&v[0])
    );
    assert_eq!(Span::from_array(&[-5]).max() as i64, as_int(&v[1]));
    let c = Span::from_array(&[1.0, f64::NAN, 3.0]).max();
    let d = Span::from_array(&[f64::NAN, 1.0]).max();
    let e = Span::from_array(&[-0.0, 0.0f64]).max();
    assert_eq!(c.to_bits(), as_float(&v[2]).to_bits());
    assert_eq!(d.to_bits(), as_float(&v[3]).to_bits());
    assert_eq!(e.to_bits(), as_float(&v[4]).to_bits());
}

#[test]
fn reinterpret_matches_cpp() {
    install();
    take_errors();
    const W: [u32; 3] = [0x04030201, 0x08070605, 0x0c0b0a09];
    let s = Span::from_array(&W);
    // SAFETY: integers of any bit pattern; `W` is aligned for u32, hence for u8 and u16;
    // the u64 view reads 8 bytes of the 12 (one element), aligned as `W` happens to be.
    let (b, h) = unsafe { (s.reinterpret::<u8>(), s.reinterpret::<u16>()) };
    let v = rows("reinterpret");
    let bytes: Vec<u64> = b.into_iter().map(|&x| x as u64).collect();
    let halves: Vec<u64> = h.into_iter().map(|&x| x as u64).collect();
    assert_eq!(bytes, as_list(&v[0]).iter().map(as_u64).collect::<Vec<_>>());
    assert_eq!(
        halves,
        as_list(&v[1]).iter().map(as_u64).collect::<Vec<_>>()
    );
    // The u64 view: its size, and its element read without alignment assumptions.
    let q_len = s.size().wrapping_mul(4) / 8;
    assert_eq!(q_len, as_u64(&v[2]));
    let q0 = unsafe { (s.ptr() as *const u64).read_unaligned() };
    assert_eq!(q0, as_u64(&v[3]));
    assert!(take_errors().is_empty() && as_list(&v[4]).is_empty());
}

#[test]
fn equality_matches_cpp() {
    let nan = [f64::NAN];
    let got: Vec<(&str, bool, bool)> = vec![
        {
            let (a, b) = (Span::from_array(&[1, 2, 3]), Span::from_array(&[1, 2, 3]));
            ("int == int", a == b, a != b)
        },
        {
            let (a, b) = (Span::from_array(&[1, 2, 3]), Span::from_array(&[1, 2]));
            ("int[3] == int[2]", a == b, a != b)
        },
        {
            let (a, b) = (
                Span::from_array(&[1i32, 2, 3]),
                Span::from_array(&[1i64, 2, 3]),
            );
            ("int == int64", a == b, a != b)
        },
        {
            let (a, b) = (Span::from_array(&[255u8]), Span::from_array(&[-1i8]));
            ("uint8 255 == int8 -1", a == b, a != b)
        },
        {
            let (a, b) = (Span::from_array(&[-1i32]), Span::from_array(&[-1i8]));
            ("int -1 == int8 -1", a == b, a != b)
        },
        {
            let (a, b) = (Span::from_array(&[0.0f32]), Span::from_array(&[-0.0f64]));
            ("float 0 == double -0", a == b, a != b)
        },
        {
            let (a, b) = (Span::from_array(&nan), Span::from_array(&nan));
            ("double NaN == double NaN", a == b, a != b)
        },
        {
            let (a, b) = (Span::from_array(&[0.5f32]), Span::from_array(&[0.5f64]));
            ("float 0.5 == double 0.5", a == b, a != b)
        },
        {
            let (a, b) = (Span::from_array(&[0.1f32]), Span::from_array(&[0.1f64]));
            ("float 0.1 == double 0.1", a == b, a != b)
        },
        {
            let (a, b): (Span<'_, i32>, Span<'_, i32>) = (Span::new(), Span::new());
            ("empty == empty", a == b, a != b)
        },
        {
            let abc = u32_literal(b"abc\0");
            let a = Span::from_string_literal(&abc);
            // SAFETY: bytes as bytes.
            let b = unsafe { Span::from_string_literal(b"abc\0").reinterpret::<u8>() };
            ("char32 U\"abc\" == uint8 \"abc\"", a == b, a != b)
        },
    ];
    let exp: Vec<(String, bool, bool)> = rows("equality")
        .iter()
        .map(|r| {
            let r = as_list(r);
            (as_string(&r[0]), as_bool(&r[1]), as_bool(&r[2]))
        })
        .collect();
    let got: Vec<(String, bool, bool)> = got
        .into_iter()
        .map(|(n, e, ne)| (n.to_owned(), e, ne))
        .collect();
    assert_eq!(got, exp);
}

#[test]
fn index_out_of_bounds_matches_cpp() {
    let v = rows("index_out_of_bounds");
    check_trap("index_out_of_bounds", &v);
}

#[test]
#[cfg(target_arch = "x86_64")]
fn layout_matches_cpp() {
    let v = rows("layout");
    assert_eq!(
        (
            size_of::<Span<'_, i32>>() as u64,
            align_of::<Span<'_, i32>>() as u64
        ),
        (as_u64(&v[0]), as_u64(&v[1]))
    );
}

// --- DEV_ENABLED ---------------------------------------------------------------------------

#[test]
fn dev_asserts_match_cpp_dev_oracle() {
    if !DEV_ENABLED {
        return; // the oracle build has no DEV_ENABLED: see the module documentation
    }
    install();
    take_errors();
    let s = Span::from_array(&DATA);
    let v = rows("dev_ok");
    assert_eq!(s.rfind(&1, 10), as_int(&v[0]));
    assert_eq!(
        s.rfind_sequence(&Span::from_array(&[5, 3]), 9),
        as_int(&v[1])
    );
    assert_eq!(s.max() as i64, as_int(&v[2]));
    assert!(take_errors().is_empty() && as_list(&v[3]).is_empty());
    for case in ["dev_rfind", "dev_rfind_sequence", "dev_max"] {
        check_trap(case, &rows(case));
    }
}

// --- C++ TEST_CASEs (tests/core/templates/test_span.cpp) -----------------------------------

// @godot-test: [Span] Constexpr Validators
#[test]
fn cpp_doctest_constexpr_validators() {
    const SPAN_EMPTY: Span<'static, u16> = Span::new();
    const _: () = assert!(SPAN_EMPTY.ptr().is_null());
    const _: () = assert!(SPAN_EMPTY.size() == 0);
    const _: () = assert!(SPAN_EMPTY.is_empty());

    static VALUE: u16 = 5;
    // SAFETY: a static.
    let span_value = unsafe { Span::from_raw(&raw const VALUE, 1) };
    assert!(span_value.ptr() == &raw const VALUE);
    assert_eq!(span_value.size(), 1);
    assert!(!span_value.is_empty());

    const INTS: [i32; 6] = [0, 1, 2, 3, 4, 5];
    const SPAN_ARRAY: Span<'static, i32> = Span::from_array(&INTS);
    const _: () = assert!(SPAN_ARRAY.size() == 6);
    const _: () = assert!(!SPAN_ARRAY.is_empty());
    assert_eq!(SPAN_ARRAY[0], 0);
    assert_eq!(SPAN_ARRAY[SPAN_ARRAY.size() - 1], 5);

    // `constexpr Span<char32_t> span_string = U"122345";`
    const U_122345: [char32_t; 7] = u32_literal(b"122345\0");
    let span_string = Span::from_string_literal(&U_122345);
    assert_eq!(span_string.size(), 6);
    assert!(!span_string.is_empty());
    assert_eq!(span_string[0], b'1' as char32_t);
    assert_eq!(span_string[span_string.size() - 1], b'5' as char32_t);

    assert_eq!(span_string, span_string); // Same identity / ptr.
    const U_1223456: [char32_t; 8] = u32_literal(b"1223456\0");
    // SAFETY: 6 of the 8 elements.
    assert_eq!(span_string, unsafe {
        Span::from_raw(U_1223456.as_ptr(), 6)
    }); // Different ptr.
    // SAFETY: bytes as bytes.
    assert_eq!(span_string, unsafe {
        Span::from_string_literal(b"122345\0").reinterpret::<u8>()
    }); // Different type.

    for (idx, chr) in span_string.into_iter().enumerate() {
        assert_eq!(*chr, span_string[idx as u64]);
    }
}

fn floating_point_equality_case<T: Copy + PartialEq + core::fmt::Debug>(
    zero: T,
    neg_zero: T,
    nan: T,
) {
    let positive_zero = [zero];
    let negative_zero = [neg_zero];
    assert_eq!(
        Span::from_array(&positive_zero),
        Span::from_array(&negative_zero)
    );

    let nan = [nan];
    assert_ne!(Span::from_array(&nan), Span::from_array(&nan));
}

// @godot-test: [Span] Floating-point equality
#[test]
fn cpp_doctest_floating_point_equality() {
    floating_point_equality_case::<f32>(0.0, -0.0, f32::NAN);
    floating_point_equality_case::<f64>(0.0, -0.0, f64::NAN);
}

// --- accesses that the C++ does not check (UB without DEV_ENABLED): Rust panics (ADR-0024) --

/// `rfind(p_val, p_from)` with `size() <= p_from`: the C++ reads `ptr()[p_from]` (UB).
#[cfg(not(feature = "dev"))]
#[test]
#[should_panic(expected = "index out of bounds: the len is 11 but the index is 11")]
fn rfind_past_the_end_panics() {
    let s = Span::from_array(&DATA);
    let _ = s.rfind(&1, std::hint::black_box(11));
}

/// `rfind_sequence(p_span, p_from)` with `p_from + p_span.size() > size()`: the C++ compares
/// memory past the end of the span (UB).
#[cfg(not(feature = "dev"))]
#[test]
#[should_panic(expected = "range end index 2 out of range for slice of length 1")]
fn rfind_sequence_past_the_end_panics() {
    const PAT: [i32; 2] = [5, 3];
    let s = Span::from_array(&DATA);
    let _ = s.rfind_sequence(&Span::from_array(&PAT), std::hint::black_box(10));
}

/// `max()` on an empty span: the C++ reads `_ptr[0]` (UB).
#[cfg(not(feature = "dev"))]
#[test]
#[should_panic(expected = "index out of bounds: the len is 0 but the index is 0")]
fn max_of_empty_span_panics() {
    let e: Span<'_, i32> = Span::new();
    let _ = e.max();
}
