//! Prototype of `MethodBind` (step 6 of the pilot of ADR-0008): core/object/method_bind.{h,cpp},
//! method_bind_common.h, core/variant/binder_common.h (`call_with_variant_args*_dv`,
//! `call_with_ptr_args*`), method_ptrcall.h (`PtrToArg`), type_info.h (`GetTypeInfo`),
//! variant_caster.h (`VariantCaster`, `VariantCasterAndValidate`), and
//! `MethodInfo::get_compatibility_hash` (method_info.cpp), checked against the reference engine
//! (port/oracle/project/units/core__object__method_bind.gd).
//!
//! - **What C++ generates by templates** (`MethodBindT<P...>` and its variants), Rust generates
//!   by generic constructors, one per number of arguments ([`MethodBind::bind1`],
//!   [`MethodBind::bind1_r`]…): the argument types, their `PropertyInfo` and metadata, the
//!   generic call and the `ptrcall`. An argument type says what `GetTypeInfo`, `VariantCaster`
//!   and `PtrToArg` say of it ([`ArgType`], [`RetType`]). (The real port writes them with a
//!   macro up to the largest number of arguments the engine binds.)
//! - **Generic call** (`call`): with DEBUG_ENABLED, too many and too few arguments are errors;
//!   the missing ones come from the default arguments; an argument that does not convert
//!   strictly sets `CALL_ERROR_INVALID_ARGUMENT` **and the method still runs** with the
//!   converted value (measured). The arguments are converted from the last to the first, so
//!   with several invalid arguments the error names the first one: the order of the GCC build
//!   of the reference engine (measured; C++ leaves it unspecified, Clang builds go the other
//!   way). Without DEBUG_ENABLED, nothing is checked.
//! - **`ptrcall`** (what GDExtension calls, [`object_method_bind_ptrcall`]): the arguments are
//!   pointers to values encoded as `PtrToArg` says (`bool` as one byte, every integer as
//!   `int64_t`, `float` as `double`, a `String` or a `Variant` in place, an `ObjectID` as
//!   `uint64_t`), the return value is written at the pointer given.
//! - **Hash** (`get_hash`): the compatibility hash of the method's `MethodInfo`, the one
//!   `extension_api.json` publishes and GDExtension looks methods up with.

use crate::object::{CallError, CallErrorKind, GodotClass, Object, cast_to};
use crate::variant::{Variant, VariantType};
use core::ffi::c_void;
use core::sync::atomic::{AtomicI32, Ordering};
use gd_core::object::object_id::ObjectID;
use gd_core::string::ustring::{String, itos};
use gd_core::templates::hashfuncs::{HASH_MURMUR3_SEED, hash_fmix32, hash_murmur3_one_32};

/// DEBUG_ENABLED.
const DEBUG: bool = cfg!(feature = "debug-features");

/// `PROPERTY_HINT_NONE`.
pub const PROPERTY_HINT_NONE: u32 = 0;
/// `PROPERTY_HINT_INT_IS_OBJECTID`.
pub const PROPERTY_HINT_INT_IS_OBJECTID: u32 = 29;
/// `PROPERTY_USAGE_DEFAULT` (`STORAGE | EDITOR`).
pub const PROPERTY_USAGE_DEFAULT: u32 = 6;
/// `PROPERTY_USAGE_NIL_IS_VARIANT`.
pub const PROPERTY_USAGE_NIL_IS_VARIANT: u32 = 1 << 17;

/// `METHOD_FLAG_NORMAL`.
pub const METHOD_FLAG_NORMAL: u32 = 1;
/// `METHOD_FLAG_CONST`.
pub const METHOD_FLAG_CONST: u32 = 4;
/// `METHOD_FLAG_VARARG`.
pub const METHOD_FLAG_VARARG: u32 = 16;
/// `METHOD_FLAG_STATIC`.
pub const METHOD_FLAG_STATIC: u32 = 32;
/// `METHOD_FLAG_VIRTUAL`.
pub const METHOD_FLAG_VIRTUAL: u32 = 8;
/// `METHOD_FLAG_OBJECT_CORE`.
pub const METHOD_FLAG_OBJECT_CORE: u32 = 64;
/// `METHOD_FLAGS_DEFAULT`.
pub const METHOD_FLAGS_DEFAULT: u32 = METHOD_FLAG_NORMAL;

/// `GodotTypeInfo::Metadata` (the values this step uses).
pub const METADATA_NONE: u32 = 0;
pub const METADATA_INT_IS_INT32: u32 = 3;
pub const METADATA_INT_IS_INT64: u32 = 4;
pub const METADATA_INT_IS_UINT64: u32 = 8;
pub const METADATA_REAL_IS_FLOAT: u32 = 9;
pub const METADATA_REAL_IS_DOUBLE: u32 = 10;

/// `struct PropertyInfo` (core/object/property_info.h), the members the hash and the method
/// lists use. `type_` is a `Variant::Type` value (any, not only the prototype's).
#[derive(Clone, Debug, PartialEq)]
pub struct PropertyInfo {
    pub type_: u32,
    pub name: String,
    pub class_name: String,
    pub hint: u32,
    pub hint_string: String,
    pub usage: u32,
}

impl Default for PropertyInfo {
    /// `PropertyInfo()`: NIL, `PROPERTY_USAGE_DEFAULT`.
    fn default() -> Self {
        PropertyInfo {
            type_: VariantType::Nil as u32,
            name: String::new(),
            class_name: String::new(),
            hint: PROPERTY_HINT_NONE,
            hint_string: String::new(),
            usage: PROPERTY_USAGE_DEFAULT,
        }
    }
}

impl PropertyInfo {
    /// `PropertyInfo(p_type, p_name, p_hint, p_hint_string, p_usage)` (property_info.h:150),
    /// without a class name.
    pub fn new(type_: VariantType, hint: u32, usage: u32) -> Self {
        PropertyInfo {
            type_: type_ as u32,
            hint,
            usage,
            ..Default::default()
        }
    }
}

/// `struct MethodInfo` (core/object/method_info.h), the members the hash uses.
#[derive(Clone, Default)]
pub struct MethodInfo {
    pub name: String,
    pub return_val: PropertyInfo,
    pub flags: u32,
    pub arguments: Vec<PropertyInfo>,
    pub default_arguments: Vec<Variant>,
}

impl MethodInfo {
    /// `get_compatibility_hash()` (method_info.cpp:88).
    pub fn get_compatibility_hash(&self) -> u32 {
        let hashes: Vec<u32> = self.default_arguments.iter().map(Variant::hash).collect();
        compatibility_hash(&self.return_val, self.flags, &self.arguments, &hashes)
    }
}

/// `MethodInfo::get_compatibility_hash()` (method_info.cpp:88), the default arguments given by
/// their `Variant::hash()`: whether there is a return value (a non-NIL type, or NIL that is a
/// Variant), the number of arguments, the type and class name of the return value and of each
/// argument, the default arguments, `const` and `vararg`.
pub fn compatibility_hash(
    return_val: &PropertyInfo,
    flags: u32,
    arguments: &[PropertyInfo],
    default_hashes: &[u32],
) -> u32 {
    let has_return = return_val.type_ != VariantType::Nil as u32
        || return_val.usage & PROPERTY_USAGE_NIL_IS_VARIANT != 0;

    let mut hash = hash_murmur3_one_32(has_return as u32, HASH_MURMUR3_SEED);
    hash = hash_murmur3_one_32(arguments.len() as u32, hash);

    if has_return {
        hash = hash_murmur3_one_32(return_val.type_, hash);
        // `class_name != StringName()`; `StringName::hash()` is the hash of its text.
        if !return_val.class_name.is_empty() {
            hash = hash_murmur3_one_32(return_val.class_name.hash(), hash);
        }
    }

    for arg in arguments {
        hash = hash_murmur3_one_32(arg.type_, hash);
        if !arg.class_name.is_empty() {
            hash = hash_murmur3_one_32(arg.class_name.hash(), hash);
        }
    }

    hash = hash_murmur3_one_32(default_hashes.len() as u32, hash);
    for &h in default_hashes {
        hash = hash_murmur3_one_32(h, hash);
    }

    hash = hash_murmur3_one_32((flags & METHOD_FLAG_CONST != 0) as u32, hash);
    hash = hash_murmur3_one_32((flags & METHOD_FLAG_VARARG != 0) as u32, hash);

    hash_fmix32(hash)
}

/// A type a bound method takes: what `GetTypeInfo<T>`, `VariantCaster<T>`,
/// `VariantObjectClassChecker<T>` and `PtrToArg<T>::convert` say of it.
pub trait ArgType: Sized {
    /// `GetTypeInfo<T>::VARIANT_TYPE`.
    const VARIANT_TYPE: VariantType;
    /// `GetTypeInfo<T>::METADATA`.
    const METADATA: u32;
    /// `GetTypeInfo<T>::get_class_info()`.
    fn class_info() -> PropertyInfo {
        PropertyInfo::new(
            Self::VARIANT_TYPE,
            PROPERTY_HINT_NONE,
            PROPERTY_USAGE_DEFAULT,
        )
    }
    /// `VariantCaster<T>::cast(p_variant)`.
    fn cast(v: &Variant) -> Self;
    /// `VariantObjectClassChecker<T>::check(p_variant)` (true but for object pointers).
    fn check_class(_v: &Variant) -> bool {
        true
    }
    /// `PtrToArg<T>::convert(p_ptr)`.
    ///
    /// # Safety
    /// `p` points to a value of the type `PtrToArg<T>` encodes `T` as.
    unsafe fn ptr_convert(p: *const c_void) -> Self;
}

/// A type a bound method returns: also `VariantInternal::make` and `PtrToArg<T>::encode`.
pub trait RetType: ArgType {
    /// The Variant of the returned value (`VariantInternal::make`).
    fn into_variant(self) -> Variant;
    /// `PtrToArg<T>::encode(p_val, r_ret)`.
    ///
    /// # Safety
    /// `r` points to an initialized value of the type `PtrToArg<T>` encodes `T` as.
    unsafe fn ptr_encode(self, r: *mut c_void);
}

/// `bool`: BOOL; `PtrToArgConvert<bool, uint8_t>`.
impl ArgType for bool {
    const VARIANT_TYPE: VariantType = VariantType::Bool;
    const METADATA: u32 = METADATA_NONE;
    fn cast(v: &Variant) -> Self {
        v.booleanize()
    }
    unsafe fn ptr_convert(p: *const c_void) -> Self {
        // SAFETY: a `uint8_t` (the contract).
        unsafe { *(p as *const u8) != 0 }
    }
}

impl RetType for bool {
    fn into_variant(self) -> Variant {
        Variant::from_bool(self)
    }
    unsafe fn ptr_encode(self, r: *mut c_void) {
        // SAFETY: a `uint8_t` (the contract).
        unsafe { *(r as *mut u8) = self as u8 };
    }
}

/// `int64_t`: INT, `METADATA_INT_IS_INT64`; `PtrToArgDirect<int64_t>`.
impl ArgType for i64 {
    const VARIANT_TYPE: VariantType = VariantType::Int;
    const METADATA: u32 = METADATA_INT_IS_INT64;
    fn cast(v: &Variant) -> Self {
        v.to_i64()
    }
    unsafe fn ptr_convert(p: *const c_void) -> Self {
        // SAFETY: an `int64_t` (the contract).
        unsafe { *(p as *const i64) }
    }
}

impl RetType for i64 {
    fn into_variant(self) -> Variant {
        Variant::from_i64(self)
    }
    unsafe fn ptr_encode(self, r: *mut c_void) {
        // SAFETY: an `int64_t` (the contract).
        unsafe { *(r as *mut i64) = self };
    }
}

/// `int32_t`: INT, `METADATA_INT_IS_INT32`; `PtrToArgConvert<int32_t, int64_t>`.
impl ArgType for i32 {
    const VARIANT_TYPE: VariantType = VariantType::Int;
    const METADATA: u32 = METADATA_INT_IS_INT32;
    fn cast(v: &Variant) -> Self {
        // `_to_int<int32_t>()`: `int32_t(_data._int)`, `int32_t(_data._float)`…
        match v.get_type() {
            VariantType::Float => v.to_f64() as i32,
            _ => v.to_i64() as i32,
        }
    }
    unsafe fn ptr_convert(p: *const c_void) -> Self {
        // SAFETY: an `int64_t` (the contract); `static_cast<int32_t>`.
        unsafe { *(p as *const i64) as i32 }
    }
}

impl RetType for i32 {
    fn into_variant(self) -> Variant {
        Variant::from_i64(self as i64)
    }
    unsafe fn ptr_encode(self, r: *mut c_void) {
        // SAFETY: an `int64_t` (the contract).
        unsafe { *(r as *mut i64) = self as i64 };
    }
}

/// `double`: FLOAT, `METADATA_REAL_IS_DOUBLE`; `PtrToArgDirect<double>`.
impl ArgType for f64 {
    const VARIANT_TYPE: VariantType = VariantType::Float;
    const METADATA: u32 = METADATA_REAL_IS_DOUBLE;
    fn cast(v: &Variant) -> Self {
        v.to_f64()
    }
    unsafe fn ptr_convert(p: *const c_void) -> Self {
        // SAFETY: a `double` (the contract).
        unsafe { *(p as *const f64) }
    }
}

impl RetType for f64 {
    fn into_variant(self) -> Variant {
        Variant::from_f64(self)
    }
    unsafe fn ptr_encode(self, r: *mut c_void) {
        // SAFETY: a `double` (the contract).
        unsafe { *(r as *mut f64) = self };
    }
}

/// `float`: FLOAT, `METADATA_REAL_IS_FLOAT`; `PtrToArgConvert<float, double>`.
impl ArgType for f32 {
    const VARIANT_TYPE: VariantType = VariantType::Float;
    const METADATA: u32 = METADATA_REAL_IS_FLOAT;
    fn cast(v: &Variant) -> Self {
        v.to_f64() as f32
    }
    unsafe fn ptr_convert(p: *const c_void) -> Self {
        // SAFETY: a `double` (the contract); `static_cast<float>`.
        unsafe { *(p as *const f64) as f32 }
    }
}

impl RetType for f32 {
    fn into_variant(self) -> Variant {
        Variant::from_f64(self as f64)
    }
    unsafe fn ptr_encode(self, r: *mut c_void) {
        // SAFETY: a `double` (the contract).
        unsafe { *(r as *mut f64) = self as f64 };
    }
}

/// `String`: STRING; `PtrToArgDirect<String>` (the String itself).
impl ArgType for String {
    const VARIANT_TYPE: VariantType = VariantType::String;
    const METADATA: u32 = METADATA_NONE;
    fn cast(v: &Variant) -> Self {
        v.stringify()
    }
    unsafe fn ptr_convert(p: *const c_void) -> Self {
        // SAFETY: a `String` (the contract).
        unsafe { (*(p as *const String)).clone() }
    }
}

impl RetType for String {
    fn into_variant(self) -> Variant {
        Variant::from_string(&self)
    }
    unsafe fn ptr_encode(self, r: *mut c_void) {
        // SAFETY: an initialized `String` (the contract): assigned, the old one released.
        unsafe { *(r as *mut String) = self };
    }
}

/// The stand-in `StringName` of the pilot (a `String`, see `crate::variant`): STRING_NAME;
/// `PtrToArgDirect<StringName>`.
#[derive(Clone, Debug, PartialEq)]
pub struct StringName(pub String);

impl ArgType for StringName {
    const VARIANT_TYPE: VariantType = VariantType::StringName;
    const METADATA: u32 = METADATA_NONE;
    fn cast(v: &Variant) -> Self {
        StringName(v.to_string_name())
    }
    unsafe fn ptr_convert(p: *const c_void) -> Self {
        // SAFETY: a stand-in `StringName` (the contract).
        unsafe { (*(p as *const StringName)).clone() }
    }
}

impl RetType for StringName {
    fn into_variant(self) -> Variant {
        Variant::from_string_name(&self.0)
    }
    unsafe fn ptr_encode(self, r: *mut c_void) {
        // SAFETY: an initialized stand-in `StringName` (the contract).
        unsafe { *(r as *mut StringName) = self };
    }
}

/// `Variant`: NIL with `PROPERTY_USAGE_NIL_IS_VARIANT`; `PtrToArgByReference<Variant>`.
impl ArgType for Variant {
    const VARIANT_TYPE: VariantType = VariantType::Nil;
    const METADATA: u32 = METADATA_NONE;
    fn class_info() -> PropertyInfo {
        PropertyInfo::new(
            VariantType::Nil,
            PROPERTY_HINT_NONE,
            PROPERTY_USAGE_DEFAULT | PROPERTY_USAGE_NIL_IS_VARIANT,
        )
    }
    fn cast(v: &Variant) -> Self {
        v.clone()
    }
    unsafe fn ptr_convert(p: *const c_void) -> Self {
        // SAFETY: a `Variant` (the contract).
        unsafe { (*(p as *const Variant)).clone() }
    }
}

impl RetType for Variant {
    fn into_variant(self) -> Variant {
        self
    }
    unsafe fn ptr_encode(self, r: *mut c_void) {
        // SAFETY: an initialized `Variant` (the contract): assigned, the old one released.
        unsafe { *(r as *mut Variant) = self };
    }
}

/// `ObjectID`: INT, `METADATA_INT_IS_UINT64`, `PROPERTY_HINT_INT_IS_OBJECTID`;
/// `PtrToArg<ObjectID>` (a `uint64_t`).
impl ArgType for ObjectID {
    const VARIANT_TYPE: VariantType = VariantType::Int;
    const METADATA: u32 = METADATA_INT_IS_UINT64;
    fn class_info() -> PropertyInfo {
        PropertyInfo::new(
            VariantType::Int,
            PROPERTY_HINT_INT_IS_OBJECTID,
            PROPERTY_USAGE_DEFAULT,
        )
    }
    fn cast(v: &Variant) -> Self {
        // `Variant::operator ObjectID()`: `ObjectID(operator uint64_t())` for an INT.
        ObjectID::from(v.to_i64() as u64)
    }
    unsafe fn ptr_convert(p: *const c_void) -> Self {
        // SAFETY: a `uint64_t` (the contract).
        unsafe { ObjectID::from(*(p as *const u64)) }
    }
}

impl RetType for ObjectID {
    fn into_variant(self) -> Variant {
        // `Variant(ObjectID)`: INT.
        Variant::from_i64(i64::from(self))
    }
    unsafe fn ptr_encode(self, r: *mut c_void) {
        // SAFETY: a `uint64_t` (the contract).
        unsafe { *(r as *mut u64) = u64::from(self) };
    }
}

/// `PROPERTY_USAGE_CLASS_IS_ENUM`.
pub const PROPERTY_USAGE_CLASS_IS_ENUM: u32 = 1 << 16;

/// `Error`, a global enum: INT with its class name (`GetTypeInfo` of `VARIANT_ENUM_CAST`).
impl ArgType for gd_core::error::error_list::Error {
    const VARIANT_TYPE: VariantType = VariantType::Int;
    const METADATA: u32 = METADATA_NONE;
    fn class_info() -> PropertyInfo {
        PropertyInfo {
            class_name: String::from("Error"),
            ..PropertyInfo::new(
                VariantType::Int,
                PROPERTY_HINT_NONE,
                PROPERTY_USAGE_DEFAULT | PROPERTY_USAGE_CLASS_IS_ENUM,
            )
        }
    }
    /// (C++ casts any integer to the enum; a Rust enum holds only its values: the real port
    /// passes enum arguments as integers. The pilot only returns `Error`.)
    fn cast(v: &Variant) -> Self {
        gd_core::error::error_list::Error::from_i32(v.to_i64() as i32).expect("an Error value")
    }
    unsafe fn ptr_convert(p: *const c_void) -> Self {
        // SAFETY: an `int64_t` (the contract).
        gd_core::error::error_list::Error::from_i32(unsafe { *(p as *const i64) } as i32)
            .expect("an Error value")
    }
}

impl RetType for gd_core::error::error_list::Error {
    fn into_variant(self) -> Variant {
        Variant::from_i64(self as i64)
    }
    unsafe fn ptr_encode(self, r: *mut c_void) {
        // SAFETY: an `int64_t` (the contract).
        unsafe { *(r as *mut i64) = self as i64 };
    }
}

/// An object argument (C++ `T *`): null, or an object of class `T`.
pub struct ObjPtr<T: GodotClass>(pub *mut T);

/// `T *`: OBJECT with the class name (`PropertyInfo(StringName(T::get_class_static()))`);
/// `VariantCaster<T *>`: `Object::cast_to<T>` (null for another class);
/// `VariantObjectClassChecker<T *>`: an object of another class is an invalid argument (null
/// is not); `PtrToArg<T *>`: a pointer to the pointer (none: null).
///
/// A freed object: C++ reads it through the dangling pointer (undefined behaviour); here it is
/// found through ObjectDB, so it is an object of no class: null, and an invalid argument.
impl<T: GodotClass> ArgType for ObjPtr<T> {
    const VARIANT_TYPE: VariantType = VariantType::Object;
    const METADATA: u32 = METADATA_NONE;
    fn class_info() -> PropertyInfo {
        PropertyInfo {
            class_name: String::from(T::CLASS.name),
            ..PropertyInfo::new(
                VariantType::Object,
                PROPERTY_HINT_NONE,
                PROPERTY_USAGE_DEFAULT,
            )
        }
    }
    fn cast(v: &Variant) -> Self {
        let o = v.get_validated_object();
        // SAFETY: null, or a live object (ObjectDB knows it).
        ObjPtr(unsafe { cast_to::<T>(o) })
    }
    fn check_class(v: &Variant) -> bool {
        // `Object *obj = p_variant; return Object::cast_to<T>(p_variant) || !obj;`
        let has_object = v.get_type() == VariantType::Object && !v.debug_obj().obj.is_null();
        !Self::cast(v).0.is_null() || !has_object
    }
    unsafe fn ptr_convert(p: *const c_void) -> Self {
        if p.is_null() {
            ObjPtr(core::ptr::null_mut())
        } else {
            // SAFETY: a pointer to the object pointer (the contract).
            ObjPtr(unsafe { *(p as *const *mut T) })
        }
    }
}

impl<T: GodotClass> RetType for ObjPtr<T> {
    /// `VariantInternal::make(T *)`: `Variant(const Object *)`.
    fn into_variant(self) -> Variant {
        // SAFETY: null or a live object returned by the method.
        unsafe { Variant::from_object(self.0 as *const Object) }
    }
    unsafe fn ptr_encode(self, r: *mut c_void) {
        // SAFETY: room for an object pointer (the contract).
        unsafe { *(r as *mut *mut T) = self.0 };
    }
}

/// The generic call of a typed method: the object, the arguments given, the default
/// arguments, the error.
type CallFn = dyn Fn(*mut Object, &[&Variant], &[Variant], &mut CallError) -> Variant;
/// The `ptrcall` of a typed method: the object, the argument pointers, the return pointer.
type PtrcallFn = dyn Fn(*mut Object, *const *const c_void, *mut c_void);
/// The `validated_call` of a typed method: the object, the arguments (already of the right
/// types), the return value.
type ValidatedFn = dyn Fn(*mut Object, &[&Variant], &mut Variant);

/// `class MethodBind`, with what `MethodBindT<P...>` and its variants add.
pub struct MethodBind {
    method_id: i32,
    hint_flags: u32,
    name: String,
    instance_class: &'static str,
    default_arguments: Vec<Variant>,
    default_argument_count: i32,
    argument_count: i32,
    is_static: bool,
    is_const: bool,
    returns: bool,
    /// A variadic method (`MethodBindVarArgT` / `TR`).
    is_vararg: bool,
    /// `argument_types`: the return type, then each argument's.
    argument_types: Vec<u32>,
    /// `_gen_argument_type_info(-1 .. n)`.
    type_infos: Vec<PropertyInfo>,
    /// `get_argument_meta(-1 .. n)` (DEBUG_ENABLED).
    metas: Vec<u32>,
    /// `arg_names` (DEBUG_ENABLED).
    arg_names: Vec<String>,
    call_fn: Box<CallFn>,
    ptrcall_fn: Box<PtrcallFn>,
    validated_fn: Box<ValidatedFn>,
}

/// `MethodBind::MethodBind()`: `static int last_id = 0; method_id = last_id++;`.
static LAST_ID: AtomicI32 = AtomicI32::new(0);

/// The arguments of `call_with_variant_args*_dv` (binder_common.h:176): with DEBUG_ENABLED,
/// too many or too few is an error (`expected` = the number of arguments, defaults included);
/// the missing ones are the last default arguments. (Without DEBUG_ENABLED, too few reads
/// the default arguments out of range: `CRASH_BAD_INDEX`, as `Vector::operator[]`.)
fn fill_arguments<'a, const N: usize>(
    args: &[&'a Variant],
    defaults: &'a [Variant],
    r_error: &mut CallError,
) -> Option<[&'a Variant; N]> {
    let argcount = args.len() as i32;
    if DEBUG && args.len() > N {
        r_error.error = CallErrorKind::TooManyArguments;
        r_error.expected = N as i32;
        return None;
    }

    let missing = N as i32 - argcount;

    let dvs = defaults.len() as i32;
    if DEBUG && missing > dvs {
        r_error.error = CallErrorKind::TooFewArguments;
        r_error.expected = N as i32;
        return None;
    }

    Some(core::array::from_fn(|i| {
        let i = i as i32;
        if i < argcount {
            args[i as usize]
        } else {
            let k = i - argcount + (dvs - missing);
            if k < 0 || k >= dvs {
                gd_core::crash_bad_index!(k => "p_index", dvs => "size()");
            }
            &defaults[k as usize]
        }
    }))
}

/// `VariantCasterAndValidate<T>::cast` (variant_caster.h:162, DEBUG_ENABLED): an argument that
/// does not convert strictly, or an object of another class, sets the error; the converted
/// value is returned all the same.
fn cast_and_validate<A: ArgType>(args: &[&Variant], idx: usize, r_error: &mut CallError) -> A {
    let argtype = A::VARIANT_TYPE;
    let v = args[idx];
    if !VariantType::can_convert_strict(v.get_type(), argtype) || !A::check_class(v) {
        r_error.error = CallErrorKind::InvalidArgument;
        r_error.argument = idx as i32;
        r_error.expected = argtype as i32;
    }
    A::cast(v)
}

macro_rules! method_binds {
    ($n:expr, $no_ret:ident, $ret:ident, $static_ret:ident;
     [$($v:ident: $A:ident = $i:expr),*];
     [$($rv:ident: $rA:ident = $ri:expr),*]) => {
        impl MethodBind {
            /// `create_method_bind` of a method that returns nothing (`MethodBindT`, or
            /// `MethodBindTC` when `is_const`).
            #[allow(clippy::unused_unit, unused_variables)]
            pub fn $no_ret<T: GodotClass + 'static, $($A: ArgType + 'static),*>(
                method: fn(&T, $($A),*),
                is_const: bool,
            ) -> MethodBind {
                let call = move |object: *mut Object,
                                 args: &[&Variant],
                                 defaults: &[Variant],
                                 r_error: &mut CallError|
                      -> Variant {
                    let Some(a) = fill_arguments::<{ $n }>(args, defaults, r_error) else {
                        return Variant::new();
                    };
                    // SAFETY: the contract of `MethodBind::call` (an object of class `T`).
                    let this = unsafe { &*(object as *const T) };
                    r_error.error = CallErrorKind::CallOk;
                    if DEBUG {
                        // From the last argument to the first (see the module doc).
                        $(let $rv = cast_and_validate::<$rA>(&a, $ri, r_error);)*
                        method(this, $($v),*);
                    } else {
                        $(let $v = <$A>::cast(a[$i]);)*
                        method(this, $($v),*);
                    }
                    Variant::new()
                };
                let ptrcall = move |object: *mut Object,
                                    args: *const *const c_void,
                                    _ret: *mut c_void| {
                    // SAFETY: the contract of `MethodBind::ptrcall`.
                    let this = unsafe { &*(object as *const T) };
                    // SAFETY: argument `i` points to its encoded value (the same contract).
                    $(let $v = unsafe { <$A>::ptr_convert(*args.add($i)) };)*
                    method(this, $($v),*);
                };
                let validated = move |object: *mut Object, args: &[&Variant], _ret: &mut Variant| {
                    // SAFETY: the contract of `MethodBind::validated_call`.
                    let this = unsafe { &*(object as *const T) };
                    $(let $v = <$A>::cast(args[$i]);)*
                    method(this, $($v),*);
                };
                MethodBind::new(
                    T::CLASS.name,
                    $n,
                    false,
                    is_const,
                    vec![VariantType::Nil as u32, $($A::VARIANT_TYPE as u32),*],
                    vec![PropertyInfo::default(), $($A::class_info()),*],
                    vec![METADATA_NONE, $($A::METADATA),*],
                    Box::new(call),
                    Box::new(ptrcall),
                    Box::new(validated),
                )
            }

            /// `create_method_bind` of a method that returns a value (`MethodBindTR`, or
            /// `MethodBindTRC` when `is_const`).
            #[allow(unused_variables)]
            pub fn $ret<T: GodotClass + 'static, R: RetType + 'static, $($A: ArgType + 'static),*>(
                method: fn(&T, $($A),*) -> R,
                is_const: bool,
            ) -> MethodBind {
                let call = move |object: *mut Object,
                                 args: &[&Variant],
                                 defaults: &[Variant],
                                 r_error: &mut CallError|
                      -> Variant {
                    let Some(a) = fill_arguments::<{ $n }>(args, defaults, r_error) else {
                        return Variant::new();
                    };
                    // SAFETY: the contract of `MethodBind::call` (an object of class `T`).
                    let this = unsafe { &*(object as *const T) };
                    r_error.error = CallErrorKind::CallOk;
                    if DEBUG {
                        $(let $rv = cast_and_validate::<$rA>(&a, $ri, r_error);)*
                        method(this, $($v),*).into_variant()
                    } else {
                        $(let $v = <$A>::cast(a[$i]);)*
                        method(this, $($v),*).into_variant()
                    }
                };
                let ptrcall = move |object: *mut Object,
                                    args: *const *const c_void,
                                    ret: *mut c_void| {
                    // SAFETY: the contract of `MethodBind::ptrcall`.
                    let this = unsafe { &*(object as *const T) };
                    // SAFETY: argument `i` points to its encoded value (the same contract).
                    $(let $v = unsafe { <$A>::ptr_convert(*args.add($i)) };)*
                    // SAFETY: `ret` points to the encoded return type (the same contract).
                    unsafe { method(this, $($v),*).ptr_encode(ret) };
                };
                let validated = move |object: *mut Object, args: &[&Variant], ret: &mut Variant| {
                    // SAFETY: the contract of `MethodBind::validated_call`.
                    let this = unsafe { &*(object as *const T) };
                    $(let $v = <$A>::cast(args[$i]);)*
                    *ret = method(this, $($v),*).into_variant();
                };
                let mut mb = MethodBind::new(
                    T::CLASS.name,
                    $n,
                    true,
                    is_const,
                    vec![R::VARIANT_TYPE as u32, $($A::VARIANT_TYPE as u32),*],
                    vec![R::class_info(), $($A::class_info()),*],
                    vec![R::METADATA, $($A::METADATA),*],
                    Box::new(call),
                    Box::new(ptrcall),
                    Box::new(validated),
                );
                mb.returns = true;
                mb
            }

            /// `create_static_method_bind` of a function that returns a value
            /// (`MethodBindTRS`): no object (the one given is ignored), the `STATIC` flag.
            #[allow(unused_variables)]
            pub fn $static_ret<T: GodotClass + 'static, R: RetType + 'static, $($A: ArgType + 'static),*>(
                function: fn($($A),*) -> R,
            ) -> MethodBind {
                let call = move |_object: *mut Object,
                                 args: &[&Variant],
                                 defaults: &[Variant],
                                 r_error: &mut CallError|
                      -> Variant {
                    let Some(a) = fill_arguments::<{ $n }>(args, defaults, r_error) else {
                        return Variant::new();
                    };
                    r_error.error = CallErrorKind::CallOk;
                    if DEBUG {
                        $(let $rv = cast_and_validate::<$rA>(&a, $ri, r_error);)*
                        function($($v),*).into_variant()
                    } else {
                        $(let $v = <$A>::cast(a[$i]);)*
                        function($($v),*).into_variant()
                    }
                };
                let ptrcall = move |_object: *mut Object,
                                    args: *const *const c_void,
                                    ret: *mut c_void| {
                    // SAFETY: argument `i` points to its encoded value (the contract).
                    $(let $v = unsafe { <$A>::ptr_convert(*args.add($i)) };)*
                    // SAFETY: `ret` points to the encoded return type (the contract).
                    unsafe { function($($v),*).ptr_encode(ret) };
                };
                let validated = move |_object: *mut Object, args: &[&Variant], ret: &mut Variant| {
                    $(let $v = <$A>::cast(args[$i]);)*
                    *ret = function($($v),*).into_variant();
                };
                let mut mb = MethodBind::new(
                    T::CLASS.name,
                    $n,
                    true,
                    false,
                    vec![R::VARIANT_TYPE as u32, $($A::VARIANT_TYPE as u32),*],
                    vec![R::class_info(), $($A::class_info()),*],
                    vec![R::METADATA, $($A::METADATA),*],
                    Box::new(call),
                    Box::new(ptrcall),
                    Box::new(validated),
                );
                mb.returns = true;
                mb.is_static = true;
                mb
            }
        }
    };
}

method_binds!(0, bind0, bind0_r, bind_static0_r; []; []);
method_binds!(1, bind1, bind1_r, bind_static1_r; [a0: A0 = 0]; [a0: A0 = 0]);
method_binds!(2, bind2, bind2_r, bind_static2_r;
    [a0: A0 = 0, a1: A1 = 1];
    [a1: A1 = 1, a0: A0 = 0]);
method_binds!(3, bind3, bind3_r, bind_static3_r;
    [a0: A0 = 0, a1: A1 = 1, a2: A2 = 2];
    [a2: A2 = 2, a1: A1 = 1, a0: A0 = 0]);

impl MethodBind {
    /// `create_vararg_method_bind` (method_bind.h, `MethodBindVarArgT` / `TR`): the method
    /// takes the arguments as they come (no count, no conversion); its arguments are those of
    /// `info`; its return value is `ret` (None for a method that returns nothing; C++ takes it
    /// from `GetTypeInfo<R>`). `ptrcall` and `validated_call` are refused.
    pub fn vararg<T: GodotClass + 'static>(
        method: fn(&T, &[&Variant], &mut CallError) -> Variant,
        info: &MethodInfo,
        ret: Option<PropertyInfo>,
    ) -> MethodBind {
        let call = move |object: *mut Object,
                         args: &[&Variant],
                         _defaults: &[Variant],
                         r_error: &mut CallError|
              -> Variant {
            // SAFETY: the contract of `MethodBind::call` (an object of class `T`).
            let this = unsafe { &*(object as *const T) };
            method(this, args, r_error)
        };
        let returns = ret.is_some();
        let return_info = ret.unwrap_or_default();
        let mut argument_types = vec![return_info.type_];
        argument_types.extend(info.arguments.iter().map(|a| a.type_));
        let mut type_infos = vec![return_info];
        type_infos.extend(info.arguments.iter().cloned());
        let metas = vec![METADATA_NONE; info.arguments.len() + 1];
        let mut mb = MethodBind::new(
            T::CLASS.name,
            info.arguments.len() as i32,
            returns,
            false,
            argument_types,
            type_infos,
            metas,
            Box::new(call),
            Box::new(|_, _, _| {
                gd_core::err_fail_msg!("ptrcall can't be used with vararg methods. This is a bug.");
            }),
            Box::new(|_, _, _| {
                gd_core::err_fail_msg!(
                    "Validated call can't be used with vararg methods. This is a bug."
                );
            }),
        );
        if DEBUG {
            let names: Vec<String> = info.arguments.iter().map(|a| a.name.clone()).collect();
            mb.set_argument_names(&names);
        }
        mb.is_vararg = true;
        mb
    }
}

impl MethodBind {
    #[allow(clippy::too_many_arguments)]
    fn new(
        instance_class: &'static str,
        argument_count: i32,
        returns: bool,
        is_const: bool,
        argument_types: Vec<u32>,
        type_infos: Vec<PropertyInfo>,
        metas: Vec<u32>,
        call_fn: Box<CallFn>,
        ptrcall_fn: Box<PtrcallFn>,
        validated_fn: Box<ValidatedFn>,
    ) -> Self {
        MethodBind {
            method_id: LAST_ID.fetch_add(1, Ordering::Relaxed),
            hint_flags: METHOD_FLAGS_DEFAULT,
            name: String::new(),
            instance_class,
            default_arguments: Vec::new(),
            default_argument_count: 0,
            argument_count,
            is_static: false,
            is_const,
            returns,
            is_vararg: false,
            argument_types,
            type_infos,
            metas,
            arg_names: Vec::new(),
            call_fn,
            ptrcall_fn,
            validated_fn,
        }
    }

    pub fn get_default_arguments(&self) -> &[Variant] {
        &self.default_arguments
    }

    pub fn get_default_argument_count(&self) -> i32 {
        self.default_argument_count
    }

    /// `has_default_argument(p_arg)`.
    pub fn has_default_argument(&self, arg: i32) -> bool {
        let idx = arg - (self.argument_count - self.default_arguments.len() as i32);
        !(idx < 0 || idx >= self.default_arguments.len() as i32)
    }

    /// `get_default_argument(p_arg)`: NIL when the argument has none.
    pub fn get_default_argument(&self, arg: i32) -> Variant {
        let idx = arg - (self.argument_count - self.default_arguments.len() as i32);
        if idx < 0 || idx >= self.default_arguments.len() as i32 {
            Variant::new()
        } else {
            self.default_arguments[idx as usize].clone()
        }
    }

    /// `get_argument_type(p_argument)`: -1 is the return type.
    pub fn get_argument_type(&self, argument: i32) -> u32 {
        gd_core::err_fail_cond_v!(
            argument < -1 || argument >= self.argument_count
                => "p_argument < -1 || p_argument >= argument_count",
            VariantType::Nil as u32 => "Variant::NIL"
        );
        self.argument_types[(argument + 1) as usize]
    }

    /// `get_argument_info(p_argument)` (method_bind.cpp): in debug, an unnamed argument takes
    /// the name ClassDB gave it, else `_unnamed_arg<i>`.
    pub fn get_argument_info(&self, argument: i32) -> PropertyInfo {
        gd_core::err_fail_index_v!(
            argument => "p_argument",
            self.get_argument_count() => "get_argument_count()",
            PropertyInfo::default()
        );

        let mut info = self.type_infos[(argument + 1) as usize].clone();
        if DEBUG && info.name.is_empty() {
            info.name = if (argument as usize) < self.arg_names.len() {
                self.arg_names[argument as usize].clone()
            } else {
                &String::from("_unnamed_arg") + &itos(argument as i64)
            };
        }
        info
    }

    /// `get_return_info()`.
    pub fn get_return_info(&self) -> PropertyInfo {
        self.type_infos[0].clone()
    }

    /// `get_argument_meta(p_arg)` (DEBUG_ENABLED): -1 is the return value.
    pub fn get_argument_meta(&self, arg: i32) -> u32 {
        if arg >= -1 && arg < self.argument_count {
            self.metas[(arg + 1) as usize]
        } else {
            METADATA_NONE
        }
    }

    pub fn set_hint_flags(&mut self, hint: u32) {
        self.hint_flags = hint;
    }

    /// `get_hint_flags()`: the flags given, plus `CONST`, `VARARG`, `STATIC`.
    pub fn get_hint_flags(&self) -> u32 {
        self.hint_flags
            | if self.is_const { METHOD_FLAG_CONST } else { 0 }
            | if self.is_vararg() {
                METHOD_FLAG_VARARG
            } else {
                0
            }
            | if self.is_static {
                METHOD_FLAG_STATIC
            } else {
                0
            }
    }

    pub fn get_instance_class(&self) -> &'static str {
        self.instance_class
    }

    pub fn get_argument_count(&self) -> i32 {
        self.argument_count
    }

    pub fn get_name(&self) -> &String {
        &self.name
    }

    pub fn set_name(&mut self, name: &String) {
        self.name = name.clone();
    }

    pub fn get_method_id(&self) -> i32 {
        self.method_id
    }

    pub fn is_const(&self) -> bool {
        self.is_const
    }

    pub fn is_static(&self) -> bool {
        self.is_static
    }

    pub fn has_return(&self) -> bool {
        self.returns
    }

    pub fn is_vararg(&self) -> bool {
        self.is_vararg
    }

    /// `set_argument_names(p_names)` (DEBUG_ENABLED; set by ClassDB).
    pub fn set_argument_names(&mut self, names: &[String]) {
        self.arg_names = names.to_vec();
    }

    pub fn get_argument_names(&self) -> &[String] {
        &self.arg_names
    }

    /// `set_default_arguments(p_defargs)`.
    pub fn set_default_arguments(&mut self, defargs: &[Variant]) {
        self.default_arguments = defargs.to_vec();
        self.default_argument_count = self.default_arguments.len() as i32;
    }

    /// `get_hash()` (method_bind.cpp): the compatibility hash of its `MethodInfo`.
    pub fn get_hash(&self) -> u32 {
        let mi = MethodInfo {
            name: String::new(),
            return_val: self.get_return_info(),
            flags: self.get_hint_flags(),
            arguments: (0..self.get_argument_count())
                .map(|i| self.get_argument_info(i))
                .collect(),
            default_arguments: self.default_arguments.clone(),
        };
        mi.get_compatibility_hash()
    }

    /// `call(p_object, p_args, p_arg_count, r_error)`.
    ///
    /// # Safety
    /// `object` is a live object of the method's class (or a derived one), reached through its
    /// full pointer (`Object::as_ptr`) and borrowed for the call.
    pub unsafe fn call(
        &self,
        object: *mut Object,
        args: &[&Variant],
        r_error: &mut CallError,
    ) -> Variant {
        (self.call_fn)(object, args, &self.default_arguments, r_error)
    }

    /// `ptrcall(p_object, p_args, r_ret)`.
    ///
    /// # Safety
    /// As [`MethodBind::call`]; `args` holds one pointer per argument, to its value encoded as
    /// `PtrToArg` says; `ret` points to an initialized value of the encoded return type (or
    /// is unused when the method returns nothing).
    pub unsafe fn ptrcall(
        &self,
        object: *mut Object,
        args: *const *const c_void,
        ret: *mut c_void,
    ) {
        (self.ptrcall_fn)(object, args, ret)
    }

    /// `validated_call(p_object, p_args, r_ret)`: the caller (the script VM) checked the
    /// count and the types. (C++ reads each argument's value in place; here each argument
    /// is converted, which gives the same value for the right type and never reads a wrong
    /// one.)
    ///
    /// # Safety
    /// As [`MethodBind::call`]; one argument per parameter.
    pub unsafe fn validated_call(&self, object: *mut Object, args: &[&Variant], ret: &mut Variant) {
        (self.validated_fn)(object, args, ret)
    }
}

/// `gdextension_object_method_bind_ptrcall` (gdextension_interface.cpp:1350): what an extension
/// calls, with the method bind it got from `classdb_get_method_bind`.
///
/// # Safety
/// `p_method_bind` is a `MethodBind` that lives; the rest as [`MethodBind::ptrcall`].
pub unsafe extern "C" fn object_method_bind_ptrcall(
    p_method_bind: *const c_void,
    p_instance: *mut c_void,
    p_args: *const *const c_void,
    p_ret: *mut c_void,
) {
    // SAFETY: the contract.
    let mb = unsafe { &*(p_method_bind as *const MethodBind) };
    let o = p_instance as *mut Object;
    // SAFETY: the contract.
    unsafe { mb.ptrcall(o, p_args, p_ret) };
}
