# ADR-0012 — Macros d'erreur (`ERR_FAIL_*`, `ERR_PRINT`, `WARN_*`, `CRASH_*`)

Statut : Accepté (2026-12-08)

- `core/error/error_macros.h` est porté en macros Rust de même nom en snake_case
  (`err_fail_cond!`, `err_fail_cond_v_msg!`, `err_fail_index_v!`, `warn_print_once!`,
  `crash_cond!`…), avec **la même chaîne produite** : fonction, fichier, ligne, condition
  stringifiée, message. Fichier/ligne : ceux du Rust (`file!()`, `line!()`), mais le texte
  de condition et le message sont ceux du C++ (le Rust doit écrire la condition avec la
  même expression textuelle quand elle est imprimée ; sinon `@godot-na` impossible →
  passer le texte C++ explicitement).
- Les erreurs passent par le même pipeline (`_err_print_error`, handlers enregistrés
  `add_error_handler`, `Logger`), donc mêmes sorties sur stderr / débogueur / éditeur.
- Les tests de parité capturent les erreurs émises (nombre, type, message) et les
  comparent à celles de l'oracle pour les entrées invalides.
