//! Parity tests of the MethodBind / ClassDB prototype (pilot of ADR-0008, step 6) against the
//! reference engine (port/oracle/project/units/core__object__method_bind.gd):
//! - the compatibility hash (the one GDExtension finds methods with) of every method of Object
//!   and RefCounted, recomputed from its MethodInfo;
//! - the MethodInfo of the methods the prototype binds, field by field;
//! - generic calls through `callv` (errors, what the method received, the value returned);
//! - `ptrcall` with the encodings of method_ptrcall.h, through the GDExtension entry point.

use core::ffi::c_void;
use core::ptr;
use gd_core::core_globals::CoreGlobals;
use gd_core::error::error_macros::{ErrorHandlerList, ErrorHandlerType, add_error_handler};
use gd_core::object::object_id::ObjectID;
use gd_core::string::ustring::String as GString;
use gd_parity::{Value, as_bool, as_float, as_int, as_list, as_string, golden, tag};
use gd_pilot_object::class_db::{
    ClassDb, bind_object_methods, bind_ref_counted_methods, callv, d_method,
};
use gd_pilot_object::handle::Gd;
use gd_pilot_object::method_bind::{
    MethodBind, MethodInfo, PropertyInfo, StringName, compatibility_hash,
    object_method_bind_ptrcall,
};
use gd_pilot_object::object::{ClassInfo, GodotClass, OBJECT_CLASS, Object, memnew_object};
use gd_pilot_object::ref_counted::RefCounted;
use gd_pilot_object::variant::{Variant, VariantType};
use std::cell::RefCell;
use std::sync::Mutex;

const UNIT: &str = "core/object/method_bind";

/// The tests share the engine's ObjectDB (see tests/object.rs).
static SERIAL: Mutex<()> = Mutex::new(());

fn serial() -> std::sync::MutexGuard<'static, ()> {
    SERIAL.lock().unwrap_or_else(|e| e.into_inner())
}

thread_local! {
    /// The engine errors of this thread, as stderr shows them: (type, text).
    static ERRORS: RefCell<Vec<(String, String)>> = const { RefCell::new(Vec::new()) };
    /// What `Logger::_notification` received.
    static RECEIVED: RefCell<Vec<i64>> = const { RefCell::new(Vec::new()) };
}

/// The default logger prints the message, or the error when there is no message.
#[allow(clippy::too_many_arguments)]
fn handler(
    _ud: *mut c_void,
    _function: &str,
    _file: &str,
    _line: i32,
    error: &str,
    message: &str,
    _ed: bool,
    t: ErrorHandlerType,
) {
    let text = if message.is_empty() { error } else { message };
    let kind = match t {
        ErrorHandlerType::ErrHandlerWarning => "WARNING",
        _ => "ERROR",
    };
    ERRORS.with_borrow_mut(|l| l.push((kind.into(), text.into())));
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

fn take_errors() -> Vec<(String, String)> {
    ERRORS.with_borrow_mut(std::mem::take)
}

// --- golden decoding --------------------------------------------------------------------------

fn gstr(v: &Value) -> GString {
    GString::from(as_string(v).as_str())
}

/// `[name, type, class_name, hint, hint_string, usage]`.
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

/// A golden value as a Variant of the prototype's types; `None` for the other types.
fn to_variant(v: &Value) -> Option<Variant> {
    Some(match tag(v) {
        "nil" => Variant::new(),
        "bool" => Variant::from_bool(as_bool(v)),
        "int" => Variant::from_i64(as_int(v)),
        "float" => Variant::from_f64(as_float(v)),
        "String" => Variant::from_string(&gstr(v)),
        "StringName" => Variant::from_string_name(&gstr(v)),
        _ => return None,
    })
}

fn same_variant(a: &Variant, golden: &Value) -> bool {
    let b = to_variant(golden).expect("a type of the prototype");
    a.get_type() == b.get_type() && a.hash() == b.hash()
}

// --- the compatibility hash -------------------------------------------------------------------

/// Every method of Object and RefCounted (62 + 4): the hash recomputed from the MethodInfo the
/// engine lists equals the engine's. The default arguments of the prototype's types are
/// rebuilt and hashed (`Variant::hash`, compared too); the others (an Array) come with the
/// hash the engine gave them.
#[test]
fn compatibility_hash_matches_cpp() {
    let (mut rebuilt, mut given) = (0, 0);
    for case in ["method_infos_object", "method_infos_refcounted"] {
        let g = golden(UNIT, case);
        for row in as_list(&g["value"]) {
            let r = as_list(row);
            let name = as_string(&r[0]);
            let flags = as_int(&r[1]) as u32;
            let hash = as_int(&r[2]) as u32;
            let return_val = prop(&r[3]);
            let arguments: Vec<PropertyInfo> = as_list(&r[4]).iter().map(prop).collect();
            let defs = as_list(&r[5]);
            let def_hashes: Vec<u32> = defs.iter().map(|d| as_int(&as_list(d)[1]) as u32).collect();
            let values: Option<Vec<Variant>> =
                defs.iter().map(|d| to_variant(&as_list(d)[0])).collect();
            let computed = match values {
                Some(default_arguments) => {
                    for (v, h) in default_arguments.iter().zip(&def_hashes) {
                        assert_eq!(v.hash(), *h, "{case} {name}: Variant::hash");
                    }
                    rebuilt += 1;
                    MethodInfo {
                        name: GString::from(name.as_str()),
                        return_val,
                        flags,
                        arguments,
                        default_arguments,
                    }
                    .get_compatibility_hash()
                }
                None => {
                    given += 1;
                    compatibility_hash(&return_val, flags, &arguments, &def_hashes)
                }
            };
            assert_eq!(computed, hash, "{case} {name}");
        }
    }
    assert_eq!((rebuilt, given), (65, 1));
}

// --- the bound methods --------------------------------------------------------------------------

/// The methods the prototype binds (Object::_bind_methods and RefCounted::_bind_methods, a
/// subset) list the same MethodInfo as the engine: flags, return value, arguments (names with
/// DEBUG_ENABLED, as `get_argument_info` gives them), default arguments, hash.
#[test]
fn bound_methods_give_the_cpp_method_infos() {
    let _serial = serial();
    install();
    let mut db = ClassDb::new();
    bind_object_methods(&mut db);
    bind_ref_counted_methods(&mut db);
    let mut checked = 0;
    for (class, case) in [
        ("Object", "method_infos_object"),
        ("RefCounted", "method_infos_refcounted"),
    ] {
        let g = golden(UNIT, case);
        let rows = as_list(&g["value"]);
        for mi in db.get_method_list(class, true) {
            let r = as_list(
                rows.iter()
                    .find(|r| gstr(&as_list(r)[0]) == mi.name)
                    .expect("a method of the engine"),
            );
            assert_eq!(mi.flags, as_int(&r[1]) as u32);
            let hash = as_int(&r[2]) as u32;
            assert_eq!(mi.get_compatibility_hash(), hash);
            // A virtual method has only its MethodInfo; a bound one has its MethodBind too.
            if let Some(mb) = db.get_method(class, &mi.name) {
                assert_eq!(mb.get_hash(), hash);
            }
            assert!(mi.return_val == prop(&r[3]));
            let args: Vec<PropertyInfo> = as_list(&r[4]).iter().map(prop).collect();
            assert_eq!(mi.arguments.len(), args.len());
            for (a, b) in mi.arguments.iter().zip(&args) {
                let mut b = b.clone();
                if !cfg!(feature = "debug-features") && mi.flags & 16 == 0 {
                    // Without DEBUG_ENABLED, ClassDB keeps no argument names (a variadic
                    // method keeps those of its MethodInfo).
                    b.name = GString::new();
                }
                assert!(*a == b);
            }
            let defs = as_list(&r[5]);
            assert_eq!(mi.default_arguments.len(), defs.len());
            for (v, d) in mi.default_arguments.iter().zip(defs) {
                assert!(same_variant(v, &as_list(d)[0]));
                assert_eq!(v.hash(), as_int(&as_list(d)[1]) as u32);
            }
            checked += 1;
        }
    }
    // 9 methods, `emit_signal` and `call` (variadic), and with DEBUG_ENABLED the virtual
    // methods `free`, `_init`, `_to_string`, `_notification`, `_set`.
    assert_eq!(
        checked,
        if cfg!(feature = "debug-features") {
            16
        } else {
            11
        }
    );
}

// --- generic calls ------------------------------------------------------------------------------

/// The oracle's logger script: its `_notification` records what it receives (here, the
/// stand-in of a script instance's `notification`).
fn logger_script(_o: &Object, what: i32, _reversed: bool) {
    RECEIVED.with_borrow_mut(|r| r.push(what as i64));
}

/// A test class of the prototype, for the methods bound below.
#[repr(C)]
struct Logger {
    base: Object,
}

static LOGGER_CLASS: ClassInfo = ClassInfo {
    name: "Logger",
    parent: Some(&OBJECT_CLASS),
    ancestral_class: 0,
    notification: None,
    destruct: logger_destruct,
};

unsafe fn logger_destruct(this: *mut Object) {
    // SAFETY: a `Logger` whose derived parts are destroyed.
    unsafe {
        (*this).set_class(&LOGGER_CLASS);
        Object::destruct(this);
    }
}

// SAFETY: `#[repr(C)]`, parent first; construct / destruct follow the contract.
unsafe impl GodotClass for Logger {
    const CLASS: &'static ClassInfo = &LOGGER_CLASS;

    unsafe fn construct(this: *mut Self) {
        // SAFETY: storage for a `Logger` (the contract).
        unsafe {
            Object::construct(this.cast());
            (*(this as *mut Object)).set_class(&LOGGER_CLASS);
        }
    }
}

fn db_with_logger() -> ClassDb {
    let mut db = ClassDb::new();
    bind_object_methods(&mut db);
    db.register_class(&LOGGER_CLASS);
    db
}

fn free(gd: Gd<Logger>) {
    // SAFETY: a live object of memnew_object, borrowed by no one.
    unsafe { gd_pilot_object::object::memdelete_object(gd.as_ptr() as *mut Object) };
}

/// The engine's errors, case by case (each case starts with the oracle's marker).
#[cfg(feature = "debug-features")]
fn cpp_errors_by_case() -> Vec<Vec<(String, String)>> {
    let g = golden(UNIT, "stderr_errors");
    let mut cases: Vec<Vec<(String, String)>> = Vec::new();
    for line in as_list(&g["value"]) {
        let l = as_list(line);
        let (kind, text) = (as_string(&l[0]), as_string(&l[1]));
        if text.starts_with("case ") {
            cases.push(Vec::new());
        } else {
            cases.last_mut().expect("a marker first").push((kind, text));
        }
    }
    cases
}

/// The 20 calls of the oracle through `callv`: too few, too many and invalid arguments (the
/// method still runs with the converted value; with two invalid arguments the first is
/// named), default arguments, strict conversions (FLOAT and BOOL to INT, INT and FLOAT to
/// BOOL), NIL refused, the return value dropped on error. Same errors, same values received,
/// same results.
#[cfg(feature = "debug-features")]
#[test]
fn callv_matches_cpp() {
    let _serial = serial();
    install();
    // Installed: the variadic `call` and `emit_signal` reach it without a parameter.
    let db = gd_pilot_object::class_db::install(db_with_logger());
    // As in the oracle: an Object whose script records its notifications.
    // SAFETY: a live object of memnew_object.
    let gd = unsafe { Gd::from_ptr(memnew_object::<Object>()) };
    gd.get()
        .unwrap()
        .set_script_notification(Some(logger_script));
    let errors = cpp_errors_by_case();
    let g = golden(UNIT, "callv");
    let rows = as_list(&g["value"]);
    assert_eq!(rows.len(), errors.len());
    for (k, row) in rows.iter().enumerate() {
        let r = as_list(row);
        let method = gstr(&r[0]);
        let args: Vec<Variant> = as_list(&r[1])
            .iter()
            .map(|v| to_variant(v).expect("a type of the prototype"))
            .collect();
        RECEIVED.with_borrow_mut(Vec::clear);
        let _ = take_errors();
        let ret = {
            let o = gd.get().unwrap();
            // SAFETY: a live object, borrowed, through its full pointer.
            unsafe { callv(db, o.as_ptr(), &method, &args) }
        };
        assert_eq!(take_errors(), errors[k], "case {k}: errors");
        assert!(same_variant(&ret, &r[2]), "case {k}: returned");
        let received: Vec<i64> = as_list(&r[3]).iter().map(as_int).collect();
        assert_eq!(
            RECEIVED.with_borrow(Vec::clone),
            received,
            "case {k}: received"
        );
        let o = gd.get().unwrap();
        assert_eq!(o.is_blocking_signals(), as_bool(&r[4]), "case {k}: blocked");
        o.set_block_signals(false);
    }
    // SAFETY: a live object of memnew_object, borrowed by no one.
    unsafe { gd_pilot_object::object::memdelete_object(gd.as_ptr()) };
}

/// Without DEBUG_ENABLED nothing is checked (binder_common.h:176): extra arguments are
/// ignored, an argument of another type is converted, and no error is reported.
#[cfg(not(feature = "debug-features"))]
#[test]
fn callv_checks_nothing_without_debug() {
    let _serial = serial();
    install();
    let db = db_with_logger();
    // SAFETY: a live object of memnew_object.
    let gd = unsafe { Gd::from_ptr(memnew_object::<Logger>()) };
    gd.get()
        .unwrap()
        .base
        .set_script_notification(Some(logger_script));
    let call = |args: &[Variant]| {
        RECEIVED.with_borrow_mut(Vec::clear);
        let o = gd.get().unwrap();
        // SAFETY: a live object, borrowed, through its full pointer.
        unsafe { callv(&db, o.base.as_ptr(), &GString::from("notification"), args) };
        RECEIVED.with_borrow(Vec::clone)
    };
    let _ = take_errors();
    assert_eq!(
        call(&[
            Variant::from_i64(7),
            Variant::from_bool(true),
            Variant::from_i64(5)
        ]),
        [7]
    );
    assert_eq!(call(&[Variant::from_string(&GString::from("x"))]), [0]);
    assert_eq!(take_errors(), []);
    free(gd);
}

/// Default arguments fill the missing last arguments, in order; a method without names for
/// all its arguments lists `_unnamed_arg<i>` in debug (method_bind.cpp, get_argument_info).
#[test]
fn default_arguments_and_unnamed_arguments() {
    let _serial = serial();
    install();
    let mut db = db_with_logger();
    db.bind_method(
        d_method("digits", &["a"]),
        MethodBind::bind3_r(
            |_: &Logger, a: i64, b: i64, c: i64| a * 100 + b * 10 + c,
            true,
        ),
        &[Variant::from_i64(2), Variant::from_i64(3)],
    );
    // SAFETY: a live object of memnew_object.
    let gd = unsafe { Gd::from_ptr(memnew_object::<Logger>()) };
    let digits = GString::from("digits");
    let call = |args: &[Variant]| {
        let o = gd.get().unwrap();
        // SAFETY: a live object, borrowed, through its full pointer.
        unsafe { callv(&db, o.base.as_ptr(), &digits, args) }
    };
    assert_eq!(call(&[Variant::from_i64(1)]).to_i64(), 123);
    assert_eq!(
        call(&[Variant::from_i64(1), Variant::from_i64(5)]).to_i64(),
        153
    );
    let mb = db.get_method("Logger", &digits).unwrap();
    assert_eq!(mb.get_default_argument(1).to_i64(), 2);
    assert!(!mb.has_default_argument(0));
    if cfg!(feature = "debug-features") {
        let _ = take_errors();
        assert_eq!(call(&[]).get_type(), VariantType::Nil);
        assert_eq!(
            take_errors(),
            [(
                "ERROR".into(),
                "Error calling method from 'callv': 'Logger::digits': Method expected 3 argument(s), but called with 0."
                    .into()
            )]
        );
        let names: Vec<GString> = (0..3).map(|i| mb.get_argument_info(i).name).collect();
        assert_eq!(
            names,
            ["a", "_unnamed_arg1", "_unnamed_arg2"].map(GString::from)
        );
    }
    free(gd);
}

/// The debug checks of `bind_methodfi` (class_db.cpp:1606): a method bound twice, more names
/// or more default arguments than arguments, a class not registered.
#[cfg(feature = "debug-features")]
#[test]
fn bind_methodfi_refuses_what_cpp_refuses() {
    let _serial = serial();
    install();
    let mut db = db_with_logger();
    let _ = take_errors();
    let none = |e: &str| ("ERROR".to_string(), e.to_string());
    assert!(
        db.bind_method(
            d_method("is_blocking_signals", &[]),
            MethodBind::bind0_r(|o: &Object| o.is_blocking_signals(), true),
            &[]
        )
        .is_none()
    );
    assert!(
        db.bind_method(
            d_method("one", &["a", "b"]),
            MethodBind::bind1(|_: &Logger, _: i64| {}, false),
            &[]
        )
        .is_none()
    );
    assert!(
        db.bind_method(
            d_method("two", &["a"]),
            MethodBind::bind1(|_: &Logger, _: i64| {}, false),
            &[Variant::from_i64(1), Variant::from_i64(2)]
        )
        .is_none()
    );
    assert!(
        db.bind_method(
            d_method("three", &[]),
            MethodBind::bind0(|_: &RefCounted| {}, false),
            &[]
        )
        .is_none()
    );
    assert_eq!(
        take_errors(),
        [
            none("Class 'Object' already has a method 'is_blocking_signals'."),
            none(
                "Method definition provides more arguments than the method actually has 'Logger::one'."
            ),
            none(
                "Method definition for 'Logger::two' provides more default arguments than the method has arguments."
            ),
            none("Couldn't bind method 'three' for instance 'RefCounted'."),
        ]
    );
}

// --- ptrcall --------------------------------------------------------------------------------

fn ptrcall(mb: &MethodBind, object: *mut Object, args: &[*const c_void], ret: *mut c_void) {
    // SAFETY: a live method bind; a live object of its class; the encodings of each test.
    unsafe {
        object_method_bind_ptrcall(
            mb as *const MethodBind as *const c_void,
            object as *mut c_void,
            args.as_ptr(),
            ret,
        )
    };
}

/// `ptrcall` through the GDExtension entry point, with the encodings of method_ptrcall.h: an
/// `int` argument read from an `int64_t` (truncated), a `bool` from one byte (non-zero is
/// true), a `StringName` in place; returns written as `uint8_t` (bool), `int64_t` (int32),
/// `uint64_t` (ObjectID).
#[test]
fn ptrcall_uses_the_cpp_encodings() {
    let _serial = serial();
    install();
    let mut db = db_with_logger();
    bind_ref_counted_methods(&mut db);
    let gd = {
        // SAFETY: a live object of memnew_object.
        unsafe { Gd::from_ptr(memnew_object::<Logger>()) }
    };
    let o = gd.get().unwrap();
    o.base.set_script_notification(Some(logger_script));
    let obj = o.base.as_ptr();
    let method = |c: &str, m: &str| db.get_method(c, &GString::from(m)).unwrap();

    // notification(int what, bool reversed)
    RECEIVED.with_borrow_mut(Vec::clear);
    let what: i64 = (1 << 32) + 1234;
    let reversed: u8 = 2;
    ptrcall(
        method("Object", "notification"),
        obj,
        &[
            &what as *const i64 as *const c_void,
            &reversed as *const u8 as *const c_void,
        ],
        ptr::null_mut(),
    );
    assert_eq!(RECEIVED.with_borrow(Vec::clone), [1234]);

    // set_block_signals(bool) then is_blocking_signals() -> bool as one byte
    let yes: u8 = 2; // any non-zero byte is true
    ptrcall(
        method("Object", "set_block_signals"),
        obj,
        &[&yes as *const u8 as *const c_void],
        ptr::null_mut(),
    );
    let mut blocked: u8 = 7;
    ptrcall(
        method("Object", "is_blocking_signals"),
        obj,
        &[],
        &mut blocked as *mut u8 as *mut c_void,
    );
    assert_eq!(blocked, 1);

    // get_instance_id() -> ObjectID as uint64_t
    let mut id: u64 = 0;
    ptrcall(
        method("Object", "get_instance_id"),
        obj,
        &[],
        &mut id as *mut u64 as *mut c_void,
    );
    assert_eq!(ObjectID::from(id), o.base.get_instance_id());

    // is_class(StringName) -> bool
    let class = StringName(GString::from("Object"));
    let mut is: u8 = 0;
    ptrcall(
        method("Object", "is_class"),
        obj,
        &[&class as *const StringName as *const c_void],
        &mut is as *mut u8 as *mut c_void,
    );
    assert_eq!(is, 1);
    drop(o);

    // RefCounted::get_reference_count() -> int as int64_t
    let rc = memnew_object::<RefCounted>();
    let mut count: i64 = -5;
    ptrcall(
        method("RefCounted", "get_reference_count"),
        rc as *mut Object,
        &[],
        &mut count as *mut i64 as *mut c_void,
    );
    assert_eq!(count, 1);
    // SAFETY: live objects of memnew_object, borrowed by no one.
    unsafe { gd_pilot_object::object::memdelete_object(rc as *mut Object) };
    free(gd);
}

// --- the encodings of ptrcall -------------------------------------------------------------------

/// The 8 bytes `PtrToArg<T>::encode` writes into a buffer of 0xAB (aligned storage).
fn put_encoded<T: gd_pilot_object::method_bind::RetType>(o: &mut gd_parity::stream::Out, v: T) {
    let mut buf = u64::from_ne_bytes([0xAB; 8]);
    // SAFETY: 8 initialized, aligned bytes: room for every scalar encoding.
    unsafe { v.ptr_encode(&mut buf as *mut u64 as *mut c_void) };
    for b in buf.to_ne_bytes() {
        o.put(b as u64);
    }
}

/// What `PtrToArg<T>::convert` reads from the 8 bytes of `bits`.
fn convert_from<T: gd_pilot_object::method_bind::ArgType>(bits: u64) -> T {
    // SAFETY: 8 initialized, aligned bytes.
    unsafe { T::ptr_convert(&bits as *const u64 as *const c_void) }
}

/// The encodings of method_ptrcall.h measured by the oracle
/// core__variant__method_ptrcall.cpp (the real `PtrToArg` templates): `bool` as one byte
/// (non-zero is true), `int32_t` as `int64_t` (read back truncated), `float` as `double`
/// (read back rounded), `int64_t`, `double` and `ObjectID` (`uint64_t`) direct.
#[test]
fn ptrcall_encodings_match_cpp() {
    const INTS: [u64; 7] = [
        0,
        1,
        0xFFFF_FFFF_FFFF_FFFF,
        0x7FFF_FFFF,
        0x8000_0000,
        0x1_0000_04D2,
        0x8000_0000_0000_0000,
    ];
    let mut o = gd_parity::stream::Out::new("core/variant/method_ptrcall");

    put_encoded(&mut o, true);
    put_encoded(&mut o, false);
    for b in [0x0u64, 0x1, 0x2, 0xFF, 0xFF00] {
        o.put(convert_from::<bool>(b));
    }

    for v in [0i32, 1, -1, i32::MAX, i32::MIN] {
        put_encoded(&mut o, v);
    }
    for b in INTS {
        o.put(convert_from::<i32>(b) as i64);
    }

    for v in [0i64, -2, i64::MAX, i64::MIN] {
        put_encoded(&mut o, v);
    }
    for b in INTS {
        o.put(convert_from::<i64>(b));
    }

    for v in [1.5f32, -0.1, 3.4e38, -0.0] {
        put_encoded(&mut o, v);
    }
    for d in [0.1f64, 1e40, -0.0, 16777217.0] {
        o.put(convert_from::<f32>(d.to_bits()) as f64);
    }

    for v in [0.1f64, -1e308, -0.0] {
        put_encoded(&mut o, v);
    }

    for v in [0u64, 0x8000_0000_0000_0005] {
        put_encoded(&mut o, ObjectID::from(v));
    }
    for b in INTS {
        o.put(u64::from(convert_from::<ObjectID>(b)));
    }

    o.check("encodings", 0);
}

// --- object arguments, static methods, validated_call, variadic methods, virtual methods -----

/// An object argument (`T *`): an object of the class passes; another class, or a freed
/// object, is an invalid argument and the method receives null; NIL passes as null. Through
/// `ptrcall`, a pointer to the pointer (none: null).
#[cfg(feature = "debug-features")]
#[test]
fn object_arguments() {
    use gd_pilot_object::method_bind::ObjPtr;
    let _serial = serial();
    install();
    let mut db = db_with_logger();
    db.bind_method(
        d_method("accept", &["logger"]),
        MethodBind::bind1_r(|_: &Logger, l: ObjPtr<Logger>| !l.0.is_null(), true),
        &[],
    );
    // SAFETY: live objects of memnew_object.
    let (target, other_logger, plain) = unsafe {
        (
            Gd::from_ptr(memnew_object::<Logger>()),
            Gd::from_ptr(memnew_object::<Logger>()),
            Gd::from_ptr(memnew_object::<Object>()),
        )
    };
    let mb = db.get_method("Logger", &GString::from("accept")).unwrap();
    let info = mb.get_argument_info(0);
    assert_eq!(info.class_name, GString::from("Logger"));
    assert_eq!(info.type_, VariantType::Object as u32);
    let call = |arg: &Variant| {
        let mut ce = gd_pilot_object::object::CallError::default();
        let t = target.get().unwrap();
        // SAFETY: a live object of the method's class, borrowed.
        let r = unsafe { mb.call(t.base.as_ptr(), &[arg], &mut ce) };
        (r.booleanize(), ce.error, ce.argument, ce.expected)
    };
    use gd_pilot_object::object::CallErrorKind as E;
    // SAFETY: live objects of memnew_object.
    let logger_v = unsafe { Variant::from_object(other_logger.as_ptr() as *const Object) };
    // SAFETY: the same.
    let plain_v = unsafe { Variant::from_object(plain.as_ptr()) };
    assert_eq!(call(&logger_v), (true, E::CallOk, 0, 0));
    assert_eq!(call(&plain_v), (false, E::InvalidArgument, 0, 24));
    assert_eq!(call(&Variant::new()), (false, E::CallOk, 0, 0));
    free(other_logger);
    assert_eq!(call(&logger_v), (false, E::InvalidArgument, 0, 24));

    // ptrcall: a pointer to the object pointer; no pointer at all is null.
    let t = target.get().unwrap();
    let p: *mut Logger = target.as_ptr();
    let mut ok: u8 = 0;
    ptrcall(
        mb,
        t.base.as_ptr(),
        &[&p as *const *mut Logger as *const c_void],
        &mut ok as *mut u8 as *mut c_void,
    );
    assert_eq!(ok, 1);
    ptrcall(
        mb,
        t.base.as_ptr(),
        &[ptr::null()],
        &mut ok as *mut u8 as *mut c_void,
    );
    assert_eq!(ok, 0);
    drop(t);
    free(target);
    // SAFETY: a live object of memnew_object, borrowed by no one.
    unsafe { gd_pilot_object::object::memdelete_object(plain.as_ptr()) };
}

/// A static method (`MethodBindTRS`): the `STATIC` flag, no object needed; the same hash as
/// the same signature not static (only `const` and `vararg` are hashed).
#[test]
fn static_methods() {
    let mut db = db_with_logger();
    db.bind_method(
        d_method("twice", &["x"]),
        MethodBind::bind_static1_r::<Logger, i64, i64>(|x| x * 2),
        &[],
    );
    let mb = db.get_method("Logger", &GString::from("twice")).unwrap();
    assert!(mb.is_static());
    assert_eq!(mb.get_hint_flags(), 1 | 32);
    let mut ce = gd_pilot_object::object::CallError::default();
    // SAFETY: a static method reads no object.
    let r = unsafe { mb.call(ptr::null_mut(), &[&Variant::from_i64(21)], &mut ce) };
    assert_eq!(r.to_i64(), 42);
    let x: i64 = 4;
    let mut out: i64 = 0;
    // SAFETY: the same, through ptrcall.
    unsafe {
        mb.ptrcall(
            ptr::null_mut(),
            [&x as *const i64 as *const c_void].as_ptr(),
            &mut out as *mut i64 as *mut c_void,
        )
    };
    assert_eq!(out, 8);
    let plain = MethodBind::bind1_r(|_: &Logger, x: i64| x * 2, false);
    let mut plain = plain;
    plain.set_argument_names(&[GString::from("x")]);
    assert_eq!(mb.get_hash(), plain.get_hash());
}

/// `validated_call`: the arguments are already of the right types; the result is written in
/// place. A variadic method refuses it, and `ptrcall`, with the C++ message.
#[test]
fn validated_call_and_variadic_refusals() {
    let _serial = serial();
    install();
    let db = gd_pilot_object::class_db::install(db_with_logger());
    // SAFETY: a live object of memnew_object.
    let gd = unsafe { Gd::from_ptr(memnew_object::<Logger>()) };
    let o = gd.get().unwrap();
    o.base.set_script_notification(Some(logger_script));
    RECEIVED.with_borrow_mut(Vec::clear);
    let notification = db
        .get_method("Object", &GString::from("notification"))
        .unwrap();
    let mut ret = Variant::new();
    // SAFETY: a live object of the method's class, borrowed; one argument per parameter.
    unsafe {
        notification.validated_call(
            o.base.as_ptr(),
            &[&Variant::from_i64(77), &Variant::from_bool(false)],
            &mut ret,
        )
    };
    assert_eq!(RECEIVED.with_borrow(Vec::clone), [77]);
    let id = db
        .get_method("Object", &GString::from("get_instance_id"))
        .unwrap();
    // SAFETY: the same.
    unsafe { id.validated_call(o.base.as_ptr(), &[], &mut ret) };
    assert_eq!(ret.to_i64(), i64::from(o.base.get_instance_id()));

    let call = db.get_method("Object", &GString::from("call")).unwrap();
    assert!(call.is_vararg());
    let _ = take_errors();
    // SAFETY: refused before any argument is read.
    unsafe {
        call.ptrcall(o.base.as_ptr(), ptr::null(), ptr::null_mut());
        call.validated_call(o.base.as_ptr(), &[], &mut ret);
    }
    assert_eq!(
        take_errors(),
        [
            (
                "ERROR".to_string(),
                "ptrcall can't be used with vararg methods. This is a bug.".to_string()
            ),
            (
                "ERROR".to_string(),
                "Validated call can't be used with vararg methods. This is a bug.".to_string()
            ),
        ]
    );
    drop(o);
    free(gd);
}

/// A virtual method (`GDVIRTUAL*_CALL`): called on the script when the script has it, else
/// not called (false), here without extension.
#[test]
fn virtual_methods_go_to_the_script() {
    let _serial = serial();
    install();
    fn script(
        _o: &Object,
        m: &GString,
        args: &[&Variant],
        ce: &mut gd_pilot_object::object::CallError,
    ) -> Variant {
        if *m == GString::from("_to_string") && args.is_empty() {
            ce.error = gd_pilot_object::object::CallErrorKind::CallOk;
            return Variant::from_string(&GString::from("<from the script>"));
        }
        ce.error = gd_pilot_object::object::CallErrorKind::InvalidMethod;
        Variant::new()
    }
    // SAFETY: a live object of memnew_object.
    let gd = unsafe { Gd::from_ptr(memnew_object::<Object>()) };
    let o = gd.get().unwrap();
    let mut ret = Variant::new();
    let name = GString::from("_to_string");
    assert!(!gd_pilot_object::class_db::call_virtual(
        &o,
        &name,
        &[],
        &mut ret
    ));
    o.set_script_methods(Some((&["_to_string"], script)));
    assert!(gd_pilot_object::class_db::call_virtual(
        &o,
        &name,
        &[],
        &mut ret
    ));
    assert_eq!(ret.stringify(), GString::from("<from the script>"));
    assert!(!gd_pilot_object::class_db::call_virtual(
        &o,
        &GString::from("_init"),
        &[],
        &mut ret
    ));
    drop(o);
    // SAFETY: a live object of memnew_object, borrowed by no one.
    unsafe { gd_pilot_object::object::memdelete_object(gd.as_ptr()) };
}
