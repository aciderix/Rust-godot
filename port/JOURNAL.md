# JOURNAL des sessions

Une entrée par session (la plus récente en bas). Format :
`## AAAA-MM-JJ — <session> — <sujet>` puis des puces : fait / bloqué / prochaine étape.
Ce journal est ce qu'une nouvelle session lit pour reprendre le fil : être précis
(fichiers, commandes, unités), pas de prose vague.

## 2026-12-08 — session initiale — cartographie et pipeline
- Fait : inventaire complet du C++ (`port.py scan`) : 2 658 unités, 1,47 M LOC hors tiers,
  69 bibliothèques tierces (2,8 M LOC), 1 385 TEST_CASE, 703 tests GDScript, 1 112 classes.
- Fait : analyse de graphe (interface/implémentation/inversions) → ordre de portage
  (`port/ROADMAP.md` §3), 24 vagues, 3 cycles géants (core 163, scene 109, editor 212),
  noyau objet (cycle d'interface de 9 unités), 195 inversions de couche.
- Fait : règles (`port/RULES.md`), 13 ADR, outil `port/tools/port.py`, skills
  (`port-status`, `port-unit`, `port-oracle`, `port-review`), hooks Claude (brief au
  démarrage, STATUS à la fin), hook git pre-commit, CI Rust, workspace `rust/`
  (`gd-core`, `gd-parity`), oracle GDScript (`port/oracle/`).
- Fait : compilation de l'oracle C++ (`scons platform=linuxbsd target=editor tests=yes compiledb=yes`).
- Pilote : `core/error/error_list` **verified** de bout en bout (goldens oracle → checklist
  clang 52 symboles → 3 tests → preuve). Tests anti-triche faits : modifier le Rust fait
  retomber en `ported`, un `todo!()` fait retomber en `in_progress`. `core/string/ustring`
  contient seulement `ttrc!` (in_progress, normal : cycle core).
- Fait : module C++ d'oracle (`port/oracle/cpp_modules/port_oracle`) compilé et validé ;
  goldens `core/typedefs` (SIGN/MIN/MAX/CLAMP/BSWAP*). Goldens `core/math/math_funcs`
  (54 cas, chemins f64 accessibles par script) pré-générés pour la session qui portera l'unité.
- Constats de l'oracle (à traiter) :
  - `MIN(0.0, NaN) = NaN` mais `MIN(NaN, 0.0) = 0.0` (ternaire C++) : ne JAMAIS utiliser
    `f64::min/max/clamp` de Rust pour porter `MIN/MAX/CLAMP` (sémantique NaN différente).
  - `posmod(INT64_MIN, -1)` fait planter le moteur C++ (SIGFPE) → ADR à écrire avant le
    portage de `core/math/math_funcs` (comportement Rust à fixer, RULES §2).
  - `snappedi(INT64_MAX, -1) = INT64_MIN` (débordement en complément à deux) : à reproduire
    (`wrapping_*`).
- Note outil : `port.py symbols` corrigé (déclarations préfixées par macro, ex.
  `_FORCE_INLINE_`) : `core/math/vector2` = 98 symboles.
- Oracle local : `bin/godot.linuxbsd.editor.x86_64` (build `custom_modules=port/oracle/cpp_modules`),
  non commité (≈ 25 min de build sur 4 cœurs, voir `port/oracle/README.md`).
- Prochaine étape : ADR-0008 (modèle objet) à prototyper ; continuer core étape 0–3
  (`port.py next`) ; module C++ d'oracle pour les internes ; décisions tierces de phase 1
  (zlib, zstd, brotli, minizip, pcre2, grisu2, mbedtls).
