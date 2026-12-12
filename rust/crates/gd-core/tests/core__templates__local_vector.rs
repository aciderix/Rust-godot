//! Parity tests for unit core/templates/local_vector.
//!
//! Goldens: port/golden/core__templates__local_vector/, from the standalone C++ oracle
//! port/oracle/standalone/core__templates__local_vector.cpp, which this file mirrors step for
//! step: the same operations in the same order of evaluation (temporaries destroyed at the
//! end of their full-expression, braced lists in reverse order). The tracked element logs its
//! constructions, copies, copy assignments and destructions; a C++ move assignment releases
//! the target first, as a Rust assignment drops the old value. The C++ TEST_CASEs of
//! tests/core/templates/test_local_vector.cpp are the `cpp_doctest_*` tests, each after its
//! test marker.
// @godot-unit: core/templates/local_vector

use gd_core::core_globals::CoreGlobals;
use gd_core::error::error_macros::{ErrorHandlerList, ErrorHandlerType, add_error_handler};
use gd_core::os::memory::{is_trivially_constructible, is_trivially_copyable, memnew_result};
use gd_core::templates::local_vector::{
    LocalVector, LocalVector_ConstIterator, LocalVector_Iterator, TightLocalVector,
};
use gd_core::templates::vector::Vector;
use gd_core::typedefs::{Comparator, is_zero_constructible};
use gd_parity::stream::{Out, Rng};
use gd_parity::{Value, as_bool, as_int, as_list, as_string, as_u64, golden};
use std::cell::{Cell, RefCell};
use std::sync::Mutex;

const UNIT: &str = "core/templates/local_vector";
const CHILD_ENV: &str = "GD_LOCAL_VECTOR_CHILD";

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

fn strings_of(v: &Value) -> Vec<String> {
    as_list(v).iter().map(as_string).collect()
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
fn reset_ids() {
    NEXT_ID.with(|n| n.set(1));
    let _ = take_life();
}

/// `Tracked` of the oracle: `Tracked(int)` is `make`, `Tracked()` is `Default`, the copy
/// constructor is `Clone::clone`, the copy assignment `Clone::clone_from`; `==` and `<`
/// compare the values.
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

/// The element types of the sequences (`int` and `Tracked`).
trait Elem:
    Clone
    + Default
    + PartialEq
    + PartialOrd
    + is_trivially_copyable
    + is_trivially_constructible
    + is_zero_constructible
    + memnew_result
    + std::fmt::Debug
{
    const IS_INT: bool;
    fn make(v: i32) -> Self;
    fn value_of(&self) -> i32;
}
impl Elem for i32 {
    const IS_INT: bool = true;
    fn make(v: i32) -> Self {
        v
    }
    fn value_of(&self) -> i32 {
        *self
    }
}
impl Elem for Tracked {
    const IS_INT: bool = false;
    fn make(v: i32) -> Self {
        Tracked::make(v)
    }
    fn value_of(&self) -> i32 {
        self.value
    }
}

/// FNV-1a 64 of the values (int32 little-endian bytes).
fn contents_hash<T: Elem, const TIGHT: bool>(v: &LocalVector<T, u32, TIGHT>) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for e in v.as_slice() {
        let x = e.value_of() as u32;
        for k in 0..4 {
            h = (h ^ ((x >> (8 * k)) & 0xff) as u64).wrapping_mul(0x100000001b3);
        }
    }
    h
}

// --- capacity policy ----------------------------------------------------------------------

fn capacity_run<const TIGHT: bool>(o: &mut Out) {
    let mut v = LocalVector::<i32, u32, TIGHT>::new();
    o.put(v.get_capacity());
    for i in 0..100 {
        v.push_back(i);
        o.put(v.size());
        o.put(v.get_capacity());
    }
    v.resize(3);
    o.put(v.size());
    o.put(v.get_capacity());
    v.resize(250);
    for i in 3..250u32 {
        v[i] = i as i32;
    }
    o.put(v.size());
    o.put(v.get_capacity());
    o.put(contents_hash(&v));
    v.reset();
    o.put(v.size());
    o.put(v.get_capacity());
    o.put(v.ptr_const().is_null());
    v.resize_initialized(7);
    o.put(v.get_capacity());
    o.put(contents_hash(&v));
    v.clear();
    o.put(v.size());
    o.put(v.get_capacity());
    let mut w = LocalVector::<i32, u32, TIGHT>::from_init_list(&[1, 2, 3, 4, 5]);
    o.put(w.get_capacity());
    w.push_back(6);
    o.put(w.get_capacity());
    let e = LocalVector::<i32, u32, TIGHT>::from_init_list(&[]);
    o.put(e.get_capacity());
    o.put(e.ptr_const().is_null());
}

#[test]
fn capacity_matches_cpp() {
    let mut o = Out::new(UNIT);
    capacity_run::<false>(&mut o);
    capacity_run::<true>(&mut o);
    o.check("capacity", 0);
}

// --- errors and crashes ------------------------------------------------------------------

#[test]
fn error_messages_match_cpp() {
    install();
    take_errors();
    let g = golden(UNIT, "error_messages");
    let e = as_list(&g["value"]);
    let mut v = LocalVector::<i32>::from_init_list(&[10, 20, 30]);
    v.remove_at(3);
    v.remove_at(u32::MAX);
    v.remove_at_unordered(5);
    v.insert(5, 7);
    v.insert(-1i32 as u32, 7);
    let r0 = v.size();
    let r1 = v.erase(&99);
    let r2 = v.erase_unordered(&99);
    let r3 = v.erase_multiple_unordered(&99);
    let mut w = TightLocalVector::<u8, u64>::new();
    w.push_back(1);
    w.remove_at(1);
    w.insert(3, 2);
    let r4 = w.size();
    assert_eq!(r0 as u64, as_u64(&e[0]));
    assert_eq!(r1, as_bool(&e[1]));
    assert_eq!(r2, as_bool(&e[2]));
    assert_eq!(r3 as u64, as_u64(&e[3]));
    assert_eq!(r4, as_u64(&e[4]));
    assert_eq!(take_errors(), recs_of(&e[5]));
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
        "crash_index_const" => {
            let v = LocalVector::<i32>::from_init_list(&[1, 2, 3]);
            let c = &v;
            let _ = std::hint::black_box(c[std::hint::black_box(3)]);
        }
        "crash_index_mut" => {
            let mut v = LocalVector::<i32>::from_init_list(&[1, 2, 3]);
            v[std::hint::black_box(u32::MAX)] = 4;
        }
        "crash_index_empty" => {
            let v = LocalVector::<i32>::new();
            let _ = std::hint::black_box(v[std::hint::black_box(0)]);
        }
        c => panic!("unknown case {c}"),
    }
    println!("RETURNED");
}

#[test]
fn crash_bad_unsigned_index_matches_cpp() {
    for case in ["crash_index_const", "crash_index_mut", "crash_index_empty"] {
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

// --- fixed script with the tracked type ---------------------------------------------------

#[test]
fn tracked_script_matches_cpp() {
    install();
    take_errors();
    reset_ids();
    let g = golden(UNIT, "tracked_script");
    let exp = as_list(&g["value"]);
    let mut k = 0;
    // A step: its name, the lifecycle events and the engine errors since the previous one.
    macro_rules! step {
        ($what:expr) => {{
            let e = as_list(&exp[k]);
            assert_eq!(as_string(&e[0]), $what, "step {k}");
            assert_eq!(take_life(), strings_of(&e[1]), "{}: lifecycle", $what);
            assert_eq!(take_errors(), recs_of(&e[2]), "{}: errors", $what);
            k += 1;
        }};
    }
    // `{ name, a.erase(Tracked(v)), take_life() }`: the temporary dies after the list.
    macro_rules! erase_step {
        ($name:expr, $tmp:expr, $call:expr) => {{
            let e = as_list(&exp[k]);
            assert_eq!(as_string(&e[0]), $name);
            let tmp = $tmp;
            let r: i64 = $call(&tmp);
            match e[1]["t"].as_str() {
                Some("bool") => assert_eq!(r != 0, as_bool(&e[1]), "{}", $name),
                _ => assert_eq!(r, as_int(&e[1]), "{}", $name),
            }
            assert_eq!(take_life(), strings_of(&e[2]), "{}: lifecycle", $name);
            k += 1;
            drop(tmp);
        }};
    }
    {
        let mut a = LocalVector::<Tracked>::new();
        a.push_back(Tracked::make(1));
        a.push_back(Tracked::make(2));
        a.push_back(Tracked::make(3));
        step!("push_back x3 (rvalues, growth)");
        let t = Tracked::make(4);
        step!("make t");
        a.push_back_copy(&t);
        step!("push_back lvalue (copy)");
        a.insert(1, Tracked::make(9));
        step!("insert in the middle");
        a.insert(a.size(), Tracked::make(10));
        step!("insert at the end");
        a.insert(42, Tracked::make(11));
        step!("insert out of bounds");
        a.remove_at(0);
        step!("remove_at first");
        a.remove_at_unordered(1);
        step!("remove_at_unordered");
        a.remove_at(a.size() - 1);
        step!("remove_at last");
        a.remove_at(17);
        step!("remove_at out of bounds");
        {
            let e = as_list(&exp[k]);
            assert_eq!(as_string(&e[0]), "values");
            assert_eq!(contents_hash(&a), as_u64(&e[1]));
            assert_eq!(a.size() as u64, as_u64(&e[2]));
            k += 1;
        }
        a.push_back(Tracked::make(2));
        a.push_back(Tracked::make(2));
        a.push_back(Tracked::make(5));
        step!("push_back 2, 2, 5");
        erase_step!("erase 2", Tracked::make(2), |t: &Tracked| a.erase(t) as i64);
        erase_step!(
            "erase_unordered 5",
            Tracked::make(5),
            |t: &Tracked| a.erase_unordered(t) as i64
        );
        erase_step!(
            "erase_multiple_unordered 2",
            Tracked::make(2),
            |t: &Tracked| a.erase_multiple_unordered(t) as i64
        );
        a.resize(1);
        step!("resize shrink");
        a.resize(4);
        step!("resize grow (constructs)");
        a.resize_initialized(5);
        step!("resize_initialized");
        a[0] = Tracked::make(8);
        a[1] = Tracked::make(6);
        a[2] = Tracked::make(7);
        step!("move assignments through operator[]");
        a.reverse();
        step!("reverse");
        a.sort();
        step!("sort");
        a.ordered_insert(Tracked::make(5));
        step!("ordered_insert");
        {
            let e = as_list(&exp[k]);
            assert_eq!(as_string(&e[0]), "values");
            assert_eq!(contents_hash(&a), as_u64(&e[1]));
            assert_eq!(a.size() as u64, as_u64(&e[2]));
            k += 1;
        }
        let mut b = a.clone();
        step!("copy constructor");
        let mut c = LocalVector::take(&mut b);
        step!("move constructor");
        b.assign_span(a.span());
        step!("operator=(Span)");
        b.clone_from(&c);
        step!("operator=(const LocalVector &)");
        c.assign_move(&mut a);
        step!("operator=(LocalVector &&)");
        {
            let mut vec = Vector::<Tracked>::new();
            vec.push_back(Tracked::make(30));
            vec.push_back(Tracked::make(31));
            step!("Vector built");
            b.assign_vector(&vec);
            step!("operator=(Vector &&)");
        }
        step!("Vector destroyed");
        let d_list = [Tracked::make(40), Tracked::make(41)];
        let mut d = LocalVector::<Tracked>::from_init_list(&d_list);
        let [l0, l1] = d_list;
        drop(l1);
        drop(l0);
        step!("initializer_list constructor");
        let mut e = LocalVector::<Tracked>::from_span(d.span());
        step!("Span constructor");
        e.clear();
        step!("clear");
        d.reset();
        step!("reset");
        {
            let s = as_list(&exp[k]);
            assert_eq!(as_string(&s[0]), "sizes");
            assert_eq!(
                [
                    b.size() as u64,
                    c.size() as u64,
                    d.size() as u64,
                    e.size() as u64,
                    d.get_capacity() as u64
                ],
                [
                    as_u64(&s[1]),
                    as_u64(&s[2]),
                    as_u64(&s[3]),
                    as_u64(&s[4]),
                    as_u64(&s[5])
                ]
            );
            k += 1;
        }
        // End of scope: destruction in reverse order of declaration.
        drop(e);
        drop(d);
        drop(c);
        drop(b);
        drop(t);
        drop(a);
    }
    step!("end of scope");
    assert_eq!(k, exp.len());
}

// --- random sequences ---------------------------------------------------------------------

fn put_state<T: Elem>(o: &mut Out, h: &[LocalVector<T>; 4]) {
    for v in h {
        o.put(v.size());
        o.put(v.get_capacity());
        o.put(contents_hash(v));
    }
}

/// One random operation on the handles (op in [0, 20)).
fn random_op<T: Elem>(o: &mut Out, h: &mut [LocalVector<T>; 4], r: &mut Rng) -> usize {
    let op = r.next() % 20;
    let a = r.next();
    let b = r.next();
    let i = (a % 4) as usize;
    let j = ((a >> 8) % 4) as usize;
    let v = ((b >> 16) % 23) as i32;
    // A position in [-1, size + 1] (as uint32_t: invalid at both ends).
    let pos = (((b >> 32) % (h[i].size() as u64 + 3)) as i64 - 1) as u32;
    o.row(&(op, i, j, v, pos));
    o.put(op as i64);
    let mut ret: i64 = -1;
    match op {
        0 => h[i].push_back(T::make(v)),
        1 => {
            let t = T::make(v);
            h[i].push_back_copy(&t);
        }
        2 => h[i].insert(pos, T::make(v)),
        3 => h[i].remove_at(pos),
        4 => h[i].remove_at_unordered(pos),
        5 => ret = h[i].erase(&T::make(v)) as i64,
        6 => ret = h[i].erase_unordered(&T::make(v)) as i64,
        7 => ret = h[i].erase_multiple_unordered(&T::make(v)) as i64,
        8 => {
            let prev = h[i].size();
            let n = (b % 40) as u32;
            h[i].resize(n);
            if T::IS_INT {
                for k in prev..n {
                    h[i][k] = T::make((k * 7) as i32 + v);
                }
            }
        }
        9 => h[i].resize_initialized((b % 40) as u32),
        10 => h[i].clear(),
        11 => h[i].reset(),
        12 => h[i].reverse(),
        13 => h[i].sort(),
        14 => h[i].ordered_insert(T::make(v)),
        15 => {
            let size = h[i].size() as i64;
            let from = ((b >> 40) % (2 * size as u64 + 5)) as i64 - size - 2;
            ret = h[i].find(&T::make(v), from);
            o.put(h[i].has(&T::make(v)));
        }
        16 => {
            if i == j {
                o.tok("skip");
            } else {
                let (src, dst) = two(h, j, i);
                dst.assign_span(src.span());
            }
        }
        17 => {
            if i == j {
                o.tok("skip");
            } else {
                let (src, dst) = two(h, j, i);
                dst.assign_move(src);
            }
        }
        18 => {
            let mut t = h[j].clone();
            h[i].assign_move(&mut t);
        }
        19 => {
            let list = [T::make(v), T::make(v + 1), T::make(v + 2)];
            let mut t = LocalVector::<T>::from_init_list(&list);
            h[i].assign_move(&mut t);
            drop(t);
            let [l0, l1, l2] = list;
            drop(l2);
            drop(l1);
            drop(l0);
        }
        _ => unreachable!(),
    }
    o.put(ret);
    let errors = take_errors().len();
    o.put(errors as i64);
    put_state(o, h);
    errors
}

/// Two distinct handles: `(&mut h[a], &mut h[b])`.
fn two<T>(
    h: &mut [LocalVector<T>; 4],
    a: usize,
    b: usize,
) -> (&mut LocalVector<T>, &mut LocalVector<T>) {
    assert_ne!(a, b);
    if a < b {
        let (l, r) = h.split_at_mut(b);
        (&mut l[a], &mut r[0])
    } else {
        let (l, r) = h.split_at_mut(a);
        (&mut r[0], &mut l[b])
    }
}

fn random_case<T: Elem>(name: &str, steps: usize, seed: u64) {
    install();
    take_errors();
    let mut o = Out::new(UNIT);
    let mut errors = 0;
    {
        let mut h: [LocalVector<T>; 4] = Default::default();
        let mut r = Rng(seed);
        for _ in 0..steps {
            errors += random_op(&mut o, &mut h, &mut r);
        }
    }
    if !T::IS_INT {
        for e in take_life() {
            o.tok(e);
        }
    }
    o.check(name, errors);
}

#[test]
fn random_int_matches_cpp() {
    random_case::<i32>("random_int", 3000, 2027);
}

#[test]
fn random_tracked_matches_cpp() {
    reset_ids();
    random_case::<Tracked>("random_tracked", 800, 1613);
}

// --- uint64_t index, iterators, to_byte_array ---------------------------------------------

#[test]
fn misc_matches_cpp() {
    let mut o = Out::new(UNIT);
    let mut w = TightLocalVector::<u8, u64>::new();
    for k in 0..20u32 {
        w.push_back((k * 13) as u8);
        o.put(w.get_capacity());
    }
    w.insert(3, 200);
    w.remove_at(0);
    w.remove_at_unordered(2);
    o.put(w.size());
    o.put(w.find(&200, 0));
    o.put(w.find(&26, -5));
    o.put(w.find(&13, -100));
    o.put(w.erase_multiple_unordered(&26));
    for k in 0..w.size() {
        o.put(w[k]);
    }
    let wb = w.to_byte_array();
    o.put(wb.size());
    for k in 0..wb.size() {
        o.put(wb[k]);
    }
    let mut v = LocalVector::<i32>::from_init_list(&[5, -3, 8, 1]);
    let vb = v.to_byte_array();
    o.put(vb.size());
    for k in 0..vb.size() {
        o.put(vb[k]);
    }
    let empty = LocalVector::<i32>::new();
    o.put(empty.to_byte_array().size());
    let mut sum: i64 = 0;
    for x in v.as_mut_slice() {
        *x *= 2;
    }
    for x in v.as_slice() {
        sum += *x as i64;
    }
    o.put(sum);
    let (b, e) = (v.begin(), v.end());
    // SAFETY: both point into the block of `v`.
    o.put(unsafe { e.as_ptr().offset_from(b.as_ptr()) } as i64);
    let cv = &v;
    let (cb, ce) = (cv.begin_const(), cv.end_const());
    // SAFETY: as above.
    o.put(unsafe { ce.as_ptr().offset_from(cb.as_ptr()) } as i64);
    let mut it = v.begin();
    it.inc();
    // SAFETY: elements of `v`.
    o.put(unsafe { *it.get() });
    it.dec();
    // SAFETY: as above.
    o.put(unsafe { *it.get() });
    o.put(it == v.begin());
    o.put(it != v.end());
    let cv = &v;
    let mut cit = cv.end_const();
    cit.dec();
    // SAFETY: the last element of `v`.
    o.put(unsafe { *cit.get() });
    o.put(
        LocalVector_Iterator::<i32>::default() == LocalVector_Iterator::new(std::ptr::null_mut()),
    );
    let cit2 = cit.clone();
    o.put(cit2 == cit);
    let _: LocalVector_ConstIterator<i32> = cit2;
    let empty_mut = &mut LocalVector::<i32>::new();
    o.put(empty_mut.begin() == empty_mut.end());
    o.put(v.span().size());
    o.put(v.span().as_slice()[2]);
    let mut s = LocalVector::<i32>::from_init_list(&[4, 2, 9, 1, 7]);
    s.sort_custom::<Comparator<i32>>();
    for k in 0..s.size() {
        o.put(s[k]);
    }
    s.ordered_insert(5);
    s.ordered_insert(0);
    s.ordered_insert(10);
    for k in 0..s.size() {
        o.put(s[k]);
    }
    o.put(<LocalVector<i32> as is_zero_constructible>::VALUE);
    o.put(size_of::<LocalVector<i32>>() as u64);
    o.put(size_of::<TightLocalVector<u8, u64>>() as u64);
    o.check("misc", 0);
}

// --- C++ TEST_CASEs (tests/core/templates/test_local_vector.cpp) --------------------------

// @godot-test: [LocalVector] List Initialization.
#[test]
fn cpp_doctest_list_initialization() {
    let vector = LocalVector::<i32>::from_init_list(&[0, 1, 2, 3, 4]);

    assert!(vector.size() == 5);
    assert!(vector[0] == 0);
    assert!(vector[1] == 1);
    assert!(vector[2] == 2);
    assert!(vector[3] == 3);
    assert!(vector[4] == 4);
}

// @godot-test: [LocalVector] Push Back.
#[test]
fn cpp_doctest_push_back() {
    let mut vector = LocalVector::<i32>::new();
    vector.push_back(0);
    vector.push_back(1);
    vector.push_back(2);
    vector.push_back(3);
    vector.push_back(4);

    assert!(vector[0] == 0);
    assert!(vector[1] == 1);
    assert!(vector[2] == 2);
    assert!(vector[3] == 3);
    assert!(vector[4] == 4);
}

// @godot-test: [LocalVector] Find, has.
#[test]
fn cpp_doctest_find_has() {
    let mut vector = LocalVector::<i32>::new();
    vector.push_back(3);
    vector.push_back(1);
    vector.push_back(4);
    vector.push_back(0);
    vector.push_back(2);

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

// @godot-test: [LocalVector] Remove.
#[test]
fn cpp_doctest_remove() {
    let mut vector = LocalVector::<i32>::new();
    vector.push_back(0);
    vector.push_back(1);
    vector.push_back(2);
    vector.push_back(3);
    vector.push_back(4);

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

// @godot-test: [LocalVector] Remove Unordered.
#[test]
fn cpp_doctest_remove_unordered() {
    let mut vector = LocalVector::<i32>::new();
    vector.push_back(0);
    vector.push_back(1);
    vector.push_back(2);
    vector.push_back(3);
    vector.push_back(4);

    assert!(vector.size() == 5);

    vector.remove_at_unordered(0);

    assert!(vector.size() == 4);

    assert!(vector.find(&0, 0) == -1);
    assert!(vector.find(&1, 0) != -1);
    assert!(vector.find(&2, 0) != -1);
    assert!(vector.find(&3, 0) != -1);
    assert!(vector.find(&4, 0) != -1);

    // Now the vector is no more ordered.
    let i = vector.find(&3, 0) as u32;
    vector.remove_at_unordered(i);

    assert!(vector.size() == 3);

    assert!(vector.find(&3, 0) == -1);
    assert!(vector.find(&1, 0) != -1);
    assert!(vector.find(&2, 0) != -1);
    assert!(vector.find(&4, 0) != -1);

    let i = vector.find(&2, 0) as u32;
    vector.remove_at_unordered(i);

    assert!(vector.size() == 2);

    assert!(vector.find(&2, 0) == -1);
    assert!(vector.find(&1, 0) != -1);
    assert!(vector.find(&4, 0) != -1);

    let i = vector.find(&4, 0) as u32;
    vector.remove_at_unordered(i);

    assert!(vector.size() == 1);

    assert!(vector.find(&4, 0) == -1);
    assert!(vector.find(&1, 0) != -1);

    // Remove the last one.
    vector.remove_at_unordered(0);

    assert!(vector.is_empty());
    assert!(vector.size() == 0);
}

// @godot-test: [LocalVector] Erase Unordered.
#[test]
fn cpp_doctest_erase_unordered() {
    let mut vector = LocalVector::<i32>::new();
    vector.push_back(1);
    vector.push_back(3);
    vector.push_back(0);
    vector.push_back(2);
    vector.push_back(4);

    assert!(vector.find(&1, 0) == 0);

    vector.erase_unordered(&1);

    assert!(vector.find(&1, 0) == -1);
    assert!(vector.size() == 4);
    assert!(vector[0] == 4);
}

// @godot-test: [LocalVector] Erase.
#[test]
fn cpp_doctest_erase() {
    let mut vector = LocalVector::<i32>::new();
    vector.push_back(1);
    vector.push_back(3);
    vector.push_back(0);
    vector.push_back(2);
    vector.push_back(4);

    assert!(vector.find(&2, 0) == 3);

    vector.erase(&2);

    assert!(vector.find(&2, 0) == -1);
    assert!(vector.size() == 4);
}

// @godot-wait: [LocalVector] Size / Resize / Reserve. -- core/string/print_string, core/os/os : calls LocalVector::reserve(3), whose WARN_VERBOSE waits for OS

/// `invert()` (`#ifndef DISABLE_DEPRECATED`) is `reverse()`.
#[cfg(feature = "deprecated")]
#[test]
#[allow(deprecated)]
fn invert_is_reverse() {
    let mut a = LocalVector::<i32>::from_init_list(&[1, 2, 3, 4, 5]);
    let mut b = LocalVector::<i32>::from_init_list(&[1, 2, 3, 4, 5]);
    a.invert();
    b.reverse();
    assert_eq!(a.as_slice(), b.as_slice());
    assert_eq!(a.as_slice(), &[5, 4, 3, 2, 1]);
}
