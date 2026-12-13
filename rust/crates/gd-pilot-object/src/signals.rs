//! Prototype of `Callable` (its standard form), `Signal` and the signals of `Object`
//! (core/variant/callable.{h,cpp}, core/object/object.cpp: `connect`, `_disconnect`,
//! `is_connected`, `emit_signalp`, and what `~Object` does with the connections), step 6
//! (second part) of the pilot of ADR-0008, checked against the reference engine
//! (port/oracle/project/units/core__object__object.gd).
//!
//! - **`Callable`** is 16 bytes as in C++ (measured at step 1): the method's `StringName`
//!   (here the stand-in `String`, 8 bytes) and the object's `ObjectID`. It holds no reference:
//!   the object is found again through ObjectDB at each call. Its custom form (a
//!   `CallableCustom` behind the same 8 bytes, for lambdas and bound arguments) is the port of
//!   the unit.
//! - **Signals**: an object keeps the connections of its signals (`signal_map`: for each
//!   signal, its slots in the order they were connected, as Godot's `HashMap` keeps them), and
//!   the target of a connection keeps it too (`connections`), so that destroying either side
//!   removes it from the other. Both are cells (step 5); no borrow is held while a receiver
//!   runs (the emission copies its slots first, as C++ does).
//! - The database of classes is passed explicitly (`&ClassDb`): the engine has one, global.
//! - Not here: `CONNECT_DEFERRED` (the `MessageQueue`), user signals, script signals, the
//!   signal mutex (threads).

use crate::class_db::{ClassDb, callp, get_call_error_text};
use crate::handle::Gd;
use crate::method_bind::MethodInfo;
use crate::object::{CallError, CallErrorKind, OBJECT_DB, Object, ObjectDebugLock};
use crate::variant::Variant;
use core::sync::atomic::{AtomicU64, Ordering};
use gd_core::error::error_list::Error;
use gd_core::object::object_id::ObjectID;
use gd_core::string::ustring::String;
use gd_core::templates::hashfuncs::{hash_fmix32, hash_murmur3_one_64};

/// `Object::ConnectFlags`.
pub const CONNECT_DEFERRED: u32 = 1;
pub const CONNECT_PERSIST: u32 = 2;
pub const CONNECT_ONE_SHOT: u32 = 4;
pub const CONNECT_REFERENCE_COUNTED: u32 = 8;
pub const CONNECT_APPEND_SOURCE_OBJECT: u32 = 16;

/// `class Callable`, its standard form: a method of an object.
#[repr(C)]
#[derive(Clone, PartialEq)]
pub struct Callable {
    method: String,
    object: u64,
}

const _: () = assert!(core::mem::size_of::<Callable>() == 16);
const _: () = assert!(core::mem::align_of::<Callable>() == 8);

impl Callable {
    /// `Callable()`: null.
    pub fn null() -> Self {
        Callable {
            method: String::new(),
            object: 0,
        }
    }

    /// `Callable(ObjectID p_object, const StringName &p_method)` (callable.cpp:404).
    pub fn new(object: ObjectID, method: &String) -> Self {
        if method.is_empty() {
            gd_core::err_fail_v_msg!(
                Callable::null() => "",
                "Method argument to Callable constructor must be a non-empty string."
            );
        }
        Callable {
            method: method.clone(),
            object: u64::from(object),
        }
    }

    /// `Callable(const Object *p_object, const StringName &p_method)` (callable.cpp:390).
    pub fn from_object(object: &Object, method: &String) -> Self {
        Self::new(object.get_instance_id(), method)
    }

    /// `is_null()`: no method and no object.
    pub fn is_null(&self) -> bool {
        self.method.is_empty() && self.object == 0
    }

    /// `is_standard()`: a method name.
    pub fn is_standard(&self) -> bool {
        !self.method.is_empty()
    }

    /// `get_object()` (callable.cpp:159): the object if ObjectDB still knows it.
    pub fn get_object(&self) -> *mut Object {
        if self.is_null() {
            core::ptr::null_mut()
        } else {
            OBJECT_DB.get_instance(ObjectID::from(self.object))
        }
    }

    pub fn get_object_id(&self) -> ObjectID {
        ObjectID::from(self.object)
    }

    pub fn get_method(&self) -> &String {
        &self.method
    }

    /// `is_valid()` (callable.cpp:151): the object lives and has the method.
    pub fn is_valid(&self, db: &ClassDb) -> bool {
        let o = self.get_object();
        // SAFETY: an object ObjectDB knows is built and not destroyed.
        !o.is_null() && has_method(db, unsafe { &*o }, &self.method)
    }

    /// `hash()` (callable.cpp:253).
    pub fn hash(&self) -> u32 {
        let hash = self.method.hash();
        let hash = hash_murmur3_one_64(self.object, hash);
        hash_fmix32(hash)
    }

    /// `callp(p_arguments, p_argcount, r_return_value, r_call_error)` (callable.cpp): the
    /// object's method through `Object::callp`, or `CALL_ERROR_INSTANCE_IS_NULL`.
    pub fn callp(
        &self,
        db: &ClassDb,
        args: &[&Variant],
        r_return_value: &mut Variant,
        r_call_error: &mut CallError,
    ) {
        let instance_is_null = |r_call_error: &mut CallError, r_return_value: &mut Variant| {
            r_call_error.error = CallErrorKind::InstanceIsNull;
            r_call_error.argument = 0;
            r_call_error.expected = 0;
            *r_return_value = Variant::new();
        };
        if self.is_null() {
            instance_is_null(r_call_error, r_return_value);
            return;
        }
        let obj = OBJECT_DB.get_instance(ObjectID::from(self.object));
        if obj.is_null() {
            instance_is_null(r_call_error, r_return_value);
            return;
        }
        // The object is borrowed for the call (step 5: the call may free it).
        // SAFETY: an object ObjectDB knows is live.
        let gd = unsafe { Gd::from_ptr(obj) };
        let Some(o) = gd.get() else {
            instance_is_null(r_call_error, r_return_value);
            return;
        };
        // SAFETY: a live object, borrowed, through its full pointer.
        *r_return_value = unsafe { callp(db, o.as_ptr(), &self.method, args, r_call_error) };
    }

    /// `operator String()` (callable.cpp): `Class::method`, `null::method` once the object is
    /// gone, `null::null` for a null callable (no script names in this prototype).
    pub fn to_string(&self) -> String {
        if self.is_null() {
            return String::from("null::null");
        }
        let base = self.get_object();
        let class = if base.is_null() {
            String::from("null")
        } else {
            // SAFETY: an object ObjectDB knows is live.
            String::from(unsafe { &*base }.get_class())
        };
        &(&class + c"::") + &self.method
    }
}

/// `class Signal`: a signal of an object.
#[derive(Clone)]
pub struct Signal {
    object: ObjectID,
    name: String,
}

impl Signal {
    pub fn get_object(&self) -> *mut Object {
        OBJECT_DB.get_instance(self.object)
    }

    pub fn get_name(&self) -> &String {
        &self.name
    }
}

/// `Object::Connection`.
#[derive(Clone)]
pub struct Connection {
    pub signal: Signal,
    pub callable: Callable,
    pub flags: u32,
}

/// `SignalData::Slot`: the connection, its count (`CONNECT_REFERENCE_COUNTED`) and its
/// element in the target's `connections` (`cE`, here an id).
struct Slot {
    reference_count: i32,
    conn: Connection,
    ce: u64,
}

/// `Object::SignalData`: the slots of a signal, in the order they were connected.
pub struct SignalData {
    slot_map: Vec<(Callable, Slot)>,
    /// A signal of the class (not a user or script signal): its entry goes with its last slot.
    class_signal: bool,
}

/// The ids of the target's list elements (`List<Connection>::Element *` in C++).
static NEXT_CE: AtomicU64 = AtomicU64::new(1);

/// `Object::has_method(p_method)` (object.cpp:738): `free`, the script instance's methods,
/// then the methods of its class.
pub fn has_method(db: &ClassDb, o: &Object, method: &String) -> bool {
    *method == String::from("free")
        || o.script_methods()
            .is_some_and(|(names, _)| names.iter().any(|n| String::from(*n) == *method))
        || db.has_method(o.get_gdtype().name, method, false)
}

fn class_has_signal(db: &ClassDb, o: &Object, signal: &String) -> bool {
    db.has_signal(o.get_gdtype().name, signal, false)
}

fn fmt(parts: &[&String]) -> String {
    let mut s = String::new();
    for p in parts {
        s += *p;
    }
    s
}

fn s(text: &str) -> String {
    String::from(text)
}

/// `Object::connect(p_signal, p_callable, p_flags)` (object.cpp).
pub fn connect(
    db: &ClassDb,
    o: &Object,
    signal: &String,
    callable: &Callable,
    flags: u32,
) -> Error {
    if callable.is_null() {
        gd_core::err_fail_v_msg!(
            Error::ErrInvalidParameter => "ERR_INVALID_PARAMETER",
            fmt(&[&s("Cannot connect to '"), signal, &s("': the provided callable is null.")])
        );
    }
    let target_object = callable.get_object();

    if target_object.is_null() {
        gd_core::err_fail_v_msg!(
            Error::ErrInvalidParameter => "ERR_INVALID_PARAMETER",
            fmt(&[
                &s("Cannot connect to '"),
                signal,
                &s("' to callable '"),
                &callable.to_string(),
                &s("': the callable object is null."),
            ])
        );
    }

    let mut map = o.signal_map().borrow_mut();
    let index = match map.iter().position(|(name, _)| name == signal) {
        Some(i) => i,
        None => {
            let signal_is_valid = class_has_signal(db, o, signal);
            if !signal_is_valid {
                drop(map);
                gd_core::err_fail_v_msg!(
                    Error::ErrInvalidParameter => "ERR_INVALID_PARAMETER",
                    fmt(&[
                        &s("In Object of type '"),
                        &s(o.get_class()),
                        &s("': Attempt to connect nonexistent signal '"),
                        signal,
                        &s("' to callable '"),
                        &callable.to_string(),
                        &s("'."),
                    ])
                );
            }
            map.push((
                signal.clone(),
                SignalData {
                    slot_map: Vec::new(),
                    class_signal: signal_is_valid,
                },
            ));
            map.len() - 1
        }
    };
    let s_data = &mut map[index].1;

    if let Some((_, slot)) = s_data.slot_map.iter_mut().find(|(c, _)| c == callable) {
        if flags & CONNECT_REFERENCE_COUNTED != 0 {
            slot.reference_count += 1;
            return Error::Ok;
        }
        drop(map);
        gd_core::err_fail_v_msg!(
            Error::ErrInvalidParameter => "ERR_INVALID_PARAMETER",
            fmt(&[
                &s("Signal '"),
                signal,
                &s("' is already connected to given callable '"),
                &callable.to_string(),
                &s("' in that object."),
            ])
        );
    }

    let conn = Connection {
        signal: Signal {
            object: o.get_instance_id(),
            name: signal.clone(),
        },
        callable: callable.clone(),
        flags,
    };
    let ce = NEXT_CE.fetch_add(1, Ordering::Relaxed);
    // SAFETY: an object ObjectDB knows is live.
    unsafe { &*target_object }
        .connections()
        .borrow_mut()
        .push((ce, conn.clone()));
    s_data.slot_map.push((
        callable.clone(),
        Slot {
            reference_count: if flags & CONNECT_REFERENCE_COUNTED != 0 {
                1
            } else {
                0
            },
            conn,
            ce,
        },
    ));
    Error::Ok
}

/// `Object::disconnect(p_signal, p_callable)`.
pub fn disconnect(db: &ClassDb, o: &Object, signal: &String, callable: &Callable) {
    _disconnect(Some(db), o, signal, callable, false);
}

/// `Object::_disconnect(p_signal, p_callable, p_force)` (object.cpp): a reference-counted
/// connection goes with its last reference (unless forced); the entry of a class signal goes
/// with its last slot. (`db` is only needed to tell a missing connection from a missing
/// signal; `~Object` only disconnects connections that exist.)
pub fn _disconnect(
    db: Option<&ClassDb>,
    o: &Object,
    signal: &String,
    callable: &Callable,
    force: bool,
) -> bool {
    if callable.is_null() {
        gd_core::err_fail_v_msg!(
            false => "false",
            fmt(&[&s("Cannot disconnect from '"), signal, &s("': the provided callable is null.")])
        );
    }
    let target_object = callable.get_object();

    let mut map = o.signal_map().borrow_mut();
    let Some(index) = map.iter().position(|(name, _)| name == signal) else {
        drop(map);
        let signal_is_valid = db.is_some_and(|db| class_has_signal(db, o, signal));
        if signal_is_valid {
            gd_core::err_fail_v_msg!(
                false => "false",
                fmt(&[
                    &s("Attempt to disconnect a nonexistent connection from '"),
                    &o.to_string(),
                    &s("'. Signal: '"),
                    signal,
                    &s("', callable: '"),
                    &callable.to_string(),
                    &s("'."),
                ])
            );
        }
        gd_core::err_fail_v_msg!(
            false => "false",
            fmt(&[
                &s("Disconnecting nonexistent signal '"),
                signal,
                &s("' in '"),
                &o.to_string(),
                &s("'."),
            ])
        );
    };

    let Some(slot_index) = map[index]
        .1
        .slot_map
        .iter()
        .position(|(c, _)| c == callable)
    else {
        drop(map);
        gd_core::err_fail_v_msg!(
            false => "false",
            fmt(&[
                &s("Attempt to disconnect a nonexistent connection from '"),
                &o.to_string(),
                &s("'. Signal: '"),
                signal,
                &s("', callable: '"),
                &callable.to_string(),
                &s("'."),
            ])
        );
    };

    let slot = &mut map[index].1.slot_map[slot_index].1;
    if !force {
        slot.reference_count -= 1; // zero when not referenced: it goes below
        if slot.reference_count > 0 {
            return false;
        }
    }

    let ce = slot.ce;
    if !target_object.is_null() {
        // SAFETY: an object ObjectDB knows is live.
        unsafe { &*target_object }
            .connections()
            .borrow_mut()
            .retain(|(id, _)| *id != ce);
    }

    let data = &mut map[index].1;
    data.slot_map.remove(slot_index);

    if data.slot_map.is_empty() && data.class_signal {
        map.remove(index);
    }

    true
}

/// `Object::is_connected(p_signal, p_callable)` (object.cpp).
pub fn is_connected(db: &ClassDb, o: &Object, signal: &String, callable: &Callable) -> bool {
    if callable.is_null() {
        gd_core::err_fail_v_msg!(
            false => "false",
            fmt(&[
                &s("Cannot determine if connected to '"),
                signal,
                &s("': the provided callable is null."),
            ])
        );
    }
    let map = o.signal_map().borrow();
    match map.iter().find(|(name, _)| name == signal) {
        Some((_, data)) => data.slot_map.iter().any(|(c, _)| c == callable),
        None => {
            drop(map);
            if class_has_signal(db, o, signal) {
                return false;
            }
            gd_core::err_fail_v_msg!(
                false => "false",
                fmt(&[&s("Nonexistent signal: '"), signal, &s("'.")])
            );
        }
    }
}

/// The number of connections of a signal (`get_signal_connection_list(p_signal).size()`).
pub fn signal_connection_count(o: &Object, signal: &String) -> usize {
    let map = o.signal_map().borrow();
    map.iter()
        .find(|(name, _)| name == signal)
        .map_or(0, |(_, data)| data.slot_map.len())
}

/// The number of connections that target the object (`get_incoming_connections().size()`).
pub fn incoming_connection_count(o: &Object) -> usize {
    o.connections().borrow().len()
}

/// `Object::emit_signalp(p_name, p_args, p_argcount)` (object.cpp): nothing when signals are
/// blocked; `ERR_UNAVAILABLE` for a signal without connections; otherwise the slots are
/// copied, the one-shot connections removed, then each valid callable called (see
/// `Object::emit_signal_slots` for the lock, `source` and `_emitting`). A failed call is
/// reported and the result is `ERR_METHOD_NOT_FOUND`.
pub fn emit_signalp(db: &ClassDb, o: &Object, name: &String, args: &[&Variant]) -> Error {
    if o.is_blocking_signals() {
        return Error::ErrCantAcquireResource; // no emit, signals blocked
    }

    let slots: Vec<(Callable, u32)> = {
        let map = o.signal_map().borrow();
        let Some((_, data)) = map.iter().find(|(n, _)| n == name) else {
            // In debug, an error only for an object whose script lacks the signal (no script
            // instance in this prototype); not connected: just return.
            return Error::ErrUnavailable;
        };
        data.slot_map
            .iter()
            .map(|(_, slot)| (slot.conn.callable.clone(), slot.conn.flags))
            .collect()
    };

    // Disconnect all one-shot connections before emitting to prevent recursion.
    for (callable, flags) in &slots {
        if flags & CONNECT_ONE_SHOT != 0 {
            _disconnect(Some(db), o, name, callable, false);
        }
    }

    let lock = ObjectDebugLock::new(o);

    let mut err = Error::Ok;
    // SAFETY: `o` is a live object of `memnew_object`, through its full pointer.
    let source = unsafe { Variant::from_object(o.as_ptr()) };

    for (callable, flags) in &slots {
        if !callable.is_valid(db) {
            // Target might have been deleted during signal callback, this is expected and OK.
            continue;
        }

        let mut argv: Vec<&Variant> = args.to_vec();
        if flags & CONNECT_APPEND_SOURCE_OBJECT != 0 {
            // No bound or unbound arguments in this prototype: the source goes last.
            argv.push(&source);
        }

        assert!(
            flags & CONNECT_DEFERRED == 0,
            "CONNECT_DEFERRED needs the MessageQueue, not in this prototype"
        );
        let mut ce = CallError::default();
        o.set_emitting(true);
        let mut ret = Variant::new();
        callable.callp(db, &argv, &mut ret, &mut ce);
        o.set_emitting(false);

        if ce.error != CallErrorKind::CallOk {
            let target = callable.get_object();
            // SAFETY: an object ObjectDB knows is live.
            let target_ref = unsafe { target.as_ref() };
            let class_known = target_ref.is_none_or(|t| db.class_exists(t.get_gdtype().name));
            if !(ce.error == CallErrorKind::InvalidMethod && target_ref.is_some() && !class_known) {
                gd_core::err_print!(fmt(&[
                    &s("Error calling from signal '"),
                    name,
                    &s("' to callable: "),
                    &get_call_error_text(target_ref, callable.get_method(), &argv, &ce),
                    &s("."),
                ]));
                err = Error::ErrMethodNotFound;
            }
        }
    }

    drop(slots);
    drop(source);
    drop(lock);
    err
}

/// What `~Object` (object.cpp:2402) does with the connections: the connections of its own
/// signals leave their targets, then the signals that connect to it are disconnected.
pub(crate) fn destroy_connections(o: &Object) {
    // Drop all connections to the signals of this object.
    loop {
        let (_, data) = {
            let mut map = o.signal_map().borrow_mut();
            if map.is_empty() {
                break;
            }
            map.remove(0)
        };
        for (_, slot) in &data.slot_map {
            let target = slot.conn.callable.get_object();
            if !target.is_null() {
                // SAFETY: an object ObjectDB knows is live.
                unsafe { &*target }
                    .connections()
                    .borrow_mut()
                    .retain(|(id, _)| *id != slot.ce);
            }
        }
    }

    // Disconnect signals that connect to this object.
    loop {
        let front = match o.connections().borrow().first() {
            Some((_, c)) => c.clone(),
            None => break,
        };
        let source = front.signal.get_object();
        // SAFETY: an object ObjectDB knows is live (a destroyed source removed its slots).
        let disconnected = !source.is_null()
            && _disconnect(
                None,
                unsafe { &*source },
                &front.signal.name,
                &front.callable,
                true,
            );
        if !disconnected {
            // If the disconnect has failed, abandon the connection.
            let mut c = o.connections().borrow_mut();
            if !c.is_empty() {
                c.remove(0);
            }
        }
    }
}

/// `ClassDB::add_signal` helper: a signal without arguments (`ADD_SIGNAL(MethodInfo(name))`).
pub fn signal_info(name: &str) -> MethodInfo {
    MethodInfo {
        name: String::from(name),
        ..Default::default()
    }
}
