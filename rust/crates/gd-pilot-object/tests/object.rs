//! Tests of the Object prototype (pilot of ADR-0008, step 3b): the order of construction,
//! registration, notifications and destruction, the class table during construction and
//! destruction, `cancel_free`, destruction through a base pointer and `cast_to`. The expected
//! orders are the C++ ones, read in core/object/object.{h,cpp} (cited at each step); the
//! classes below stand for C++ classes declared with GDCLASS.

use core::ptr::{self, addr_of_mut};
use gd_pilot_object::object::{
    ClassInfo, GodotClass, NOTIFICATION_POSTINITIALIZE, NOTIFICATION_PREDELETE,
    NOTIFICATION_PREDELETE_CLEANUP, OBJECT_CLASS, OBJECT_DB, Object, cast_to, memdelete_object,
    memnew_object,
};
use gd_pilot_object::object_db::ANCESTRAL_CLASS_REF_COUNTED;
use std::cell::{Cell, RefCell};

/// The tests share the engine's ObjectDB. Without THREADS_ENABLED its lock does nothing, as in
/// C++ (whose engine then runs a single thread), but the test harness runs tests on several
/// threads: they take turns.
static SERIAL: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn serial() -> std::sync::MutexGuard<'static, ()> {
    SERIAL.lock().unwrap_or_else(|e| e.into_inner())
}

thread_local! {
    static LOG: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    /// Whether `Canceller` cancels its deletion.
    static CANCEL: Cell<bool> = const { Cell::new(true) };
}

fn log(s: String) {
    LOG.with_borrow_mut(|l| l.push(s));
}

fn take_log() -> Vec<String> {
    LOG.with_borrow_mut(std::mem::take)
}

/// A member whose destruction is logged.
struct Member(&'static str);

impl Drop for Member {
    fn drop(&mut self) {
        log(format!("drop {}", self.0));
    }
}

// --- Base : Object (defines _notification) --------------------------------------------------

#[repr(C)]
struct Base {
    base: Object,
    /// Members are in cells; the destructor takes them out (step 5: a destroyed object that is
    /// still borrowed stays readable).
    member: RefCell<Option<Member>>,
}

static BASE_CLASS: ClassInfo = ClassInfo {
    name: "Base",
    parent: Some(&OBJECT_CLASS),
    ancestral_class: 0,
    notification: Some(base_notification),
    destruct: base_destruct,
};

unsafe fn base_notification(this: &Object, what: i32) {
    log(format!(
        "Base::_notification({what}) [{}]",
        this.get_class()
    ));
}

unsafe fn base_destruct(this: *mut Object) {
    // SAFETY: a `Base` whose derived parts are destroyed.
    unsafe {
        (*this).set_class(&BASE_CLASS);
        log(format!(
            "~Base [{}] vptr={}",
            (*this).get_class(),
            (*this).class().name
        ));
        drop((*(this as *const Base)).member.take());
        Object::destruct(this);
    }
}

// SAFETY: `#[repr(C)]`, parent first; construct / destruct follow the contract.
unsafe impl GodotClass for Base {
    const CLASS: &'static ClassInfo = &BASE_CLASS;

    unsafe fn construct(this: *mut Self) {
        // SAFETY: storage for a `Base` (the contract).
        unsafe {
            Object::construct(this.cast());
            (*this).base.set_class(&BASE_CLASS);
            addr_of_mut!((*this).member).write(RefCell::new(Some(Member("Base.member"))));
            // object.cpp:2370: Object's constructor registered the object, at this address.
            let id = (*this).base.get_instance_id();
            let found = OBJECT_DB.get_instance(id) == this.cast();
            log(format!(
                "Base() valid_id={} found={found} [{}]",
                id.is_valid(),
                (*this).base.get_class()
            ));
        }
    }
}

// --- Mid : Base (no _notification of its own: skipped) ------------------------------------

#[repr(C)]
struct Mid {
    base: Base,
}

static MID_CLASS: ClassInfo = ClassInfo {
    name: "Mid",
    parent: Some(&BASE_CLASS),
    ancestral_class: 0,
    notification: None,
    destruct: mid_destruct,
};

unsafe fn mid_destruct(this: *mut Object) {
    // SAFETY: a `Mid` whose derived parts are destroyed.
    unsafe {
        (*this).set_class(&MID_CLASS);
        log(format!(
            "~Mid [{}] vptr={}",
            (*this).get_class(),
            (*this).class().name
        ));
        base_destruct(this);
    }
}

// SAFETY: as for `Base`.
unsafe impl GodotClass for Mid {
    const CLASS: &'static ClassInfo = &MID_CLASS;

    unsafe fn construct(this: *mut Self) {
        // SAFETY: storage for a `Mid`.
        unsafe {
            Base::construct(this.cast());
            (*(this as *mut Object)).set_class(&MID_CLASS);
            log(format!("Mid() [{}]", (*(this as *mut Object)).get_class()));
        }
    }
}

// --- Derived : Mid (defines _notification, has a member) ----------------------------------

#[repr(C)]
struct Derived {
    base: Mid,
    member: RefCell<Option<Member>>,
}

static DERIVED_CLASS: ClassInfo = ClassInfo {
    name: "Derived",
    parent: Some(&MID_CLASS),
    ancestral_class: 0,
    notification: Some(derived_notification),
    destruct: derived_destruct,
};

unsafe fn derived_notification(this: &Object, what: i32) {
    log(format!(
        "Derived::_notification({what}) [{}]",
        this.get_class()
    ));
}

unsafe fn derived_destruct(this: *mut Object) {
    // SAFETY: a `Derived`.
    unsafe {
        (*this).set_class(&DERIVED_CLASS);
        log(format!("~Derived [{}]", (*this).get_class()));
        drop((*(this as *const Derived)).member.take());
        mid_destruct(this);
    }
}

// SAFETY: as for `Base`.
unsafe impl GodotClass for Derived {
    const CLASS: &'static ClassInfo = &DERIVED_CLASS;

    unsafe fn construct(this: *mut Self) {
        // SAFETY: storage for a `Derived`.
        unsafe {
            Mid::construct(this.cast());
            (*(this as *mut Object)).set_class(&DERIVED_CLASS);
            addr_of_mut!((*this).member).write(RefCell::new(Some(Member("Derived.member"))));
            log(format!(
                "Derived() [{}]",
                (*(this as *mut Object)).get_class()
            ));
        }
    }
}

// --- Canceller : Object (cancels its deletion on PREDELETE while CANCEL is set) -------------

#[repr(C)]
struct Canceller {
    base: Object,
}

static CANCELLER_CLASS: ClassInfo = ClassInfo {
    name: "Canceller",
    parent: Some(&OBJECT_CLASS),
    ancestral_class: 0,
    notification: Some(canceller_notification),
    destruct: canceller_destruct,
};

unsafe fn canceller_notification(this: &Object, what: i32) {
    log(format!("Canceller::_notification({what})"));
    if what == NOTIFICATION_PREDELETE && CANCEL.get() {
        this.cancel_free();
    }
}

unsafe fn canceller_destruct(this: *mut Object) {
    // SAFETY: a `Canceller`.
    unsafe {
        (*this).set_class(&CANCELLER_CLASS);
        log("~Canceller".into());
        Object::destruct(this);
    }
}

// SAFETY: as for `Base`.
unsafe impl GodotClass for Canceller {
    const CLASS: &'static ClassInfo = &CANCELLER_CLASS;

    unsafe fn construct(this: *mut Self) {
        // SAFETY: storage for a `Canceller`.
        unsafe {
            Object::construct(this.cast());
            (*(this as *mut Object)).set_class(&CANCELLER_CLASS);
        }
    }
}

// --- RcLike : Object, with the REF_COUNTED ancestral class (as RefCounted) -----------------

#[repr(C)]
struct RcLike {
    base: Object,
}

static RCLIKE_CLASS: ClassInfo = ClassInfo {
    name: "RcLike",
    parent: Some(&OBJECT_CLASS),
    ancestral_class: ANCESTRAL_CLASS_REF_COUNTED,
    notification: None,
    destruct: rclike_destruct,
};

unsafe fn rclike_destruct(this: *mut Object) {
    // SAFETY: an `RcLike`.
    unsafe {
        (*this).set_class(&RCLIKE_CLASS);
        Object::destruct(this);
    }
}

// SAFETY: as for `Base`.
unsafe impl GodotClass for RcLike {
    const CLASS: &'static ClassInfo = &RCLIKE_CLASS;

    unsafe fn construct(this: *mut Self) {
        // SAFETY: storage for an `RcLike`.
        unsafe {
            // ref_counted.cpp: `RefCounted() : Object(true)`, then `_define_ancestry`.
            Object::construct_object(this.cast(), true);
            let o = &*(this as *mut Object);
            o.set_class(&RCLIKE_CLASS);
            o._define_ancestry(ANCESTRAL_CLASS_REF_COUNTED);
        }
    }
}

// --- tests ----------------------------------------------------------------------------------

#[test]
fn construction_postinitialize_destruction_order() {
    let _serial = serial();
    let _ = take_log();
    let p = memnew_object::<Derived>();
    let obj = p as *mut Object;
    // SAFETY: a live object.
    let id = unsafe { &*obj }.get_instance_id();
    assert_eq!(
        take_log(),
        [
            // Constructors from Object to the most derived; Object's registered the object
            // (object.cpp:2370); before _initialize, get_class() is the class being
            // constructed (get_gdtype -> _get_typev, virtual).
            "Base() valid_id=true found=true [Base]",
            "Mid() [Mid]",
            "Derived() [Derived]",
            // memnew -> postinitialize_handler -> _postinitialize: POSTINITIALIZE forward
            // (object.cpp:191, _notification_forward), Object first; Mid defines no
            // _notification and is skipped (GDCLASS compares the member pointers).
            "Base::_notification(0) [Derived]",
            "Derived::_notification(0) [Derived]",
        ]
    );
    assert_eq!(NOTIFICATION_POSTINITIALIZE, 0);

    // Virtual dispatch through a base pointer.
    // SAFETY: a live object.
    assert_eq!(unsafe { &*obj }.get_class(), "Derived");
    assert_eq!(OBJECT_DB.get_instance(id), obj);

    // SAFETY: a live object of memnew_object, deleted through its `Object` part.
    unsafe { memdelete_object(obj) };
    assert_eq!(
        take_log(),
        [
            // _predelete (object.cpp:138): PREDELETE then PREDELETE_CLEANUP, both reversed
            // (_notification_backward: the most derived first).
            "Derived::_notification(1) [Derived]",
            "Base::_notification(1) [Derived]",
            "Derived::_notification(3) [Derived]",
            "Base::_notification(3) [Derived]",
            // The destructors from the most derived: body, members, then the parent's. The
            // vptr is the class of the destructor that runs (a virtual call reaches it), but
            // get_class() keeps the class cached by _initialize (object.cpp:185, 2191).
            "~Derived [Derived]",
            "drop Derived.member",
            "~Mid [Derived] vptr=Mid",
            "~Base [Derived] vptr=Base",
            "drop Base.member",
        ]
    );
    assert_eq!(
        (NOTIFICATION_PREDELETE, NOTIFICATION_PREDELETE_CLEANUP),
        (1, 3)
    );
    // ~Object left ObjectDB (object.cpp:2430).
    assert!(OBJECT_DB.get_instance(id).is_null());
}

#[test]
fn cancel_free_keeps_the_object() {
    let _serial = serial();
    let _ = take_log();
    CANCEL.set(true);
    let p = memnew_object::<Canceller>() as *mut Object;
    // SAFETY: a live object.
    let id = unsafe { &*p }.get_instance_id();
    assert_eq!(take_log(), ["Canceller::_notification(0)"]);

    // PREDELETE: cancel_free -> _predelete returns false: no cleanup, no destructor.
    // SAFETY: a live object of memnew_object.
    unsafe { memdelete_object(p) };
    assert_eq!(take_log(), ["Canceller::_notification(1)"]);
    assert_eq!(OBJECT_DB.get_instance(id), p);

    // A later deletion that is not cancelled.
    CANCEL.set(false);
    // SAFETY: still a live object of memnew_object.
    unsafe { memdelete_object(p) };
    assert_eq!(
        take_log(),
        [
            "Canceller::_notification(1)",
            "Canceller::_notification(3)",
            "~Canceller",
        ]
    );
    assert!(OBJECT_DB.get_instance(id).is_null());
}

#[test]
fn cast_to_by_class_and_by_ancestry() {
    let _serial = serial();
    let _ = take_log();
    let d = memnew_object::<Derived>() as *mut Object;
    let r = memnew_object::<RcLike>() as *mut Object;
    let o = memnew_object::<Object>();
    let _ = take_log();

    // SAFETY: null or live objects, for every cast below.
    unsafe {
        // By is_class_ptr (no ancestral class of their own).
        assert_eq!(cast_to::<Base>(d), d.cast());
        assert_eq!(cast_to::<Mid>(d), d.cast());
        assert_eq!(cast_to::<Derived>(d), d.cast());
        assert_eq!(cast_to::<Object>(d), d);
        assert!(cast_to::<Derived>(o).is_null());
        assert!(cast_to::<Base>(r).is_null());
        assert!(cast_to::<Canceller>(d).is_null());
        assert!(cast_to::<Base>(ptr::null_mut()).is_null());
        // By the ancestry bits (RcLike has its own flag).
        assert_eq!(cast_to::<RcLike>(r), r.cast());
        assert!(cast_to::<RcLike>(d).is_null());
    }

    // An object built with Object(true) has the reference bit in its ObjectID.
    // SAFETY: live objects.
    unsafe {
        assert!((*r).is_ref_counted());
        assert!((*r).get_instance_id().is_ref_counted());
        assert!(!(*d).get_instance_id().is_ref_counted());
        assert_eq!((*o).get_class(), "Object");
    }

    // SAFETY: live objects of memnew_object.
    unsafe {
        memdelete_object(d);
        memdelete_object(r);
        memdelete_object(o);
    }
    let log = take_log();
    assert_eq!(log.last().map(String::as_str), Some("drop Base.member"));
}
