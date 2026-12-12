//! Parity tests of the ObjectDB prototype (pilot of ADR-0008, step 2) against the oracle
//! port/oracle/standalone/core__object__object{,.release}.cpp (cases in
//! core__object__object_cases.h), which runs the real ObjectDB of object.cpp. Without
//! `debug-features` the `release_*` goldens apply. Plus a multithreaded stress test of the
//! invariants (no golden: thread scheduling is not reproducible).

use gd_core::core_globals::CoreGlobals;
use gd_core::error::error_macros::{ErrorHandlerList, ErrorHandlerType, add_error_handler};
use gd_core::object::object_id::ObjectID;
use gd_parity::stream::{Out, Rng};
use gd_parity::{Value, as_bool, as_int, as_list, as_string, golden};
use gd_pilot_object::object_db::{
    ANCESTRAL_CLASS_REF_COUNTED, OBJECTDB_SLOT_MAX_COUNT_BITS, OBJECTDB_SLOT_MAX_COUNT_MASK,
    OBJECTDB_VALIDATOR_MASK, ObjectDb, PilotObject,
};
use std::sync::Mutex;

const UNIT: &str = "core/object/object";
/// Prefix of the goldens: the debug build checks remove_instance.
const PREFIX: &str = if cfg!(feature = "debug-features") {
    ""
} else {
    "release_"
};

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

/// This thread's errors since the last call.
fn take_errors() -> Vec<String> {
    let me = std::thread::current().id();
    let mut log = ERRORS.lock().unwrap();
    let (mine, rest): (Vec<_>, Vec<_>) = log.drain(..).partition(|(t, _)| *t == me);
    *log = rest;
    mine.into_iter().map(|(_, e)| e).collect()
}

/// `[function, error, message, editor_notify, type]` records of a golden.
fn recs_of(v: &Value) -> Vec<String> {
    as_list(v)
        .iter()
        .map(|c| {
            let c = as_list(c);
            format!(
                "{}|{}|{}|{}|{}",
                as_string(&c[0]),
                as_string(&c[1]),
                as_string(&c[2]),
                as_bool(&c[3]),
                as_int(&c[4])
            )
        })
        .collect()
}

// --- the oracle's objects -----------------------------------------------------------------

/// `ObjectDb::add_instance` on an object of the test, alive for the call.
fn add_instance(db: &ObjectDb, object: *mut PilotObject) -> ObjectID {
    // SAFETY: every object of these tests outlives its calls to the database.
    unsafe { db.add_instance(object) }
}

/// `ObjectDb::remove_instance` on an object of the test, alive for the call.
fn remove_instance(db: &ObjectDb, object: *mut PilotObject) {
    // SAFETY: every object of these tests outlives its calls to the database.
    unsafe { db.remove_instance(object) }
}

const POOL: usize = 48;

/// The oracle's pool of objects: stable addresses for the database.
struct Pool {
    objs: Vec<PilotObject>,
}

impl Pool {
    fn new() -> Self {
        Pool {
            objs: (0..POOL).map(|_| PilotObject::default()).collect(),
        }
    }

    fn obj(&mut self, index: usize) -> *mut PilotObject {
        &mut self.objs[index]
    }

    fn index_of(&self, p: *mut PilotObject) -> i64 {
        if p.is_null() {
            return -1;
        }
        let base = self.objs.as_ptr() as usize;
        ((p as usize - base) / core::mem::size_of::<PilotObject>()) as i64
    }

    /// What `Object::_construct_object` does around `ObjectDB::add_instance`.
    fn add(&mut self, db: &ObjectDb, index: usize, ref_counted: bool) -> ObjectID {
        let o = self.obj(index);
        self.objs[index].ancestry = if ref_counted {
            ANCESTRAL_CLASS_REF_COUNTED
        } else {
            0
        };
        let id = add_instance(db, o);
        self.objs[index].instance_id = id;
        id
    }

    /// What `Object::detach_from_objectdb` does.
    fn remove(&mut self, db: &ObjectDb, index: usize) {
        let o = self.obj(index);
        remove_instance(db, o);
        self.objs[index].instance_id = ObjectID::new();
    }
}

/// `ObjectDB::debug_objects`: the index of every object it visits (slot order), then -2.
fn put_debug_objects(o: &mut Out, db: &ObjectDb, pool: &Pool) {
    db.debug_objects(|p| o.put(pool.index_of(p)));
    o.put(-2i64);
}

fn put_state(o: &mut Out, db: &ObjectDb) {
    o.put(db.debug_slot_count() as u64);
    o.put(db.debug_slot_max() as u64);
    o.put(db.debug_validator_counter());
}

fn id_u64(id: ObjectID) -> u64 {
    id.into()
}

#[test]
fn objectdb_matches_cpp() {
    install();
    let _ = take_errors();
    let db = &ObjectDb::new();
    let mut pool = Pool::new();

    // A fresh ObjectDB has no slot: even ObjectID() is out of range.
    {
        let mut o = Out::new(UNIT);
        let got = db.get_instance(ObjectID::new());
        o.put(pool.index_of(got));
        put_state(&mut o, db);
        let errors = take_errors();
        o.check(&format!("{PREFIX}objectdb_fresh"), errors.len());
        let g = golden(UNIT, &format!("{PREFIX}objectdb_fresh_errors"));
        assert_eq!(errors, recs_of(&g["value"]));
    }

    // Random creations, destructions and lookups (valid or stale ids).
    {
        let mut o = Out::new(UNIT);
        let mut free_objs: Vec<usize> = (0..POOL).collect();
        let mut live: Vec<usize> = Vec::new();
        let mut issued: Vec<u64> = Vec::new();
        let mut r = Rng(2029);
        for s in 0..6000 {
            o.row(&s);
            let k = r.next() % 100;
            if k < 45 && !free_objs.is_empty() {
                let j = (r.next() % free_objs.len() as u64) as usize;
                let idx = free_objs.swap_remove(j);
                let ref_counted = !r.next().is_multiple_of(2);
                let id = pool.add(db, idx, ref_counted);
                live.push(idx);
                issued.push(id_u64(id));
                o.put(0u64);
                o.put(idx as i64);
                o.put(id_u64(id));
                put_state(&mut o, db);
            } else if k < 85 && !live.is_empty() {
                let j = (r.next() % live.len() as u64) as usize;
                let idx = live.swap_remove(j);
                pool.remove(db, idx);
                free_objs.push(idx);
                o.put(1u64);
                o.put(idx as i64);
                put_state(&mut o, db);
            } else if !issued.is_empty() {
                let id = issued[(r.next() % issued.len() as u64) as usize];
                o.put(2u64);
                o.put(id);
                let got = db.get_instance(ObjectID::from_u64(id));
                o.put(pool.index_of(got));
            } else {
                o.put(3u64);
            }
            if s % 500 == 499 {
                put_debug_objects(&mut o, db, &pool);
            }
        }
        for idx in live {
            pool.remove(db, idx);
        }
        put_state(&mut o, db);
        o.check(&format!("{PREFIX}objectdb_sequence"), take_errors().len());
    }

    // Error paths and edge cases.
    {
        let mut o = Out::new(UNIT);
        let _ = take_errors();
        let stale_bit = 1u64 << OBJECTDB_SLOT_MAX_COUNT_BITS;
        // A slot beyond slot_max.
        let got = db.get_instance(ObjectID::from_u64(db.debug_slot_max() as u64));
        o.put(pool.index_of(got));
        #[allow(unused_mut)] // reassigned without debug-features
        let mut a = pool.add(db, 0, false);
        let b = pool.add(db, 1, true);
        o.put(id_u64(a));
        o.put(id_u64(b));
        // ObjectID() names slot 0 with validator 0.
        let got = db.get_instance(ObjectID::new());
        o.put(pool.index_of(got));
        // A stale validator: no error, null.
        let got = db.get_instance(ObjectID::from_u64(id_u64(a) ^ stale_bit));
        o.put(pool.index_of(got));
        if cfg!(feature = "debug-features") {
            // remove_instance of an object whose id names another object's slot, then with
            // a wrong validator: errors, nothing removed.
            pool.objs[2].instance_id = a;
            remove_instance(db, pool.obj(2));
            pool.objs[2].instance_id = ObjectID::new();
            put_state(&mut o, db);
            pool.objs[0].instance_id = ObjectID::from_u64(id_u64(a) ^ stale_bit);
            remove_instance(db, pool.obj(0));
            pool.objs[0].instance_id = a;
            put_state(&mut o, db);
            let got = db.get_instance(a);
            o.put(pool.index_of(got));
        } else {
            // Without DEBUG_ENABLED, remove_instance trusts the id: the slot of `a` is freed
            // although obj(2) is not the object there; `a` is then unknown to ObjectDB.
            pool.objs[2].instance_id = a;
            remove_instance(db, pool.obj(2));
            pool.objs[2].instance_id = ObjectID::new();
            put_state(&mut o, db);
            let got = db.get_instance(a);
            o.put(pool.index_of(got));
            a = pool.add(db, 0, false);
            o.put(id_u64(a));
        }
        // add_instance onto an occupied slot: the free list is corrupted on purpose.
        let count = db.debug_slot_count();
        let saved = db.debug_next_free(count);
        db.debug_set_next_free(count, (id_u64(a) & OBJECTDB_SLOT_MAX_COUNT_MASK) as u32);
        o.put(id_u64(add_instance(db, pool.obj(3))));
        db.debug_set_next_free(count, saved);
        put_state(&mut o, db);
        // The validator counter wraps to 1, never 0.
        db.debug_set_validator_counter(OBJECTDB_VALIDATOR_MASK - 1);
        for i in 4..7 {
            o.put(id_u64(pool.add(db, i, i == 5)));
        }
        for i in 4..7 {
            let got = db.get_instance(pool.objs[i].get_instance_id());
            o.put(pool.index_of(got));
            pool.remove(db, i);
        }
        put_debug_objects(&mut o, db, &pool);
        pool.remove(db, 0);
        pool.remove(db, 1);
        put_state(&mut o, db);
        put_debug_objects(&mut o, db, &pool);
        let errors = take_errors();
        o.check(&format!("{PREFIX}objectdb_edges"), errors.len());
        let g = golden(UNIT, &format!("{PREFIX}objectdb_edge_errors"));
        assert_eq!(errors, recs_of(&g["value"]));
    }
}

/// Threads create, look up and destroy their own objects while looking up each other's
/// ids: a live id always gives its object, a removed id gives null, and nothing is left.
/// (Without THREADS_ENABLED, the C++ engine runs no such threads and its lock does nothing.)
#[cfg(feature = "threads")]
#[test]
fn objectdb_stress_threads() {
    install();
    const THREADS: u64 = 8;
    const STEPS: usize = 20_000;
    let db = ObjectDb::new();
    let shared: Mutex<Vec<u64>> = Mutex::new(Vec::new());
    std::thread::scope(|scope| {
        for t in 0..THREADS {
            let db = &db;
            let shared = &shared;
            scope.spawn(move || {
                let mut r = Rng(7_000 + t);
                let mut mine: Vec<Box<PilotObject>> = Vec::new();
                let mut removed: Vec<u64> = Vec::new();
                for _ in 0..STEPS {
                    match r.next() % 4 {
                        0 | 1 => {
                            let mut o = Box::new(PilotObject {
                                ancestry: (r.next() % 2) as u32,
                                instance_id: ObjectID::new(),
                            });
                            let p: *mut PilotObject = &mut *o;
                            o.instance_id = add_instance(db, p);
                            assert_eq!(o.instance_id.is_ref_counted(), o.is_ref_counted());
                            assert_eq!(db.get_instance(o.instance_id), p);
                            shared.lock().unwrap().push(o.instance_id.into());
                            mine.push(o);
                        }
                        2 if !mine.is_empty() => {
                            let j = (r.next() % mine.len() as u64) as usize;
                            let mut o = mine.swap_remove(j);
                            let p: *mut PilotObject = &mut *o;
                            assert_eq!(db.get_instance(o.instance_id), p);
                            remove_instance(db, p);
                            assert!(db.get_instance(o.instance_id).is_null());
                            removed.push(o.instance_id.into());
                        }
                        _ => {
                            // Someone's id: its object or null, never an error.
                            let id = {
                                let ids = shared.lock().unwrap();
                                if ids.is_empty() {
                                    continue;
                                }
                                ids[(r.next() % ids.len() as u64) as usize]
                            };
                            let _ = db.get_instance(ObjectID::from_u64(id));
                        }
                    }
                }
                for id in removed {
                    assert!(db.get_instance(ObjectID::from_u64(id)).is_null());
                }
                for mut o in mine {
                    let p: *mut PilotObject = &mut *o;
                    remove_instance(db, p);
                }
            });
        }
    });
    assert_eq!(db.get_object_count(), 0);
    assert!(take_errors().is_empty());
}
