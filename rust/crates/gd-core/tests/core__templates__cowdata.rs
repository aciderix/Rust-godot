//! Parity tests for unit core/templates/cowdata (no C++ TEST_CASE targets CowData directly:
//! it is tested through Vector and String).
//!
//! Goldens: port/golden/core__templates__cowdata/, from the standalone C++ oracle
//! port/oracle/standalone/core__templates__cowdata.cpp, which this file mirrors step for step:
//! the same operations in the same order of evaluation (C++17: the right operand of `=` first;
//! braced lists left to right; temporaries and arrays destroyed in reverse order of
//! construction). The random sequences (`gd_parity::stream`) record, after each operation, its
//! result, the number of engine errors, and the size, capacity, reference count and contents of
//! the 4 handles. The tracked element logs its constructions, copies, assignments and
//! destructions. C++ moves have no Rust counterpart (bytes are moved, a moved-from value is
//! never dropped): the C++ tracked type does not log them nor the destruction of a moved-from
//! object.
// @godot-unit: core/templates/cowdata

use gd_core::core_globals::CoreGlobals;
use gd_core::error::Error;
use gd_core::error::error_macros::{ErrorHandlerList, ErrorHandlerType, add_error_handler};
use gd_core::os::memory::{Memory, is_trivially_copyable, memnew_result};
use gd_core::templates::cowdata::CowData;
use gd_core::templates::safe_refcount::SafeNumeric;
use gd_core::templates::span::Span;
use gd_core::typedefs::is_zero_constructible;
use gd_parity::stream::{Out, Rng};
use gd_parity::{Value, as_bool, as_int, as_list, as_string, as_u64, golden};
use std::cell::{Cell, RefCell};
use std::sync::Mutex;

const UNIT: &str = "core/templates/cowdata";
const CHILD_ENV: &str = "GD_COWDATA_CHILD";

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
fn reset_ids() {
    NEXT_ID.with(|n| n.set(1));
    let _ = take_life();
}

/// `Tracked` of the oracle: `Tracked(int)` is `make`, `Tracked()` is `Default`, the copy
/// constructor is `Clone::clone`, the copy assignment `Clone::clone_from`.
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
// SAFETY: not trivially copyable (user copy constructor in C++): copied with `Clone`.
unsafe impl is_trivially_copyable for Tracked {
    const VALUE: bool = false;
}
// SAFETY: `VALUE == false`: never zero-filled.
unsafe impl is_zero_constructible for Tracked {
    const VALUE: bool = false;
}
gd_core::memnew_result_primary!(Tracked);

/// The element types of the sequences (`int` and `Tracked`).
trait Elem:
    Clone + Default + is_trivially_copyable + is_zero_constructible + memnew_result + std::fmt::Debug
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

// --- random sequences ---------------------------------------------------------------------

/// FNV-1a 64 of the values (`int32` little-endian bytes).
fn contents_hash<T: Elem>(c: &CowData<T>) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for i in 0..c.size() {
        let v = c.get(i).value_of() as u32;
        for k in 0..4 {
            h = (h ^ ((v >> (8 * k)) & 0xff) as u64).wrapping_mul(0x100000001b3);
        }
    }
    h
}

fn put_state<T: Elem>(o: &mut Out, h: &[CowData<T>; 4]) {
    for c in h {
        o.put(c.size());
        o.put(c.capacity());
        o.put(c.refcount());
        o.put(contents_hash(c));
    }
}

/// `h[i]` writable and `h[j]` readable, `i != j`.
fn pair<T>(h: &mut [CowData<T>; 4], i: usize, j: usize) -> (&mut CowData<T>, &CowData<T>) {
    assert_ne!(i, j);
    if i < j {
        let (l, r) = h.split_at_mut(j);
        (&mut l[i], &r[0])
    } else {
        let (l, r) = h.split_at_mut(i);
        (&mut r[0], &l[j])
    }
}

/// `h[i]` and `h[j]` both writable, `i != j`.
fn pair_mut<T>(h: &mut [CowData<T>; 4], i: usize, j: usize) -> (&mut CowData<T>, &mut CowData<T>) {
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

/// One random operation (`random_op` of the oracle).
fn random_op<T: Elem>(o: &mut Out, h: &mut [CowData<T>; 4], r: &mut Rng, total_errors: &mut usize) {
    let op = r.next() % 18;
    let a = r.next();
    let b = r.next();
    let i = (a % 4) as usize;
    let j = ((a >> 8) % 4) as usize;
    let v = b as u32 as i32;
    // A position in [-1, size + 1]: invalid at both ends.
    let pos = ((b >> 32) % (h[i].size() as u64 + 3)) as i64 - 1;
    o.row(&(op, i, j, v, pos));
    o.put(op as i64);
    let mut ret: i64 = -1;
    match op {
        0 => ret = err(h[i].push_back(T::make(v))),
        1 => ret = err(h[i].insert(pos, T::make(v))),
        2 => h[i].remove_at(pos),
        3 => h[i].set(pos, &T::make(v)),
        4 => ret = err(h[i].resize::<true>((b % 40) as i64 - 2)),
        5 => {
            if !T::IS_INT {
                o.tok("skip");
            } else {
                let prev = h[i].size();
                let n = (b % 40) as i64;
                ret = err(h[i].resize::<false>(n));
                for k in prev..n {
                    h[i].set(k, &T::make((k * 7 + v as i64) as i32));
                }
            }
        }
        6 => h[i].clear(),
        7 => {
            // `h[i] = h[j]`: a self assignment does nothing.
            if i != j {
                let (x, y) = pair(h, i, j);
                x.assign(y);
            }
        }
        8 => {
            // `h[i] = std::move(h[j])`: a self move does nothing.
            if i != j {
                let (x, y) = pair_mut(h, i, j);
                x.assign_move(y);
            }
        }
        9 => {
            if i == j {
                // A span inside the array itself.
                // SAFETY: the array's own elements; `append` resolves them again on growth.
                let sp = unsafe { Span::from_raw(h[i].ptr(), h[i].size() as u64) };
                ret = err(h[i].append(sp));
            } else {
                let (x, y) = pair(h, i, j);
                ret = err(x.append(y.span()));
            }
        }
        10 => {
            if i == j {
                o.tok("skip");
            } else {
                let (x, y) = pair(h, i, j);
                ret = err(x.append_cowdata(y));
            }
        }
        11 => {
            if h[i].size() > 0 {
                // `h[i].ptrw()[0] = make<T>(v)`: the right operand first.
                let val = T::make(v);
                // SAFETY: the first element of our (sole) array.
                unsafe { (*h[i].ptrw()).clone_from(&val) };
                drop(val);
            } else {
                o.tok("empty");
            }
        }
        12 => {
            if pos >= 0 && pos < h[i].size() {
                // `h[i].get_m(pos) = make<T>(v)`: the right operand first.
                let val = T::make(v);
                h[i].get_m(pos).clone_from(&val);
                drop(val);
            } else {
                o.tok("skip");
            }
        }
        13 => {
            let mut t = h[j].clone();
            o.put(t.refcount());
            h[i].assign_move(&mut t);
            drop(t);
        }
        14 => {
            let t = CowData::take(&mut h[j]);
            h[i].assign(&t);
            drop(t);
        }
        15 => {
            // `h[i] = CowData<T>({ ... })`: the list left to right; then the temporary
            // CowData, then the list's array (in reverse order) are destroyed.
            let init = [
                T::make(v),
                T::make(v.wrapping_add(1)),
                T::make(v.wrapping_add(2)),
            ];
            let mut t = CowData::from_init_list(&init);
            h[i].assign_move(&mut t);
            drop(t);
            let [e0, e1, e2] = init;
            drop(e2);
            drop(e1);
            drop(e0);
        }
        16 => {
            let mut t = CowData::from_span(h[j].span());
            h[i].assign_move(&mut t);
            drop(t);
        }
        17 => {
            if pos >= 0 && pos < h[i].size() {
                o.put(h[i].get(pos).value_of() as i64);
            } else {
                o.tok("skip");
            }
        }
        _ => unreachable!(),
    }
    o.put(ret);
    let n = take_errors().len();
    *total_errors += n;
    o.put(n as i64);
    put_state(o, h);
}

fn random_case<T: Elem>(name: &str, steps: usize, seed: u64) {
    install();
    let _ = take_errors();
    let mut o = Out::new(UNIT);
    let mut total = 0;
    {
        let mut h: [CowData<T>; 4] = Default::default();
        let mut r = Rng(seed);
        for _ in 0..steps {
            random_op(&mut o, &mut h, &mut r, &mut total);
        }
        // `CowData<T> h[4]` is destroyed in reverse order.
        let [h0, h1, h2, h3] = h;
        drop(h3);
        drop(h2);
        drop(h1);
        drop(h0);
    }
    o.row(&"(lifecycle)");
    if !T::IS_INT {
        for e in take_life() {
            o.tok(e);
        }
    }
    total += take_errors().len();
    o.check(name, total);
}

#[test]
fn random_int_matches_cpp() {
    random_case::<i32>("random_int", 3000, 2026);
}

#[test]
fn random_tracked_matches_cpp() {
    reset_ids();
    random_case::<Tracked>("random_tracked", 600, 1612);
}

// --- fixed script with the tracked type ---------------------------------------------------

#[test]
fn tracked_script_matches_cpp() {
    install();
    let _ = take_errors();
    reset_ids();
    let mut steps: Vec<(String, Vec<String>, Vec<String>)> = Vec::new();
    let mut step = |what: &str| {
        steps.push((what.to_owned(), take_life(), take_errors()));
    };
    {
        let mut a = CowData::<Tracked>::new();
        let _ = a.push_back(Tracked::make(1));
        let _ = a.push_back(Tracked::make(2));
        let _ = a.push_back(Tracked::make(3));
        step("push_back x3");
        let mut b = a.clone();
        step("copy construct (shared)");
        b.set(1, &Tracked::make(9));
        step("set on a shared buffer (fork)");
        let _ = a.insert(1, Tracked::make(5));
        step("insert (sole owner)");
        a.remove_at(0);
        step("remove_at");
        let _ = a.resize::<true>(6);
        step("resize<true> grow");
        let _ = a.resize::<true>(2);
        step("resize<true> shrink");
        let mut c = CowData::<Tracked>::new();
        let _ = c.append(a.span());
        step("append span into empty");
        // SAFETY: the array's own elements; `append` resolves them again on growth.
        let own = unsafe { Span::from_raw(c.ptr(), c.size() as u64) };
        let _ = c.append(own);
        step("append own span");
        a.assign(&c);
        step("copy assign");
        b.clear();
        step("clear");
        let mut d = CowData::take(&mut c);
        step("move construct");
        d.remove_at(1);
        step("remove_at on a shared buffer (fork)");
        let _ = d.append_cowdata(&a);
        step("append CowData");
        let init = [Tracked::make(7), Tracked::make(8)];
        let mut e = CowData::from_init_list(&init);
        let [i0, i1] = init;
        drop(i1);
        drop(i0);
        step("initializer_list");
        let mut f = CowData::from_span(e.span());
        step("span constructor");
        e.assign_move(&mut f);
        step("move assign");
        d.ptrw();
        step("ptrw (sole owner)");
        let mut g = d.clone();
        let val = Tracked::make(4);
        g.get_m(0).clone_from(&val);
        drop(val);
        step("get_m on a shared buffer (fork)");
        // Locals are destroyed in reverse order of declaration, as in C++.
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

// --- errors and crashes ---------------------------------------------------------------------

#[test]
fn error_messages_match_cpp() {
    install();
    let _ = take_errors();
    let mut c = CowData::from_init_list(&[1, 2, 3]);
    c.set(5, &0);
    c.set(-1, &0);
    c.remove_at(3);
    c.remove_at(-1);
    let e1 = c.insert(5, 0);
    let e2 = c.insert(-1, 0);
    let e3 = c.resize::<true>(-1);
    let e4 = c.resize::<false>(-5);
    let g = golden(UNIT, "error_messages");
    let e = as_list(&g["value"]);
    assert_eq!(
        [err(e1), err(e2), err(e3), err(e4), c.size()],
        [
            as_int(&e[0]),
            as_int(&e[1]),
            as_int(&e[2]),
            as_int(&e[3]),
            as_int(&e[4])
        ]
    );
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
        "crash_get_past_end" => {
            let c = CowData::from_init_list(&[1, 2, 3]);
            let _ = c.get(std::hint::black_box(3));
        }
        "crash_get_m_negative" => {
            let mut c = CowData::from_init_list(&[1, 2, 3]);
            let _ = c.get_m(std::hint::black_box(-1));
        }
        "crash_get_empty" => {
            let c = CowData::<i32>::new();
            let _ = c.get(std::hint::black_box(0));
        }
        c => panic!("unknown case {c}"),
    }
    println!("RETURNED");
}

#[test]
fn crash_bad_index_matches_cpp() {
    for case in [
        "crash_get_past_end",
        "crash_get_m_negative",
        "crash_get_empty",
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

// --- layout and capacity policy ------------------------------------------------------------

#[test]
fn layout_matches_cpp() {
    let g = golden(UNIT, "layout");
    let e = as_list(&g["value"]);
    type C = CowData<i32>;
    let got = [
        C::REF_COUNT_OFFSET as u64,
        C::CAPACITY_OFFSET as u64,
        C::SIZE_OFFSET as u64,
        C::DATA_OFFSET as u64,
        C::MAX_INT,
        size_of::<C>() as u64,
        size_of::<SafeNumeric<u64>>() as u64,
        Memory::MAX_ALIGN as u64,
    ];
    let exp: Vec<u64> = e[..8].iter().map(as_u64).collect();
    assert_eq!(got.to_vec(), exp);
    assert_eq!(<C as is_zero_constructible>::VALUE, as_bool(&e[8]));
}

const CAPS: [u64; 22] = [
    0,
    1,
    2,
    3,
    4,
    5,
    7,
    8,
    9,
    15,
    16,
    17,
    100,
    1000,
    4294967295,
    4294967296,
    9223372036854775807,
    9223372036854775808,
    12297829382473034410,
    18446744073709551613,
    18446744073709551614,
    18446744073709551615,
];

#[test]
fn capacity_policy_matches_cpp() {
    type C = CowData<i32>;
    let g = golden(UNIT, "capacity_policy");
    let e = as_list(&g["value"]);
    let grow: Vec<u64> = CAPS.iter().map(|&p| C::grow_capacity(p)).collect();
    let mut next = Vec::new();
    let mut smaller = Vec::new();
    for &p in &CAPS {
        for &s in &CAPS {
            next.push(C::next_capacity(p, s));
            smaller.push(C::smaller_capacity(p, s));
        }
    }
    let list = |v: &Value| as_list(v).iter().map(as_u64).collect::<Vec<u64>>();
    assert_eq!(grow, list(&e[0]));
    assert_eq!(next, list(&e[1]));
    assert_eq!(smaller, list(&e[2]));
}

// --- undefined behavior of the C++ (ADR-0024) ----------------------------------------------

/// A capacity whose size in bytes overflows `size_t`: the C++ allocates a wrapped (too small)
/// block and writes past it (UB); the Rust panics (ADR-0024).
#[test]
#[should_panic(
    expected = "CowData: the size in bytes of 4611686018427387904 elements overflows size_t"
)]
fn capacity_overflowing_size_t_panics() {
    let mut c = CowData::<u32>::new();
    let _ = c.resize::<true>(1 << 62);
}
