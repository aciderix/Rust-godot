//! Parity tests for unit core/error/error_macros.
//! Goldens:
//! - port/golden/core__error__error_macros/macro_calls.json, handler_types.json: standalone
//!   C++ oracle port/oracle/standalone/core__error__error_macros.cpp — what every macro
//!   passes to the error functions (texts, editor_notify, type, index values) and what
//!   the enclosing function returns, with mixed signed/unsigned index types;
//! - dev_*.json, crash_*.json: DEV_ENABLED variant core__error__error_macros.dev.cpp
//!   (DEV_ASSERT / DEV_CHECK_ONCE, and the records + signal of GENERATE_TRAP());
//! - stderr_errors.json: real engine output (GDScript oracle with stderr capture) for the
//!   index-error formatting done in error_macros.cpp and the type prefixes.
//!
//! The C++ tree has no doctest TEST_CASE for this unit.
// @godot-unit: core/error/error_macros

use gd_core::core_globals::CoreGlobals;
use gd_core::error::Error;
use gd_core::error::error_macros::*;
use gd_core::*;
use gd_parity::{Value, as_bool, as_int, as_list, as_string, golden, tag};
use std::sync::Mutex;
use std::sync::atomic::Ordering;
use std::thread::ThreadId;

const UNIT: &str = "core/error/error_macros";

#[derive(Debug, PartialEq, Clone)]
enum Rec {
    Error {
        function: String,
        error: String,
        message: String,
        ed: bool,
        type_: i64,
    },
    Marker(String),
}

static LOG: Mutex<Vec<(ThreadId, Rec)>> = Mutex::new(Vec::new());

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
    let rec = Rec::Error {
        function: function.into(),
        error: error.into(),
        message: message.into(),
        ed,
        type_: t as i64,
    };
    LOG.lock().unwrap().push((std::thread::current().id(), rec));
}

fn mark(s: &str) {
    LOG.lock()
        .unwrap()
        .push((std::thread::current().id(), Rec::Marker(s.into())));
}

fn take() -> Vec<Rec> {
    let me = std::thread::current().id();
    let mut log = LOG.lock().unwrap();
    let (mine, rest): (Vec<_>, Vec<_>) = log.drain(..).partition(|(t, _)| *t == me);
    *log = rest;
    mine.into_iter().map(|(_, r)| r).collect()
}

/// Registers the recording handler once for the whole test process (the C++
/// list is global: registering per test would multiply the calls).
fn install() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        CoreGlobals::print_ready.store(true, Ordering::Relaxed);
        let h = Box::leak(Box::new(ErrorHandlerList {
            errfunc: Some(handler),
            ..Default::default()
        }));
        unsafe { add_error_handler(h) };
    });
}

// The same functions as the C++ oracle (same names: FUNCTION_STR is compared).
fn f_fail_index(index: i32, size: i32) -> i32 {
    err_fail_index_v!(index => "p_index", size => "p_size", -1);
    0
}
fn f_fail_index_msg(index: i64, size: u32) -> i32 {
    err_fail_index_v_msg!(index => "p_index", size => "p_size", -1, "index msg");
    0
}
fn f_fail_index_edmsg(index: i32, size: i32) -> i32 {
    err_fail_index_v_edmsg!(index => "p_index", size => "p_size", -1, "index edmsg");
    0
}
fn f_fail_index_void(index: i32, size: i32) {
    err_fail_index!(index => "p_index", size => "p_size");
    mark("not returned");
}
fn f_fail_index_msg_void(index: i32, size: i32) {
    err_fail_index_msg!(index => "p_index", size => "p_size", "m");
    mark("not returned");
}
fn f_fail_index_edmsg_void(index: i32, size: i32) {
    err_fail_index_edmsg!(index => "p_index", size => "p_size", "m");
    mark("not returned");
}
fn f_fail_unsigned_index(index: u32, size: i32) -> i32 {
    err_fail_unsigned_index_v!(index => "p_index", size => "p_size", -1);
    0
}
fn f_fail_unsigned_index_msg(index: u64, size: u64) -> i32 {
    err_fail_unsigned_index_v_msg!(index => "p_index", size => "p_size", -1, "u msg");
    0
}
fn f_fail_unsigned_index_edmsg(index: u32, size: u32) -> i32 {
    err_fail_unsigned_index_v_edmsg!(index => "p_index", size => "p_size", -1, "u edmsg");
    0
}
fn f_fail_unsigned_index_void(index: u32, size: u32) {
    err_fail_unsigned_index!(index => "p_index", size => "p_size");
    mark("not returned");
}
fn f_fail_unsigned_index_msg_void(index: u32, size: u32) {
    err_fail_unsigned_index_msg!(index => "p_index", size => "p_size", "m");
    mark("not returned");
}
fn f_fail_unsigned_index_edmsg_void(index: u32, size: u32) {
    err_fail_unsigned_index_edmsg!(index => "p_index", size => "p_size", "m");
    mark("not returned");
}
fn f_fail_null(ptr: *const i32) -> i32 {
    err_fail_null_v!(ptr => "p_ptr", -1);
    0
}
fn f_fail_null_msg(ptr: *const i32) -> i32 {
    err_fail_null_v_msg!(ptr => "p_ptr", -1, "null msg");
    0
}
fn f_fail_null_edmsg(ptr: *const i32) -> i32 {
    err_fail_null_v_edmsg!(ptr => "p_ptr", -1, "null edmsg");
    0
}
fn f_fail_null_void(ptr: *const i32) {
    err_fail_null!(ptr => "p_ptr");
    mark("not returned");
}
fn f_fail_null_msg_void(ptr: *const i32) {
    err_fail_null_msg!(ptr => "p_ptr", "m");
    mark("not returned");
}
fn f_fail_null_edmsg_void(ptr: *const i32) {
    err_fail_null_edmsg!(ptr => "p_ptr", "m");
    mark("not returned");
}
fn f_fail_cond(x: i32) {
    err_fail_cond!(x < 0 => "p_x < 0");
    mark("not returned");
}
fn f_fail_cond_msg(x: i32) {
    err_fail_cond_msg!(x < 0 => "p_x < 0", "cond msg");
    mark("not returned");
}
fn f_fail_cond_edmsg(x: i32) {
    err_fail_cond_edmsg!(x < 0 => "p_x < 0", "cond edmsg");
    mark("not returned");
}
fn f_fail_cond_v(x: i32) -> Error {
    err_fail_cond_v!(x < 0 => "p_x < 0", Error::ErrInvalidParameter => "ERR_INVALID_PARAMETER");
    Error::Ok
}
fn f_fail_cond_v_msg(x: i32) -> Error {
    err_fail_cond_v_msg!(x < 0 => "p_x < 0", Error::ErrInvalidParameter => "ERR_INVALID_PARAMETER", "cond v msg");
    Error::Ok
}
fn f_fail_cond_v_edmsg(x: i32) -> Error {
    err_fail_cond_v_edmsg!(x < 0 => "p_x < 0", Error::ErrInvalidParameter => "ERR_INVALID_PARAMETER", "cond v edmsg");
    Error::Ok
}
fn f_continue(n: i32) -> i32 {
    let mut s = 0;
    for i in 0..n {
        err_continue!(i % 2 == 1);
        err_continue_msg!(i == 2, "continue msg");
        err_continue_edmsg!(i == 4, "continue edmsg");
        s += i;
    }
    s
}
fn f_break(n: i32, stop: i32) -> i32 {
    let mut s = 0;
    for i in 0..n {
        err_break!(i == stop => "i == p_stop");
        err_break_msg!(i == stop + 1 => "i == p_stop + 1", "break msg");
        err_break_edmsg!(i == stop + 2 => "i == p_stop + 2", "break edmsg");
        s += i;
    }
    s
}
fn f_fail() {
    err_fail!();
}
fn f_fail_msg() {
    err_fail_msg!("fail msg");
}
fn f_fail_edmsg() {
    err_fail_edmsg!("fail edmsg");
}
fn f_fail_v() -> Error {
    err_fail_v!(Error::Failed => "FAILED");
}
fn f_fail_v_msg() -> Error {
    err_fail_v_msg!(Error::Failed => "FAILED", "fail v msg");
}
fn f_fail_v_edmsg() -> Error {
    err_fail_v_edmsg!(Error::Failed => "FAILED", "fail v edmsg");
}
fn f_print() {
    err_print!("print");
    err_print_ed!("print ed");
    warn_print!("warn");
    warn_print_ed!(String::from("warn ed"));
}
fn f_once() {
    for _ in 0..3 {
        err_print_once!("print once");
        err_print_once_ed!("print once ed");
        warn_print_once!("warn once");
        warn_print_once_ed!("warn once ed");
        warn_deprecated!();
        warn_deprecated_msg!("deprecated msg");
    }
}
fn f_return_if_error(err: Error) -> Error {
    return_if_error!(err);
    Error::ErrBug
}
fn f_dev(x: i32) {
    dev_assert!(x > 0 => "p_x > 0");
    dev_check_once!(x > 0 => "p_x > 0");
}

/// Expected records of one golden step (index calls are formatted as error_macros.cpp does).
fn expected(step: &Value) -> (Vec<Rec>, i64) {
    let step = as_list(step);
    (recs_of(&step[0]), as_int(&step[1]))
}

/// Golden call records → handler records. A `"flush"` entry (`_err_flush_stdout()`,
/// only recorded by the dev oracle) has no handler call and is dropped.
fn recs_of(v: &Value) -> Vec<Rec> {
    as_list(v)
        .iter()
        .filter(|c| !(tag(c) == "String" && as_string(c) == "flush"))
        .map(|c| {
            if tag(c) == "String" {
                return Rec::Marker(as_string(c));
            }
            let c = as_list(c);
            match as_string(&c[0]).as_str() {
                "error" => Rec::Error {
                    function: as_string(&c[1]),
                    error: as_string(&c[2]),
                    message: as_string(&c[3]),
                    ed: as_bool(&c[4]),
                    type_: as_int(&c[5]),
                },
                "index" => {
                    let fatal = if as_bool(&c[8]) { "FATAL: " } else { "" };
                    Rec::Error {
                        function: as_string(&c[1]),
                        error: format!(
                            "{fatal}Index {} = {} is out of bounds ({} = {}).",
                            as_string(&c[4]),
                            as_int(&c[2]),
                            as_string(&c[5]),
                            as_int(&c[3])
                        ),
                        message: as_string(&c[6]),
                        ed: as_bool(&c[7]),
                        type_: 0,
                    }
                }
                k => panic!("unknown kind {k}"),
            }
        })
        .collect()
}

#[test]
fn macros_match_cpp_oracle() {
    install();
    let g = golden(UNIT, "macro_calls");
    let steps = as_list(&g["value"]);
    let mut k = 0;
    let mut step = |ret: i64, what: &str| {
        let (exp, exp_ret) = expected(&steps[k]);
        assert_eq!(take(), exp, "step {k} ({what}): records");
        assert_eq!(ret, exp_ret, "step {k} ({what}): return value");
        k += 1;
    };
    for (i, s) in [(0, 3), (2, 3), (3, 3), (-1, 3), (5, 0), (i32::MIN, 5)] {
        step(f_fail_index(i, s) as i64, "f_fail_index");
        step(f_fail_index_edmsg(i, s) as i64, "f_fail_index_edmsg");
        f_fail_index_void(i, s);
        step(0, "f_fail_index_void");
        f_fail_index_msg_void(i, s);
        step(0, "f_fail_index_msg_void");
        f_fail_index_edmsg_void(i, s);
        step(0, "f_fail_index_edmsg_void");
    }
    for i in [0i64, 4, 5, -1, 1 << 40] {
        step(f_fail_index_msg(i, 5) as i64, "f_fail_index_msg");
    }
    for (i, s) in [(0i64, 3i64), (3, 3), (4294967295, 3), (1, -1)] {
        step(
            f_fail_unsigned_index(i as u32, s as i32) as i64,
            "f_fail_unsigned_index",
        );
        step(
            f_fail_unsigned_index_msg(i as u64, s as u64) as i64,
            "f_fail_unsigned_index_msg",
        );
        if s >= 0 {
            step(
                f_fail_unsigned_index_edmsg(i as u32, s as u32) as i64,
                "f_fail_unsigned_index_edmsg",
            );
            f_fail_unsigned_index_void(i as u32, s as u32);
            step(0, "f_fail_unsigned_index_void");
            f_fail_unsigned_index_msg_void(i as u32, s as u32);
            step(0, "f_fail_unsigned_index_msg_void");
            f_fail_unsigned_index_edmsg_void(i as u32, s as u32);
            step(0, "f_fail_unsigned_index_edmsg_void");
        }
    }
    let x = 1;
    for p in [std::ptr::null(), &x as *const i32] {
        step(f_fail_null(p) as i64, "f_fail_null");
        step(f_fail_null_msg(p) as i64, "f_fail_null_msg");
        step(f_fail_null_edmsg(p) as i64, "f_fail_null_edmsg");
        f_fail_null_void(p);
        step(0, "f_fail_null_void");
        f_fail_null_msg_void(p);
        step(0, "f_fail_null_msg_void");
        f_fail_null_edmsg_void(p);
        step(0, "f_fail_null_edmsg_void");
    }
    for v in [-1, 1] {
        f_fail_cond(v);
        step(0, "f_fail_cond");
        f_fail_cond_msg(v);
        step(0, "f_fail_cond_msg");
        f_fail_cond_edmsg(v);
        step(0, "f_fail_cond_edmsg");
        step(f_fail_cond_v(v) as i64, "f_fail_cond_v");
        step(f_fail_cond_v_msg(v) as i64, "f_fail_cond_v_msg");
        step(f_fail_cond_v_edmsg(v) as i64, "f_fail_cond_v_edmsg");
    }
    step(f_continue(6) as i64, "f_continue");
    step(f_break(6, 1) as i64, "f_break");
    step(f_break(6, 10) as i64, "f_break");
    f_fail();
    step(0, "f_fail");
    f_fail_msg();
    step(0, "f_fail_msg");
    f_fail_edmsg();
    step(0, "f_fail_edmsg");
    step(f_fail_v() as i64, "f_fail_v");
    step(f_fail_v_msg() as i64, "f_fail_v_msg");
    step(f_fail_v_edmsg() as i64, "f_fail_v_edmsg");
    f_print();
    step(0, "f_print");
    f_once();
    step(0, "f_once");
    step(f_return_if_error(Error::Ok) as i64, "f_return_if_error");
    step(
        f_return_if_error(Error::ErrTimeout) as i64,
        "f_return_if_error",
    );
    if !DEV_ENABLED {
        f_dev(-1);
        step(0, "f_dev (oracle build has no DEV_ENABLED: no-op)");
    } else {
        // DEV_ENABLED: DEV_ASSERT(-1 > 0) traps; covered by `dev_build_matches_cpp_dev_oracle`.
        k += 1;
    }
    assert_eq!(k, steps.len(), "every golden step replayed");
}

// --- DEV_ENABLED variant (golden from core__error__error_macros.dev.cpp) and traps ---

fn f_dev_assert(x: i32) {
    dev_assert!(x > 0 => "p_x > 0");
    mark("not returned");
}
fn f_dev_check_once(x: i32) {
    dev_check_once!(x > 0 => "p_x > 0");
    mark("not returned");
}
fn f_crash_now() {
    crash_now!();
}
fn f_crash_index(index: i32, size: i32) {
    crash_bad_index!(index => "p_index", size => "p_size");
}

/// Runs `case` in a child copy of this test binary; returns its handler records (sent
/// as Debug lines on stdout before the trap) and the terminating signal (or -1).
fn in_child(case: &str) -> (Vec<String>, i32) {
    use std::os::unix::process::ExitStatusExt;
    let out = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "trap_child", "--nocapture", "--test-threads=1"])
        .env("GD_TRAP_CHILD", case)
        .output()
        .unwrap();
    let recs = String::from_utf8_lossy(&out.stdout)
        .lines()
        // libtest may print "test trap_child ... " on the same line first.
        .filter_map(|l| l.find("REC ").map(|i| l[i + 4..].to_owned()))
        .collect();
    (recs, out.status.signal().unwrap_or(-1))
}

/// Child side of [`in_child`] (a no-op test in the normal run).
#[test]
fn trap_child() {
    let Some(case) = std::env::var_os("GD_TRAP_CHILD") else {
        return;
    };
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
        let rec = Rec::Error {
            function: function.into(),
            error: error.into(),
            message: message.into(),
            ed,
            type_: t as i64,
        };
        let mut o = std::io::stdout().lock();
        let _ = writeln!(o, "REC {rec:?}");
        let _ = o.flush();
    }
    CoreGlobals::print_ready.store(true, Ordering::Relaxed);
    let h = Box::leak(Box::new(ErrorHandlerList {
        errfunc: Some(print_handler),
        ..Default::default()
    }));
    unsafe { add_error_handler(h) };
    match case.to_str().unwrap() {
        "dev_assert_fail" => f_dev_assert(-1),
        "crash_now" => f_crash_now(),
        "crash_bad_index" => f_crash_index(5, 2),
        c => panic!("unknown case {c}"),
    }
}

fn check_trap_case(case: &str) {
    let g = golden(UNIT, case);
    let v = as_list(&g["value"]);
    let exp: Vec<String> = recs_of(&v[0]).iter().map(|r| format!("{r:?}")).collect();
    let (got, sig) = in_child(case);
    assert_eq!(got, exp, "{case}: records before the trap");
    if cfg!(any(target_arch = "x86", target_arch = "x86_64")) {
        // The golden was produced on x86_64: same trap instruction, same signal.
        assert_eq!(sig as i64, as_int(&v[1]), "{case}: terminating signal");
    } else {
        assert_ne!(sig, -1, "{case}: must die from a signal");
    }
}

#[test]
fn crash_macros_trap_like_cpp() {
    check_trap_case("crash_now");
    check_trap_case("crash_bad_index");
}

#[test]
fn dev_build_matches_cpp_dev_oracle() {
    if !DEV_ENABLED {
        return; // covered by the no-op step of macros_match_cpp_oracle
    }
    install();
    f_dev_assert(1);
    assert_eq!(take(), recs_of(&golden(UNIT, "dev_assert_pass")["value"]));
    f_dev_check_once(-1);
    f_dev_check_once(-2);
    f_dev_check_once(1);
    assert_eq!(take(), recs_of(&golden(UNIT, "dev_check_once")["value"]));
    check_trap_case("dev_assert_fail");
}

#[test]
fn handler_type_strings_match_cpp() {
    let g = golden(UNIT, "handler_types");
    for r in as_list(&g["value"]) {
        let r = as_list(r);
        let t = match as_int(&r[0]) {
            0 => ErrorHandlerType::ErrHandlerError,
            1 => ErrorHandlerType::ErrHandlerWarning,
            2 => ErrorHandlerType::ErrHandlerScript,
            3 => ErrorHandlerType::ErrHandlerShader,
            _ => continue, // out-of-range cast: not representable by the Rust enum
        };
        assert_eq!(_error_handler_type_string(t), as_string(&r[1]));
    }
}

#[test]
fn engine_stderr_formatting_matches() {
    // Real engine output for ERR_FAIL_INDEX / ERR_FAIL_COND_V / push_error / push_warning.
    install();
    let g = golden(UNIT, "stderr_errors");
    let lines: Vec<(String, String)> = as_list(&g["value"])
        .iter()
        .map(|l| {
            let l = as_list(l);
            (as_string(&l[0]), as_string(&l[1]))
        })
        .collect();
    fn set(index: i64, size: i64) {
        err_fail_index!(index => "p_index", size => "p_instance->size()");
    }
    fn resize(size: i64) -> Error {
        err_fail_cond_v!(size < 0 => "p_size < 0", Error::ErrInvalidParameter => "ERR_INVALID_PARAMETER");
        Error::Ok
    }
    for i in [10, -3, 0, i64::MAX, i64::MIN] {
        set(i, 0);
    }
    set(2, 2);
    resize(-1);
    err_print!("custom error");
    warn_print!("custom warning");
    let got: Vec<(String, String)> = take()
        .into_iter()
        .map(|r| match r {
            Rec::Error {
                error,
                message,
                type_,
                ..
            } => {
                let t = if type_ == 1 { "WARNING" } else { "ERROR" };
                // StdLogger prints the explanation if any, else the error.
                (
                    t.to_string(),
                    if message.is_empty() { error } else { message },
                )
            }
            Rec::Marker(m) => panic!("unexpected marker {m}"),
        })
        .collect();
    assert_eq!(got, lines);
}

static COUNT2: Mutex<Vec<ThreadId>> = Mutex::new(Vec::new());

fn handler2(
    _ud: *mut std::ffi::c_void,
    _f: &str,
    _file: &str,
    _l: i32,
    _e: &str,
    _m: &str,
    _ed: bool,
    _t: ErrorHandlerType,
) {
    COUNT2.lock().unwrap().push(std::thread::current().id());
}

fn count2() -> usize {
    let me = std::thread::current().id();
    let mut v = COUNT2.lock().unwrap();
    let n = v.iter().filter(|t| **t == me).count();
    v.retain(|t| *t != me);
    n
}

#[test]
fn handler_list_add_remove_and_no_cycles() {
    install();
    let h2 = Box::leak(Box::new(ErrorHandlerList {
        errfunc: Some(handler2),
        ..Default::default()
    }));
    unsafe {
        add_error_handler(h2);
        add_error_handler(h2); // re-adding first removes: no duplicate, no cycle
    }
    err_print!("once");
    assert_eq!(count2(), 1, "handler registered once");
    unsafe { remove_error_handler(h2) };
    err_print!("after removal");
    assert_eq!(count2(), 0);
    take();
}

#[test]
fn function_str_is_unqualified_like_cpp_function() {
    fn outer_name() -> &'static str {
        function_str!()
    }
    assert_eq!(outer_name(), "outer_name");
    let c = || function_str!();
    assert_eq!(c(), "operator()");
}

#[test]
fn index_checks_follow_cpp_conversions() {
    // (unsigned)idx >= (int)-1: -1 converts to UINT_MAX in C++, so no error.
    assert!(!_unsigned_index_out_of_bounds(1u32, -1i32));
    // int64 index vs uint32 size: compared in int64.
    assert!(_index_out_of_bounds(-1i64, 5u32));
    assert!(!_index_out_of_bounds(4i64, 5u32));
    // int index vs uint64 size: index converts to uint64 (after the `< 0` check).
    assert!(_index_out_of_bounds(-1i32, 5u64));
    assert!(!_index_out_of_bounds(3i32, u64::MAX));
    // int8 promotes to int.
    assert!(_index_out_of_bounds(100u8, 100i8));
}

/// The fallback output (`print_ready` false or no OS singleton) goes to stderr in the
/// C++ format; checked in a child process.
#[test]
fn fallback_output_format() {
    if std::env::var_os("GD_ERR_FALLBACK_CHILD").is_some() {
        _err_print_error(
            "func",
            "file.cpp",
            12,
            "the error",
            "",
            false,
            ErrorHandlerType::ErrHandlerWarning,
        );
        _err_print_error(
            "func",
            "file.cpp",
            13,
            "the error",
            "the message",
            false,
            ErrorHandlerType::ErrHandlerError,
        );
        _err_print_error_asap("asap", ErrorHandlerType::ErrHandlerShader);
        return;
    }
    let out = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "fallback_output_format",
            "--nocapture",
            "--test-threads=1",
        ])
        .env("GD_ERR_FALLBACK_CHILD", "1")
        .output()
        .unwrap();
    let err = String::from_utf8_lossy(&out.stderr);
    let expected = "WARNING: the error\n   at: func (file.cpp:12)\nERROR: the message\n   at: func (file.cpp:13)\nSHADER ERROR: asap\n";
    assert!(err.contains(expected), "stderr was:\n{err}");
}
