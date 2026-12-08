# ADR-0010 — Compatibilité GDExtension (ABI C) et C#

Statut : Accepté (2026-12-08)

- Le moteur Rust expose **exactement** l'interface C décrite par
  `core/extension/gdextension_interface.json` (noms des fonctions d'interface récupérées
  via `get_proc_address`, signatures, versions, structures `#[repr(C)]`, conventions
  d'appel) et les hashes de méthodes (`MethodBind::get_hash`,
  `gdextension_special_compat_hashes`). Les extensions existantes (godot-cpp, gdext,
  …) se chargent sans recompilation.
- `--dump-extension-api` et `--dump-gdextension-interface` produisent des fichiers
  identiques au C++ (vérification V4).
- Layouts ABI imposés (taille/alignement de `Variant`, `String`, `StringName`,
  `Vector<T>`/`Packed*Array` passés par pointeur) : reproduits à l'octet, testés par
  `tests/compatibility_test` (porté) et par un corpus d'extensions réelles.
- C# : le module `mono` (glue, `bindings_generator`, interop) est porté ; l'assembly
  `GodotSharp` générée doit être identique (même source C# produite).
