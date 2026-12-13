//! Parity tests of the properties of the reduced ClassDB (pilot of ADR-0008, step 6) against the
//! reference engine (port/oracle/project/units/core__object__class_db.gd), on a test class that
//! binds what the native class Resource binds (core/io/resource.cpp:770-777: two signals, a
//! group, four properties): the property list ClassDB keeps, then `set` / `get` and
//! `class_set_property` / `class_get_property` with values of the right type, of another type
//! (the setter runs with the converted value, the call is not valid), on names that are no
//! property, on a method's and a signal's name; and the `changed` signal the name's setter
//! emits, recorded by the logger script.

// The oracle tests need DEBUG_ENABLED (the oracle is a debug build): their helpers are unused
// without.
#![cfg_attr(not(feature = "debug-features"), allow(dead_code, unused_imports))]

use core::cell::{Cell, RefCell};
use core::ffi::c_void;
use core::ptr::addr_of_mut;
use gd_core::core_globals::CoreGlobals;
use gd_core::error::error_list::Error;
use gd_core::error::error_macros::{ErrorHandlerList, ErrorHandlerType, add_error_handler};
use gd_core::string::ustring::String as GString;
use gd_parity::{Value, as_bool, as_int, as_list, as_string, golden, tag};
use gd_pilot_object::class_db::{
    ClassDb, bind_object_methods, bind_ref_counted_methods, class_get_property, class_set_property,
    d_method, install, installed, object_get, object_set,
};
use gd_pilot_object::handle::Gd;
use gd_pilot_object::method_bind::{MethodBind, PropertyInfo};
use gd_pilot_object::object::{
    CallError, CallErrorKind, ClassInfo, GodotClass, Object, memdelete_object, memnew_object,
};
use gd_pilot_object::object_db::ANCESTRAL_CLASS_REF_COUNTED;
use gd_pilot_object::ref_counted::{REF_COUNTED_CLASS, RefCounted};
use gd_pilot_object::signals::{Callable, connect, emit_signalp, signal_info};
use gd_pilot_object::variant::{Variant, VariantType};
use std::sync::Mutex;

const UNIT: &str = "core/object/class_db";

/// The tests share the engine's ObjectDB (see tests/object.rs).
static SERIAL: Mutex<()> = Mutex::new(());

thread_local! {
    static ERRORS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    /// The logger script's log.
    static LOG: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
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
    ERRORS.with_borrow_mut(|l| l.push(text.into()));
}

fn install_handler() {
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

// --- the test Resource ------------------------------------------------------------------

/// What core/io/resource binds (its other members are not needed here).
#[repr(C)]
struct Resource {
    base: RefCounted,
    name: RefCell<GString>,
    local_to_scene: Cell<bool>,
    path: RefCell<GString>,
    scene_unique_id: RefCell<GString>,
}

static RESOURCE_CLASS: ClassInfo = ClassInfo {
    name: "Resource",
    parent: Some(&REF_COUNTED_CLASS),
    ancestral_class: ANCESTRAL_CLASS_REF_COUNTED,
    notification: None,
    destruct: resource_destruct,
};

unsafe fn resource_destruct(this: *mut Object) {
    // SAFETY: a `Resource` whose derived parts are destroyed; its members taken out in the
    // reverse order of their declaration.
    unsafe {
        (*this).set_class(&RESOURCE_CLASS);
        let r = &*(this as *const Resource);
        drop(r.scene_unique_id.take());
        drop(r.path.take());
        drop(r.name.take());
        RefCounted::destruct(this);
    }
}

// SAFETY: `#[repr(C)]`, parent first; construct / destruct follow the contract.
unsafe impl GodotClass for Resource {
    const CLASS: &'static ClassInfo = &RESOURCE_CLASS;

    unsafe fn construct(this: *mut Self) {
        // SAFETY: storage for a `Resource` (the contract).
        unsafe {
            RefCounted::construct(this.cast());
            (*(this as *mut Object)).set_class(&RESOURCE_CLASS);
            addr_of_mut!((*this).name).write(RefCell::new(GString::new()));
            addr_of_mut!((*this).local_to_scene).write(Cell::new(false));
            addr_of_mut!((*this).path).write(RefCell::new(GString::new()));
            addr_of_mut!((*this).scene_unique_id).write(RefCell::new(GString::new()));
        }
    }
}

impl Resource {
    fn as_object(&self) -> &Object {
        self.base.as_object()
    }

    /// `Resource::emit_changed()` (resource.cpp:49), not blocked and not within a load:
    /// `emit_signal("changed")`.
    fn emit_changed(&self) {
        emit_signalp(
            installed(),
            self.as_object(),
            &GString::from("changed"),
            &[],
        );
    }

    /// `Resource::set_name(p_name)` (resource.cpp:189).
    fn set_name(&self, name: GString) {
        *self.name.borrow_mut() = name;
        self.emit_changed();
    }
}

/// `Resource::_bind_methods()` (resource.cpp), what this test needs. (`set_path` and
/// `set_scene_unique_id` are plain setters here: the tests list these properties but do not
/// set them.)
fn bind_resource(db: &mut ClassDb) {
    db.register_class(&RESOURCE_CLASS);
    db.bind_method(
        d_method("set_path", &["path"]),
        MethodBind::bind1(|r: &Resource, p: GString| *r.path.borrow_mut() = p, false),
        &[],
    );
    db.bind_method(
        d_method("get_path", &[]),
        MethodBind::bind0_r(|r: &Resource| r.path.borrow().clone(), true),
        &[],
    );
    db.bind_method(
        d_method("set_name", &["name"]),
        MethodBind::bind1(|r: &Resource, n: GString| r.set_name(n), false),
        &[],
    );
    db.bind_method(
        d_method("get_name", &[]),
        MethodBind::bind0_r(|r: &Resource| r.name.borrow().clone(), true),
        &[],
    );
    db.bind_method(
        d_method("set_local_to_scene", &["enable"]),
        MethodBind::bind1(|r: &Resource, b: bool| r.local_to_scene.set(b), false),
        &[],
    );
    db.bind_method(
        d_method("is_local_to_scene", &[]),
        MethodBind::bind0_r(|r: &Resource| r.local_to_scene.get(), true),
        &[],
    );
    db.bind_method(
        d_method("set_scene_unique_id", &["id"]),
        MethodBind::bind1(
            |r: &Resource, id: GString| *r.scene_unique_id.borrow_mut() = id,
            false,
        ),
        &[],
    );
    db.bind_method(
        d_method("get_scene_unique_id", &[]),
        MethodBind::bind0_r(|r: &Resource| r.scene_unique_id.borrow().clone(), true),
        &[],
    );
    db.add_signal("Resource", signal_info("changed"));
    db.add_signal("Resource", signal_info("setup_local_to_scene_requested"));

    let prop = |t: VariantType, name: &str, usage: u32| PropertyInfo {
        name: GString::from(name),
        ..PropertyInfo::new(t, 0, usage)
    };
    db.add_property_group("Resource", "Resource", "resource_", 0);
    db.add_property(
        "Resource",
        prop(VariantType::Bool, "resource_local_to_scene", 6),
        "set_local_to_scene",
        "is_local_to_scene",
        -1,
    );
    db.add_property(
        "Resource",
        prop(VariantType::String, "resource_path", 4),
        "set_path",
        "get_path",
        -1,
    );
    db.add_property(
        "Resource",
        prop(VariantType::String, "resource_name", 6),
        "set_name",
        "get_name",
        -1,
    );
    db.add_property(
        "Resource",
        prop(VariantType::String, "resource_scene_unique_id", 0),
        "set_scene_unique_id",
        "get_scene_unique_id",
        -1,
    );
}

fn db_with_resource() -> &'static ClassDb {
    let mut db = ClassDb::new();
    bind_object_methods(&mut db);
    bind_ref_counted_methods(&mut db);
    bind_resource(&mut db);
    install(db)
}

/// The logger script: `on_changed()` records "changed".
fn logger_callp(
    _o: &Object,
    method: &GString,
    args: &[&Variant],
    r_error: &mut CallError,
) -> Variant {
    if *method != GString::from("on_changed") {
        r_error.error = CallErrorKind::InvalidMethod;
        return Variant::new();
    }
    assert!(args.is_empty());
    r_error.error = CallErrorKind::CallOk;
    LOG.with_borrow_mut(|l| l.push("changed".into()));
    Variant::new()
}

// --- tests ----------------------------------------------------------------------------------

fn gstr(v: &Value) -> GString {
    GString::from(as_string(v).as_str())
}

fn prop(v: &Value) -> PropertyInfo {
    let p = as_list(v);
    PropertyInfo {
        name: gstr(&p[0]),
        type_: as_int(&p[1]) as u32,
        class_name: gstr(&p[2]),
        hint: as_int(&p[3]) as u32,
        hint_string: gstr(&p[4]),
        usage: as_int(&p[5]) as u32,
    }
}

/// The property list ClassDB keeps for Resource: its group, then its four properties, with
/// their types and usages.
#[test]
fn property_list_matches_cpp() {
    let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    install_handler();
    let db = db_with_resource();
    let list = db.get_property_list("Resource", true);
    let g = golden(UNIT, "property_list_resource");
    let expected: Vec<PropertyInfo> = as_list(&g["value"]).iter().map(prop).collect();
    assert!(list == expected);
}

/// A result as the golden shows it.
fn show(v: &Value) -> String {
    match tag(v) {
        "nil" => "nil".into(),
        "bool" => as_bool(v).to_string(),
        "int" => as_int(v).to_string(),
        "String" => format!("{:?}", as_string(v)),
        "Array" => format!(
            "[{}]",
            as_list(v).iter().map(show).collect::<Vec<_>>().join(", ")
        ),
        t => panic!("unexpected golden type {t}"),
    }
}

fn show_variant(v: &Variant) -> String {
    match v.get_type() {
        VariantType::Nil => "nil".into(),
        VariantType::Bool => v.booleanize().to_string(),
        VariantType::Int => v.to_i64().to_string(),
        VariantType::String => format!("{:?}", v.stringify().to_string()),
        t => panic!("unexpected type {t:?}"),
    }
}

/// The 13 steps of the oracle: same results, same `changed` emissions, no error.
#[cfg(feature = "debug-features")]
#[test]
fn properties_match_cpp() {
    let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    install_handler();
    let db = db_with_resource();

    // SAFETY: a live object of memnew_object.
    let logger = unsafe { Gd::from_ptr(memnew_object::<Object>()) };
    logger
        .get()
        .unwrap()
        .set_script_methods(Some((&["on_changed"], logger_callp)));
    // SAFETY: the same.
    let res = unsafe { Gd::from_ptr(memnew_object::<Resource>()) };
    // A Ref of the script (`var res := Resource.new()`) keeps it alive.
    // SAFETY: a live RefCounted object of memnew_object.
    let res_ref = unsafe { Variant::from_object(res.as_ptr() as *const Object) };
    assert_eq!(
        connect(
            db,
            res.get().unwrap().as_object(),
            &GString::from("changed"),
            &Callable::new(logger.id(), &GString::from("on_changed")),
            0,
        ),
        Error::Ok
    );

    let g = golden(UNIT, "properties");
    let rows = as_list(&g["value"]);
    let mut step = 0usize;
    let mut check = |result: String| {
        let r = as_list(&rows[step]);
        let desc = as_string(&r[0]);
        assert_eq!(result, show(&r[1]), "step {step} ({desc}): result");
        let log: Vec<String> = as_list(&r[2]).iter().map(as_string).collect();
        assert_eq!(
            LOG.with_borrow(Vec::clone),
            log,
            "step {step} ({desc}): log"
        );
        assert_eq!(
            ERRORS.with_borrow(Vec::clone),
            Vec::<String>::new(),
            "step {step}: errors"
        );
        step += 1;
    };
    let begin = || {
        LOG.with_borrow_mut(Vec::clear);
        ERRORS.with_borrow_mut(Vec::clear);
    };
    let n = |s: &str| GString::from(s);
    let p = || res.get().unwrap().as_object().as_ptr();
    let err = |e: Error| (e as i64).to_string();
    let s = |t: &str| Variant::from_string(&GString::from(t));

    // SAFETY (every call below): a live object, borrowed by its handle for the call.
    unsafe {
        begin();
        check(show_variant(&object_get(db, p(), &n("resource_name")).0));

        begin();
        object_set(db, p(), &n("resource_name"), &s("abc"));
        check(show_variant(&object_get(db, p(), &n("resource_name")).0));

        begin();
        let a = err(class_set_property(db, p(), &n("resource_name"), &s("def")));
        let b = show_variant(&class_get_property(db, p(), &n("resource_name")));
        check(format!("[{a}, {b}]"));

        begin();
        let a = err(class_set_property(
            db,
            p(),
            &n("resource_name"),
            &Variant::from_i64(5),
        ));
        let b = show_variant(&object_get(db, p(), &n("resource_name")).0);
        check(format!("[{a}, {b}]"));

        for v in [s("yes"), Variant::from_i64(0), Variant::from_bool(true)] {
            begin();
            let a = err(class_set_property(
                db,
                p(),
                &n("resource_local_to_scene"),
                &v,
            ));
            let b = show_variant(&object_get(db, p(), &n("resource_local_to_scene")).0);
            check(format!("[{a}, {b}]"));
        }

        for name in ["no_such", "is_class", "changed"] {
            begin();
            check(err(class_set_property(
                db,
                p(),
                &n(name),
                &Variant::from_i64(1),
            )));
        }

        begin();
        check(show_variant(&class_get_property(db, p(), &n("no_such"))));

        begin();
        check(show_variant(&object_get(db, p(), &n("no_such")).0));

        begin();
        object_set(db, p(), &n("no_such"), &Variant::from_i64(1));
        check(show_variant(&object_get(db, p(), &n("no_such")).0));
    }
    assert_eq!(step, rows.len());

    drop(res_ref); // the last reference: the Resource is destroyed
    assert!(res.get().is_none());
    // SAFETY: a live object of memnew_object, borrowed by no one.
    unsafe { memdelete_object(logger.as_ptr()) };
}

/// The checks of `add_property` (gdtype.cpp:212): a name already taken, a setter or a getter
/// that is no method, or that takes the wrong number of arguments.
#[cfg(feature = "debug-features")]
#[test]
fn add_property_refuses_what_cpp_refuses() {
    let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    install_handler();
    let mut db = ClassDb::new();
    bind_object_methods(&mut db);
    bind_ref_counted_methods(&mut db);
    bind_resource(&mut db);
    ERRORS.with_borrow_mut(Vec::clear);
    let prop = |name: &str| PropertyInfo {
        name: GString::from(name),
        ..PropertyInfo::new(VariantType::String, 0, 6)
    };
    db.add_property(
        "Resource",
        prop("resource_name"),
        "set_name",
        "get_name",
        -1,
    );
    db.add_property("Resource", prop("a"), "no_setter", "get_name", -1);
    db.add_property("Resource", prop("b"), "get_name", "get_name", -1);
    db.add_property("Resource", prop("c"), "set_name", "set_name", -1);
    db.add_property("Resource", prop("is_class"), "", "", -1);
    assert_eq!(
        ERRORS.with_borrow(Vec::clone),
        [
            "Object 'Resource' already has member 'resource_name'.",
            "Invalid setter 'Resource::no_setter' for property 'a'.",
            "Invalid function for setter 'Resource::get_name' for property 'b'.",
            "Invalid function for getter 'Resource::set_name' for property 'c'.",
            "Object 'Resource' already has member 'is_class'.",
        ]
    );
    assert_eq!(db.get_property_list("Resource", true).len(), 5);
}
