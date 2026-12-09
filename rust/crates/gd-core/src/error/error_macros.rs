//! Port of `core/error/error_macros.h` + `core/error/error_macros.cpp` — error
//! reporting functions, the registered error handlers, and the `ERR_*`, `WARN_*`,
//! `CRASH_*`, `DEV_*` macros (ADR-0012).
//!
//! Macros keep the C++ names in snake_case (`ERR_FAIL_COND_V_MSG` →
//! [`err_fail_cond_v_msg!`](crate::err_fail_cond_v_msg)) and produce the same
//! strings: `"Condition \"<cond>\" is true. Returning: <retval>"`, … The text of a
//! condition / index / size / parameter / return value is `stringify!` of the Rust
//! expression; when it differs from the C++ source text (renamed `p_` parameters,
//! Rust syntax), write the C++ text after `=>`:
//! `err_fail_cond_v!(index < 0 => "p_index < 0", Vector2::ZERO => "Vector2()")`.
//! `FUNCTION_STR` is the unqualified name of the enclosing Rust function (C++
//! `__FUNCTION__`), `__FILE__`/`__LINE__` are the Rust ones (ADR-0012).
// @godot-unit: core/error/error_macros

use crate::core_globals::CoreGlobals;
use crate::typedefs::{_global_lock, _global_unlock};
use std::borrow::Cow;
use std::cell::Cell;
use std::ffi::c_void;
use std::io::Write;
use std::sync::atomic::{AtomicPtr, Ordering};

/// `enum ErrorHandlerType`.
// @godot-symbol: ErrorHandlerType
#[repr(i32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ErrorHandlerType {
    // @godot-symbol: ErrorHandlerType::ERR_HANDLER_ERROR
    ErrHandlerError = 0,
    // @godot-symbol: ErrorHandlerType::ERR_HANDLER_WARNING
    ErrHandlerWarning = 1,
    // @godot-symbol: ErrorHandlerType::ERR_HANDLER_SCRIPT
    ErrHandlerScript = 2,
    // @godot-symbol: ErrorHandlerType::ERR_HANDLER_SHADER
    ErrHandlerShader = 3,
}

/// `constexpr const char *_error_handler_type_string(ErrorHandlerType)`. The C++
/// `"UNKNOWN ERROR"` fallback is for out-of-range casts, which a Rust enum cannot hold.
// @godot-symbol: _error_handler_type_string(ErrorHandlerType)
pub const fn _error_handler_type_string(type_: ErrorHandlerType) -> &'static str {
    match type_ {
        ErrorHandlerType::ErrHandlerError => "ERROR",
        ErrorHandlerType::ErrHandlerWarning => "WARNING",
        ErrorHandlerType::ErrHandlerScript => "SCRIPT ERROR",
        ErrorHandlerType::ErrHandlerShader => "SHADER ERROR",
    }
}

/// Pointer to the error handler printing function.
/// Parameters: userdata, function, file, line, error, explanation, editor_notify, type.
// @godot-symbol: ErrorHandlerFunc
pub type ErrorHandlerFunc = fn(*mut c_void, &str, &str, i32, &str, &str, bool, ErrorHandlerType);

/// `struct ErrorHandlerList` — an intrusive list node owned by the caller, which
/// must keep it alive (and not move it) while it is registered.
// @godot-symbol: ErrorHandlerList
#[derive(Debug)]
pub struct ErrorHandlerList {
    // @godot-symbol: ErrorHandlerList::errfunc
    pub errfunc: Option<ErrorHandlerFunc>,
    // @godot-symbol: ErrorHandlerList::userdata
    pub userdata: *mut c_void,
    // @godot-symbol: ErrorHandlerList::next
    pub next: *mut ErrorHandlerList,
}

impl Default for ErrorHandlerList {
    fn default() -> Self {
        ErrorHandlerList {
            errfunc: None,
            userdata: core::ptr::null_mut(),
            next: core::ptr::null_mut(),
        }
    }
}

// SAFETY: the list is only traversed/modified under the global lock (as in C++).
unsafe impl Send for ErrorHandlerList {}
unsafe impl Sync for ErrorHandlerList {}

/// `static ErrorHandlerList *error_handler_list` (guarded by `_global_lock()`).
// @godot-symbol: error_handler_list
static error_handler_list: AtomicPtr<ErrorHandlerList> = AtomicPtr::new(core::ptr::null_mut());

thread_local! {
    /// `static thread_local bool is_printing_error`.
    // @godot-symbol: is_printing_error
    static is_printing_error: Cell<bool> = const { Cell::new(false) };
}

// @godot-symbol: _err_print_fallback(const char *, const char *, int, const char *, ErrorHandlerType, bool)
fn _err_print_fallback(
    function: Option<&str>,
    file: Option<&str>,
    line: i32,
    error_details: &str,
    type_: ErrorHandlerType,
    reentrance: bool,
) {
    let mut err = std::io::stderr().lock();
    if reentrance {
        let _ = err.write_all(b"While attempting to print an error, another error was printed:\n");
    }

    let _ = writeln!(
        err,
        "{}: {}",
        _error_handler_type_string(type_),
        error_details
    );

    if let (Some(function), Some(file)) = (function, file) {
        let _ = writeln!(err, "   at: {function} ({file}:{line})");
    }
}

/// Registers a handler (removing it first if already registered: no cycles).
///
/// # Safety
/// `handler` must stay valid and pinned until [`remove_error_handler`] is called.
// @godot-symbol: add_error_handler(ErrorHandlerList *)
pub unsafe fn add_error_handler(handler: *mut ErrorHandlerList) {
    // If p_handler is already in error_handler_list
    // we'd better remove it first then we can add it.
    // This prevent cyclic redundancy.
    unsafe { remove_error_handler(handler) };

    _global_lock();

    // SAFETY: caller guarantees validity; list access is under the global lock.
    unsafe { (*handler).next = error_handler_list.load(Ordering::Relaxed) };
    error_handler_list.store(handler, Ordering::Relaxed);

    _global_unlock();
}

/// # Safety
/// Every handler in the list must still be valid (see [`add_error_handler`]).
// @godot-symbol: remove_error_handler(const ErrorHandlerList *)
pub unsafe fn remove_error_handler(handler: *const ErrorHandlerList) {
    _global_lock();

    let mut prev: *mut ErrorHandlerList = core::ptr::null_mut();
    let mut l = error_handler_list.load(Ordering::Relaxed);

    // SAFETY: registered handlers are valid; access is under the global lock.
    unsafe {
        while !l.is_null() {
            if core::ptr::eq(l, handler) {
                if !prev.is_null() {
                    (*prev).next = (*l).next;
                } else {
                    error_handler_list.store((*l).next, Ordering::Relaxed);
                }
                break;
            }
            prev = l;
            l = (*l).next;
        }
    }

    _global_unlock();
}

fn _call_error_handlers(
    function: &str,
    file: &str,
    line: i32,
    error: &str,
    message: &str,
    editor_notify: bool,
    type_: ErrorHandlerType,
) {
    _global_lock();

    let mut l = error_handler_list.load(Ordering::Relaxed);
    // SAFETY: registered handlers are valid; access is under the global lock.
    unsafe {
        while !l.is_null() {
            if let Some(f) = (*l).errfunc {
                f(
                    (*l).userdata,
                    function,
                    file,
                    line,
                    error,
                    message,
                    editor_notify,
                    type_,
                );
            }
            l = (*l).next;
        }
    }

    _global_unlock();
}

/// Main error printing function. The C++ overloads only differ by `const char *` /
/// `String` arguments and an empty `p_message`: all are this function (`message`
/// `""` for the overloads without a message).
// @godot-symbol: _err_print_error(const char *, const char *, int, const char *, const char *, bool, ErrorHandlerType)
// @godot-symbol: _err_print_error(const char *, const char *, int, const char *, bool, ErrorHandlerType)
// @godot-symbol: _err_print_error(const char *, const char *, int, const String &, bool, ErrorHandlerType)
// @godot-symbol: _err_print_error(const char *, const char *, int, const String &, const char *, bool, ErrorHandlerType)
// @godot-symbol: _err_print_error(const char *, const char *, int, const char *, const String &, bool, ErrorHandlerType)
// @godot-symbol: _err_print_error(const char *, const char *, int, const String &, const String &, bool, ErrorHandlerType)
#[inline(never)]
pub fn _err_print_error(
    function: &str,
    file: &str,
    line: i32,
    error: &str,
    message: &str,
    editor_notify: bool,
    type_: ErrorHandlerType,
) {
    let err_details = if !message.is_empty() { message } else { error };

    if !CoreGlobals::print_ready.load(Ordering::Relaxed) {
        _err_print_fallback(Some(function), Some(file), line, err_details, type_, false);
        return;
    }

    if is_printing_error.get() {
        // Fallback if we're already printing an error, to prevent infinite recursion.
        _err_print_fallback(Some(function), Some(file), line, err_details, type_, true);
        return;
    }

    is_printing_error.set(true);

    // @godot-stub: core/os/os, core/object/script_language -- C++ first tries `OS::get_singleton()->print_error(p_function, p_file, p_line,
    // p_error, p_message, p_editor_notify, (Logger::ErrorType)p_type,
    // ScriptServer::capture_script_backtraces(false))`. core/os/os and core/object/script_language
    // are in the core cycle (ROADMAP §3) and not ported yet: no OS singleton can exist before
    // them, so the C++ `else` branch below is the behaviour of every current Rust build.
    // Fallback if errors happen before OS init or after it's destroyed.
    _err_print_fallback(Some(function), Some(file), line, err_details, type_, false);

    _call_error_handlers(function, file, line, error, message, editor_notify, type_);

    is_printing_error.set(false);
}

/// For printing errors when we may crash at any point: no file/line info.
// @godot-symbol: _err_print_error_asap(const String &, ErrorHandlerType)
pub fn _err_print_error_asap(error: &str, type_: ErrorHandlerType) {
    let err_details = error;

    if !CoreGlobals::print_ready.load(Ordering::Relaxed) {
        _err_print_fallback(None, None, 0, err_details, type_, false);
        return;
    }

    if is_printing_error.get() {
        // Fallback if we're already printing an error, to prevent infinite recursion.
        _err_print_fallback(None, None, 0, err_details, type_, true);
        return;
    }

    is_printing_error.set(true);

    // @godot-stub: core/os/os -- C++ first tries `OS::get_singleton()->printerr("%s: %s\n", type, details)`;
    // core/os/os is not ported yet (core cycle): no OS singleton can exist, which is the C++
    // fallback branch below.
    _err_print_fallback(None, None, 0, err_details, type_, false);

    _call_error_handlers("", "", 0, err_details, "", false, type_);

    is_printing_error.set(false);
}

/// Index errors. `"Index <index_str> = <index> is out of bounds (<size_str> = <size>)."`,
/// prefixed with `"FATAL: "` when `fatal`.
// @godot-symbol: _err_print_index_error(const char *, const char *, int, int64_t, int64_t, const char *, const char *, const char *, bool, bool)
// @godot-symbol: _err_print_index_error(const char *, const char *, int, int64_t, int64_t, const char *, const char *, const String &, bool, bool)
#[inline(never)]
#[allow(clippy::too_many_arguments)]
pub fn _err_print_index_error(
    function: &str,
    file: &str,
    line: i32,
    index: i64,
    size: i64,
    index_str: &str,
    size_str: &str,
    message: &str,
    editor_notify: bool,
    fatal: bool,
) {
    let fstr = if fatal { "FATAL: " } else { "" };
    let err = format!("{fstr}Index {index_str} = {index} is out of bounds ({size_str} = {size}).");
    _err_print_error(
        function,
        file,
        line,
        &err,
        message,
        editor_notify,
        ErrorHandlerType::ErrHandlerError,
    );
}

// @godot-symbol: _err_flush_stdout()
#[inline(never)]
pub fn _err_flush_stdout() {
    let _ = std::io::stdout().flush();
}

// Needs OS::get_ticks_msec, GLOBAL_GET, ObjectID, ObjectDB and String, later units of the
// core cycle. Its `Node` part (scene layer) will be an extension point (ADR-0004).
// @godot-wait: _physics_interpolation_warning(const char *, const char *, int, ObjectID, const char *) -- core/os/os, core/config/project_settings, core/object/object_id, core/object/object, core/string/ustring

/// `#define GENERATE_TRAP() __builtin_trap()` (`__debugbreak()` on MSVC): executes
/// the same trapping instruction the C++ compilers emit, so the process dies the same
/// way (x86/x86_64 `ud2` → SIGILL; aarch64 `brk #0x3e8` as GCC → SIGTRAP; MSVC
/// `int3` breakpoint) and debuggers stop on the faulting instruction.
/// Other targets: `abort()` (no portable trap instruction on stable Rust).
// @godot-symbol: #define GENERATE_TRAP
#[cold]
#[inline(always)]
pub fn GENERATE_TRAP() -> ! {
    // SAFETY: each instruction raises a synchronous trap and never returns.
    #[cfg(all(
        any(target_arch = "x86", target_arch = "x86_64"),
        not(target_env = "msvc")
    ))]
    unsafe {
        core::arch::asm!("ud2", options(noreturn, nomem, nostack))
    }
    #[cfg(all(any(target_arch = "x86", target_arch = "x86_64"), target_env = "msvc"))]
    unsafe {
        core::arch::asm!("int3", "ud2", options(noreturn, nomem, nostack))
    }
    #[cfg(target_arch = "aarch64")]
    unsafe {
        core::arch::asm!("brk #0x3e8", options(noreturn, nomem, nostack))
    }
    #[cfg(not(any(target_arch = "x86", target_arch = "x86_64", target_arch = "aarch64")))]
    std::process::abort()
}

// ---------------------------------------------------------------------------
// Support for the macros (no C++ symbol of their own).

/// Message arguments of the `_MSG` macros: `const char *` or `String` in C++.
pub trait ErrorText {
    fn err_text(&self) -> Cow<'_, str>;
}
impl ErrorText for str {
    fn err_text(&self) -> Cow<'_, str> {
        Cow::Borrowed(self)
    }
}
impl ErrorText for &str {
    fn err_text(&self) -> Cow<'_, str> {
        Cow::Borrowed(self)
    }
}
impl ErrorText for std::string::String {
    fn err_text(&self) -> Cow<'_, str> {
        Cow::Borrowed(self.as_str())
    }
}
impl ErrorText for Cow<'_, str> {
    fn err_text(&self) -> Cow<'_, str> {
        Cow::Borrowed(self)
    }
}

/// Values tested by `ERR_FAIL_NULL*` (`m_param == nullptr`).
pub trait ErrIsNull {
    fn err_is_null(&self) -> bool;
}
impl<T: ?Sized> ErrIsNull for *const T {
    fn err_is_null(&self) -> bool {
        self.is_null()
    }
}
impl<T: ?Sized> ErrIsNull for *mut T {
    fn err_is_null(&self) -> bool {
        self.is_null()
    }
}
impl<T> ErrIsNull for Option<T> {
    fn err_is_null(&self) -> bool {
        self.is_none()
    }
}
impl<T: ?Sized> ErrIsNull for core::ptr::NonNull<T> {
    fn err_is_null(&self) -> bool {
        false
    }
}

/// C++ integer types in the index macros: comparisons follow the C++ usual
/// arithmetic conversions (integer promotion, then signed→unsigned when the
/// unsigned operand is at least as wide), so mixed signed/unsigned operands give
/// the C++ result.
pub trait CppInt: Copy {
    const BITS: u32;
    const SIGNED: bool;
    fn to_i128(self) -> i128;
}
macro_rules! cpp_int {
    ($($t:ty: $signed:expr),*) => { $(
        impl CppInt for $t {
            const BITS: u32 = <$t>::BITS;
            const SIGNED: bool = $signed;
            #[inline(always)]
            fn to_i128(self) -> i128 { self as i128 }
        }
    )* };
}
cpp_int!(i8: true, i16: true, i32: true, i64: true, isize: true, u8: false, u16: false, u32: false, u64: false, usize: false);

#[inline(always)]
const fn promote(bits: u32, signed: bool) -> (u32, bool) {
    if bits < 32 {
        (32, true)
    } else {
        (bits, signed)
    }
}

#[inline(always)]
const fn convert(v: i128, bits: u32, signed: bool) -> i128 {
    let shift = 128 - bits;
    if signed {
        (v << shift) >> shift
    } else {
        ((v << shift) as u128 >> shift) as i128
    }
}

/// `a < b` with C++ semantics.
#[inline(always)]
pub fn _cpp_lt<A: CppInt, B: CppInt>(a: A, b: B) -> bool {
    let (ab, asg) = promote(A::BITS, A::SIGNED);
    let (bb, bsg) = promote(B::BITS, B::SIGNED);
    let (bits, signed) = if asg == bsg {
        (ab.max(bb), asg)
    } else {
        let (ub, sb) = if asg { (bb, ab) } else { (ab, bb) };
        if ub >= sb { (ub, false) } else { (sb, true) }
    };
    convert(a.to_i128(), bits, signed) < convert(b.to_i128(), bits, signed)
}

/// `(m_index) < 0 || (m_index) >= (m_size)` with C++ semantics.
#[inline(always)]
pub fn _index_out_of_bounds<I: CppInt, S: CppInt>(index: I, size: S) -> bool {
    _cpp_lt(index, 0i32) || !_cpp_lt(index, size)
}

/// `(m_index) >= (m_size)` with C++ semantics.
#[inline(always)]
pub fn _unsigned_index_out_of_bounds<I: CppInt, S: CppInt>(index: I, size: S) -> bool {
    !_cpp_lt(index, size)
}

/// `int64_t` parameter conversion of `_err_print_index_error` (wrapping).
#[inline(always)]
pub fn _as_i64<T: CppInt>(v: T) -> i64 {
    v.to_i128() as i64
}

/// Name for `FUNCTION_STR` from the `type_name` of a nested item: the last path
/// segment of the enclosing function; closures are C++ lambdas (`operator()`).
pub fn _function_name(type_name: &'static str) -> &'static str {
    let path = type_name
        .strip_suffix("::__gd_function_str")
        .unwrap_or(type_name);
    match path.rsplit("::").next() {
        Some("{{closure}}") => "operator()",
        Some(last) => last,
        None => path,
    }
}

/// `DEV_ENABLED` (feature `dev`), evaluated in this crate (a `cfg!` inside an
/// exported macro would read the *calling* crate's features).
pub const DEV_ENABLED: bool = cfg!(feature = "dev");

// ---------------------------------------------------------------------------
// Macros.

/// `#define FUNCTION_STR __FUNCTION__` — unqualified name of the enclosing function.
// @godot-symbol: #define FUNCTION_STR
#[macro_export]
macro_rules! function_str {
    () => {{
        fn __gd_function_str() {}
        $crate::error::error_macros::_function_name(::core::any::type_name_of_val(
            &__gd_function_str,
        ))
    }};
}

/// Text of an argument: the explicit C++ text after `=>`, else `stringify!`.
#[doc(hidden)]
#[macro_export]
macro_rules! __gd_text {
    ($e:expr => $s:literal) => {
        $s
    };
    ($e:expr) => {
        stringify!($e)
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __gd_err {
    ($error:expr, $msg:expr, $ed:expr, $type:ident) => {
        $crate::error::error_macros::_err_print_error(
            $crate::function_str!(),
            file!(),
            line!() as i32,
            &$error,
            &$crate::error::error_macros::ErrorText::err_text(&$msg),
            $ed,
            $crate::error::error_macros::ErrorHandlerType::$type,
        )
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __gd_index_err {
    ($index:expr, $size:expr, $istr:expr, $sstr:expr, $msg:expr, $ed:expr, $fatal:expr) => {
        $crate::error::error_macros::_err_print_index_error(
            $crate::function_str!(),
            file!(),
            line!() as i32,
            $crate::error::error_macros::_as_i64($index),
            $crate::error::error_macros::_as_i64($size),
            $istr,
            $sstr,
            &$crate::error::error_macros::ErrorText::err_text(&$msg),
            $ed,
            $fatal,
        )
    };
}

/// Evaluate the expression. If it results in an Error != OK, silently return the error.
// @godot-symbol: #define RETURN_IF_ERROR
#[macro_export]
macro_rules! return_if_error {
    ($exp:expr) => {
        let _err_propagate_error: $crate::error::Error = $exp;
        if $crate::typedefs::unlikely(_err_propagate_error != $crate::error::Error::Ok) {
            return _err_propagate_error;
        }
    };
}

// Integer index out of bounds error macros.

#[doc(hidden)]
#[macro_export]
macro_rules! __gd_fail_index {
    ($check:ident, [$i:expr $(=> $is:literal)?], [$s:expr $(=> $ss:literal)?], $msg:expr, $ed:expr, $ret:expr) => {{
        let (__gd_i, __gd_s) = ($i, $s);
        if $crate::typedefs::unlikely($crate::error::error_macros::$check(__gd_i, __gd_s)) {
            $crate::__gd_index_err!(__gd_i, __gd_s, $crate::__gd_text!($i $(=> $is)?), $crate::__gd_text!($s $(=> $ss)?), $msg, $ed, false);
            return $ret;
        }
    }};
}

#[doc(hidden)]
#[macro_export]
macro_rules! __gd_crash_index {
    ($check:ident, [$i:expr $(=> $is:literal)?], [$s:expr $(=> $ss:literal)?], $msg:expr) => {{
        let (__gd_i, __gd_s) = ($i, $s);
        if $crate::typedefs::unlikely($crate::error::error_macros::$check(__gd_i, __gd_s)) {
            $crate::__gd_index_err!(__gd_i, __gd_s, $crate::__gd_text!($i $(=> $is)?), $crate::__gd_text!($s $(=> $ss)?), $msg, false, true);
            $crate::error::error_macros::_err_flush_stdout();
            $crate::error::error_macros::GENERATE_TRAP();
        }
    }};
}

// @godot-symbol: #define ERR_FAIL_INDEX
#[macro_export]
macro_rules! err_fail_index {
    ($i:expr $(=> $is:literal)?, $s:expr $(=> $ss:literal)? $(,)?) => {
        $crate::__gd_fail_index!(_index_out_of_bounds, [$i $(=> $is)?], [$s $(=> $ss)?], "", false, ())
    };
}
// @godot-symbol: #define ERR_FAIL_INDEX_MSG
#[macro_export]
macro_rules! err_fail_index_msg {
    ($i:expr $(=> $is:literal)?, $s:expr $(=> $ss:literal)?, $msg:expr $(,)?) => {
        $crate::__gd_fail_index!(_index_out_of_bounds, [$i $(=> $is)?], [$s $(=> $ss)?], $msg, false, ())
    };
}
// @godot-symbol: #define ERR_FAIL_INDEX_EDMSG
#[macro_export]
macro_rules! err_fail_index_edmsg {
    ($i:expr $(=> $is:literal)?, $s:expr $(=> $ss:literal)?, $msg:expr $(,)?) => {
        $crate::__gd_fail_index!(_index_out_of_bounds, [$i $(=> $is)?], [$s $(=> $ss)?], $msg, true, ())
    };
}
// @godot-symbol: #define ERR_FAIL_INDEX_V
#[macro_export]
macro_rules! err_fail_index_v {
    ($i:expr $(=> $is:literal)?, $s:expr $(=> $ss:literal)?, $r:expr $(,)?) => {
        $crate::__gd_fail_index!(_index_out_of_bounds, [$i $(=> $is)?], [$s $(=> $ss)?], "", false, $r)
    };
}
// @godot-symbol: #define ERR_FAIL_INDEX_V_MSG
#[macro_export]
macro_rules! err_fail_index_v_msg {
    ($i:expr $(=> $is:literal)?, $s:expr $(=> $ss:literal)?, $r:expr, $msg:expr $(,)?) => {
        $crate::__gd_fail_index!(_index_out_of_bounds, [$i $(=> $is)?], [$s $(=> $ss)?], $msg, false, $r)
    };
}
// @godot-symbol: #define ERR_FAIL_INDEX_V_EDMSG
#[macro_export]
macro_rules! err_fail_index_v_edmsg {
    ($i:expr $(=> $is:literal)?, $s:expr $(=> $ss:literal)?, $r:expr, $msg:expr $(,)?) => {
        $crate::__gd_fail_index!(_index_out_of_bounds, [$i $(=> $is)?], [$s $(=> $ss)?], $msg, true, $r)
    };
}
// @godot-symbol: #define CRASH_BAD_INDEX
#[macro_export]
macro_rules! crash_bad_index {
    ($i:expr $(=> $is:literal)?, $s:expr $(=> $ss:literal)? $(,)?) => {
        $crate::__gd_crash_index!(_index_out_of_bounds, [$i $(=> $is)?], [$s $(=> $ss)?], "")
    };
}
// @godot-symbol: #define CRASH_BAD_INDEX_MSG
#[macro_export]
macro_rules! crash_bad_index_msg {
    ($i:expr $(=> $is:literal)?, $s:expr $(=> $ss:literal)?, $msg:expr $(,)?) => {
        $crate::__gd_crash_index!(_index_out_of_bounds, [$i $(=> $is)?], [$s $(=> $ss)?], $msg)
    };
}

// Unsigned integer index out of bounds error macros.

// @godot-symbol: #define ERR_FAIL_UNSIGNED_INDEX
#[macro_export]
macro_rules! err_fail_unsigned_index {
    ($i:expr $(=> $is:literal)?, $s:expr $(=> $ss:literal)? $(,)?) => {
        $crate::__gd_fail_index!(_unsigned_index_out_of_bounds, [$i $(=> $is)?], [$s $(=> $ss)?], "", false, ())
    };
}
// @godot-symbol: #define ERR_FAIL_UNSIGNED_INDEX_MSG
#[macro_export]
macro_rules! err_fail_unsigned_index_msg {
    ($i:expr $(=> $is:literal)?, $s:expr $(=> $ss:literal)?, $msg:expr $(,)?) => {
        $crate::__gd_fail_index!(_unsigned_index_out_of_bounds, [$i $(=> $is)?], [$s $(=> $ss)?], $msg, false, ())
    };
}
// @godot-symbol: #define ERR_FAIL_UNSIGNED_INDEX_EDMSG
#[macro_export]
macro_rules! err_fail_unsigned_index_edmsg {
    ($i:expr $(=> $is:literal)?, $s:expr $(=> $ss:literal)?, $msg:expr $(,)?) => {
        $crate::__gd_fail_index!(_unsigned_index_out_of_bounds, [$i $(=> $is)?], [$s $(=> $ss)?], $msg, true, ())
    };
}
// @godot-symbol: #define ERR_FAIL_UNSIGNED_INDEX_V
#[macro_export]
macro_rules! err_fail_unsigned_index_v {
    ($i:expr $(=> $is:literal)?, $s:expr $(=> $ss:literal)?, $r:expr $(,)?) => {
        $crate::__gd_fail_index!(_unsigned_index_out_of_bounds, [$i $(=> $is)?], [$s $(=> $ss)?], "", false, $r)
    };
}
// @godot-symbol: #define ERR_FAIL_UNSIGNED_INDEX_V_MSG
#[macro_export]
macro_rules! err_fail_unsigned_index_v_msg {
    ($i:expr $(=> $is:literal)?, $s:expr $(=> $ss:literal)?, $r:expr, $msg:expr $(,)?) => {
        $crate::__gd_fail_index!(_unsigned_index_out_of_bounds, [$i $(=> $is)?], [$s $(=> $ss)?], $msg, false, $r)
    };
}
// @godot-symbol: #define ERR_FAIL_UNSIGNED_INDEX_V_EDMSG
#[macro_export]
macro_rules! err_fail_unsigned_index_v_edmsg {
    ($i:expr $(=> $is:literal)?, $s:expr $(=> $ss:literal)?, $r:expr, $msg:expr $(,)?) => {
        $crate::__gd_fail_index!(_unsigned_index_out_of_bounds, [$i $(=> $is)?], [$s $(=> $ss)?], $msg, true, $r)
    };
}
// @godot-symbol: #define CRASH_BAD_UNSIGNED_INDEX
#[macro_export]
macro_rules! crash_bad_unsigned_index {
    ($i:expr $(=> $is:literal)?, $s:expr $(=> $ss:literal)? $(,)?) => {
        $crate::__gd_crash_index!(_unsigned_index_out_of_bounds, [$i $(=> $is)?], [$s $(=> $ss)?], "")
    };
}
// @godot-symbol: #define CRASH_BAD_UNSIGNED_INDEX_MSG
#[macro_export]
macro_rules! crash_bad_unsigned_index_msg {
    ($i:expr $(=> $is:literal)?, $s:expr $(=> $ss:literal)?, $msg:expr $(,)?) => {
        $crate::__gd_crash_index!(_unsigned_index_out_of_bounds, [$i $(=> $is)?], [$s $(=> $ss)?], $msg)
    };
}

// Null reference error macros.

#[doc(hidden)]
#[macro_export]
macro_rules! __gd_fail_null {
    ([$p:expr $(=> $ps:literal)?], $msg:expr, $ed:expr, $ret:expr) => {
        if $crate::typedefs::unlikely($crate::error::error_macros::ErrIsNull::err_is_null(&$p)) {
            $crate::__gd_err!(format!("Parameter \"{}\" is null.", $crate::__gd_text!($p $(=> $ps)?)), $msg, $ed, ErrHandlerError);
            return $ret;
        }
    };
}

// @godot-symbol: #define ERR_FAIL_NULL
#[macro_export]
macro_rules! err_fail_null {
    ($p:expr $(=> $ps:literal)? $(,)?) => {
        $crate::__gd_fail_null!([$p $(=> $ps)?], "", false, ())
    };
}
// @godot-symbol: #define ERR_FAIL_NULL_MSG
#[macro_export]
macro_rules! err_fail_null_msg {
    ($p:expr $(=> $ps:literal)?, $msg:expr $(,)?) => {
        $crate::__gd_fail_null!([$p $(=> $ps)?], $msg, false, ())
    };
}
// @godot-symbol: #define ERR_FAIL_NULL_EDMSG
#[macro_export]
macro_rules! err_fail_null_edmsg {
    ($p:expr $(=> $ps:literal)?, $msg:expr $(,)?) => {
        $crate::__gd_fail_null!([$p $(=> $ps)?], $msg, true, ())
    };
}
// @godot-symbol: #define ERR_FAIL_NULL_V
#[macro_export]
macro_rules! err_fail_null_v {
    ($p:expr $(=> $ps:literal)?, $r:expr $(,)?) => {
        $crate::__gd_fail_null!([$p $(=> $ps)?], "", false, $r)
    };
}
// @godot-symbol: #define ERR_FAIL_NULL_V_MSG
#[macro_export]
macro_rules! err_fail_null_v_msg {
    ($p:expr $(=> $ps:literal)?, $r:expr, $msg:expr $(,)?) => {
        $crate::__gd_fail_null!([$p $(=> $ps)?], $msg, false, $r)
    };
}
// @godot-symbol: #define ERR_FAIL_NULL_V_EDMSG
#[macro_export]
macro_rules! err_fail_null_v_edmsg {
    ($p:expr $(=> $ps:literal)?, $r:expr, $msg:expr $(,)?) => {
        $crate::__gd_fail_null!([$p $(=> $ps)?], $msg, true, $r)
    };
}

// Condition error macros.

#[doc(hidden)]
#[macro_export]
macro_rules! __gd_fail_cond {
    ([$c:expr $(=> $cs:literal)?], $suffix:expr, $msg:expr, $ed:expr, $exit:expr) => {
        if $crate::typedefs::unlikely($c) {
            $crate::__gd_err!(format!("Condition \"{}\" is true.{}", $crate::__gd_text!($c $(=> $cs)?), $suffix), $msg, $ed, ErrHandlerError);
            $exit;
        }
    };
}

// @godot-symbol: #define ERR_FAIL_COND
#[macro_export]
macro_rules! err_fail_cond {
    ($c:expr $(=> $cs:literal)? $(,)?) => {
        $crate::__gd_fail_cond!([$c $(=> $cs)?], "", "", false, return)
    };
}
// @godot-symbol: #define ERR_FAIL_COND_MSG
#[macro_export]
macro_rules! err_fail_cond_msg {
    ($c:expr $(=> $cs:literal)?, $msg:expr $(,)?) => {
        $crate::__gd_fail_cond!([$c $(=> $cs)?], "", $msg, false, return)
    };
}
// @godot-symbol: #define ERR_FAIL_COND_EDMSG
#[macro_export]
macro_rules! err_fail_cond_edmsg {
    ($c:expr $(=> $cs:literal)?, $msg:expr $(,)?) => {
        $crate::__gd_fail_cond!([$c $(=> $cs)?], "", $msg, true, return)
    };
}
// @godot-symbol: #define ERR_FAIL_COND_V
#[macro_export]
macro_rules! err_fail_cond_v {
    ($c:expr $(=> $cs:literal)?, $r:expr $(=> $rs:literal)? $(,)?) => {
        $crate::__gd_fail_cond!([$c $(=> $cs)?], format!(" Returning: {}", $crate::__gd_text!($r $(=> $rs)?)), "", false, return $r)
    };
}
// @godot-symbol: #define ERR_FAIL_COND_V_MSG
#[macro_export]
macro_rules! err_fail_cond_v_msg {
    ($c:expr $(=> $cs:literal)?, $r:expr $(=> $rs:literal)?, $msg:expr $(,)?) => {
        $crate::__gd_fail_cond!([$c $(=> $cs)?], format!(" Returning: {}", $crate::__gd_text!($r $(=> $rs)?)), $msg, false, return $r)
    };
}
// @godot-symbol: #define ERR_FAIL_COND_V_EDMSG
#[macro_export]
macro_rules! err_fail_cond_v_edmsg {
    ($c:expr $(=> $cs:literal)?, $r:expr $(=> $rs:literal)?, $msg:expr $(,)?) => {
        $crate::__gd_fail_cond!([$c $(=> $cs)?], format!(" Returning: {}", $crate::__gd_text!($r $(=> $rs)?)), $msg, true, return $r)
    };
}
// @godot-symbol: #define ERR_CONTINUE
#[macro_export]
macro_rules! err_continue {
    ($c:expr $(=> $cs:literal)? $(,)?) => {
        $crate::__gd_fail_cond!([$c $(=> $cs)?], " Continuing.", "", false, continue)
    };
}
// @godot-symbol: #define ERR_CONTINUE_MSG
#[macro_export]
macro_rules! err_continue_msg {
    ($c:expr $(=> $cs:literal)?, $msg:expr $(,)?) => {
        $crate::__gd_fail_cond!([$c $(=> $cs)?], " Continuing.", $msg, false, continue)
    };
}
// @godot-symbol: #define ERR_CONTINUE_EDMSG
#[macro_export]
macro_rules! err_continue_edmsg {
    ($c:expr $(=> $cs:literal)?, $msg:expr $(,)?) => {
        $crate::__gd_fail_cond!([$c $(=> $cs)?], " Continuing.", $msg, true, continue)
    };
}
// @godot-symbol: #define ERR_BREAK
#[macro_export]
macro_rules! err_break {
    ($c:expr $(=> $cs:literal)? $(,)?) => {
        $crate::__gd_fail_cond!([$c $(=> $cs)?], " Breaking.", "", false, break)
    };
}
// @godot-symbol: #define ERR_BREAK_MSG
#[macro_export]
macro_rules! err_break_msg {
    ($c:expr $(=> $cs:literal)?, $msg:expr $(,)?) => {
        $crate::__gd_fail_cond!([$c $(=> $cs)?], " Breaking.", $msg, false, break)
    };
}
// @godot-symbol: #define ERR_BREAK_EDMSG
#[macro_export]
macro_rules! err_break_edmsg {
    ($c:expr $(=> $cs:literal)?, $msg:expr $(,)?) => {
        $crate::__gd_fail_cond!([$c $(=> $cs)?], " Breaking.", $msg, true, break)
    };
}
// @godot-symbol: #define CRASH_COND
#[macro_export]
macro_rules! crash_cond {
    ($c:expr $(=> $cs:literal)? $(,)?) => {
        if $crate::typedefs::unlikely($c) {
            $crate::__gd_err!(format!("FATAL: Condition \"{}\" is true.", $crate::__gd_text!($c $(=> $cs)?)), "", false, ErrHandlerError);
            $crate::error::error_macros::_err_flush_stdout();
            $crate::error::error_macros::GENERATE_TRAP();
        }
    };
}
// @godot-symbol: #define CRASH_COND_MSG
#[macro_export]
macro_rules! crash_cond_msg {
    ($c:expr $(=> $cs:literal)?, $msg:expr $(,)?) => {
        if $crate::typedefs::unlikely($c) {
            $crate::__gd_err!(format!("FATAL: Condition \"{}\" is true.", $crate::__gd_text!($c $(=> $cs)?)), $msg, false, ErrHandlerError);
            $crate::error::error_macros::_err_flush_stdout();
            $crate::error::error_macros::GENERATE_TRAP();
        }
    };
}

// Generic error macros.

// @godot-symbol: #define ERR_FAIL
#[macro_export]
macro_rules! err_fail {
    () => {{
        $crate::__gd_err!("Method/function failed.", "", false, ErrHandlerError);
        return;
    }};
}
// @godot-symbol: #define ERR_FAIL_MSG
#[macro_export]
macro_rules! err_fail_msg {
    ($msg:expr $(,)?) => {{
        $crate::__gd_err!("Method/function failed.", $msg, false, ErrHandlerError);
        return;
    }};
}
// @godot-symbol: #define ERR_FAIL_EDMSG
#[macro_export]
macro_rules! err_fail_edmsg {
    ($msg:expr $(,)?) => {{
        $crate::__gd_err!("Method/function failed.", $msg, true, ErrHandlerError);
        return;
    }};
}
// @godot-symbol: #define ERR_FAIL_V
#[macro_export]
macro_rules! err_fail_v {
    ($r:expr $(=> $rs:literal)? $(,)?) => {{
        $crate::__gd_err!(format!("Method/function failed. Returning: {}", $crate::__gd_text!($r $(=> $rs)?)), "", false, ErrHandlerError);
        return $r;
    }};
}
// @godot-symbol: #define ERR_FAIL_V_MSG
#[macro_export]
macro_rules! err_fail_v_msg {
    ($r:expr $(=> $rs:literal)?, $msg:expr $(,)?) => {{
        $crate::__gd_err!(format!("Method/function failed. Returning: {}", $crate::__gd_text!($r $(=> $rs)?)), $msg, false, ErrHandlerError);
        return $r;
    }};
}
// @godot-symbol: #define ERR_FAIL_V_EDMSG
#[macro_export]
macro_rules! err_fail_v_edmsg {
    ($r:expr $(=> $rs:literal)?, $msg:expr $(,)?) => {{
        $crate::__gd_err!(format!("Method/function failed. Returning: {}", $crate::__gd_text!($r $(=> $rs)?)), $msg, true, ErrHandlerError);
        return $r;
    }};
}
/// `ERR_PRINT(m_msg)`: the message is the *error* argument (no explanation).
// @godot-symbol: #define ERR_PRINT
#[macro_export]
macro_rules! err_print {
    ($msg:expr $(,)?) => {
        $crate::__gd_err!(
            $crate::error::error_macros::ErrorText::err_text(&$msg),
            "",
            false,
            ErrHandlerError
        )
    };
}
// @godot-symbol: #define ERR_PRINT_ED
#[macro_export]
macro_rules! err_print_ed {
    ($msg:expr $(,)?) => {
        $crate::__gd_err!(
            $crate::error::error_macros::ErrorText::err_text(&$msg),
            "",
            true,
            ErrHandlerError
        )
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __gd_once {
    ($body:expr) => {{
        static WARNING_SHOWN: ::core::sync::atomic::AtomicBool =
            ::core::sync::atomic::AtomicBool::new(false);
        if $crate::typedefs::unlikely(
            !WARNING_SHOWN.swap(true, ::core::sync::atomic::Ordering::Relaxed),
        ) {
            $body;
        }
    }};
}

// @godot-symbol: #define ERR_PRINT_ONCE
#[macro_export]
macro_rules! err_print_once {
    ($msg:expr $(,)?) => {
        $crate::__gd_once!($crate::__gd_err!(
            $crate::error::error_macros::ErrorText::err_text(&$msg),
            "",
            false,
            ErrHandlerError
        ))
    };
}
// @godot-symbol: #define ERR_PRINT_ONCE_ED
#[macro_export]
macro_rules! err_print_once_ed {
    ($msg:expr $(,)?) => {
        $crate::__gd_once!($crate::__gd_err!(
            $crate::error::error_macros::ErrorText::err_text(&$msg),
            "",
            true,
            ErrHandlerError
        ))
    };
}

// Print warning message macros.

// @godot-symbol: #define WARN_PRINT
#[macro_export]
macro_rules! warn_print {
    ($msg:expr $(,)?) => {
        $crate::__gd_err!(
            $crate::error::error_macros::ErrorText::err_text(&$msg),
            "",
            false,
            ErrHandlerWarning
        )
    };
}
// @godot-symbol: #define WARN_PRINT_ED
#[macro_export]
macro_rules! warn_print_ed {
    ($msg:expr $(,)?) => {
        $crate::__gd_err!(
            $crate::error::error_macros::ErrorText::err_text(&$msg),
            "",
            true,
            ErrHandlerWarning
        )
    };
}
// @godot-symbol: #define WARN_PRINT_ONCE
#[macro_export]
macro_rules! warn_print_once {
    ($msg:expr $(,)?) => {
        $crate::__gd_once!($crate::__gd_err!(
            $crate::error::error_macros::ErrorText::err_text(&$msg),
            "",
            false,
            ErrHandlerWarning
        ))
    };
}
// @godot-symbol: #define WARN_PRINT_ONCE_ED
#[macro_export]
macro_rules! warn_print_once_ed {
    ($msg:expr $(,)?) => {
        $crate::__gd_once!($crate::__gd_err!(
            $crate::error::error_macros::ErrorText::err_text(&$msg),
            "",
            true,
            ErrHandlerWarning
        ))
    };
}

// `WARN_VERBOSE` calls `is_print_verbose_enabled()` (core/string/print_string).
// @godot-wait: #define WARN_VERBOSE -- core/string/print_string

// Print deprecated warning message macros.

// @godot-symbol: #define WARN_DEPRECATED
#[macro_export]
macro_rules! warn_deprecated {
    () => {
        $crate::__gd_once!($crate::__gd_err!(
            "This method has been deprecated and will be removed in the future.",
            "",
            false,
            ErrHandlerWarning
        ))
    };
}
// @godot-symbol: #define WARN_DEPRECATED_MSG
#[macro_export]
macro_rules! warn_deprecated_msg {
    ($msg:expr $(,)?) => {
        $crate::__gd_once!($crate::__gd_err!(
            "This method has been deprecated and will be removed in the future.",
            $msg,
            false,
            ErrHandlerWarning
        ))
    };
}

// @godot-symbol: #define CRASH_NOW
#[macro_export]
macro_rules! crash_now {
    () => {{
        $crate::__gd_err!("FATAL: Method/function failed.", "", false, ErrHandlerError);
        $crate::error::error_macros::_err_flush_stdout();
        $crate::error::error_macros::GENERATE_TRAP()
    }};
}
// @godot-symbol: #define CRASH_NOW_MSG
#[macro_export]
macro_rules! crash_now_msg {
    ($msg:expr $(,)?) => {{
        $crate::__gd_err!(
            "FATAL: Method/function failed.",
            $msg,
            false,
            ErrHandlerError
        );
        $crate::error::error_macros::_err_flush_stdout();
        $crate::error::error_macros::GENERATE_TRAP()
    }};
}

/// Only with `DEV_ENABLED` (feature `dev`); otherwise the condition is not evaluated.
/// Note: the C++ message has two spaces after "failed".
// @godot-symbol: #define DEV_ASSERT
#[macro_export]
macro_rules! dev_assert {
    ($c:expr $(=> $cs:literal)? $(,)?) => {
        if $crate::error::error_macros::DEV_ENABLED && $crate::typedefs::unlikely(!($c)) {
            $crate::__gd_err!(format!("FATAL: DEV_ASSERT failed  \"{}\" is false.", $crate::__gd_text!($c $(=> $cs)?)), "", false, ErrHandlerError);
            $crate::error::error_macros::_err_flush_stdout();
            $crate::error::error_macros::GENERATE_TRAP();
        }
    };
}
/// Only with `DEV_ENABLED` (feature `dev`); prints the first failure only.
// @godot-symbol: #define DEV_CHECK_ONCE
#[macro_export]
macro_rules! dev_check_once {
    ($c:expr $(=> $cs:literal)? $(,)?) => {
        if $crate::error::error_macros::DEV_ENABLED {
            static FIRST_PRINT: ::core::sync::atomic::AtomicBool = ::core::sync::atomic::AtomicBool::new(true);
            if FIRST_PRINT.load(::core::sync::atomic::Ordering::Relaxed) && $crate::typedefs::unlikely(!($c)) {
                $crate::__gd_err!(format!("DEV_CHECK_ONCE failed  \"{}\" is false.", $crate::__gd_text!($c $(=> $cs)?)), "", false, ErrHandlerError);
                FIRST_PRINT.store(false, ::core::sync::atomic::Ordering::Relaxed);
            }
        }
    };
}

// Both macros call `_physics_interpolation_warning` (waiting above) with an `ObjectID`:
// they wait for the same units.
// @godot-wait: #define PHYSICS_INTERPOLATION_NODE_WARNING -- core/os/os, core/config/project_settings, core/object/object_id, core/object/object, core/string/ustring
// @godot-wait: #define PHYSICS_INTERPOLATION_WARNING -- core/os/os, core/config/project_settings, core/object/object_id, core/object/object, core/string/ustring
