//! Prototype of the safe layer over objects (step 5 of the pilot of ADR-0008): typed handles
//! checked against ObjectDB, and borrows that keep an object's storage while they live.
//!
//! - [`Gd<T>`] is what C++ code keeps of an object it does not own: its `ObjectID` and its
//!   pointer (as `Variant` keeps them). It holds no reference count (`Ref<T>` does that).
//! - [`Gd::get`] finds the object again through ObjectDB (`ObjectDB::get_instance`): `None`
//!   once it was freed, as C++ gets null. The [`GdRef`] it returns derefs to `&T`.
//! - **Reentrance.** The methods of the object model take `&self` and keep their members in
//!   cells, so code called from a method (a signal receiver, a notification, a script) may
//!   read, modify or free the object, as in C++. While a `GdRef` lives, the object's storage
//!   stays, even if the object is destroyed meanwhile: the destruction itself happens when C++
//!   does it (notifications, destructors, ObjectDB), only the release of the memory waits for
//!   the last borrow. So the `&self` of a method that is still running never dangles: what C++
//!   leaves undefined (a method that touches `this` after a receiver freed it) reads the
//!   destroyed object's emptied members instead.
//! - A `GdRef` is not `Send`: the borrow count is not atomic (see the pilot's notes on
//!   threads).

use crate::object::{GodotClass, OBJECT_DB, Object, cast_to, release_borrow};
use core::marker::PhantomData;
use core::ops::Deref;
use gd_core::object::object_id::ObjectID;

/// A typed handle: an object's `ObjectID` and pointer.
pub struct Gd<T: GodotClass> {
    id: ObjectID,
    ptr: *mut T,
}

impl<T: GodotClass> Clone for Gd<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T: GodotClass> Copy for Gd<T> {}

impl<T: GodotClass> Gd<T> {
    /// The handle of a live object.
    ///
    /// # Safety
    /// `ptr` is a live object whose class is `T` or derives from `T`.
    pub unsafe fn from_ptr(ptr: *mut T) -> Self {
        // SAFETY: a live object (the contract); a `T` is an `Object`.
        let id = unsafe { &*(ptr as *const Object) }.get_instance_id();
        Gd { id, ptr }
    }

    /// The handle of an object borrowed through another handle.
    pub fn from_ref(object: &GdRef<T>) -> Self {
        Gd {
            id: object.as_object().get_instance_id(),
            ptr: object.ptr,
        }
    }

    pub fn id(&self) -> ObjectID {
        self.id
    }

    /// The pointer, for the `unsafe` functions of the object model (`memdelete_object`,
    /// `callp_free`…). It may dangle: check with [`Gd::get`] first.
    pub fn as_ptr(&self) -> *mut T {
        self.ptr
    }

    /// The object if ObjectDB still knows it (C++: `ObjectDB::get_instance(id)`, non-null),
    /// borrowed until the returned guard drops.
    pub fn get(&self) -> Option<GdRef<T>> {
        let o = OBJECT_DB.get_instance(self.id);
        if o.is_null() {
            return None;
        }
        // The same id is the same object, at the same address.
        debug_assert_eq!(o, self.ptr as *mut Object);
        // SAFETY: an object ObjectDB knows is built and not destroyed.
        unsafe { &*o }.acquire_borrow();
        Some(GdRef {
            ptr: self.ptr,
            _not_send: PhantomData,
        })
    }

    /// The handle as one of a derived class, if the object is of that class
    /// (`Object::cast_to`); `None` when it was freed or is of another class.
    pub fn cast<U: GodotClass>(&self) -> Option<Gd<U>> {
        let object = self.get()?;
        // SAFETY: a live object (borrowed).
        let p = unsafe { cast_to::<U>(object.ptr as *mut Object) };
        if p.is_null() {
            None
        } else {
            Some(Gd {
                id: self.id,
                ptr: p,
            })
        }
    }
}

/// A borrow of an object found by [`Gd::get`]: derefs to `&T`; the object's storage stays
/// while it lives (the object may be destroyed meanwhile, see the module doc).
pub struct GdRef<T: GodotClass> {
    ptr: *mut T,
    /// Not `Send` nor `Sync` (the borrow count is a `Cell`).
    _not_send: PhantomData<*mut T>,
}

impl<T: GodotClass> GdRef<T> {
    pub fn as_object(&self) -> &Object {
        // SAFETY: borrowed (the storage stays); a `T` is an `Object`.
        unsafe { &*(self.ptr as *const Object) }
    }
}

impl<T: GodotClass> Deref for GdRef<T> {
    type Target = T;

    fn deref(&self) -> &T {
        // SAFETY: the storage stays while borrowed; a destroyed object's members are left
        // readable (the `GodotClass` contract).
        unsafe { &*self.ptr }
    }
}

impl<T: GodotClass> Clone for GdRef<T> {
    fn clone(&self) -> Self {
        self.as_object().acquire_borrow();
        GdRef {
            ptr: self.ptr,
            _not_send: PhantomData,
        }
    }
}

impl<T: GodotClass> Drop for GdRef<T> {
    fn drop(&mut self) {
        // SAFETY: this borrow is still counted, so the storage is there.
        unsafe { release_borrow(self.ptr as *mut Object) };
    }
}
