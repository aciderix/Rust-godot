# Pipeline du portage Godot → Rust

```
            ┌──────────────── C++ de référence (figé) ────────────────┐
            │ core/ servers/ scene/ modules/ drivers/ platform/ editor/ │
            └──────┬──────────────────────┬───────────────────┬──────┘
          port.py scan             scons (oracle)       clang AST (flags exacts)
                 │                        │                   │
     port/inventory/*.json      bin/godot…  + compile_commands.json
     (unités, graphe, tests,         │                        │
      API, tiers, vagues)   port/oracle/run.py      port.py symbols <unit>
                 │                        │                   │
        port.py next/show        port/golden/<slug>/   port/units/<slug>/symbols.json
                 │                        └─────────┬─────────┘
                 │                                  ▼
                 └──────────────► rust/ (code annoté @godot-unit/@godot-symbol/@godot-test)
                                                    │
                                     port.py coverage / verify (cargo test)
                                                    │
                                     port/units/<slug>/evidence.json (hashé)
                                                    │
                               port.py status/check → port/STATUS.md, THIRDPARTY.md
                    (hooks : démarrage de session, fin de session, pre-commit git, CI)
```

## Commandes
| commande | rôle |
|---|---|
| `port.py brief` | résumé d'orientation (hook de démarrage) |
| `port.py scan` | régénère l'inventaire depuis le C++ (après changement de référence ou de l'outil) |
| `port.py next [-n N]` | unités prêtes, dans l'ordre de la cartographie |
| `port.py show <unit>` | tout sur une unité (fichiers, deps, cycle, tests, API, état) |
| `port.py claim <unit> --by X` / `release <unit>` | réservation multi-sessions |
| `port.py symbols <unit>` | checklist de symboles via clang |
| `port.py coverage <unit>` | symboles / TEST_CASE encore manquants |
| `port.py verify <unit>` | exécute les tests de parité, écrit la preuve |
| `port.py status` | régénère STATUS.md et THIRDPARTY.md |
| `port.py check [--fix]` | garde-fou (marqueurs, ADR, fraîcheur) — CI et pre-commit |
| `oracle/run.py <unit>` / `--all` / `--cpp-tests F` | goldens / tests C++ d'origine |

## Marqueurs dans le Rust
```rust
// @godot-unit: core/math/vector2                       (fichier : unité(s) portée(s))
// @godot-symbol: Vector2::normalized() const            (au-dessus de l'équivalent)
// @godot-na: Vector2::operator=(const Vector2 &) -- trivial copy, Copy (ADR-0013)
// @godot-test: [Vector2] Angle methods                  (dans le fichier de tests)
```

## Fichiers générés (ne jamais éditer)
`port/inventory/*`, `port/STATUS.md`, `port/THIRDPARTY.md`, `port/units/*/symbols.json`,
`port/units/*/evidence.json`, `port/golden/**`.
