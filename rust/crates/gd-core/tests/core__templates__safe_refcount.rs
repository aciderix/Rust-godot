//! Parity tests for unit core/templates/safe_refcount.
//! Goldens: port/golden/core__templates__safe_refcount/ from the standalone C++ oracle
//! port/oracle/standalone/core__templates__safe_refcount.cpp (every SafeNumeric operation
//! for each integer type at MIN/MAX, floats, an enum, SafeFlag, SafeRefCount, layouts) and
//! its DEV_ENABLED variant core__templates__safe_refcount.dev.cpp (`dev_*.json`:
//! SafeRefCount::_check_unref_safety, records + signal of the trap).
//! The C++ tree has no doctest TEST_CASE for this unit.
//! Run the DEV_ENABLED part with `cargo test -p gd-core --features dev`.
// @godot-unit: core/templates/safe_refcount

use gd_core::core_globals::CoreGlobals;
use gd_core::error::error_macros::{
    DEV_ENABLED, ErrorHandlerList, ErrorHandlerType, add_error_handler,
};
use gd_core::templates::safe_refcount::{
    SafeFlag, SafeNumeric, SafeNumericCount, SafeNumericInt, SafeNumericType, SafeRefCount,
};
use gd_parity::{Value, as_bool, as_float, as_int, as_list, as_string, as_u64, golden, tag};
use std::fmt::Debug;
use std::sync::atomic::Ordering;

const UNIT: &str = "core/templates/safe_refcount";

// The oracle compiles the same type-pun guarantees.
gd_core::safe_numeric_type_pun_guarantees!(u32);
gd_core::safe_numeric_type_pun_guarantees!(u64);
gd_core::safe_numeric_type_pun_guarantees!(i32);
gd_core::safe_numeric_type_pun_guarantees!(f32);
gd_core::safe_flag_type_pun_guarantees!();

fn value(case: &str) -> Vec<Value> {
    as_list(&golden(UNIT, case)["value"]).clone()
}

// --- integers -------------------------------------------------------------------------

trait GInt: SafeNumericInt + PartialOrd + Debug {
    fn from_g(v: &Value) -> Self;
}
macro_rules! gint {
    ($conv:ident: $($t:ty),*) => { $(
        impl GInt for $t {
            fn from_g(v: &Value) -> Self {
                $conv(v) as $t
            }
        }
    )* };
}
gint!(as_int: i8, i16, i32, i64, isize);
gint!(as_u64: u8, u16, u32, u64, usize);

fn pair<T: GInt>(v: &Value) -> (T, T) {
    let l = as_list(v);
    (T::from_g(&l[0]), T::from_g(&l[1]))
}

type Op0<T> = (&'static str, fn(&SafeNumeric<T>) -> T);
type Op1<T> = (&'static str, fn(&SafeNumeric<T>, T) -> T);

/// Golden row: [init, get, [ret, get] x 5 (increment, postincrement, decrement,
/// postdecrement, conditional_increment), then per argument a: [a, [ret, get] x 8 (add,
/// postadd, sub, postsub, bit_or, bit_and, bit_xor, exchange_if_greater), get after set(a)]].
fn check_int<T: GInt>(case: &str) {
    let top = value(case);
    assert_eq!(
        SafeNumeric::<T>::default().get(),
        T::from_g(&top[0]),
        "{case}: default"
    );
    let ops0: [Op0<T>; 5] = [
        ("increment", SafeNumeric::<T>::increment),
        ("postincrement", SafeNumeric::<T>::postincrement),
        ("decrement", SafeNumeric::<T>::decrement),
        ("postdecrement", SafeNumeric::<T>::postdecrement),
        (
            "conditional_increment",
            SafeNumeric::<T>::conditional_increment,
        ),
    ];
    let ops1: [Op1<T>; 8] = [
        ("add", SafeNumeric::<T>::add),
        ("postadd", SafeNumeric::<T>::postadd),
        ("sub", SafeNumeric::<T>::sub),
        ("postsub", SafeNumeric::<T>::postsub),
        ("bit_or", SafeNumeric::<T>::bit_or),
        ("bit_and", SafeNumeric::<T>::bit_and),
        ("bit_xor", SafeNumeric::<T>::bit_xor),
        ("exchange_if_greater", SafeNumeric::<T>::exchange_if_greater),
    ];
    let rows = as_list(&top[1]);
    assert!(!rows.is_empty());
    for row in rows {
        let r = as_list(row);
        let v = T::from_g(&r[0]);
        let ctx = format!("{case} init={v:?}");
        assert_eq!(SafeNumeric::new(v).get(), T::from_g(&r[1]), "{ctx} get");
        for (i, (name, op)) in ops0.iter().enumerate() {
            let n = SafeNumeric::new(v);
            let ret = op(&n);
            assert_eq!((ret, n.get()), pair::<T>(&r[2 + i]), "{ctx} {name}");
        }
        assert_eq!(r.len(), 7 + rows.len(), "{ctx}: one entry per argument");
        for ra in &r[7..] {
            let ra = as_list(ra);
            let a = T::from_g(&ra[0]);
            for (i, (name, op)) in ops1.iter().enumerate() {
                let n = SafeNumeric::new(v);
                let ret = op(&n, a);
                assert_eq!((ret, n.get()), pair::<T>(&ra[1 + i]), "{ctx} {name}({a:?})");
            }
            let n = SafeNumeric::new(v);
            n.set(a);
            assert_eq!(n.get(), T::from_g(&ra[9]), "{ctx} set({a:?})");
        }
    }
}

#[test]
fn numeric_integers_match_cpp() {
    check_int::<u8>("numeric_u8");
    check_int::<i8>("numeric_i8");
    check_int::<u16>("numeric_u16");
    check_int::<i16>("numeric_i16");
    check_int::<u32>("numeric_u32");
    check_int::<i32>("numeric_i32");
    check_int::<u64>("numeric_u64");
    check_int::<i64>("numeric_i64");
    // size_t is 64-bit on the oracle's platform.
    #[cfg(target_pointer_width = "64")]
    check_int::<usize>("numeric_usize");
}

#[test]
fn numeric_const_initialization() {
    // `static SafeNumeric<uint64_t> x;` (core/os/memory.cpp) needs a constant initializer.
    static ZERO: SafeNumeric<u64> = SafeNumeric::new(0);
    static NEG: SafeNumeric<i32> = SafeNumeric::new(-7);
    static FL: SafeNumeric<f32> = SafeNumeric::new(-1.0);
    static RC: SafeRefCount = SafeRefCount::new();
    static FLAG: SafeFlag = SafeFlag::new(true);
    assert_eq!(ZERO.get(), 0);
    assert_eq!(NEG.add(10), 3);
    assert_eq!(FL.get().to_bits(), (-1.0f32).to_bits());
    assert_eq!(RC.get(), 0);
    assert!(FLAG.is_set());
}

// --- floats (gnu++17: no fetch_add for std::atomic<float>) --------------------------------

trait GFloat: SafeNumericCount + PartialOrd + Debug {
    fn from_g(v: &Value) -> Self;
    fn bits(self) -> u64;
}
impl GFloat for f32 {
    fn from_g(v: &Value) -> f32 {
        f32::from_bits(as_u64(v) as u32) // the oracle encodes float bits
    }
    fn bits(self) -> u64 {
        self.to_bits() as u64
    }
}
impl GFloat for f64 {
    fn from_g(v: &Value) -> f64 {
        as_float(v)
    }
    fn bits(self) -> u64 {
        self.to_bits()
    }
}

fn fbits<T: GFloat>(v: &Value) -> u64 {
    T::from_g(v).bits()
}

/// Golden row: [init, get, [ret, get] of conditional_increment, then per argument a:
/// [a, [ret, get] of exchange_if_greater, get after set(a)]].
fn check_float<T: GFloat>(case: &str) {
    let top = value(case);
    assert_eq!(
        SafeNumeric::<T>::default().get().bits(),
        fbits::<T>(&top[0]),
        "{case}: default"
    );
    let rows = as_list(&top[1]);
    assert!(!rows.is_empty(), "{case}: no rows");
    for row in rows {
        let r = as_list(row);
        let v = T::from_g(&r[0]);
        let ctx = format!("{case} init={v:?}");
        // The arguments are the same values as the initial values.
        assert_eq!(r.len(), 3 + rows.len(), "{ctx}: one entry per argument");
        assert_eq!(
            SafeNumeric::new(v).get().bits(),
            fbits::<T>(&r[1]),
            "{ctx} get"
        );
        let n = SafeNumeric::new(v);
        let ret = n.conditional_increment();
        let exp = as_list(&r[2]);
        assert_eq!(
            (ret.bits(), n.get().bits()),
            (fbits::<T>(&exp[0]), fbits::<T>(&exp[1])),
            "{ctx} conditional_increment"
        );
        for ra in &r[3..] {
            let ra = as_list(ra);
            let a = T::from_g(&ra[0]);
            let n = SafeNumeric::new(v);
            let ret = n.exchange_if_greater(a);
            let exp = as_list(&ra[1]);
            assert_eq!(
                (ret.bits(), n.get().bits()),
                (fbits::<T>(&exp[0]), fbits::<T>(&exp[1])),
                "{ctx} exchange_if_greater({a:?})"
            );
            let n = SafeNumeric::new(v);
            n.set(a);
            assert_eq!(n.get().bits(), fbits::<T>(&ra[2]), "{ctx} set({a:?})");
        }
    }
}

#[test]
fn numeric_floats_match_cpp() {
    check_float::<f32>("numeric_f32");
    check_float::<f64>("numeric_f64");
}

// --- enums ----------------------------------------------------------------------------

/// The oracle's `enum OracleEnum` (unscoped, underlying type int).
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
#[repr(i32)]
enum OracleEnum {
    Neg = -2,
    Zero = 0,
    One = 1,
    Big = 1000,
}

// SAFETY: `#[repr(i32)]`: same size as `i32`, `to_repr` is the discriminant (its object
// representation) and `from_repr` accepts every discriminant.
unsafe impl SafeNumericType for OracleEnum {
    type Repr = i32;
    const ZERO: Self = OracleEnum::Zero;
    fn to_repr(self) -> i32 {
        self as i32
    }
    fn from_repr(repr: i32) -> Self {
        match repr {
            -2 => OracleEnum::Neg,
            0 => OracleEnum::Zero,
            1 => OracleEnum::One,
            1000 => OracleEnum::Big,
            _ => unreachable!("only discriminants are stored"),
        }
    }
}

#[test]
fn numeric_enum_matches_cpp() {
    let top = value("numeric_enum");
    let e = |v: &Value| OracleEnum::from_repr(as_int(v) as i32);
    assert_eq!(SafeNumeric::<OracleEnum>::default().get(), e(&top[0]));
    let rows = as_list(&top[1]);
    assert_eq!(
        rows.len(),
        4 * 4,
        "every (value, argument) pair of the oracle"
    );
    for row in rows {
        let r = as_list(row);
        let (v, a) = (e(&r[0]), e(&r[1]));
        let n = SafeNumeric::new(v);
        assert_eq!(n.get(), e(&r[2]), "{v:?} get");
        assert_eq!(
            n.exchange_if_greater(a),
            e(&r[3]),
            "{v:?} exchange_if_greater({a:?})"
        );
        assert_eq!(n.get(), e(&r[4]), "{v:?} after exchange_if_greater({a:?})");
        let s = SafeNumeric::new(v);
        s.set(a);
        assert_eq!(s.get(), e(&r[5]), "{v:?} set({a:?})");
    }
}

// --- SafeFlag, SafeRefCount ---------------------------------------------------------------

#[test]
fn flag_matches_cpp() {
    let steps = value("flag");
    let mut got: Vec<(String, bool, bool)> = Vec::new();
    let d = SafeFlag::default();
    let t = SafeFlag::new(true);
    let f = SafeFlag::default();
    let mut step = |name: &str, ret: bool| got.push((name.into(), ret, f.is_set()));
    step("set_if_clear", f.set_if_clear());
    step("set_if_clear", f.set_if_clear());
    step("clear_if_set", f.clear_if_set());
    step("clear_if_set", f.clear_if_set());
    for (name, op) in [
        ("set", (|f: &SafeFlag| f.set()) as fn(&SafeFlag)),
        ("set", |f| f.set()),
        ("clear", |f| f.clear()),
        ("clear", |f| f.clear()),
        ("set_to_true", |f| f.set_to(true)),
        ("set_to_true", |f| f.set_to(true)),
        ("set_to_false", |f| f.set_to(false)),
        ("set_to_false", |f| f.set_to(false)),
    ] {
        op(&f);
        step(name, true);
    }
    let first = as_list(&steps[0]);
    assert_eq!(as_string(&first[0]), "default");
    assert_eq!(
        (d.is_set(), t.is_set()),
        (as_bool(&first[1]), as_bool(&first[2]))
    );
    let exp: Vec<(String, bool, bool)> = steps[1..]
        .iter()
        .map(|s| {
            let s = as_list(s);
            (as_string(&s[0]), as_bool(&s[1]), as_bool(&s[2]))
        })
        .collect();
    assert_eq!(got, exp);
}

#[test]
fn refcount_matches_cpp() {
    // Without DEV_ENABLED a zero count is not checked: unref wraps (see the golden).
    if DEV_ENABLED {
        return; // the misuse steps would trap: covered by the dev tests below
    }
    let rc = SafeRefCount::default();
    let mut got: Vec<(String, u64, u32)> = Vec::new();
    let mut step = |rc: &SafeRefCount, name: &str, ret: u64| got.push((name.into(), ret, rc.get()));
    step(&rc, "default", 1);
    rc.init(1);
    step(&rc, "init()", 1);
    let r = rc.r#ref();
    step(&rc, "ref", r as u64);
    let r = rc.refval();
    step(&rc, "refval", r as u64);
    let r = rc.unref();
    step(&rc, "unref", r as u64);
    let r = rc.unrefval();
    step(&rc, "unrefval", r as u64);
    let r = rc.unref();
    step(&rc, "unref", r as u64);
    let r = rc.r#ref();
    step(&rc, "ref", r as u64);
    let r = rc.refval();
    step(&rc, "refval", r as u64);
    let r = rc.unref();
    step(&rc, "unref", r as u64);
    let r = rc.unrefval();
    step(&rc, "unrefval", r as u64);
    rc.init(5);
    step(&rc, "init(5)", 1);
    let r = rc.refval();
    step(&rc, "refval", r as u64);
    rc.init(u32::MAX);
    step(&rc, "init(UINT32_MAX)", 1);
    let r = rc.r#ref();
    step(&rc, "ref", r as u64);
    let r = rc.refval();
    step(&rc, "refval", r as u64);
    rc.init(u32::MAX);
    step(&rc, "init(UINT32_MAX)", 1);
    let r = rc.refval();
    step(&rc, "refval", r as u64);
    rc.init(0);
    step(&rc, "init(0)", 1);
    let r = rc.unrefval();
    step(&rc, "unrefval", r as u64);
    let exp: Vec<(String, u64, u32)> = value("refcount")
        .iter()
        .map(|s| {
            let s = as_list(s);
            let ret = if tag(&s[1]) == "bool" {
                as_bool(&s[1]) as u64
            } else {
                as_u64(&s[1])
            };
            (as_string(&s[0]), ret, as_u64(&s[2]) as u32)
        })
        .collect();
    assert_eq!(got, exp);
}

#[test]
#[cfg(target_arch = "x86_64")]
fn layout_matches_cpp() {
    use std::mem::{align_of, needs_drop, size_of};
    fn row<T>(name: &str) -> (String, u64, u64, bool) {
        (
            name.into(),
            size_of::<T>() as u64,
            align_of::<T>() as u64,
            !needs_drop::<T>(),
        )
    }
    let got = vec![
        row::<SafeNumeric<u8>>("SafeNumeric<uint8_t>"),
        row::<SafeNumeric<i16>>("SafeNumeric<int16_t>"),
        row::<SafeNumeric<u32>>("SafeNumeric<uint32_t>"),
        row::<SafeNumeric<i32>>("SafeNumeric<int>"),
        row::<SafeNumeric<u64>>("SafeNumeric<uint64_t>"),
        row::<SafeNumeric<usize>>("SafeNumeric<size_t>"),
        row::<SafeNumeric<f32>>("SafeNumeric<float>"),
        row::<SafeNumeric<f64>>("SafeNumeric<double>"),
        row::<SafeNumeric<OracleEnum>>("SafeNumeric<OracleEnum>"),
        row::<SafeFlag>("SafeFlag"),
        row::<SafeRefCount>("SafeRefCount"),
    ];
    let exp: Vec<(String, u64, u64, bool)> = value("layout")
        .iter()
        .map(|r| {
            let r = as_list(r);
            (
                as_string(&r[0]),
                as_u64(&r[1]),
                as_u64(&r[2]),
                as_bool(&r[3]),
            )
        })
        .collect();
    assert_eq!(got, exp);
}

// --- DEV_ENABLED: SafeRefCount::_check_unref_safety ---------------------------------------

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

fn print_handler(
    _ud: *mut std::ffi::c_void,
    function: &str,
    _file: &str,
    _line: i32,
    error: &str,
    message: &str,
    ed: bool,
    t: ErrorHandlerType,
) {
    use std::io::Write;
    let mut o = std::io::stdout().lock();
    // One line per record: escape the newlines of the message.
    let rec = format!("{function}|{error}|{message}|{ed}|{}", t as i64).replace('\n', "\\n");
    let _ = writeln!(o, "REC {rec}");
    let _ = o.flush();
}

/// Child side of [`in_child`] (a no-op test in the normal run).
#[test]
fn trap_child() {
    let Some(case) = std::env::var_os("GD_TRAP_CHILD") else {
        return;
    };
    CoreGlobals::print_ready.store(true, Ordering::Relaxed);
    let h = Box::leak(Box::new(ErrorHandlerList {
        errfunc: Some(print_handler),
        ..Default::default()
    }));
    // SAFETY: the handler entry is leaked, so it outlives its registration.
    unsafe { add_error_handler(h) };
    match case.to_str().unwrap() {
        "dev_unref_zero" => {
            let rc = SafeRefCount::new();
            rc.unref();
        }
        "dev_unrefval_zero" => {
            let rc = SafeRefCount::new();
            rc.init(0);
            rc.unrefval();
        }
        c => panic!("unknown case {c}"),
    }
}

/// Runs `case` in a child copy of this test binary; returns its records and the
/// terminating signal (or -1).
fn in_child(case: &str) -> (Vec<String>, i32) {
    use std::os::unix::process::ExitStatusExt;
    let out = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "trap_child", "--nocapture", "--test-threads=1"])
        .env("GD_TRAP_CHILD", case)
        .output()
        .unwrap();
    let recs = String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|l| l.find("REC ").map(|i| l[i + 4..].replace("\\n", "\n")))
        .collect();
    (recs, out.status.signal().unwrap_or(-1))
}

#[test]
fn dev_unref_checks_match_cpp_dev_oracle() {
    if !DEV_ENABLED {
        return; // the oracle build has no DEV_ENABLED: covered by refcount_matches_cpp
    }
    // Non-zero counts pass the check silently.
    let ok = value("dev_unref_ok");
    let rc = SafeRefCount::new();
    rc.init(2);
    assert_eq!(rc.unref(), as_bool(&ok[0]));
    assert_eq!(rc.unrefval() as u64, as_u64(&ok[1]));
    assert_eq!(rc.get() as u64, as_u64(&ok[2]));
    assert!(as_list(&ok[3]).is_empty());
    for case in ["dev_unref_zero", "dev_unrefval_zero"] {
        let v = value(case);
        let (got, sig) = in_child(case);
        assert_eq!(got, recs_of(&v[0]), "{case}: records before the trap");
        if cfg!(any(target_arch = "x86", target_arch = "x86_64")) {
            // The golden was produced on x86_64: same trap instruction, same signal.
            assert_eq!(sig as i64, as_int(&v[1]), "{case}: terminating signal");
        } else {
            assert_ne!(sig, -1, "{case}: must die from a signal");
        }
    }
}
