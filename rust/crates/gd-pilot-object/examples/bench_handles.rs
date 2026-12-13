//! Cost of the safe layer of the pilot of ADR-0008 (step 5), in a release build: finding an
//! object through ObjectDB, and a method called through a handle (`Gd::get`, the call, the end
//! of the borrow) against the same call through a plain reference. The C++ counterpart is
//! port/pilot/bench/objectdb_get_instance.cpp; `python3 port/pilot/bench/run.py` runs both.

use gd_pilot_object::handle::Gd;
use gd_pilot_object::object::{OBJECT_DB, Object, memdelete_object, memnew_object};
use std::hint::black_box;
use std::time::Instant;

fn bench(name: &str, n: u64, mut f: impl FnMut()) {
    for _ in 0..n / 10 {
        f();
    }
    let t = Instant::now();
    for _ in 0..n {
        f();
    }
    println!("{name}: {:.2} ns", t.elapsed().as_nanos() as f64 / n as f64);
}

fn main() {
    const N: u64 = 20_000_000;
    let p = memnew_object::<Object>();
    // SAFETY: a live object of memnew_object.
    let gd = unsafe { Gd::from_ptr(p) };
    let id = gd.id();
    // SAFETY: the same (alive until the end).
    let o = unsafe { &*p };
    bench("Rust ObjectDB::get_instance", N, || {
        black_box(OBJECT_DB.get_instance(black_box(id)));
    });
    bench("Rust Gd::get + call + end of the borrow", N, || {
        let r = black_box(&gd).get().unwrap();
        black_box(r.get_instance_id());
    });
    bench("Rust call through &Object (no check)", N, || {
        black_box(black_box(o).get_instance_id());
    });
    // The borrow count alone (step 5 left open whether it must be atomic, for threads): one
    // increment and one decrement per borrow, as `GdRef` does.
    let cell = std::cell::Cell::new(0u32);
    bench("borrow count, Cell (not atomic)", N, || {
        let c = black_box(&cell);
        c.set(c.get() + 1);
        c.set(c.get() - 1);
    });
    let atomic = std::sync::atomic::AtomicU32::new(0);
    bench(
        "borrow count, atomic (Relaxed + Release, as Arc)",
        N,
        || {
            let a = black_box(&atomic);
            a.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            a.fetch_sub(1, std::sync::atomic::Ordering::Release);
        },
    );
    // SAFETY: a live object of memnew_object, borrowed no more.
    unsafe { memdelete_object(p) };
}
