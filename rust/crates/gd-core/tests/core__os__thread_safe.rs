//! Parity tests for unit core/os/thread_safe.
//! Goldens: port/golden/core__os__thread_safe/ from the standalone C++ oracle
//! port/oracle/standalone/core__os__thread_safe.cpp (THREADS_ENABLED) and its variant without
//! THREADS_ENABLED core__os__thread_safe.nothreads.cpp (`nothreads_*.json`:
//! `cargo test -p gd-core --no-default-features --test core__os__thread_safe`).
//! The C++ tree has no doctest TEST_CASE for this unit.
// @godot-unit: core/os/thread_safe

use gd_core::os::mutex::Mutex;
use gd_core::os::thread_safe::{
    is_current_thread_safe_for_nodes, set_current_thread_safe_for_nodes,
};
use gd_core::{
    _thread_safe_class_, _thread_safe_lock_, _thread_safe_method_, _thread_safe_unlock_,
};
use gd_parity::{Value, as_bool, as_list, as_string, golden};

const UNIT: &str = "core/os/thread_safe";

/// The golden of `case` in this build (`nothreads_<case>` without threads).
fn value(case: &str) -> Vec<Value> {
    let case = if cfg!(feature = "threads") {
        case.to_owned()
    } else {
        format!("nothreads_{case}")
    };
    as_list(&golden(UNIT, &case)["value"]).clone()
}

// A class made thread-safe with the macros, as Input, SceneTree, RenderingDevice… are.
_thread_safe_class_! {
    struct Probe {
        rows: std::cell::RefCell<Vec<(String, bool)>>,
    }
}

impl Probe {
    fn new() -> Self {
        Probe {
            _thread_safe_: Mutex::new(),
            rows: Default::default(),
        }
    }

    /// Whether another thread can take the mutex now.
    fn other_thread_can_lock(&self) -> bool {
        let m = &self._thread_safe_;
        std::thread::scope(|s| {
            s.spawn(|| {
                let r = m.try_lock();
                if r {
                    m.unlock();
                }
                r
            })
            .join()
            .unwrap()
        })
    }

    fn row(&self, step: &str) {
        let free = self.other_thread_can_lock();
        self.rows.borrow_mut().push((step.to_owned(), free));
    }

    fn nested(&self) {
        _thread_safe_method_!(self); // the mutex is recursive: no deadlock
        self.row("in a nested _THREAD_SAFE_METHOD_");
    }

    fn method(&self) {
        _thread_safe_method_!(self);
        self.row("in _THREAD_SAFE_METHOD_");
        self.nested();
        self.row("back from the nested method");
        _thread_safe_unlock_!(self);
        self.row("after _THREAD_SAFE_UNLOCK_");
        _thread_safe_lock_!(self);
        self.row("after _THREAD_SAFE_LOCK_");
    }
}

#[test]
fn macros_match_cpp() {
    let p = Probe::new();
    p.row("before");
    p.method();
    p.row("after the method");
    let exp: Vec<(String, bool)> = value("macros")
        .iter()
        .map(|r| {
            let r = as_list(r);
            (as_string(&r[0]), as_bool(&r[1]))
        })
        .collect();
    assert_eq!(*p.rows.borrow(), exp);
}

#[test]
fn flag_matches_cpp() {
    // Each test runs on its own thread: the flag starts at false, as on the oracle's thread.
    let mut got = vec![is_current_thread_safe_for_nodes()];
    set_current_thread_safe_for_nodes(true);
    got.push(is_current_thread_safe_for_nodes());
    let (other_initial, other_after) = std::thread::spawn(|| {
        let initial = is_current_thread_safe_for_nodes();
        set_current_thread_safe_for_nodes(true);
        (initial, is_current_thread_safe_for_nodes())
    })
    .join()
    .unwrap();
    got.push(other_initial);
    got.push(other_after);
    got.push(is_current_thread_safe_for_nodes());
    set_current_thread_safe_for_nodes(false);
    got.push(is_current_thread_safe_for_nodes());
    let exp: Vec<bool> = value("flag").iter().map(as_bool).collect();
    assert_eq!(got, exp);
}
