# ADR-0006 — Flottants, `real_t`, déterminisme

Statut : Accepté (2026-12-08)

- `real_t` = `f32` par défaut, `f64` avec la feature `double-precision` (= SCons
  `precision=double`). Toute unité utilisant `real_t` est vérifiée dans les deux modes.
- Même **ordre des opérations** que le C++ (pas de réassociation, pas de `mul_add` sauf
  si le C++ appelle `fma`). Rust ne contracte jamais `a*b+c` en FMA ; la build oracle
  x86_64 n'active pas `-mfma` (baseline SSE2) : pas de contraction côté C++ non plus.
  Toute build de référence avec FMA possible (ARM64 : GCC `-ffp-contract=fast` par
  défaut) doit être recompilée avec `-ffp-contract=off` pour servir d'oracle.
- Fonctions transcendantes : mêmes fonctions de la libm de la plateforme que le C++
  (`sin`, `cos`, `atan2`, `pow`, …) — `f32::sin` appelle `sinf`, comme `Math::sin(float)`.
  Les fonctions que Godot implémente lui-même (`Math::fposmod`, `snapped`, `ease`,
  `cubic_interpolate`, …) sont portées formule pour formule.
- Conversions : `(int)x` C++ (troncature, UB hors bornes) ↔ Rust `as` (saturant) : le
  comportement doit être mesuré par l'oracle pour les valeurs hors bornes et reproduit ;
  les écarts sur UB sont documentés.
- Formatage des flottants en texte (`String::num`, `rtos`, grisu2, `%f`) : porté à
  l'identique, testé sur corpus (dont valeurs dénormales, très grandes, -0.0).
- Comparaisons : `assert_f64_bits` / `assert_f32_bits` de `gd-parity`.
