---
name: port-oracle
description: How to build and use the C++ reference engine (oracle) to produce goldens for parity tests of the Godot→Rust port. Use when writing oracle scripts, generating or refreshing goldens, running the original C++ doctests, or when a golden is missing.
---

# Oracle C++ et goldens

L'oracle est le moteur C++ de ce dépôt, compilé **sans modification**. Il est **précompilé et
commité** (`port/oracle/prebuilt/`, installé automatiquement au démarrage de session ;
manuellement : `python3 port/oracle/prebuilt.py install`). Ne recompiler que pour ajouter
des cas au module C++ d'oracle, puis `python3 port/oracle/prebuilt.py pack` et commiter.
Recompilation complète :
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

## Code d'en-tête (inline/constexpr, tables) : oracle autonome — À PRÉFÉRER
`port/oracle/standalone/<slug>.cpp` : petit `main()` qui inclut les VRAIS en-têtes Godot
(et au besoin un `.cpp` moteur sans dépendance, ex. `#include "core/string/char_range.cpp"`),
compilé avec les options exactes de la build oracle (lues dans `compile_commands.json`),
sans relier le moteur. Écrit les goldens via `PortOracleSA::write` (`port_oracle_sa.h`,
même encodage). Générer : `python3 port/oracle/run.py --cpp-standalone <unit>` (secondes,
rien à recompiler ni à recommiter). Exemples : `core__math__math_funcs_binary.cpp`,
`core__string__char_utils.cpp` (exhaustif sur 0..=0x10FFFF, encodé en plages).
Si l'édition de liens échoue (code moteur non inline nécessaire) → module C++ ci-dessous.

## Internes non accessibles par script (code non inline)
Module C++ d'oracle dans `port/oracle/cpp_modules/port_oracle/` (compilé avec
`custom_modules=port/oracle/cpp_modules`) : un en-tête `tests/test_oracle_<slug>.h` par unité,
cas `TEST_CASE("[Oracle][<unit>] ..." * doctest::skip())` utilisant `PortOracle::write`
(`tests/port_oracle.h`). Exemple : `test_oracle_core_typedefs.h`. Générer :
`python3 port/oracle/run.py --cpp-oracle <unit>` (recompiler l'oracle après ajout d'un en-tête :
même commande scons + `custom_modules=port/oracle/cpp_modules`, ~2 min en incrémental,
puis `python3 port/oracle/prebuilt.py pack` et commiter le binaire : coûteux (~70 Mo dans
l'historique git) → regrouper les ajouts au module et préférer l'oracle autonome).
Ne jamais modifier le code moteur C++.

## Entrées qui font planter le C++
Si une entrée fait crasher l'oracle (ex. `posmod(INT64_MIN, -1)` → SIGFPE), l'exclure du
script **avec un commentaire**, la consigner dans `port/JOURNAL.md` et ouvrir une ADR pour
fixer le comportement Rust (RULES §2). Un script d'oracle qui plante laisse parfois le moteur
bloqué : `run.py` coupe au bout de 300 s.

## Tests C++ d'origine
`python3 port/oracle/run.py --cpp-tests "[Vector2]*"` (doctest, filtres `--test-case=`).

## Interdits
Éditer un golden, régénérer pour « faire passer », filtrer des cas gênants (RULES §1.3).
Un golden qui change après régénération = la référence a changé → enquêter et le noter
dans le journal.
