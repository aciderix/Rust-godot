# ADR-0002 — Pipeline : unités, statuts dérivés, preuves invalidables

Statut : Accepté (2026-12-08)

## Décision
- **Unité** = un fichier C++ et ses compagnons : `x.h` + `x.cpp` + `x.compat.inc`, et les
  fragments `*.inc` inclus par un seul fichier (rattachés à l'includeur). Identifiant :
  chemin sans extension (`core/math/vector2`), slug `core__math__vector2`.
- **Inventaire** généré (`port/inventory/`), jamais édité : `units.json`,
  `components.json`, `graph.json`, `layer_inversions.json`, `tests_cpp.json`,
  `thirdparty.json`, `doc_classes.json`, `summary.json`.
- **Statut dérivé** (jamais déclaré) à partir de : réservations (`port/claims/`),
  marqueurs dans le Rust (`@godot-unit`, `@godot-symbol`, `@godot-na`, `@godot-test`),
  checklist clang (`port/units/<slug>/symbols.json`), preuve (`port/units/<slug>/evidence.json`).
- La preuve contient un **hash** des sources Rust de l'unité, de sa checklist et de ses
  goldens. Toute modification l'invalide : l'unité redevient `ported` jusqu'au prochain
  `port.py verify`.
- `port/STATUS.md` est régénéré automatiquement (hook de fin de session Claude, hook git
  pre-commit, CI) et vérifié par `port.py check`.

## Pourquoi
« Avancement mis à jour automatiquement » et « n'importe quelle session sait où on en
est » : le seul moyen fiable est que l'état soit une fonction pure des fichiers du dépôt.
Aucune session ne peut déclarer un faux avancement.
