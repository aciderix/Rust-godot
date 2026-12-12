//! Parity tests for unit core/templates/sort_array.
//! Goldens: port/golden/core__templates__sort_array/ from the standalone C++ oracle
//! port/oracle/standalone/core__templates__sort_array.cpp (DEBUG_ENABLED build: Validate is
//! true by default). The exact arrangement of equal keys is compared: the sort is unstable.
//! The doctest TEST_CASEs of tests/core/templates/test_sort_array.cpp are the
//! `cpp_doctest_*` tests: their `Vector<int>` is only a buffer (`reserve_exact`,
//! `push_back`, `ptrw`, `size`, `operator[]`), a `Vec<i32>` here.
// @godot-unit: core/templates/sort_array

use gd_core::core_globals::CoreGlobals;
use gd_core::error::error_macros::{ErrorHandlerList, ErrorHandlerType, add_error_handler};
use gd_core::math::Math;
use gd_core::templates::sort_array::{SORT_ARRAY_VALIDATE_ENABLED, SortArray};
use gd_core::typedefs::Compare;
use gd_parity::{Value, as_bool, as_int, as_list, as_string, golden};
use std::sync::Mutex;

const UNIT: &str = "core/templates/sort_array";

fn rows(case: &str) -> Vec<Value> {
    as_list(&golden(UNIT, case)["value"]).clone()
}

fn ints(v: &Value) -> Vec<i64> {
    as_list(v).iter().map(as_int).collect()
}

// --- errors --------------------------------------------------------------------------------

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
    ERRORS.lock().unwrap().push((
        std::thread::current().id(),
        format!("{function}|{error}|{message}|{ed}|{}", t as i64),
    ));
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

fn recs_of(v: &Value) -> Vec<String> {
    as_list(v)
        .iter()
        .map(|c| {
            let c = as_list(c);
            format!(
                "{}|{}|{}|{}|{}",
                as_string(&c[1]),
                as_string(&c[2]),
                as_string(&c[3]),
                as_bool(&c[4]),
                as_int(&c[5])
            )
        })
        .collect()
}

// --- the oracle's element and comparators --------------------------------------------------

#[derive(Clone, Debug)]
struct KV {
    key: i32,
    id: i32,
}

#[derive(Default)]
struct KeyLess;
impl Compare<KV> for KeyLess {
    fn compare(&self, a: &KV, b: &KV) -> bool {
        a.key < b.key
    }
}

#[derive(Default)]
struct AlwaysTrue;
impl Compare<KV> for AlwaysTrue {
    fn compare(&self, _: &KV, _: &KV) -> bool {
        true
    }
}

#[derive(Default)]
struct AlwaysFalse;
impl Compare<KV> for AlwaysFalse {
    fn compare(&self, _: &KV, _: &KV) -> bool {
        false
    }
}

#[derive(Default)]
struct LessEqual;
impl Compare<KV> for LessEqual {
    fn compare(&self, a: &KV, b: &KV) -> bool {
        a.key <= b.key
    }
}

fn make(keys: &[i64]) -> Vec<KV> {
    keys.iter()
        .enumerate()
        .map(|(i, &k)| KV {
            key: k as i32,
            id: i as i32,
        })
        .collect()
}

fn ids(a: &[KV]) -> Vec<i64> {
    a.iter().map(|x| x.id as i64).collect()
}

// --- goldens ------------------------------------------------------------------------------

#[test]
fn sort_matches_cpp() {
    install();
    take_errors();
    let rows = rows("sort_kv");
    assert_eq!(rows.len(), 7 * 10);
    for r in &rows {
        let r = as_list(r);
        let keys = ints(&r[1]);
        let mut a = make(&keys);
        let s: SortArray<KV, KeyLess> = SortArray::default();
        s.sort(&mut a, keys.len() as i64);
        assert_eq!(
            ids(&a),
            ints(&r[2]),
            "{} n={}",
            as_string(&r[0]),
            keys.len()
        );
        assert_eq!(take_errors(), recs_of(&r[3]));
    }
}

#[test]
fn nth_element_matches_cpp() {
    install();
    take_errors();
    let rows = rows("nth_kv");
    assert_eq!(rows.len(), 7 * 5 * 5);
    for r in &rows {
        let r = as_list(r);
        let keys = ints(&r[1]);
        let nth = as_int(&r[2]);
        let mut a = make(&keys);
        let s: SortArray<KV, KeyLess> = SortArray::default();
        s.nth_element(0, keys.len() as i64, nth, &mut a);
        assert_eq!(
            ids(&a),
            ints(&r[3]),
            "{} n={} nth={nth}",
            as_string(&r[0]),
            keys.len()
        );
        assert_eq!(take_errors(), recs_of(&r[4]));
    }
}

#[test]
fn heap_ops_match_cpp() {
    let rows = rows("heap_ops");
    assert_eq!(rows.len(), 7);
    let s: SortArray<KV, KeyLess> = SortArray::default();
    for r in &rows {
        let r = as_list(r);
        let op = as_string(&r[0]);
        let keys = ints(&r[1]);
        let mut a = make(&keys);
        let mut cut = None;
        match op.as_str() {
            "make_heap(0, 40)" => s.make_heap(0, 40, &mut a),
            "sort_heap(0, 40)" => {
                s.make_heap(0, 40, &mut a);
                s.sort_heap(0, 40, &mut a);
            }
            "partial_sort(0, 40, 10)" => s.partial_sort(0, 40, 10, &mut a),
            "partial_select(5, 40, 20)" => s.partial_select(5, 40, 20, &mut a),
            "insertion_sort(3, 30)" => s.insertion_sort(3, 30, &mut a),
            "sort_range(4, 37)" => s.sort_range(4, 37, &mut a),
            "partitioner(0, 40, 17)" => cut = Some(s.partitioner(0, 40, 17, &mut a)),
            o => panic!("unknown op {o}"),
        }
        assert_eq!(ids(&a), ints(&r[2]), "{op}");
        if let Some(cut) = cut {
            assert_eq!(cut, as_int(&r[3]), "{op}: cut");
        }
    }
}

#[test]
fn median_of_3_matches_cpp() {
    let s: SortArray<i32> = SortArray::default();
    let rows = rows("median_of_3");
    assert_eq!(rows.len(), 27);
    for r in &rows {
        let v = ints(r);
        let arr = [v[0] as i32, v[1] as i32, v[2] as i32];
        assert_eq!(s.median_of_3_index(&arr, 0, 1, 2), v[3], "{arr:?}");
    }
}

#[test]
fn bitlog_matches_cpp() {
    let s: SortArray<i32> = SortArray::default();
    let rows = rows("bitlog");
    assert_eq!(rows.len(), 11);
    for r in &rows {
        let v = ints(r);
        assert_eq!(s.bitlog(v[0]), v[1], "bitlog({})", v[0]);
    }
}

#[test]
fn bad_comparators_match_cpp() {
    install();
    take_errors();
    let rows = rows("bad_compare");
    assert_eq!(rows.len(), 3 * 4);
    for r in &rows {
        let r = as_list(r);
        let case = as_string(&r[0]);
        let keys = ints(&r[1]);
        let n = keys.len() as i64;
        let mut a = make(&keys);
        match case.as_str() {
            "AlwaysTrue sort" => SortArray::<KV, AlwaysTrue, true>::default().sort(&mut a, n),
            "AlwaysFalse sort" => SortArray::<KV, AlwaysFalse, true>::default().sort(&mut a, n),
            "LessEqual sort" => SortArray::<KV, LessEqual, true>::default().sort(&mut a, n),
            "AlwaysTrue nth_element" => {
                SortArray::<KV, AlwaysTrue, true>::default().nth_element(0, n, n / 2, &mut a)
            }
            c => panic!("unknown case {c}"),
        }
        assert_eq!(ids(&a), ints(&r[2]), "{case} n={n}");
        assert_eq!(take_errors(), recs_of(&r[3]), "{case} n={n}: errors");
    }
}

#[test]
fn constants_match_cpp() {
    // The oracle is a DEBUG_ENABLED build.
    let v = rows("constants");
    assert_eq!(
        SORT_ARRAY_VALIDATE_ENABLED,
        as_bool(&v[0]) && cfg!(feature = "debug-features")
    );
}

// --- C++ TEST_CASEs (tests/core/templates/test_sort_array.cpp) ------------------------------

fn check_sorted(vector: &[i32], size: usize) {
    assert_eq!(vector.len(), size);
    for i in 1..size {
        assert!(vector[i] >= vector[i - 1]);
    }
}

fn check_nth(vector: &[i32], size: usize, n: usize) {
    assert_eq!(vector.len(), size);
    for ii in 0..size {
        if ii <= n {
            assert!(vector[ii] <= vector[n]);
        } else {
            assert!(vector[ii] >= vector[n]);
        }
    }
}

/// `Math::abs` of an `int`.
fn abs(x: i32) -> i32 {
    Math::abs(x)
}

fn sort(vector: &mut [i32]) {
    let sort: SortArray<i32> = SortArray::default();
    let len = vector.len() as i64;
    sort.sort(vector, len);
}

fn nth(vector: &mut [i32], n: usize) {
    let sort: SortArray<i32> = SortArray::default();
    let len = vector.len() as i64;
    sort.nth_element(0, len, n as i64, vector);
}

fn pyramid(spike: i32) -> Vec<i32> {
    // This will create a pyramid pattern.
    (-spike..=spike).rev().map(|i| spike - abs(i)).collect()
}

fn sawtooth(spike: i32, count: i32) -> Vec<i32> {
    // This will create a sawtooth pattern.
    let mut v = Vec::with_capacity((count * (spike * 2 + 1)) as usize);
    for _ in 0..count {
        for ii in (-spike..=spike).rev() {
            v.push(spike - abs(ii));
        }
    }
    v
}

// @godot-test: [SortArray] Sort Sorted
#[test]
fn cpp_doctest_sort_sorted() {
    const SIZE: usize = 128;
    let mut vector: Vec<i32> = Vec::with_capacity(SIZE);
    for i in 0..SIZE as i32 {
        vector.push(i);
    }
    sort(&mut vector);
    check_sorted(&vector, SIZE);
}

// @godot-test: [SortArray] Sort Reverse
#[test]
fn cpp_doctest_sort_reverse() {
    const SIZE: usize = 128;
    let mut vector: Vec<i32> = Vec::with_capacity(SIZE);
    for i in (0..SIZE as i32).rev() {
        vector.push(i);
    }
    sort(&mut vector);
    check_sorted(&vector, SIZE);
}

// @godot-test: [SortArray] Sort Pyramid
#[test]
fn cpp_doctest_sort_pyramid() {
    const SPIKE: i32 = 64;
    const SIZE: usize = (SPIKE * 2 + 1) as usize;
    let mut vector = pyramid(SPIKE);
    sort(&mut vector);
    check_sorted(&vector, SIZE);
}

// @godot-test: [SortArray] Sort Sawtooth
#[test]
fn cpp_doctest_sort_sawtooth() {
    const SPIKE: i32 = 4;
    const COUNT: i32 = 16;
    const SIZE: usize = (COUNT * (SPIKE * 2 + 1)) as usize;
    let mut vector = sawtooth(SPIKE, COUNT);
    sort(&mut vector);
    check_sorted(&vector, SIZE);
}

// @godot-test: [SortArray] Sort Random
#[test]
fn cpp_doctest_sort_random() {
    const SIZE: usize = 128;
    for _ in 0..SIZE {
        let mut vector: Vec<i32> = Vec::with_capacity(SIZE);
        for _ in 0..SIZE {
            vector.push(Math::rand() as i32); // `uint32_t` pushed into a `Vector<int>`
        }
        sort(&mut vector);
        check_sorted(&vector, SIZE);
    }
}

// @godot-test: [SortArray] Nth Element Sorted
#[test]
fn cpp_doctest_nth_element_sorted() {
    const SIZE: usize = 128;
    for n in 0..SIZE {
        let mut vector: Vec<i32> = (0..SIZE as i32).collect();
        nth(&mut vector, n);
        check_nth(&vector, SIZE, n);
    }
}

// @godot-test: [SortArray] Nth Element Reverse
#[test]
fn cpp_doctest_nth_element_reverse() {
    const SIZE: usize = 128;
    for n in 0..SIZE {
        let mut vector: Vec<i32> = (0..SIZE as i32).rev().collect();
        nth(&mut vector, n);
        check_nth(&vector, SIZE, n);
    }
}

// @godot-test: [SortArray] Nth Element Pyramid
#[test]
fn cpp_doctest_nth_element_pyramid() {
    const SPIKE: i32 = 64;
    const SIZE: usize = (SPIKE * 2 + 1) as usize;
    for n in 0..SIZE {
        let mut vector = pyramid(SPIKE);
        nth(&mut vector, n);
        check_nth(&vector, SIZE, n);
    }
}

// @godot-test: [SortArray] Nth Element Sawtooth
#[test]
fn cpp_doctest_nth_element_sawtooth() {
    const SPIKE: i32 = 4;
    const COUNT: i32 = 16;
    const SIZE: usize = (COUNT * (SPIKE * 2 + 1)) as usize;
    for n in 0..SIZE {
        let mut vector = sawtooth(SPIKE, COUNT);
        nth(&mut vector, n);
        check_nth(&vector, SIZE, n);
    }
}

// @godot-test: [SortArray] Nth Element Random
#[test]
fn cpp_doctest_nth_element_random() {
    const SIZE: usize = 128;
    for n in 0..SIZE {
        let mut vector: Vec<i32> = Vec::with_capacity(SIZE);
        for _ in 0..SIZE {
            vector.push(Math::rand() as i32);
        }
        nth(&mut vector, n);
        check_nth(&vector, SIZE, n);
    }
}

/// A comparator that is not a strict weak ordering: every pair compares "less".
struct AlwaysLess;
impl Compare<i32> for AlwaysLess {
    fn compare(&self, _: &i32, _: &i32) -> bool {
        true
    }
}

/// Without `Validate`, a comparator that is not a strict weak ordering makes the C++
/// `unguarded_linear_insert` read `p_array[-1]` (undefined behavior): the Rust panics
/// instead (ADR-0024). More than `INTROSORT_THRESHOLD` (16) elements reach the unguarded
/// insertion sort.
#[test]
#[should_panic(
    expected = "index out of bounds: the len is 20 but the index is 18446744073709551615"
)]
fn invalid_comparator_without_validation_panics() {
    let mut a: Vec<i32> = (0..20).collect();
    SortArray::<i32, AlwaysLess, false>::new(AlwaysLess).sort(&mut a, 20);
}

// --- element lifecycle (copies, copy assignments, destructions) ----------------------------

thread_local! {
    static LIFE: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
    static NEXT_ID: std::cell::Cell<i32> = const { std::cell::Cell::new(1) };
}

fn new_id() -> i32 {
    NEXT_ID.with(|n| {
        let id = n.get();
        n.set(id + 1);
        id
    })
}

/// `Tracked` of the oracle: copies (`Clone::clone`), copy assignments (`Clone::clone_from`)
/// and destructions are logged; constructions from a key are not.
#[derive(Debug)]
struct Tracked {
    id: i32,
    value: i32,
}
impl Clone for Tracked {
    fn clone(&self) -> Self {
        let id = new_id();
        LIFE.with(|l| l.borrow_mut().push(format!("copy_{}_{id}", self.id)));
        Tracked {
            id,
            value: self.value,
        }
    }
    fn clone_from(&mut self, source: &Self) {
        self.value = source.value;
        LIFE.with(|l| {
            l.borrow_mut()
                .push(format!("assign_{}_{}", source.id, self.id))
        });
    }
}
impl Drop for Tracked {
    fn drop(&mut self) {
        LIFE.with(|l| l.borrow_mut().push(format!("dtor_{}", self.id)));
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

/// The keys of a lifecycle row: a permutation (pattern 0) or a reversed run (pattern 1).
fn lifecycle_key(pattern: i64, i: i64, n: i64) -> i32 {
    (if pattern == 0 { (i * 7 + 3) % n } else { n - i }) as i32
}

#[test]
fn lifecycle_matches_cpp() {
    let g = golden(UNIT, "lifecycle");
    let rows = as_list(&g["value"]);
    let mut k = 0;
    for op in ["sort", "partial_sort", "nth_element", "make_heap+sort_heap"] {
        for pattern in 0..2i64 {
            for n in [5i64, 17, 33] {
                NEXT_ID.with(|c| c.set(1));
                let mut arr: Vec<Tracked> = (0..n)
                    .map(|i| Tracked {
                        id: new_id(),
                        value: lifecycle_key(pattern, i, n),
                    })
                    .collect();
                LIFE.with(|l| l.borrow_mut().clear());
                let sorter = SortArray::<Tracked>::default();
                match op {
                    "sort" => sorter.sort(&mut arr, n),
                    "partial_sort" => sorter.partial_sort(0, n, n / 2, &mut arr),
                    "nth_element" => sorter.nth_element(0, n, n / 3, &mut arr),
                    _ => {
                        sorter.make_heap(0, n, &mut arr);
                        sorter.sort_heap(0, n, &mut arr);
                    }
                }
                let events: Vec<String> = LIFE.with(|l| std::mem::take(&mut *l.borrow_mut()));
                let row = as_list(&rows[k]);
                k += 1;
                assert_eq!(
                    (op, pattern, n),
                    (
                        as_string(&row[0]).as_str(),
                        as_int(&row[1]),
                        as_int(&row[2])
                    )
                );
                let exp: Vec<String> = as_list(&row[3]).iter().map(as_string).collect();
                assert_eq!(events, exp, "{op} pattern {pattern} n {n}: lifecycle");
                let values: Vec<i64> = arr.iter().map(|t| t.value as i64).collect();
                let exp_values: Vec<i64> = as_list(&row[4]).iter().map(as_int).collect();
                assert_eq!(values, exp_values, "{op} pattern {pattern} n {n}: values");
                drop(arr);
                LIFE.with(|l| l.borrow_mut().clear());
            }
        }
    }
    assert_eq!(k, rows.len());
}
