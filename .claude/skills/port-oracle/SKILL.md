---
name: port-oracle
description: How to build and use the C++ reference engine (oracle) to produce goldens for parity tests of the Godot→Rust port. Use when writing oracle scripts, generating or refreshing goldens, running the original C++ doctests, or when a golden is missing.
---

# Oracle C++ et goldens

L'oracle est le moteur C++ de ce dépôt, compilé **sans modification** :
```
pip install scons zstandard
python3 misc/scripts/install_accesskit.py
scons platform=linuxbsd target=editor tests=yes compiledb=yes -j$(nproc)
```
Binaire : `bin/godot.linuxbsd.editor.x86_64` ; `compile_commands.json` à la racine (sert à
`port.py symbols`). Durée : ~1 h sur 4 cœurs. Pour `real_t` double : seconde build
`precision=double` (binaire `*.double.*`), exporter `GODOT_ORACLE=<binaire>`.

## Script d'oracle d'une unité
`port/oracle/project/units/<slug>.gd` :
```gdscript
extends SceneTree
const Golden = preload("res://lib/golden.gd")
func _init() -> void:
	Golden.begin("<unit>")
	Golden.write("<case>", <Variant : souvent un Array de lignes [entrées..., sortie]>)
	Golden.done(self)
```
- Un cas par comportement : nominal, bornes, NaN/±0/±inf, vides, invalides.
- Couvrir **toute** l'API exposée de l'unité (méthodes, opérateurs, constructeurs,
  propriétés, constantes — voir `doc/classes/<Classe>.xml`).
- Les valeurs doivent venir du moteur (appels réels), jamais être recopiées à la main.
- Encodage : `port/oracle/project/lib/golden.gd` ↔ `rust/crates/gd-parity/src/lib.rs`
  (les modifier ensemble).
- Générer : `python3 port/oracle/run.py <unit>` ; tout : `--all`.

## Internes non accessibles par script
Module C++ d'oracle dans `port/oracle/cpp_modules/` (compilé avec
`custom_modules=port/oracle/cpp_modules`), cas doctest `TEST_CASE("[Oracle][<unit>] ...")`
qui écrivent des JSON au même format. Ne jamais modifier le code moteur C++.

## Tests C++ d'origine
`python3 port/oracle/run.py --cpp-tests "[Vector2]*"` (doctest, filtres `--test-case=`).

## Interdits
Éditer un golden, régénérer pour « faire passer », filtrer des cas gênants (RULES §1.3).
Un golden qui change après régénération = la référence a changé → enquêter et le noter
dans le journal.
