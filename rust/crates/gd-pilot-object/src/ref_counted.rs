//! Prototype of `RefCounted` and `Ref<T>` (core/object/ref_counted.{h,cpp}), step 3 of the
//! pilot of ADR-0008, checked against the oracle core__object__ref_counted.cpp.
//!
//! - `RefCounted` counts with two `SafeRefCount`s: `refcount` (1 when built) and
//!   `refcount_init` (1 until a first `Ref` takes the object: `init_ref` then compensates its
//!   own increment, so that the first `Ref` leaves the count at 1).
//! - The methods take `&self`: the counters are atomics, so a method can be called while
//!   another runs on the same object (a signal that drops the last `Ref` of its emitter…), as
//!   in C++. This is option (a) of the pilot's question on reentrance.
//! - `Ref<T>` references the new object before it releases the old one, and destroys an
//!   object when `unreference()` says it must die, through `memdelete` of gd-core's Memory
//!   port: the object's own `predelete_handler` runs first and may keep it.
//! - What the C++ notifies in `reference()` / `unreference()` (the script instance, the
//!   GDExtension instance, the instance bindings) belongs to later steps of the pilot; with
//!   none of them, the C++ only counts, which is what this prototype does.
//! - C++ deletes through `RefCounted *` (a virtual destructor). `Ref<T>` asks the class how
//!   its last reference deletes it ([`RefCountedClass::memdelete`]): `memdelete_object`, through
//!   the class table, for the `RefCounted` class built on `Object` (step 6), gd-core's
//!   `memdelete` for the buffers of step 3.

use crate::object::{ClassInfo, GodotClass, OBJECT_CLASS, Object, memdelete_object};
use crate::object_db::{ANCESTRAL_CLASS_REF_COUNTED, PilotObject};
use core::ptr;
use gd_core::object::object_id::ObjectID;
use gd_core::templates::safe_refcount::{SafeNumeric, SafeRefCount};

/// The counters of `RefCounted` (`refcount`, `refcount_init`, `dereference_count`) and the
/// methods that only use them. [`PilotRefCounted`] (step 3) and [`RefCounted`] (the class
/// built on `Object`, steps 3b and 4) hold them.
pub struct RefCountCounters {
    refcount: SafeRefCount,
    refcount_init: SafeRefCount,
    dereference_count: SafeNumeric<u32>,
}

impl Default for RefCountCounters {
    fn default() -> Self {
        Self::new()
    }
}

impl RefCountCounters {
    /// What `RefCounted::RefCounted()` sets: `refcount` and `refcount_init` at 1,
    /// `dereference_count` at 0.
    pub fn new() -> Self {
        let c = RefCountCounters::zeroed();
        c.refcount.init(1);
        c.refcount_init.init(1);
        c.dereference_count.set(0);
        c
    }

    /// Zero-filled counters (what the oracle's buffers hold before they are built).
    #[doc(hidden)]
    pub fn zeroed() -> Self {
        RefCountCounters {
            refcount: SafeRefCount::new(),
            refcount_init: SafeRefCount::new(),
            dereference_count: SafeNumeric::new(0),
        }
    }

    /// `refcount_init.get() != 1`: a first `Ref` has taken the object.
    #[inline(always)]
    pub fn is_referenced(&self) -> bool {
        self.refcount_init.get() != 1
    }

    /// `refcount_init.get()` (private in C++; the oracle reads it).
    #[doc(hidden)]
    pub fn debug_refcount_init(&self) -> u32 {
        self.refcount_init.get()
    }

    /// The reference taken by a first `Ref`: `reference()`, compensated once (the object was
    /// built with a count of 1).
    pub fn init_ref(&self) -> bool {
        if self.reference() {
            if !self.is_referenced() && self.refcount_init.unref() {
                self.unreference(); // first referencing is already 1, so compensate for the ref above
            }

            true
        } else {
            false
        }
    }

    /// Effectively decrements the count by increasing `refcount_init` by one (re-establishes
    /// it at 1 when it is already 0, the expected case).
    pub fn deinit_ref(&self) {
        if !self.refcount_init.r#ref() {
            // refcount_init already dead, must re-establish (expected).
            self.refcount_init.init(1);
        }
    }

    pub fn get_reference_count(&self) -> i32 {
        self.refcount.get() as i32
    }

    /// Increments the count unless it is 0; `false` when it is (the object is dying).
    pub fn reference(&self) -> bool {
        let rc_val = self.refcount.refval();
        let success = rc_val != 0;

        if success && rc_val <= 2
        /* higher is not relevant */
        {
            // The script instance, the GDExtension instance and the instance bindings are
            // notified here in C++ (later steps of the pilot): none in this prototype.
        }

        success
    }

    /// Decrements the count; `true` when the object must die (the count reached 0). Waits
    /// until no other thread is inside the critical section before saying so.
    pub fn unreference(&self) -> bool {
        self.dereference_count.increment();
        let rc_val = self.refcount.unrefval();
        let die = rc_val == 0;

        if rc_val <= 1
        /* higher is not relevant */
        {
            // The script instance, the GDExtension instance and the instance bindings may
            // keep the object alive here in C++ (later steps of the pilot): none here, so
            // `die` stands.
        }

        self.dereference_count.decrement();

        // If we are going to be destroyed we need to ensure that no other thread is still
        // inside our critical section.
        if die {
            while self.dereference_count.get() != 0 {
                // Spin
                core::hint::spin_loop();
            }
        }

        die
    }
}

/// The members of `class RefCounted : public Object`, over the `PilotObject` of step 2 (the
/// oracle's buffers of step 3).
#[repr(C)]
pub struct PilotRefCounted {
    /// The `Object` part (here, the two fields ObjectDB reads).
    pub object: PilotObject,
    counters: RefCountCounters,
}

impl Default for PilotRefCounted {
    fn default() -> Self {
        Self::new()
    }
}

impl PilotRefCounted {
    /// `RefCounted::RefCounted()`: the `REF_COUNTED` ancestry (`Object(true)`) and the
    /// counters. (Registering in ObjectDB is the work of `Object`'s constructor.)
    pub fn new() -> Self {
        PilotRefCounted {
            object: PilotObject {
                ancestry: ANCESTRAL_CLASS_REF_COUNTED,
                instance_id: ObjectID::new(),
            },
            counters: RefCountCounters::new(),
        }
    }

    /// Zero-filled memory of the size of a `RefCounted` (counts 0, no ancestry).
    #[doc(hidden)]
    pub fn zeroed() -> Self {
        PilotRefCounted {
            object: PilotObject::default(),
            counters: RefCountCounters::zeroed(),
        }
    }

    pub fn counters(&self) -> &RefCountCounters {
        &self.counters
    }

    pub fn is_referenced(&self) -> bool {
        self.counters.is_referenced()
    }

    #[doc(hidden)]
    pub fn debug_refcount_init(&self) -> u32 {
        self.counters.debug_refcount_init()
    }

    pub fn init_ref(&self) -> bool {
        self.counters.init_ref()
    }

    pub fn deinit_ref(&self) {
        self.counters.deinit_ref()
    }

    pub fn get_reference_count(&self) -> i32 {
        self.counters.get_reference_count()
    }

    pub fn reference(&self) -> bool {
        self.counters.reference()
    }

    pub fn unreference(&self) -> bool {
        self.counters.unreference()
    }
}

/// `class RefCounted : public Object` on the `Object` of step 3b: built in place
/// (`Object(true)`, then `_define_ancestry(REF_COUNTED)` and the counters).
#[repr(C)]
pub struct RefCounted {
    base: Object,
    counters: RefCountCounters,
}

/// The table of `RefCounted` (its own ancestral class, no `_notification`).
pub static REF_COUNTED_CLASS: ClassInfo = ClassInfo {
    name: "RefCounted",
    parent: Some(&OBJECT_CLASS),
    ancestral_class: ANCESTRAL_CLASS_REF_COUNTED,
    notification: None,
    destruct: RefCounted::destruct,
};

// SAFETY: `#[repr(C)]` with `Object` first; `construct` builds `Object` first, sets the
// table, then the counters; `destruct` sets the table and calls `Object`'s destructor.
unsafe impl GodotClass for RefCounted {
    const CLASS: &'static ClassInfo = &REF_COUNTED_CLASS;

    unsafe fn construct(this: *mut Self) {
        // SAFETY: storage for a `RefCounted` (the contract).
        unsafe {
            Object::construct_object(this.cast(), true);
            let o = &*(this as *const Object);
            o.set_class(&REF_COUNTED_CLASS);
            o._define_ancestry(ANCESTRAL_CLASS_REF_COUNTED);
            core::ptr::addr_of_mut!((*this).counters).write(RefCountCounters::new());
        }
    }
}

impl RefCounted {
    pub fn counters(&self) -> &RefCountCounters {
        &self.counters
    }

    pub fn as_object(&self) -> &Object {
        &self.base
    }

    /// `RefCounted::~RefCounted()` (nothing of its own), then `Object`'s destructor.
    ///
    /// # Safety
    /// `this` is a built `RefCounted` whose derived parts are destroyed.
    pub unsafe fn destruct(this: *mut Object) {
        // SAFETY: the same contract.
        unsafe {
            (*this).set_class(&REF_COUNTED_CLASS);
            Object::destruct(this);
        }
    }
}

/// A class derived from `RefCounted` (C++: `std::is_base_of_v<RefCounted, T>`): the counters
/// of its `RefCounted` part, which `Ref<T>` reaches with `reinterpret_cast<RefCounted *>`, and
/// how its last reference deletes it.
pub trait RefCountedClass: Sized {
    fn counters(&self) -> &RefCountCounters;

    /// `memdelete(p_object)` of an object whose last reference was released (its
    /// `predelete_handler` may still keep it).
    ///
    /// # Safety
    /// `this` is a live object of the allocator the class uses (`memnew_object`, or gd-core's
    /// `memnew!` for the buffers of step 3), reached through its full pointer.
    unsafe fn memdelete(this: *mut Self);
}

/// The `RefCounted` class built on `Object`: deleted through its class table.
impl RefCountedClass for RefCounted {
    fn counters(&self) -> &RefCountCounters {
        &self.counters
    }

    unsafe fn memdelete(this: *mut Self) {
        // SAFETY: the contract (an object of `memnew_object`, through its full pointer).
        unsafe { memdelete_object(this as *mut Object) };
    }
}

/// `template <typename T> class Ref`: a counted pointer to a `RefCounted` object.
pub struct Ref<T: RefCountedClass> {
    reference: *mut T,
}

impl<T: RefCountedClass> Default for Ref<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T: RefCountedClass> Ref<T> {
    /// `Ref()`: null.
    pub const fn new() -> Self {
        Ref {
            reference: ptr::null_mut(),
        }
    }

    /// `ref(p_from)`.
    fn r#ref(&mut self, from: &Ref<T>) {
        self.ref_pointer::<false>(from.reference);
    }

    /// `ref_pointer<Init>(p_refcounted)`: takes `p_refcounted` (`init_ref()` for `Init`,
    /// `reference()` otherwise; null when that fails), then releases the previous object.
    fn ref_pointer<const INIT: bool>(&mut self, refcounted: *mut T) {
        if refcounted == self.reference {
            return;
        }

        // This will go out of scope and get unref'd.
        let cleanup_ref = Ref::<T> {
            reference: self.reference,
        };
        self.reference = refcounted;
        if !self.reference.is_null() {
            // SAFETY: a live object (the contract of `from_ptr` / `assign_ptr`; a `Ref` keeps
            // its object alive).
            let rc = unsafe { (*self.reference).counters() };
            if INIT {
                if !rc.init_ref() {
                    self.reference = ptr::null_mut();
                }
            } else if !rc.reference() {
                self.reference = ptr::null_mut();
            }
        }
        drop(cleanup_ref);
    }

    /// `operator==(const T *)`.
    pub fn eq_ptr(&self, p: *const T) -> bool {
        core::ptr::eq(self.reference, p)
    }

    /// `operator!=(const T *)`.
    pub fn ne_ptr(&self, p: *const T) -> bool {
        !core::ptr::eq(self.reference, p)
    }

    /// `ptr()` (also `operator*()` and `operator->()`).
    pub fn ptr(&self) -> *mut T {
        self.reference
    }

    /// `operator=(const Ref &)`.
    pub fn assign(&mut self, from: &Ref<T>) {
        self.r#ref(from);
    }

    /// `operator=(Ref &&)`: takes `from`'s object and leaves it null.
    pub fn assign_move(&mut self, from: &mut Ref<T>) {
        if self.reference == from.reference {
            return;
        }
        self.unref();
        self.reference = from.reference;
        from.reference = ptr::null_mut();
    }

    /// `operator=(T *)`: `ref_pointer<true>` (`init_ref`).
    ///
    /// # Safety
    /// `from` is null or a live object of `memnew!` that only `Ref`s release.
    pub unsafe fn assign_ptr(&mut self, from: *mut T) {
        self.ref_pointer::<true>(from);
    }

    /// `Ref(T *)`.
    ///
    /// # Safety
    /// As [`Ref::assign_ptr`].
    pub unsafe fn from_ptr(from: *mut T) -> Self {
        let mut r = Ref::new();
        // SAFETY: the same contract.
        unsafe { r.assign_ptr(from) };
        r
    }

    /// `Ref(Ref &&)`: takes `from`'s object and leaves it null.
    pub fn take(from: &mut Ref<T>) -> Self {
        let r = Ref {
            reference: from.reference,
        };
        from.reference = ptr::null_mut();
        r
    }

    pub fn is_valid(&self) -> bool {
        !self.reference.is_null()
    }

    pub fn is_null(&self) -> bool {
        self.reference.is_null()
    }

    /// Releases the object, destroyed (`memdelete`) when it must die.
    pub fn unref(&mut self) {
        if !self.reference.is_null() {
            // SAFETY: this `Ref` keeps its object alive.
            if unsafe { (*self.reference).counters() }.unreference() {
                // SAFETY: an object of the class's allocator, released by its last `Ref`.
                unsafe { T::memdelete(self.reference) };
            }
            self.reference = ptr::null_mut();
        }
    }
}

/// `Ref(const Ref &)`.
impl<T: RefCountedClass> Clone for Ref<T> {
    fn clone(&self) -> Self {
        let mut r = Ref::new();
        r.assign(self);
        r
    }
}

/// `~Ref()`: `unref()`.
impl<T: RefCountedClass> Drop for Ref<T> {
    fn drop(&mut self) {
        self.unref();
    }
}

/// `operator==` / `operator!=` of two `Ref`s: the same object.
impl<T: RefCountedClass> PartialEq for Ref<T> {
    fn eq(&self, other: &Self) -> bool {
        self.reference == other.reference
    }
}

/// `operator<`: the order of the addresses.
impl<T: RefCountedClass> PartialOrd for Ref<T> {
    fn partial_cmp(&self, other: &Self) -> Option<core::cmp::Ordering> {
        (self.reference as usize).partial_cmp(&(other.reference as usize))
    }
}
