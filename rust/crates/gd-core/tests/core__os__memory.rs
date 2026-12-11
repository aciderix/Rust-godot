//! Parity tests for unit core/os/memory.
//! Goldens: port/golden/core__os__memory/ from the standalone C++ oracle
//! port/oracle/standalone/core__os__memory.cpp (memory.cpp compiled unchanged, default
//! build with DEBUG_ENABLED: exact counter deltas of each direct call, ADR-0020), and its
//! variants:
//! - core__os__memory.release.cpp (`release_*.json`, without DEBUG_ENABLED): run with
//!   `cargo test -p gd-core --no-default-features --features threads --test core__os__memory`;
//! - core__os__memory.dev.cpp (`dev_*.json`, DEV_ENABLED): `cargo test -p gd-core
//!   --features dev --test core__os__memory`.
//!
//! The C++ tree has no doctest TEST_CASE for this unit.
//!
//! ADR-0020 §3: this binary holds only this unit's tests, serialized by [`serial`], so
//! nothing else moves the global counters during a measurement. Each case starts with
//! "headroom 0" (a filler block brings the usage up to the peak), as in the oracle; steps
//! that raise the peak to ~2^62 for good (a failed realloc) run in a child process.
// @godot-unit: core/os/memory

use gd_core::core_globals::CoreGlobals;
use gd_core::error::error_macros::{
    DEV_ENABLED, ErrorHandlerList, ErrorHandlerType, add_error_handler,
};
use gd_core::os::memory::*;
use gd_core::typedefs::is_zero_constructible;
use gd_core::{memnew, memnew_allocator, memnew_arr, memnew_placement, memnew_result_primary};
use gd_parity::{Value, as_list, golden, tag};
use std::ffi::c_void;
use std::mem::MaybeUninit;
use std::sync::atomic::{AtomicI64, AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, Once};

const UNIT: &str = "core/os/memory";
/// `DEBUG_ENABLED` (feature `debug-features`) in this build.
const DEBUG: bool = cfg!(feature = "debug-features");
/// malloc/calloc/realloc fail: more than the address space.
const HUGE_SIZE: usize = 1 << 62;
const CHILD_ENV: &str = "GD_MEMORY_CHILD";

// --- golden values ------------------------------------------------------------------------

/// A decoded golden value.
#[derive(Clone, Debug, PartialEq)]
enum J {
    I(i128),
    B(bool),
    S(String),
    L(Vec<J>),
}

fn dec(v: &Value) -> J {
    match tag(v) {
        "int" => J::I(v["v"].as_str().unwrap().parse().unwrap()),
        "bool" => J::B(v["v"].as_bool().unwrap()),
        "String" => J::S(v["v"].as_str().unwrap().to_owned()),
        "Array" => J::L(as_list(v).iter().map(dec).collect()),
        t => panic!("unexpected golden type {t}"),
    }
}

fn value(case: &str) -> J {
    dec(&golden(UNIT, case)["value"])
}

fn rows(case: &str) -> Vec<J> {
    match value(case) {
        J::L(v) => v,
        j => panic!("{case}: not a list: {j:?}"),
    }
}

trait IntoJ {
    fn j(self) -> J;
}
impl IntoJ for J {
    fn j(self) -> J {
        self
    }
}
impl IntoJ for bool {
    fn j(self) -> J {
        J::B(self)
    }
}
impl IntoJ for &str {
    fn j(self) -> J {
        J::S(self.to_owned())
    }
}
impl IntoJ for Vec<J> {
    fn j(self) -> J {
        J::L(self)
    }
}
macro_rules! into_j_int {
    ($($t:ty),*) => { $(impl IntoJ for $t { fn j(self) -> J { J::I(self as i128) } })* };
}
into_j_int!(i32, i64, u32, u64, usize);

macro_rules! l {
    ($($e:expr),* $(,)?) => { J::L(vec![$(IntoJ::j($e)),*]) };
}

fn assert_rows(case: &str, got: Vec<J>) {
    let exp = rows(case);
    for (i, (g, e)) in got.iter().zip(&exp).enumerate() {
        assert_eq!(g, e, "{case}: row {i}");
    }
    assert_eq!(got.len(), exp.len(), "{case}: number of rows");
}

// --- serialization, recorded errors, events -----------------------------------------------

static LOCK: Mutex<()> = Mutex::new(());
static INSTALL: Once = Once::new();
static RECORDS: Mutex<Vec<J>> = Mutex::new(Vec::new());
static EVENTS: Mutex<Vec<J>> = Mutex::new(Vec::new());
static BASE_USAGE: AtomicU64 = AtomicU64::new(0);
static NEXT_ID: AtomicI64 = AtomicI64::new(0);

fn locked<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Records each error as the oracle does; in a child process, also prints it at once
/// (the process may die in a trap right after).
#[allow(clippy::too_many_arguments)]
fn record_handler(
    _ud: *mut c_void,
    function: &str,
    _file: &str,
    _line: i32,
    error: &str,
    message: &str,
    ed: bool,
    t: ErrorHandlerType,
) {
    let rec = l!["error", function, error, message, ed, t as i64];
    if std::env::var_os(CHILD_ENV).is_some() {
        use std::io::Write;
        let mut o = std::io::stdout().lock();
        let _ = writeln!(o, "REC {rec:?}");
        let _ = o.flush();
    }
    locked(&RECORDS).push(rec);
}

/// Serializes the tests of this binary (ADR-0020 §3) and clears the logs.
fn serial() -> MutexGuard<'static, ()> {
    INSTALL.call_once(|| {
        CoreGlobals::print_ready.store(true, Ordering::Relaxed);
        let h = Box::leak(Box::new(ErrorHandlerList {
            errfunc: Some(record_handler),
            ..Default::default()
        }));
        // SAFETY: the handler entry is leaked, so it outlives its registration.
        unsafe { add_error_handler(h) };
    });
    let g = locked(&LOCK);
    take_calls();
    take_events();
    g
}

fn take_calls() -> J {
    J::L(std::mem::take(&mut *locked(&RECORDS)))
}

fn take_events() -> J {
    J::L(std::mem::take(&mut *locked(&EVENTS)))
}

fn event(e: J) {
    locked(&EVENTS).push(e);
}

// --- counters -------------------------------------------------------------------------

#[derive(Clone, Copy)]
struct Step {
    usage: u64,
    peak: u64,
}

fn begin() -> Step {
    Step {
        usage: Memory::get_mem_usage(),
        peak: Memory::get_mem_max_usage(),
    }
}

fn deltas(s: Step) -> J {
    l![
        Memory::get_mem_usage().wrapping_sub(s.usage) as i64,
        Memory::get_mem_max_usage().wrapping_sub(s.peak) as i64
    ]
}

/// Brings the usage up to the peak (headroom 0); returns the filler block.
fn level() -> *mut c_void {
    // SAFETY: a size well below the address space.
    unsafe {
        Memory::alloc_static::<false>(
            (Memory::get_mem_max_usage() - Memory::get_mem_usage()) as usize,
            false,
        )
    }
}

fn unlevel(filler: *mut c_void) {
    // SAFETY: the block of `level`.
    unsafe { Memory::free_static(filler, false) };
}

/// # Safety
/// `p` is a block with the header.
unsafe fn header_size(p: *const c_void) -> u64 {
    unsafe {
        *((p as *const u8)
            .sub(Memory::DATA_OFFSET)
            .add(Memory::SIZE_OFFSET) as *const u64)
    }
}

/// # Safety
/// `p` is an array of `memnew_arr_template`.
unsafe fn elem_count_header(p: *const c_void) -> u64 {
    unsafe { *_get_element_count_ptr(p as *mut u8) }
}

/// # Safety
/// `p` holds `n` bytes.
unsafe fn all_zero(p: *const c_void, n: usize) -> bool {
    (0..n).all(|i| unsafe { *(p as *const u8).add(i) } == 0)
}

/// # Safety
/// `p` holds `n` writable bytes.
unsafe fn fill_pattern(p: *mut c_void, n: usize) {
    for i in 0..n {
        unsafe { *(p as *mut u8).add(i) = (i as u8).wrapping_mul(7).wrapping_add(1) };
    }
}

/// # Safety
/// `p` holds `n` bytes.
unsafe fn has_pattern(p: *const c_void, n: usize) -> bool {
    (0..n).all(|i| unsafe { *(p as *const u8).add(i) } == (i as u8).wrapping_mul(7).wrapping_add(1))
}

// --- tracked objects (the oracle's Tracked, Pod, LogAllocator) -----------------------------

fn d_now() -> i64 {
    Memory::get_mem_usage().wrapping_sub(BASE_USAGE.load(Ordering::Relaxed)) as i64
}

fn start_events() {
    BASE_USAGE.store(Memory::get_mem_usage(), Ordering::Relaxed);
    NEXT_ID.store(0, Ordering::Relaxed);
    take_events();
}

/// Each event records the usage delta since the start of the case.
#[derive(Debug)]
struct Tracked {
    v: i64,
}

impl Tracked {
    /// `explicit Tracked(int64_t p_v)`.
    fn new_v(v: i64) -> Tracked {
        event(l!["ctor_v", v, d_now()]);
        Tracked { v }
    }
}

impl Default for Tracked {
    /// `Tracked()`: the next id.
    fn default() -> Tracked {
        let v = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        event(l!["ctor", v, d_now()]);
        Tracked { v }
    }
}

impl Clone for Tracked {
    /// `Tracked(const Tracked &)`: `v + 100`.
    fn clone(&self) -> Tracked {
        event(l!["copy", self.v, d_now()]);
        Tracked { v: self.v + 100 }
    }
}

impl Drop for Tracked {
    fn drop(&mut self) {
        event(l!["dtor", self.v, d_now()]);
    }
}

#[derive(Clone, Copy, Debug, Default)]
#[repr(C)]
struct Pod {
    a: i32,
    b: i32,
}

memnew_result_primary!(Tracked, Pod);
// SAFETY: user-provided constructors: not trivial, not zero-constructible.
unsafe impl is_trivially_constructible for Tracked {
    const VALUE: bool = false;
}
// SAFETY: as above.
unsafe impl is_trivially_copyable for Tracked {
    const VALUE: bool = false;
}
// SAFETY: as above.
unsafe impl is_zero_constructible for Tracked {
    const VALUE: bool = false;
}
// SAFETY: two `int32_t`: trivial, no drop glue, zero is the default.
unsafe impl is_trivially_constructible for Pod {
    const VALUE: bool = true;
}
// SAFETY: as above.
unsafe impl is_trivially_copyable for Pod {
    const VALUE: bool = true;
}
// SAFETY: as above.
unsafe impl is_zero_constructible for Pod {
    const VALUE: bool = true;
}

struct LogAllocator;
impl Allocator for LogAllocator {
    unsafe fn alloc(size: usize) -> *mut c_void {
        event(l!["A::alloc", size, d_now()]);
        // SAFETY: caller's contract.
        unsafe { Memory::alloc_static::<false>(size, false) }
    }
    unsafe fn free(ptr: *mut c_void) {
        event(l!["A::free", d_now()]);
        // SAFETY: caller's contract.
        unsafe { Memory::free_static(ptr, false) }
    }
}

fn log_alloc_func(size: usize) -> *mut c_void {
    event(l!["allocfunc", size, d_now()]);
    // SAFETY: a small size.
    unsafe { Memory::alloc_static::<false>(size, false) }
}

// --- child processes --------------------------------------------------------------------

/// Runs `case` in a child copy of this test binary; returns its stdout lines and its
/// terminating signal (or -1).
fn in_child(case: &str) -> (Vec<String>, i32) {
    use std::os::unix::process::ExitStatusExt;
    let out = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "child_case", "--nocapture", "--test-threads=1"])
        .env(CHILD_ENV, case)
        .output()
        .unwrap();
    let lines = String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(str::to_owned)
        .collect();
    (lines, out.status.signal().unwrap_or(-1))
}

/// The text after `prefix` in the child's output lines (libtest may print before it).
fn after(lines: &[String], prefix: &str) -> Vec<String> {
    lines
        .iter()
        .filter_map(|l| l.find(prefix).map(|i| l[i + prefix.len()..].to_owned()))
        .collect()
}

/// Child side of [`in_child`] (a no-op test in the normal run).
#[test]
fn child_case() {
    let Some(case) = std::env::var_os(CHILD_ENV) else {
        return;
    };
    let _g = serial();
    match case.to_str().unwrap() {
        "realloc_fail" => println!("ROWS {:?}", realloc_fail_rows()),
        // SAFETY: the DEV_ASSERT traps before the block is used (dev builds only).
        "dev_aligned_not_power_of_2" => unsafe {
            Memory::alloc_aligned_static(16, 24);
            println!("RETURNED");
        },
        // SAFETY: as above.
        "dev_aligned_zero" => unsafe {
            Memory::alloc_aligned_static(16, 0);
            println!("RETURNED");
        },
        c => panic!("unknown case {c}"),
    }
}

// --- constants, get_aligned_address ----------------------------------------------------

#[test]
fn constants_match_cpp() {
    let exp = rows("constants");
    let got = vec![
        Memory::SIZE_OFFSET.j(),
        Memory::ELEMENT_OFFSET.j(),
        Memory::DATA_OFFSET.j(),
        Memory::MAX_ALIGN.j(),
        Memory::get_mem_available().j(),
    ];
    if cfg!(all(target_arch = "x86_64", target_os = "linux")) {
        assert_eq!(got, exp);
    } else {
        // MAX_ALIGN is alignof(max_align_t) of the target (16 on the oracle's x86_64 Linux);
        // the offsets are the same for MAX_ALIGN <= 16.
        assert_eq!(got[..3], exp[..3]);
        assert_eq!(got[4], exp[4]);
    }
    const _: () = assert!(Memory::DATA_OFFSET == 16 && Memory::ELEMENT_OFFSET == 8);
}

#[test]
#[cfg(target_pointer_width = "64")]
fn get_aligned_address_matches_cpp() {
    let got: Vec<J> = rows("get_aligned_address")
        .iter()
        .map(|r| {
            let J::L(r) = r else { panic!("row") };
            let (J::I(a), J::I(al)) = (&r[0], &r[1]) else {
                panic!("row")
            };
            l![
                *a as u64,
                *al as u64,
                Memory::get_aligned_address(*a as usize, *al as usize)
            ]
        })
        .collect();
    assert_rows("get_aligned_address", got);
    // constexpr in C++, `const fn` here.
    const A: usize = Memory::get_aligned_address(17, 16);
    assert_eq!(A, 32);
}

// --- alloc_static / alloc_static_zeroed / free_static ----------------------------------

#[test]
fn alloc_free_match_cpp() {
    if !DEBUG {
        return; // without DEBUG_ENABLED: release_alloc_matches_cpp
    }
    let _g = serial();
    let filler = level();
    let mut got = Vec::new();
    for zeroed in [false, true] {
        for pad in [false, true] {
            for n in [0usize, 1, 7, 8, 9, 16, 17, 100, 4096, 1 << 20] {
                let s = begin();
                // SAFETY: small sizes; each block is freed below.
                let p = unsafe {
                    if zeroed {
                        Memory::alloc_static_zeroed(n, pad)
                    } else {
                        Memory::alloc_static::<false>(n, pad)
                    }
                };
                let d_alloc = deltas(s);
                let hdr = unsafe { header_size(p) };
                let aligned = (p as usize).is_multiple_of(Memory::MAX_ALIGN);
                let zero = if zeroed {
                    unsafe { all_zero(p, n) }
                } else {
                    true
                };
                unsafe { fill_pattern(p, n) }; // the whole block is usable
                let s = begin();
                unsafe { Memory::free_static(p, pad) };
                got.push(l![
                    zeroed,
                    pad,
                    n,
                    d_alloc,
                    hdr,
                    aligned,
                    zero,
                    deltas(s),
                    take_calls()
                ]);
            }
        }
    }
    unlevel(filler);
    assert_rows("alloc_free", got);
}

#[test]
fn failures_match_cpp() {
    if !DEBUG {
        return; // without DEBUG_ENABLED: release_failures_match_cpp
    }
    let _g = serial();
    let filler = level();
    let got = failure_rows(true);
    unlevel(filler);
    assert_rows("failures", got);
}

/// Failures that leave the counters unchanged (with their deltas if `with_deltas`).
fn failure_rows(with_deltas: bool) -> Vec<J> {
    let mut got = Vec::new();
    let mut row = |name: &str, pad: bool, null: bool, s: Step| {
        let mut r = vec![name.j(), pad.j(), null.j()];
        if with_deltas {
            r.push(deltas(s));
        }
        r.push(take_calls());
        got.push(J::L(r));
    };
    for pad in [false, true] {
        // SAFETY: 2^62 + DATA_OFFSET does not wrap; the C library fails.
        let s = begin();
        let p = unsafe { Memory::alloc_static::<false>(HUGE_SIZE, pad) };
        row("alloc_static(2^62)", pad, p.is_null(), s);
        let s = begin();
        let p = unsafe { Memory::alloc_static_zeroed(HUGE_SIZE, pad) };
        row("alloc_static_zeroed(2^62)", pad, p.is_null(), s);
        let s = begin();
        let p = unsafe { Memory::realloc_static(core::ptr::null_mut(), HUGE_SIZE, pad) };
        row("realloc_static(nullptr, 2^62)", pad, p.is_null(), s);
        let s = begin();
        // SAFETY: null is reported, nothing is freed.
        unsafe { Memory::free_static(core::ptr::null_mut(), pad) };
        row("free_static(nullptr)", pad, true, s);
    }
    got
}

// --- realloc_static ---------------------------------------------------------------------

#[test]
fn realloc_matches_cpp() {
    if !DEBUG {
        return; // without DEBUG_ENABLED: release_realloc_matches_cpp
    }
    let _g = serial();
    let filler = level();
    let mut got = Vec::new();
    for pad in [false, true] {
        let mut row = |name: &str, s: Step, r: *mut c_void, kept: usize| {
            let null = r.is_null();
            // SAFETY: a live block with the header (debug), or null.
            let hdr = if null { 0 } else { unsafe { header_size(r) } };
            let has = null || unsafe { has_pattern(r, kept) };
            got.push(l![name, pad, null, hdr, has, deltas(s), take_calls()]);
        };
        // SAFETY: each block comes from the previous step, with the same `pad`.
        unsafe {
            let s = begin();
            let p = Memory::realloc_static(core::ptr::null_mut(), 10, pad);
            row("realloc(nullptr, 10)", s, p, 0);
            fill_pattern(p, 10);
            let s = begin();
            let p = Memory::realloc_static(p, 100, pad);
            row("realloc(10 -> 100)", s, p, 10);
            fill_pattern(p, 100);
            let s = begin();
            let p = Memory::realloc_static(p, 1 << 20, pad);
            row("realloc(100 -> 2^20)", s, p, 100);
            let s = begin();
            let p = Memory::realloc_static(p, 5, pad);
            row("realloc(2^20 -> 5)", s, p, 5);
            let s = begin();
            let p = Memory::realloc_static(p, 5, pad);
            row("realloc(5 -> 5)", s, p, 5);
            let s = begin();
            let p = Memory::realloc_static(p, 64, pad);
            row("realloc(5 -> 64)", s, p, 5);
            let s = begin();
            let p = Memory::realloc_static(p, 0, pad);
            row("realloc(64 -> 0)", s, p, 0);
        }
    }
    unlevel(filler);
    assert_rows("realloc", got);
}

/// realloc to 2^62 fails after the counters and the header were updated (memory.cpp
/// l. 135-153): the block stays valid and is freed afterwards.
fn realloc_fail_rows() -> J {
    let filler = level();
    let mut rows = Vec::new();
    for pad in [false, true] {
        // SAFETY: a 10-byte block, resized (failing: still valid) then freed.
        unsafe {
            let s = begin();
            let p = Memory::alloc_static::<false>(10, pad);
            fill_pattern(p, 10);
            rows.push(l!["alloc(10)", pad, deltas(s), take_calls()]);
            let s = begin();
            let r = Memory::realloc_static(p, HUGE_SIZE, pad);
            rows.push(l![
                "realloc(10 -> 2^62)",
                pad,
                r.is_null(),
                header_size(p),
                has_pattern(p, 10),
                deltas(s),
                take_calls()
            ]);
            let s = begin();
            Memory::free_static(p, pad);
            rows.push(l!["free", pad, deltas(s), take_calls()]);
        }
    }
    unlevel(filler);
    J::L(rows)
}

#[test]
fn realloc_fail_matches_cpp() {
    if !DEBUG {
        return; // the counters and the header only exist with DEBUG_ENABLED (release_realloc)
    }
    let J::L(exp) = value("realloc_fail") else {
        panic!("realloc_fail")
    };
    let (lines, sig) = in_child("realloc_fail");
    assert_eq!(after(&lines, "ROWS "), vec![format!("{:?}", exp[0])]);
    assert_eq!(J::I(sig as i128), exp[1], "the child must exit normally");
}

// --- alloc_aligned_static / realloc_aligned_static / free_aligned_static -------------------

#[test]
fn aligned_offsets_match_cpp() {
    let _g = serial();
    let filler = level();
    // Golden rows [alignment, residue of the malloc address, offset, aligned, deltas]: for
    // each alignment, allocate until every residue of the golden has been seen.
    let exp = rows("aligned_offsets");
    let mut expected: std::collections::BTreeMap<(u64, u64), J> = Default::default();
    for r in &exp {
        let J::L(r) = r else { panic!("row") };
        let (J::I(a), J::I(res)) = (&r[0], &r[1]) else {
            panic!("row")
        };
        expected.insert((*a as u64, *res as u64), J::L(r.clone()));
    }
    let mut got: std::collections::BTreeMap<(u64, u64), J> = Default::default();
    for a in [1usize, 2, 4, 8, 16, 32, 64, 128] {
        let want = expected.keys().filter(|(ea, _)| *ea == a as u64).count();
        let mut live = Vec::new();
        let mut seen = 0;
        for k in 0..4096 {
            if seen == want {
                break;
            }
            let s = begin();
            // SAFETY: a power of 2 and a small size; freed below.
            let p2 = unsafe { Memory::alloc_aligned_static(1 + 24 * (k % 11), a) };
            let d = deltas(s);
            live.push(p2);
            // SAFETY: the offset word before the block.
            let offset = unsafe { (p2 as *const u32).sub(1).read_unaligned() } as usize;
            let p1 = p2 as usize - offset;
            let residue = (p1 % a) as u64;
            if let std::collections::btree_map::Entry::Vacant(e) = got.entry((a as u64, residue)) {
                e.insert(l![a, residue, offset, (p2 as usize).is_multiple_of(a), d]);
                seen += 1;
            }
        }
        for p in live {
            // SAFETY: blocks of alloc_aligned_static.
            unsafe { Memory::free_aligned_static(p) };
        }
        assert_eq!(
            seen, want,
            "alignment {a}: every residue of the oracle must be seen"
        );
    }
    unlevel(filler);
    assert_eq!(got, expected);
}

#[test]
fn aligned_steps_match_cpp() {
    let _g = serial();
    let filler = level();
    let mut got = Vec::new();
    let mut row = |name: &str, s: Step, r: *mut c_void, align: usize, kept: usize| {
        let null = r.is_null();
        let aligned = null || (r as usize).is_multiple_of(align);
        // SAFETY: a live block with `kept` bytes, or null.
        let has = null || unsafe { has_pattern(r, kept) };
        got.push(l![name, null, aligned, has, deltas(s), take_calls()]);
    };
    // SAFETY: powers of 2, sizes that do not wrap; each block comes from the previous step.
    unsafe {
        let s = begin();
        let p = Memory::alloc_aligned_static(100, 32);
        row("alloc_aligned(100, 32)", s, p, 32, 0);
        fill_pattern(p, 100);
        let s = begin();
        let p = Memory::realloc_aligned_static(p, 300, 100, 64);
        row("realloc_aligned(100 -> 300, 64)", s, p, 64, 100);
        fill_pattern(p, 300);
        let s = begin();
        let p = Memory::realloc_aligned_static(p, 50, 50, 16);
        row("realloc_aligned(300 -> 50, 16)", s, p, 16, 50);
        let s = begin();
        Memory::free_aligned_static(p);
        row("free_aligned", s, core::ptr::null_mut(), 1, 0);
        let s = begin();
        let p = Memory::realloc_aligned_static(core::ptr::null_mut(), 40, 0, 8);
        row("realloc_aligned(nullptr, 40, 8)", s, p, 8, 0);
        let s = begin();
        let q = Memory::alloc_aligned_static(HUGE_SIZE, 16);
        row("alloc_aligned(2^62, 16)", s, q, 16, 0);
        let s = begin();
        let q = Memory::realloc_aligned_static(p, HUGE_SIZE, 40, 16); // frees p, returns null
        row("realloc_aligned(40 -> 2^62, 16)", s, q, 16, 0);
        let s = begin();
        let p = Memory::alloc_aligned_static(0, 4096);
        row("alloc_aligned(0, 4096)", s, p, 4096, 0);
        Memory::free_aligned_static(p);
    }
    unlevel(filler);
    assert_rows("aligned_steps", got);
}

// --- memnew / memdelete and friends ----------------------------------------------------

#[test]
fn memnew_matches_cpp() {
    if !DEBUG {
        return; // without DEBUG_ENABLED: release_memnew_matches_cpp
    }
    let _g = serial();
    let filler = level();
    start_events();
    let mut got = Vec::new();
    let mut row = |name: &str, value: i64| {
        got.push(l![name, value, d_now(), take_events(), take_calls()]);
    };

    // SAFETY: each object comes from the matching allocation.
    unsafe {
        let t = memnew!(Tracked::new_v(5));
        row("memnew(Tracked(5))", (*t).v);
        memdelete(t);
        row("memdelete", -1);
        let t = memnew!(Tracked::default());
        row("memnew(Tracked)", (*t).v);
        memdelete(t);
        row("memdelete", -1);
        memdelete(core::ptr::null_mut::<Tracked>());
        row("memdelete(nullptr)", -1);

        // `::new (...) Pod`: default-initialization leaves a trivial type uninitialized.
        let pod = memnew!(MaybeUninit::<Pod>::uninit()).cast::<Pod>();
        row("memnew(Pod)", -1);
        memdelete(pod);
        row("memdelete(Pod)", -1);

        let t = memnew_allocator!(Tracked::new_v(6), LogAllocator);
        row("memnew_allocator(Tracked(6), LogAllocator)", (*t).v);
        memdelete_allocator::<Tracked, LogAllocator>(t);
        row("memdelete_allocator<LogAllocator>", -1);
        memdelete_allocator::<Tracked, LogAllocator>(core::ptr::null_mut());
        row("memdelete_allocator<LogAllocator>(nullptr)", -1);
        let t = memnew_allocator!(Tracked::new_v(7), DefaultAllocator);
        row("memnew_allocator(Tracked(7), DefaultAllocator)", (*t).v);
        memdelete_allocator::<Tracked, DefaultAllocator>(t);
        row("memdelete_allocator<DefaultAllocator>", -1);

        let mut buf = MaybeUninit::<Tracked>::uninit();
        let pt: *mut Tracked = memnew_placement!(buf.as_mut_ptr(), Tracked::new_v(9));
        row(
            "memnew_placement(buf, Tracked(9))",
            if pt == buf.as_mut_ptr() { (*pt).v } else { -1 },
        );
        core::ptr::drop_in_place(pt);
        row("~Tracked", -1);

        let o = operator_new_default_allocator(24, DefaultAllocator);
        row("operator new(24, DefaultAllocator)", -1);
        Memory::free_static(o, false);
        row("free_static", -1);
        let o = operator_new_allocfunc(24, log_alloc_func);
        row("operator new(24, allocfunc)", -1);
        Memory::free_static(o, false);
        row("free_static", -1);

        let o = DefaultAllocator::alloc(16);
        row("DefaultAllocator::alloc(16)", -1);
        DefaultAllocator::free(o);
        row("DefaultAllocator::free", -1);

        let mut typed = DefaultTypedAllocator::<Tracked>::default();
        let t = typed.new_allocation(|| Tracked::new_v(11));
        row("DefaultTypedAllocator::new_allocation(11)", (*t).v);
        typed.delete_allocation(t);
        row("DefaultTypedAllocator::delete_allocation", -1);

        let mut local = 0i32;
        row(
            "predelete_handler(nullptr)",
            predelete_handler(core::ptr::null_mut()) as i64,
        );
        row(
            "predelete_handler(&local)",
            predelete_handler((&raw mut local).cast()) as i64,
        );
        let r: memnew_result_t<Tracked> = _post_initialize(core::ptr::null_mut::<Tracked>());
        row("_post_initialize(nullptr)", r.is_null() as i64);
    }

    unlevel(filler);
    assert_rows("memnew", got);
}

#[test]
fn arrays_match_cpp() {
    if !DEBUG {
        return; // without DEBUG_ENABLED: release_memnew_matches_cpp
    }
    let _g = serial();
    let filler = level();
    start_events();
    let mut got = Vec::new();
    let mut row = |name: &str, arr: *const c_void, values: Vec<J>| {
        // SAFETY: a live array of memnew_arr_template, or null.
        let (len, hdr, count) = if arr.is_null() {
            (0, 0, 0)
        } else {
            unsafe {
                (
                    memarr_len(arr as *const u8) as u64,
                    header_size(arr),
                    elem_count_header(arr),
                )
            }
        };
        got.push(l![
            name,
            len,
            hdr,
            count,
            values,
            d_now(),
            take_events(),
            take_calls()
        ]);
    };

    // SAFETY: sizes that do not wrap, arrays from memnew_arr.
    unsafe {
        let ta = memnew_arr!(Tracked, 3);
        let values = vec![
            (*ta).v.j(),
            (*ta.add(1)).v.j(),
            (*ta.add(2)).v.j(),
            memarr_len(ta).j(),
        ];
        row("memnew_arr(Tracked, 3)", ta.cast(), values);
        memdelete_arr(ta);
        row("memdelete_arr(Tracked)", core::ptr::null(), vec![]);

        let pa = memnew_arr!(Pod, 4);
        row("memnew_arr(Pod, 4)", pa.cast(), vec![memarr_len(pa).j()]);
        memdelete_arr(pa);
        row("memdelete_arr(Pod)", core::ptr::null(), vec![]);

        let z = memnew_arr!(i32, 0);
        row("memnew_arr(int, 0)", z.cast(), vec![z.is_null().j()]);

        let f = memnew_arr!(u8, HUGE_SIZE);
        row("memnew_arr(uint8_t, 2^62)", f.cast(), vec![f.is_null().j()]);

        // sizeof(uint64_t) * 2^61 wraps to 0 (size_t arithmetic): a 0-byte block whose
        // element count says 2^61 (trivially constructible: nothing is written).
        let w = memnew_arr!(u64, 1 << 61);
        row(
            "memnew_arr(uint64_t, 2^61)",
            w.cast(),
            vec![w.is_null().j()],
        );
        memdelete_arr(w);
        row("memdelete_arr(uint64_t)", core::ptr::null(), vec![]);

        memdelete_arr(core::ptr::null_mut::<i32>());
        row("memdelete_arr((int *)nullptr)", core::ptr::null(), vec![]);
    }

    unlevel(filler);
    assert_rows("arrays", got);
}

#[test]
fn placement_arrays_match_cpp() {
    let _g = serial();
    let filler = level();
    start_events();
    let mut got = Vec::new();
    let mut row = |name: &str, values: Vec<J>| {
        got.push(l![name, values, d_now(), take_events(), take_calls()]);
    };

    // SAFETY: local buffers of the right size and alignment.
    unsafe {
        let mut ib = [-1i32; 4];
        memnew_arr_placement(ib.as_mut_ptr(), 4);
        row(
            "memnew_arr_placement(int, 4)",
            ib.iter().map(|v| v.j()).collect(),
        );
        ib[0] = 9;
        memnew_arr_placement(ib.as_mut_ptr(), 0);
        row("memnew_arr_placement(int, 0)", vec![ib[0].j()]);

        let mut tb = MaybeUninit::<[Tracked; 3]>::uninit();
        let tp = tb.as_mut_ptr().cast::<Tracked>();
        memnew_arr_placement(tp, 3);
        row(
            "memnew_arr_placement(Tracked, 3)",
            (0..3).map(|i| (*tp.add(i)).v.j()).collect(),
        );

        let src = [4i32, 5, 6];
        let mut dst = [0i32; 3];
        copy_arr_placement(dst.as_mut_ptr(), src.as_ptr(), 3);
        row(
            "copy_arr_placement(int, 3)",
            dst.iter().map(|v| v.j()).collect(),
        );

        let mut qb = MaybeUninit::<[Tracked; 3]>::uninit();
        let tq = qb.as_mut_ptr().cast::<Tracked>();
        copy_arr_placement(tq, tp, 3);
        row(
            "copy_arr_placement(Tracked, 3)",
            (0..3).map(|i| (*tq.add(i)).v.j()).collect(),
        );

        destruct_arr_placement(tp, 3);
        row("destruct_arr_placement(Tracked, 3)", vec![]);
        destruct_arr_placement(tq, 3);
        row("destruct_arr_placement(Tracked copies, 3)", vec![]);
        destruct_arr_placement(ib.as_mut_ptr(), 4);
        row("destruct_arr_placement(int, 4)", vec![ib[0].j()]);
    }

    unlevel(filler);
    assert_rows("placement_arrays", got);
}

// --- _GlobalNil --------------------------------------------------------------------------

#[test]
fn global_nil_matches_cpp() {
    let n = _GlobalNilClass::_nil();
    let mut local = MaybeUninit::<_GlobalNil>::uninit();
    let lp = local.as_mut_ptr();
    // SAFETY: a local buffer for a `_GlobalNil`; the global is only read.
    let got = unsafe {
        _GlobalNil::new_in_place(lp);
        vec![
            l![
                (*n).color,
                (*n).left == n,
                (*n).right == n,
                (*n).parent == n
            ],
            l![
                (*lp).color,
                (*lp).left == lp,
                (*lp).right == lp,
                (*lp).parent == lp
            ],
        ]
    };
    let exp = rows("global_nil");
    assert_eq!(got[..], exp[..2]);
    if cfg!(target_arch = "x86_64") {
        let layout = l![
            size_of::<_GlobalNil>(),
            align_of::<_GlobalNil>(),
            core::mem::offset_of!(_GlobalNil, color),
            core::mem::offset_of!(_GlobalNil, right),
            core::mem::offset_of!(_GlobalNil, left),
            core::mem::offset_of!(_GlobalNil, parent)
        ];
        assert_eq!(layout, exp[2]);
    }
}

// --- ADR-0020 §3 invariants -------------------------------------------------------------

#[test]
fn stats_invariants() {
    let _g = serial();
    let peak0 = Memory::get_mem_max_usage();
    // SAFETY: a 1-byte block, freed below.
    let p = unsafe { memalloc(1) };
    let (usage1, peak1) = (Memory::get_mem_usage(), Memory::get_mem_max_usage());
    unsafe { memfree(p) };
    let peak2 = Memory::get_mem_max_usage();
    if DEBUG {
        assert!(usage1 >= 1 && peak1 >= 1 && peak1 >= usage1);
        assert!(peak1 >= peak0 && peak2 == peak1, "the peak never decreases");
    } else {
        assert_eq!((usage1, peak1, peak2), (0, 0, 0));
    }
    assert_eq!(Memory::get_mem_available(), u64::MAX);
}

// --- without DEBUG_ENABLED (`--no-default-features --features threads`) -----------------

#[test]
fn release_stats_match_cpp() {
    if DEBUG {
        return; // the release build: see the module documentation
    }
    let _g = serial();
    start_events();
    let mut got = Vec::new();
    let mut row = |name: &str| {
        got.push(l![
            name,
            Memory::get_mem_usage(),
            Memory::get_mem_max_usage(),
            Memory::get_mem_available()
        ]);
    };
    // SAFETY: small blocks, freed with the same `pad_align`.
    unsafe {
        row("start");
        let a = Memory::alloc_static::<false>(100, false);
        row("alloc_static(100, false)");
        let b = Memory::alloc_static::<false>(100, true);
        row("alloc_static(100, true)");
        let b = Memory::realloc_static(b, 1000, true);
        row("realloc_static(100 -> 1000, true)");
        let t = memnew_arr!(Tracked, 2);
        row("memnew_arr(Tracked, 2)");
        memdelete_arr(t);
        Memory::free_static(b, true);
        Memory::free_static(a, false);
        row("freed");
    }
    take_events();
    assert_rows("release_stats", got);
}

#[test]
fn release_alloc_matches_cpp() {
    if DEBUG {
        return; // the release build: see the module documentation
    }
    let _g = serial();
    let mut got = Vec::new();
    for zeroed in [false, true] {
        for pad in [false, true] {
            for n in [0usize, 1, 8, 100, 1 << 20] {
                // SAFETY: small sizes; each block is freed below.
                unsafe {
                    let p = if zeroed {
                        Memory::alloc_static_zeroed(n, pad)
                    } else {
                        Memory::alloc_static::<false>(n, pad)
                    };
                    let hdr = if pad { header_size(p) } else { 0 };
                    let aligned = (p as usize).is_multiple_of(Memory::MAX_ALIGN);
                    let zero = if zeroed { all_zero(p, n) } else { true };
                    fill_pattern(p, n);
                    Memory::free_static(p, pad);
                    got.push(l![zeroed, pad, n, hdr, aligned, zero, take_calls()]);
                }
            }
        }
    }
    assert_rows("release_alloc", got);
}

#[test]
fn release_realloc_matches_cpp() {
    if DEBUG {
        return; // the release build: see the module documentation
    }
    let _g = serial();
    let mut got = Vec::new();
    for pad in [false, true] {
        let mut row = |name: &str, r: *mut c_void, kept: usize| {
            let null = r.is_null();
            // SAFETY: a live block (with the header when `pad`), or null.
            let hdr = if !null && pad {
                unsafe { header_size(r) }
            } else {
                0
            };
            let has = null || unsafe { has_pattern(r, kept) };
            got.push(l![name, pad, null, hdr, has, take_calls()]);
        };
        // SAFETY: each block comes from the previous step, with the same `pad`.
        unsafe {
            let p = Memory::realloc_static(core::ptr::null_mut(), 10, pad);
            row("realloc(nullptr, 10)", p, 0);
            fill_pattern(p, 10);
            let p = Memory::realloc_static(p, 100, pad);
            row("realloc(10 -> 100)", p, 10);
            fill_pattern(p, 100);
            let p = Memory::realloc_static(p, 5, pad);
            row("realloc(100 -> 5)", p, 5);
            // Fails: the block stays valid (and, with the header, records 2^62).
            let r = Memory::realloc_static(p, HUGE_SIZE, pad);
            let hdr = if pad { header_size(p) } else { 0 };
            let has = has_pattern(p, 5);
            got.push(l![
                "realloc(5 -> 2^62)",
                pad,
                r.is_null(),
                hdr,
                has,
                take_calls()
            ]);
            // Without the header: the C library's realloc(p, 0) (glibc: frees, nullptr).
            let p = Memory::realloc_static(p, 0, pad);
            got.push(l![
                "realloc(5 -> 0)",
                pad,
                p.is_null(),
                0,
                true,
                take_calls()
            ]);
        }
    }
    assert_rows("release_realloc", got);
}

#[test]
fn release_failures_match_cpp() {
    if DEBUG {
        return; // the release build: see the module documentation
    }
    let _g = serial();
    let got = failure_rows(false);
    assert_rows("release_failures", got);
}

#[test]
fn release_memnew_matches_cpp() {
    if DEBUG {
        return; // the release build: see the module documentation
    }
    let _g = serial();
    start_events();
    let mut got = Vec::new();
    // SAFETY: objects and arrays from the matching allocations.
    unsafe {
        let t = memnew!(Tracked::new_v(5));
        got.push(l![
            "memnew(Tracked(5))",
            (*t).v,
            0,
            0,
            take_events(),
            take_calls()
        ]);
        memdelete(t);
        got.push(l!["memdelete", -1, 0, 0, take_events(), take_calls()]);
        let a = memnew_arr!(Tracked, 2);
        let v1 = (*a.add(1)).v;
        let (hdr, len) = (header_size(a.cast()), memarr_len(a) as u64);
        got.push(l![
            "memnew_arr(Tracked, 2)",
            v1,
            hdr,
            len,
            take_events(),
            take_calls()
        ]);
        memdelete_arr(a);
        got.push(l!["memdelete_arr", -1, 0, 0, take_events(), take_calls()]);
    }
    assert_rows("release_memnew", got);
}

// --- DEV_ENABLED (`--features dev`) -------------------------------------------------------

#[test]
fn dev_aligned_match_cpp_dev_oracle() {
    if !DEV_ENABLED {
        return; // the oracle build has no DEV_ENABLED: see the module documentation
    }
    {
        let _g = serial();
        let mut got = Vec::new();
        for a in [1usize, 2, 4, 8, 16, 32, 4096] {
            // SAFETY: a power of 2; freed below.
            unsafe {
                let p = Memory::alloc_aligned_static(16, a);
                got.push(l![
                    a,
                    !p.is_null() && (p as usize).is_multiple_of(a),
                    take_calls()
                ]);
                Memory::free_aligned_static(p);
            }
        }
        assert_rows("dev_aligned_ok", got);
    }
    for case in ["dev_aligned_not_power_of_2", "dev_aligned_zero"] {
        let J::L(exp) = value(case) else {
            panic!("{case}")
        };
        let J::L(recs) = &exp[0] else {
            panic!("{case}")
        };
        let want: Vec<String> = recs
            .iter()
            .filter(|r| **r != J::S("flush".into()))
            .map(|r| format!("{r:?}"))
            .collect();
        let (lines, sig) = in_child(case);
        assert_eq!(
            after(&lines, "REC "),
            want,
            "{case}: records before the trap"
        );
        assert!(
            after(&lines, "RETURNED").is_empty(),
            "{case}: must not return"
        );
        if cfg!(any(target_arch = "x86", target_arch = "x86_64")) {
            // The golden was produced on x86_64: same trap instruction, same signal.
            assert_eq!(J::I(sig as i128), exp[1], "{case}: terminating signal");
        } else {
            assert_ne!(sig, -1, "{case}: must die from a signal");
        }
    }
}
