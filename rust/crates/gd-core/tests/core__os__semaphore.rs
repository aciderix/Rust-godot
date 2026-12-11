//! Parity tests for unit core/os/semaphore.
//! Goldens: port/golden/core__os__semaphore/ from the standalone C++ oracle
//! port/oracle/standalone/core__os__semaphore.cpp (THREADS_ENABLED, DEBUG_ENABLED) and its
//! variant without THREADS_ENABLED core__os__semaphore.nothreads.cpp (`nothreads.json`:
//! `cargo test -p gd-core --no-default-features --test core__os__semaphore`).
//! The C++ tree has no doctest TEST_CASE for this unit.
// @godot-unit: core/os/semaphore

use gd_core::core_globals::CoreGlobals;
use gd_core::error::error_macros::{ErrorHandlerList, ErrorHandlerType, add_error_handler};
use gd_core::os::semaphore::Semaphore;
use gd_parity::{Value, as_bool, as_int, as_list, as_string, golden};
use std::sync::Mutex;

const UNIT: &str = "core/os/semaphore";

fn value(case: &str) -> Vec<Value> {
    as_list(&golden(UNIT, case)["value"]).clone()
}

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
    ERRORS.lock().unwrap().push((
        std::thread::current().id(),
        format!("{function}|{error}|{message}|{ed}|{}", t as i64),
    ));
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

fn take_errors() -> Vec<String> {
    let me = std::thread::current().id();
    let mut log = ERRORS.lock().unwrap();
    let (mine, rest): (Vec<_>, Vec<_>) = log.drain(..).partition(|(t, _)| *t == me);
    *log = rest;
    mine.into_iter().map(|(_, e)| e).collect()
}

fn recs_of(v: &Value) -> Vec<String> {
    as_list(v)
        .iter()
        .filter(|c| gd_parity::tag(c) != "String")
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

#[test]
fn counting_matches_cpp() {
    if !cfg!(feature = "threads") {
        return; // without threads: nothreads_matches_cpp
    }
    install();
    take_errors();
    let s = Semaphore::new();
    let mut got: Vec<(&str, bool)> = Vec::new();
    got.push(("try_wait (initially locked)", s.try_wait()));
    s.post(1);
    got.push(("post(); try_wait", s.try_wait()));
    got.push(("try_wait", s.try_wait()));
    s.post(3);
    got.push(("post(3); try_wait", s.try_wait()));
    got.push(("try_wait", s.try_wait()));
    got.push(("try_wait", s.try_wait()));
    got.push(("try_wait", s.try_wait()));
    s.post(0);
    got.push(("post(0); try_wait", s.try_wait()));
    s.post(u32::MAX);
    s.post(2);
    got.push((
        "post(UINT32_MAX); post(2); try_wait (the count wraps to 1)",
        s.try_wait(),
    ));
    got.push(("try_wait", s.try_wait()));
    s.post(2);
    s.wait();
    got.push(("post(2); wait(); try_wait", s.try_wait()));
    got.push(("try_wait", s.try_wait()));

    let v = value("counting");
    let exp: Vec<(String, bool)> = as_list(&v[0])
        .iter()
        .map(|r| {
            let r = as_list(r);
            (as_string(&r[0]), as_bool(&r[1]))
        })
        .collect();
    let got: Vec<(String, bool)> = got.into_iter().map(|(n, b)| (n.to_owned(), b)).collect();
    assert_eq!(got, exp);
    assert_eq!(take_errors(), recs_of(&v[1]));
}

#[test]
fn threads_match_cpp() {
    if !cfg!(feature = "threads") {
        return; // without threads, wait() does not block: nothreads_matches_cpp
    }
    install();
    take_errors();
    let s = Semaphore::new();
    let done = std::sync::atomic::AtomicI32::new(0);
    std::thread::scope(|sc| {
        sc.spawn(|| {
            s.wait();
            done.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        });
        sc.spawn(|| {
            s.wait();
            done.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        });
        std::thread::sleep(std::time::Duration::from_millis(50));
        s.post(2);
    });
    let v = value("threads");
    assert_eq!(
        done.load(std::sync::atomic::Ordering::SeqCst) as i64,
        as_int(&v[0])
    );
    assert_eq!(s.try_wait(), as_bool(&v[1]));
    assert_eq!(take_errors(), recs_of(&v[2]));
}

#[test]
fn destroy_without_awaiter_matches_cpp() {
    install();
    take_errors();
    {
        let s = Semaphore::new();
        s.post(1);
        s.wait();
    }
    assert_eq!(
        take_errors(),
        recs_of(&golden(UNIT, "destroy_without_awaiter")["value"])
    );
}

/// The DEBUG_ENABLED destructor with a thread still waiting (the oracle's forked child).
#[test]
#[cfg(all(feature = "threads", feature = "debug-features"))]
fn destroy_with_awaiter_matches_cpp() {
    install();
    take_errors();
    let s = Semaphore::new();
    s._test_add_awaiter();
    drop(s);
    let v = value("destroy_with_awaiter");
    assert_eq!(take_errors(), recs_of(&v[0]));
    assert_eq!(
        as_int(&v[1]),
        -1,
        "the child exits normally after the warning"
    );
}

#[test]
fn nothreads_matches_cpp() {
    if cfg!(feature = "threads") {
        return; // the build without THREADS_ENABLED: see the module documentation
    }
    let s = Semaphore::new();
    let mut got = vec![s.try_wait()];
    s.post(1);
    got.push(s.try_wait());
    s.post(3);
    s.wait();
    s.wait();
    got.push(s.try_wait());
    let exp: Vec<bool> = value("nothreads").iter().map(as_bool).collect();
    assert_eq!(got, exp);
}
