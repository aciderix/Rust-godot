//! Prototype of `Object` (core/object/object.{h,cpp}), step 3b of the pilot of ADR-0008: the
//! construction in place at the final address, the class table each object carries (the
//! C++ vptr), the notifications, `predelete`, the destruction through a base pointer, and
//! `cast_to`. The rules are those of the C++ (cited in each doc).
//!
//! - **Construction in place.** C++ builds an object at its final address and registers it
//!   in ObjectDB in `Object`'s constructor, before the derived constructors run (which may
//!   use `get_instance_id()`). A Rust constructor returns a value that is then moved: so the
//!   storage is allocated first ([`memnew_object`]) and each class builds itself in place
//!   ([`GodotClass::construct`]): its parent first, then its own members.
//! - **Thin pointers, class table.** An object is reached by a thin pointer (C++ `Object *`,
//!   8 bytes in a `Variant` or across GDExtension); it carries its [`ClassInfo`] like the C++
//!   vptr. As in C++, the table is the one of the class whose constructor or destructor runs:
//!   a virtual call made there reaches that class, not the most derived one.
//! - **Inheritance.** A class is `#[repr(C)]` with its parent as first field: a pointer to it
//!   is a pointer to each of its bases.
//! - **Destruction.** `memdelete` runs `predelete_handler` (which may cancel), then the
//!   destructor of the most derived class through the table (C++'s virtual destructor): its
//!   body, its members, then its parent's destructor, down to `Object`'s, which leaves
//!   ObjectDB.
//! - **Reentrance** (step 5): methods take `&self` and the members are in cells, so a call
//!   that reenters the object (a signal receiver that reads, modifies or frees it) is allowed,
//!   as in C++. An object borrowed through a handle ([`crate::handle::GdRef`]) keeps its
//!   storage until the last borrow ends, even if it is destroyed meanwhile: the destruction
//!   happens when C++ does it (notifications, destructors, ObjectDB), only the release of the
//!   memory waits, so the `&self` of the methods still running stays valid.
//! - Not yet here (later steps of the pilot): `_initialize_classv` (ClassDB), the signal
//!   mutex, signals and connections, script instances, GDExtension instances and instance
//!   bindings, metadata, the editor fields.

use crate::object_db::{ANCESTRAL_CLASS_REF_COUNTED, DbEntry, ObjectDb};
use crate::signals::{Connection, SignalData};
use crate::variant::Variant;
use core::cell::{Cell, RefCell};
use core::ffi::c_void;
use core::sync::atomic::{AtomicUsize, Ordering};
use gd_core::object::object_id::ObjectID;
use gd_core::os::memory::Memory;
use gd_core::string::ustring::{String, itos};
use gd_core::templates::safe_refcount::SafeRefCount;

/// `NOTIFICATION_POSTINITIALIZE`: sent once the object is fully constructed.
pub const NOTIFICATION_POSTINITIALIZE: i32 = 0;
/// `NOTIFICATION_PREDELETE`: sent before the destruction (a class may `cancel_free`).
pub const NOTIFICATION_PREDELETE: i32 = 1;
/// `NOTIFICATION_EXTENSION_RELOADED`.
pub const NOTIFICATION_EXTENSION_RELOADED: i32 = 2;
/// `NOTIFICATION_PREDELETE_CLEANUP`: internal, after `NOTIFICATION_PREDELETE`.
pub const NOTIFICATION_PREDELETE_CLEANUP: i32 = 3;

/// The objects' database (the static members of the C++ `ObjectDB`).
pub static OBJECT_DB: ObjectDb<Object> = ObjectDb::new();

/// What GDCLASS gives a class, and its virtual destructor. The address of a class's table
/// identifies the class (C++: `get_class_ptr_static()`).
pub struct ClassInfo {
    /// `get_class_static()`.
    pub name: &'static str,
    /// `m_inherits` (none for `Object`).
    pub parent: Option<&'static ClassInfo>,
    /// `static_ancestral_class`: the class's own `AncestralClass` flag, else its parent's.
    pub ancestral_class: u32,
    /// `_notification` when the class defines its own (C++ compares its member pointer with
    /// the parent's: a class that does not define one is skipped). It reaches its own class
    /// through `this.as_ptr()`, never by casting the reference.
    pub notification: Option<unsafe fn(&Object, i32)>,
    /// The destructor of this class: its body and members, then its parent's destructor.
    pub destruct: unsafe fn(*mut Object),
}

/// The table of `Object`.
pub static OBJECT_CLASS: ClassInfo = ClassInfo {
    name: "Object",
    parent: None,
    ancestral_class: 0,
    notification: None,
    destruct: Object::destruct,
};

/// A class of the object model (C++: a class declared with GDCLASS).
///
/// # Safety
/// `Self` is `#[repr(C)]` with its parent class as first field (so a `*mut Self` is a
/// `*mut Object`); `CLASS.parent` is the parent's table; `construct` builds the parent first,
/// then sets `CLASS` as the class table, then builds its own members; `CLASS.destruct` sets
/// `CLASS`, runs the body of the C++ destructor, releases the own members in the C++ order
/// (the reverse of their declaration), then calls the parent's destructor. A destroyed
/// object may stay borrowed (step 5): `destruct` leaves every member readable, taking the
/// value out of its cell and leaving a default that owns nothing (no heap, no reference).
pub unsafe trait GodotClass: Sized {
    const CLASS: &'static ClassInfo;

    /// The constructor, in place at the final address.
    ///
    /// # Safety
    /// `this` is valid for writes of a `Self` and not yet built.
    unsafe fn construct(this: *mut Self);
}

/// `class Object`: the part of the members that this step needs.
#[repr(C)]
pub struct Object {
    /// The object's own address, with the right to reach the whole object (C++ `this` in any
    /// of its classes): a reference to `Object` covers only the `Object` part, so a pointer to
    /// a derived class is never made from it (Stacked Borrows); see [`Object::as_ptr`].
    this: *mut Object,
    /// The C++ vptr: the class whose constructor or destructor runs, else the most derived.
    class: Cell<&'static ClassInfo>,
    /// `_gdtype_ptr`: the class cached by `_initialize()` (the most derived), kept during the
    /// destruction; none before.
    gdtype: Cell<Option<&'static ClassInfo>>,
    ancestry: Cell<u32>,
    instance_id: Cell<ObjectID>,
    block_signals: Cell<bool>,
    can_translate: Cell<bool>,
    emitting: Cell<bool>,
    predelete_ok: Cell<bool>,
    is_queued_for_deletion: Cell<bool>,
    /// `_lock_index` (DEBUG_ENABLED).
    lock_index: SafeRefCount,
    /// The `notification` of the script instance (`script_instance->notification(what,
    /// reversed)`): a stand-in until scripts come (a test observes what a script would).
    script_notification: Cell<Option<ScriptNotification>>,
    /// The methods of the script instance (stand-in, as `script_notification`).
    script_methods: Cell<Option<ScriptMethods>>,
    /// `signal_map`: the connected signals, in the order of their first connection.
    signal_map: RefCell<Vec<(String, SignalData)>>,
    /// `connections`: the connections that target this object (C++ `List<Connection>`, an
    /// element identified by the id its source's slot keeps).
    connections: RefCell<Vec<(u64, Connection)>>,
    /// The borrows by handles now alive ([`crate::handle::GdRef`]); not in C++.
    busy: Cell<u32>,
    /// Destroyed while borrowed: the last borrow releases the storage; not in C++.
    zombie: Cell<bool>,
}

/// `ScriptInstance::notification(p_notification, p_reversed)` of the stand-in script instance.
pub type ScriptNotification = fn(&Object, i32, bool);

/// The methods of the stand-in script instance (`ScriptInstance::has_method` and `callp`).
pub type ScriptMethods = (
    &'static [&'static str],
    fn(&Object, &String, &[&Variant], &mut CallError) -> Variant,
);

/// The storages that wait for their last borrow (for the tests).
static ZOMBIES: AtomicUsize = AtomicUsize::new(0);

/// The number of destroyed objects whose storage waits for the end of a borrow.
#[doc(hidden)]
pub fn debug_zombie_count() -> usize {
    ZOMBIES.load(Ordering::Relaxed)
}

// SAFETY: `Object` is `#[repr(C)]`, `OBJECT_CLASS` has no parent, and `construct` /
// `destruct` follow the contract.
unsafe impl GodotClass for Object {
    const CLASS: &'static ClassInfo = &OBJECT_CLASS;

    unsafe fn construct(this: *mut Self) {
        // SAFETY: the same contract.
        unsafe { Object::construct_object(this, false) };
    }
}

impl DbEntry for Object {
    fn is_ref_counted(&self) -> bool {
        Object::is_ref_counted(self)
    }
    fn get_instance_id(&self) -> ObjectID {
        Object::get_instance_id(self)
    }
}

impl Object {
    /// `Object(bool p_reference)`, through `_construct_object(p_reference)`
    /// (object.cpp:2359): the flags, the ancestry (`REF_COUNTED` for a reference, which
    /// `ObjectDB::add_instance` reads), then the registration in ObjectDB at this address.
    ///
    /// # Safety
    /// `this` is valid for writes of an `Object` and not yet built.
    pub unsafe fn construct_object(this: *mut Object, reference: bool) {
        // SAFETY: valid for writes (the contract).
        unsafe {
            this.write(Object {
                this,
                class: Cell::new(&OBJECT_CLASS),
                gdtype: Cell::new(None),
                ancestry: Cell::new(if reference {
                    ANCESTRAL_CLASS_REF_COUNTED
                } else {
                    0
                }),
                instance_id: Cell::new(ObjectID::new()),
                block_signals: Cell::new(false),
                can_translate: Cell::new(true),
                emitting: Cell::new(false),
                predelete_ok: Cell::new(false),
                is_queued_for_deletion: Cell::new(false),
                lock_index: SafeRefCount::new(),
                script_notification: Cell::new(None),
                script_methods: Cell::new(None),
                signal_map: RefCell::new(Vec::new()),
                connections: RefCell::new(Vec::new()),
                busy: Cell::new(0),
                zombie: Cell::new(false),
            })
        };
        // SAFETY: just built at its final address, which ObjectDB keeps.
        let id = unsafe { OBJECT_DB.add_instance(this) };
        // SAFETY: built.
        let o = unsafe { &*this };
        o.instance_id.set(id);
        if cfg!(feature = "debug-features") {
            o.lock_index.init(1);
        }
    }

    /// `Object::~Object()` (object.cpp:2396): the error of an object freed while it emits a
    /// signal, the connections of its signals and those that target it, then it leaves
    /// ObjectDB. (The signal mutex: threads, later.)
    ///
    /// # Safety
    /// `this` is a built `Object` whose derived parts are destroyed.
    pub unsafe fn destruct(this: *mut Object) {
        // SAFETY: built (the contract).
        let o = unsafe { &*this };
        o.set_class(&OBJECT_CLASS);
        if o.emitting.get() {
            gd_core::err_print!(
                (&(c"Object '" + &o.to_string()) + c"' was freed or unreferenced while a signal is being emitted from it. Try connecting to the signal using 'CONNECT_DEFERRED' flag, or use queue_free() to free the object (if this object is a Node) to avoid this error and potential crashes.")
            );
        }
        crate::signals::destroy_connections(o);
        if o.instance_id.get() != ObjectID::new() {
            // SAFETY: a live object.
            unsafe { OBJECT_DB.remove_instance(this) };
            o.instance_id.set(ObjectID::new());
        }
        o.predelete_ok.set(true);
    }

    #[inline(always)]
    pub fn get_instance_id(&self) -> ObjectID {
        self.instance_id.get()
    }

    /// The whole object (C++ `this`): the pointer to cast to a derived class, or to give to
    /// what keeps the object (`Variant`, handles). Never `self as *const Object`, which only
    /// reaches the `Object` part.
    #[inline(always)]
    pub fn as_ptr(&self) -> *mut Object {
        self.this
    }

    /// `to_string()` (object.cpp:1029), without script or GDExtension instance: `_to_string()`
    /// (object.cpp:1902), `"<" + get_class() + "#" + itos(get_instance_id()) + ">"`.
    pub fn to_string(&self) -> String {
        &(&(&(c"<" + &String::from(self.get_class())) + c"#")
            + &itos(i64::from(self.get_instance_id())))
            + c">"
    }

    /// `_emitting`: a signal of this object is calling a receiver.
    pub fn is_emitting(&self) -> bool {
        self.emitting.get()
    }

    pub(crate) fn set_emitting(&self, emitting: bool) {
        self.emitting.set(emitting);
    }

    pub(crate) fn signal_map(&self) -> &RefCell<Vec<(String, SignalData)>> {
        &self.signal_map
    }

    pub(crate) fn connections(&self) -> &RefCell<Vec<(u64, Connection)>> {
        &self.connections
    }

    /// Attaches the stand-in of a script instance's methods (see the field).
    pub fn set_script_methods(&self, methods: Option<ScriptMethods>) {
        self.script_methods.set(methods);
    }

    pub fn script_methods(&self) -> Option<ScriptMethods> {
        self.script_methods.get()
    }

    /// Attaches the stand-in of a script instance's `notification` (see the field).
    pub fn set_script_notification(&self, f: Option<ScriptNotification>) {
        self.script_notification.set(f);
    }

    /// `set_block_signals(p_block)`.
    pub fn set_block_signals(&self, block: bool) {
        self.block_signals.set(block);
    }

    /// `is_blocking_signals()`.
    pub fn is_blocking_signals(&self) -> bool {
        self.block_signals.get()
    }

    /// `is_class(p_class)` (object.cpp:2187): `p_class` names the class of `get_gdtype()` or one
    /// of its parents.
    pub fn is_class(&self, class: &String) -> bool {
        let mut c = Some(self.get_gdtype());
        while let Some(k) = c {
            if *class == String::from(k.name) {
                return true;
            }
            c = k.parent;
        }
        false
    }

    /// `_lock_index.get()` (DEBUG_ENABLED): 1, plus the calls in progress that lock it.
    #[doc(hidden)]
    pub fn debug_lock_index(&self) -> u32 {
        self.lock_index.get()
    }

    /// A borrow by a handle starts (`crate::handle`).
    pub(crate) fn acquire_borrow(&self) {
        self.busy.set(self.busy.get() + 1);
    }

    /// `_has_ancestry(AncestralClass::REF_COUNTED)`.
    #[inline(always)]
    pub fn is_ref_counted(&self) -> bool {
        self._has_ancestry(ANCESTRAL_CLASS_REF_COUNTED)
    }

    #[inline(always)]
    pub fn _has_ancestry(&self, class: u32) -> bool {
        self.ancestry.get() & class != 0
    }

    /// `_define_ancestry(p_class)`: called by the constructor of a class with its own flag.
    #[inline(always)]
    pub fn _define_ancestry(&self, class: u32) {
        self.ancestry.set(self.ancestry.get() | class);
    }

    /// The class table now (the vptr).
    #[inline(always)]
    pub fn class(&self) -> &'static ClassInfo {
        self.class.get()
    }

    /// Sets the class table: each constructor once its parent's is done, each destructor
    /// first (C++ sets the vptr the same way).
    #[inline(always)]
    pub fn set_class(&self, class: &'static ClassInfo) {
        self.class.set(class);
    }

    /// `get_gdtype()` (object.cpp): the class cached by `_initialize()`; before it (during
    /// the construction), `_get_typev()`, the class whose constructor runs.
    pub fn get_gdtype(&self) -> &'static ClassInfo {
        match self.gdtype.get() {
            Some(class) => class,
            None => self.class.get(),
        }
    }

    /// `get_class()` (object.h:677, not virtual): `get_gdtype().get_name()`, so the most
    /// derived class from `_initialize()` on, during the destruction too.
    pub fn get_class(&self) -> &'static str {
        self.get_gdtype().name
    }

    /// `is_class_ptr(p_ptr)` (virtual): `p_ptr` is the table of the current class or of one of
    /// its parents.
    pub fn is_class_ptr(&self, class: &'static ClassInfo) -> bool {
        let mut c = Some(self.class.get());
        while let Some(k) = c {
            if core::ptr::eq(k, class) {
                return true;
            }
            c = k.parent;
        }
        false
    }

    /// The tables of the current class and its parents, from `Object` to the current class.
    fn chain(&self) -> ([&'static ClassInfo; 32], usize) {
        let mut out = [&OBJECT_CLASS; 32];
        let mut n = 0;
        let mut c = Some(self.class.get());
        while let Some(k) = c {
            assert!(n < out.len(), "class hierarchy deeper than 32 levels");
            out[n] = k;
            n += 1;
            c = k.parent;
        }
        out[..n].reverse();
        (out, n)
    }

    /// `notification(p_notification, p_reversed)` (object.h:729).
    pub fn notification(&self, what: i32, reversed: bool) {
        if reversed {
            self._notification_backward(what);
        } else {
            self._notification_forward(what);
        }
    }

    /// `_notification_forward` (object.cpp:989): the classes from `Object` to the most derived
    /// (each that defines `_notification`), then the GDExtension instance (none in this
    /// prototype) and the script instance.
    fn _notification_forward(&self, what: i32) {
        let (chain, n) = self.chain();
        for k in &chain[..n] {
            if let Some(f) = k.notification {
                // SAFETY: the object is at least of class `k` (its table is in the chain).
                unsafe { f(self, what) };
            }
        }
        if let Some(script) = self.script_notification.get() {
            script(self, what, false);
        }
    }

    /// `_notification_backward` (object.cpp:1009): the script instance and the GDExtension
    /// instance (none here), then the classes from the most derived to `Object`.
    fn _notification_backward(&self, what: i32) {
        if let Some(script) = self.script_notification.get() {
            script(self, what, true);
        }
        let (chain, n) = self.chain();
        for k in chain[..n].iter().rev() {
            if let Some(f) = k.notification {
                // SAFETY: the object is at least of class `k` (its table is in the chain).
                unsafe { f(self, what) };
            }
        }
    }

    /// `cancel_free()`: during `NOTIFICATION_PREDELETE`, keeps the object alive.
    pub fn cancel_free(&self) {
        self.predelete_ok.set(false);
    }

    /// `_initialize()` (object.cpp:185): caches the class (`_gdtype_ptr = &_get_typev()`,
    /// the most derived now), then registers it in ClassDB (`_initialize_classv`, a later
    /// step of the pilot).
    pub fn _initialize(&self) {
        self.gdtype.set(Some(self.class.get()));
    }

    /// `_postinitialize()` (object.cpp:191): (the signal mutex, later) then
    /// `NOTIFICATION_POSTINITIALIZE`.
    pub fn _postinitialize(&self) {
        self.notification(NOTIFICATION_POSTINITIALIZE, false);
    }

    /// `_predelete()` (object.cpp:138): `NOTIFICATION_PREDELETE` in reverse; `false` when a
    /// class cancelled the deletion; else `NOTIFICATION_PREDELETE_CLEANUP` in reverse (then,
    /// in C++, the script and GDExtension instances are freed: later steps).
    pub fn _predelete(&self) -> bool {
        self.predelete_ok.set(true);
        self.notification(NOTIFICATION_PREDELETE, true);
        if !self.predelete_ok.get() {
            return false;
        }

        self.notification(NOTIFICATION_PREDELETE_CLEANUP, true);
        true
    }
}

/// `postinitialize_handler(Object *)`: `_initialize()` then `_postinitialize()`.
pub fn postinitialize_handler(object: &Object) {
    object._initialize();
    object._postinitialize();
}

/// `predelete_handler(Object *)`: `_predelete()`.
pub fn predelete_handler(object: &Object) -> bool {
    object._predelete()
}

/// `memnew(T)` of an object class: storage from gd-core's Memory, the constructor in place,
/// then `postinitialize_handler`.
pub fn memnew_object<T: GodotClass>() -> *mut T {
    assert!(
        core::mem::align_of::<T>() <= 16,
        "object classes are aligned on 16 at most"
    );
    // SAFETY: a size of a type.
    let p = unsafe { Memory::alloc_static::<false>(core::mem::size_of::<T>(), false) } as *mut T;
    assert!(
        !p.is_null(),
        "out of memory in memnew (a null object in C++)"
    );
    // SAFETY: fresh storage for a `T`.
    unsafe { T::construct(p) };
    // SAFETY: built; a `T` is an `Object` (the `GodotClass` contract).
    postinitialize_handler(unsafe { &*(p as *const Object) });
    p
}

/// `memdelete(p_object)` of an object, through any of its classes: `predelete_handler` (which
/// may keep it), then the destructor of its most derived class through the class table (the
/// C++ virtual destructor), then the storage, at once unless a handle still borrows the
/// object: then the last borrow releases it (step 5).
///
/// # Safety
/// `object` is null or a live object of [`memnew_object`].
pub unsafe fn memdelete_object(object: *mut Object) {
    if object.is_null() {
        return;
    }
    // SAFETY: a live object (the contract).
    if !predelete_handler(unsafe { &*object }) {
        return; // doesn't want to be deleted
    }
    // SAFETY: a live object; its table names its most derived class.
    let destruct = unsafe { &*object }.class().destruct;
    // SAFETY: the destructor of the object's class.
    unsafe { destruct(object) };
    // SAFETY: the storage is still there; `Object`'s members are cells, never dropped.
    let o = unsafe { &*object };
    if o.busy.get() > 0 {
        o.zombie.set(true);
        ZOMBIES.fetch_add(1, Ordering::Relaxed);
        return;
    }
    // SAFETY: the storage of `memnew_object`, borrowed by no handle.
    unsafe { Memory::free_static(object as *mut c_void, false) };
}

/// A borrow by a handle ends (`crate::handle`): the last one of a destroyed object releases
/// its storage.
///
/// # Safety
/// `this` is borrowed by the handle whose borrow ends (so its storage is still there).
pub(crate) unsafe fn release_borrow(this: *mut Object) {
    // SAFETY: the storage stays while borrowed (the contract).
    let o = unsafe { &*this };
    let busy = o.busy.get() - 1;
    o.busy.set(busy);
    if busy == 0 && o.zombie.get() {
        ZOMBIES.fetch_sub(1, Ordering::Relaxed);
        // SAFETY: the storage of `memnew_object`, destroyed, borrowed no more.
        unsafe { Memory::free_static(this as *mut c_void, false) };
    }
}

/// `_ObjectDebugLock` (object.cpp:47, `OBJ_DEBUG_LOCK`, DEBUG_ENABLED only): while it lives,
/// the object counts one more call in progress, and `free` refuses it. Its end finds the
/// object again through ObjectDB: nothing when it was freed meanwhile.
pub struct ObjectDebugLock {
    obj_id: ObjectID,
}

impl ObjectDebugLock {
    pub fn new(object: &Object) -> Self {
        let obj_id = object.get_instance_id();
        if cfg!(feature = "debug-features") {
            object.lock_index.r#ref();
        }
        ObjectDebugLock { obj_id }
    }
}

impl Drop for ObjectDebugLock {
    fn drop(&mut self) {
        if cfg!(feature = "debug-features") {
            let obj_ptr = OBJECT_DB.get_instance(self.obj_id);
            if !obj_ptr.is_null() {
                // SAFETY: an object ObjectDB knows is built and not destroyed.
                unsafe { &*obj_ptr }.lock_index.unref();
            }
        }
    }
}

/// `Callable::CallError::Error` (callable.h:57).
#[repr(i32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CallErrorKind {
    CallOk = 0,
    InvalidMethod = 1,
    /// `expected` is a variant type.
    InvalidArgument = 2,
    /// `expected` is a number of arguments.
    TooManyArguments = 3,
    /// `expected` is a number of arguments.
    TooFewArguments = 4,
    InstanceIsNull = 5,
    MethodNotConst = 6,
}

/// `Callable::CallError` (callable.h:56).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CallError {
    pub error: CallErrorKind,
    pub argument: i32,
    pub expected: i32,
}

impl Default for CallError {
    fn default() -> Self {
        CallError {
            error: CallErrorKind::CallOk,
            argument: 0,
            expected: 0,
        }
    }
}

/// The `free` method of `Object::callp` (object.cpp:855): in debug, no argument, not a
/// RefCounted object, and no call in progress that locks it (`OBJ_DEBUG_LOCK`); then
/// `memdelete(this)`. It takes a pointer, not `&self`: the object may not outlive the call.
///
/// # Safety
/// `object` is a live object of [`memnew_object`].
pub unsafe fn callp_free(object: *mut Object, argcount: i32) -> CallError {
    let mut r_error = CallError {
        error: CallErrorKind::CallOk,
        argument: 0,
        expected: 0,
    };
    if cfg!(feature = "debug-features") {
        // SAFETY: a live object (the contract).
        let o = unsafe { &*object };
        if argcount != 0 {
            r_error.error = CallErrorKind::TooManyArguments;
            r_error.expected = 0;
            return r_error;
        }
        if o.is_ref_counted() {
            r_error.error = CallErrorKind::InvalidMethod;
            gd_core::err_fail_v_msg!(r_error => "Variant()", "Can't free a RefCounted object.");
        }

        if o.lock_index.get() > 1 {
            r_error.argument = 0;
            r_error.error = CallErrorKind::InvalidMethod;
            gd_core::err_fail_v_msg!(r_error => "Variant()", "Object is locked and can't be freed.");
        }
    }
    // SAFETY: a live object of memnew_object (the contract).
    unsafe { memdelete_object(object) };
    r_error.error = CallErrorKind::CallOk;
    r_error
}

/// A slot of the reduced signals of this step: a receiver to call.
pub type Slot = std::rc::Rc<dyn Fn()>;

impl Object {
    /// What `emit_signalp` (object.cpp) does around the calls, which is what reentrance
    /// meets: the slots were copied before (`slots`: disconnecting, or deleting the object,
    /// does not change this emission), the object is locked (`OBJ_DEBUG_LOCK`), a RefCounted
    /// object is kept alive by `source` (`Variant source = this`), and `_emitting` frames
    /// each call. Then, in the C++ order: the slots, `source` (which may destroy the object),
    /// the lock. (The signal map, the connection flags and the errors are later steps.)
    pub fn emit_signal_slots(&self, slots: Vec<Slot>) {
        let lock = ObjectDebugLock::new(self);
        // SAFETY: `self` is a live object of `memnew_object`.
        let source = unsafe { Variant::from_object(self.as_ptr()) };
        for slot in &slots {
            self.emitting.set(true);
            slot();
            self.emitting.set(false);
        }
        drop(slots);
        drop(source);
        drop(lock);
    }
}

/// `Object::cast_to<T>(p_object)` through `derives_from<T>()` (object.h:864): by the ancestry
/// bits when `T` has its own `AncestralClass` flag, else by `is_class_ptr`; null otherwise.
///
/// # Safety
/// `object` is null or a live object. (The safe layer, typed handles checked against
/// ObjectDB, is step 5 of the pilot.)
pub unsafe fn cast_to<T: GodotClass>(object: *mut Object) -> *mut T {
    if object.is_null() {
        return core::ptr::null_mut();
    }
    // SAFETY: a live object (the contract).
    let o = unsafe { &*object };
    let derives = match T::CLASS.parent {
        Some(parent) if T::CLASS.ancestral_class != parent.ancestral_class => {
            o._has_ancestry(T::CLASS.ancestral_class)
        }
        _ => o.is_class_ptr(T::CLASS),
    };
    if derives {
        object.cast()
    } else {
        core::ptr::null_mut()
    }
}
