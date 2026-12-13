//! Prototype of `Variant` (core/variant/variant.{h,cpp}), step 4 of the pilot of ADR-0008,
//! for the types NIL, BOOL, INT, FLOAT, STRING and OBJECT, checked against the oracle
//! core__variant__variant.objects.cpp (the real variant.cpp).
//!
//! - **Layout** (measured, step 1): a `u32` type at offset 0, then the data, aligned on 8, at
//!   offset 8: `max(sizeof(ObjData), 4 * sizeof(real_t))` bytes, so 24 bytes in single
//!   precision and 40 in double precision, the sizes GDExtension publishes. An object is held
//!   as `ObjData`: its `ObjectID` at 0, its pointer at 8.
//! - **Objects** are held as `Ref<T>` holds them (`ObjData::ref` and `unref` mirror `Ref::ref`
//!   and `unref`; `ObjData::ref_pointer`, which only variant_internal.h uses, comes with the
//!   port of the units): a RefCounted object is referenced, and destroyed by its last holder;
//!   a plain object is only pointed to, and a `Variant` that outlives it detects it through
//!   ObjectDB (`get_validated_object`).
//! - **Copy, move, assignment** as in C++: the copy constructor and the assignment from
//!   another type go through `reference()` (which clears first, except object to object);
//!   the assignment of the same type copies in place; Rust's move assignment (`a = b`) is the
//!   C++ `operator=(Variant &&)`: the new value is built, the old one cleared, then moved.
//! - Step 6 adds what `MethodBind` needs: `get_type_name`, `can_convert_strict`, `hash`, and
//!   the conversions of `VariantCaster` (`_to_int`, `_to_float`, `booleanize`,
//!   `operator StringName`, `stringify`), for these types. `STRING_NAME` is a stand-in: its
//!   type is the real one (21), its value a `String` (the unit `core/string/string_name` is not
//!   ported; the hash of a `StringName` is the hash of its text, so the stand-in hashes the
//!   same).
//! - The other types, the operators and the rest of the conversions are the port of the unit,
//!   once ADR-0008 is accepted.

use crate::object::{OBJECT_DB, Object, memdelete_object};
use crate::ref_counted::RefCounted;
use core::mem::ManuallyDrop;
use core::ptr;
use gd_core::math::math_defs::real_t;
use gd_core::object::object_id::ObjectID;
use gd_core::string::ustring::{String, itos};
use gd_core::templates::hashfuncs::{HASH_MURMUR3_SEED, hash_murmur3_one_double, hash_one_uint64};

/// `enum Variant::Type` (the values the prototype holds, and `VARIANT_MAX`).
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VariantType {
    Nil = 0,
    Bool = 1,
    Int = 2,
    Float = 3,
    String = 4,
    /// A stand-in (see the module doc): the real type, a `String` value.
    StringName = 21,
    Object = 24,
}

impl VariantType {
    /// `Variant::get_type_name(p_type)` (variant.cpp:68), for these types.
    pub fn get_type_name(self) -> &'static str {
        match self {
            VariantType::Nil => "Nil",
            VariantType::Bool => "bool",
            VariantType::Int => "int",
            VariantType::Float => "float",
            VariantType::String => "String",
            VariantType::StringName => "StringName",
            VariantType::Object => "Object",
        }
    }

    /// `Variant::can_convert_strict(p_type_from, p_type_to)` (variant.cpp:560), for these
    /// types: the same type, to NIL (a Variant argument), NIL to OBJECT, and the strict lists
    /// (BOOL, INT and FLOAT between them; STRING_NAME to STRING; STRING to STRING_NAME).
    pub fn can_convert_strict(from: VariantType, to: VariantType) -> bool {
        use VariantType as T;
        if from == to {
            return true;
        }
        if to == T::Nil {
            return true;
        }
        if from == T::Nil {
            return to == T::Object;
        }
        let valid: &[VariantType] = match to {
            T::Bool => &[T::Int, T::Float],
            T::Int => &[T::Bool, T::Float],
            T::Float => &[T::Bool, T::Int],
            // NODE_PATH too, not in this prototype.
            T::String => &[T::StringName],
            T::StringName => &[T::String],
            T::Object | T::Nil => &[],
        };
        valid.contains(&from)
    }
}

/// `Variant::VARIANT_MAX` (measured: 39).
pub const VARIANT_MAX: u32 = 39;

/// `Variant::ObjData`: what a `Variant` holds for an object.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct ObjData {
    pub id: ObjectID,
    pub obj: *mut Object,
}

impl Default for ObjData {
    /// `ObjData()`: no id, no object.
    fn default() -> Self {
        ObjData {
            id: ObjectID::new(),
            obj: ptr::null_mut(),
        }
    }
}

impl ObjData {
    /// `ObjData::ref(p_from)` (variant.cpp:1102), which mirrors `Ref::ref`: takes `p_from`'s
    /// object (referenced when ref-counted; nothing when that fails), then releases its own.
    fn r#ref(&mut self, from: &ObjData) {
        if from.id == self.id {
            return;
        }

        let mut cleanup_ref = *self;

        *self = *from;
        if self.id.is_ref_counted() {
            // Not null because `id.is_ref_counted()` was true.
            // SAFETY: a RefCounted object the source keeps alive.
            let reference = unsafe { &*(self.obj as *const RefCounted) };
            if !reference.counters().reference() {
                *self = ObjData::default();
            }
        }

        cleanup_ref.unref();
    }

    /// `ObjData::unref()` (variant.cpp:1145), which mirrors `Ref::unref`: releases a
    /// RefCounted object (destroyed when it dies), then forgets the object.
    fn unref(&mut self) {
        if self.id.is_ref_counted() {
            // SAFETY: a RefCounted object this data keeps alive.
            let reference = unsafe { &*(self.obj as *const RefCounted) };
            if reference.counters().unreference() {
                // SAFETY: its last holder: an object of `memnew_object`.
                unsafe { memdelete_object(self.obj) };
            }
        }
        *self = ObjData::default();
    }
}

/// The data: `max(sizeof(ObjData), 4 * sizeof(real_t))` bytes, aligned on 8.
const DATA_SIZE: usize = {
    let reals = 4 * core::mem::size_of::<real_t>();
    let obj = core::mem::size_of::<ObjData>();
    if obj > reals { obj } else { reals }
};

#[repr(C, align(8))]
union VariantData {
    _bool: bool,
    _int: i64,
    _float: f64,
    _string: ManuallyDrop<String>,
    _obj: ObjData,
    _mem: [u8; DATA_SIZE],
}

/// `class Variant`.
#[repr(C)]
pub struct Variant {
    type_: VariantType,
    _data: VariantData,
}

const _: () = assert!(core::mem::size_of::<Variant>() == 8 + DATA_SIZE);
const _: () = assert!(core::mem::align_of::<Variant>() == 8);

impl Default for Variant {
    fn default() -> Self {
        Self::new()
    }
}

impl Variant {
    /// `Variant()`: NIL, its data zero-filled (`_mem{ 0 }`).
    pub const fn new() -> Self {
        Variant {
            type_: VariantType::Nil,
            _data: VariantData {
                _mem: [0; DATA_SIZE],
            },
        }
    }

    fn with(type_: VariantType, data: VariantData) -> Self {
        Variant { type_, _data: data }
    }

    /// `Variant(bool)`.
    pub fn from_bool(v: bool) -> Self {
        let mut r = Self::new();
        r.type_ = VariantType::Bool;
        r._data._bool = v;
        r
    }

    /// `Variant(int64_t)`.
    pub fn from_i64(v: i64) -> Self {
        Self::with(VariantType::Int, VariantData { _int: v })
    }

    /// `Variant(double)`.
    pub fn from_f64(v: f64) -> Self {
        Self::with(VariantType::Float, VariantData { _float: v })
    }

    /// `Variant(const String &)`: a copy of the string.
    pub fn from_string(v: &String) -> Self {
        let mut r = Self::new();
        r.type_ = VariantType::String;
        r._data._string = ManuallyDrop::new(v.clone());
        r
    }

    /// `Variant(const StringName &)`: the stand-in, a copy of the text.
    pub fn from_string_name(v: &String) -> Self {
        let mut r = Self::from_string(v);
        r.type_ = VariantType::StringName;
        r
    }

    /// `Variant(const Object *)` (variant.cpp:2536): OBJECT, with the object (a RefCounted one
    /// is taken with `init_ref`) or, for null or a RefCounted object that is dying, no object.
    ///
    /// # Safety
    /// `object` is null or a live object of `memnew_object`.
    pub unsafe fn from_object(object: *const Object) -> Self {
        let mut r = Self::new();
        r.type_ = VariantType::Object;
        // SAFETY: null or live (the contract).
        let o = unsafe { object.as_ref() };
        r._data._obj = match o {
            Some(o)
                if !o.is_ref_counted()
                    // SAFETY: a ref-counted object is a `RefCounted`.
                    || unsafe { &*(object as *const RefCounted) }
                        .counters()
                        .init_ref() =>
            {
                ObjData {
                    id: o.get_instance_id(),
                    obj: object as *mut Object,
                }
            }
            _ => ObjData::default(),
        };
        r
    }

    pub fn get_type(&self) -> VariantType {
        self.type_
    }

    /// `needs_deinit[type]`.
    fn needs_deinit(&self) -> bool {
        matches!(
            self.type_,
            VariantType::String | VariantType::StringName | VariantType::Object
        )
    }

    /// `_clear_internal()` (variant.cpp:1395), for the types of the prototype.
    fn _clear_internal(&mut self) {
        match self.type_ {
            // SAFETY: the active field of the type.
            VariantType::String | VariantType::StringName => unsafe {
                ManuallyDrop::drop(&mut self._data._string)
            },
            // SAFETY: the active field of the type.
            VariantType::Object => unsafe { self._data._obj.unref() },
            _ => {}
        }
    }

    /// `clear()`: NIL.
    pub fn clear(&mut self) {
        if self.needs_deinit() {
            self._clear_internal();
        }
        self.type_ = VariantType::Nil;
    }

    /// `reference(p_variant)` (variant.cpp:1157): object to object, `ObjData::ref`; otherwise
    /// clears, then copies `p_variant`.
    fn reference(&mut self, from: &Variant) {
        if self.type_ == VariantType::Object && from.type_ == VariantType::Object {
            // SAFETY: the active fields of both.
            unsafe { self._data._obj.r#ref(&from._data._obj) };
            return;
        }

        self.clear();

        self.type_ = from.type_;

        // SAFETY: the active field of `from`'s type is read, the same field written.
        unsafe {
            match from.type_ {
                VariantType::Nil => {}
                VariantType::Bool => self._data._bool = from._data._bool,
                VariantType::Int => self._data._int = from._data._int,
                VariantType::Float => self._data._float = from._data._float,
                VariantType::String | VariantType::StringName => {
                    self._data._string = ManuallyDrop::new((*from._data._string).clone())
                }
                VariantType::Object => {
                    self._data._obj = ObjData::default();
                    self._data._obj.r#ref(&from._data._obj);
                }
            }
        }
    }

    /// `operator=(const Variant &)` (variant.cpp): the same type is copied in place (object to
    /// object through `ObjData::ref`); another type goes through `reference()`.
    pub fn assign(&mut self, from: &Variant) {
        if ptr::eq(self, from) {
            return;
        }

        if self.type_ != from.type_ {
            self.reference(from);
            return;
        }

        // SAFETY: both hold the same type: the same field is read and written.
        unsafe {
            match from.type_ {
                VariantType::Nil => {}
                VariantType::Bool => self._data._bool = from._data._bool,
                VariantType::Int => self._data._int = from._data._int,
                VariantType::Float => self._data._float = from._data._float,
                VariantType::String | VariantType::StringName => {
                    (*self._data._string).clone_from(&from._data._string)
                }
                VariantType::Object => self._data._obj.r#ref(&from._data._obj),
            }
        }
    }

    /// `get_validated_object()` (variant.cpp:2071): the object of an OBJECT if ObjectDB still
    /// knows its id, else null.
    pub fn get_validated_object(&self) -> *mut Object {
        if self.type_ == VariantType::Object {
            // SAFETY: the active field.
            OBJECT_DB.get_instance(unsafe { self._data._obj }.id)
        } else {
            ptr::null_mut()
        }
    }

    /// `get_validated_object_with_check(r_previously_freed)` (variant.cpp:2060): also says
    /// whether the object was freed (an id that ObjectDB no longer knows).
    pub fn get_validated_object_with_check(&self, previously_freed: &mut bool) -> *mut Object {
        if self.type_ == VariantType::Object {
            // SAFETY: the active field.
            let id = unsafe { self._data._obj }.id;
            let instance = OBJECT_DB.get_instance(id);
            *previously_freed = instance.is_null() && id != ObjectID::new();
            instance
        } else {
            *previously_freed = false;
            ptr::null_mut()
        }
    }

    // --- step 6: hash and the conversions of VariantCaster ------------------------------

    /// `hash()` = `recursive_hash(0)` (variant.cpp:2842), for these types.
    pub fn hash(&self) -> u32 {
        // SAFETY: each arm reads the active field of its type.
        unsafe {
            match self.type_ {
                VariantType::Nil => 0,
                VariantType::Bool => self._data._bool as u32,
                VariantType::Int => hash_one_uint64(self._data._int as u64),
                VariantType::Float => hash_murmur3_one_double(self._data._float, HASH_MURMUR3_SEED),
                // `StringName::hash()` is the hash of its text (string_name.h:127).
                VariantType::String | VariantType::StringName => self._data._string.hash(),
                // `hash_one_uint64(hash_make_uint64_t(_get_obj().obj))`.
                VariantType::Object => hash_one_uint64(self._data._obj.obj as usize as u64),
            }
        }
    }

    /// `_to_int<int64_t>()` (variant.h:342): NIL 0, BOOL 0 / 1, INT, FLOAT truncated, STRING
    /// `to_int()`, otherwise 0.
    pub fn to_i64(&self) -> i64 {
        // SAFETY: each arm reads the active field of its type.
        unsafe {
            match self.type_ {
                VariantType::Bool => self._data._bool as i64,
                VariantType::Int => self._data._int,
                VariantType::Float => self._data._float as i64,
                VariantType::String => string_to_int(&self._data._string),
                _ => 0,
            }
        }
    }

    /// `_to_float<double>()` (variant.h): NIL 0, BOOL 0 / 1, INT, FLOAT, otherwise 0 (STRING:
    /// `to_float()`, not needed by the pilot's cases).
    pub fn to_f64(&self) -> f64 {
        // SAFETY: each arm reads the active field of its type.
        unsafe {
            match self.type_ {
                VariantType::Bool => self._data._bool as i64 as f64,
                VariantType::Int => self._data._int as f64,
                VariantType::Float => self._data._float,
                VariantType::String => String::to_float(&self._data._string),
                _ => 0.0,
            }
        }
    }

    /// `booleanize()` = `!is_zero()` (variant_op.cpp:1122, variant.cpp:906).
    pub fn booleanize(&self) -> bool {
        // SAFETY: each arm reads the active field of its type.
        unsafe {
            match self.type_ {
                VariantType::Nil => false,
                VariantType::Bool => self._data._bool,
                VariantType::Int => self._data._int != 0,
                VariantType::Float => self._data._float != 0.0,
                VariantType::String | VariantType::StringName => !self._data._string.is_empty(),
                VariantType::Object => !self._data._obj.obj.is_null(),
            }
        }
    }

    /// `operator StringName()` (variant.cpp:1567): STRING_NAME or STRING, otherwise empty.
    pub fn to_string_name(&self) -> String {
        match self.type_ {
            // SAFETY: the active field.
            VariantType::String | VariantType::StringName => unsafe {
                (*self._data._string).clone()
            },
            _ => String::new(),
        }
    }

    /// `operator String()` = `stringify(0)` (variant.cpp:1625), for these types.
    pub fn stringify(&self) -> String {
        // SAFETY: each arm reads the active field of its type.
        unsafe {
            match self.type_ {
                VariantType::Nil => String::from("<null>"),
                VariantType::Bool => String::from(if self._data._bool { "true" } else { "false" }),
                VariantType::Int => itos(self._data._int),
                VariantType::Float => String::num_real(self._data._float, true),
                VariantType::String | VariantType::StringName => (*self._data._string).clone(),
                VariantType::Object => {
                    let o = self._data._obj;
                    if o.obj.is_null() {
                        String::from("<Object#null>")
                    } else if !o.id.is_ref_counted() && OBJECT_DB.get_instance(o.id).is_null() {
                        String::from("<Freed Object>")
                    } else {
                        // Not freed: a ref-counted object this Variant keeps alive, or a plain
                        // object ObjectDB still knows.
                        (*o.obj).to_string()
                    }
                }
            }
        }
    }

    // --- the raw data, for the parity tests (the oracle reads the C++ members) ----------

    #[doc(hidden)]
    pub fn debug_bool(&self) -> bool {
        assert_eq!(self.type_, VariantType::Bool);
        // SAFETY: the active field.
        unsafe { self._data._bool }
    }

    #[doc(hidden)]
    pub fn debug_int(&self) -> i64 {
        assert_eq!(self.type_, VariantType::Int);
        // SAFETY: the active field.
        unsafe { self._data._int }
    }

    #[doc(hidden)]
    pub fn debug_float(&self) -> f64 {
        assert_eq!(self.type_, VariantType::Float);
        // SAFETY: the active field.
        unsafe { self._data._float }
    }

    #[doc(hidden)]
    pub fn debug_string(&self) -> &String {
        assert!(matches!(
            self.type_,
            VariantType::String | VariantType::StringName
        ));
        // SAFETY: the active field.
        unsafe { &self._data._string }
    }

    #[doc(hidden)]
    pub fn debug_obj(&self) -> ObjData {
        assert_eq!(self.type_, VariantType::Object);
        // SAFETY: the active field.
        unsafe { self._data._obj }
    }

    /// `offsetof(Variant, _data)`.
    #[doc(hidden)]
    pub fn debug_data_offset() -> usize {
        core::mem::offset_of!(Variant, _data)
    }
}

/// `Variant(const Variant &)`: `reference(p_variant)`.
impl Clone for Variant {
    fn clone(&self) -> Self {
        let mut r = Variant::new();
        r.reference(self);
        r
    }
}

/// `~Variant()`.
impl Drop for Variant {
    fn drop(&mut self) {
        if self.needs_deinit() {
            self._clear_internal();
        }
    }
}

/// `String::to_int()` (ustring.cpp): the characters up to the first `.`, through the same
/// algorithm as `to_int(const char *, int)`. (`String::to_int()` itself waits in the unit
/// `ustring`; the pilot's strings are ASCII, for which both give the same result.)
fn string_to_int(s: &String) -> i64 {
    if s.length() == 0 {
        return 0;
    }
    let chars: Vec<core::ffi::c_char> = s
        .get_data_slice()
        .iter()
        .take(s.length() as usize)
        .map(|&c| {
            assert!(c < 128, "the pilot converts ASCII strings only");
            c as core::ffi::c_char
        })
        .collect();
    let to = s.find_char('.' as u32, 0);
    let to = if to >= 0 { to } else { s.length() };
    String::to_int_cstr(&chars, to)
}
