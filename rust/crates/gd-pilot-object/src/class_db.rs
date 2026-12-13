//! Prototype of a reduced `ClassDB` (core/object/class_db.{h,cpp}), step 6 of the pilot of
//! ADR-0008: classes registered with their parent, methods bound with their names and default
//! arguments (`bind_methodfi`, with its debug checks), found through the class hierarchy
//! (`get_method`), listed as `MethodInfo` (`get_method_list`), and called generically as
//! `Object::callp` / `Object::callv` do. Properties and signals are the second part of the
//! step.
//!
//! The database is a value: the engine keeps one (C++: the static members of `ClassDB`,
//! behind a read/write lock); a test builds its own.

use crate::method_bind::{METHOD_FLAGS_DEFAULT, MethodBind, MethodInfo};
use crate::object::{
    CallError, CallErrorKind, ClassInfo, OBJECT_CLASS, Object, ObjectDebugLock, callp_free,
};
use crate::ref_counted::{REF_COUNTED_CLASS, RefCounted};
use crate::variant::Variant;
use std::collections::HashMap;

use gd_core::object::object_id::ObjectID;
use gd_core::string::ustring::{String, itos};

/// `MethodDefinition` (`D_METHOD`): the method's name and its arguments' names.
pub struct MethodDefinition {
    pub name: String,
    pub args: Vec<String>,
}

/// `D_METHOD(name, args...)`.
pub fn d_method(name: &str, args: &[&str]) -> MethodDefinition {
    MethodDefinition {
        name: String::from(name),
        args: args.iter().map(|a| String::from(*a)).collect(),
    }
}

/// `ClassDB::ClassInfo`: the class, its methods and its signals.
struct ClassData {
    info: &'static ClassInfo,
    signals: Vec<MethodInfo>,
    /// The methods, in the order they were bound. Boxed on purpose: an extension keeps the
    /// address of a method bind (`classdb_get_method_bind`), which must not move when the list
    /// grows.
    #[allow(clippy::vec_box)]
    methods: Vec<Box<MethodBind>>,
}

/// A reduced `ClassDB`.
#[derive(Default)]
pub struct ClassDb {
    classes: HashMap<&'static str, ClassData>,
}

impl ClassDb {
    pub fn new() -> Self {
        Self::default()
    }

    /// `register_class<T>()`: the class, after its parent.
    pub fn register_class(&mut self, info: &'static ClassInfo) {
        if let Some(parent) = info.parent {
            assert!(
                self.classes.contains_key(parent.name),
                "the parent class is registered first"
            );
        }
        self.classes.insert(
            info.name,
            ClassData {
                info,
                signals: Vec::new(),
                methods: Vec::new(),
            },
        );
    }

    fn find(&self, class: &str, method: &String) -> Option<&MethodBind> {
        self.classes
            .get(class)?
            .methods
            .iter()
            .find(|m| m.get_name() == method)
            .map(|m| &**m)
    }

    /// `get_method(p_class, p_name)`: in the class, then in its parents.
    pub fn get_method(&self, class: &str, method: &String) -> Option<&MethodBind> {
        let mut c = self.classes.get(class).map(|d| d.info);
        while let Some(k) = c {
            if let Some(m) = self.find(k.name, method) {
                return Some(m);
            }
            c = k.parent;
        }
        None
    }

    /// `class_exists(p_class)`.
    pub fn class_exists(&self, class: &str) -> bool {
        self.classes.contains_key(class)
    }

    /// `add_signal(p_class, p_signal)` (class_db.cpp:1254): in debug, a class (or a parent)
    /// that already has the signal is an error.
    pub fn add_signal(&mut self, class: &str, signal: MethodInfo) {
        let Some(info) = self.classes.get(class).map(|d| d.info) else {
            panic!("the class is registered first");
        };
        if cfg!(feature = "debug-features") {
            let mut c = Some(info);
            while let Some(k) = c {
                if self.classes[k.name]
                    .signals
                    .iter()
                    .any(|s| s.name == signal.name)
                {
                    gd_core::err_fail_msg!(
                        (&(&(&(c"Class '" + &String::from(class)) + c"' already has signal '")
                            + &signal.name)
                            + c"'.")
                    );
                }
                c = k.parent;
            }
        }
        if let Some(d) = self.classes.get_mut(class) {
            d.signals.push(signal);
        }
    }

    /// `has_signal(p_class, p_signal, p_no_inheritance)`.
    pub fn has_signal(&self, class: &str, signal: &String, no_inheritance: bool) -> bool {
        let mut c = self.classes.get(class).map(|d| d.info);
        while let Some(k) = c {
            if self.classes[k.name]
                .signals
                .iter()
                .any(|s| s.name == *signal)
            {
                return true;
            }
            if no_inheritance {
                break;
            }
            c = k.parent;
        }
        false
    }

    /// `has_method(p_class, p_method, p_no_inheritance)`.
    pub fn has_method(&self, class: &str, method: &String, no_inheritance: bool) -> bool {
        if no_inheritance {
            self.find(class, method).is_some()
        } else {
            self.get_method(class, method).is_some()
        }
    }

    /// `bind_methodfi(p_flags, p_bind, false, p_method_name, p_defs, p_defcount)`
    /// (class_db.cpp:1606), with its debug checks.
    pub fn bind_methodfi(
        &mut self,
        flags: u32,
        mut bind: MethodBind,
        method_name: MethodDefinition,
        defs: &[Variant],
    ) -> Option<&MethodBind> {
        let mdname = method_name.name;
        bind.set_name(&mdname);

        let instance_type = bind.get_instance_class();

        if cfg!(feature = "debug-features") && self.has_method(instance_type, &mdname, false) {
            gd_core::err_fail_v_msg!(
                None => "nullptr",
                (&(&(&(c"Class '" + &String::from(instance_type)) + c"' already has a method '")
                    + &mdname)
                    + c"'.")
            );
        }

        if !self.classes.contains_key(instance_type) {
            gd_core::err_fail_v_msg!(
                None => "nullptr",
                (&(&(&(c"Couldn't bind method '" + &mdname) + c"' for instance '")
                    + &String::from(instance_type))
                    + c"'.")
            );
        }

        if cfg!(feature = "debug-features") {
            if method_name.args.len() as i32 > bind.get_argument_count() {
                gd_core::err_fail_v_msg!(
                    None => "nullptr",
                    (&(&(&(c"Method definition provides more arguments than the method actually has '"
                        + &String::from(instance_type))
                        + c"::")
                        + &mdname)
                        + c"'.")
                );
            }

            if defs.len() as i32 > bind.get_argument_count() {
                gd_core::err_fail_v_msg!(
                    None => "nullptr",
                    (&(&(&(c"Method definition for '" + &String::from(instance_type)) + c"::")
                        + &mdname)
                        + c"' provides more default arguments than the method has arguments.")
                );
            }

            bind.set_argument_names(&method_name.args);
        }

        bind.set_default_arguments(defs);
        bind.set_hint_flags(flags);

        let data = self.classes.get_mut(instance_type)?;
        data.methods.push(Box::new(bind));
        data.methods.last().map(|m| &**m)
    }

    /// `bind_method(D_METHOD(...), &T::method, DEFVAL(...)...)`: the default flags.
    pub fn bind_method(
        &mut self,
        method_name: MethodDefinition,
        bind: MethodBind,
        defs: &[Variant],
    ) -> Option<&MethodBind> {
        self.bind_methodfi(METHOD_FLAGS_DEFAULT, bind, method_name, defs)
    }

    /// `get_method_list(p_class, p_methods, p_no_inheritance)`: `info_from_bind` of each method
    /// (class_db.cpp:905), the class's first, then its parents'.
    pub fn get_method_list(&self, class: &str, no_inheritance: bool) -> Vec<MethodInfo> {
        let mut out = Vec::new();
        let mut c = self.classes.get(class).map(|d| d.info);
        while let Some(k) = c {
            if let Some(d) = self.classes.get(k.name) {
                out.extend(d.methods.iter().map(|m| info_from_bind(m)));
            }
            if no_inheritance {
                break;
            }
            c = k.parent;
        }
        out
    }
}

/// `info_from_bind(p_method)` (class_db.cpp:905).
pub fn info_from_bind(method: &MethodBind) -> MethodInfo {
    let count = method.get_argument_count();
    MethodInfo {
        name: method.get_name().clone(),
        return_val: method.get_return_info(),
        flags: method.get_hint_flags(),
        arguments: (0..count).map(|i| method.get_argument_info(i)).collect(),
        default_arguments: (0..count)
            .filter(|&i| method.has_default_argument(i))
            .map(|i| method.get_default_argument(i))
            .collect(),
    }
}

/// `Object::callp(p_method, p_args, p_argcount, r_error)` (object.cpp:850), without script:
/// `free` first; otherwise the object is locked (`OBJ_DEBUG_LOCK`) and the method of its class
/// called, or `CALL_ERROR_INVALID_METHOD`.
///
/// # Safety
/// `object` is a live object of `memnew_object`, reached through its full pointer and
/// borrowed for the call (unless the call frees it).
pub unsafe fn callp(
    db: &ClassDb,
    object: *mut Object,
    method: &String,
    args: &[&Variant],
    r_error: &mut CallError,
) -> Variant {
    r_error.error = CallErrorKind::CallOk;

    if *method == String::from("free") {
        // SAFETY: the contract.
        *r_error = unsafe { callp_free(object, args.len() as i32) };
        return Variant::new();
    }

    // SAFETY: a live object (the contract).
    let o = unsafe { &*object };
    let _lock = ObjectDebugLock::new(o);

    match db.get_method(o.get_gdtype().name, method) {
        // SAFETY: an object of the method's class (found through its class), borrowed.
        Some(mb) => unsafe { mb.call(object, args, r_error) },
        None => {
            r_error.error = CallErrorKind::InvalidMethod;
            Variant::new()
        }
    }
}

/// `Object::callv(p_method, p_args)` (object.cpp): `callp`; on error, the error message and
/// NIL (the method's own return value is dropped).
///
/// # Safety
/// As [`callp`].
pub unsafe fn callv(
    db: &ClassDb,
    object: *mut Object,
    method: &String,
    args: &[Variant],
) -> Variant {
    let argptrs: Vec<&Variant> = args.iter().collect();

    let mut ce = CallError::default();
    // SAFETY: the contract.
    let ret = unsafe { callp(db, object, method, &argptrs, &mut ce) };
    if ce.error != CallErrorKind::CallOk {
        // SAFETY: still alive (only `free` frees it, and returns no error then).
        let base = unsafe { &*object };
        gd_core::err_fail_v_msg!(
            Variant::new() => "Variant()",
            (&(c"Error calling method from 'callv': "
                + &get_call_error_text(Some(base), method, &argptrs, &ce))
                + c".")
        );
    }
    ret
}

/// `Variant::get_call_error_text(p_base, p_method, p_argptrs, p_argcount, p_ce)`
/// (variant.cpp), without script.
pub fn get_call_error_text(
    base: Option<&Object>,
    method: &String,
    argptrs: &[&Variant],
    ce: &CallError,
) -> String {
    let argcount = argptrs.len() as i64;
    let err_text = match ce.error {
        CallErrorKind::InvalidArgument => {
            let errorarg = ce.argument;
            &(&(&(&(c"Cannot convert argument " + &itos(errorarg as i64 + 1)) + c" from ")
                + &String::from(argptrs[errorarg as usize].get_type().get_type_name()))
                + c" to ")
                + &String::from(type_name_of(ce.expected))
        }
        CallErrorKind::TooManyArguments | CallErrorKind::TooFewArguments => {
            &(&(&(c"Method expected " + &itos(ce.expected as i64))
                + c" argument(s), but called with ")
                + &itos(argcount))
                + c""
        }
        CallErrorKind::InvalidMethod => String::from("Method not found"),
        CallErrorKind::InstanceIsNull => String::from("Instance is null"),
        CallErrorKind::MethodNotConst => String::from("Method not const in const instance"),
        CallErrorKind::CallOk => return String::from("Call OK"),
    };

    let mut base_text = String::new();
    if let Some(b) = base {
        base_text = &String::from(b.get_class()) + c"::";
    }
    &(&(&(&(c"'" + &base_text) + method) + c"': ") + &err_text) + c""
}

/// `Variant::get_type_name(Variant::Type(p_ce.expected))` for the prototype's types.
fn type_name_of(t: i32) -> &'static str {
    use crate::variant::VariantType as T;
    [
        T::Nil,
        T::Bool,
        T::Int,
        T::Float,
        T::String,
        T::StringName,
        T::Object,
    ]
    .into_iter()
    .find(|k| *k as i32 == t)
    .map(|k| k.get_type_name())
    .expect("a type of the prototype")
}

/// `Object::_bind_methods()` (object.cpp:1905), the methods of this step.
pub fn bind_object_methods(db: &mut ClassDb) {
    use crate::method_bind::StringName;
    db.register_class(&OBJECT_CLASS);
    db.bind_method(
        d_method("is_class", &["class"]),
        MethodBind::bind1_r(|o: &Object, c: StringName| o.is_class(&c.0), true),
        &[],
    );
    db.bind_method(
        d_method("notification", &["what", "reversed"]),
        MethodBind::bind2(
            |o: &Object, what: i32, reversed: bool| o.notification(what, reversed),
            false,
        ),
        &[Variant::from_bool(false)],
    );
    db.bind_method(
        d_method("get_instance_id", &[]),
        MethodBind::bind0_r(|o: &Object| -> ObjectID { o.get_instance_id() }, true),
        &[],
    );
    db.bind_method(
        d_method("set_block_signals", &["enable"]),
        MethodBind::bind1(|o: &Object, b: bool| o.set_block_signals(b), false),
        &[],
    );
    db.bind_method(
        d_method("is_blocking_signals", &[]),
        MethodBind::bind0_r(|o: &Object| o.is_blocking_signals(), true),
        &[],
    );
    db.add_signal("Object", crate::signals::signal_info("script_changed"));
    db.add_signal(
        "Object",
        crate::signals::signal_info("property_list_changed"),
    );
}

/// `RefCounted::_bind_methods()` (ref_counted.cpp).
pub fn bind_ref_counted_methods(db: &mut ClassDb) {
    db.register_class(&REF_COUNTED_CLASS);
    db.bind_method(
        d_method("init_ref", &[]),
        MethodBind::bind0_r(|r: &RefCounted| r.counters().init_ref(), false),
        &[],
    );
    db.bind_method(
        d_method("reference", &[]),
        MethodBind::bind0_r(|r: &RefCounted| r.counters().reference(), false),
        &[],
    );
    db.bind_method(
        d_method("unreference", &[]),
        MethodBind::bind0_r(|r: &RefCounted| r.counters().unreference(), false),
        &[],
    );
    db.bind_method(
        d_method("get_reference_count", &[]),
        MethodBind::bind0_r(|r: &RefCounted| r.counters().get_reference_count(), true),
        &[],
    );
}
