---
name: port-unit
description: Step-by-step procedure to port ONE Godot C++ unit (e.g. core/math/vector2) to Rust with proven behavioural parity. Use whenever you are asked to port, continue porting, or "advance" the Godot→Rust port, or to pick the next piece of work.
---

# Porter une unité Godot → Rust (procédure obligatoire)

Lire d'abord `port/RULES.md` (une fois par session). Aucune étape n'est optionnelle.

## 1. Choisir et réserver
```
git pull --no-rebase origin "$(git branch --show-current)" || true
python3 port/tools/port.py next -n 30
python3 port/tools/port.py show <unit>          # fichiers, deps, tests C++, API, cycle
python3 port/tools/port.py claim <unit> --by "<session-id ou nom>" --note "<intention>"
git add port/claims && git commit -m "port: claim <unit>" && git push
```
Prendre la première unité prête de la liste sauf raison écrite dans le journal.
Si l'unité appartient à un cycle (`impl_cycle`), ses dépendances internes au cycle qui
ne sont pas encore portées seront complétées plus tard : l'unité restera `in_progress`
tant que du code dépendant manque — c'est normal, **ne pas stubber**.

## 2. Comprendre le C++ (exhaustivement)
- Lire **tous** les fichiers de `files` (`.h`, `.cpp`, `.inc`, `.compat.inc`) et les tests
  de `cpp_tests`. Lire les appelants importants (`show` → « used by »).
- Repérer : macros d'erreur (ADR-0012), `#ifdef` (TOOLS_ENABLED, DEBUG_ENABLED,
  REAL_T_IS_DOUBLE, plateformes) → chaque branche est portée (features Cargo),
  `_bind_methods` (API scripts), compat (`.compat.inc`), threads/verrous.

## 3. Checklist de symboles et oracle
```
python3 port/tools/port.py symbols <unit>   # -> port/units/<slug>/symbols.json (clang, flags exacts)
```
Écrire `port/oracle/project/units/<slug>.gd` (skill `port-oracle`) puis :
```
python3 port/oracle/run.py <unit>           # -> port/golden/<slug>/*.json (commités)
python3 port/oracle/run.py --cpp-tests "[<Tag>]*"   # confirme que les tests C++ passent sur l'oracle
```

## 4. Porter
- Fichier miroir (ADR-0004/0005) : `rust/crates/<crate>/src/<chemin>.rs`, en-tête
  `// @godot-unit: <unit>`, module déclaré dans le `mod.rs`/`lib.rs` parent.
- Chaque symbole : `// @godot-symbol: <id exact de symbols.json>` juste au-dessus de son
  équivalent Rust. Sans équivalent : `// @godot-na: <id> -- <raison> (ADR-0013)`.
- Même algorithme, même ordre d'opérations, mêmes messages d'erreur. Pas d'« amélioration »
  observable (RULES §2). Commenter `SAFETY:` chaque bloc `unsafe`.
- Dépendance vers une couche plus haute → point d'extension (ADR-0004).

## 5. Tests
- `rust/crates/<crate>/tests/<slug>.rs`, en-tête `// @godot-unit: <unit>`.
- Chaque `TEST_CASE` C++ : un `#[test]` annoté `// @godot-test: <nom exact>`, avec tous
  ses SUBCASE/CHECK (mêmes valeurs, mêmes comparaisons — `is_equal_approx` reste
  `is_equal_approx`, une égalité exacte reste exacte).
- Tests différentiels sur les goldens (`gd_parity::golden`, `assert_f32_bits`…).
- Les deux précisions si `real_t` est utilisé : `cargo test -p <crate> --features double-precision`.

## 6. Boucler
```
python3 port/tools/port.py coverage <unit>   # doit afficher 0 symbole et 0 test manquants
cd rust && cargo fmt && cargo clippy --all-targets -- -D warnings && cargo test && cd ..
python3 port/tools/port.py verify <unit>     # écrit port/units/<slug>/evidence.json
python3 port/tools/port.py check             # doit dire OK
python3 port/tools/port.py release <unit>
python3 port/tools/port.py status
```
Faire relire avec le skill `port-review` (idéalement par une autre session).

## 7. Journal + commit
Ajouter en tête de section du jour dans `port/JOURNAL.md` :
`- <unit> : verified|in_progress — <ce qui a été fait>, <blocages>, <prochaine étape>`.
Commit `port: <unit> <statut>` + push. Si la session s'arrête avant la fin : committer le
travail en cours (statut `in_progress`), garder la réservation, écrire précisément dans
le journal où reprendre.
