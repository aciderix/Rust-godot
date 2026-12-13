//! Prototype of the pilot of ADR-0008 (object model). It lives outside the port's units
//! (ADR-0021 §3: no claim, no `@godot-unit` marker, counted nowhere) and is removed once
//! ADR-0008 is accepted and the units it holds back are ported. Plan, measurements and
//! results: port/pilot/ADR-0008.md.
//!
//! - Step 2: [`object_db`], the `ObjectDB` of core/object/object.{h,cpp}, with the
//!   [`spin_lock`] it uses.
//! - Step 3: [`ref_counted`], `RefCounted` and `Ref<T>`; [`object`], `Object` (construction
//!   in place, class table, notifications, destruction through a base pointer, `cast_to`).
//! - Step 4: [`variant`], a `Variant` of the types NIL, BOOL, INT, FLOAT, STRING, OBJECT.
//! - Step 5: [`handle`], typed handles checked against ObjectDB, whose borrows keep an
//!   object's storage (reentrance: a receiver may read, modify or free the object).
//! - Step 6: [`method_bind`] (generic call, `ptrcall`, compatibility hash) and [`class_db`]
//!   (classes, bound methods, `callp` / `callv`); [`signals`] (`Callable`, connections,
//!   emission).

pub mod class_db;
pub mod handle;
pub mod method_bind;
pub mod object;
pub mod object_db;
pub mod ref_counted;
pub mod signals;
pub mod spin_lock;
pub mod variant;
