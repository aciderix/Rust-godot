//! Parity tests for unit core/templates/list.
//!
//! The 28 doctest TEST_CASEs of tests/core/templates/test_list.cpp are `cpp_doctest_*`
//! (`// @godot-test:`), check for check. Their element type is not under test: `List<String>`
//! uses Rust's `String`, and `List<Variant>` (with a `Color`) a small enum of the two values,
//! since the engine's `String`, `Variant` and `Color` are not ported yet.
//!
//! Goldens: port/golden/core__templates__list/ from the standalone C++ oracle
//! port/oracle/standalone/core__templates__list.cpp (errors, crashes in child processes, the
//! life of the `_Data` block with a counting allocator, transfer_to_back, sorting, find,
//! iterators, copies and moves). A state is [values forward, values backward, size,
//! is_empty, has a `_Data`].
// @godot-unit: core/templates/list

use core::ffi::c_void;
use gd_core::core_globals::CoreGlobals;
use gd_core::error::error_macros::{ErrorHandlerList, ErrorHandlerType, add_error_handler};
use gd_core::os::memory::{Allocator, DefaultAllocator};
use gd_core::templates::list::{List, List_ConstIterator, List_Element, List_Iterator};
use gd_core::typedefs::Compare;
use gd_parity::{Value, as_bool, as_int, as_list, as_string, golden, tag};
use std::sync::Mutex;
use std::sync::atomic::{AtomicI64, Ordering::Relaxed};

const UNIT: &str = "core/templates/list";
const CHILD_ENV: &str = "GD_LIST_CHILD";

type E<T> = *mut List_Element<T>;

fn s(v: &str) -> String {
    v.to_owned()
}

// --- doctests (tests/core/templates/test_list.cpp) -----------------------------------------

fn populate_integers(list: &mut List<i32>, elements: &mut [E<i32>]) {
    list.clear();
    for (i, e) in elements.iter_mut().enumerate() {
        *e = list.push_back(&(i as i32));
    }
}

// @godot-test: [List] List initialization
#[test]
fn cpp_doctest_list_initialization() {
    let list = List::<i32>::from_slice(&[0, 1, 2, 3, 4]);

    assert!(list.size() == 5);
    assert!(*list.get(0) == 0);
    assert!(*list.get(1) == 1);
    assert!(*list.get(2) == 2);
    assert!(*list.get(3) == 3);
    assert!(*list.get(4) == 4);
}

// @godot-test: [List] Push/pop back
#[test]
fn cpp_doctest_push_pop_back() {
    let mut list = List::<String>::new();

    // SAFETY: elements of `list`.
    unsafe {
        let mut n = list.push_back(&s("A"));
        assert!((*n).get() == "A");
        n = list.push_back(&s("B"));
        assert!((*n).get() == "B");
        n = list.push_back(&s("C"));
        assert!((*n).get() == "C");
    }

    assert!(list.size() == 3);
    assert!(!list.is_empty());

    let mut v = list.back().unwrap().get().clone();
    list.pop_back();
    assert!(v == "C");
    v = list.back().unwrap().get().clone();
    list.pop_back();
    assert!(v == "B");
    v = list.back().unwrap().get().clone();
    list.pop_back();
    assert!(v == "A");

    assert!(list.size() == 0);
    assert!(list.is_empty());

    assert!(list.back().is_none());
    assert!(list.front().is_none());
}

// @godot-test: [List] Push/pop front
#[test]
fn cpp_doctest_push_pop_front() {
    let mut list = List::<String>::new();

    // SAFETY: elements of `list`.
    unsafe {
        let mut n = list.push_front(&s("A"));
        assert!((*n).get() == "A");
        n = list.push_front(&s("B"));
        assert!((*n).get() == "B");
        n = list.push_front(&s("C"));
        assert!((*n).get() == "C");
    }

    assert!(list.size() == 3);
    assert!(!list.is_empty());

    let mut v = list.front().unwrap().get().clone();
    list.pop_front();
    assert!(v == "C");
    v = list.front().unwrap().get().clone();
    list.pop_front();
    assert!(v == "B");
    v = list.front().unwrap().get().clone();
    list.pop_front();
    assert!(v == "A");

    assert!(list.size() == 0);
    assert!(list.is_empty());

    assert!(list.back().is_none());
    assert!(list.front().is_none());
}

// @godot-test: [List] Set and get
#[test]
fn cpp_doctest_set_and_get() {
    let mut list = List::<String>::new();
    list.push_back(&s("A"));

    let n = list.front_mut();
    // SAFETY: an element of `list`.
    unsafe {
        assert!((*n).get() == "A");

        (*n).set(&s("X"));
        assert!((*n).get() == "X");
    }
}

// @godot-test: [List] Insert before
#[test]
fn cpp_doctest_insert_before() {
    let mut list = List::<String>::new();
    let a = list.push_back(&s("A"));
    let b = list.push_back(&s("B"));
    let c = list.push_back(&s("C"));

    // SAFETY: elements of `list`.
    unsafe {
        list.insert_before(b, &s("I"));

        assert!((*a).next().unwrap().get() == "I");
        assert!((*c).prev().unwrap().prev().unwrap().get() == "I");
        assert!(list.front().unwrap().next().unwrap().get() == "I");
        assert!(list.back().unwrap().prev().unwrap().prev().unwrap().get() == "I");
    }
}

// @godot-test: [List] Insert after
#[test]
fn cpp_doctest_insert_after() {
    let mut list = List::<String>::new();
    let a = list.push_back(&s("A"));
    let b = list.push_back(&s("B"));
    let c = list.push_back(&s("C"));

    // SAFETY: elements of `list`.
    unsafe {
        list.insert_after(b, &s("I"));

        assert!((*a).next().unwrap().next().unwrap().get() == "I");
        assert!((*c).prev().unwrap().get() == "I");
        assert!(list.front().unwrap().next().unwrap().next().unwrap().get() == "I");
        assert!(list.back().unwrap().prev().unwrap().get() == "I");
    }
}

// @godot-test: [List] Insert before null
#[test]
fn cpp_doctest_insert_before_null() {
    let mut list = List::<String>::new();
    let a = list.push_back(&s("A"));
    let b = list.push_back(&s("B"));
    let c = list.push_back(&s("C"));

    // SAFETY: elements of `list`, or null.
    unsafe {
        list.insert_before(core::ptr::null_mut(), &s("I"));

        assert!((*a).next().unwrap().get() == "B");
        assert!((*b).get() == "B");
        assert!((*c).prev().unwrap().prev().unwrap().get() == "A");
        assert!(list.front().unwrap().next().unwrap().get() == "B");
        assert!(list.back().unwrap().prev().unwrap().prev().unwrap().get() == "B");
        assert!(list.back().unwrap().get() == "I");
    }
}

// @godot-test: [List] Insert after null
#[test]
fn cpp_doctest_insert_after_null() {
    let mut list = List::<String>::new();
    let a = list.push_back(&s("A"));
    let b = list.push_back(&s("B"));
    let c = list.push_back(&s("C"));

    // SAFETY: elements of `list`, or null.
    unsafe {
        list.insert_after(core::ptr::null_mut(), &s("I"));

        assert!((*a).next().unwrap().get() == "B");
        assert!((*b).get() == "B");
        assert!((*c).prev().unwrap().prev().unwrap().get() == "A");
        assert!(list.front().unwrap().next().unwrap().get() == "B");
        assert!(list.back().unwrap().prev().unwrap().prev().unwrap().get() == "B");
        assert!(list.back().unwrap().get() == "I");
    }
}

// @godot-test: [List] Find
#[test]
fn cpp_doctest_find() {
    let mut list = List::<i32>::new();
    let mut n = [core::ptr::null_mut(); 10];
    // Indices match values.
    populate_integers(&mut list, &mut n);

    for (i, e) in n.iter().enumerate() {
        // SAFETY: elements of `list`.
        unsafe { assert!((**e).get() == list.find(&(i as i32)).unwrap().get()) };
    }
}

// @godot-test: [List] Erase (by value)
#[test]
fn cpp_doctest_erase_by_value() {
    let mut list = List::<i32>::new();
    let mut n = [core::ptr::null_mut(); 4];
    // Indices match values.
    populate_integers(&mut list, &mut n);

    assert!(*list.front().unwrap().next().unwrap().next().unwrap().get() == 2);
    let mut erased = list.erase(&2); // 0, 1, 3.
    assert!(erased);
    assert!(list.size() == 3);

    assert!(*list.front().unwrap().get() == 0);
    assert!(*list.front().unwrap().next().unwrap().next().unwrap().get() == 3);
    assert!(*list.back().unwrap().get() == 3);
    assert!(*list.back().unwrap().prev().unwrap().get() == 1);

    // SAFETY: elements of `list` (n[2] is erased and not used).
    unsafe {
        assert!(*(*n[1]).next().unwrap().get() == 3);
        assert!(*(*n[3]).prev().unwrap().get() == 1);
    }

    erased = list.erase(&9000); // Doesn't exist.
    assert!(!erased);
}

// @godot-test: [List] Erase (by element)
#[test]
fn cpp_doctest_erase_by_element() {
    let mut list = List::<i32>::new();
    let mut n = [core::ptr::null_mut(); 4];
    // Indices match values.
    populate_integers(&mut list, &mut n);

    // SAFETY: elements of `list`.
    unsafe {
        let erased = list.erase_element(n[2]);
        assert!(erased);
        assert!(list.size() == 3);
        assert!(*(*n[1]).next().unwrap().get() == 3);
        assert!(*(*n[3]).prev().unwrap().get() == 1);
    }
}

// @godot-test: [List] Element erase
#[test]
fn cpp_doctest_element_erase() {
    let mut list = List::<i32>::new();
    let mut n = [core::ptr::null_mut(); 4];
    // Indices match values.
    populate_integers(&mut list, &mut n);

    // SAFETY: elements of `list`.
    unsafe {
        List_Element::erase(n[2]);

        assert!(list.size() == 3);
        assert!(*(*n[1]).next().unwrap().get() == 3);
        assert!(*(*n[3]).prev().unwrap().get() == 1);
    }
}

// @godot-test: [List] Clear
#[test]
fn cpp_doctest_clear() {
    let mut list = List::<i32>::new();
    let mut n = [core::ptr::null_mut(); 100];
    populate_integers(&mut list, &mut n);

    list.clear();

    assert!(list.size() == 0);
    assert!(list.is_empty());
}

// @godot-test: [List] Invert
#[test]
fn cpp_doctest_invert() {
    let mut list = List::<i32>::new();
    let mut n = [core::ptr::null_mut(); 4];
    populate_integers(&mut list, &mut n);

    list.reverse();

    assert!(*list.front().unwrap().get() == 3);
    assert!(*list.front().unwrap().next().unwrap().get() == 2);
    assert!(*list.back().unwrap().prev().unwrap().get() == 1);
    assert!(*list.back().unwrap().get() == 0);
}

// @godot-test: [List] Move to front
#[test]
fn cpp_doctest_move_to_front() {
    let mut list = List::<i32>::new();
    let mut n = [core::ptr::null_mut(); 4];
    populate_integers(&mut list, &mut n);

    // SAFETY: an element of `list`.
    unsafe { list.move_to_front(n[3]) };

    assert!(*list.front().unwrap().get() == 3);
    assert!(*list.back().unwrap().get() == 2);
}

// @godot-test: [List] Move to back
#[test]
fn cpp_doctest_move_to_back() {
    let mut list = List::<i32>::new();
    let mut n = [core::ptr::null_mut(); 4];
    populate_integers(&mut list, &mut n);

    // SAFETY: an element of `list`.
    unsafe { list.move_to_back(n[0]) };

    assert!(*list.back().unwrap().get() == 0);
    assert!(*list.front().unwrap().get() == 1);
}

// @godot-test: [List] Move before
#[test]
fn cpp_doctest_move_before() {
    let mut list = List::<i32>::new();
    let mut n = [core::ptr::null_mut(); 4];
    populate_integers(&mut list, &mut n);

    // SAFETY: elements of `list`.
    unsafe {
        list.move_before(n[3], n[1]);

        assert!(list.front().unwrap().next().unwrap().get() == (*n[3]).get());
    }
}

fn compare_lists<T: PartialEq + core::fmt::Debug>(result: &List<T>, expected: &List<T>) {
    assert_eq!(result.size(), expected.size());
    let mut result_it = result.front();
    let mut expected_it = expected.front();
    for _ in 0..result.size() {
        assert!(result_it.is_some());
        assert!(expected_it.is_some());
        assert_eq!(result_it.unwrap().get(), expected_it.unwrap().get());
        result_it = result_it.unwrap().next();
        expected_it = expected_it.unwrap().next();
    }
    assert!(result_it.is_none());
    assert!(expected_it.is_none());

    result_it = result.back();
    expected_it = expected.back();
    for _ in 0..result.size() {
        assert!(result_it.is_some());
        assert!(expected_it.is_some());
        assert_eq!(result_it.unwrap().get(), expected_it.unwrap().get());
        result_it = result_it.unwrap().prev();
        expected_it = expected_it.unwrap().prev();
    }
    assert!(result_it.is_none());
    assert!(expected_it.is_none());
}

// @godot-test: [List] Sort
#[test]
fn cpp_doctest_sort() {
    let mut result = List::<String>::from_slice(&[s("D"), s("B"), s("A"), s("C")]);
    result.sort();
    let expected = List::<String>::from_slice(&[s("A"), s("B"), s("C"), s("D")]);
    compare_lists(&result, &expected);

    let mut empty_result = List::<i32>::from_slice(&[]);
    empty_result.sort();
    let empty_expected = List::<i32>::from_slice(&[]);
    compare_lists(&empty_result, &empty_expected);

    let mut one_result = List::<i32>::from_slice(&[1]);
    one_result.sort();
    let one_expected = List::<i32>::from_slice(&[1]);
    compare_lists(&one_result, &one_expected);

    let mut reversed_result = List::<f32>::from_slice(&[2.0, 1.5, 1.0]);
    reversed_result.sort();
    let reversed_expected = List::<f32>::from_slice(&[1.0, 1.5, 2.0]);
    compare_lists(&reversed_result, &reversed_expected);

    let mut already_sorted_result = List::<i32>::from_slice(&[1, 2, 3, 4, 5]);
    already_sorted_result.sort();
    let already_sorted_expected = List::<i32>::from_slice(&[1, 2, 3, 4, 5]);
    compare_lists(&already_sorted_result, &already_sorted_expected);

    let mut with_duplicates_result = List::<i32>::from_slice(&[1, 2, 3, 1, 2, 3]);
    with_duplicates_result.sort();
    let with_duplicates_expected = List::<i32>::from_slice(&[1, 1, 2, 2, 3, 3]);
    compare_lists(&with_duplicates_result, &with_duplicates_expected);
}

/// `list.front()` / `list.back()` of a non-`const` list, and the element links, as pointers.
fn front(l: &mut List<i32>) -> E<i32> {
    l.front_mut()
}
fn back(l: &mut List<i32>) -> E<i32> {
    l.back_mut()
}
/// # Safety
/// `e` is a live element.
unsafe fn next(e: E<i32>) -> E<i32> {
    // SAFETY: caller's contract.
    unsafe { (*e).next_mut() }
}
/// # Safety
/// `e` is a live element.
unsafe fn prev(e: E<i32>) -> E<i32> {
    // SAFETY: caller's contract.
    unsafe { (*e).prev_mut() }
}

// @godot-test: [List] Swap adjacent front and back
#[test]
fn cpp_doctest_swap_adjacent_front_and_back() {
    let mut list = List::<i32>::new();
    let mut n = [core::ptr::null_mut(); 2];
    populate_integers(&mut list, &mut n);

    // SAFETY: elements of `list`.
    unsafe {
        let (f, b) = (front(&mut list), back(&mut list));
        list.swap(f, b);

        assert!(prev(front(&mut list)).is_null());
        assert!(front(&mut list) != next(front(&mut list)));

        assert!(front(&mut list) == n[1]);
        assert!(back(&mut list) == n[0]);

        assert!(next(back(&mut list)).is_null());
        assert!(back(&mut list) != prev(back(&mut list)));
    }
}

// @godot-test: [List] Swap first adjacent pair
#[test]
fn cpp_doctest_swap_first_adjacent_pair() {
    let mut list = List::<i32>::new();
    let mut n = [core::ptr::null_mut(); 4];
    populate_integers(&mut list, &mut n);

    // SAFETY: elements of `list`.
    unsafe {
        list.swap(n[0], n[1]);

        assert!(prev(front(&mut list)).is_null());
        assert!(front(&mut list) != next(front(&mut list)));

        assert!(front(&mut list) == n[1]);
        assert!(next(front(&mut list)) == n[0]);
        assert!(prev(back(&mut list)) == n[2]);
        assert!(back(&mut list) == n[3]);

        assert!(next(back(&mut list)).is_null());
        assert!(back(&mut list) != prev(back(&mut list)));
    }
}

// @godot-test: [List] Swap middle adjacent pair
#[test]
fn cpp_doctest_swap_middle_adjacent_pair() {
    let mut list = List::<i32>::new();
    let mut n = [core::ptr::null_mut(); 4];
    populate_integers(&mut list, &mut n);

    // SAFETY: elements of `list`.
    unsafe {
        list.swap(n[1], n[2]);

        assert!(prev(front(&mut list)).is_null());

        assert!(front(&mut list) == n[0]);
        assert!(next(front(&mut list)) == n[2]);
        assert!(prev(back(&mut list)) == n[1]);
        assert!(back(&mut list) == n[3]);

        assert!(next(back(&mut list)).is_null());
    }
}

// @godot-test: [List] Swap last adjacent pair
#[test]
fn cpp_doctest_swap_last_adjacent_pair() {
    let mut list = List::<i32>::new();
    let mut n = [core::ptr::null_mut(); 4];
    populate_integers(&mut list, &mut n);

    // SAFETY: elements of `list`.
    unsafe {
        list.swap(n[2], n[3]);

        assert!(prev(front(&mut list)).is_null());

        assert!(front(&mut list) == n[0]);
        assert!(next(front(&mut list)) == n[1]);
        assert!(prev(back(&mut list)) == n[3]);
        assert!(back(&mut list) == n[2]);

        assert!(next(back(&mut list)).is_null());
    }
}

// @godot-test: [List] Swap first cross pair
#[test]
fn cpp_doctest_swap_first_cross_pair() {
    let mut list = List::<i32>::new();
    let mut n = [core::ptr::null_mut(); 4];
    populate_integers(&mut list, &mut n);

    // SAFETY: elements of `list`.
    unsafe {
        list.swap(n[0], n[2]);

        assert!(prev(front(&mut list)).is_null());

        assert!(front(&mut list) == n[2]);
        assert!(next(front(&mut list)) == n[1]);
        assert!(prev(back(&mut list)) == n[0]);
        assert!(back(&mut list) == n[3]);

        assert!(next(back(&mut list)).is_null());
    }
}

// @godot-test: [List] Swap last cross pair
#[test]
fn cpp_doctest_swap_last_cross_pair() {
    let mut list = List::<i32>::new();
    let mut n = [core::ptr::null_mut(); 4];
    populate_integers(&mut list, &mut n);

    // SAFETY: elements of `list`.
    unsafe {
        list.swap(n[1], n[3]);

        assert!(prev(front(&mut list)).is_null());

        assert!(front(&mut list) == n[0]);
        assert!(next(front(&mut list)) == n[3]);
        assert!(prev(back(&mut list)) == n[2]);
        assert!(back(&mut list) == n[1]);

        assert!(next(back(&mut list)).is_null());
    }
}

// @godot-test: [List] Swap edges
#[test]
fn cpp_doctest_swap_edges() {
    let mut list = List::<i32>::new();
    let mut n = [core::ptr::null_mut(); 4];
    populate_integers(&mut list, &mut n);

    // SAFETY: elements of `list`.
    unsafe {
        list.swap(n[1], n[3]);

        assert!(prev(front(&mut list)).is_null());

        assert!(front(&mut list) == n[0]);
        assert!(next(front(&mut list)) == n[3]);
        assert!(prev(back(&mut list)) == n[2]);
        assert!(back(&mut list) == n[1]);

        assert!(next(back(&mut list)).is_null());
    }
}

// @godot-test: [List] Swap middle (values check)
#[test]
fn cpp_doctest_swap_middle_values_check() {
    let mut list = List::<String>::new();
    let n_str1 = list.push_back(&s("Still"));
    let n_str2 = list.push_back(&s("waiting"));
    let n_str3 = list.push_back(&s("for"));
    let n_str4 = list.push_back(&s("Godot."));

    // SAFETY: elements of `list`.
    unsafe {
        assert!((*n_str1).get() == "Still");
        assert!((*n_str4).get() == "Godot.");

        assert!(list.front().unwrap().get() == "Still");
        assert!(list.front().unwrap().next().unwrap().get() == "waiting");
        assert!(list.back().unwrap().prev().unwrap().get() == "for");
        assert!(list.back().unwrap().get() == "Godot.");

        list.swap(n_str2, n_str3);

        assert!(list.front().unwrap().next().unwrap().get() == "for");
        assert!(list.back().unwrap().prev().unwrap().get() == "waiting");
    }
}

/// The two `Variant` values of the C++ test.
#[derive(Clone, Debug, Default, PartialEq)]
enum TestVariant {
    #[default]
    Nil,
    String(String),
    Color(f32, f32, f32),
}

// @godot-test: [List] Swap front and back (values check)
#[test]
fn cpp_doctest_swap_front_and_back_values_check() {
    let mut list = List::<TestVariant>::new();
    let str_ = TestVariant::String(s("Godot"));
    let n_str = list.push_back(&str_);
    let color = TestVariant::Color(0.0, 0.0, 1.0);
    let n_color = list.push_back(&color);

    assert!(*list.front().unwrap().get() == TestVariant::String(s("Godot")));
    assert!(*list.back().unwrap().get() == TestVariant::Color(0.0, 0.0, 1.0));

    // SAFETY: elements of `list`.
    unsafe { list.swap(n_str, n_color) };

    assert!(*list.front().unwrap().get() == TestVariant::Color(0.0, 0.0, 1.0));
    assert!(*list.back().unwrap().get() == TestVariant::String(s("Godot")));
}

// @godot-test: [List] Swap adjacent back and front (reverse order of elements)
#[test]
fn cpp_doctest_swap_adjacent_back_and_front_reverse_order() {
    let mut list = List::<i32>::new();
    let mut n = [core::ptr::null_mut(); 2];
    populate_integers(&mut list, &mut n);

    // SAFETY: elements of `list`.
    unsafe {
        list.swap(n[1], n[0]);

        let mut it = front(&mut list);
        while !it.is_null() {
            let prev_it = it;
            it = next(it);
            if it == prev_it {
                panic!("Infinite loop detected.");
            }
        }
    }
}

// --- oracle cases ---------------------------------------------------------------------------

fn value(case: &str) -> Vec<Value> {
    as_list(&golden(UNIT, case)["value"]).clone()
}

static ERRORS: Mutex<Vec<(std::thread::ThreadId, String)>> = Mutex::new(Vec::new());

#[allow(clippy::too_many_arguments)]
fn handler(
    _ud: *mut c_void,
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
        let _ = writeln!(o, "REC {rec}");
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
        CoreGlobals::print_ready.store(true, Relaxed);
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

/// The records of a golden call list, `_err_print_index_error` formatted as the engine does.
fn recs_of(v: &Value) -> Vec<String> {
    as_list(v)
        .iter()
        .filter(|c| tag(c) != "String")
        .map(|c| {
            let c = as_list(c);
            if as_string(&c[0]) == "index_error" {
                let fatal = if as_bool(&c[8]) { "FATAL: " } else { "" };
                format!(
                    "{}|{fatal}Index {} = {} is out of bounds ({} = {}).|{}|{}|0",
                    as_string(&c[1]),
                    as_string(&c[4]),
                    as_int(&c[2]),
                    as_string(&c[5]),
                    as_int(&c[3]),
                    as_string(&c[6]),
                    as_bool(&c[7])
                )
            } else {
                format!(
                    "{}|{}|{}|{}|{}",
                    as_string(&c[1]),
                    as_string(&c[2]),
                    as_string(&c[3]),
                    as_bool(&c[4]),
                    as_int(&c[5])
                )
            }
        })
        .collect()
}

#[derive(PartialEq, Debug)]
struct State {
    forward: Vec<i64>,
    backward: Vec<i64>,
    size: i64,
    empty: bool,
    has_data: bool,
}

fn state<A: Allocator>(l: &List<i32, A>) -> State {
    let mut backward = Vec::new();
    let mut e = l.back();
    while let Some(x) = e {
        backward.push(*x.get() as i64);
        e = x.prev();
    }
    State {
        forward: l.iter().map(|v| *v as i64).collect(),
        backward,
        size: l.size() as i64,
        empty: l.is_empty(),
        has_data: !l.id().is_null(),
    }
}

fn ints(v: &Value) -> Vec<i64> {
    as_list(v).iter().map(as_int).collect()
}

fn state_of(v: &Value) -> State {
    let v = as_list(v);
    State {
        forward: ints(&v[0]),
        backward: ints(&v[1]),
        size: as_int(&v[2]),
        empty: as_bool(&v[3]),
        has_data: as_bool(&v[4]),
    }
}

fn mixed(v: &Value) -> Vec<String> {
    as_list(v)
        .iter()
        .map(|x| match tag(x) {
            "bool" => as_bool(x).to_string(),
            _ => as_int(x).to_string(),
        })
        .collect()
}

#[test]
fn errors_match_cpp() {
    install();
    take_errors();
    let mut rows = Vec::new();
    let mut a = List::<i32>::from_slice(&[1, 2]);
    let mut b = List::<i32>::from_slice(&[3]);
    let b0 = b.front_mut();
    let mut empty = List::<i32>::new();
    // SAFETY: live elements (of `a` or `b`), or null.
    unsafe {
        rows.push(a.erase_element(b0).to_string()); // another list's element
        let f = a.front_mut();
        a.swap(core::ptr::null_mut(), f);
        a.swap(b0, f);
        a.swap(f, b0);
        a.move_to_back(b0);
        a.move_to_front(b0);
        rows.push(a.erase_element(core::ptr::null_mut()).to_string());
        rows.push(a.erase(&9).to_string());
        rows.push(empty.erase_element(b0).to_string());
    }
    empty.pop_back();
    empty.pop_front();
    let v = value("errors");
    assert_eq!(rows, mixed(&v[0]));
    assert_eq!(state(&a), state_of(&v[1]));
    assert_eq!(state(&b), state_of(&v[2]));
    assert_eq!(state(&empty), state_of(&v[3]));
    assert_eq!(take_errors(), recs_of(&v[4]));
}

/// Child side of [`crashes_match_cpp`] (a no-op test in the normal run).
#[test]
fn child_case() {
    let Some(case) = std::env::var_os(CHILD_ENV) else {
        return;
    };
    install();
    // SAFETY: elements of live lists.
    unsafe {
        match case.to_str().unwrap() {
            "insert_after_foreign" => {
                let mut a = List::<i32>::from_slice(&[1]);
                let mut b = List::<i32>::from_slice(&[2]);
                a.insert_after(b.front_mut(), &5);
            }
            "insert_before_foreign" => {
                let mut a = List::<i32>::from_slice(&[1]);
                let mut b = List::<i32>::from_slice(&[2]);
                a.insert_before(b.front_mut(), &5);
            }
            "insert_after_no_data" => {
                let mut a = List::<i32>::new();
                let mut b = List::<i32>::from_slice(&[2]);
                a.insert_after(b.front_mut(), &5);
            }
            "get_out_of_range" => {
                let mut a = List::<i32>::from_slice(&[1, 2]);
                let _ = a.get_mut(2);
            }
            "get_const_negative" => {
                let a = List::<i32>::from_slice(&[1, 2]);
                let _ = a.get(-1);
            }
            c => panic!("unknown case {c}"),
        }
    }
    println!("RETURNED");
}

#[test]
fn crashes_match_cpp() {
    use std::os::unix::process::ExitStatusExt;
    for case in [
        "insert_after_foreign",
        "insert_before_foreign",
        "insert_after_no_data",
        "get_out_of_range",
        "get_const_negative",
    ] {
        let out = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "child_case", "--nocapture", "--test-threads=1"])
            .env(CHILD_ENV, case)
            .output()
            .unwrap();
        let text = String::from_utf8_lossy(&out.stdout).into_owned();
        let recs: Vec<String> = text
            .lines()
            .filter_map(|l| l.find("REC ").map(|i| l[i + 4..].to_owned()))
            .collect();
        let v = value(case);
        assert_eq!(recs, recs_of(&v[0]), "{case}: records before the trap");
        assert!(!text.contains("RETURNED"), "{case}: must not return");
        let sig = out.status.signal().unwrap_or(-1);
        if cfg!(any(target_arch = "x86", target_arch = "x86_64")) {
            assert_eq!(sig as i64, as_int(&v[1]), "{case}: terminating signal");
        } else {
            assert_ne!(sig, -1, "{case}: must die from a signal");
        }
    }
}

static ALLOCS: AtomicI64 = AtomicI64::new(0);
static FREES: AtomicI64 = AtomicI64::new(0);

struct CountingAllocator;
impl Allocator for CountingAllocator {
    unsafe fn alloc(memory: usize) -> *mut c_void {
        ALLOCS.fetch_add(1, Relaxed);
        // SAFETY: caller's contract.
        unsafe { DefaultAllocator::alloc(memory) }
    }
    unsafe fn free(ptr: *mut c_void) {
        FREES.fetch_add(1, Relaxed);
        // SAFETY: caller's contract.
        unsafe { DefaultAllocator::free(ptr) }
    }
}
type CL = List<i32, CountingAllocator>;

#[test]
fn data_life_matches_cpp() {
    install();
    take_errors();
    let counts = || vec![ALLOCS.load(Relaxed), FREES.load(Relaxed)];
    let v = value("data_life");
    let exp = as_list(&v[0]);
    let check = |k: usize, got: Vec<i64>, st: Option<State>| {
        let row = as_list(&exp[k]);
        assert_eq!(got, ints(&row[0]), "counts, row {k}");
        if let Some(st) = st {
            assert_eq!(st, state_of(&row[1]), "state, row {k}");
        }
    };
    {
        let mut l = CL::new();
        check(0, counts(), Some(state(&l)));
        l.push_back(&1);
        check(1, counts(), Some(state(&l)));
        l.push_front(&0);
        l.erase(&0);
        l.erase(&1);
        check(2, counts(), Some(state(&l)));
        let e = l.push_back(&2);
        // SAFETY: an element of `l`.
        unsafe { List_Element::erase(e) };
        check(3, counts(), Some(state(&l)));
        l.push_back(&3);
        check(4, counts(), Some(state(&l)));
        l.clear();
        check(5, counts(), Some(state(&l)));
        let f = l.push_back(&4);
        // SAFETY: an element of `l`.
        unsafe { List_Element::erase(f) };
    }
    check(6, counts(), None);
    {
        let mut s = CL::from_slice(&[1, 2]);
        let mut t = CL::new();
        let e = t.push_back(&9);
        // SAFETY: an element of `t`.
        unsafe { List_Element::erase(e) };
        t.assign_move(&mut s); // the empty `_Data` of `t` is leaked, as in C++
        check(7, counts(), Some(state(&t)));
        check(8, counts(), Some(state(&s)));
    }
    check(9, counts(), None);
    {
        let mut one = CL::from_slice(&[7]);
        let f = one.front_mut();
        // SAFETY: the only element of `one`.
        unsafe { one.move_before(f, core::ptr::null_mut()) };
        let row = as_list(&exp[10]);
        assert_eq!(counts(), ints(&row[0]));
        assert_eq!(one.front().is_none(), as_bool(&row[1]));
        assert_eq!(one.back().is_some(), as_bool(&row[2]));
        assert_eq!(one.size() as i64, as_int(&row[3]));
    } // ~List: no front, size 1: error, nothing freed
    check(11, counts(), None);
    assert_eq!(take_errors(), recs_of(&v[1]));
}

#[test]
fn transfer_matches_cpp() {
    install();
    take_errors();
    let mut a = List::<i32>::from_slice(&[1, 2, 3]);
    let mut b = List::<i32>::new();
    // SAFETY: elements of `a` and `b`.
    let third = unsafe {
        let e2 = a.find_mut(&2);
        List_Element::transfer_to_back(e2, &mut b);
        let e1 = a.front_mut();
        List_Element::transfer_to_back(e1, &mut b);
        let e3 = a.front_mut();
        List_Element::transfer_to_back(e3, &mut b); // a keeps an empty `_Data`
        let f = b.front_mut();
        List_Element::transfer_to_back(f, &mut b); // to the back of its own list
        *b.front().unwrap().next().unwrap().next().unwrap().get() == 2
    };
    let v = value("transfer");
    assert_eq!(state(&a), state_of(&v[0]));
    assert_eq!(state(&b), state_of(&v[1]));
    assert_eq!(third, as_bool(&v[2]));
    assert_eq!(take_errors(), recs_of(&v[3]));
}

#[derive(Default)]
struct ByTens;
impl Compare<i32> for ByTens {
    fn compare(&self, a: &i32, b: &i32) -> bool {
        a / 10 < b / 10
    }
}
#[derive(Default)]
struct Greater;
impl Compare<i32> for Greater {
    fn compare(&self, a: &i32, b: &i32) -> bool {
        a > b
    }
}

#[test]
fn sorting_matches_cpp() {
    install();
    take_errors();
    let mut l = List::<i32>::from_slice(&[31, 12, 35, 18, 11, 33, 20, 15]);
    l.sort_custom::<ByTens>(); // stable
    let mut g = List::<i32>::from_slice(&[3, 1, 2]);
    g.sort_custom::<Greater>();
    let mut m = List::<i32>::from_slice(&[5, 3, 9, 1, 7, 3]);
    m.sort();
    let mut r = List::<i32>::from_slice(&[1, 2, 3, 4, 5]);
    r.reverse();
    let mut r2 = List::<i32>::from_slice(&[1, 2, 3, 4]);
    r2.reverse();
    let v = value("sorting");
    assert_eq!(state(&l), state_of(&v[0]));
    assert_eq!(state(&g), state_of(&v[1]));
    assert_eq!(state(&m), state_of(&v[2]));
    assert_eq!(state(&r), state_of(&v[3]));
    assert_eq!(state(&r2), state_of(&v[4]));
    assert_eq!(take_errors(), recs_of(&v[5]));
}

#[test]
fn finding_matches_cpp() {
    install();
    take_errors();
    let mut l = List::<String>::new();
    l.push_back(&s("a"));
    l.push_back(&s("bc"));
    l.push_back(&s("bc"));
    let rows = vec![
        core::ptr::eq(l.find("bc").unwrap(), l.front().unwrap().next().unwrap()).to_string(),
        l.find("zz").is_none().to_string(),
        (l.find_mut(&s("a")) == l.front_mut()).to_string(),
        l.erase(&s("bc")).to_string(),
        l.size().to_string(),
        (l.back().unwrap().get() == "bc").to_string(),
    ];
    let v = value("finding");
    assert_eq!(rows, mixed(&v[0]));
    assert_eq!(take_errors(), recs_of(&v[1]));
}

#[test]
fn iterators_match_cpp() {
    install();
    take_errors();
    let mut l = List::<i32>::from_slice(&[1, 2, 3]);
    let mut rows: Vec<String> = Vec::new();
    // SAFETY: the iterators point at elements of `l` (or are compared only).
    unsafe {
        let mut it = l.begin();
        rows.push(it.get().to_string());
        it.inc();
        rows.push(it.get().to_string());
        *it.get() = 20;
        it.inc();
        it.dec();
        rows.push(it.get().to_string());
        rows.push((it != l.end()).to_string());
        let mut cit: List_ConstIterator<i32> = it.into();
        rows.push(cit.get().to_string());
        cit.inc();
        cit.inc();
        rows.push((cit == l.end_const()).to_string());
        let def = List_Iterator::<i32>::default();
        rows.push((def == l.end()).to_string());
        let e = l.front_mut();
        rows.push((**e).to_string()); // Element::operator*
        rows.push((*(*e).next_mut()).abs().to_string()); // Element::operator->
    }
    let v = value("iterators");
    assert_eq!(rows, mixed(&v[0]));
    assert_eq!(state(&l), state_of(&v[1]));
    assert_eq!(take_errors(), recs_of(&v[2]));
}

#[test]
fn copies_match_cpp() {
    install();
    take_errors();
    let mut a = List::<i32>::from_slice(&[1, 2, 3]);
    let mut b = a.clone();
    let mut c = List::<i32>::from_slice(&[9, 8]);
    c.assign(&a);
    a.push_back(&4);
    let m = List::from_moved(&mut b);
    let mut t = List::<i32>::from_slice(&[7]);
    t.assign_move(&mut c);
    let id_null = List::<i32>::new().id().is_null();
    let v = value("copies");
    assert_eq!(state(&a), state_of(&v[0]));
    assert_eq!(state(&b), state_of(&v[1]));
    assert_eq!(state(&c), state_of(&v[2]));
    assert_eq!(state(&m), state_of(&v[3]));
    assert_eq!(state(&t), state_of(&v[4]));
    assert_eq!(id_null, as_bool(&v[5]));
    let mut d = List::<i32>::from_slice(&[5]);
    d.clone_from(&a); // operator=(const List &)
    assert_eq!(state(&d), state(&a));
    assert_eq!(take_errors(), recs_of(&v[6]));
}
