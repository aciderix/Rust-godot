//! Reentrance scenarios of the pilot of ADR-0008 (step 5): code called from a method of an
//! object (a signal receiver, a hook) reads it, modifies it, emits again, frees it, or drops
//! its last reference. The expected behaviour is the C++ one, read in object.cpp (cited at
//! each step): `emit_signalp` copies its slots, locks the object in debug (`OBJ_DEBUG_LOCK`,
//! which `free` refuses), keeps a RefCounted emitter alive by `Variant source = this`, and
//! frames each call with `_emitting`; `~Object` reports an object freed while it emits. Where
//! C++ goes on using a freed object (undefined behaviour), the Rust reads the destroyed
//! object, whose storage waits for the last borrow (`gd_pilot_object::handle`). Run under Miri
//! to check that no scenario has undefined behaviour.

use core::cell::{Cell, RefCell};
use core::ptr::addr_of_mut;
use gd_core::core_globals::CoreGlobals;
use gd_core::error::error_macros::{ErrorHandlerList, ErrorHandlerType, add_error_handler};
use gd_pilot_object::handle::Gd;
use gd_pilot_object::object::{
    CallErrorKind, ClassInfo, GodotClass, OBJECT_CLASS, Object, Slot, callp_free,
    debug_zombie_count, memdelete_object, memnew_object,
};
use gd_pilot_object::ref_counted::{REF_COUNTED_CLASS, RefCounted};
use gd_pilot_object::variant::Variant;
use std::rc::Rc;
use std::sync::Mutex;

/// The tests share the engine's ObjectDB (see tests/object.rs).
static SERIAL: Mutex<()> = Mutex::new(());

fn serial() -> std::sync::MutexGuard<'static, ()> {
    SERIAL.lock().unwrap_or_else(|e| e.into_inner())
}

thread_local! {
    static LOG: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    /// A script variable that holds an object (scenario of the last reference).
    static HOLDER: RefCell<Variant> = const { RefCell::new(Variant::new()) };
}

fn log(s: String) {
    LOG.with_borrow_mut(|l| l.push(s));
}

fn take_log() -> Vec<String> {
    LOG.with_borrow_mut(std::mem::take)
}

/// Errors go to the log of the thread that reports them, between the other events.
#[allow(clippy::too_many_arguments)]
fn handler(
    _ud: *mut std::ffi::c_void,
    _function: &str,
    _file: &str,
    _line: i32,
    error: &str,
    message: &str,
    _ed: bool,
    _t: ErrorHandlerType,
) {
    log(format!("ERROR {error} | {message}"));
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

/// A member whose release is logged.
struct Member(&'static str);

impl Drop for Member {
    fn drop(&mut self) {
        log(format!("drop {}", self.0));
    }
}

// --- Emitter : Object, with a signal `changed` -------------------------------------------

#[repr(C)]
struct Emitter {
    base: Object,
    value: Cell<i64>,
    /// The connections of `changed`.
    slots: RefCell<Vec<Slot>>,
    member: RefCell<Option<Member>>,
}

static EMITTER_CLASS: ClassInfo = ClassInfo {
    name: "Emitter",
    parent: Some(&OBJECT_CLASS),
    ancestral_class: 0,
    notification: Some(emitter_notification),
    destruct: emitter_destruct,
};

unsafe fn emitter_notification(_this: &Object, what: i32) {
    log(format!("Emitter::_notification({what})"));
}

unsafe fn emitter_destruct(this: *mut Object) {
    // SAFETY: an `Emitter` whose derived parts are destroyed; its members are taken out of
    // their cells, in the reverse order of their declaration.
    unsafe {
        (*this).set_class(&EMITTER_CLASS);
        log("~Emitter".into());
        let e = &*(this as *const Emitter);
        drop(e.member.take());
        drop(e.slots.take());
        Object::destruct(this);
    }
}

// SAFETY: `#[repr(C)]`, parent first; construct / destruct follow the contract.
unsafe impl GodotClass for Emitter {
    const CLASS: &'static ClassInfo = &EMITTER_CLASS;

    unsafe fn construct(this: *mut Self) {
        // SAFETY: storage for an `Emitter` (the contract).
        unsafe {
            Object::construct(this.cast());
            (*(this as *mut Object)).set_class(&EMITTER_CLASS);
            addr_of_mut!((*this).value).write(Cell::new(0));
            addr_of_mut!((*this).slots).write(RefCell::new(Vec::new()));
            addr_of_mut!((*this).member).write(RefCell::new(Some(Member("Emitter.member"))));
        }
    }
}

impl Emitter {
    fn get_value(&self) -> i64 {
        self.value.get()
    }

    fn connect(&self, slot: Slot) {
        self.slots.borrow_mut().push(slot);
    }

    /// Sets the value, emits `changed`, then reads itself again (as a C++ method may, which
    /// is undefined once a receiver freed the object).
    fn set_value(&self, v: i64) {
        log(format!("set_value({v})"));
        self.value.set(v);
        // The slots are copied before the calls; no borrow is held during them.
        let slots = self.slots.borrow().clone();
        self.base.emit_signal_slots(slots);
        log(format!(
            "after set_value({v}): value={} emitting={}",
            self.value.get(),
            self.base.is_emitting()
        ));
    }

    /// Calls a hook that is not a signal (no `OBJ_DEBUG_LOCK`): C++ code reached this way
    /// may `memdelete` the object while this method runs.
    fn run_hook(&self, hook: &dyn Fn()) {
        hook();
        log(format!("after hook: value={}", self.value.get()));
    }
}

// --- RcEmitter : RefCounted, with a signal `changed` ----------------------------------------

#[repr(C)]
struct RcEmitter {
    base: RefCounted,
    value: Cell<i64>,
    slots: RefCell<Vec<Slot>>,
}

static RC_EMITTER_CLASS: ClassInfo = ClassInfo {
    name: "RcEmitter",
    parent: Some(&REF_COUNTED_CLASS),
    ancestral_class: gd_pilot_object::object_db::ANCESTRAL_CLASS_REF_COUNTED,
    notification: Some(rc_emitter_notification),
    destruct: rc_emitter_destruct,
};

unsafe fn rc_emitter_notification(_this: &Object, what: i32) {
    log(format!("RcEmitter::_notification({what})"));
}

unsafe fn rc_emitter_destruct(this: *mut Object) {
    // SAFETY: an `RcEmitter` whose derived parts are destroyed.
    unsafe {
        (*this).set_class(&RC_EMITTER_CLASS);
        log("~RcEmitter".into());
        drop((*(this as *const RcEmitter)).slots.take());
        RefCounted::destruct(this);
    }
}

// SAFETY: `#[repr(C)]`, parent first; construct / destruct follow the contract.
unsafe impl GodotClass for RcEmitter {
    const CLASS: &'static ClassInfo = &RC_EMITTER_CLASS;

    unsafe fn construct(this: *mut Self) {
        // SAFETY: storage for an `RcEmitter` (the contract).
        unsafe {
            RefCounted::construct(this.cast());
            (*(this as *mut Object)).set_class(&RC_EMITTER_CLASS);
            addr_of_mut!((*this).value).write(Cell::new(0));
            addr_of_mut!((*this).slots).write(RefCell::new(Vec::new()));
        }
    }
}

impl RcEmitter {
    fn set_value(&self, v: i64) {
        log(format!("set_value({v})"));
        self.value.set(v);
        let slots = self.slots.borrow().clone();
        self.base.as_object().emit_signal_slots(slots);
        log(format!("after set_value({v}): value={}", self.value.get()));
    }
}

// --- Holder : RefCounted, with a Variant member ----------------------------------------------

#[repr(C)]
struct Holder {
    base: RefCounted,
    member: RefCell<Variant>,
}

static HOLDER_CLASS: ClassInfo = ClassInfo {
    name: "Holder",
    parent: Some(&REF_COUNTED_CLASS),
    ancestral_class: gd_pilot_object::object_db::ANCESTRAL_CLASS_REF_COUNTED,
    notification: None,
    destruct: holder_destruct,
};

unsafe fn holder_destruct(this: *mut Object) {
    // SAFETY: a `Holder` whose derived parts are destroyed.
    unsafe {
        (*this).set_class(&HOLDER_CLASS);
        log("~Holder".into());
        drop((*(this as *const Holder)).member.take());
        RefCounted::destruct(this);
    }
}

// SAFETY: `#[repr(C)]`, parent first; construct / destruct follow the contract.
unsafe impl GodotClass for Holder {
    const CLASS: &'static ClassInfo = &HOLDER_CLASS;

    unsafe fn construct(this: *mut Self) {
        // SAFETY: storage for a `Holder` (the contract).
        unsafe {
            RefCounted::construct(this.cast());
            (*(this as *mut Object)).set_class(&HOLDER_CLASS);
            addr_of_mut!((*this).member).write(RefCell::new(Variant::new()));
        }
    }
}

impl Holder {
    /// A getter returns a copy, never a reference into the object.
    fn get_member(&self) -> Variant {
        self.member.borrow().clone()
    }
}

fn new_emitter() -> Gd<Emitter> {
    // SAFETY: a live object of memnew_object.
    unsafe { Gd::from_ptr(memnew_object::<Emitter>()) }
}

/// Frees an object that is in no call (C++: `obj.free()` from a script).
fn free(gd: Gd<Emitter>) {
    assert!(gd.get().is_some(), "freeing a live object");
    // SAFETY: a live object of memnew_object.
    let r = unsafe { callp_free(gd.as_ptr() as *mut Object, 0) };
    assert_eq!(r.error, CallErrorKind::CallOk);
}

// --- scenarios ------------------------------------------------------------------------------

/// A receiver reads the emitter: it sees the new value, during the emission.
#[test]
fn receiver_reads_the_emitter() {
    let _serial = serial();
    install();
    let gd = new_emitter();
    let _ = take_log();
    gd.get().unwrap().connect(Rc::new(move || {
        let e = gd.get().unwrap();
        log(format!(
            "receiver: value={} emitting={}",
            e.get_value(),
            e.base.is_emitting()
        ));
    }));
    gd.get().unwrap().set_value(5);
    free(gd);
    assert_eq!(
        take_log(),
        [
            "set_value(5)",
            "receiver: value=5 emitting=true",
            "after set_value(5): value=5 emitting=false",
            "Emitter::_notification(1)",
            "Emitter::_notification(3)",
            "~Emitter",
            "drop Emitter.member",
        ]
    );
    assert!(gd.get().is_none());
}

/// A receiver modifies the emitter and makes it emit again (nested emissions). `_emitting`
/// is a flag, not a count (object.cpp, emit_signalp): the innermost emission clears it while
/// the outer ones still run, as in C++. In debug, each emission locks the object once more.
#[test]
fn receiver_modifies_the_emitter_and_emits_again() {
    let _serial = serial();
    install();
    let gd = new_emitter();
    let _ = take_log();
    gd.get().unwrap().connect(Rc::new(move || {
        let e = gd.get().unwrap();
        let v = e.get_value();
        log(format!(
            "receiver: value={v} lock_index={}",
            e.base.debug_lock_index()
        ));
        if v < 3 {
            e.set_value(v + 1);
        }
    }));
    gd.get().unwrap().set_value(1);
    // Without DEBUG_ENABLED, `_lock_index` stays at 0 (object.cpp:2377, OBJ_DEBUG_LOCK empty).
    let lock = |depth: u32| {
        if cfg!(feature = "debug-features") {
            1 + depth
        } else {
            0
        }
    };
    assert_eq!(
        take_log(),
        [
            "set_value(1)".to_string(),
            format!("receiver: value=1 lock_index={}", lock(1)),
            "set_value(2)".into(),
            format!("receiver: value=2 lock_index={}", lock(2)),
            "set_value(3)".into(),
            format!("receiver: value=3 lock_index={}", lock(3)),
            "after set_value(3): value=3 emitting=false".into(),
            "after set_value(2): value=3 emitting=false".into(),
            "after set_value(1): value=3 emitting=false".into(),
        ]
    );
    // SAFETY: a live object.
    assert_eq!(gd.get().unwrap().base.debug_lock_index(), lock(0));
    free(gd);
}

/// A receiver frees the emitter during the emission (C++: `emitter.free()` in a script).
/// In debug, `free` refuses it: the emission locks it (`OBJ_DEBUG_LOCK`, object.cpp:855).
/// Without DEBUG_ENABLED, C++ frees it there: `~Object` reports it (object.cpp:2396), then
/// `emit_signalp` writes `_emitting` and `set_value` reads the freed object (undefined in
/// C++); here they reach the destroyed object, whose storage waits for the borrow.
#[test]
fn receiver_frees_the_emitter() {
    let _serial = serial();
    install();
    let gd = new_emitter();
    let id = gd.id();
    let _ = take_log();
    gd.get().unwrap().connect(Rc::new(move || {
        // SAFETY: a live object of memnew_object (the emitter emits).
        let r = unsafe { callp_free(gd.as_ptr() as *mut Object, 0) };
        log(format!("receiver: free -> {:?}", r.error));
    }));
    gd.get().unwrap().set_value(5);
    let to_string = format!("<Emitter#{}>", i64::from(id));
    if cfg!(feature = "debug-features") {
        assert_eq!(
            take_log(),
            [
                "set_value(5)",
                "ERROR Method/function failed. Returning: Variant() | Object is locked and can't be freed.",
                "receiver: free -> InvalidMethod",
                "after set_value(5): value=5 emitting=false",
            ]
        );
        free(gd);
        let _ = take_log();
    } else {
        assert_eq!(
            take_log(),
            [
                "set_value(5)".to_string(),
                "Emitter::_notification(1)".into(),
                "Emitter::_notification(3)".into(),
                "~Emitter".into(),
                "drop Emitter.member".into(),
                format!(
                    "ERROR Object '{to_string}' was freed or unreferenced while a signal is being emitted from it. Try connecting to the signal using 'CONNECT_DEFERRED' flag, or use queue_free() to free the object (if this object is a Node) to avoid this error and potential crashes. | "
                ),
                "receiver: free -> CallOk".into(),
                "after set_value(5): value=5 emitting=false".into(),
            ]
        );
    }
    assert!(gd.get().is_none());
    assert_eq!(debug_zombie_count(), 0, "the storage is released");
}

/// Code reached from a method without a lock (C++: a hook, an extension's `object_destroy`)
/// deletes the object while the method runs: the destruction happens there, in both builds;
/// the method then reads the destroyed object, whose storage waits for the borrow.
#[test]
fn hook_deletes_the_object_while_its_method_runs() {
    let _serial = serial();
    install();
    let gd = new_emitter();
    let _ = take_log();
    {
        let e = gd.get().unwrap();
        e.run_hook(&|| {
            // SAFETY: a live object of memnew_object.
            unsafe { memdelete_object(gd.as_ptr() as *mut Object) };
            log(format!(
                "hook: deleted, found={} waiting={}",
                gd.get().is_some(),
                debug_zombie_count()
            ));
        });
        assert_eq!(debug_zombie_count(), 1);
    }
    assert_eq!(debug_zombie_count(), 0);
    assert_eq!(
        take_log(),
        [
            "Emitter::_notification(1)",
            "Emitter::_notification(3)",
            "~Emitter",
            "drop Emitter.member",
            "hook: deleted, found=false waiting=1",
            "after hook: value=0",
        ]
    );
}

/// A receiver drops the last reference of a RefCounted emitter: `Variant source = this`
/// keeps it alive to the end of the emission (object.cpp, emit_signalp), where it dies; the
/// rest of `set_value` reads the destroyed object (undefined in C++, which freed it).
#[test]
fn receiver_drops_the_last_reference_of_a_ref_counted_emitter() {
    let _serial = serial();
    install();
    let p = memnew_object::<RcEmitter>();
    // SAFETY: a live object of memnew_object.
    let gd = unsafe { Gd::from_ptr(p) };
    // SAFETY: the same.
    HOLDER.set(unsafe { Variant::from_object(p as *const Object) });
    let count = move || {
        gd.get()
            .map(|e| e.base.counters().get_reference_count())
            .unwrap_or(-1)
    };
    gd.get().unwrap().slots.borrow_mut().push(Rc::new(move || {
        log(format!("receiver: count={}", count()));
        HOLDER.set(Variant::new());
        log(format!("receiver: released, count={}", count()));
    }));
    let _ = take_log();
    gd.get().unwrap().set_value(7);
    assert_eq!(
        take_log(),
        [
            "set_value(7)",
            "receiver: count=2",
            "receiver: released, count=1",
            "RcEmitter::_notification(1)",
            "RcEmitter::_notification(3)",
            "~RcEmitter",
            "after set_value(7): value=7",
        ]
    );
    assert!(gd.get().is_none());
    assert_eq!(debug_zombie_count(), 0);
}

/// C++ `v = holder->member` when `v` held the last reference of `holder`: the new object is
/// taken before `holder` is released (step 4), and `p_from` is not read after. In Rust, a
/// `&Variant` into the object must not be passed while the object may be freed: the getter
/// returns a copy, and the assignment is sound.
#[test]
fn assigning_a_member_of_an_object_whose_last_reference_is_replaced() {
    let _serial = serial();
    install();
    let h = memnew_object::<Holder>();
    let x = memnew_object::<RefCounted>();
    // SAFETY: live objects of memnew_object.
    let mut v = unsafe { Variant::from_object(h as *const Object) };
    // SAFETY: the same.
    unsafe {
        (*h).member
            .replace(Variant::from_object(x as *const Object))
    };
    // SAFETY: a live object.
    let gd = unsafe { Gd::from_ptr(h) };
    let _ = take_log();
    let m = gd.get().unwrap().get_member();
    // SAFETY: alive (held by the member and by `m`).
    assert_eq!(unsafe { &*x }.counters().get_reference_count(), 2);
    v.assign(&m);
    assert_eq!(take_log(), ["~Holder"]);
    assert!(gd.get().is_none());
    // SAFETY: alive (held by `v` and `m`).
    assert_eq!(unsafe { &*x }.counters().get_reference_count(), 2);
    drop(m);
    drop(v); // the last holder of `x`
    assert_eq!(debug_zombie_count(), 0);
}

/// Handles: found while the object lives, `None` once freed; cast by class.
#[test]
fn handles_find_live_objects_only() {
    let _serial = serial();
    install();
    let gd = new_emitter();
    let as_object: Gd<Object> = gd.cast::<Object>().unwrap();
    assert_eq!(as_object.id(), gd.id());
    assert!(as_object.cast::<Emitter>().is_some());
    assert!(as_object.cast::<RcEmitter>().is_none());
    let a = gd.get().unwrap();
    let b = a.clone();
    drop(a);
    assert_eq!(b.get_value(), 0);
    drop(b);
    free(gd);
    assert!(gd.get().is_none());
    assert!(as_object.cast::<Emitter>().is_none());
    let _ = take_log();
}

// --- option (b), for comparison -------------------------------------------------------------

/// Option (b) of the pilot: the whole state behind one runtime-checked borrow, taken mutably
/// for the duration of a method (as `&mut self`). The C++ scenario where a receiver reads the
/// emitter during the emission panics: (b) changes the observable behaviour.
struct EmitterB {
    data: RefCell<i64>,
}

impl EmitterB {
    fn set_value(&self, v: i64, receiver: &dyn Fn(&EmitterB)) {
        let mut d = self.data.borrow_mut();
        *d = v;
        receiver(self);
    }

    fn get_value(&self) -> i64 {
        *self.data.borrow()
    }
}

#[test]
fn option_b_refuses_a_receiver_that_reads_the_emitter() {
    let e = EmitterB {
        data: RefCell::new(0),
    };
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        e.set_value(5, &|e| {
            e.get_value();
        })
    }));
    assert!(r.is_err(), "C++ lets the receiver read 5; (b) panics");
}
