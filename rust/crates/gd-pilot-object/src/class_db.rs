//! Prototype of a reduced `ClassDB` (core/object/class_db.{h,cpp}), step 6 of the pilot of
//! ADR-0008: classes registered with their parent, methods bound with their names and default
//! arguments (`bind_methodfi`, with its debug checks), found through the class hierarchy
//! (`get_method`), listed as `MethodInfo` (`get_method_list`), and called generically as
//! `Object::callp` / `Object::callv` do; signals (`add_signal`); properties (`add_property`,
//! groups, `get_property_list`, `set_native` / `get_native`, `Object::set` / `get`).
//!
//! The database is a value: the engine keeps one (C++: the static members of `ClassDB`,
//! behind a read/write lock); a test builds its own, and [`install`]s it when engine code
//! must reach it without a parameter (a setter that emits a signal).

use crate::method_bind::{ArgType, METHOD_FLAGS_DEFAULT, MethodBind, MethodInfo, PropertyInfo};
use crate::object::{
    CallError, CallErrorKind, ClassInfo, OBJECT_CLASS, Object, ObjectDebugLock, callp_free,
};
use crate::ref_counted::{REF_COUNTED_CLASS, RefCounted};
use crate::variant::Variant;
use crate::variant::VariantType;
use std::collections::HashMap;

use gd_core::error::error_list::Error;
use gd_core::object::object_id::ObjectID;
use gd_core::string::ustring::{String, itos};

thread_local! {
    /// The database engine code reaches without a parameter (C++: the static `ClassDB`).
    static INSTALLED: core::cell::Cell<Option<&'static ClassDb>> =
        const { core::cell::Cell::new(None) };
}

/// Installs the database of this thread (leaked: it lives as long as the thread's objects).
pub fn install(db: ClassDb) -> &'static ClassDb {
    let db: &'static ClassDb = Box::leak(Box::new(db));
    INSTALLED.set(Some(db));
    db
}

/// The installed database.
pub fn installed() -> &'static ClassDb {
    INSTALLED.get().expect("a ClassDb installed on this thread")
}

/// `PROPERTY_USAGE_GROUP`.
pub const PROPERTY_USAGE_GROUP: u32 = 64;

/// A property (`GDType::Member::Property`): its accessors by name, found through the class
/// hierarchy as the inherited members are; its index (-1: none).
struct PropertyData {
    info: PropertyInfo,
    setter: Option<String>,
    getter: Option<String>,
    index: i32,
}

/// What a name is in a class (`GDType::Member::Type`, the kinds this prototype has).
enum Member<'a> {
    Property(&'a PropertyData),
    Method,
    Signal,
}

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

/// `ClassDB::ClassInfo`: the class, its methods, signals and properties.
struct ClassData {
    info: &'static ClassInfo,
    signals: Vec<MethodInfo>,
    /// `virtual_methods` (DEBUG_ENABLED).
    virtual_methods: Vec<MethodInfo>,
    properties: Vec<PropertyData>,
    /// `ordered_self_properties`: the properties and groups, in the order they were added.
    ordered: Vec<PropertyInfo>,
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
                virtual_methods: Vec::new(),
                properties: Vec::new(),
                ordered: Vec::new(),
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

    /// What `p_name` is in the class or its parents (`get_gdtype().members().getptr()`).
    fn member(&self, class: &str, name: &String) -> Option<Member<'_>> {
        let mut c = self.classes.get(class).map(|d| d.info);
        while let Some(k) = c {
            let d = &self.classes[k.name];
            if let Some(p) = d.properties.iter().find(|p| p.info.name == *name) {
                return Some(Member::Property(p));
            }
            if d.methods.iter().any(|m| m.get_name() == name) {
                return Some(Member::Method);
            }
            if d.signals.iter().any(|s| s.name == *name) {
                return Some(Member::Signal);
            }
            c = k.parent;
        }
        None
    }

    /// `add_property_group(p_class, p_name, p_prefix, p_indent_depth)` (class_db.cpp:1300):
    /// a NIL entry with `PROPERTY_USAGE_GROUP`, the prefix as hint string.
    pub fn add_property_group(&mut self, class: &str, name: &str, prefix: &str, indent_depth: i32) {
        let mut hint_string = String::from(prefix);
        if indent_depth > 0 {
            hint_string = &(&hint_string + c",") + &itos(indent_depth as i64);
        }
        let group = PropertyInfo {
            name: String::from(name),
            hint_string,
            usage: PROPERTY_USAGE_GROUP,
            ..Default::default()
        };
        self.classes
            .get_mut(class)
            .expect("the class is registered first")
            .ordered
            .push(group);
    }

    /// `add_property(p_class, p_pinfo, p_setter, p_getter, p_index)` (class_db.cpp:1339,
    /// gdtype.cpp:212): the name is new among the members; the setter takes one argument (two
    /// with an index), the getter none (one with an index).
    pub fn add_property(
        &mut self,
        class: &'static str,
        pinfo: PropertyInfo,
        setter: &str,
        getter: &str,
        index: i32,
    ) {
        if self.member(class, &pinfo.name).is_some() {
            gd_core::err_fail_msg!(
                (&(&(&(c"Object '" + &String::from(class)) + c"' already has member '")
                    + &pinfo.name)
                    + c"'.")
            );
        }
        let accessor = |kind: &str, name: &str, args: i32| -> Result<Option<String>, String> {
            if name.is_empty() {
                return Ok(None);
            }
            let n = String::from(name);
            let text = |what: &str| {
                &(&(&(&(&(&(&String::from(what) + c" '") + &String::from(class)) + c"::") + &n)
                    + c"' for property '")
                    + &pinfo.name)
                    + c"'."
            };
            match self.get_method(class, &n) {
                None => Err(text(&format!("Invalid {kind}"))),
                Some(mb) if mb.get_argument_count() != args => {
                    Err(text(&format!("Invalid function for {kind}")))
                }
                Some(_) => Ok(Some(n)),
            }
        };
        let with_index = (index >= 0) as i32;
        let setter = match accessor("setter", setter, 1 + with_index) {
            Ok(s) => s,
            Err(msg) => gd_core::err_fail_msg!(msg),
        };
        let getter = match accessor("getter", getter, with_index) {
            Ok(g) => g,
            Err(msg) => gd_core::err_fail_msg!(msg),
        };
        let d = self
            .classes
            .get_mut(class)
            .expect("the class is registered first");
        d.ordered.push(pinfo.clone());
        d.properties.push(PropertyData {
            info: pinfo,
            setter,
            getter,
            index,
        });
    }

    /// `get_property_list(p_class, p_list, p_no_inheritance)` (class_db.cpp:1376): the ordered
    /// properties and groups of the class, then of its parents.
    pub fn get_property_list(&self, class: &str, no_inheritance: bool) -> Vec<PropertyInfo> {
        let mut out = Vec::new();
        let mut c = self.classes.get(class).map(|d| d.info);
        while let Some(k) = c {
            out.extend(self.classes[k.name].ordered.iter().cloned());
            if no_inheritance {
                break;
            }
            c = k.parent;
        }
        out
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

    /// `get_method_list(p_class, p_methods, p_no_inheritance)` (class_db.cpp:926):
    /// `info_from_bind` of each method, the class's first, then its parents'; then, with
    /// DEBUG_ENABLED, the virtual methods (`get_virtual_methods`).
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
        if cfg!(feature = "debug-features") {
            let mut c = self.classes.get(class).map(|d| d.info);
            while let Some(k) = c {
                out.extend(self.classes[k.name].virtual_methods.iter().cloned());
                if no_inheritance {
                    break;
                }
                c = k.parent;
            }
        }
        out
    }

    /// `bind_vararg_method(p_flags, p_name, p_method, p_info, p_default_args)` and
    /// `_bind_vararg_method` (class_db.cpp:1585): the name, the default arguments, the flags.
    pub fn bind_vararg_method(
        &mut self,
        flags: u32,
        name: &str,
        mut bind: MethodBind,
        default_args: &[Variant],
    ) -> Option<&MethodBind> {
        bind.set_name(&String::from(name));
        bind.set_default_arguments(default_args);
        bind.set_hint_flags(flags);
        let data = self.classes.get_mut(bind.get_instance_class())?;
        data.methods.push(Box::new(bind));
        data.methods.last().map(|m| &**m)
    }

    /// `add_virtual_method(p_class, p_method, p_virtual, p_arg_names, p_object_core)`
    /// (class_db.cpp:1666): with DEBUG_ENABLED only, the method info with the `VIRTUAL` and
    /// `OBJECT_CORE` flags, the arguments named (but for the object's core methods).
    pub fn add_virtual_method(
        &mut self,
        class: &str,
        method: MethodInfo,
        is_virtual: bool,
        arg_names: &[&str],
        object_core: bool,
    ) {
        if !self.classes.contains_key(class) {
            gd_core::err_fail_msg!(
                (&(c"Request for nonexistent class '" + &String::from(class))) + c"'."
            );
        }
        if !cfg!(feature = "debug-features") {
            return;
        }
        let mut mi = method;
        if is_virtual {
            mi.flags |= crate::method_bind::METHOD_FLAG_VIRTUAL;
        }
        if object_core {
            mi.flags |= crate::method_bind::METHOD_FLAG_OBJECT_CORE;
        }
        if !object_core {
            if arg_names.len() != mi.arguments.len() {
                gd_core::warn_print!(
                    (&(&(&(c"Mismatch argument name count for virtual method: '"
                        + &String::from(class))
                        + c"::")
                        + &mi.name))
                        + c"'."
                );
            } else {
                for (a, n) in mi.arguments.iter_mut().zip(arg_names) {
                    a.name = String::from(*n);
                }
            }
        }
        let d = self.classes.get_mut(class).expect("checked above");
        if d.virtual_methods.iter().any(|m| m.name == mi.name) {
            // overloading not supported
            gd_core::err_fail_msg!(
                (&(&(&(c"Virtual method already bound '" + &String::from(class)) + c"::")
                    + &mi.name))
                    + c"'."
            );
        }
        d.virtual_methods.push(mi);
    }
}

/// `Object::set_native(p_name, p_value, r_valid)` (object.cpp:349): a property is set through
/// its setter (with its index first, if it has one), valid when the call has no error; a
/// method or a signal is not settable. `None` when the name is no member of the class.
///
/// # Safety
/// As [`callp`].
pub unsafe fn set_native(
    db: &ClassDb,
    object: *mut Object,
    name: &String,
    value: &Variant,
) -> Option<bool> {
    // SAFETY: a live object (the contract).
    let o = unsafe { &*object };
    match db.member(o.get_gdtype().name, name)? {
        Member::Property(p) => {
            let Some(setter) = p.setter.as_ref() else {
                return Some(false);
            };
            let mb = db.get_method(o.get_gdtype().name, setter)?;
            let mut ce = CallError::default();
            // SAFETY: an object of the setter's class, borrowed (the contract).
            unsafe {
                if p.index >= 0 {
                    let index = Variant::from_i64(p.index as i64);
                    mb.call(object, &[&index, value], &mut ce);
                } else {
                    mb.call(object, &[value], &mut ce);
                }
            }
            Some(ce.error == CallErrorKind::CallOk)
        }
        // All other members are unsettable.
        Member::Method | Member::Signal => Some(false),
    }
}

/// `Object::get_native(p_name, r_value, r_valid)` (object.cpp:395): a property through its
/// getter (NIL and not valid when the call fails; NIL and valid without a getter). (A
/// method's name gives a `Callable`, and a constant its value: not in this prototype.)
///
/// # Safety
/// As [`callp`].
pub unsafe fn get_native(
    db: &ClassDb,
    object: *mut Object,
    name: &String,
) -> Option<(Variant, bool)> {
    // SAFETY: a live object (the contract).
    let o = unsafe { &*object };
    match db.member(o.get_gdtype().name, name)? {
        Member::Property(p) => {
            let Some(getter) = p.getter.as_ref() else {
                return Some((Variant::new(), true)); // true for compat reasons
            };
            let mb = db.get_method(o.get_gdtype().name, getter)?;
            let mut ce = CallError::default();
            // SAFETY: an object of the getter's class, borrowed (the contract).
            let value = unsafe {
                if p.index >= 0 {
                    let index = Variant::from_i64(p.index as i64);
                    mb.call(object, &[&index], &mut ce)
                } else {
                    mb.call(object, &[], &mut ce)
                }
            };
            if ce.error != CallErrorKind::CallOk {
                Some((Variant::new(), false))
            } else {
                Some((value, true))
            }
        }
        Member::Method | Member::Signal => member_value_not_in_prototype(),
    }
}

/// A method's or a signal's name read as a property gives a `Callable` or a `Signal` value:
/// the prototype's Variant has neither.
fn member_value_not_in_prototype() -> Option<(Variant, bool)> {
    panic!(
        "reading a method or a signal as a property: no CALLABLE / SIGNAL Variant in this prototype"
    )
}

/// `Object::set(p_name, p_value, r_valid)` (object.cpp): the script instance, then
/// `set_native`, then `script`, `metadata/…` and `_set` (not in this prototype). Valid?
///
/// # Safety
/// As [`callp`].
pub unsafe fn object_set(
    db: &ClassDb,
    object: *mut Object,
    name: &String,
    value: &Variant,
) -> bool {
    // SAFETY: the contract.
    unsafe { set_native(db, object, name, value) }.unwrap_or(false)
}

/// `Object::get(p_name, r_valid)` (object.cpp): as [`object_set`], NIL when nothing has the
/// name.
///
/// # Safety
/// As [`callp`].
pub unsafe fn object_get(db: &ClassDb, object: *mut Object, name: &String) -> (Variant, bool) {
    // SAFETY: the contract.
    unsafe { get_native(db, object, name) }.unwrap_or((Variant::new(), false))
}

/// `ClassDB.class_set_property(p_object, p_property, p_value)` (core_bind.cpp): through
/// `set_native` only; `ERR_UNAVAILABLE` when the name is no member, `ERR_INVALID_DATA` when
/// the call is not valid.
///
/// # Safety
/// As [`callp`].
pub unsafe fn class_set_property(
    db: &ClassDb,
    object: *mut Object,
    name: &String,
    value: &Variant,
) -> Error {
    // SAFETY: the contract.
    match unsafe { set_native(db, object, name, value) } {
        None => Error::ErrUnavailable,
        Some(false) => Error::ErrInvalidData,
        Some(true) => Error::Ok,
    }
}

/// `ClassDB.class_get_property(p_object, p_property)` (core_bind.cpp): NIL when nothing.
///
/// # Safety
/// As [`callp`].
pub unsafe fn class_get_property(db: &ClassDb, object: *mut Object, name: &String) -> Variant {
    // SAFETY: the contract.
    unsafe { get_native(db, object, name) }.map_or(Variant::new(), |(v, _)| v)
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

    if let Some((_, script_callp)) = o.script_methods() {
        let ret = script_callp(o, method, args, r_error);
        // Force jump table.
        match r_error.error {
            CallErrorKind::CallOk => return ret,
            CallErrorKind::InvalidMethod | CallErrorKind::InstanceIsNull => {}
            CallErrorKind::InvalidArgument
            | CallErrorKind::TooManyArguments
            | CallErrorKind::TooFewArguments
            | CallErrorKind::MethodNotConst => return ret,
        }
    }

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
    {
        let mi = MethodInfo {
            name: String::from("emit_signal"),
            arguments: vec![named(VariantType::StringName, "signal", 6)],
            ..Default::default()
        };
        db.bind_vararg_method(
            METHOD_FLAGS_DEFAULT,
            "emit_signal",
            MethodBind::vararg(
                object_emit_signal,
                &mi,
                Some(<Error as ArgType>::class_info()),
            ),
            &[],
        );
    }
    {
        let mi = MethodInfo {
            name: String::from("call"),
            arguments: vec![named(VariantType::StringName, "method", 6)],
            ..Default::default()
        };
        db.bind_vararg_method(
            METHOD_FLAGS_DEFAULT,
            "call",
            MethodBind::vararg(
                object_call_bind,
                &mi,
                Some(<Variant as ArgType>::class_info()),
            ),
            &[],
        );
    }
    db.add_virtual_method(
        "Object",
        method_info("free", VariantType::Nil),
        false,
        &[],
        false,
    );
    db.add_signal("Object", crate::signals::signal_info("script_changed"));
    db.add_signal(
        "Object",
        crate::signals::signal_info("property_list_changed"),
    );

    // BIND_OBJ_CORE_METHOD (object.cpp:1995): virtual, object core.
    db.add_virtual_method(
        "Object",
        method_info("_init", VariantType::Nil),
        true,
        &[],
        true,
    );
    db.add_virtual_method(
        "Object",
        method_info("_to_string", VariantType::String),
        true,
        &[],
        true,
    );
    let mut mi = method_info("_notification", VariantType::Nil);
    mi.arguments.push(named(VariantType::Int, "what", 6));
    db.add_virtual_method("Object", mi, true, &[], true);
    let mut mi = method_info("_set", VariantType::Bool);
    mi.arguments
        .push(named(VariantType::StringName, "property", 6));
    mi.arguments.push(named(
        VariantType::Nil,
        "value",
        6 | crate::method_bind::PROPERTY_USAGE_NIL_IS_VARIANT,
    ));
    db.add_virtual_method("Object", mi, true, &[], true);
}

/// `MethodInfo(p_ret, p_name)`.
fn method_info(name: &str, ret: VariantType) -> MethodInfo {
    MethodInfo {
        name: String::from(name),
        return_val: PropertyInfo::new(ret, 0, 6),
        flags: METHOD_FLAGS_DEFAULT,
        ..Default::default()
    }
}

/// `PropertyInfo(p_type, p_name, PROPERTY_HINT_NONE, "", p_usage)`.
fn named(t: VariantType, name: &str, usage: u32) -> PropertyInfo {
    PropertyInfo {
        name: String::from(name),
        ..PropertyInfo::new(t, 0, usage)
    }
}

/// `Object::_emit_signal(p_args, p_argcount, r_error)` (object.cpp:1228): the signal's name
/// first, then its arguments.
fn object_emit_signal(o: &Object, args: &[&Variant], r_error: &mut CallError) -> Variant {
    let fail = || Variant::from_i64(Error::ErrInvalidParameter as i64);
    if args.is_empty() {
        r_error.error = CallErrorKind::TooFewArguments;
        r_error.expected = 1;
        gd_core::err_fail_v!(fail() => "Error::ERR_INVALID_PARAMETER");
    }
    if !matches!(
        args[0].get_type(),
        VariantType::String | VariantType::StringName
    ) {
        r_error.error = CallErrorKind::InvalidArgument;
        r_error.argument = 0;
        r_error.expected = VariantType::StringName as i32;
        gd_core::err_fail_v!(fail() => "Error::ERR_INVALID_PARAMETER");
    }
    r_error.error = CallErrorKind::CallOk;
    let signal = args[0].to_string_name();
    let err = crate::signals::emit_signalp(installed(), o, &signal, &args[1..]);
    Variant::from_i64(err as i64)
}

/// `Object::_call_bind(p_args, p_argcount, r_error)` (object.cpp:696): the method's name
/// first, then its arguments, through `callp`.
fn object_call_bind(o: &Object, args: &[&Variant], r_error: &mut CallError) -> Variant {
    if args.is_empty() {
        r_error.error = CallErrorKind::TooFewArguments;
        r_error.expected = 1;
        return Variant::new();
    }
    if !matches!(
        args[0].get_type(),
        VariantType::String | VariantType::StringName
    ) {
        r_error.error = CallErrorKind::InvalidArgument;
        r_error.argument = 0;
        r_error.expected = VariantType::StringName as i32;
        return Variant::new();
    }
    let method = args[0].to_string_name();
    // SAFETY: `o` is borrowed by the caller of this method, through its full pointer.
    unsafe { callp(installed(), o.as_ptr(), &method, &args[1..], r_error) }
}

/// `GDVIRTUAL*_CALL` (make_virtuals.py): the script instance's method, if the call succeeds
/// (then true); else the extension's, found by the method's compatibility hash (no extension
/// in this prototype); else false. (The `_REQUIRED` variants also print "Required virtual
/// method %s::%s must be overridden before calling.")
pub fn call_virtual(o: &Object, name: &String, args: &[&Variant], ret: &mut Variant) -> bool {
    if let Some((_, script_callp)) = o.script_methods() {
        let mut ce = CallError::default();
        let r = script_callp(o, name, args, &mut ce);
        if ce.error == CallErrorKind::CallOk {
            *ret = r;
            return true;
        }
    }
    false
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
