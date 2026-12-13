//! Parity tests of the RefCounted / Ref<T> prototype (pilot of ADR-0008, step 3) against the
//! oracle port/oracle/standalone/core__object__ref_counted.cpp, which runs the real
//! ref_counted.cpp: the counters on random lifecycles, then Ref<T> on random operations.
//! As in the oracle, `predelete_handler` records which object `Ref::unref` asks `memdelete`
//! to destroy and refuses, so the object is kept and can be built again.

use core::ptr;
use gd_core::os::memory::memnew_result;
use gd_parity::stream::{Out, Rng};
use gd_pilot_object::ref_counted::{PilotRefCounted, Ref, RefCountCounters, RefCountedClass};
use std::cell::{Cell, RefCell};

const UNIT: &str = "core/object/ref_counted";
const POOL: usize = 10;

/// A class derived from `RefCounted` (its only member is the `RefCounted` part).
#[repr(C)]
struct TestRc {
    base: PilotRefCounted,
}

thread_local! {
    /// Address of this thread's pool (the handler has no context, as in C++).
    static BASE: Cell<usize> = const { Cell::new(0) };
    /// The memdelete requests since the last `put_all`, in order.
    static DELETED: RefCell<Vec<i64>> = const { RefCell::new(Vec::new()) };
    /// A Ref member of each object (empty unless a case sets it).
    static OWNED: RefCell<Vec<Ref<TestRc>>> = RefCell::new((0..POOL).map(|_| Ref::new()).collect());
}

fn index_of(p: *const TestRc) -> i64 {
    if p.is_null() {
        return -1;
    }
    ((p as usize - BASE.get()) / core::mem::size_of::<TestRc>()) as i64
}

impl memnew_result for TestRc {
    type class_name = Ref<TestRc>;
    fn _memnew_result(obj: *mut TestRc) -> Ref<TestRc> {
        // SAFETY: a new object of `memnew!`.
        unsafe { Ref::from_ptr(obj) }
    }
    fn _postinitialize_handler(_: &mut Ref<TestRc>) {}
    /// The oracle's `predelete_handler`: records the object, releases its Ref member (what
    /// the destructor would do next) and keeps the object.
    fn _predelete_handler(class: *mut TestRc) -> bool {
        let i = index_of(class);
        DELETED.with_borrow_mut(|d| d.push(i));
        // Taken out first: releasing it may destroy another object (a nested call).
        let member = OWNED.with_borrow_mut(|o| std::mem::take(&mut o[i as usize]));
        drop(member);
        false
    }
}

impl RefCountedClass for TestRc {
    fn counters(&self) -> &RefCountCounters {
        self.base.counters()
    }
    unsafe fn memdelete(this: *mut Self) {
        // SAFETY: the contract: a buffer of the pool, released through gd-core's memdelete.
        unsafe { gd_core::os::memory::memdelete(this) };
    }
}

/// The oracle's buffers: stable addresses, only reached through raw pointers.
struct Pool {
    base: *mut TestRc,
}

impl Pool {
    fn new() -> Self {
        // The oracle's buffers start zero-filled (counts 0).
        let v: Vec<TestRc> = (0..POOL)
            .map(|_| TestRc {
                base: PilotRefCounted::zeroed(),
            })
            .collect();
        let base = Box::into_raw(v.into_boxed_slice()) as *mut TestRc;
        BASE.set(base as usize);
        Pool { base }
    }

    fn rc(&self, i: usize) -> *mut TestRc {
        // SAFETY: `i < POOL`.
        unsafe { self.base.add(i) }
    }

    fn r(&self, i: usize) -> &PilotRefCounted {
        // SAFETY: a live element of the pool.
        unsafe { &(*self.rc(i)).base }
    }

    /// The work of `RefCounted::RefCounted()` on the buffer (no `Ref` holds it).
    fn build(&self, i: usize) {
        // SAFETY: a live element, overwritten whole (no drop glue).
        unsafe {
            ptr::write(
                self.rc(i),
                TestRc {
                    base: PilotRefCounted::new(),
                },
            )
        };
    }
}

impl Drop for Pool {
    fn drop(&mut self) {
        // SAFETY: the boxed slice of `new`, no longer referenced.
        unsafe {
            drop(Box::from_raw(ptr::slice_from_raw_parts_mut(
                self.base, POOL,
            )))
        };
    }
}

/// Every object: reference count, refcount_init, is_referenced; then the memdelete
/// requests since the last call, then -2.
fn put_all(o: &mut Out, pool: &Pool) {
    for i in 0..POOL {
        let r = pool.r(i);
        o.put(r.get_reference_count() as u64);
        o.put(r.debug_refcount_init() as u64);
        o.put(r.is_referenced());
    }
    let deleted = DELETED.with_borrow_mut(std::mem::take);
    for d in deleted {
        o.put(d);
    }
    o.put(-2i64);
}

/// `refs[a]` and `refs[b]` (`a != b`), the first mutable.
fn pair(refs: &mut [Ref<TestRc>], a: usize, b: usize) -> (&mut Ref<TestRc>, &mut Ref<TestRc>) {
    assert_ne!(a, b);
    if a < b {
        let (l, r) = refs.split_at_mut(b);
        (&mut l[a], &mut r[0])
    } else {
        let (l, r) = refs.split_at_mut(a);
        (&mut r[0], &mut l[b])
    }
}

#[test]
fn counters_match_cpp() {
    let pool = Pool::new();
    let mut o = Out::new(UNIT);
    let mut alive = [false; POOL];
    let mut r = Rng(3031);
    for s in 0..4000 {
        o.row(&s);
        let i = (r.next() % POOL as u64) as usize;
        if !alive[i] && r.next().is_multiple_of(3) && pool.r(i).get_reference_count() == 0 {
            // A dead object (count 0): reference() and init_ref() fail and change nothing.
            let rc = pool.r(i);
            if r.next().is_multiple_of(2) {
                o.put(5u64);
                o.put(i as i64);
                o.put(rc.reference());
            } else {
                o.put(6u64);
                o.put(i as i64);
                o.put(rc.init_ref());
            }
        } else if !alive[i] {
            pool.build(i);
            alive[i] = true;
            o.put(0u64);
            o.put(i as i64);
        } else {
            let k = r.next() % 4;
            o.put(1 + k);
            o.put(i as i64);
            let rc = pool.r(i);
            match k {
                0 => o.put(rc.init_ref()),
                1 => o.put(rc.reference()),
                2 => {
                    let die = rc.unreference();
                    o.put(die);
                    if die {
                        alive[i] = false;
                    }
                }
                _ => rc.deinit_ref(),
            }
        }
        let rc = pool.r(i);
        o.put(rc.get_reference_count() as u64);
        o.put(rc.debug_refcount_init() as u64);
        o.put(rc.is_referenced());
    }
    o.check("counters", 0);
}

#[test]
fn refs_match_cpp() {
    let pool = Pool::new();
    DELETED.with_borrow_mut(Vec::clear);
    let mut o = Out::new(UNIT);
    for i in 0..POOL {
        pool.build(i);
    }
    let mut fresh = [true; POOL]; // built, never given to a Ref
    let mut dead = [false; POOL];
    const NREFS: usize = 6;
    let mut refs: [Ref<TestRc>; NREFS] = Default::default();
    let mut r = Rng(4049);
    for s in 0..6000 {
        o.row(&s);
        let k = r.next() % 8;
        let a = (r.next() % NREFS as u64) as usize;
        let b = (r.next() % NREFS as u64) as usize;
        o.put(k);
        o.put(a as i64);
        o.put(b as i64);
        match k {
            0 => {
                // Ref = new object (operator=(T *): init_ref)
                let i = (r.next() % POOL as u64) as usize;
                if dead[i] {
                    pool.build(i);
                    dead[i] = false;
                    fresh[i] = true;
                }
                if !fresh[i] {
                    o.put(-3i64);
                } else {
                    fresh[i] = false;
                    o.put(i as i64);
                    // SAFETY: a live object that only Refs release.
                    unsafe { refs[a].assign_ptr(pool.rc(i)) };
                }
            }
            1 => {
                // copy assignment (a self-assignment changes nothing)
                if a != b {
                    let (x, y) = pair(&mut refs, a, b);
                    x.assign(y);
                }
            }
            2 => {
                // move assignment (a self-assignment changes nothing)
                if a != b {
                    let (x, y) = pair(&mut refs, a, b);
                    x.assign_move(y);
                }
            }
            3 => refs[a].unref(),
            4 => {
                // a temporary copy
                let t = refs[b].clone();
                o.put(index_of(t.ptr()));
            }
            5 => {
                // the raw pointer of a referenced object (init_ref on it again)
                let p = refs[b].ptr();
                // SAFETY: null or an object a Ref keeps alive.
                unsafe { refs[a].assign_ptr(p) };
            }
            6 => {
                // copy construction, then move construction into refs[a]
                let mut t = refs[b].clone();
                let m = Ref::take(&mut t);
                o.put(t.is_null());
                refs[a].assign(&m);
                drop(m);
                drop(t);
            }
            _ => {
                // comparisons
                o.put(refs[a] == refs[b]);
                o.put(refs[a] != refs[b]);
                o.put(refs[a] < refs[b]);
                o.put(refs[a].is_valid());
                o.put(refs[a].eq_ptr(refs[b].ptr()));
            }
        }
        DELETED.with_borrow(|d| {
            for &i in d {
                dead[i as usize] = true;
            }
        });
        for rf in &refs {
            o.put(index_of(rf.ptr()));
        }
        put_all(&mut o, &pool);
    }
    for rf in &mut refs {
        rf.unref();
    }
    put_all(&mut o, &pool);
    o.check("refs", 0);
}

#[test]
fn refs_order_matches_cpp() {
    // The order of ref_pointer: the new object is taken before the old one is released.
    // X (0) holds, as a member, the last Ref to Y (1); r0 holds X; r0 = Y (a raw pointer):
    // Y survives the destruction of X, which releases its member.
    let pool = Pool::new();
    let mut o = Out::new(UNIT);
    for i in 0..POOL {
        pool.build(i);
    }
    DELETED.with_borrow_mut(Vec::clear);
    // SAFETY: live objects that only Refs release.
    let mut r0 = unsafe { Ref::from_ptr(pool.rc(0)) };
    // SAFETY: the same.
    let member = unsafe { Ref::from_ptr(pool.rc(1)) };
    OWNED.with_borrow_mut(|own| own[0] = member);
    put_all(&mut o, &pool);
    // SAFETY: the same.
    unsafe { r0.assign_ptr(pool.rc(1)) };
    o.put(index_of(r0.ptr()));
    put_all(&mut o, &pool);
    r0.unref();
    put_all(&mut o, &pool);
    o.check("refs_order", 0);
}

/// An object of gd-core's `memnew!` really destroyed (dropped, then freed by `memdelete`) by
/// its last `Ref`, with a `predelete_handler` that accepts.
#[test]
fn memnew_ref_lifecycle() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static DROPS: AtomicUsize = AtomicUsize::new(0);

    #[repr(C)]
    struct Counted {
        base: PilotRefCounted,
    }
    impl Drop for Counted {
        fn drop(&mut self) {
            DROPS.fetch_add(1, Ordering::Relaxed);
        }
    }
    impl memnew_result for Counted {
        type class_name = Ref<Counted>;
        fn _memnew_result(obj: *mut Counted) -> Ref<Counted> {
            // SAFETY: a new object of `memnew!`.
            unsafe { Ref::from_ptr(obj) }
        }
        fn _postinitialize_handler(_: &mut Ref<Counted>) {}
        fn _predelete_handler(_: *mut Counted) -> bool {
            true
        }
    }
    impl RefCountedClass for Counted {
        fn counters(&self) -> &RefCountCounters {
            self.base.counters()
        }
        unsafe fn memdelete(this: *mut Self) {
            // SAFETY: the contract: an object of `memnew!`.
            unsafe { gd_core::os::memory::memdelete(this) };
        }
    }

    // `memnew(T)` of a RefCounted class gives a `Ref<T>`: the first Ref leaves the count at 1.
    let a: Ref<Counted> = gd_core::memnew!(Counted {
        base: PilotRefCounted::new()
    });
    // SAFETY: `a` keeps the object alive.
    let rc = unsafe { &(*a.ptr()).base };
    assert_eq!(rc.get_reference_count(), 1);
    assert!(rc.is_referenced());
    let b = a.clone();
    assert_eq!(rc.get_reference_count(), 2);
    drop(a);
    assert_eq!(rc.get_reference_count(), 1);
    assert_eq!(DROPS.load(Ordering::Relaxed), 0);
    drop(b); // the last Ref: memdelete
    assert_eq!(DROPS.load(Ordering::Relaxed), 1);
}

/// Step 6: `Ref<T>` of the `RefCounted` class built on `Object`: the first `Ref` takes the
/// object with `init_ref`, the last one deletes it through its class table (`memdelete_object`,
/// PREDELETE, destructors) and it leaves ObjectDB.
#[test]
fn ref_of_the_ref_counted_class() {
    use gd_pilot_object::object::{OBJECT_DB, Object, memnew_object};
    use gd_pilot_object::ref_counted::RefCounted;
    let p = memnew_object::<RefCounted>();
    // SAFETY: a live object.
    let id = unsafe { (*p).as_object().get_instance_id() };
    // SAFETY: a live object of memnew_object, released only by Refs.
    let a = unsafe { Ref::from_ptr(p) };
    // SAFETY: `a` keeps it alive.
    let count = || unsafe { (*p).counters().get_reference_count() };
    assert_eq!(count(), 1);
    let b = a.clone();
    assert_eq!(count(), 2);
    drop(a);
    assert_eq!(count(), 1);
    assert_eq!(OBJECT_DB.get_instance(id), p as *mut Object);
    drop(b);
    assert!(OBJECT_DB.get_instance(id).is_null());
}
