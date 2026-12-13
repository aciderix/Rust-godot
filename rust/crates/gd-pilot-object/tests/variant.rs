//! Parity tests of the Variant prototype (pilot of ADR-0008, step 4): its layout against the
//! measurements of step 1 (core__variant__variant{,.double}.cpp), and Variants of NIL, BOOL,
//! INT, FLOAT, STRING and OBJECT against the oracle core__variant__variant.objects.cpp, which
//! runs the real variant.cpp with the real ObjectDB and RefCounted counters: construction,
//! copy, assignment (same and other type), move, destruction, reference counts, and the
//! detection of a freed object. As in the oracle, a RefCounted object keeps one extra
//! reference (its death is tested below, outside the oracle), and freeing a plain object is
//! the destructor's work on ObjectDB.

use core::mem::MaybeUninit;
use core::ptr;
use gd_core::core_globals::CoreGlobals;
use gd_core::error::error_macros::{ErrorHandlerList, ErrorHandlerType, add_error_handler};
use gd_core::string::ustring::String as GString;
use gd_parity::stream::{Out, Rng};
use gd_parity::{as_bool, as_int, as_list, golden};
use gd_pilot_object::object::{
    ClassInfo, GodotClass, NOTIFICATION_PREDELETE, OBJECT_DB, Object, memdelete_object,
    memnew_object,
};
use gd_pilot_object::object_db::ANCESTRAL_CLASS_REF_COUNTED;
use gd_pilot_object::ref_counted::{REF_COUNTED_CLASS, RefCounted};
use gd_pilot_object::variant::{ObjData, VARIANT_MAX, Variant, VariantType};
use std::ffi::CStr;
use std::sync::Mutex;
use std::sync::atomic::{AtomicI64, AtomicPtr, Ordering::Relaxed};

const UNIT: &str = "core/variant/variant";
/// The precision of gd-core's build (`real_t`).
const REAL: &str = if core::mem::size_of::<gd_core::math::math_defs::real_t>() == 8 {
    "_f64"
} else {
    "_f32"
};

/// The tests share the engine's ObjectDB (see tests/object.rs).
static SERIAL: Mutex<()> = Mutex::new(());

fn serial() -> std::sync::MutexGuard<'static, ()> {
    SERIAL.lock().unwrap_or_else(|e| e.into_inner())
}

// --- errors -------------------------------------------------------------------------------

static ERRORS: Mutex<Vec<(std::thread::ThreadId, String)>> = Mutex::new(Vec::new());

fn handler(
    _ud: *mut std::ffi::c_void,
    function: &str,
    _file: &str,
    _line: i32,
    error: &str,
    message: &str,
    ed: bool,
    t: ErrorHandlerType,
) {
    let rec = format!("{function}|{error}|{message}|{ed}|{}", t as i64);
    ERRORS
        .lock()
        .unwrap()
        .push((std::thread::current().id(), rec));
}

fn install() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        CoreGlobals::print_ready.store(true, std::sync::atomic::Ordering::Relaxed);
        let h = Box::leak(Box::new(ErrorHandlerList {
            errfunc: Some(handler),
            ..Default::default()
        }));
        // SAFETY: the handler entry is leaked, so it outlives its registration.
        unsafe { add_error_handler(h) };
    });
}

fn take_errors() -> Vec<String> {
    let me = std::thread::current().id();
    let mut log = ERRORS.lock().unwrap();
    let (mine, rest): (Vec<_>, Vec<_>) = log.drain(..).partition(|(t, _)| *t == me);
    *log = rest;
    mine.into_iter().map(|(_, e)| e).collect()
}

// --- layout ---------------------------------------------------------------------------------

#[test]
fn layout_matches_cpp() {
    let g = golden(UNIT, &format!("layout{REAL}"));
    let v: Vec<i64> = as_list(&g["value"])
        .iter()
        .map(|x| {
            if x["t"] == "bool" {
                as_bool(x) as i64
            } else {
                as_int(x)
            }
        })
        .collect();
    assert_eq!(
        core::mem::size_of::<Variant>() as i64,
        v[0],
        "sizeof(Variant)"
    );
    assert_eq!(
        core::mem::align_of::<Variant>() as i64,
        v[1],
        "alignof(Variant)"
    );
    assert_eq!(0, v[2], "offsetof(Variant, type)");
    assert_eq!(
        core::mem::size_of::<VariantType>() as i64,
        v[3],
        "sizeof(Type)"
    );
    assert_eq!(0, v[4], "Type is unsigned");
    assert_eq!(
        Variant::debug_data_offset() as i64,
        v[5],
        "offsetof(Variant, _data)"
    );
    assert_eq!(
        (core::mem::size_of::<Variant>() - Variant::debug_data_offset()) as i64,
        v[6],
        "sizeof(_data)"
    );
    assert_eq!(
        core::mem::size_of::<ObjData>() as i64,
        v[7],
        "sizeof(ObjData)"
    );
    assert_eq!(core::mem::offset_of!(ObjData, id) as i64, v[8]);
    assert_eq!(core::mem::offset_of!(ObjData, obj) as i64, v[9]);
    assert_eq!(VARIANT_MAX as i64, v[10]);
    assert_eq!(VariantType::Nil as i64, v[11]);
    assert_eq!(VariantType::Bool as i64, v[12]);
    assert_eq!(VariantType::Int as i64, v[13]);
    assert_eq!(VariantType::Float as i64, v[14]);
    assert_eq!(VariantType::String as i64, v[15]);
    assert_eq!(VariantType::Object as i64, v[16]);
}

// --- the oracle's objects -------------------------------------------------------------------

const POOL: usize = 8;

/// The oracle's buffers: objects 0-3 plain, 4-7 RefCounted; stable addresses.
struct Pool {
    base: *mut MaybeUninit<RefCounted>,
}

impl Pool {
    fn new() -> Self {
        let v: Vec<MaybeUninit<RefCounted>> = (0..POOL).map(|_| MaybeUninit::zeroed()).collect();
        Pool {
            base: Box::into_raw(v.into_boxed_slice()) as *mut MaybeUninit<RefCounted>,
        }
    }

    fn obj(&self, i: usize) -> *mut Object {
        // SAFETY: `i < POOL`.
        unsafe { self.base.add(i) as *mut Object }
    }

    fn rc(&self, i: usize) -> &RefCounted {
        // SAFETY: a built RefCounted (indices 4-7 once built).
        unsafe { &*(self.base.add(i) as *const RefCounted) }
    }

    fn index_of(&self, p: *const Object) -> i64 {
        if p.is_null() {
            return -1;
        }
        ((p as usize - self.base as usize) / core::mem::size_of::<RefCounted>()) as i64
    }

    /// The constructors' work, with the anchoring reference of a RefCounted object.
    fn build(&self, i: usize) {
        if i >= 4 {
            // SAFETY: storage for a RefCounted, not built.
            unsafe { RefCounted::construct(self.obj(i).cast()) };
            self.rc(i).counters().init_ref(); // the anchor
        } else {
            // SAFETY: storage for an Object, not built.
            unsafe { Object::construct_object(self.obj(i), false) };
        }
    }

    /// The destructor's work on ObjectDB (plain objects).
    fn free_plain(&self, i: usize) {
        // SAFETY: a built plain object; its memory stays.
        unsafe { Object::destruct(self.obj(i)) };
    }
}

impl Drop for Pool {
    fn drop(&mut self) {
        // SAFETY: the boxed slice of `new` (MaybeUninit: nothing dropped).
        unsafe {
            drop(Box::from_raw(ptr::slice_from_raw_parts_mut(
                self.base, POOL,
            )))
        };
    }
}

const STRS: [&CStr; 4] = [c"", c"a", c"hello", c"Godot"];

fn put_variant(o: &mut Out, v: &Variant, pool: &Pool) {
    o.put(v.get_type() as i64);
    match v.get_type() {
        VariantType::Bool => o.put(v.debug_bool()),
        VariantType::Int => o.put(v.debug_int()),
        VariantType::Float => o.put(v.debug_float()),
        // (The step-4 oracle makes no StringName; the stand-in is put as a String.)
        VariantType::String | VariantType::StringName => {
            let s = v.debug_string();
            o.put(s.size() as i64);
            for &c in s.get_data_slice().iter().take(s.size().max(0) as usize) {
                o.put(c as u64);
            }
        }
        VariantType::Object => {
            let mut freed = false;
            let p = v.get_validated_object_with_check(&mut freed);
            o.put(pool.index_of(p));
            o.put(freed);
            o.put(pool.index_of(v.get_validated_object()));
            let d = v.debug_obj();
            o.put(d.id.is_valid());
            o.put(d.id.is_ref_counted());
        }
        VariantType::Nil => {}
    }
}

fn make(r: &mut Rng, live: &mut [bool; POOL], pool: &Pool) -> Variant {
    match r.next() % 6 {
        0 => Variant::new(),
        1 => Variant::from_bool(r.next().is_multiple_of(2)),
        2 => Variant::from_i64((r.next() % 2000) as i64 - 1000),
        3 => Variant::from_f64(((r.next() % 2000) as i64) as f64 / 8.0 - 100.0),
        4 => Variant::from_string(&GString::from(STRS[(r.next() % 4) as usize])),
        _ => {
            let i = (r.next() % (POOL as u64 + 1)) as usize;
            if i == POOL {
                // SAFETY: null.
                return unsafe { Variant::from_object(ptr::null()) };
            }
            if !live[i] {
                pool.build(i);
                live[i] = true;
            }
            // SAFETY: a live object of the pool.
            unsafe { Variant::from_object(pool.obj(i)) }
        }
    }
}

/// `vars[a]` and `vars[b]` (`a != b`), the first mutable.
fn pair(vars: &mut [Variant], a: usize, b: usize) -> (&mut Variant, &Variant) {
    assert_ne!(a, b);
    if a < b {
        let (l, r) = vars.split_at_mut(b);
        (&mut l[a], &r[0])
    } else {
        let (l, r) = vars.split_at_mut(a);
        (&mut r[0], &l[b])
    }
}

#[test]
fn variants_match_cpp() {
    let _serial = serial();
    install();
    let _ = take_errors();
    let pool = Pool::new();
    let mut o = Out::new(UNIT);
    let mut live = [false; POOL];
    const NV: usize = 6;
    let mut vars: [Variant; NV] = Default::default();
    let mut r = Rng(5051);
    for s in 0..6000 {
        o.row(&s);
        let k = r.next() % 6;
        let a = (r.next() % NV as u64) as usize;
        let b = (r.next() % NV as u64) as usize;
        o.put(k);
        o.put(a as i64);
        o.put(b as i64);
        match k {
            // A new value: built, then the old one cleared (C++ operator=(Variant &&)).
            0 => vars[a] = make(&mut r, &mut live, &pool),
            // Copy assignment (a self-assignment changes nothing).
            1 => {
                if a != b {
                    let (x, y) = pair(&mut vars, a, b);
                    x.assign(y);
                }
            }
            // Copy construction of a temporary.
            2 => {
                let t = vars[b].clone();
                put_variant(&mut o, &t, &pool);
            }
            3 => vars[a] = Variant::new(),
            // Free a plain object (its Variants keep the stale id).
            4 => {
                let i = (r.next() % 4) as usize;
                if live[i] {
                    pool.free_plain(i);
                    live[i] = false;
                    o.put(i as i64);
                } else {
                    o.put(-1i64);
                }
            }
            _ => put_variant(&mut o, &vars[a], &pool),
        }
        for i in 4..POOL {
            o.put(if live[i] {
                pool.rc(i).counters().get_reference_count() as i64
            } else {
                -1
            });
        }
    }
    for v in &mut vars {
        *v = Variant::new();
    }
    for i in 4..POOL {
        o.put(if live[i] {
            pool.rc(i).counters().get_reference_count() as i64
        } else {
            -1
        });
    }
    o.check("variants", take_errors().len());
}

/// Outside the oracle: a RefCounted object held only by Variants is destroyed by the last of
/// them (ObjData::unref -> memdelete), and leaves ObjectDB.
#[test]
fn last_variant_destroys_a_ref_counted_object() {
    let _serial = serial();
    let p = memnew_object::<RefCounted>();
    // SAFETY: a live object.
    let (id, rc) = unsafe { ((*p).as_object().get_instance_id(), &*p) };
    assert_eq!(rc.counters().get_reference_count(), 1);
    // SAFETY: a live object of memnew_object.
    let a = unsafe { Variant::from_object(p as *const Object) };
    assert_eq!(rc.counters().get_reference_count(), 1); // init_ref: the first holder
    let b = a.clone();
    assert_eq!(rc.counters().get_reference_count(), 2);
    drop(a);
    assert_eq!(rc.counters().get_reference_count(), 1);
    assert_eq!(b.get_validated_object(), p as *mut Object);
    drop(b); // the last holder
    assert!(OBJECT_DB.get_instance(id).is_null());
}

/// Outside the oracle: `Variant(const Object *)` of a RefCounted object whose count is 0
/// (dying) holds no object (init_ref fails).
#[test]
fn variant_of_a_dying_object_holds_nothing() {
    let _serial = serial();
    let p = memnew_object::<RefCounted>();
    // SAFETY: a live object.
    let rc = unsafe { &*p };
    assert!(rc.counters().unreference()); // count 0: dying (not destroyed here)
    // SAFETY: still allocated and registered.
    let v = unsafe { Variant::from_object(p as *const Object) };
    assert_eq!(v.get_type(), VariantType::Object);
    assert!(v.get_validated_object().is_null());
    assert!(!v.debug_obj().id.is_valid());
    drop(v);
    // SAFETY: a live object of memnew_object, released by nothing else.
    unsafe { memdelete_object(p as *mut Object) };
}

/// Outside the oracle: `clear()` releases what the Variant holds and makes it NIL.
#[test]
fn clear_releases_and_makes_nil() {
    let _serial = serial();
    let p = memnew_object::<RefCounted>();
    // SAFETY: a live object.
    let rc = unsafe { &*p };
    // SAFETY: a live object of memnew_object.
    let mut v = unsafe { Variant::from_object(p as *const Object) };
    let keep = v.clone();
    assert_eq!(rc.counters().get_reference_count(), 2);
    v.clear();
    assert_eq!(v.get_type(), VariantType::Nil);
    assert_eq!(rc.counters().get_reference_count(), 1);
    let mut s = Variant::from_string(&GString::from(c"text"));
    s.clear();
    assert_eq!(s.get_type(), VariantType::Nil);
    drop(keep); // the last holder destroys the object
}

// --- the order of ObjData::ref --------------------------------------------------------------

/// A RefCounted class whose `NOTIFICATION_PREDELETE` records the reference count of the
/// object in `WATCHED`: what `ObjData::ref` has already done to the new object when the old
/// one dies.
#[repr(C)]
struct Watcher {
    base: RefCounted,
}

static WATCHED: AtomicPtr<RefCounted> = AtomicPtr::new(ptr::null_mut());
static SEEN: AtomicI64 = AtomicI64::new(-1);

static WATCHER_CLASS: ClassInfo = ClassInfo {
    name: "Watcher",
    parent: Some(&REF_COUNTED_CLASS),
    ancestral_class: ANCESTRAL_CLASS_REF_COUNTED,
    notification: Some(watcher_notification),
    destruct: watcher_destruct,
};

unsafe fn watcher_notification(_this: &Object, what: i32) {
    if what == NOTIFICATION_PREDELETE {
        // SAFETY: the watched object outlives the watcher (the test's order).
        let watched = unsafe { &*WATCHED.load(Relaxed) };
        SEEN.store(watched.counters().get_reference_count() as i64, Relaxed);
    }
}

unsafe fn watcher_destruct(this: *mut Object) {
    // SAFETY: a `Watcher` whose derived parts are destroyed.
    unsafe {
        (*this).set_class(&WATCHER_CLASS);
        RefCounted::destruct(this);
    }
}

// SAFETY: `#[repr(C)]`, parent first; construct / destruct follow the contract.
unsafe impl GodotClass for Watcher {
    const CLASS: &'static ClassInfo = &WATCHER_CLASS;

    unsafe fn construct(this: *mut Self) {
        // SAFETY: storage for a `Watcher` (the contract).
        unsafe {
            RefCounted::construct(this.cast());
            (*(this as *mut Object)).set_class(&WATCHER_CLASS);
        }
    }
}

/// Outside the oracle: `ObjData::ref` (variant.cpp:1102, as `Ref::ref`) takes the new object
/// before it releases the old one, so when the old object dies (its last holder was the
/// assigned Variant), the new one is already referenced by it.
#[test]
fn assignment_takes_the_new_object_before_releasing_the_old() {
    let _serial = serial();
    let new = memnew_object::<RefCounted>();
    let old = memnew_object::<Watcher>();
    WATCHED.store(new, Relaxed);
    SEEN.store(-1, Relaxed);
    // SAFETY: live objects of memnew_object.
    let (w, mut v) = unsafe {
        (
            Variant::from_object(new as *const Object),
            Variant::from_object(old as *const Object),
        )
    };
    v.assign(&w); // OBJECT to OBJECT: ObjData::ref; `old` dies
    assert_eq!(SEEN.load(Relaxed), 2, "referenced by `w`, then by `v`");
    // SAFETY: a live object (held by `w` and `v`).
    assert_eq!(unsafe { &*new }.counters().get_reference_count(), 2);
    drop(v);
    drop(w); // the last holder destroys `new`
    WATCHED.store(ptr::null_mut(), Relaxed);
}
