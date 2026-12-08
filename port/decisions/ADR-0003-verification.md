# ADR-0003 — Vérification de parité : niveaux V1–V4, oracle, goldens

Statut : Accepté (2026-12-08)

## Décision
- **Oracle** = binaire C++ de référence compilé depuis ce dépôt
  (`scons platform=linuxbsd target=editor tests=yes compiledb=yes`), voir `port/oracle/README.md`.
- **V1** checklist de symboles extraite de l'AST clang avec les flags exacts de
  `compile_commands.json` (`port.py symbols`).
- **V2** chaque `TEST_CASE` doctest associé à l'unité est porté (`@godot-test`). Le C++
  reste exécutable (`port/oracle/run.py --cpp-tests "<filtre>"`) pour confirmer la base.
- **V3** goldens produits par l'oracle :
  - scripts GDScript exécutés par le moteur C++ (`port/oracle/project/units/<slug>.gd`)
    pour tout ce qui est accessible par script ;
  - module C++ d'oracle (`port/oracle/cpp_modules/`, compilé via `custom_modules=`) pour
    les internes non exposés ;
  - oracles C++ autonomes (`port/oracle/standalone/<slug>.cpp`, ajout du 2026-12-08) pour
    le code d'en-tête (inline/constexpr/tables) : mêmes en-têtes et mêmes options de
    compilation que la build oracle (`compile_commands.json`), sans relier le moteur.
    Équivalent au module pour ce code (même source compilée à l'identique), sans
    recompiler ni recommiter le binaire de référence.
  Encodage typé, flottants en bits IEEE (contrat dans `rust/crates/gd-parity/src/lib.rs`
  et `port/oracle/project/lib/golden.gd`). Les goldens sont commités, jamais édités.
  Les cas doivent couvrir : chemins nominaux, bornes, NaN/±0/±inf, vides, entrées
  invalides **et messages d'erreur** imprimés (capturés depuis stderr de l'oracle).
- **V4** intégration par jalon (ROADMAP §4) : suite GDScript, round-trip de fichiers,
  rendu Movie Maker image par image, `--doctool`, `--dump-extension-api`.
- Les deux précisions (`single`, `double`) sont vérifiées ; une seconde build oracle
  `precision=double` est requise dès qu'une unité utilise `real_t`.

## Conséquences
Pas de tolérance numérique « approximative » : si un résultat diffère d'un bit, soit le
port est faux, soit la cause est identifiée (ADR-0006) et corrigée.
