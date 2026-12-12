//! Parity tests for unit core/os/time_enums.
//! Goldens: port/golden/core__os__time_enums/ from the standalone C++ oracle
//! port/oracle/standalone/core__os__time_enums.cpp: [value, HashMapHasherDefault::hash]
//! per enumerator, size and signedness of the underlying type.
//! The C++ tree has no doctest TEST_CASE for this unit.
// @godot-unit: core/os/time_enums

use gd_core::os::time_enums::{Month, Weekday};
use gd_core::templates::hashfuncs::{HashMapComparatorDefault, HashMapHasherDefault};
use gd_parity::{Value, as_bool, as_int, as_list, as_u64, golden};

fn check(case: &str, got: Vec<(i64, u32)>, size: usize, signed: bool) {
    let v = as_list(&golden("core/os/time_enums", case)["value"]).clone();
    let exp: Vec<(i64, u32)> = as_list(&v[0])
        .iter()
        .map(|r: &Value| {
            let r = as_list(r);
            (as_int(&r[0]), as_u64(&r[1]) as u32)
        })
        .collect();
    assert_eq!(got, exp);
    assert_eq!(size as i64, as_int(&v[1]));
    assert_eq!(signed, as_bool(&v[2]));
}

#[test]
fn month_matches_cpp() {
    let all = [
        Month::MonthJanuary,
        Month::MonthFebruary,
        Month::MonthMarch,
        Month::MonthApril,
        Month::MonthMay,
        Month::MonthJune,
        Month::MonthJuly,
        Month::MonthAugust,
        Month::MonthSeptember,
        Month::MonthOctober,
        Month::MonthNovember,
        Month::MonthDecember,
    ];
    let got = all
        .iter()
        .map(|m| (m.0 as i64, HashMapHasherDefault::hash(m)))
        .collect();
    check("month", got, size_of::<Month>(), false);
    assert!(HashMapComparatorDefault::<Month>::compare(
        &Month::MonthMay,
        &Month(5)
    ));
}

#[test]
fn weekday_matches_cpp() {
    let all = [
        Weekday::WeekdaySunday,
        Weekday::WeekdayMonday,
        Weekday::WeekdayTuesday,
        Weekday::WeekdayWednesday,
        Weekday::WeekdayThursday,
        Weekday::WeekdayFriday,
        Weekday::WeekdaySaturday,
    ];
    let got = all
        .iter()
        .map(|w| (w.0 as i64, HashMapHasherDefault::hash(w)))
        .collect();
    check("weekday", got, size_of::<Weekday>(), false);
}
