//! Prototype of `ObjectDB` (core/object/object.{h,cpp}), step 2 of the pilot of ADR-0008:
//! the algorithm of the C++, which gives the same `ObjectID`s for the same creations and
//! destructions, and the same errors (checked against the oracle core__object__object.cpp).
//!
//! An `ObjectID` is `validator << 24 | slot`, plus bit 63 for a ref-counted object. The slots
//! grow by doubling (`memrealloc`); the slot at index `slot_count` holds, in `next_free`, the
//! index of the next free slot (a stack of free slots stored in the array itself). Each
//! addition takes the next value of a 39-bit validator counter (never 0); a removed slot gets
//! validator 0, so a stale id no longer matches it.
//!
//! Differences with the C++ that no project can observe:
//! - The C++ class has static members; the prototype is a value (`ObjectDb::new()`), so that
//!   each test starts from a fresh database (the engine keeps one).
//! - `get_instance` reads `slot_max` without the lock, as in C++ (a data race there): an
//!   `AtomicU32` read with `Relaxed` here.
//! - After a failed check, the C++ re-reads the slot without the lock to print the error;
//!   the Rust prints the condition it read under the lock (the same, single-threaded).
//! - A slot index at or beyond `slot_max` (a corrupted id, without `DEBUG_ENABLED`) reads or
//!   writes outside the array in C++ (undefined behavior); the Rust panics (ADR-0024).
//!
//! The objects are [`PilotObject`]s: the two fields ObjectDB reads of an `Object`. Step 3 of
//! the pilot designs `Object` itself.

use crate::spin_lock::SpinLock;
use core::cell::UnsafeCell;
use core::ffi::c_void;
use core::ptr;
use core::sync::atomic::{AtomicU32, Ordering};
use gd_core::object::object_id::ObjectID;
use gd_core::os::memory::Memory;
use gd_core::typedefs::unlikely;

/// `#define OBJECTDB_VALIDATOR_BITS 39` (validator bits + slot bits = 63; bit 63 is the
/// reference bit).
pub const OBJECTDB_VALIDATOR_BITS: u32 = 39;
/// `#define OBJECTDB_VALIDATOR_MASK`.
pub const OBJECTDB_VALIDATOR_MASK: u64 = (1u64 << OBJECTDB_VALIDATOR_BITS) - 1;
/// `#define OBJECTDB_SLOT_MAX_COUNT_BITS 24`.
pub const OBJECTDB_SLOT_MAX_COUNT_BITS: u32 = 24;
/// `#define OBJECTDB_SLOT_MAX_COUNT_MASK`.
pub const OBJECTDB_SLOT_MAX_COUNT_MASK: u64 = (1u64 << OBJECTDB_SLOT_MAX_COUNT_BITS) - 1;
/// `#define OBJECTDB_REFERENCE_BIT`.
pub const OBJECTDB_REFERENCE_BIT: u64 =
    1u64 << (OBJECTDB_SLOT_MAX_COUNT_BITS + OBJECTDB_VALIDATOR_BITS);

/// `Object::AncestralClass::REF_COUNTED`.
pub const ANCESTRAL_CLASS_REF_COUNTED: u32 = 1 << 0;

/// What `ObjectDB` reads of an object: `is_ref_counted()` (from `_ancestry`) and
/// `get_instance_id()` (`_instance_id`). [`PilotObject`] (step 2) and the `Object` of step
/// 3b implement it.
pub trait DbEntry {
    fn is_ref_counted(&self) -> bool;
    fn get_instance_id(&self) -> ObjectID;
}

/// What `ObjectDB` reads of an `Object`: `_ancestry` (through `is_ref_counted()`) and
/// `_instance_id` (through `get_instance_id()`).
#[derive(Debug, Default)]
pub struct PilotObject {
    pub ancestry: u32,
    pub instance_id: ObjectID,
}

impl PilotObject {
    /// `_has_ancestry(AncestralClass::REF_COUNTED)`.
    #[inline(always)]
    pub fn is_ref_counted(&self) -> bool {
        self.ancestry & ANCESTRAL_CLASS_REF_COUNTED != 0
    }

    #[inline(always)]
    pub fn get_instance_id(&self) -> ObjectID {
        self.instance_id
    }
}

impl DbEntry for PilotObject {
    fn is_ref_counted(&self) -> bool {
        PilotObject::is_ref_counted(self)
    }
    fn get_instance_id(&self) -> ObjectID {
        PilotObject::get_instance_id(self)
    }
}

/// `struct ObjectSlot` (128 bits): `uint64_t validator : 39`, `next_free : 24`,
/// `is_ref_counted : 1` share one `uint64_t`, allocated from its low bits (as GCC, Clang and
/// MSVC do), then `Object *object`.
#[repr(C)]
struct ObjectSlot<O> {
    bits: u64,
    object: *mut O,
}

const NEXT_FREE_SHIFT: u32 = OBJECTDB_VALIDATOR_BITS;
const REF_COUNTED_SHIFT: u32 = OBJECTDB_VALIDATOR_BITS + OBJECTDB_SLOT_MAX_COUNT_BITS;

impl<O> ObjectSlot<O> {
    #[inline(always)]
    fn validator(&self) -> u64 {
        self.bits & OBJECTDB_VALIDATOR_MASK
    }
    /// The C++ bit-field assignment keeps the low 39 bits of the value.
    #[inline(always)]
    fn set_validator(&mut self, validator: u64) {
        self.bits = (self.bits & !OBJECTDB_VALIDATOR_MASK) | (validator & OBJECTDB_VALIDATOR_MASK);
    }
    #[inline(always)]
    fn next_free(&self) -> u32 {
        ((self.bits >> NEXT_FREE_SHIFT) & OBJECTDB_SLOT_MAX_COUNT_MASK) as u32
    }
    /// The C++ bit-field assignment keeps the low 24 bits of the value.
    #[inline(always)]
    fn set_next_free(&mut self, next_free: u32) {
        let mask = OBJECTDB_SLOT_MAX_COUNT_MASK << NEXT_FREE_SHIFT;
        self.bits = (self.bits & !mask)
            | (((next_free as u64) & OBJECTDB_SLOT_MAX_COUNT_MASK) << NEXT_FREE_SHIFT);
    }
    #[inline(always)]
    fn set_is_ref_counted(&mut self, is_ref_counted: bool) {
        let mask = 1u64 << REF_COUNTED_SHIFT;
        self.bits = (self.bits & !mask) | ((is_ref_counted as u64) << REF_COUNTED_SHIFT);
    }
}

/// The members of the C++ class that its lock guards.
struct State<O> {
    slot_count: u32,
    object_slots: *mut ObjectSlot<O>,
    validator_counter: u64,
}

/// `class ObjectDB`, over the objects `O` (`PilotObject` in step 2, `Object` in step 3b).
pub struct ObjectDb<O: DbEntry = PilotObject> {
    spin_lock: SpinLock,
    /// Written under the lock, read without it by `get_instance` (as in C++).
    slot_max: AtomicU32,
    state: UnsafeCell<State<O>>,
}

// SAFETY: `state` is only accessed while `spin_lock` is held (or through `&mut self`), and
// `slot_max` is atomic; `add_instance` / `remove_instance` read the objects they are given
// (live for the call, their contract), the others only store or return the pointers.
unsafe impl<O: DbEntry> Sync for ObjectDb<O> {}
// SAFETY: the slot array is owned by the database and freed with it.
unsafe impl<O: DbEntry> Send for ObjectDb<O> {}

impl<O: DbEntry> Default for ObjectDb<O> {
    fn default() -> Self {
        Self::new()
    }
}

impl<O: DbEntry> ObjectDb<O> {
    /// An empty database: no slot (`slot_max` 0), validator counter 0.
    pub const fn new() -> Self {
        ObjectDb {
            spin_lock: SpinLock::new(),
            slot_max: AtomicU32::new(0),
            state: UnsafeCell::new(State {
                slot_count: 0,
                object_slots: ptr::null_mut(),
                validator_counter: 0,
            }),
        }
    }

    /// The slot `index` of the array, bounds-checked against `slot_max` (ADR-0024).
    ///
    /// # Safety
    /// The lock is held (or `&mut self` is unique).
    #[allow(clippy::mut_from_ref)]
    unsafe fn slot(&self, index: u32) -> &mut ObjectSlot<O> {
        let slot_max = self.slot_max.load(Ordering::Relaxed);
        assert!(
            index < slot_max,
            "ObjectDB slot {index} outside the array of {slot_max} slots (undefined behavior in C++, ADR-0024)"
        );
        // SAFETY: `index < slot_max` slots are allocated and initialized; the lock is held.
        unsafe { &mut *(*self.state.get()).object_slots.add(index as usize) }
    }

    /// `ObjectDB::add_instance(p_object)` (called by the constructor of `Object`): the next
    /// free slot, a new validator, the `ObjectID`; `ObjectID()` and an error when the free
    /// list names an occupied slot. Crashes when the 2^24 slots are used.
    ///
    /// # Safety
    /// `object` points to a live object for the call (its `is_ref_counted()` is read). How
    /// the engine guarantees this for every object is the question of step 3 of the pilot.
    pub unsafe fn add_instance(&self, object: *mut O) -> ObjectID {
        self.spin_lock.lock();
        // SAFETY: the lock is held until every `unlock` below.
        let st = unsafe { &mut *self.state.get() };
        let slot_max = self.slot_max.load(Ordering::Relaxed);
        if unlikely(st.slot_count == slot_max) {
            gd_core::crash_cond!(st.slot_count == (1 << OBJECTDB_SLOT_MAX_COUNT_BITS) => "slot_count == (1 << 24)");

            let new_slot_max = if slot_max > 0 { slot_max * 2 } else { 1 };
            // SAFETY: `object_slots` is null or a block of `realloc_static` (no padding).
            st.object_slots = unsafe {
                Memory::realloc_static(
                    st.object_slots as *mut c_void,
                    core::mem::size_of::<ObjectSlot<O>>() * new_slot_max as usize,
                    false,
                )
            } as *mut ObjectSlot<O>;
            for i in slot_max..new_slot_max {
                // SAFETY: the block holds `new_slot_max` slots; each new one is written whole.
                unsafe {
                    st.object_slots.add(i as usize).write(ObjectSlot {
                        bits: 0,
                        object: ptr::null_mut(),
                    })
                };
                // SAFETY: just written, the lock is held.
                let s = unsafe { &mut *st.object_slots.add(i as usize) };
                s.object = ptr::null_mut();
                s.set_is_ref_counted(false);
                s.set_next_free(i);
                s.set_validator(0);
            }
            self.slot_max.store(new_slot_max, Ordering::Relaxed);
        }

        // SAFETY: the lock is held.
        let slot = unsafe { self.slot(st.slot_count) }.next_free();
        // SAFETY: the lock is held.
        let occupied = !unsafe { self.slot(slot) }.object.is_null();
        if occupied {
            self.spin_lock.unlock();
            gd_core::err_fail_cond_v!(occupied => "object_slots[slot].object != nullptr", ObjectID::new() => "ObjectID()");
        }
        // SAFETY: the object is live (the function's contract), the lock is held.
        let is_ref_counted = unsafe { (*object).is_ref_counted() };
        // SAFETY: the lock is held.
        let s = unsafe { self.slot(slot) };
        s.object = object;
        s.set_is_ref_counted(is_ref_counted);
        st.validator_counter = (st.validator_counter + 1) & OBJECTDB_VALIDATOR_MASK;
        if unlikely(st.validator_counter == 0) {
            st.validator_counter = 1;
        }
        s.set_validator(st.validator_counter);

        let mut id = st.validator_counter;
        id <<= OBJECTDB_SLOT_MAX_COUNT_BITS;
        id |= slot as u64;

        if is_ref_counted {
            id |= OBJECTDB_REFERENCE_BIT;
        }

        st.slot_count += 1;

        self.spin_lock.unlock();

        ObjectID::from_u64(id)
    }

    /// `ObjectDB::remove_instance(p_object)` (called by the destructor of `Object`): frees the
    /// slot of its id. With `DEBUG_ENABLED`, an error and nothing removed when the slot holds
    /// another object or another validator; without it, the id is trusted.
    ///
    /// # Safety
    /// `object` points to a live object for the call (its `get_instance_id()` is read).
    pub unsafe fn remove_instance(&self, object: *mut O) {
        // SAFETY: the object is live (the function's contract).
        let t: u64 = unsafe { (*object).get_instance_id() }.into();
        let slot = (t & OBJECTDB_SLOT_MAX_COUNT_MASK) as u32; //slot is always valid on valid object

        self.spin_lock.lock();
        // SAFETY: the lock is held until every `unlock` below.
        let st = unsafe { &mut *self.state.get() };

        #[cfg(feature = "debug-features")]
        {
            // SAFETY: the lock is held.
            let other = unsafe { self.slot(slot) }.object != object;
            if other {
                self.spin_lock.unlock();
                gd_core::err_fail_cond!(other => "object_slots[slot].object != p_object");
            }
            {
                let validator = (t >> OBJECTDB_SLOT_MAX_COUNT_BITS) & OBJECTDB_VALIDATOR_MASK;
                // SAFETY: the lock is held.
                let stale = unsafe { self.slot(slot) }.validator() != validator;
                if stale {
                    self.spin_lock.unlock();
                    gd_core::err_fail_cond!(stale => "object_slots[slot].validator != validator");
                }
            }
        }
        //decrease slot count
        st.slot_count = st.slot_count.wrapping_sub(1);
        //set the free slot properly
        // SAFETY: the lock is held.
        unsafe { self.slot(st.slot_count) }.set_next_free(slot);
        //invalidate, so checks against it fail
        // SAFETY: the lock is held.
        let s = unsafe { self.slot(slot) };
        s.set_validator(0);
        s.set_is_ref_counted(false);
        s.object = ptr::null_mut();

        self.spin_lock.unlock();
    }

    /// `ObjectDB::get_instance(p_instance_id)`: the object of a live id, else null; an error
    /// (and null) when its slot is beyond the array.
    pub fn get_instance(&self, instance_id: ObjectID) -> *mut O {
        let id: u64 = instance_id.into();
        let slot = (id & OBJECTDB_SLOT_MAX_COUNT_MASK) as u32;

        gd_core::err_fail_cond_v!(slot >= self.slot_max.load(Ordering::Relaxed) => "slot >= slot_max", ptr::null_mut() => "nullptr"); // This should never happen unless RID is corrupted.

        self.spin_lock.lock();

        let validator = (id >> OBJECTDB_SLOT_MAX_COUNT_BITS) & OBJECTDB_VALIDATOR_MASK;

        // SAFETY: the lock is held.
        let s = unsafe { self.slot(slot) };
        if unlikely(s.validator() != validator) {
            self.spin_lock.unlock();
            return ptr::null_mut();
        }

        let object = s.object;

        self.spin_lock.unlock();

        object
    }

    /// `ObjectDB::debug_objects(p_func, p_user_data)`: calls `func` with each object whose
    /// slot has a validator, in slot order, under the lock.
    pub fn debug_objects(&self, mut func: impl FnMut(*mut O)) {
        self.spin_lock.lock();
        // SAFETY: the lock is held.
        let (mut count, slot_max) = (
            unsafe { (*self.state.get()).slot_count },
            self.slot_max.load(Ordering::Relaxed),
        );
        let mut i = 0;
        while i < slot_max && count != 0 {
            // SAFETY: the lock is held, `i < slot_max`.
            let s = unsafe { self.slot(i) };
            if s.validator() != 0 {
                func(s.object);
                count -= 1;
            }
            i += 1;
        }
        self.spin_lock.unlock();
    }

    /// `ObjectDB::get_object_count()`: `slot_count`.
    pub fn get_object_count(&self) -> i32 {
        self.spin_lock.lock();
        // SAFETY: the lock is held.
        let n = unsafe { (*self.state.get()).slot_count };
        self.spin_lock.unlock();
        n as i32
    }

    // --- access for the parity tests (the oracle reads and writes the C++ statics) -------

    #[doc(hidden)]
    pub fn debug_slot_count(&self) -> u32 {
        self.get_object_count() as u32
    }

    #[doc(hidden)]
    pub fn debug_slot_max(&self) -> u32 {
        self.slot_max.load(Ordering::Relaxed)
    }

    #[doc(hidden)]
    pub fn debug_validator_counter(&self) -> u64 {
        self.spin_lock.lock();
        // SAFETY: the lock is held.
        let v = unsafe { (*self.state.get()).validator_counter };
        self.spin_lock.unlock();
        v
    }

    #[doc(hidden)]
    pub fn debug_set_validator_counter(&self, value: u64) {
        self.spin_lock.lock();
        // SAFETY: the lock is held.
        unsafe { (*self.state.get()).validator_counter = value };
        self.spin_lock.unlock();
    }

    /// `object_slots[index].next_free`.
    #[doc(hidden)]
    pub fn debug_next_free(&self, index: u32) -> u32 {
        self.spin_lock.lock();
        // SAFETY: the lock is held.
        let v = unsafe { self.slot(index) }.next_free();
        self.spin_lock.unlock();
        v
    }

    /// `object_slots[index].next_free = value` (the oracle corrupts the free list on purpose).
    #[doc(hidden)]
    pub fn debug_set_next_free(&self, index: u32, value: u32) {
        self.spin_lock.lock();
        // SAFETY: the lock is held.
        unsafe { self.slot(index) }.set_next_free(value);
        self.spin_lock.unlock();
    }
}

impl<O: DbEntry> Drop for ObjectDb<O> {
    /// `ObjectDB::cleanup()` frees the slots (`memfree`); its leak report needs `vformat` and
    /// ClassDB, designed in later steps of the pilot.
    fn drop(&mut self) {
        let st = self.state.get_mut();
        if !st.object_slots.is_null() {
            // SAFETY: a block of `realloc_static` (no padding), not used any more.
            unsafe { Memory::free_static(st.object_slots as *mut c_void, false) };
            st.object_slots = ptr::null_mut();
        }
    }
}
