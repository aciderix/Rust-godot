//! Parity tests of the signals and callables of the prototype (pilot of ADR-0008, step 6,
//! second part) against the reference engine (port/oracle/project/units/core__object__object.gd):
//! the same 21 steps (connect and its errors, emissions and their call errors, blocked
//! signals, disconnect and its errors, CONNECT_ONE_SHOT, CONNECT_REFERENCE_COUNTED, a freed
//! receiver, a freed emitter), with the same results, the same calls received in the same
//! order, and the same errors. Instance ids appear in some messages: the prototype's are
//! replaced by the oracle's (they depend on what each engine allocated before).

// The oracle test needs DEBUG_ENABLED (see `signals_match_cpp`); its helpers are unused without.
#![cfg_attr(not(feature = "debug-features"), allow(dead_code, unused_imports))]

use core::ffi::c_void;
use gd_core::core_globals::CoreGlobals;
use gd_core::error::error_list::Error;
use gd_core::error::error_macros::{ErrorHandlerList, ErrorHandlerType, add_error_handler};
use gd_core::object::object_id::ObjectID;
use gd_core::string::ustring::String as GString;
use gd_parity::{Value, as_int, as_list, as_string, golden, tag};
use gd_pilot_object::class_db::{ClassDb, bind_object_methods};
use gd_pilot_object::handle::Gd;
use gd_pilot_object::object::{Object, memdelete_object, memnew_object};
use gd_pilot_object::signals::{
    CONNECT_ONE_SHOT, CONNECT_REFERENCE_COUNTED, Callable, connect, disconnect, emit_signalp,
    incoming_connection_count, is_connected, signal_connection_count,
};
use gd_pilot_object::variant::Variant;
use std::cell::RefCell;
use std::sync::Mutex;

const UNIT: &str = "core/object/object";

/// The tests share the engine's ObjectDB (see tests/object.rs).
static SERIAL: Mutex<()> = Mutex::new(());

thread_local! {
    static ERRORS: RefCell<Vec<(String, String)>> = const { RefCell::new(Vec::new()) };
    /// The logger script's log: (tag, notification).
    static LOG: RefCell<Vec<(String, i64)>> = const { RefCell::new(Vec::new()) };
    static TAGS: RefCell<Vec<(ObjectID, &'static str)>> = const { RefCell::new(Vec::new()) };
    /// The object the logger frees when it receives 2001 (`static var victim`).
    static VICTIM: RefCell<Option<Gd<Object>>> = const { RefCell::new(None) };
}

#[allow(clippy::too_many_arguments)]
fn handler(
    _ud: *mut c_void,
    _function: &str,
    _file: &str,
    _line: i32,
    error: &str,
    message: &str,
    _ed: bool,
    _t: ErrorHandlerType,
) {
    let text = if message.is_empty() { error } else { message };
    ERRORS.with_borrow_mut(|l| l.push(("ERROR".into(), text.into())));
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

/// The oracle's logger script: `log.append([tag, what])`.
fn logger_script(o: &Object, what: i32, _reversed: bool) {
    let id = o.get_instance_id();
    let tag = TAGS.with_borrow(|t| {
        t.iter()
            .find(|(i, _)| *i == id)
            .map(|(_, t)| *t)
            .unwrap_or("?")
    });
    LOG.with_borrow_mut(|l| l.push((tag.into(), what as i64)));
    if what == 2001
        && let Some(v) = VICTIM.with_borrow_mut(Option::take)
    {
        free(v);
    }
}

fn new_object() -> Gd<Object> {
    // SAFETY: a live object of memnew_object.
    unsafe { Gd::from_ptr(memnew_object::<Object>()) }
}

fn receiver(tag: &'static str) -> Gd<Object> {
    let r = new_object();
    let o = r.get().unwrap();
    o.set_script_notification(Some(logger_script));
    TAGS.with_borrow_mut(|t| t.push((o.get_instance_id(), tag)));
    r
}

fn free(gd: Gd<Object>) {
    // SAFETY: a live object of memnew_object, borrowed by no one.
    unsafe { memdelete_object(gd.as_ptr()) };
}

/// A result as the golden shows it.
fn show(v: &Value) -> String {
    match tag(v) {
        "nil" => "nil".into(),
        "bool" => v["v"].as_bool().unwrap().to_string(),
        "int" => as_int(v).to_string(),
        "Array" => format!(
            "[{}]",
            as_list(v).iter().map(show).collect::<Vec<_>>().join(", ")
        ),
        t => panic!("unexpected golden type {t}"),
    }
}

fn err(e: Error) -> String {
    (e as i64).to_string()
}

fn list(items: &[String]) -> String {
    format!("[{}]", items.join(", "))
}

/// (The oracle is a debug build: without DEBUG_ENABLED, an emission with too few arguments
/// reads the default arguments out of range and crashes, in C++ as here.)
#[cfg(feature = "debug-features")]
#[test]
fn signals_match_cpp() {
    let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    install();
    let mut db = ClassDb::new();
    bind_object_methods(&mut db);
    let db = db;

    let g = golden(UNIT, "signals");
    let top = as_list(&g["value"]);
    let golden_ids: Vec<i64> = as_list(&top[0]).iter().map(as_int).collect();
    let rows = as_list(&top[1]);

    // The engine's errors, case by case (each case starts with the oracle's marker).
    let mut cpp_errors: Vec<Vec<(String, String)>> = Vec::new();
    for line in as_list(&golden(UNIT, "stderr_errors")["value"]) {
        let l = as_list(line);
        let (kind, text) = (as_string(&l[0]), as_string(&l[1]));
        if text.starts_with("case ") {
            cpp_errors.push(Vec::new());
        } else {
            cpp_errors.last_mut().unwrap().push((kind, text));
        }
    }

    let e = new_object();
    let r1 = receiver("r1");
    let r2 = receiver("r2");
    let r3 = receiver("r3");
    let ids: Vec<i64> = [e, r1, r2, r3].iter().map(|g| i64::from(g.id())).collect();
    let map_ids = |text: &str| -> String {
        let mut t = text.to_string();
        for (mine, theirs) in ids.iter().zip(&golden_ids) {
            t = t.replace(&format!("#{mine}>"), &format!("#{theirs}>"));
        }
        t
    };

    let notification = GString::from("notification");
    let c1 = Callable::new(r1.id(), &notification);
    let c2 = Callable::new(r2.id(), &notification);
    let c3 = Callable::new(r3.id(), &notification);
    let sc = GString::from("script_changed");
    let plc = GString::from("property_list_changed");
    let no = GString::from("no_such_signal");
    let int = Variant::from_i64;

    let mut step = 0usize;
    let mut check = |result: String, run_errors: Vec<(String, String)>| {
        let r = as_list(&rows[step]);
        let desc = as_string(&r[0]);
        assert_eq!(result, show(&r[1]), "step {step} ({desc}): result");
        let log: Vec<(String, i64)> = as_list(&r[2])
            .iter()
            .map(|x| {
                let x = as_list(x);
                (as_string(&x[0]), as_int(&x[1]))
            })
            .collect();
        assert_eq!(
            LOG.with_borrow(Vec::clone),
            log,
            "step {step} ({desc}): log"
        );
        let errs: Vec<(String, String)> = run_errors
            .into_iter()
            .map(|(k, t)| (k, map_ids(&t)))
            .collect();
        assert_eq!(errs, cpp_errors[step], "step {step} ({desc}): errors");
        step += 1;
    };
    let begin = || {
        LOG.with_borrow_mut(Vec::clear);
        ERRORS.with_borrow_mut(Vec::clear);
    };
    let errors = || ERRORS.with_borrow_mut(std::mem::take);
    let o = |g: &Gd<Object>| g.get().unwrap();

    begin();
    let res = err(emit_signalp(&db, &o(&e), &sc, &[]));
    check(res, errors());

    begin();
    let res = err(emit_signalp(&db, &o(&e), &no, &[]));
    check(res, errors());

    begin();
    let res = err(connect(&db, &o(&e), &sc, &c1, 0));
    check(res, errors());

    begin();
    let res = err(connect(&db, &o(&e), &sc, &c1, 0));
    check(res, errors());

    begin();
    let res = err(connect(&db, &o(&e), &no, &c1, 0));
    check(res, errors());

    begin();
    let res = err(connect(&db, &o(&e), &sc, &Callable::null(), 0));
    check(res, errors());

    begin();
    let res = err(connect(&db, &o(&e), &sc, &c2, 0));
    check(res, errors());

    begin();
    let res = err(emit_signalp(&db, &o(&e), &sc, &[&int(1001)]));
    check(res, errors());

    begin();
    let res = err(emit_signalp(&db, &o(&e), &sc, &[]));
    check(res, errors());

    begin();
    let x = Variant::from_string(&GString::from("x"));
    let res = err(emit_signalp(&db, &o(&e), &sc, &[&x]));
    check(res, errors());

    begin();
    let res = err(emit_signalp(
        &db,
        &o(&e),
        &sc,
        &[&int(1003), &Variant::from_bool(true), &int(5)],
    ));
    check(res, errors());

    begin();
    o(&e).set_block_signals(true);
    let res = err(emit_signalp(&db, &o(&e), &sc, &[&int(1004)]));
    o(&e).set_block_signals(false);
    check(res, errors());

    begin();
    let res = list(&[
        is_connected(&db, &o(&e), &sc, &c1).to_string(),
        is_connected(&db, &o(&e), &sc, &c3).to_string(),
    ]);
    check(res, errors());

    begin();
    disconnect(&db, &o(&e), &sc, &c1);
    let res = err(emit_signalp(&db, &o(&e), &sc, &[&int(1005)]));
    check(res, errors());

    begin();
    disconnect(&db, &o(&e), &sc, &c1);
    check("nil".into(), errors());

    begin();
    disconnect(&db, &o(&e), &no, &c1);
    check("nil".into(), errors());

    begin();
    connect(&db, &o(&e), &sc, &c1, 0);
    let res = err(emit_signalp(&db, &o(&e), &sc, &[&int(1006)]));
    check(res, errors());

    begin();
    let res = list(&[
        err(connect(&db, &o(&e), &plc, &c3, CONNECT_ONE_SHOT)),
        err(emit_signalp(&db, &o(&e), &plc, &[&int(1007)])),
        is_connected(&db, &o(&e), &plc, &c3).to_string(),
        err(emit_signalp(&db, &o(&e), &plc, &[&int(1008)])),
    ]);
    check(res, errors());

    begin();
    let a = err(connect(&db, &o(&e), &plc, &c3, CONNECT_REFERENCE_COUNTED));
    let b = err(connect(&db, &o(&e), &plc, &c3, CONNECT_REFERENCE_COUNTED));
    disconnect(&db, &o(&e), &plc, &c3);
    let c = is_connected(&db, &o(&e), &plc, &c3).to_string();
    disconnect(&db, &o(&e), &plc, &c3);
    let d = is_connected(&db, &o(&e), &plc, &c3).to_string();
    check(list(&[a, b, c, d]), errors());

    begin();
    let before = signal_connection_count(&o(&e), &sc).to_string();
    free(r1);
    let after = signal_connection_count(&o(&e), &sc).to_string();
    let res = list(&[
        before,
        after,
        is_connected(&db, &o(&e), &sc, &c1).to_string(),
        err(emit_signalp(&db, &o(&e), &sc, &[&int(1009)])),
    ]);
    check(res, errors());

    begin();
    let before = incoming_connection_count(&o(&r2)).to_string();
    free(e);
    let res = list(&[before, incoming_connection_count(&o(&r2)).to_string()]);
    check(res, errors());

    let e2 = new_object();
    let killer = receiver("killer");
    let victim = receiver("victim");
    let after = receiver("after");
    begin();
    for r in [killer, victim, after] {
        connect(&db, &o(&e2), &sc, &Callable::new(r.id(), &notification), 0);
    }
    VICTIM.set(Some(victim));
    let res = err(emit_signalp(&db, &o(&e2), &sc, &[&int(2001)]));
    check(res, errors());

    for g in [e2, killer, after, r2, r3] {
        free(g);
    }
    assert_eq!(step, rows.len());
}

/// `Callable`: 16 bytes, aligned on 8 (the measurement of step 1); its hash, its text, and
/// `CALL_ERROR_INSTANCE_IS_NULL` once its object is freed.
#[test]
fn callable_basics() {
    let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    install();
    let g = golden("core/variant/callable", "layout");
    let v: Vec<i64> = as_list(&g["value"]).iter().map(as_int).collect();
    assert_eq!(core::mem::size_of::<Callable>() as i64, v[0]);
    assert_eq!(core::mem::align_of::<Callable>() as i64, v[1]);

    let mut db = ClassDb::new();
    bind_object_methods(&mut db);
    let r = new_object();
    let m = GString::from("is_blocking_signals");
    let c = Callable::new(r.id(), &m);
    assert_eq!(c.to_string(), GString::from("Object::is_blocking_signals"));
    assert!(c.is_valid(&db));
    assert!(c.clone() == c);
    assert_eq!(c.hash(), Callable::new(r.id(), &m).hash());
    let mut ret = Variant::new();
    let mut ce = gd_pilot_object::object::CallError::default();
    c.callp(&db, &[], &mut ret, &mut ce);
    assert!(!ret.booleanize());
    free(r);
    assert_eq!(c.to_string(), GString::from("null::is_blocking_signals"));
    c.callp(&db, &[], &mut ret, &mut ce);
    assert_eq!(
        ce.error,
        gd_pilot_object::object::CallErrorKind::InstanceIsNull
    );
    assert_eq!(Callable::null().to_string(), GString::from("null::null"));
}
