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
//! - Not yet here (later steps of the pilot): `_initialize_classv` (ClassDB), the signal
//!   mutex, signals and connections, script instances, GDExtension instances and instance
//!   bindings, metadata, the editor fields.

use crate::object_db::{ANCESTRAL_CLASS_REF_COUNTED, DbEntry, ObjectDb};
use core::cell::Cell;
use core::ffi::c_void;
use gd_core::object::object_id::ObjectID;
use gd_core::os::memory::Memory;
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
    /// the parent's: a class that does not define one is skipped).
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
/// `CLASS`, destroys the own members, then calls the parent's destructor.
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
    /// The C++ vptr: the class whose constructor or destructor runs, else the most derived.
    class: Cell<&'static ClassInfo>,
    ancestry: Cell<u32>,
    instance_id: Cell<ObjectID>,
    block_signals: Cell<bool>,
    can_translate: Cell<bool>,
    emitting: Cell<bool>,
    predelete_ok: Cell<bool>,
    is_queued_for_deletion: Cell<bool>,
    /// `_lock_index` (DEBUG_ENABLED).
    lock_index: SafeRefCount,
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
                class: Cell::new(&OBJECT_CLASS),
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

    /// `Object::~Object()` (object.cpp:2396): leaves ObjectDB. (Its other work, the error of
    /// an object freed while emitting a signal, the disconnections and the signal mutex,
    /// belongs to later steps of the pilot.)
    ///
    /// # Safety
    /// `this` is a built `Object` whose derived parts are destroyed.
    pub unsafe fn destruct(this: *mut Object) {
        // SAFETY: built (the contract).
        let o = unsafe { &*this };
        o.set_class(&OBJECT_CLASS);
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

    /// `get_class()` (virtual): the name of the current class table.
    pub fn get_class(&self) -> &'static str {
        self.class.get().name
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

    /// `_notification_forward` (object.cpp): the classes from `Object` to the most derived
    /// (each that defines `_notification`), then the GDExtension instance and the script
    /// instance (none in this prototype).
    fn _notification_forward(&self, what: i32) {
        let (chain, n) = self.chain();
        for k in &chain[..n] {
            if let Some(f) = k.notification {
                // SAFETY: the object is at least of class `k` (its table is in the chain).
                unsafe { f(self, what) };
            }
        }
    }

    /// `_notification_backward` (object.cpp): the script instance and the GDExtension
    /// instance (none here), then the classes from the most derived to `Object`.
    fn _notification_backward(&self, what: i32) {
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

    /// `_initialize()` (object.cpp:185): caches the class (`_gdtype_ptr`) and registers it
    /// in ClassDB (`_initialize_classv`), later steps of the pilot.
    pub fn _initialize(&self) {}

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
/// C++ virtual destructor), then the storage.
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
    // SAFETY: the destructor of the object's class, then its storage of `memnew_object`.
    unsafe {
        destruct(object);
        Memory::free_static(object as *mut c_void, false);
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
