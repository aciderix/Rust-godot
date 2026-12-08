# ADR-0009 — Écrire et exporter des jeux en Rust

Statut : **Proposé** (s'implémente en phase 7, à concevoir dès la phase 3)

## Décision proposée
- Un jeu Rust est une crate qui dépend des crates du moteur (`gd-core`, `gd-scene`, …)
  **sans FFI** : liaison statique dans un seul binaire, export = compilation de la crate
  du jeu + embarquement du `.pck`.
- L'API exposée au jeu est **générée depuis ClassDB** (même source que la doc et
  `extension_api.json`) : mêmes classes, méthodes, propriétés, signaux, valeurs par défaut.
  Ergonomie inspirée de godot-rust/gdext (`#[derive(GodotClass)]`, `Gd<T>`, `#[func]`,
  `#[export]`, `#[signal]`) pour faciliter la migration des projets gdext existants.
- Les classes Rust du jeu s'enregistrent dans ClassDB comme les classes natives : visibles
  par l'éditeur, GDScript, C# et les scènes `.tscn` (mixte GDScript/C#/Rust possible).
- Un `ScriptLanguage` Rust optionnel permet d'attacher des « scripts Rust » à des nœuds
  existants (rechargement à chaud en éditeur via bibliothèque dynamique).
- Compatibilité maintenue : GDScript, C# et GDExtension (ADR-0010) restent supportés à
  l'identique — Rust est un ajout, jamais un remplacement imposé.
