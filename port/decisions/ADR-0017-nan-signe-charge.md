# ADR-0017 — Signe et charge utile des NaN produits par l'arithmétique

Statut : Accepté (2026-12-08)

## Contexte
Mesuré sur l'oracle C++ (build GCC x86_64 de référence, `core/math/math_funcs`) :
- `Math::fmod` est compilé **en ligne** par GCC avec l'instruction x87 `fprem` (l'appel à
  la libm n'a lieu que pour `errno`, son résultat est ignoré) : `fmod(-NaN, +NaN)` rend
  `+NaN`, alors qu'un appel à la libm / à SSE rend `-NaN` ;
- GCC replie `-p_pre + p_to` en `p_to - p_pre` (exact pour tout nombre, mais le NaN change
  de signe) et commute librement les opérandes de `+`/`*` ; or SSE propage le NaN du
  *premier* opérande. Le signe d'un NaN résultat dépend donc des choix d'instructions et
  d'ordre d'opérandes du compilateur C++ — il diffère entre GCC, Clang et MSVC, et entre
  niveaux d'optimisation du même code.

IEEE 754 (§6.3) ne spécifie pas le signe d'un NaN résultat d'une opération arithmétique,
ni quelle charge utile est propagée quand plusieurs opérandes sont NaN. Godot lui-même
traite tous les NaN comme une seule valeur : hachage (`hashfuncs.cpp` : « Normalize +/-
0.0 and NaN values so they hash the same »), `String::num` → `"nan"`, `is_nan`, etc.

## Décision
1. **Parité des flottants** (complète ADR-0006) : bit à bit pour toute valeur non-NaN
   (dont ±0, infinis, dénormaux) ; pour un **NaN produit par l'arithmétique** d'une
   fonction portée, seule la classe compte (« est NaN »), pas son signe ni sa charge utile.
   Les tests de parité comparent ces résultats via le jeton `nan*` (oracle et Rust).
2. Restent **bit à bit**, NaN compris, les opérations définies sur la représentation :
   copies, chargement/stockage, sérialisation (`var_to_bytes`, fichiers, réseau),
   conversions de format (`half` ↔ `float`, `make_half_float`), `copysign`, et le code
   Godot qui manipule explicitement les bits. Leurs tests ne masquent jamais les NaN.
3. Le Rust n'essaie pas d'imiter l'ordre d'opérandes ou le `fprem` de GCC (cela n'aurait
   aucun sens sur Clang/MSVC, et le C++ lui-même n'est pas stable sur ce point).

## Conséquences
- `rust/crates/gd-core/tests/core__math__math_funcs.rs` et l'oracle
  `port/oracle/standalone/core__math__math_funcs.cpp` masquent les NaN des cas
  « fonction réelle » ; les cas entiers, booléens et `half` ne masquent rien.
- Toute autre unité adopte la même règle et la cite (commentaire du test).
