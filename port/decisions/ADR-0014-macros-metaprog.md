# ADR-0014 — Macros, métaprogrammation C++ et lints de nommage

Statut : Accepté (2026-12-08)

## Contexte
Depuis le 2026-12-08, la checklist d'une unité (`port.py symbols`) contient aussi ses
`#define` (id `#define NOM`). Beaucoup de macros et de templates C++ n'existent que pour
le compilateur C++ ; d'autres ont un comportement qui doit être porté.

## Décision
1. **Macros avec comportement ou valeur** → portées :
   - constante (`#define MAX_RECURSION 100`) → `pub const MAX_RECURSION` (même nom) ;
   - macro-fonction pure (`BSWAP32(x)`) → `pub const fn BSWAP32` / `#[inline] pub fn` (même nom) ;
   - macro qui déclare des choses ou s'utilise comme instruction (`GLOBAL_LOCK_FUNCTION`,
     `ERR_FAIL_COND`) → `macro_rules!` exporté, nom en snake_case du nom C++
     (`global_lock_function!`, `err_fail_cond!`), cf. ADR-0012.
   Ajout du 2026-12-11 (`core/os/thread_safe`) : le nom est le nom C++ en minuscules,
   soulignés compris (`_THREAD_SAFE_METHOD_` → `_thread_safe_method_!`). Une macro qui
   déclare un **membre de classe** (`_THREAD_SAFE_CLASS_` → `mutable Mutex _thread_safe_;`)
   prend la définition de la structure et y ajoute le champ (Rust n'accepte pas d'appel de
   macro parmi les champs) ; une macro de méthode qui utilise ce membre reçoit l'objet
   (`_thread_safe_method_!(self)`), qu'une macro Rust ne peut pas nommer d'elle-même.
2. **Macros de plomberie de compilation** → `@godot-na` (catégorie 5 de l'ADR-0013 étendue
   ici) avec l'équivalent Rust cité : indications d'inlining (`_ALWAYS_INLINE_` →
   `#[inline(always)]`, `_FORCE_INLINE_` → `#[inline]`, `_NO_INLINE_` → `#[inline(never)]`),
   attributs (`_WARN_UNUSED_` → `#[must_use]`, `_LIFETIME_BOUND_` → durées de vie,
   `_PRINTF_FORMAT_ATTRIBUTE_*` → `format_args!`, `_ALLOW_DISCARD_` → `let _ =`), pragmas
   d'avertissements (`GODOT_*_WARNING_*`, `*_IGNORE_DEPRECATION` → `#[allow(...)]`), sondes
   du compilateur (`GD_HAS_FEATURE`, `GD_HAS_CPP_ATTRIBUTE`, `GD_IS_DEFINED` et ses aides →
   `cfg!`), concaténation/stringification (`_STR`, `_MKSTR`, `GD_UNIQUE_NAME`,
   `_GD_VARNAME_*` → `stringify!`/hygiène des macros), sélection d'implémentation de la
   bibliothèque standard C++ (`THREADING_NAMESPACE`, `MINGW_*`).
3. **Métaprogrammation de types** sans comportement à l'exécution (`IndexSequence`,
   `BuildIndexSequence`, `is_fully_defined`, `STATIC_ASSERT_INCOMPLETE_TYPE`, `std_size`,
   spécialisations `const`/`volatile` de traits de types) → `@godot-na` catégorie 2 de
   l'ADR-0013 : Rust n'a ni types incomplets ni qualificateurs cv ; la longueur d'un
   tableau est `.len()`.
4. **Traits de types utilisés par le code** (ex. `is_zero_constructible`) → portés en traits
   Rust (implémentations explicites par type, pas de spécialisation implicite).
   Ajout du 2026-12-11 (`core/templates/hashfuncs`) : un template primaire avec
   spécialisations (`HashMapHasherDefaultImpl<T>`, `HashMapComparatorDefault<T>`) devient un
   trait implémenté explicitement par chaque type ; les spécialisations partielles
   sélectionnées par SFINAE (types énumérés, types qui ont `hash()` / `is_same()`) et le
   template primaire générique (`==`) deviennent des macros qui écrivent l'implémentation
   pour les types listés (`hash_map_hasher_default_enum!`, `hash_map_hasher_default_self!`,
   `hash_map_comparator_default_eq!`, `hash_map_comparator_default_self!`), appelées par
   l'unité qui porte le type. Les détecteurs SFINAE (`has_hash_method`…) n'ont alors plus
   de rôle : `@godot-na` (§3). Les types caractère C++ hachent comme leur entier
   (`char16_t` = `u16`, `char32_t` = `u32`, `wchar_t` = `i32` sous Linux/macOS, `u16` sous
   Windows) ; une clé chaîne C (`const char *`) est un `&CStr`.
   Ajout du 2026-12-12 (`core/templates/tuple`) : le tuple variadique récursif
   `Tuple<Types...>` (`Tuple<T, Rest...> : Tuple<Rest...>`, champ `value`) est le **tuple
   natif** de Rust `(T1, …, Tn)` (`Tuple<>` = `()`), construit par littéral (le constructeur
   qui transmet ses arguments) ; son constructeur par défaut est `Default` (bibliothèque
   standard : arité ≤ 12). `TupleGet<I, …>` / `tuple_get<I>` deviennent le trait
   `TupleGet<const I: usize>` et les fonctions `tuple_get::<I>` / `tuple_get_mut::<I>`,
   implémentés par macro pour les arités 1 à 16 (le moteur va jusqu'à 15 arguments :
   `FUNC15`, `servers/server_wrap_mt_common.h`) ; `is_zero_constructible` d'un tuple est la
   conjonction de ses éléments (arités 0 à 16). La disposition mémoire des éléments (inversée
   en C++ par l'héritage) n'est pas observable.
5. **Nommage** : le nommage mécanique de l'ADR-0005 garde les noms C++ (`MIN`, `SIGN`,
   `_global_mutex`) ; les lints `non_snake_case`, `non_upper_case_globals` et
   `non_camel_case_types` sont donc autorisés au niveau du workspace.

6. **Membre statique d'un template de classe défini par chaque utilisateur** (ajout du
   2026-12-11). Le C++ déclare `static thread_local TLSData tls_data;` dans le template et
   chaque utilisateur le définit pour sa spécialisation
   (`template <> thread_local SafeBinaryMutex<T>::TLSData SafeBinaryMutex<T>::tls_data(obj);`).
   Rust n'a pas de `static` générique, et une crate aval (`gd-mod-gdscript`) ne peut pas
   implémenter un trait de `gd-core` pour un type de `gd-core` (règle des orphelins) : le
   paramètre `const Tag: i32` est gardé, l'utilisateur déclare lui-même le `static` /
   `thread_local!` (initialisé comme en C++) et en passe la référence `&'static` au
   constructeur ; le membre devient un champ référence (`SafeBinaryMutex::new(&TLS)`).
   Tous les objets construits avec la même donnée la partagent, comme tous les objets d'un
   même `Tag` en C++. Une fonction qui renvoie une référence vers une donnée locale au thread
   (`_get_lock()`) prend une fermeture qui la reçoit (modèle `LocalKey::with`) : une
   référence ne peut pas sortir de son accès en Rust sûr, et l'usage reste sur le thread
   courant comme en C++.

## Extension de l'ADR-0013
Catégorie 5 : « macro ou attribut de plomberie de compilation sans comportement
observable, remplacé par la construction Rust citée (liste ci-dessus) ».
