# Oracle C++ (référence exécutable)

Le moteur C++ de ce dépôt, compilé **sans aucune modification**, est l'arbitre de tout
comportement (ADR-0001, ADR-0003). Voir aussi le skill `port-oracle`.

## Oracle précompilé (par défaut)
Le binaire de référence et l'arbre de build nécessaire à `port.py symbols` sont commités dans
`port/oracle/prebuilt/` (voir `prebuilt.py`). Le hook de démarrage de session exécute
`python3 port/oracle/prebuilt.py install` : rien à recompiler. Après une recompilation
(nouveau cas dans `cpp_modules/`, changement de référence) : `python3 port/oracle/prebuilt.py pack`
puis commit des artefacts.

## Construire
```
pip install scons zstandard
python3 misc/scripts/install_accesskit.py
scons platform=linuxbsd target=editor tests=yes compiledb=yes -j$(nproc)
```
Produit `bin/godot.linuxbsd.editor.x86_64` et `compile_commands.json` (racine).
Build double précision (pour `real_t` = f64) : ajouter `precision=double`, puis
`GODOT_ORACLE=bin/godot.linuxbsd.editor.double.x86_64 python3 port/oracle/run.py …`.

## Contenu
- `project/` : projet Godot minimal ; `project/lib/golden.gd` = encodeur des goldens
  (contrat partagé avec `rust/crates/gd-parity`).
- `project/units/<slug>.gd` : un script d'oracle par unité (SceneTree, `--script`).
- `cpp_modules/` : (à créer) module C++ d'oracle pour les internes non exposés aux
  scripts, compilé avec `custom_modules=port/oracle/cpp_modules`.
- `run.py` : exécute les scripts (`run.py <unit>`, `--all`) ou les doctests d'origine
  (`--cpp-tests "[Tag]*"`).
- Sorties : `port/golden/<slug>/<cas>.json` (commitées, jamais éditées).
