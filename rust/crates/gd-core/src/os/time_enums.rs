//! Port of `core/os/time_enums.h`: `Month` (starting at 1, like the Windows `SYSTEMTIME`
//! structure) and `Weekday`.
//!
//! C++ unscoped enums may hold values outside their enumerators: they are
//! `#[repr(transparent)]` newtypes over their underlying type, measured by the oracle
//! (`Month`: `unsigned int`, `Weekday`: `uint8_t`), with the enumerators as constants (names:
//! ADR-0005). As in C++, they hash as their underlying integer in the hash containers
//! (ADR-0014 §4).
// @godot-unit: core/os/time_enums

/// `enum Month`.
// @godot-symbol: Month
#[repr(transparent)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Month(pub u32);

impl Month {
    // @godot-symbol: Month::MONTH_JANUARY
    pub const MonthJanuary: Month = Month(1);
    // @godot-symbol: Month::MONTH_FEBRUARY
    pub const MonthFebruary: Month = Month(2);
    // @godot-symbol: Month::MONTH_MARCH
    pub const MonthMarch: Month = Month(3);
    // @godot-symbol: Month::MONTH_APRIL
    pub const MonthApril: Month = Month(4);
    // @godot-symbol: Month::MONTH_MAY
    pub const MonthMay: Month = Month(5);
    // @godot-symbol: Month::MONTH_JUNE
    pub const MonthJune: Month = Month(6);
    // @godot-symbol: Month::MONTH_JULY
    pub const MonthJuly: Month = Month(7);
    // @godot-symbol: Month::MONTH_AUGUST
    pub const MonthAugust: Month = Month(8);
    // @godot-symbol: Month::MONTH_SEPTEMBER
    pub const MonthSeptember: Month = Month(9);
    // @godot-symbol: Month::MONTH_OCTOBER
    pub const MonthOctober: Month = Month(10);
    // @godot-symbol: Month::MONTH_NOVEMBER
    pub const MonthNovember: Month = Month(11);
    // @godot-symbol: Month::MONTH_DECEMBER
    pub const MonthDecember: Month = Month(12);
}

/// `enum Weekday : uint8_t`.
// @godot-symbol: Weekday
#[repr(transparent)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Weekday(pub u8);

impl Weekday {
    // @godot-symbol: Weekday::WEEKDAY_SUNDAY
    pub const WeekdaySunday: Weekday = Weekday(0);
    // @godot-symbol: Weekday::WEEKDAY_MONDAY
    pub const WeekdayMonday: Weekday = Weekday(1);
    // @godot-symbol: Weekday::WEEKDAY_TUESDAY
    pub const WeekdayTuesday: Weekday = Weekday(2);
    // @godot-symbol: Weekday::WEEKDAY_WEDNESDAY
    pub const WeekdayWednesday: Weekday = Weekday(3);
    // @godot-symbol: Weekday::WEEKDAY_THURSDAY
    pub const WeekdayThursday: Weekday = Weekday(4);
    // @godot-symbol: Weekday::WEEKDAY_FRIDAY
    pub const WeekdayFriday: Weekday = Weekday(5);
    // @godot-symbol: Weekday::WEEKDAY_SATURDAY
    pub const WeekdaySaturday: Weekday = Weekday(6);
}

crate::hash_map_hasher_default_enum!(Month => u32, |value| value.0);
crate::hash_map_hasher_default_enum!(Weekday => u8, |value| value.0);
crate::hash_map_comparator_default_eq!(Month, Weekday);
