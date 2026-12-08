# ADR-0007 — Bibliothèques tierces, shaders, glue plateforme

Statut : Accepté (2026-12-08)

## Bibliothèques tierces (`thirdparty/`, 69 bibliothèques, 2,8 M LOC)
Le moteur Rust ne lie **aucune** bibliothèque C/C++ tierce à terme. Pour chacune, une
ADR dédiée choisit :
1. **crate Rust existante** si et seulement si la parité est **prouvée** sur la surface
   que Godot utilise : sorties identiques octet par octet (compression : même flux
   compressé à niveau égal — sinon seulement si Godot ne dépend pas du flux exact,
   à démontrer), mêmes erreurs, mêmes options ; ou
2. **portage Rust** de la bibliothèque (même méthode que le moteur : unités, oracle) ; ou
3. **transitoire FFI** (crate `-sys`) explicitement listé comme dette dans
   `port/THIRDPARTY.md`, avec date de sortie ; interdit pour la vérification finale (M7).
Les en-têtes d'API système (Vulkan, Wayland, DirectX, OpenXR, linuxbsd_headers) sont des
*bindings* : génération Rust (ash, bindgen, windows-rs…) acceptable, ce ne sont pas des
implémentations.

## Shaders
Les shaders GLSL du moteur (139 unités, `*.glsl`) sont des **données GPU** : ils sont
réutilisés **à l'identique** (même texte, mêmes `#define`, mêmes variantes) pour garantir
le rendu pixel pour pixel. Le compilateur GLSL→SPIR-V (glslang) suit la règle tierce
ci-dessus ; le *générateur* (`glsl_builders.py`, `gles3_builders.py`) devient du `build.rs`.
Le langage de shader Godot (`servers/rendering/shader_language*`, `shader_compiler`) est
du code moteur : porté normalement, sortie GLSL identique au caractère près.

## Glue plateforme (Java/Kotlin Android, JS web, ObjC/Swift Apple)
Le code imposé par l'OS hors C++ reste dans le langage requis par la plateforme tant que
l'OS l'exige (Activity Android, bootstrap JS web). Chaque fichier est une unité
(`kind: glue`) : il est soit conservé tel quel et interfacé avec le Rust (JNI, wasm-bindgen,
objc2) avec parité fonctionnelle, soit remplacé par du Rust si la plateforme le permet
sans perte. Décision par plateforme dans une ADR dédiée (phase 5).
