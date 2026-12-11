//! Port of `core/os/memory.h` / `memory.cpp`: the engine's allocator (`Memory`), its debug
//! statistics (ADR-0020) and the `memnew` / `memdelete` family.
//!
//! The memory comes from the C library allocator (`malloc`, `calloc`, `realloc`, `free`,
//! declared below), the one `<cstdlib>` resolves to in the C++ engine: glibc on Linux, the
//! UCRT on Windows, libSystem on Apple platforms, bionic on Android, Emscripten's on the
//! web. Hence the same failures (null), the same alignment (`max_align_t`,
//! [`Memory::MAX_ALIGN`]) and the same `realloc(p, 0)` as the C++. (Rust's allocator could
//! not free a block without knowing its size, which `free_static(p, false)` does not have.)
//!
//! C++ picks some behaviours from the type of the object: template specialization and
//! overloads ([`memnew_result`], with the `postinitialize_handler` / `predelete_handler`
//! overloads), `std::is_trivially_constructible` ([`is_trivially_constructible`]),
//! `std::is_trivially_copyable` ([`is_trivially_copyable`]). Rust has neither
//! specialization nor overloading: these are traits implemented explicitly by each type
//! (ADR-0014 §4). `std::is_trivially_destructible_v<T>` is `!core::mem::needs_drop::<T>()`.
//!
//! The functions that take or return raw blocks are `unsafe`: their C++ preconditions
//! (a block from the matching allocation function, sizes whose header arithmetic does not
//! wrap) are the caller's, as in C++. `memnew!` and `memnew_allocator!` are safe to use.
// @godot-unit: core/os/memory

#[cfg(feature = "debug-features")]
use crate::templates::safe_refcount::SafeNumeric;
use crate::typedefs::{is_zero_constructible, is_zero_constructible_v, unlikely};
use core::ffi::c_void;
use core::marker::PhantomData;
use core::mem::{align_of, needs_drop, size_of};

/// The C library allocator, as `<cstdlib>` declares it.
mod cstdlib {
    use core::ffi::c_void;
    unsafe extern "C" {
        pub safe fn malloc(size: usize) -> *mut c_void;
        pub safe fn calloc(nmemb: usize, size: usize) -> *mut c_void;
        pub fn realloc(ptr: *mut c_void, size: usize) -> *mut c_void;
        pub fn free(ptr: *mut c_void);
    }
}

// `GodotProfileAlloc` / `GodotProfileFree` (core/profiling/profiling.h). In the build
// without a profiler backend (the reference build), both expand to nothing
// (profiling.h:237-266, "No profiling; all macros are stubs"); their arguments here have
// no side effects.
// @godot-stub: core/profiling/profiling -- GodotProfileAlloc and GodotProfileFree as built without a profiler (profiling.h:237-266): no effect
#[inline(always)]
fn GodotProfileAlloc(_ptr: *mut c_void, _size: usize) {}
#[inline(always)]
fn GodotProfileFree(_ptr: *mut c_void) {}

// `static SafeNumeric<uint64_t>` counters of memory.cpp, `DEBUG_ENABLED` only (ADR-0020).
// @godot-symbol: _current_mem_usage
#[cfg(feature = "debug-features")]
static _current_mem_usage: SafeNumeric<u64> = SafeNumeric::new(0);
// @godot-symbol: _max_mem_usage
#[cfg(feature = "debug-features")]
static _max_mem_usage: SafeNumeric<u64> = SafeNumeric::new(0);

/// `alignof(max_align_t)` of the C/C++ compiler of each target (memory.h:44-51), measured
/// on 2026-12-11 with clang 18 (`_Alignof(max_align_t)` for each target triple) and GCC 13
/// (x86, x86_64). A target missing here does not compile rather than guess a value.
const fn max_align() -> usize {
    if cfg!(all(windows, target_env = "gnu", target_arch = "x86")) {
        // `__MINGW32__ && !__MINGW64__`: hardcoded, "the value can end up different in
        // different compile units on 32-bit windows due to a compiler bug (see GH-113145)".
        16
    } else if cfg!(target_env = "msvc") {
        8 // MSVC: `typedef double max_align_t;`
    } else if cfg!(target_vendor = "apple") {
        if cfg!(target_arch = "x86_64") {
            16 // `long double` is the x87 80-bit type
        } else if cfg!(target_arch = "aarch64") {
            8 // `long double` is `double`
        } else {
            panic!("Memory::MAX_ALIGN: alignof(max_align_t) not measured for this target")
        }
    } else if cfg!(target_os = "emscripten") {
        8
    } else if cfg!(windows) {
        // MinGW-w64 (GCC or LLVM).
        if cfg!(target_arch = "x86_64") {
            16
        } else if cfg!(target_arch = "aarch64") {
            8
        } else {
            panic!("Memory::MAX_ALIGN: alignof(max_align_t) not measured for this target")
        }
    } else if cfg!(target_os = "android") {
        // Always clang (NDK).
        if cfg!(any(target_arch = "x86_64", target_arch = "aarch64")) {
            16
        } else if cfg!(any(target_arch = "x86", target_arch = "arm")) {
            8
        } else {
            panic!("Memory::MAX_ALIGN: alignof(max_align_t) not measured for this target")
        }
    } else if cfg!(target_os = "linux") {
        // platform/linuxbsd builds with GCC by default (`use_llvm=no`): on x86, GCC's
        // max_align_t holds a `__float128` (16; clang would give 8).
        if cfg!(any(
            target_arch = "x86",
            target_arch = "x86_64",
            target_arch = "aarch64",
            target_arch = "riscv64",
            target_arch = "powerpc64",
            target_arch = "loongarch64"
        )) {
            16
        } else if cfg!(target_arch = "arm") {
            8
        } else {
            panic!("Memory::MAX_ALIGN: alignof(max_align_t) not measured for this target")
        }
    } else if cfg!(any(
        target_os = "freebsd",
        target_os = "openbsd",
        target_os = "netbsd",
        target_os = "dragonfly"
    )) {
        if cfg!(any(target_arch = "x86_64", target_arch = "aarch64")) {
            16
        } else {
            panic!("Memory::MAX_ALIGN: alignof(max_align_t) not measured for this target")
        }
    } else {
        panic!("Memory::MAX_ALIGN: alignof(max_align_t) not measured for this target")
    }
}

/// `namespace Memory`.
pub mod Memory {
    #[cfg(feature = "debug-features")]
    use super::{_current_mem_usage, _max_mem_usage};
    use super::{GodotProfileAlloc, GodotProfileFree, cstdlib};
    use crate::math::Math;
    use core::ffi::c_void;
    use core::mem::{align_of, size_of};
    use core::ptr::null_mut;

    /// The first multiple of `alignment` at or after `address`, in `size_t` arithmetic
    /// (wraps past `usize::MAX`, as in C++). An alignment of 0 divides by zero: UB in C++,
    /// never done by the engine; a panic here (ADR-0016 §3).
    // @godot-symbol: Memory::get_aligned_address(size_t, size_t)
    #[inline]
    pub const fn get_aligned_address(address: usize, alignment: usize) -> usize {
        let n_bytes_unaligned = address % alignment;
        if n_bytes_unaligned == 0 {
            address
        } else {
            address
                .wrapping_add(alignment)
                .wrapping_sub(n_bytes_unaligned)
        }
    }

    /// `alignof(max_align_t)`: the alignment of every block of `malloc`, hence of the data
    /// of `alloc_static` (see `max_align` for the value of each target).
    // @godot-symbol: Memory::MAX_ALIGN
    pub const MAX_ALIGN: usize = super::max_align();

    // Alignment:  ↓ max_align_t        ↓ uint64_t          ↓ MAX_ALIGN
    //             ┌─────────────────┬──┬────────────────┬──┬───────────...
    //             │ uint64_t        │░░│ uint64_t       │░░│ T[]
    //             │ alloc size      │░░│ element count  │░░│ data
    //             └─────────────────┴──┴────────────────┴──┴───────────...
    // Offset:     ↑ SIZE_OFFSET        ↑ ELEMENT_OFFSET    ↑ DATA_OFFSET

    // @godot-symbol: Memory::SIZE_OFFSET
    pub const SIZE_OFFSET: usize = 0;
    // @godot-symbol: Memory::ELEMENT_OFFSET
    pub const ELEMENT_OFFSET: usize =
        get_aligned_address(SIZE_OFFSET + size_of::<u64>(), align_of::<u64>());
    // @godot-symbol: Memory::DATA_OFFSET
    pub const DATA_OFFSET: usize =
        get_aligned_address(ELEMENT_OFFSET + size_of::<u64>(), MAX_ALIGN);

    // The header words are read and written as aligned `u64`s: `malloc` returns
    // `MAX_ALIGN`-aligned blocks and the offsets are multiples of 8.
    const _: () = assert!(MAX_ALIGN >= align_of::<u64>() && MAX_ALIGN.is_power_of_two());

    /// `#ifdef DEBUG_ENABLED bool prepad = true; #else bool prepad = p_pad_align; #endif`.
    #[inline(always)]
    fn prepad(pad_align: bool) -> bool {
        cfg!(feature = "debug-features") || pad_align
    }

    /// `template <bool p_ensure_zero = false> void *alloc_static(size_t p_bytes, bool
    /// p_pad_align = false)`: `p_ensure_zero` → `ensure_zero` (`calloc` instead of
    /// `malloc`). With the header (`prepad`, always with `debug-features`), returns the
    /// block's data, `DATA_OFFSET` bytes after the header; counts `bytes` (ADR-0020).
    /// Null (with an error) when the C library cannot allocate.
    ///
    /// # Safety
    /// `bytes + DATA_OFFSET` does not wrap (C++: the header is then written past the
    /// requested size).
    // @godot-symbol: Memory::alloc_static(size_t, bool)
    pub unsafe fn alloc_static<const ensure_zero: bool>(
        bytes: usize,
        pad_align: bool,
    ) -> *mut c_void {
        let prepad = prepad(pad_align);

        let mem = if ensure_zero {
            cstdlib::calloc(1, bytes.wrapping_add(if prepad { DATA_OFFSET } else { 0 }))
        } else {
            cstdlib::malloc(bytes.wrapping_add(if prepad { DATA_OFFSET } else { 0 }))
        };

        crate::err_fail_null_v!(mem, null_mut());
        GodotProfileAlloc(
            mem,
            bytes.wrapping_add(if prepad { DATA_OFFSET } else { 0 }),
        );

        if prepad {
            let s8 = mem as *mut u8;

            // SAFETY: the block holds the header (`DATA_OFFSET` bytes, caller's contract)
            // and is `MAX_ALIGN`-aligned.
            let s = unsafe { s8.add(SIZE_OFFSET) } as *mut u64;
            unsafe { *s = bytes as u64 };

            #[cfg(feature = "debug-features")]
            {
                let new_mem_usage = _current_mem_usage.add(bytes as u64);
                _max_mem_usage.exchange_if_greater(new_mem_usage);
            }
            // SAFETY: within the block (or one past its end when `bytes` is 0).
            unsafe { s8.add(DATA_OFFSET) as *mut c_void }
        } else {
            mem
        }
    }

    /// `alloc_static<true>`: zero-filled memory (`calloc`).
    ///
    /// # Safety
    /// As [`alloc_static`].
    // @godot-symbol: Memory::alloc_static_zeroed(size_t, bool)
    #[inline]
    pub unsafe fn alloc_static_zeroed(bytes: usize, pad_align: bool) -> *mut c_void {
        // SAFETY: same contract.
        unsafe { alloc_static::<true>(bytes, pad_align) }
    }

    /// Resizes a block of [`alloc_static`]; null `memory` allocates. With the header,
    /// counts the difference (before resizing: a failed `realloc` keeps the new size in
    /// the header and in the counters, as in C++), and a size of 0 frees the block and
    /// returns null.
    ///
    /// # Safety
    /// `memory` is null or a live block of `alloc_static` / `realloc_static` with the same
    /// `pad_align` (any with `debug-features`), and `bytes + DATA_OFFSET` does not wrap.
    // @godot-symbol: Memory::realloc_static(void *, size_t, bool)
    pub unsafe fn realloc_static(
        memory: *mut c_void,
        bytes: usize,
        pad_align: bool,
    ) -> *mut c_void {
        if memory.is_null() {
            // SAFETY: same contract.
            return unsafe { alloc_static::<false>(bytes, pad_align) };
        }

        let mut mem = memory as *mut u8;

        let prepad = prepad(pad_align);

        if prepad {
            // SAFETY: a block with the header (caller's contract).
            mem = unsafe { mem.sub(DATA_OFFSET) };
            let mut s = unsafe { mem.add(SIZE_OFFSET) } as *mut u64;

            #[cfg(feature = "debug-features")]
            {
                // SAFETY: the header of the block.
                let old = unsafe { *s };
                if bytes as u64 > old {
                    let new_mem_usage = _current_mem_usage.add(bytes as u64 - old);
                    _max_mem_usage.exchange_if_greater(new_mem_usage);
                } else {
                    _current_mem_usage.sub(old - bytes as u64);
                }
            }

            if bytes == 0 {
                GodotProfileFree(mem as *mut c_void);
                // SAFETY: the start of a live `malloc` block.
                unsafe { cstdlib::free(mem as *mut c_void) };
                null_mut()
            } else {
                // SAFETY: the header of the block.
                unsafe { *s = bytes as u64 };

                GodotProfileFree(mem as *mut c_void);
                // SAFETY: the start of a live `malloc` block.
                let mem = unsafe {
                    cstdlib::realloc(mem as *mut c_void, bytes.wrapping_add(DATA_OFFSET))
                } as *mut u8;
                crate::err_fail_null_v!(mem, null_mut());
                GodotProfileAlloc(mem as *mut c_void, bytes.wrapping_add(DATA_OFFSET));

                // SAFETY: the new block holds the header.
                s = unsafe { mem.add(SIZE_OFFSET) } as *mut u64;

                unsafe { *s = bytes as u64 };

                // SAFETY: within the new block.
                unsafe { mem.add(DATA_OFFSET) as *mut c_void }
            }
        } else {
            GodotProfileFree(mem as *mut c_void);
            // SAFETY: a live `malloc` block (caller's contract).
            let mem = unsafe { cstdlib::realloc(mem as *mut c_void, bytes) } as *mut u8;

            crate::err_fail_cond_v!(
                mem.is_null() && bytes > 0 => "mem == nullptr && p_bytes > 0",
                null_mut() => "nullptr"
            );
            GodotProfileAlloc(mem as *mut c_void, bytes);

            mem as *mut c_void
        }
    }

    /// Frees a block of [`alloc_static`] (null: error). With the header, uncounts the size
    /// it records.
    ///
    /// # Safety
    /// `ptr` is null or a live block of `alloc_static` / `realloc_static` with the same
    /// `pad_align` (any with `debug-features`).
    // @godot-symbol: Memory::free_static(void *, bool)
    pub unsafe fn free_static(ptr: *mut c_void, pad_align: bool) {
        crate::err_fail_null!(ptr => "p_ptr");

        let mut mem = ptr as *mut u8;

        let prepad = prepad(pad_align);

        if prepad {
            // SAFETY: a block with the header (caller's contract).
            mem = unsafe { mem.sub(DATA_OFFSET) };

            #[cfg(feature = "debug-features")]
            {
                // SAFETY: the header of the block.
                let s = unsafe { mem.add(SIZE_OFFSET) } as *const u64;
                _current_mem_usage.sub(unsafe { *s });
            }

            GodotProfileFree(mem as *mut c_void);
            // SAFETY: the start of a live `malloc` block.
            unsafe { cstdlib::free(mem as *mut c_void) };
        } else {
            GodotProfileFree(mem as *mut c_void);
            // SAFETY: a live `malloc` block (caller's contract).
            unsafe { cstdlib::free(mem as *mut c_void) };
        }
    }

    //	                            ↓ return value of alloc_aligned_static
    //	┌─────────────────┬─────────┬─────────┬──────────────────┐
    //	│ padding (up to  │ uint32_t│ void*   │ padding (up to   │
    //	│ p_alignment - 1)│ offset  │ p_bytes │ p_alignment - 1) │
    //	└─────────────────┴─────────┴─────────┴──────────────────┘
    //
    // alloc_aligned_static will allocate p_bytes + p_alignment - 1 + sizeof(uint32_t) and
    // then offset the pointer until alignment is satisfied.
    //
    // This offset is stored before the start of the returned ptr so we can retrieve the
    // original/real start of the ptr in order to free it.
    //
    // The rest is wasted as padding in the beginning and end of the ptr. The sum of padding
    // at both start and end of the block must add exactly to p_alignment - 1.
    //
    // p_alignment MUST be a power of 2.

    /// An `alignment`-aligned block of `bytes` bytes (never counted, ADR-0020); null when
    /// `malloc` fails (no error). `DEV_ASSERT`s that the alignment is a power of 2.
    ///
    /// # Safety
    /// `alignment` is a power of 2 and `bytes + alignment + 3` does not wrap.
    // @godot-symbol: Memory::alloc_aligned_static(size_t, size_t)
    pub unsafe fn alloc_aligned_static(bytes: usize, alignment: usize) -> *mut c_void {
        crate::dev_assert!(Math::is_power_of_2(alignment) => "Math::is_power_of_2(p_alignment)");

        let size = bytes
            .wrapping_add(alignment)
            .wrapping_sub(1)
            .wrapping_add(size_of::<u32>());
        let p1 = cstdlib::malloc(size);
        if p1.is_null() {
            return null_mut();
        }
        GodotProfileAlloc(p1, size);

        // `((uintptr_t)p1 + sizeof(uint32_t) + p_alignment - 1) & ~((p_alignment)-1)`, kept
        // as an offset from `p1` (same address, with the provenance of the block).
        let a1 = p1 as usize;
        let a2 = a1
            .wrapping_add(size_of::<u32>())
            .wrapping_add(alignment)
            .wrapping_sub(1)
            & !(alignment.wrapping_sub(1));
        // SAFETY: `sizeof(uint32_t) <= a2 - a1 < sizeof(uint32_t) + alignment` for a power
        // of 2: the offset word and the `bytes` that follow are inside the block.
        let p2 = unsafe { (p1 as *mut u8).add(a2.wrapping_sub(a1)) };
        unsafe {
            (p2 as *mut u32)
                .sub(1)
                .write_unaligned(a2.wrapping_sub(a1) as u32)
        };
        p2 as *mut c_void
    }

    /// A new aligned block with the first `prev_bytes` bytes of `memory` (copied, then
    /// `memory` freed — also when the new allocation fails, which returns null).
    ///
    /// # Safety
    /// `memory` is null or a live block of `alloc_aligned_static` / `realloc_aligned_static`
    /// with at least `prev_bytes` bytes, `prev_bytes <= bytes`, and the contract of
    /// [`alloc_aligned_static`].
    // @godot-symbol: Memory::realloc_aligned_static(void *, size_t, size_t, size_t)
    pub unsafe fn realloc_aligned_static(
        memory: *mut c_void,
        bytes: usize,
        prev_bytes: usize,
        alignment: usize,
    ) -> *mut c_void {
        if memory.is_null() {
            // SAFETY: same contract.
            return unsafe { alloc_aligned_static(bytes, alignment) };
        }

        // SAFETY: same contract.
        let ret = unsafe { alloc_aligned_static(bytes, alignment) };
        if !ret.is_null() {
            // SAFETY: `prev_bytes` readable in `memory`, writable in `ret` (distinct blocks).
            unsafe {
                core::ptr::copy_nonoverlapping(memory as *const u8, ret as *mut u8, prev_bytes)
            };
        }
        // SAFETY: caller's contract.
        unsafe { free_aligned_static(memory) };
        ret
    }

    /// Pass the ptr returned by alloc_aligned_static to free it.
    /// e.g.
    /// ```text
    /// void *data = realloc_aligned_static( bytes, 16 );
    /// free_aligned_static( data );
    /// ```
    ///
    /// # Safety
    /// `memory` is a live block of `alloc_aligned_static` / `realloc_aligned_static`.
    // @godot-symbol: Memory::free_aligned_static(void *)
    pub unsafe fn free_aligned_static(memory: *mut c_void) {
        // SAFETY: the offset word stored before the block by `alloc_aligned_static`.
        let offset = unsafe { (memory as *const u32).sub(1).read_unaligned() };
        let p = unsafe { (memory as *mut u8).sub(offset as usize) } as *mut c_void;
        GodotProfileFree(p);
        // SAFETY: the start of the `malloc` block.
        unsafe { cstdlib::free(p) };
    }

    // @godot-symbol: Memory::get_mem_available()
    pub fn get_mem_available() -> u64 {
        u64::MAX // 0xFFFF...
    }

    /// Bytes of the live blocks of `alloc_static` / `realloc_static` (`debug-features`
    /// only, else 0; ADR-0020).
    // @godot-symbol: Memory::get_mem_usage()
    pub fn get_mem_usage() -> u64 {
        #[cfg(feature = "debug-features")]
        {
            _current_mem_usage.get()
        }
        #[cfg(not(feature = "debug-features"))]
        {
            0
        }
    }

    /// Peak of [`get_mem_usage`] (`debug-features` only, else 0).
    // @godot-symbol: Memory::get_mem_max_usage()
    pub fn get_mem_max_usage() -> u64 {
        #[cfg(feature = "debug-features")]
        {
            _max_mem_usage.get()
        }
        #[cfg(not(feature = "debug-features"))]
        {
            0
        }
    }
}

// --- allocators and operator new ----------------------------------------------------

/// `class DefaultAllocator`: the default allocator `A` of the containers, and the tag
/// that selects [`operator_new_default_allocator`].
// @godot-symbol: DefaultAllocator
#[derive(Clone, Copy, Debug, Default)]
pub struct DefaultAllocator;

/// An allocator `A` of `memnew_allocator` / `memdelete_allocator` and of the containers:
/// the C++ templates call `A::alloc(size)` and `A::free(ptr)`.
pub trait Allocator {
    /// # Safety
    /// `memory` is the size of a type, or within the contract of the allocator.
    unsafe fn alloc(memory: usize) -> *mut c_void;
    /// # Safety
    /// `ptr` is a live block of `Self::alloc`.
    unsafe fn free(ptr: *mut c_void);
}

impl Allocator for DefaultAllocator {
    // @godot-symbol: DefaultAllocator::alloc(size_t)
    #[inline]
    unsafe fn alloc(memory: usize) -> *mut c_void {
        // SAFETY: caller's contract (`Memory::alloc_static`).
        unsafe { Memory::alloc_static::<false>(memory, false) }
    }
    // @godot-symbol: DefaultAllocator::free(void *)
    #[inline]
    unsafe fn free(ptr: *mut c_void) {
        // SAFETY: caller's contract (`Memory::free_static`).
        unsafe { Memory::free_static(ptr, false) }
    }
}

/// `void *operator new(size_t p_size, DefaultAllocator p_allocator)`: overload of new
/// operator to use the `Memory::alloc_static` function. The `DefaultAllocator` parameter
/// is just a tag to select this overload.
///
/// # Safety
/// As `Memory::alloc_static`.
// @godot-symbol: operator new(size_t, DefaultAllocator)
#[inline]
pub unsafe fn operator_new_default_allocator(
    size: usize,
    _allocator: DefaultAllocator,
) -> *mut c_void {
    // SAFETY: caller's contract.
    unsafe { Memory::alloc_static::<false>(size, false) }
}

/// `void *operator new(size_t p_size, void *(*p_allocfunc)(size_t p_size))`: overload of
/// new operator to use a custom allocation function.
///
/// # Safety
/// The contract of `allocfunc`.
// @godot-symbol: operator new(size_t, void *(*)(size_t))
#[inline]
pub unsafe fn operator_new_allocfunc(
    size: usize,
    allocfunc: unsafe fn(usize) -> *mut c_void,
) -> *mut c_void {
    // SAFETY: caller's contract.
    unsafe { allocfunc(size) }
}

// memory.h:117-126 declares, for MSVC only, placement `operator delete` overloads that
// "muffle" warning C4291 and are "not to provide a usable implementation of placement
// delete" (CRASH_NOW_MSG): the compiler would call them only if a constructor threw, and
// the engine is built without exceptions. Rust has no placement delete: nothing to port.

// --- memalloc / memrealloc / memfree ----------------------------------------------------

/// `#define memalloc(m_size) Memory::alloc_static(m_size)`.
///
/// # Safety
/// As `Memory::alloc_static`.
// @godot-symbol: #define memalloc
#[inline]
pub unsafe fn memalloc(size: usize) -> *mut c_void {
    // SAFETY: caller's contract.
    unsafe { Memory::alloc_static::<false>(size, false) }
}

/// `#define memalloc_zeroed(m_size) Memory::alloc_static_zeroed(m_size)`.
///
/// # Safety
/// As `Memory::alloc_static`.
// @godot-symbol: #define memalloc_zeroed
#[inline]
pub unsafe fn memalloc_zeroed(size: usize) -> *mut c_void {
    // SAFETY: caller's contract.
    unsafe { Memory::alloc_static_zeroed(size, false) }
}

/// `#define memrealloc(m_mem, m_size) Memory::realloc_static(m_mem, m_size)`.
///
/// # Safety
/// As `Memory::realloc_static` (`pad_align` false).
// @godot-symbol: #define memrealloc
#[inline]
pub unsafe fn memrealloc<T: ?Sized>(mem: *mut T, size: usize) -> *mut c_void {
    // SAFETY: caller's contract.
    unsafe { Memory::realloc_static(mem.cast(), size, false) }
}

/// `#define memfree(m_mem) Memory::free_static(m_mem)`.
///
/// # Safety
/// As `Memory::free_static` (`pad_align` false).
// @godot-symbol: #define memfree
#[inline]
pub unsafe fn memfree<T: ?Sized>(mem: *mut T) {
    // SAFETY: caller's contract.
    unsafe { Memory::free_static(mem.cast(), false) }
}

// --- memnew_result and the handlers -------------------------------------------------------

/// `template <typename T, typename Enable = void> struct memnew_result { using class_name =
/// T *; };` and the overloads of `postinitialize_handler` / `predelete_handler`.
///
/// C++ picks, from the type of the allocated object, what `memnew` returns (this template
/// or a specialization: `Ref<T>` for `RefCounted` classes, core/object/ref_counted.h) and
/// which handler runs (the `void *` ones here; `Object *` ones in core/object/object.h).
/// Rust has neither specialization nor overloading: each type allocated with `memnew!`,
/// `memnew_allocator!`, `memnew_placement!` or deleted with `memdelete` implements this
/// trait (ADR-0014 §4). [`memnew_result_primary!`] writes the primary template and the
/// `void *` overloads; the object kernel implements its own (ADR-0008).
// @godot-symbol: memnew_result
pub trait memnew_result: Sized {
    /// What `memnew` returns: `T *` for the primary template.
    // @godot-symbol: memnew_result::class_name
    type class_name;
    /// `memnew_result_t<T> result{ p_obj };`
    fn _memnew_result(obj: *mut Self) -> Self::class_name;
    /// `postinitialize_handler(result)`: the overload chosen for `class_name`.
    fn _postinitialize_handler(result: &mut Self::class_name);
    /// `predelete_handler(p_class)`: the overload chosen for `T *`.
    fn _predelete_handler(class: *mut Self) -> bool;
}

/// `template <typename T> using memnew_result_t = typename memnew_result<T>::class_name;`
// @godot-symbol: memnew_result_t
pub type memnew_result_t<T> = <T as memnew_result>::class_name;

/// Implements [`memnew_result`] as the C++ primary template: `memnew` returns `T *`, and
/// the `void *` overloads of `postinitialize_handler` / `predelete_handler` apply.
/// `memnew_result_primary!(A, B<u8>)`, or `memnew_result_primary!(impl<T> Element<T>)` for
/// a generic type (each parameter may have bounds: `impl<T: Clone> Foo<T>`).
#[macro_export]
macro_rules! memnew_result_primary {
    (impl<$($g:ident $(: $b:path)?),+ $(,)?> $t:ty) => {
        impl<$($g $(: $b)?),+> $crate::os::memory::memnew_result for $t {
            type class_name = *mut $t;
            #[inline(always)]
            fn _memnew_result(obj: *mut $t) -> *mut $t {
                obj
            }
            #[inline(always)]
            fn _postinitialize_handler(result: &mut *mut $t) {
                $crate::os::memory::postinitialize_handler(result.cast())
            }
            #[inline(always)]
            fn _predelete_handler(class: *mut $t) -> bool {
                $crate::os::memory::predelete_handler(class.cast())
            }
        }
    };
    ($($t:ty),+ $(,)?) => { $(
        impl $crate::os::memory::memnew_result for $t {
            type class_name = *mut $t;
            #[inline(always)]
            fn _memnew_result(obj: *mut $t) -> *mut $t {
                obj
            }
            #[inline(always)]
            fn _postinitialize_handler(result: &mut *mut $t) {
                $crate::os::memory::postinitialize_handler(result.cast())
            }
            #[inline(always)]
            fn _predelete_handler(class: *mut $t) -> bool {
                $crate::os::memory::predelete_handler(class.cast())
            }
        }
    )+ };
}

memnew_result_primary!(
    bool, char, i8, i16, i32, i64, i128, isize, u8, u16, u32, u64, u128, usize, f32, f64
);
memnew_result_primary!(impl<T> *const T);
memnew_result_primary!(impl<T> *mut T);
// `memnew!(MaybeUninit::<T>::uninit())` is the Rust spelling of `memnew(T)` for a trivially
// constructible `T`, whose default-initialization leaves it uninitialized.
memnew_result_primary!(impl<T> core::mem::MaybeUninit<T>);

/// The `void *` overload: nothing to do (objects have their own, ADR-0008).
// @godot-symbol: postinitialize_handler(void *)
#[inline(always)]
pub fn postinitialize_handler(_: *mut c_void) {}

/// `memnew_result_t<T> result{ p_obj }; postinitialize_handler(result); return result;`
// @godot-symbol: _post_initialize(T *)
#[inline(always)]
pub fn _post_initialize<T: memnew_result>(obj: *mut T) -> memnew_result_t<T> {
    let mut result = T::_memnew_result(obj);
    T::_postinitialize_handler(&mut result);
    result
}

/// The `void *` overload: always deleted.
// @godot-symbol: predelete_handler(void *)
#[inline(always)]
pub fn predelete_handler(_: *mut c_void) -> bool {
    true
}

// --- memnew -------------------------------------------------------------------------------

/// Storage for one `T` from an allocation function (the `::new (allocation) T` of the
/// `memnew` macros). The block is `MAX_ALIGN`-aligned: like the C++ (no `align_val_t`
/// overload), an over-aligned `T` cannot be allocated; here it does not compile.
#[doc(hidden)]
#[inline(always)]
pub fn _new_storage<T>(alloc: impl FnOnce(usize) -> *mut c_void) -> *mut T {
    const {
        assert!(
            align_of::<T>() <= Memory::MAX_ALIGN,
            "memnew: the type is more aligned than the memory of Memory::alloc_static"
        )
    };
    alloc(size_of::<T>()).cast()
}

/// Constructs `value` in storage from an allocation function. A null result of a
/// non-`noexcept` allocation function is UB in C++ (the compiled engine then constructs
/// at address 0 and crashes): the process traps instead of constructing.
///
/// # Safety
/// `p` is null or valid for writes of a `T` and aligned for it.
#[doc(hidden)]
#[inline(always)]
pub unsafe fn _construct<T>(p: *mut T, value: T) -> *mut T {
    if unlikely(p.is_null()) {
        crate::error::error_macros::GENERATE_TRAP();
    }
    // SAFETY: caller's contract.
    unsafe { p.write(value) };
    p
}

/// Constructs `value` at `p` (placement `::new (p) T`).
///
/// # Safety
/// `p` is valid for writes of a `T` and aligned for it.
#[doc(hidden)]
#[inline(always)]
pub unsafe fn _construct_placement<T>(p: *mut T, value: T) -> *mut T {
    // SAFETY: caller's contract.
    unsafe { p.write(value) };
    p
}

/// `#define memnew(m_class) _post_initialize(::new (DefaultAllocator{}) m_class)`.
///
/// `memnew!(value)` allocates `size_of` the value's type with
/// [`operator_new_default_allocator`] first, then evaluates `value` (C++17: the allocation
/// function is called before the initializer is evaluated), constructs it in the block
/// and returns [`_post_initialize`]'s result (`*mut T` for the primary template).
// @godot-symbol: #define memnew
#[macro_export]
macro_rules! memnew {
    ($value:expr $(,)?) => {{
        let __gd_p = $crate::os::memory::_new_storage(|__gd_size| {
            // SAFETY: the size of a type leaves room for the header.
            unsafe {
                $crate::os::memory::operator_new_default_allocator(
                    __gd_size,
                    $crate::os::memory::DefaultAllocator,
                )
            }
        });
        let __gd_v = $value;
        // SAFETY: a block of the size and alignment of the value, or null (trap).
        let __gd_p = unsafe { $crate::os::memory::_construct(__gd_p, __gd_v) };
        $crate::os::memory::_post_initialize(__gd_p)
    }};
}

/// `#define memnew_allocator(m_class, m_allocator) _post_initialize(::new
/// (m_allocator::alloc) m_class)`: `memnew_allocator!(value, A)` with `A:`
/// [`Allocator`], allocating first as [`memnew!`].
// @godot-symbol: #define memnew_allocator
#[macro_export]
macro_rules! memnew_allocator {
    ($value:expr, $allocator:ty $(,)?) => {{
        let __gd_alloc: unsafe fn(usize) -> *mut ::core::ffi::c_void =
            <$allocator as $crate::os::memory::Allocator>::alloc;
        let __gd_p = $crate::os::memory::_new_storage(|__gd_size| {
            // SAFETY: the size of a type.
            unsafe { $crate::os::memory::operator_new_allocfunc(__gd_size, __gd_alloc) }
        });
        let __gd_v = $value;
        // SAFETY: a block of the allocator for the value (or null: trap).
        let __gd_p = unsafe { $crate::os::memory::_construct(__gd_p, __gd_v) };
        $crate::os::memory::_post_initialize(__gd_p)
    }};
}

/// `#define memnew_placement(m_placement, m_class) _post_initialize(::new (m_placement)
/// m_class)`: `memnew_placement!(ptr, value)` constructs `value` at `ptr` (cast to the
/// value's type), evaluated in this order.
///
/// Its expansion is unsafe: use it in an `unsafe` block, with `ptr` valid for writes of
/// the value's type and aligned for it (as in C++).
// @godot-symbol: #define memnew_placement
#[macro_export]
macro_rules! memnew_placement {
    ($placement:expr, $value:expr $(,)?) => {{
        let __gd_p = ($placement).cast();
        let __gd_v = $value;
        let __gd_p = $crate::os::memory::_construct_placement(__gd_p, __gd_v);
        $crate::os::memory::_post_initialize(__gd_p)
    }};
}

// --- memdelete ----------------------------------------------------------------------------

/// Destroys and frees an object of [`memnew!`] (null: nothing), unless its
/// `predelete_handler` refuses ("doesn't want to be deleted").
///
/// # Safety
/// `class` is null or a live object of `memnew!` (a block of
/// `Memory::alloc_static(size, false)` holding a `T`).
// @godot-symbol: memdelete(T *)
pub unsafe fn memdelete<T: memnew_result>(class: *mut T) {
    if unlikely(class.is_null()) {
        return;
    }
    if !T::_predelete_handler(class) {
        return; // doesn't want to be deleted
    }
    if needs_drop::<T>() {
        // SAFETY: a live `T` (caller's contract).
        unsafe { core::ptr::drop_in_place(class) };
    }

    // SAFETY: the block of `memnew!`.
    unsafe { Memory::free_static(class.cast(), false) };
}

/// [`memdelete`] for an object of [`memnew_allocator!`] with the allocator `A`.
///
/// # Safety
/// `class` is null or a live object of `memnew_allocator!(…, A)`.
// @godot-symbol: memdelete_allocator(T *)
pub unsafe fn memdelete_allocator<T: memnew_result, A: Allocator>(class: *mut T) {
    if unlikely(class.is_null()) {
        return;
    }
    if !T::_predelete_handler(class) {
        return; // doesn't want to be deleted
    }
    if needs_drop::<T>() {
        // SAFETY: a live `T` (caller's contract).
        unsafe { core::ptr::drop_in_place(class) };
    }

    // SAFETY: the block of `A::alloc`.
    unsafe { A::free(class.cast()) };
}

// --- arrays -------------------------------------------------------------------------------

/// `std::is_trivially_constructible<T>` (default construction): `memnew_arr` leaves the
/// elements of such a type uninitialized (C++ default-initialization), and constructs the
/// others with their default constructor (`Default`). Rust has no specialization: every
/// type states it (ADR-0014 §4); primitives, raw pointers and arrays below.
///
/// # Safety
/// `VALUE == true`: the type has no drop glue, and the elements may stay uninitialized
/// until written (the trivial default constructor of the C++ type does nothing).
pub unsafe trait is_trivially_constructible {
    const VALUE: bool;
}

/// `std::is_trivially_constructible_v<T>`.
pub const fn is_trivially_constructible_v<T: is_trivially_constructible + ?Sized>() -> bool {
    T::VALUE
}

/// `std::is_trivially_copyable<T>`: `copy_arr_placement` copies such a type with `memcpy`,
/// the others with their copy constructor (`Clone`). Every type states it (ADR-0014 §4).
///
/// # Safety
/// `VALUE == true`: a bytewise copy is a valid copy, equal to `Clone::clone` (in Rust,
/// a `Copy` type).
pub unsafe trait is_trivially_copyable {
    const VALUE: bool;
}

/// `std::is_trivially_copyable_v<T>`.
pub const fn is_trivially_copyable_v<T: is_trivially_copyable + ?Sized>() -> bool {
    T::VALUE
}

macro_rules! trivial_primitives {
    ($($t:ty),* $(,)?) => { $(
        // SAFETY: a primitive: no drop glue, bytewise copies, written before read.
        unsafe impl is_trivially_constructible for $t { const VALUE: bool = true; }
        // SAFETY: as above.
        unsafe impl is_trivially_copyable for $t { const VALUE: bool = true; }
    )* };
}
trivial_primitives!(
    bool, char, i8, i16, i32, i64, i128, isize, u8, u16, u32, u64, u128, usize, f32, f64
);
// SAFETY: raw pointers are trivial C++ types (no drop glue, bytewise copies).
unsafe impl<T: ?Sized> is_trivially_constructible for *const T {
    const VALUE: bool = true;
}
// SAFETY: as above.
unsafe impl<T: ?Sized> is_trivially_constructible for *mut T {
    const VALUE: bool = true;
}
// SAFETY: as above.
unsafe impl<T: ?Sized> is_trivially_copyable for *const T {
    const VALUE: bool = true;
}
// SAFETY: as above.
unsafe impl<T: ?Sized> is_trivially_copyable for *mut T {
    const VALUE: bool = true;
}
// SAFETY: an array is trivial when its elements are.
unsafe impl<T: is_trivially_constructible, const N: usize> is_trivially_constructible for [T; N] {
    const VALUE: bool = T::VALUE;
}
// SAFETY: as above.
unsafe impl<T: is_trivially_copyable, const N: usize> is_trivially_copyable for [T; N] {
    const VALUE: bool = T::VALUE;
}

/// `#define memnew_arr(m_class, m_count) memnew_arr_template<m_class>(m_count)`:
/// `memnew_arr!(T, count)`. Its expansion is unsafe (see [`memnew_arr_template`]).
// @godot-symbol: #define memnew_arr
#[macro_export]
macro_rules! memnew_arr {
    ($class:ty, $count:expr $(,)?) => {
        $crate::os::memory::memnew_arr_template::<$class>($count)
    };
}

/// The element count of an array of [`memnew_arr_template`], in its header.
// @godot-symbol: _get_element_count_ptr(uint8_t *)
#[inline]
pub fn _get_element_count_ptr(ptr: *mut u8) -> *mut u64 {
    ptr.wrapping_sub(Memory::DATA_OFFSET)
        .wrapping_add(Memory::ELEMENT_OFFSET) as *mut u64
}

/// An array of `elements` `T`s with its length in the header (null for 0 elements, or
/// with an error when the allocation fails). The elements are default-constructed in
/// order, or left uninitialized for a trivially constructible `T`.
///
/// # Safety
/// `size_of::<T>() * elements`, computed in `size_t` arithmetic (it wraps, as in C++),
/// plus `DATA_OFFSET` does not wrap.
// @godot-symbol: memnew_arr_template(size_t)
pub unsafe fn memnew_arr_template<T: is_trivially_constructible + Default>(
    elements: usize,
) -> *mut T {
    const {
        assert!(
            align_of::<T>() <= Memory::MAX_ALIGN,
            "memnew_arr: the type is more aligned than the memory of Memory::alloc_static"
        )
    };
    if elements == 0 {
        return core::ptr::null_mut();
    }
    // overloading operator new[] cannot be done , because it may not return the real
    // allocated address (it may pad the 'element count' before the actual array). Because
    // of that, it must be done by hand. This is the same strategy used by std::vector,
    // and the Vector class, so it should be safe.

    let len = size_of::<T>().wrapping_mul(elements);
    // SAFETY: caller's contract.
    let mem = unsafe { Memory::alloc_static::<false>(len, true) } as *mut u8;
    let failptr: *mut T = core::ptr::null_mut(); //get rid of a warning
    crate::err_fail_null_v!(mem, failptr);

    let _elem_count_ptr = _get_element_count_ptr(mem);
    // SAFETY: the header of the block.
    unsafe { *_elem_count_ptr = elements as u64 };

    if !is_trivially_constructible_v::<T>() {
        let elems = mem as *mut T;

        /* call operator new */
        for i in 0..elements {
            // SAFETY: element `i` of the block.
            unsafe { elems.add(i).write(T::default()) };
        }
    }

    mem as *mut T
}

/// Fast alternative to a loop constructor pattern: `T()` in each of the `num` slots, or a
/// `memset` to 0 when the type is zero-constructible.
///
/// # Safety
/// `start` is valid for writes of `num` `T`s and aligned for `T`.
// @godot-symbol: memnew_arr_placement(T *, size_t)
#[inline]
pub unsafe fn memnew_arr_placement<T: is_zero_constructible + Default + memnew_result>(
    start: *mut T,
    num: usize,
) {
    if is_zero_constructible_v::<T>() {
        // Can optimize with memset.
        // SAFETY: caller's contract; zero is a valid `T` (`is_zero_constructible`).
        unsafe { core::ptr::write_bytes(start as *mut u8, 0, num.wrapping_mul(size_of::<T>())) };
    } else {
        // Need to use a for loop.
        for i in 0..num {
            // SAFETY: slot `i` (caller's contract).
            unsafe { memnew_placement!(start.add(i), T::default()) };
        }
    }
}

/// Convenient alternative to a loop copy pattern: a `memcpy` for a trivially copyable
/// type, else the copy constructor in each slot.
///
/// # Safety
/// `dst` is valid for writes and `src` for reads of `num` `T`s, without overlap.
// @godot-symbol: copy_arr_placement(T *, const T *, size_t)
#[inline]
pub unsafe fn copy_arr_placement<T: is_trivially_copyable + Clone + memnew_result>(
    dst: *mut T,
    src: *const T,
    num: usize,
) {
    if is_trivially_copyable_v::<T>() {
        // SAFETY: caller's contract; a bytewise copy is a copy (`is_trivially_copyable`).
        unsafe {
            core::ptr::copy_nonoverlapping(
                src as *const u8,
                dst as *mut u8,
                num.wrapping_mul(size_of::<T>()),
            )
        };
    } else {
        for i in 0..num {
            // SAFETY: slot `i` of both arrays (caller's contract).
            unsafe { memnew_placement!(dst.add(i), (*src.add(i)).clone()) };
        }
    }
}

/// Convenient alternative to a loop destructor pattern.
///
/// # Safety
/// `dst` holds `num` live `T`s.
// @godot-symbol: destruct_arr_placement(T *, size_t)
#[inline]
pub unsafe fn destruct_arr_placement<T>(dst: *mut T, num: usize) {
    if needs_drop::<T>() {
        for i in 0..num {
            // SAFETY: a live `T` (caller's contract).
            unsafe { core::ptr::drop_in_place(dst.add(i)) };
        }
    }
}

/// Wonders of having own array functions, you can actually check the length of an
/// allocated-with memnew_arr() array.
///
/// # Safety
/// `class` is a live array of [`memnew_arr_template`].
// @godot-symbol: memarr_len(const T *)
pub unsafe fn memarr_len<T>(class: *const T) -> usize {
    let ptr = class as *mut u8;
    let _elem_count_ptr = _get_element_count_ptr(ptr);
    // SAFETY: the header of the array.
    unsafe { *_elem_count_ptr as usize }
}

/// Destroys the elements of an array of [`memnew_arr_template`] in order (unless `T` is
/// trivially destructible) and frees it. Null: `free_static`'s error for a trivially
/// destructible `T`.
///
/// # Safety
/// `class` is a live array of `memnew_arr_template` with initialized elements, or null
/// for a trivially destructible `T`.
// @godot-symbol: memdelete_arr(T *)
pub unsafe fn memdelete_arr<T>(class: *mut T) {
    let ptr = class as *mut u8;

    if needs_drop::<T>() {
        let _elem_count_ptr = _get_element_count_ptr(ptr);
        // SAFETY: the header of the array.
        let elem_count = unsafe { *_elem_count_ptr };

        for i in 0..elem_count {
            // SAFETY: a live element (caller's contract).
            unsafe { core::ptr::drop_in_place(class.add(i as usize)) };
        }
    }

    // SAFETY: the block of the array.
    unsafe { Memory::free_static(ptr as *mut c_void, true) };
}

// --- _GlobalNil -----------------------------------------------------------------------

/// `struct _GlobalNil`: a red-black tree sentinel whose links point at itself.
// @godot-symbol: _GlobalNil
#[repr(C)]
#[derive(Debug)]
pub struct _GlobalNil {
    // @godot-symbol: _GlobalNil::color
    pub color: i32,
    // @godot-symbol: _GlobalNil::right
    pub right: *mut _GlobalNil,
    // @godot-symbol: _GlobalNil::left
    pub left: *mut _GlobalNil,
    // @godot-symbol: _GlobalNil::parent
    pub parent: *mut _GlobalNil,
}

impl _GlobalNil {
    /// `_GlobalNil()`: the member initializers (`color = 1`, null links), then `left`,
    /// `right` and `parent` are pointed at the object itself. Its address is part of its
    /// value: it is constructed in place.
    ///
    /// # Safety
    /// `this` is valid for writes of a `_GlobalNil` and aligned for it.
    // @godot-symbol: _GlobalNil::_GlobalNil()
    pub unsafe fn new_in_place(this: *mut _GlobalNil) {
        // SAFETY: caller's contract.
        unsafe {
            this.write(_GlobalNil {
                color: 1,
                right: core::ptr::null_mut(),
                left: core::ptr::null_mut(),
                parent: core::ptr::null_mut(),
            });
            (*this).left = this;
            (*this).right = this;
            (*this).parent = this;
        }
    }
}

#[repr(transparent)]
struct GlobalNilCell(core::cell::UnsafeCell<_GlobalNil>);
// SAFETY: like the C++ global object, shared by all threads; the reference engine never
// writes it after its construction (nothing uses it).
unsafe impl Sync for GlobalNilCell {}

/// `_GlobalNil _GlobalNilClass::_nil;` (memory.cpp:226), constructed with its links
/// pointing at itself (constant initialization of what the C++ constructor computes).
static _GLOBAL_NIL: GlobalNilCell = GlobalNilCell(core::cell::UnsafeCell::new(_GlobalNil {
    color: 1,
    right: (&raw const _GLOBAL_NIL).cast::<_GlobalNil>().cast_mut(),
    left: (&raw const _GLOBAL_NIL).cast::<_GlobalNil>().cast_mut(),
    parent: (&raw const _GLOBAL_NIL).cast::<_GlobalNil>().cast_mut(),
}));

/// `struct _GlobalNilClass { static _GlobalNil _nil; };`
// @godot-symbol: _GlobalNilClass
#[derive(Debug)]
pub struct _GlobalNilClass;

impl _GlobalNilClass {
    /// `_GlobalNilClass::_nil`: the address of the global sentinel.
    // @godot-symbol: _GlobalNilClass::_nil
    #[inline]
    pub fn _nil() -> *mut _GlobalNil {
        _GLOBAL_NIL.0.get()
    }
}

// --- DefaultTypedAllocator ----------------------------------------------------------------

/// `template <typename T> class DefaultTypedAllocator`: allocations of single `T`s with
/// `memnew` / `memdelete`.
// @godot-symbol: DefaultTypedAllocator
pub struct DefaultTypedAllocator<T>(PhantomData<fn() -> T>);

impl<T> Default for DefaultTypedAllocator<T> {
    fn default() -> Self {
        Self(PhantomData)
    }
}

impl<T: memnew_result<class_name = *mut T>> DefaultTypedAllocator<T> {
    /// `T *new_allocation(const Args &&...p_args) { return memnew(T(p_args...)); }`: the
    /// constructor call `T(p_args...)` is `construct()`, run after the allocation as in
    /// `memnew`.
    // @godot-symbol: DefaultTypedAllocator::new_allocation(const Args &&...)
    #[inline]
    pub fn new_allocation(&mut self, construct: impl FnOnce() -> T) -> *mut T {
        memnew!(construct())
    }

    /// # Safety
    /// As [`memdelete`].
    // @godot-symbol: DefaultTypedAllocator::delete_allocation(T *)
    #[inline]
    pub unsafe fn delete_allocation(&mut self, allocation: *mut T) {
        // SAFETY: caller's contract.
        unsafe { memdelete(allocation) }
    }
}
