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

## Mise en œuvre (2026-12-08, `rust/crates/gd-core/src/error/error_macros.rs`)
- **Texte C++** : chaque expression stringifiée par le C++ (`_STR(m_cond)`, index, taille,
  pointeur) s'écrit `expr => "texte C++"` (ex. `err_fail_index_v!(i => "p_index", n => "p_size", -1)`).
  Sans `=>`, le texte est `stringify!(expr)`. Les paramètres Rust n'ont pas de `p_`
  (ADR-0005) : le `=>` est donc obligatoire dès que le texte doit être identique au C++.
- **`FUNCTION_STR`** = `function_str!()` : nom non qualifié de la fonction englobante,
  comme `__FUNCTION__` de GCC/Clang ; une fermeture donne `"operator()"` (le nom
  qu'a le lambda C++).
- **Comparaisons d'index** : `m_index < 0 || m_index >= m_size` suit les conversions
  arithmétiques usuelles du C++ (`CppInt`, `_cpp_lt`) — un index signé négatif comparé à
  une taille non signée devient grand et non signé, exactement comme le C++ ; les valeurs
  passées à `_err_print_index_error` sont converties en `int64_t` comme le C++.
- **`GENERATE_TRAP()`** exécute la même instruction que `__builtin_trap()` /
  `__debugbreak()` (x86/x86_64 `ud2` → SIGILL, aarch64 `brk #0x3e8` → SIGTRAP, MSVC
  `int3`) : même signal, même arrêt dans le débogueur. `abort()` seulement sur les autres
  architectures. Prouvé par l'oracle `core__error__error_macros.dev.cpp` (signal de fin).
- **`DEV_ASSERT`/`DEV_CHECK_ONCE`** : actifs avec la feature `dev` (`DEV_ENABLED`), golden
  dédié produit par la variante d'oracle compilée avec `-DDEV_ENABLED`.
- Variables statiques des macros `*_ONCE` : `static AtomicBool` local à l'expansion
  (une par site d'appel, comme le `static bool` C++).
