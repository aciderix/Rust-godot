//! Parity tests for unit core/templates/vector.
//!
//! Goldens: port/golden/core__templates__vector/, from the standalone C++ oracle
//! port/oracle/standalone/core__templates__vector.cpp, which this file mirrors step for step
//! (same operations, same order of evaluation; C++ moves are not logged by the tracked type,
//! see core__templates__cowdata.rs). The doctest TEST_CASEs of
//! tests/core/templates/test_vector.cpp are the `cpp_doctest_*` tests (`// @godot-test:`).
// @godot-unit: core/templates/vector

use gd_core::core_globals::CoreGlobals;
use gd_core::error::Error;
use gd_core::error::error_macros::{ErrorHandlerList, ErrorHandlerType, add_error_handler};
use gd_core::os::memory::{is_trivially_constructible, is_trivially_copyable};
use gd_core::templates::cowdata::CowData;
use gd_core::templates::span::Span;
use gd_core::templates::vector::{Vector, Vector_ConstIterator, Vector_Iterator};
use gd_core::typedefs::is_zero_constructible;
use gd_parity::stream::{Out, Rng};
use gd_parity::{Value, as_bool, as_int, as_list, as_string, golden, tag};
use std::cell::{Cell, RefCell};
use std::sync::Mutex;

const UNIT: &str = "core/templates/vector";
const CHILD_ENV: &str = "GD_VECTOR_CHILD";
const MAX_INT: i64 = CowData::<i32>::MAX_INT as i64;

// --- errors -------------------------------------------------------------------------------

static ERRORS: Mutex<Vec<(std::thread::ThreadId, String)>> = Mutex::new(Vec::new());

#[allow(clippy::too_many_arguments)]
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
    if std::env::var_os(CHILD_ENV).is_some() {
        use std::io::Write;
        let mut o = std::io::stdout().lock();
        let _ = writeln!(o, "REC {}", rec.replace('\n', "\\n"));
        let _ = o.flush();
    }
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

// --- the tracked element ------------------------------------------------------------------

thread_local! {
    static LIFE: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    static NEXT_ID: Cell<i32> = const { Cell::new(1) };
}

fn log(e: String) {
    LIFE.with(|l| l.borrow_mut().push(e));
}
fn take_life() -> Vec<String> {
    LIFE.with(|l| std::mem::take(&mut *l.borrow_mut()))
}
fn new_id() -> i32 {
    NEXT_ID.with(|n| {
        let id = n.get();
        n.set(id + 1);
        id
    })
}

/// `Tracked` of the oracle (comparisons by value).
#[derive(Debug)]
struct Tracked {
    id: i32,
    value: i32,
}
impl Tracked {
    fn make(value: i32) -> Self {
        let id = new_id();
        log(format!("make_{id}_{value}"));
        Tracked { id, value }
    }
}
impl Default for Tracked {
    fn default() -> Self {
        let id = new_id();
        log(format!("ctor_{id}"));
        Tracked { id, value: 0 }
    }
}
impl Clone for Tracked {
    fn clone(&self) -> Self {
        let id = new_id();
        log(format!("copy_{}_{id}", self.id));
        Tracked {
            id,
            value: self.value,
        }
    }
    fn clone_from(&mut self, source: &Self) {
        self.value = source.value;
        log(format!("assign_{}_{}", source.id, self.id));
    }
}
impl Drop for Tracked {
    fn drop(&mut self) {
        if self.id != 0 {
            log(format!("dtor_{}", self.id));
        }
    }
}
impl PartialEq for Tracked {
    fn eq(&self, other: &Self) -> bool {
        self.value == other.value
    }
}
impl PartialOrd for Tracked {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        self.value.partial_cmp(&other.value)
    }
}
// SAFETY: not trivially copyable (user copy constructor in C++): copied with `Clone`.
unsafe impl is_trivially_copyable for Tracked {
    const VALUE: bool = false;
}
// SAFETY: not trivially constructible (user default constructor in C++).
unsafe impl is_trivially_constructible for Tracked {
    const VALUE: bool = false;
}
// SAFETY: `VALUE == false`: never zero-filled.
unsafe impl is_zero_constructible for Tracked {
    const VALUE: bool = false;
}
gd_core::memnew_result_primary!(Tracked);

// --- state ---------------------------------------------------------------------------------

fn fnv_bytes(b: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for &x in b {
        h = (h ^ x as u64).wrapping_mul(0x100000001b3);
    }
    h
}

/// FNV-1a 64 of the values (`int32` little-endian bytes).
fn contents_hash(v: &Vector<i32>) -> u64 {
    let bytes: Vec<u8> = v.iter().flat_map(|x| x.to_le_bytes()).collect();
    fnv_bytes(&bytes)
}

fn put_state(o: &mut Out, h: &[Vector<i32>; 4]) {
    for v in h {
        o.put(v.size());
        o.put(v.capacity());
        o.put(v._cowdata().refcount());
        o.put(contents_hash(v));
    }
}

/// `h[i]` writable and `h[j]` readable, `i != j`.
fn pair(h: &mut [Vector<i32>; 4], i: usize, j: usize) -> (&mut Vector<i32>, &Vector<i32>) {
    assert_ne!(i, j);
    if i < j {
        let (l, r) = h.split_at_mut(j);
        (&mut l[i], &r[0])
    } else {
        let (l, r) = h.split_at_mut(i);
        (&mut r[0], &l[j])
    }
}

fn pair_mut(h: &mut [Vector<i32>; 4], i: usize, j: usize) -> (&mut Vector<i32>, &mut Vector<i32>) {
    assert_ne!(i, j);
    if i < j {
        let (l, r) = h.split_at_mut(j);
        (&mut l[i], &mut r[0])
    } else {
        let (l, r) = h.split_at_mut(i);
        (&mut r[0], &mut l[j])
    }
}

fn err(e: Error) -> i64 {
    e as i64
}

/// A span over the vector's own elements (C++ passes `h[i].span()` to `h[i]` itself).
fn own_span(v: &Vector<i32>) -> Span<'static, i32> {
    // SAFETY: the vector's own elements; `append` resolves them again on growth.
    unsafe { Span::from_raw(v.ptr(), v.size() as u64) }
}

/// One random operation (`random_op` of the oracle).
fn random_op(o: &mut Out, h: &mut [Vector<i32>; 4], r: &mut Rng, total: &mut usize) {
    let op = r.next() % 29;
    let a = r.next();
    let b = r.next();
    let i = (a % 4) as usize;
    let j = ((a >> 8) % 4) as usize;
    let v = (b % 16) as i32 - 4;
    let s = h[i].size();
    // A position in [-1, size + 1] and an index in [-size - 2, size + 2].
    let pos = ((b >> 32) % (s as u64 + 3)) as i64 - 1;
    let idx = ((b >> 40) % (2 * s as u64 + 5)) as i64 - s - 2;
    o.row(&(op, i, j, v, pos, idx));
    o.put(op as i64);
    let mut ret: i64 = -1;
    match op {
        0 => ret = h[i].push_back(v) as i64,
        1 => ret = h[i].append(v) as i64,
        2 => ret = err(h[i].insert(pos, v)),
        3 => h[i].remove_at(pos),
        4 => ret = h[i].erase(&v) as i64,
        5 => h[i].fill(v),
        6 => h[i].reverse(),
        7 => h[i].set(pos, &v),
        8 => {
            if pos >= 0 && pos < s {
                h[i].write()[pos] = v;
            } else {
                o.tok("skip");
            }
        }
        9 => {
            // resize of an int (resize<false>): the new elements are written before any read.
            let n = (b % 40) as i64 - 2;
            ret = err(h[i].resize(n));
            for k in s..h[i].size() {
                h[i].set(k, &((k * 3 + v as i64) as i32));
            }
        }
        10 => ret = err(h[i].resize_initialized((b % 40) as i64 - 2)),
        11 => {
            let sj = h[j].size();
            let e = ((b >> 48) % (2 * sj as u64 + 5)) as i64 - sj - 2;
            let bg = ((b >> 40) % (2 * sj as u64 + 5)) as i64 - sj - 2;
            let mut t = h[j].slice(bg, e);
            h[i].assign_move(&mut t);
        }
        12 => ret = h[i].find(&v, idx),
        13 => ret = h[i].rfind(&v, idx),
        14 => {
            ret = h[i].count(&v);
            o.put(h[i].has(&v));
        }
        15 => h[i].sort(),
        16 => {
            let mut sorted = h[i].clone();
            sorted.sort();
            o.put(sorted.bsearch(&v, true));
            ret = sorted.bsearch(&v, false);
        }
        17 => h[i].ordered_insert(&v),
        18 => {
            if i == j {
                let mut t = h[j].duplicate();
                h[i].assign_move(&mut t);
            } else {
                let (x, y) = pair(h, i, j);
                let mut t = y.duplicate();
                x.assign_move(&mut t);
            }
        }
        19 => {
            if i == j {
                // `h[i].append_array(h[i])`: an empty array assigns itself (nothing); else its
                // own span is appended.
                if !h[i].ptr().is_null() {
                    let sp = own_span(&h[i]);
                    h[i].append_array_span(sp);
                }
            } else {
                let (x, y) = pair(h, i, j);
                x.append_array(y);
            }
        }
        20 => {
            if i == j {
                let sp = own_span(&h[i]);
                h[i].append_array_span(sp);
            } else {
                let (x, y) = pair(h, i, j);
                x.append_array_span(y.span());
            }
        }
        21 => {
            let bytes = h[i].to_byte_array();
            o.put(bytes.size());
            o.put(fnv_bytes(bytes.as_slice()));
        }
        22 => {
            o.put(h[i] == h[j]);
            ret = (h[i] != h[j]) as i64;
        }
        23 => {
            if i != j {
                let (x, y) = pair(h, i, j);
                x.assign(y);
            }
        }
        24 => {
            if i != j {
                let (x, y) = pair_mut(h, i, j);
                x.assign_move(y);
            }
        }
        25 => h[i].clear(),
        26 => {
            if pos >= 0 && pos < s {
                o.put(h[i].get_owned(pos) as i64);
                ret = h[i][pos] as i64;
            } else {
                o.tok("skip");
            }
        }
        27 => {
            // Non-const iteration (begin() forks a shared buffer).
            let mut sum: i64 = 0;
            let mut it = h[i].begin();
            while it != h[i].end() {
                // SAFETY: within [begin, end) of the live vector.
                sum = sum
                    .wrapping_mul(31)
                    .wrapping_add(unsafe { *it.get() } as i64);
                it.inc();
            }
            ret = sum;
        }
        28 => {
            let mut sum: i64 = 0;
            let c = &h[i];
            let mut it = c.begin_const();
            while it != c.end_const() {
                // SAFETY: within [begin, end) of the live vector.
                sum = sum
                    .wrapping_mul(31)
                    .wrapping_add(unsafe { *it.get() } as i64);
                it.inc();
            }
            ret = sum;
        }
        _ => unreachable!(),
    }
    o.put(ret);
    let n = take_errors().len();
    *total += n;
    o.put(n as i64);
    put_state(o, h);
}

#[test]
fn random_int_matches_cpp() {
    install();
    let _ = take_errors();
    let mut o = Out::new(UNIT);
    let mut total = 0;
    {
        let mut h: [Vector<i32>; 4] = Default::default();
        let mut r = Rng(4242);
        for _ in 0..4000 {
            random_op(&mut o, &mut h, &mut r, &mut total);
        }
    }
    total += take_errors().len();
    o.check("random_int", total);
}

// --- tables ----------------------------------------------------------------------------------

#[test]
fn slice_table_matches_cpp() {
    install();
    let _ = take_errors();
    let v = Vector::from_init_list(&[0, 1, 2, 3, 4]);
    let g = golden(UNIT, "slice_table");
    let rows = as_list(&g["value"]);
    let mut k = 0;
    for bg in -8..=8i64 {
        for e in -8..=8i64 {
            let s = v.slice(bg, e);
            let mut got = vec![bg, e, s.size()];
            got.extend(s.iter().map(|&x| x as i64));
            got.push(take_errors().len() as i64);
            let exp: Vec<i64> = as_list(&rows[k]).iter().map(as_int).collect();
            assert_eq!(got, exp, "slice({bg}, {e})");
            k += 1;
        }
        let s = v.slice(bg, MAX_INT);
        let r = as_list(&rows[k]);
        assert_eq!(as_string(&r[1]), "default");
        assert_eq!(
            [bg, s.size(), if s.is_empty() { -1 } else { s[0] as i64 }],
            [as_int(&r[0]), as_int(&r[2]), as_int(&r[3])],
            "slice({bg})"
        );
        k += 1;
    }
    assert_eq!(k, rows.len());
}

#[test]
fn find_table_matches_cpp() {
    let v = Vector::from_init_list(&[3, 1, 4, 1, 5, 9, 2, 6, 5, 3, 5]);
    let g = golden(UNIT, "find_table");
    let rows = as_list(&g["value"]);
    for (x, row) in (-1..=10).zip(rows) {
        let row = as_list(row);
        assert_eq!(as_int(&row[0]), x as i64);
        assert_eq!(v.count(&x), as_int(&row[1]), "count({x})");
        assert_eq!(v.has(&x), as_bool(&row[2]), "has({x})");
        assert_eq!(v.find(&x, 0), as_int(&row[3]), "find({x})");
        assert_eq!(v.rfind(&x, -1), as_int(&row[4]), "rfind({x})");
        for (k, from) in (-13..=13i64).enumerate() {
            assert_eq!(
                v.find(&x, from),
                as_int(&row[5 + 2 * k]),
                "find({x}, {from})"
            );
            assert_eq!(
                v.rfind(&x, from),
                as_int(&row[6 + 2 * k]),
                "rfind({x}, {from})"
            );
        }
    }
}

#[test]
fn error_messages_match_cpp() {
    install();
    let _ = take_errors();
    let mut v = Vector::from_init_list(&[1, 2, 3]);
    v.set(6, &500);
    v.remove_at(-1);
    let e1 = v.insert(9, 0);
    let s1 = v.slice(5, 1);
    let s2 = v.slice(-1, -2);
    let pb = v.push_back(4);
    let ap = v.append(5);
    let g = golden(UNIT, "error_messages");
    let e = as_list(&g["value"]);
    assert_eq!(err(e1), as_int(&e[0]));
    assert_eq!(s1.size(), as_int(&e[1]));
    assert_eq!(s2.size(), as_int(&e[2]));
    assert_eq!(pb, as_bool(&e[3]));
    assert_eq!(ap, as_bool(&e[4]));
    assert_eq!(v.size(), as_int(&e[5]));
    assert_eq!(take_errors(), recs_of(&e[6]));
}

/// Runs `case` in a child copy of this test binary; returns its records, whether it
/// returned, and the terminating signal (or -1).
fn in_child(case: &str) -> (Vec<String>, bool, i32) {
    use std::os::unix::process::ExitStatusExt;
    let out = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "child_case", "--nocapture", "--test-threads=1"])
        .env(CHILD_ENV, case)
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    let recs = text
        .lines()
        .filter_map(|l| l.find("REC ").map(|i| l[i + 4..].replace("\\n", "\n")))
        .collect();
    let returned = text.lines().any(|l| l.contains("RETURNED"));
    (recs, returned, out.status.signal().unwrap_or(-1))
}

/// Child side of `in_child` (a no-op test in the normal run).
#[test]
fn child_case() {
    let Some(case) = std::env::var_os(CHILD_ENV) else {
        return;
    };
    install();
    match case.to_str().unwrap() {
        "crash_write_past_end" => {
            let mut v = Vector::from_init_list(&[1, 2, 3]);
            v.write()[std::hint::black_box(3)] = 0;
        }
        "crash_write_negative" => {
            let mut v = Vector::from_init_list(&[1, 2, 3]);
            v.write()[std::hint::black_box(-1)] = 0;
        }
        "crash_index_past_end" => {
            let v = Vector::from_init_list(&[1, 2, 3]);
            let _ = v[std::hint::black_box(5)];
        }
        c => panic!("unknown case {c}"),
    }
    println!("RETURNED");
}

#[test]
fn crashes_match_cpp() {
    for case in [
        "crash_write_past_end",
        "crash_write_negative",
        "crash_index_past_end",
    ] {
        let g = golden(UNIT, case);
        let e = as_list(&g["value"]);
        let (recs, returned, sig) = in_child(case);
        assert_eq!(recs, recs_of(&e[0]), "{case}: records before the trap");
        assert!(!returned, "{case}: must not return");
        if cfg!(any(target_arch = "x86", target_arch = "x86_64")) {
            // The golden was produced on x86_64: same trap instruction, same signal.
            assert_eq!(sig as i64, as_int(&e[1]), "{case}: terminating signal");
        } else {
            assert_ne!(sig, -1, "{case}: must die from a signal");
        }
    }
}

// --- lifecycle with the tracked type ---------------------------------------------------------

#[test]
fn tracked_script_matches_cpp() {
    install();
    let _ = take_errors();
    NEXT_ID.with(|n| n.set(1));
    let _ = take_life();
    let mut steps: Vec<(String, Vec<String>, Vec<String>)> = Vec::new();
    let mut step = |what: &str| {
        steps.push((what.to_owned(), take_life(), take_errors()));
    };
    {
        let mut v = Vector::<Tracked>::new();
        v.push_back(Tracked::make(3));
        v.push_back(Tracked::make(1));
        v.append(Tracked::make(2));
        step("push_back x2, append");
        {
            let t = v.get_owned(0);
            drop(t);
        }
        step("get (non-const: a copy)");
        let _ = &v[1];
        let _ = v.get(1);
        step("operator[] const and get const");
        let _ = v.insert(1, Tracked::make(7));
        step("insert");
        v.set(0, &Tracked::make(8));
        step("set");
        let mut w = v.clone();
        step("copy (shared)");
        w.fill(Tracked::make(5));
        step("fill on a shared buffer (fork)");
        v.reverse();
        step("reverse");
        let mut s = v.slice(1, 3);
        step("slice");
        v.erase(&Tracked::make(7));
        step("erase");
        v.ordered_insert(&Tracked::make(4));
        step("ordered_insert");
        let mut d = v.duplicate();
        step("duplicate (shared)");
        d.append_array(&s);
        step("append_array on a shared buffer (fork)");
        d.append_array_span(s.span());
        step("append_array span");
        d.remove_at(0);
        step("remove_at");
        let _ = &d.write()[0];
        step("write proxy (sole owner)");
        let mut e = d.clone();
        let _ = &e.write()[1];
        step("write proxy on a shared buffer (fork)");
        e.sort();
        step("sort");
        v.clear();
        step("clear");
        w.assign_move(&mut e);
        step("move assign");
        let f = Vector::take(&mut s);
        step("move construct");
        let init = [Tracked::make(9), Tracked::make(6)];
        let g = Vector::from_init_list(&init);
        let [i0, i1] = init;
        drop(i1);
        drop(i0);
        step("initializer_list");
        let mut k = Vector::from_span(g.span());
        step("span constructor");
        let _ = k.resize(4);
        step("resize (non-trivial: initialized)");
        let _ = k.resize_initialized(1);
        step("resize_initialized (shrink)");
        // Locals are destroyed in reverse order of declaration, as in C++.
        let _ = &f;
    }
    step("destruction");

    let g = golden(UNIT, "tracked_script");
    let exp = as_list(&g["value"]);
    assert_eq!(steps.len(), exp.len());
    for (got, e) in steps.iter().zip(exp) {
        let e = as_list(e);
        let what = as_string(&e[0]);
        assert_eq!(got.0, what);
        let life: Vec<String> = as_list(&e[1]).iter().map(as_string).collect();
        assert_eq!(got.1, life, "{what}: element lifecycle");
        assert_eq!(got.2, recs_of(&e[2]), "{what}: engine errors");
    }
}

// --- doctest TEST_CASEs of tests/core/templates/test_vector.cpp ----------------------------

/// `Vector<int>` with the values pushed back in order.
fn vec_of(values: &[i32]) -> Vector<i32> {
    let mut v = Vector::new();
    for &x in values {
        v.push_back(x);
    }
    v
}

// @godot-test: [Vector] List initialization
#[test]
fn cpp_doctest_list_initialization() {
    let vector = Vector::from_init_list(&[0, 1, 2, 3, 4]);

    assert!(vector.size() == 5);
    assert!(vector[0] == 0);
    assert!(vector[1] == 1);
    assert!(vector[2] == 2);
    assert!(vector[3] == 3);
    assert!(vector[4] == 4);
}

// @godot-test: [Vector] Push back and append
#[test]
fn cpp_doctest_push_back_and_append() {
    let mut vector = Vector::new();
    vector.push_back(0);
    vector.push_back(1);
    vector.push_back(2);
    vector.push_back(3);
    // Alias for `push_back`.
    vector.append(4);

    assert!(vector[0] == 0);
    assert!(vector[1] == 1);
    assert!(vector[2] == 2);
    assert!(vector[3] == 3);
    assert!(vector[4] == 4);
}

// @godot-test: [Vector] Append array
#[test]
fn cpp_doctest_append_array() {
    let mut vector = vec_of(&[1, 2]);

    let vector_other = vec_of(&[128, 129]);
    vector.append_array(&vector_other);

    assert!(vector.size() == 4);
    assert!(vector[0] == 1);
    assert!(vector[1] == 2);
    assert!(vector[2] == 128);
    assert!(vector[3] == 129);
}

// @godot-test: [Vector] Insert
#[test]
fn cpp_doctest_insert() {
    let mut vector = Vector::new();
    let _ = vector.insert(0, 2);
    let _ = vector.insert(0, 8);
    let _ = vector.insert(2, 5);
    let _ = vector.insert(1, 5);
    let _ = vector.insert(0, -2);

    assert!(vector.size() == 5);
    assert!(vector[0] == -2);
    assert!(vector[1] == 8);
    assert!(vector[2] == 5);
    assert!(vector[3] == 2);
    assert!(vector[4] == 5);
}

// @godot-test: [Vector] Ordered insert
#[test]
fn cpp_doctest_ordered_insert() {
    let mut vector = Vector::new();
    vector.ordered_insert(&2);
    vector.ordered_insert(&8);
    vector.ordered_insert(&5);
    vector.ordered_insert(&5);
    vector.ordered_insert(&-2);

    assert!(vector.size() == 5);
    assert!(vector[0] == -2);
    assert!(vector[1] == 2);
    assert!(vector[2] == 5);
    assert!(vector[3] == 5);
    assert!(vector[4] == 8);
}

// @godot-test: [Vector] Insert + Ordered insert
#[test]
fn cpp_doctest_insert_and_ordered_insert() {
    let mut vector = Vector::new();
    vector.ordered_insert(&2);
    vector.ordered_insert(&8);
    let _ = vector.insert(0, 5);
    vector.ordered_insert(&5);
    let _ = vector.insert(1, -2);

    assert!(vector.size() == 5);
    assert!(vector[0] == 5);
    assert!(vector[1] == -2);
    assert!(vector[2] == 2);
    assert!(vector[3] == 5);
    assert!(vector[4] == 8);
}

// @godot-test: [Vector] Fill large array and modify it
#[test]
fn cpp_doctest_fill_large_array_and_modify_it() {
    let mut vector = Vector::<i32>::new();
    let _ = vector.resize(1_000_000);
    vector.fill(0x60d07);

    vector.write()[200] = 0;
    assert!(vector.size() == 1_000_000);
    assert!(vector[0] == 0x60d07);
    assert!(vector[200] == 0);
    assert!(vector[499_999] == 0x60d07);
    assert!(vector[999_999] == 0x60d07);
    vector.remove_at(200);
    assert!(vector[200] == 0x60d07);

    vector.clear();
    assert!(vector.size() == 0);
}

// @godot-test: [Vector] Copy creation
#[test]
fn cpp_doctest_copy_creation() {
    let vector = vec_of(&[0, 1, 2, 3, 4]);

    let mut vector_other = vector.clone();
    vector_other.remove_at(0);
    assert!(vector_other[0] == 1);
    assert!(vector_other[1] == 2);
    assert!(vector_other[2] == 3);
    assert!(vector_other[3] == 4);

    // Make sure the original vector isn't modified.
    assert!(vector[0] == 0);
    assert!(vector[1] == 1);
    assert!(vector[2] == 2);
    assert!(vector[3] == 3);
    assert!(vector[4] == 4);
}

// @godot-test: [Vector] Duplicate
#[test]
fn cpp_doctest_duplicate() {
    let vector = vec_of(&[0, 1, 2, 3, 4]);

    let mut vector_other = vector.duplicate();
    vector_other.remove_at(0);
    assert!(vector_other[0] == 1);
    assert!(vector_other[1] == 2);
    assert!(vector_other[2] == 3);
    assert!(vector_other[3] == 4);

    // Make sure the original vector isn't modified.
    assert!(vector[0] == 0);
    assert!(vector[1] == 1);
    assert!(vector[2] == 2);
    assert!(vector[3] == 3);
    assert!(vector[4] == 4);
}

// @godot-test: [Vector] Get, set
#[test]
fn cpp_doctest_get_set() {
    install();
    let mut vector = vec_of(&[0, 1, 2, 3, 4]);

    assert!(vector.get_owned(0) == 0);
    assert!(vector.get_owned(1) == 1);
    vector.set(2, &256);
    assert!(vector.get_owned(2) == 256);
    assert!(vector.get_owned(3) == 3);

    // Invalid (but should not crash): setting out of bounds.
    vector.set(6, &500);
    assert_eq!(
        take_errors().len(),
        1,
        "ERR_PRINT_OFF: one error, not printed"
    );

    assert!(vector.get_owned(4) == 4);
}

// @godot-wait: [Vector] To byte array (variant call) -- core/variant/variant, core/string/ustring, core/math/vector3, core/math/vector4, core/math/color : Variant::callp("to_byte_array") on PackedInt32/String/Vector3/Color/Vector4 arrays

// @godot-test: [Vector] To byte array
#[test]
fn cpp_doctest_to_byte_array() {
    let vector = vec_of(&[0, -1, 2008, 999999999]);

    let byte_array = vector.to_byte_array();
    assert!(byte_array.size() == 16);
    // vector[0]
    assert!(byte_array[0] == 0);
    assert!(byte_array[1] == 0);
    assert!(byte_array[2] == 0);
    assert!(byte_array[3] == 0);

    // vector[1]
    assert!(byte_array[4] == 255);
    assert!(byte_array[5] == 255);
    assert!(byte_array[6] == 255);
    assert!(byte_array[7] == 255);

    // vector[2]
    assert!(byte_array[8] == 216);
    assert!(byte_array[9] == 7);
    assert!(byte_array[10] == 0);
    assert!(byte_array[11] == 0);

    // vector[3]
    assert!(byte_array[12] == 255);
    assert!(byte_array[13] == 201);
    assert!(byte_array[14] == 154);
    assert!(byte_array[15] == 59);
}

// @godot-test: [Vector] Slice
#[test]
fn cpp_doctest_slice() {
    install();
    let vector = vec_of(&[0, 1, 2, 3, 4]);

    let slice0 = vector.slice(0, 0);
    assert!(slice0.size() == 0);

    let slice1 = vector.slice(1, 3);
    assert!(slice1.size() == 2);
    assert!(slice1[0] == 1);
    assert!(slice1[1] == 2);

    let slice2 = vector.slice(1, -1);
    assert!(slice2.size() == 3);
    assert!(slice2[0] == 1);
    assert!(slice2[1] == 2);
    assert!(slice2[2] == 3);

    let slice3 = vector.slice(3, MAX_INT);
    assert!(slice3.size() == 2);
    assert!(slice3[0] == 3);
    assert!(slice3[1] == 4);

    let slice4 = vector.slice(2, -2);
    assert!(slice4.size() == 1);
    assert!(slice4[0] == 2);

    let slice5 = vector.slice(-2, MAX_INT);
    assert!(slice5.size() == 2);
    assert!(slice5[0] == 3);
    assert!(slice5[1] == 4);

    let slice6 = vector.slice(2, 42);
    assert!(slice6.size() == 3);
    assert!(slice6[0] == 2);
    assert!(slice6[1] == 3);
    assert!(slice6[2] == 4);

    let _ = take_errors();
    let slice7 = vector.slice(5, 1);
    assert!(slice7.size() == 0); // Expected to fail.
    assert_eq!(
        take_errors().len(),
        1,
        "ERR_PRINT_OFF: one error, not printed"
    );
}

// @godot-test: [Vector] Find, has
#[test]
fn cpp_doctest_find_has() {
    let vector = vec_of(&[3, 1, 4, 0, 2]);

    assert!(vector[0] == 3);
    assert!(vector[1] == 1);
    assert!(vector[2] == 4);
    assert!(vector[3] == 0);
    assert!(vector[4] == 2);

    assert!(vector.find(&0, 0) == 3);
    assert!(vector.find(&1, 0) == 1);
    assert!(vector.find(&2, 0) == 4);
    assert!(vector.find(&3, 0) == 0);
    assert!(vector.find(&4, 0) == 2);

    assert!(vector.find(&-1, 0) == -1);
    assert!(vector.find(&5, 0) == -1);

    assert!(vector.has(&0));
    assert!(vector.has(&1));
    assert!(vector.has(&2));
    assert!(vector.has(&3));
    assert!(vector.has(&4));

    assert!(!vector.has(&-1));
    assert!(!vector.has(&5));
}

// @godot-test: [Vector] Remove at
#[test]
fn cpp_doctest_remove_at() {
    let mut vector = vec_of(&[0, 1, 2, 3, 4]);

    vector.remove_at(0);

    assert!(vector[0] == 1);
    assert!(vector[1] == 2);
    assert!(vector[2] == 3);
    assert!(vector[3] == 4);

    vector.remove_at(2);

    assert!(vector[0] == 1);
    assert!(vector[1] == 2);
    assert!(vector[2] == 4);

    vector.remove_at(1);

    assert!(vector[0] == 1);
    assert!(vector[1] == 4);

    vector.remove_at(0);

    assert!(vector[0] == 4);
}

// @godot-test: [Vector] Remove at and find
#[test]
fn cpp_doctest_remove_at_and_find() {
    let mut vector = vec_of(&[0, 1, 2, 3, 4]);

    assert!(vector.size() == 5);

    vector.remove_at(0);

    assert!(vector.size() == 4);

    assert!(vector.find(&0, 0) == -1);
    assert!(vector.find(&1, 0) != -1);
    assert!(vector.find(&2, 0) != -1);
    assert!(vector.find(&3, 0) != -1);
    assert!(vector.find(&4, 0) != -1);

    vector.remove_at(vector.find(&3, 0));

    assert!(vector.size() == 3);

    assert!(vector.find(&3, 0) == -1);
    assert!(vector.find(&1, 0) != -1);
    assert!(vector.find(&2, 0) != -1);
    assert!(vector.find(&4, 0) != -1);

    vector.remove_at(vector.find(&2, 0));

    assert!(vector.size() == 2);

    assert!(vector.find(&2, 0) == -1);
    assert!(vector.find(&1, 0) != -1);
    assert!(vector.find(&4, 0) != -1);

    vector.remove_at(vector.find(&4, 0));

    assert!(vector.size() == 1);

    assert!(vector.find(&4, 0) == -1);
    assert!(vector.find(&1, 0) != -1);

    vector.remove_at(0);

    assert!(vector.is_empty());
    assert!(vector.size() == 0);
}

// @godot-test: [Vector] Erase
#[test]
fn cpp_doctest_erase() {
    let mut vector = vec_of(&[1, 3, 0, 2, 4]);

    assert!(vector.find(&2, 0) == 3);

    vector.erase(&2);

    assert!(vector.find(&2, 0) == -1);
    assert!(vector.size() == 4);
}

// @godot-test: [Vector] Size, resize, reserve
#[test]
fn cpp_doctest_size_resize_reserve() {
    let mut vector = Vector::<i32>::new();
    assert!(vector.is_empty());
    assert!(vector.size() == 0);

    let _ = vector.resize(10);

    assert!(vector.size() == 10);

    let _ = vector.resize(5);

    assert!(vector.size() == 5);

    vector.remove_at(0);
    vector.remove_at(0);
    vector.remove_at(0);

    assert!(vector.size() == 2);

    vector.clear();

    assert!(vector.size() == 0);
    assert!(vector.is_empty());

    vector.push_back(0);
    vector.push_back(0);
    vector.push_back(0);

    assert!(vector.size() == 3);

    vector.push_back(0);

    assert!(vector.size() == 4);
}

// @godot-test: [Vector] Sort
#[test]
fn cpp_doctest_sort() {
    let mut vector = vec_of(&[2, 8, -4, 5]);
    vector.sort();

    assert!(vector.size() == 4);
    assert!(vector[0] == -4);
    assert!(vector[1] == 2);
    assert!(vector[2] == 5);
    assert!(vector[3] == 8);
}

// @godot-wait: [Vector] Sort custom -- core/string/ustring : Vector<String> sorted with NaturalNoCaseComparator

// @godot-test: [Vector] Search
#[test]
fn cpp_doctest_search() {
    let vector = vec_of(&[1, 2, 3, 5, 8]);
    assert!(vector.bsearch(&2, true) == 1);
    assert!(vector.bsearch(&2, false) == 2);
    assert!(vector.bsearch(&5, true) == 3);
    assert!(vector.bsearch(&5, false) == 4);
}

// @godot-test: [Vector] Operators
#[test]
fn cpp_doctest_operators() {
    let vector = vec_of(&[2, 8, -4, 5]);

    let mut vector_other = vec_of(&[2, 8, -4, 5]);

    assert!(vector == vector_other);

    vector_other.push_back(10);
    assert!(vector != vector_other);
}

/// `CyclicVectorHolder`: an element that refers to the vector holding it. The C++ keeps a raw
/// pointer to the vector and reads it from the element's destructor; in Rust that read would
/// alias the `&mut` of the vector being dropped (undefined behavior), so the reference is the
/// Rust form of a non-owning back pointer, a `Weak`. "Behave graciously" is then checked as in
/// C++: when the element is destroyed, the vector still exists (the `Weak` was made from it)
/// and exposes no backing array to the element (it cannot be reached any more).
struct CyclicVectorHolder {
    vector: std::rc::Weak<RefCell<Vector<CyclicVectorHolder>>>,
    is_destructing: bool,
}
impl Default for CyclicVectorHolder {
    fn default() -> Self {
        CyclicVectorHolder {
            vector: std::rc::Weak::new(),
            is_destructing: false,
        }
    }
}
impl Clone for CyclicVectorHolder {
    fn clone(&self) -> Self {
        CyclicVectorHolder {
            vector: self.vector.clone(),
            is_destructing: self.is_destructing,
        }
    }
}
thread_local! {
    static CYCLIC_DESTRUCTORS: Cell<u32> = const { Cell::new(0) };
}
impl Drop for CyclicVectorHolder {
    fn drop(&mut self) {
        if self.is_destructing {
            // The vector must exist and not expose its backing array at this point.
            assert!(
                !std::rc::Weak::ptr_eq(&self.vector, &std::rc::Weak::new()),
                "the vector must exist"
            );
            assert!(
                self.vector.upgrade().is_none(),
                "the vector must not expose its backing array"
            );
            CYCLIC_DESTRUCTORS.with(|c| c.set(c.get() + 1));
        }
    }
}
// SAFETY: not trivially copyable (it holds a `Weak`).
unsafe impl is_trivially_copyable for CyclicVectorHolder {
    const VALUE: bool = false;
}
// SAFETY: constructed with `Default`.
unsafe impl is_trivially_constructible for CyclicVectorHolder {
    const VALUE: bool = false;
}
// SAFETY: `VALUE == false`: never zero-filled.
unsafe impl is_zero_constructible for CyclicVectorHolder {
    const VALUE: bool = false;
}
gd_core::memnew_result_primary!(CyclicVectorHolder);

// @godot-test: [Vector] Cyclic Reference
#[test]
fn cpp_doctest_cyclic_reference() {
    // Create a vector.
    let vector = std::rc::Rc::new(RefCell::new(Vector::<CyclicVectorHolder>::new()));
    // Add a new (empty) element.
    let _ = vector.borrow_mut().resize(1);
    // Expose the vector to its element through CyclicVectorHolder.
    // This is questionable behavior, but should still behave graciously.
    {
        let mut v = vector.borrow_mut();
        let p = v.ptrw();
        // SAFETY: the only element of the (sole) array.
        unsafe {
            *p = CyclicVectorHolder {
                vector: std::rc::Rc::downgrade(&vector),
                is_destructing: false,
            };
            (*p).is_destructing = true;
        }
    }
    // The vector goes out of scope and destructs, calling CyclicVectorHolder's destructor.
    drop(vector);
    assert_eq!(CYCLIC_DESTRUCTORS.with(|c| c.get()), 1);
}

// --- iterators and slices -------------------------------------------------------------------

#[test]
fn iterators_follow_the_cpp_pointers() {
    let mut v = vec_of(&[1, 2, 3]);
    let c = v.clone();
    // begin() of a shared buffer forks it, as C++ ptrw() does.
    let b = v.begin();
    assert_eq!(v._cowdata().refcount(), 1);
    assert_eq!(c._cowdata().refcount(), 1);
    let mut it = b.clone();
    it.inc().inc();
    // SAFETY: element 2 of the live vector.
    assert_eq!(unsafe { *it.get() }, 3);
    it.dec();
    assert_eq!(unsafe { *it.get() }, 2);
    assert!(it != v.end());
    it.inc().inc();
    assert!(it == v.end());
    assert!(Vector_Iterator::<i32>::default().as_ptr().is_null());
    assert!(Vector_ConstIterator::<i32>::default().as_ptr().is_null());
    let ci = c.begin_const();
    assert_eq!(ci.as_ptr(), c.ptr());
    assert_eq!(c.iter().copied().collect::<Vec<_>>(), [1, 2, 3]);
    for x in v.iter_mut() {
        *x *= 10;
    }
    assert_eq!((&v).into_iter().copied().collect::<Vec<_>>(), [10, 20, 30]);
    assert_eq!(tag(&golden(UNIT, "find_table")["value"]), "Array");
}
