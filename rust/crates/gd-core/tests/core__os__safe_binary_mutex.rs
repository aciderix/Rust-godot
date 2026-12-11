//! Parity tests for unit core/os/safe_binary_mutex.
//! Goldens: port/golden/core__os__safe_binary_mutex/ from the standalone C++ oracle
//! port/oracle/standalone/core__os__safe_binary_mutex.cpp (THREADS_ENABLED, no
//! DEV_ENABLED), its DEV_ENABLED variant core__os__safe_binary_mutex.dev.cpp (`dev_*.json`:
//! `cargo test -p gd-core --features dev --test core__os__safe_binary_mutex`) and its variant
//! without THREADS_ENABLED core__os__safe_binary_mutex.nothreads.cpp (`nothreads.json`:
//! `cargo test -p gd-core --no-default-features --test core__os__safe_binary_mutex`).
//! The C++ tree has no doctest TEST_CASE for this unit.
//!
//! As in the oracle, the one object of Tag 1 (`M`) and its thread-local data are defined
//! the way the engine's users do it (core/io/resource_loader.cpp). A state row is [step,
//! this thread's unique_lock owns the mutex, another thread can take the mutex].
// @godot-unit: core/os/safe_binary_mutex

use gd_core::core_globals::CoreGlobals;
#[cfg(feature = "threads")]
use gd_core::error::error_macros::DEV_ENABLED;
use gd_core::error::error_macros::{ErrorHandlerList, ErrorHandlerType, add_error_handler};
use gd_core::os::safe_binary_mutex::{
    MutexLock_SafeBinaryMutex, SafeBinaryMutex, SafeBinaryMutex_TLSData,
};
use gd_parity::{Value, as_bool, as_int, as_list, as_string, golden, tag};
use std::sync::Mutex;

const UNIT: &str = "core/os/safe_binary_mutex";
#[cfg(feature = "threads")]
const CHILD_ENV: &str = "GD_SAFE_BINARY_MUTEX_CHILD";

// The one object of Tag 1 and its thread-local data, bound to it.
thread_local! {
    static tls_data: SafeBinaryMutex_TLSData<1> = SafeBinaryMutex_TLSData::new(&M);
}
static M: SafeBinaryMutex<1> = SafeBinaryMutex::new(&tls_data);

fn value(case: &str) -> Vec<Value> {
    as_list(&golden(UNIT, case)["value"]).clone()
}

/// The tests share `M`: one at a time (each runs on its own thread, with its own count).
fn serial() -> std::sync::MutexGuard<'static, ()> {
    static S: Mutex<()> = Mutex::new(());
    S.lock().unwrap_or_else(|e| e.into_inner())
}

// --- errors --------------------------------------------------------------------------------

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
    #[cfg(feature = "threads")]
    if std::env::var_os(CHILD_ENV).is_some() {
        use std::io::Write;
        let mut o = std::io::stdout().lock();
        let _ = writeln!(o, "REC {rec}");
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

fn take_errors() -> Vec<String> {
    let me = std::thread::current().id();
    let mut log = ERRORS.lock().unwrap();
    let (mine, rest): (Vec<_>, Vec<_>) = log.drain(..).partition(|(t, _)| *t == me);
    *log = rest;
    mine.into_iter().map(|(_, e)| e).collect()
}

/// The error records of a golden call list (without `"flush"` / `"returned"`).
fn recs_of(v: &Value) -> Vec<String> {
    as_list(v)
        .iter()
        .filter(|c| tag(c) != "String")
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

// --- state rows ----------------------------------------------------------------------------

#[cfg(feature = "threads")]
type Row = (String, bool, bool);

/// [step, this thread's unique_lock owns the mutex, another thread can take the mutex].
#[cfg(feature = "threads")]
fn row(step: &str) -> Row {
    let owns = M._get_lock(|l| l.owns_lock());
    let free = std::thread::spawn(|| {
        M._get_lock(|l| {
            let mx = l.mutex();
            let free = mx.try_lock();
            if free {
                mx.unlock();
            }
            free
        })
    })
    .join()
    .unwrap();
    (step.to_owned(), owns, free)
}

#[cfg(feature = "threads")]
fn row_of(r: &Value) -> Row {
    let r = as_list(r);
    (as_string(&r[0]), as_bool(&r[1]), as_bool(&r[2]))
}

#[cfg(feature = "threads")]
fn rows_of(v: &Value) -> Vec<Row> {
    as_list(v).iter().map(row_of).collect()
}

#[test]
#[cfg(feature = "threads")]
fn recursion_matches_cpp() {
    let _g = serial();
    install();
    take_errors();
    let mut got = vec![row("initial")];
    M.lock();
    got.push(row("lock"));
    M.lock();
    got.push(row("lock (count 2)"));
    M.unlock();
    got.push(row("unlock (count 1)"));
    M.unlock();
    got.push(row("unlock (count 0)"));
    M.lock();
    M.lock();
    M.lock();
    got.push(row("lock x3"));
    M.unlock();
    M.unlock();
    M.unlock();
    got.push(row("unlock x3"));
    let v = value("recursion");
    assert_eq!(got, rows_of(&v[0]));
    assert_eq!(take_errors(), recs_of(&v[1]));
}

#[test]
#[cfg(feature = "threads")]
fn mutex_lock_matches_cpp() {
    let _g = serial();
    install();
    take_errors();
    let mut got = Vec::new();
    {
        let l = MutexLock_SafeBinaryMutex::new(&M);
        got.push(row("MutexLock"));
        l.temp_unlock();
        got.push(row("temp_unlock"));
        l.temp_relock();
        got.push(row("temp_relock"));
        {
            let _l2 = MutexLock_SafeBinaryMutex::new(&M);
            got.push(row("nested MutexLock"));
        }
        got.push(row("nested MutexLock destroyed"));
        assert!(core::ptr::eq(l.mutex(), &M));
    }
    got.push(row("MutexLock destroyed"));
    let v = value("mutex_lock");
    assert_eq!(got, rows_of(&v[0]));
    assert_eq!(take_errors(), recs_of(&v[1]));
}

/// Thread A (this one) holds the mutex twice; thread B waits in `lock()` until A's count
/// is 0.
#[test]
#[cfg(feature = "threads")]
fn threads_match_cpp() {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::Duration;
    let _g = serial();
    install();
    take_errors();
    let log = Mutex::new(Vec::<String>::new());
    let push = |s: &str| log.lock().unwrap().push(s.to_owned());
    let started = AtomicBool::new(false);
    M.lock();
    M.lock();
    std::thread::scope(|sc| {
        sc.spawn(|| {
            push(if M._get_lock(|l| l.owns_lock()) {
                "B: owns before lock()"
            } else {
                "B: does not own before lock()"
            });
            started.store(true, Ordering::SeqCst);
            M.lock();
            push("B: locked");
            M.unlock();
        });
        while !started.load(Ordering::SeqCst) {
            std::thread::sleep(Duration::from_millis(1));
        }
        std::thread::sleep(Duration::from_millis(50));
        push("A: unlock (count 1)");
        M.unlock();
        std::thread::sleep(Duration::from_millis(50));
        push("A: unlock (count 0)");
        M.unlock();
    });
    let rows = vec![row("after join")];
    let v = value("threads");
    let exp_log: Vec<String> = as_list(&v[0]).iter().map(as_string).collect();
    assert_eq!(*log.lock().unwrap(), exp_log);
    assert_eq!(rows, rows_of(&v[1]));
    assert_eq!(take_errors(), recs_of(&v[2]));
}

/// A second object of the same Tag shares the thread-local data: it locks the mutex of the
/// object the data is bound to (`M`), through the same count.
#[test]
#[cfg(feature = "threads")]
fn tag_shares_tls_matches_cpp() {
    let _g = serial();
    install();
    take_errors();
    let same;
    let mut got = Vec::new();
    {
        let other = SafeBinaryMutex::<1>::new(&tls_data);
        same = other._get_lock(|a| M._get_lock(|b| core::ptr::eq(a, b)));
        other.lock();
        got.push(row("other.lock()"));
        M.lock();
        got.push(row("m.lock() (count 2)"));
        other.unlock();
        got.push(row("other.unlock() (count 1)"));
        M.unlock();
        got.push(row("m.unlock() (count 0)"));
    }
    got.push(row("other destroyed"));
    let v = value("tag_shares_tls");
    let exp = as_list(&v[0]);
    assert_eq!(
        vec![same],
        as_list(&exp[0]).iter().map(as_bool).collect::<Vec<_>>()
    );
    assert_eq!(got, exp[1..].iter().map(row_of).collect::<Vec<_>>());
    assert_eq!(take_errors(), recs_of(&v[1]));
}

/// Without DEV_ENABLED, an unlock without lock wraps the `uint32_t` count around.
#[test]
#[cfg(feature = "threads")]
fn underflow_matches_cpp() {
    if DEV_ENABLED {
        return; // the DEV_ASSERT traps: dev_traps_match_cpp_dev_oracle
    }
    let _g = serial();
    install();
    take_errors();
    M.unlock();
    let mut got = vec![row("unlock without lock (count wraps to UINT32_MAX)")];
    M.lock();
    got.push(row("lock (count wraps to 0: not locked)"));
    M.lock();
    got.push(row("lock (count 1)"));
    M.unlock();
    got.push(row("unlock (count 0)"));
    let v = value("underflow");
    assert_eq!(got, rows_of(&v[0]));
    assert_eq!(take_errors(), recs_of(&v[1]));
}

/// A thread that ends while it holds the mutex releases it (the `std::unique_lock`
/// destructor of its thread-local data).
#[test]
#[cfg(feature = "threads")]
fn thread_exit_while_locked_matches_cpp() {
    let _g = serial();
    install();
    take_errors();
    std::thread::spawn(|| {
        M.lock();
        M.lock();
    })
    .join()
    .unwrap();
    let got = vec![row("thread ended holding the mutex")];
    let v = value("thread_exit_while_locked");
    assert_eq!(got, rows_of(&v[0]));
    assert_eq!(take_errors(), recs_of(&v[1]));
}

#[test]
#[cfg(feature = "threads")]
fn destroy_matches_cpp() {
    if DEV_ENABLED {
        return; // the DEV_ASSERT traps: dev_traps_match_cpp_dev_oracle
    }
    let _g = serial();
    install();
    take_errors();
    {
        let _other = SafeBinaryMutex::<1>::new(&tls_data);
    }
    let mut got = vec![row("destroyed with count 0")];
    let o = Box::new(SafeBinaryMutex::<1>::new(&tls_data));
    M.lock();
    drop(o);
    got.push(row("destroyed with count 1 (no DEV_ASSERT)"));
    M.unlock();
    got.push(row("unlock"));
    let v = value("destroy");
    assert_eq!(got, rows_of(&v[0]));
    assert_eq!(take_errors(), recs_of(&v[1]));
}

// --- DEV_ENABLED ---------------------------------------------------------------------------

/// Child side of [`dev_traps_match_cpp_dev_oracle`] (a no-op test in the normal run).
#[test]
#[cfg(feature = "threads")]
fn child_case() {
    let Some(case) = std::env::var_os(CHILD_ENV) else {
        return;
    };
    install();
    match case.to_str().unwrap() {
        "dev_unlock_unlocked" => M.unlock(),
        "dev_mutex_lock_temp_unlock" => {
            let l = MutexLock_SafeBinaryMutex::new(&M);
            l.temp_unlock();
        } // the destructor unlocks again: count 0
        "dev_destroy_locked" => {
            let o = Box::new(SafeBinaryMutex::<1>::new(&tls_data));
            M.lock();
            drop(o);
        }
        c => panic!("unknown case {c}"),
    }
    println!("RETURNED");
}

#[test]
#[cfg(feature = "threads")]
fn dev_balanced_matches_cpp_dev_oracle() {
    if !DEV_ENABLED {
        return; // the oracle build has no DEV_ENABLED: see the module documentation
    }
    let _g = serial();
    install();
    take_errors();
    {
        M.lock();
        M.lock();
        M.unlock();
        M.unlock();
        {
            let l = MutexLock_SafeBinaryMutex::new(&M);
            l.temp_unlock();
            l.temp_relock();
        }
        let _other = SafeBinaryMutex::<1>::new(&tls_data); // destroyed with count 0
    }
    assert_eq!(
        take_errors(),
        recs_of(&golden(UNIT, "dev_balanced")["value"])
    );
}

#[test]
#[cfg(feature = "threads")]
fn dev_traps_match_cpp_dev_oracle() {
    if !DEV_ENABLED {
        return; // the oracle build has no DEV_ENABLED: see the module documentation
    }
    use std::os::unix::process::ExitStatusExt;
    for case in [
        "dev_unlock_unlocked",
        "dev_mutex_lock_temp_unlock",
        "dev_destroy_locked",
    ] {
        let out = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "child_case", "--nocapture", "--test-threads=1"])
            .env(CHILD_ENV, case)
            .output()
            .unwrap();
        let text = String::from_utf8_lossy(&out.stdout).into_owned();
        let recs: Vec<String> = text
            .lines()
            .filter_map(|l| l.find("REC ").map(|i| l[i + 4..].to_owned()))
            .collect();
        let v = value(case);
        assert_eq!(recs, recs_of(&v[0]), "{case}: records before the trap");
        assert!(!text.contains("RETURNED"), "{case}: must not return");
        let sig = out.status.signal().unwrap_or(-1);
        if cfg!(any(target_arch = "x86", target_arch = "x86_64")) {
            assert_eq!(sig as i64, as_int(&v[1]), "{case}: terminating signal");
        } else {
            assert_ne!(sig, -1, "{case}: must die from a signal");
        }
    }
}

// --- without THREADS_ENABLED ---------------------------------------------------------------

/// Every operation does nothing, even unbalanced ones (the oracle runs the same sequence
/// with DEV_ENABLED: no DEV_ASSERT either).
#[test]
#[cfg(not(feature = "threads"))]
fn nothreads_matches_cpp() {
    let _g = serial();
    install();
    take_errors();
    M.unlock();
    M.lock();
    M.lock();
    M.unlock();
    {
        let l = MutexLock_SafeBinaryMutex::new(&M);
        l.temp_unlock();
        l.temp_unlock();
        l.temp_relock();
    }
    {
        let other = SafeBinaryMutex::<1>::new(&tls_data);
        other.lock();
    }
    let v = value("nothreads");
    assert_eq!(take_errors(), recs_of(&v[0]));
    assert!(
        as_list(&v[0])
            .iter()
            .any(|c| tag(c) == "String" && as_string(c) == "returned"),
        "the C++ sequence returns"
    );
    assert_eq!(as_int(&v[1]), -1);
}
