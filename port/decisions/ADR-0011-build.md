# ADR-0011 — Build : Cargo remplace SCons

Statut : Accepté (2026-12-08)

- Chaque option SCons (`SConstruct`, `platform/*/detect.py`, `modules/*/config.py`) a un
  équivalent : feature Cargo, cible, ou profil. Table de correspondance tenue dans
  `port/BUILD_OPTIONS.md` (à créer quand la première option devient nécessaire), chaque
  option étant une « unité de build » (`kind: build` dans l'inventaire).
- Les générateurs Python (`*_builders.py`, `make_*.py`) deviennent des `build.rs` ou
  macros, produisant **le même contenu généré** (vérifié par diff avec les `.gen.*` de la
  build oracle).
- Cibles `template_debug`, `template_release`, `editor` → profils/features (`tools`,
  `debug_features`), `dev_build` → assertions supplémentaires (`DEV_ENABLED`).
- Tant que le moteur Rust n'est pas complet, la CI construit **les deux** : l'oracle C++
  (SCons) et le Rust (Cargo).
