# Correspondance options de build SCons → Cargo (ADR-0011)

Chaque option SCons / define C++ qui change le comportement a un équivalent Rust.
Ajouter une ligne **au moment où la première unité qui la lit est portée**.
Les valeurs par défaut des features reproduisent la build oracle (`target=editor`,
`precision=single`, `threads=yes`) : les goldens sont produits dans cette configuration.

| SCons / define C++ | Cargo (crate) | défaut | lu par (unités) |
|---|---|---|---|
| `threads=yes` → `THREADS_ENABLED` | feature `threads` (gd-core) | oui | core/os/mutex, core/os/rw_lock |
| `precision=double` → `REAL_T_IS_DOUBLE` | feature `double-precision` (gd-core) | non | core/math/math_defs (`real_t`) |
| `target=editor/template_debug` → `DEBUG_ENABLED` | feature `debug-features` (gd-core) | oui | core/math/math_defs (`MATH_CHECKS`) |
| `dev_build=yes` → `DEV_ENABLED` | feature `dev` (gd-core) | non | — |
| `use_precise_math_checks=yes` → `PRECISE_MATH_CHECKS` | feature `precise-math-checks` (gd-core) | non | core/math/math_defs (`UNIT_EPSILON`) |

CI : toute feature qui change un résultat observable est testée dans les deux états
(`.github/workflows/rust_port.yml`).
