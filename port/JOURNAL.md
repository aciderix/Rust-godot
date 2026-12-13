# JOURNAL des sessions

Une entrée par session (la plus récente en bas). Format :
`## AAAA-MM-JJ — <session> — <sujet>` puis des puces : fait / bloqué / prochaine étape.
Ce journal est ce qu'une nouvelle session lit pour reprendre le fil : être précis
(fichiers, commandes, unités), pas de prose vague.

## 2026-12-08 — session initiale — cartographie et pipeline
- Fait : inventaire complet du C++ (`port.py scan`) : 2 658 unités, 1,47 M LOC hors tiers,
  69 bibliothèques tierces (2,8 M LOC), 1 385 TEST_CASE, 703 tests GDScript, 1 112 classes.
- Fait : analyse de graphe (interface/implémentation/inversions) → ordre de portage
  (`port/ROADMAP.md` §3), 24 vagues, 3 cycles géants (core 163, scene 109, editor 212),
  noyau objet (cycle d'interface de 9 unités), 195 inversions de couche.
- Fait : règles (`port/RULES.md`), 13 ADR, outil `port/tools/port.py`, skills
  (`port-status`, `port-unit`, `port-oracle`, `port-review`), hooks Claude (brief au
  démarrage, STATUS à la fin), hook git pre-commit, CI Rust, workspace `rust/`
  (`gd-core`, `gd-parity`), oracle GDScript (`port/oracle/`).
- Fait : compilation de l'oracle C++ (`scons platform=linuxbsd target=editor tests=yes compiledb=yes`).
- Pilote : `core/error/error_list` **verified** de bout en bout (goldens oracle → checklist
  clang 52 symboles → 3 tests → preuve). Tests anti-triche faits : modifier le Rust fait
  retomber en `ported`, un `todo!()` fait retomber en `in_progress`. `core/string/ustring`
  contient seulement `ttrc!` (in_progress, normal : cycle core).
- Fait : module C++ d'oracle (`port/oracle/cpp_modules/port_oracle`) compilé et validé ;
  goldens `core/typedefs` (SIGN/MIN/MAX/CLAMP/BSWAP*). Goldens `core/math/math_funcs`
  (54 cas, chemins f64 accessibles par script) pré-générés pour la session qui portera l'unité.
- Constats de l'oracle (à traiter) :
  - `MIN(0.0, NaN) = NaN` mais `MIN(NaN, 0.0) = 0.0` (ternaire C++) : ne JAMAIS utiliser
    `f64::min/max/clamp` de Rust pour porter `MIN/MAX/CLAMP` (sémantique NaN différente).
  - `posmod(INT64_MIN, -1)` fait planter le moteur C++ (SIGFPE) → ADR à écrire avant le
    portage de `core/math/math_funcs` (comportement Rust à fixer, RULES §2).
  - `snappedi(INT64_MAX, -1) = INT64_MIN` (débordement en complément à deux) : à reproduire
    (`wrapping_*`).
- Note outil : `port.py symbols` corrigé (déclarations préfixées par macro, ex.
  `_FORCE_INLINE_`) : `core/math/vector2` = 98 symboles.
- Oracle local : `bin/godot.linuxbsd.editor.x86_64` (build `custom_modules=port/oracle/cpp_modules`),
  non commité (≈ 25 min de build sur 4 cœurs, voir `port/oracle/README.md`).
- Prochaine étape : ADR-0008 (modèle objet) à prototyper ; continuer core étape 0–3
  (`port.py next`) ; module C++ d'oracle pour les internes ; décisions tierces de phase 1
  (zlib, zstd, brotli, minizip, pcre2, grisu2, mbedtls).

## 2026-12-08 — session initiale (suite) — oracle pré-compilé, core/typedefs + core/os/mutex
- Fait : oracle C++ pré-compilé commité (`port/oracle/prebuilt/`, binaire xz découpé en
  parties < 50 Mo + arbre de build pour `compile_commands.json`). Installé automatiquement
  par le hook de démarrage (`python3 port/oracle/prebuilt.py install`, ~3 s) : plus besoin
  de recompiler le moteur de référence (sauf si le module d'oracle C++ change : `prebuilt.py pack`).
- Fait : ADR-0014 (macros et métaprogrammation → const/fn/macro_rules!/`@godot-na` cat. 5/2),
  ADR-0015 (primitives de synchronisation sur lock_api/parking_lot ; les UB C++ — unlock par
  un non-propriétaire, re-lock d'un BinaryMutex, temp_unlock/relock incohérents — deviennent
  des panics ; feature `threads` désactivée = verrous no-op comme `THREADS_ENABLED` absent).
- Fait : extracteur de symboles réécrit (locations rejouées, instanciations implicites et
  explicites exclues, spécialisations gardées, macros `#define` ajoutées) ; le hash de preuve
  ne dépend plus de l'horodatage de la checklist.
- **verified** : `core/typedefs` (71 symboles, 11 tests dont 8 goldens C++ SIGN/MIN/MAX/CLAMP
  f64+i64 et BSWAP16/32/64) et `core/os/mutex` (17 symboles, 10 tests comportementaux :
  récursivité, exclusion, try_lock, MutexLock RAII + temp_unlock/relock, panics d'usage).
  Portés ensemble car `_global_lock/_global_unlock` (typedefs.h) sont définis dans mutex.cpp.
- Fait : CI Rust teste aussi `--no-default-features` (threads=no). `gd_parity::Value` réexporté.
- Notes pour la suite :
  - `MIN/MAX/CLAMP` Rust prennent un seul type `T` ; le C++ accepte des types mixtes
    (promotion usuelle) → écrire la conversion explicitement au site d'appel.
  - `is_zero_constructible` : trait unsafe, à implémenter à côté de chaque type qui le
    spécialise en C++ (Vector2, Color, …) ; les autres types valent `false` par défaut en C++
    s'ils ne sont pas triviaux — en Rust, ne PAS implémenter = non utilisable comme zero-constructible.
  - `MutexLock::_get_lock` renvoie `&Self` (BinaryMutex seulement) : à adapter quand
    `core/os/condition_variable` sera porté (il a besoin du verrou brut).
- Prochaine étape : `python3 port/tools/port.py next` — core étape 0–3 (error_macros,
  math_defs, char_utils, pair, bit_field, sort_list, rw_lock, …) ; ADR posmod(INT64_MIN,-1)
  avant `core/math/math_funcs`.

## 2026-12-08 — session initiale (suite 2) — étape 2 du core, oracle C++ autonome
- **verified** (8 unités au total) : `core/math/math_defs`, `core/math/math_funcs_binary`,
  `core/string/char_utils`, `core/string/char_range`, `core/os/rw_lock` (+ typedefs, mutex,
  error_list re-vérifiés après renommage des paramètres `p_x` → `x`, ADR-0005).
- Nouveau : **oracle C++ autonome** `port/oracle/standalone/` + `run.py --cpp-standalone <unit>`
  (en-têtes réels, options exactes de `compile_commands.json`, pas d'édition de liens du
  moteur, quelques secondes). À préférer pour tout code d'en-tête ; le module C++ coûte une
  recompilation + ~70 Mo de binaire recommité. ADR-0003, skill `port-oracle`, README à jour.
- Nouveau : `port/BUILD_OPTIONS.md` (ADR-0011) ; features gd-core `debug-features`
  (DEBUG_ENABLED, défaut comme l'oracle editor), `dev`, `precise-math-checks`.
- Nouveau : `port/tools/gen/char_range_rs.py` génère `string/char_range.rs` depuis le C++ ;
  le test `core__string__char_range` re-parse le C++ et prouve l'égalité des tables.
- Constats oracle (reproduits à l'identique en Rust) : `nearest_shift(1<<63) == 0` (le bit de
  poids fort n'est jamais testé), `closest_power_of_2(u64::MAX) == 0`, `floor_log2(1) == 1`
  et `floor_log2(x) == x` pour x < 2 (négatifs compris), `is_power_of_2` sur int8/int16
  calcule en `int` (promotion) : `is_power_of_2(INT8_MIN) == false`.
- Décisions : `Math::` C++ = module façade `gd_core::math::Math` (ré-exporte les unités qui
  étendent l'espace de noms) ; `char32_t` = `u32` (`gd_core::typedefs::char32_t`), jamais
  `char` ; enum C++ à valeurs dupliquées (`InlineAlignment`) = newtype `#[repr(transparent)]`
  + constantes associées ; ADR-0015 complété pour `RWLock` (lecteurs récursifs comme glibc).
- Prochaine étape : fin de l'étape 2 (`core/templates/{bit_field, pair, sort_list}`), puis
  étape 3 (`math/math_funcs` — ADR posmod(INT64_MIN,-1) d'abord —, `os/memory`,
  `os/{safe_binary_mutex, semaphore, thread_safe}`, `templates/{safe_refcount, self_list,
  sort_array, span}`, `input/input_enums`). `core/error/error_macros` dépend de
  ustring/os/logger : à faire avec le cycle core (ROADMAP §3).

## 2026-12-08 — session initiale (suite 3) — fin de l'étape 2 du core
- **verified** (11 unités au total) : `core/templates/bit_field`, `core/templates/pair`,
  `core/templates/sort_list` (oracles autonomes : opérateurs de Pair/KeyValue sur
  {-1,0,-0,1,NaN}², conversions/constructeurs de BitField, SortList sur toutes les
  sous-plages de 10 listes, stabilité, NaN, ±0, reconnexion à la liste englobante).
- Décisions de portage (à réutiliser) :
  - Enum C++ de drapeaux utilisé dans `BitField<T>` = newtype `#[repr(transparent)]`
    implémentant `BitFieldEnum` (un enum Rust ne peut pas contenir une combinaison).
  - `Pair`/`KeyValue` : `lt/le/gt/ge` surchargés un à un avec les expressions C++ exactes
    (diffèrent d'un ordre lexicographique avec NaN) ; `Ord` fourni quand F,S: Ord.
    `KeyValue::key` privé + `key()` (le C++ a `const K key` et `operator=` supprimé).
  - Paramètres-template « pointeurs de membres » (`SortList`) = trait d'accès
    (`SortListAccess`) implémenté par un type marqueur ; listes intrusives en pointeurs
    bruts comme le C++ (`unsafe`).
- Outils : `port.py symbols` trouve une unité de traduction pour un en-tête jamais inclus
  directement par un .cpp (parcours transitif des dépendants). `run.py --cpp-standalone`
  écrit la valeur des goldens en JSON compact (÷3 en taille ; métadonnées lisibles).
- Reste à faire hors de ce lot : `core__math__math_funcs` (12 Mo de goldens GDScript
  indentés : compacter `golden.gd` de la même façon avant de les commiter à nouveau).
- Prochaine étape : étape 3 du core (ROADMAP §3) — commencer par l'ADR sur
  `posmod(INT64_MIN, -1)` puis `core/math/math_funcs` ; `core/os/memory`,
  `core/templates/{safe_refcount, span, self_list, sort_array}`, `core/input/input_enums`,
  `core/os/{safe_binary_mutex, semaphore, thread_safe}`.

## 2026-12-08 — session initiale (suite 4) — `core_globals`, `error_macros`
- **verified** (12 unités au total) : `core/core_globals` (oracle autonome : valeurs initiales).
- **in_progress** (réservé, note dans `port/claims/`) : `core/error/error_macros` — 85/89
  symboles portés et prouvés : toutes les macros `ERR_*`/`CRASH_*`/`WARN_*`/`DEV_*`, la liste
  des handlers, `_err_print_error*`, `_err_print_index_error`, `_err_flush_stdout`,
  `GENERATE_TRAP`. Restent : branche `OS::get_singleton()->print_error` (marquée
  `@godot-stub`, sortie de repli utilisée en attendant `core/os/os`), `WARN_VERBOSE`,
  `PHYSICS_INTERPOLATION_*WARNING`, `_physics_interpolation_warning` (ObjectID, Node,
  ProjectSettings) → à terminer pendant le cycle core (ROADMAP §3, étape 4).
- Preuves d'error_macros : (1) oracle autonome qui redéfinit les fonctions d'erreur et
  enregistre ce que chaque macro leur passe (textes, editor_notify, type, index signés /
  non signés mélangés, valeur de retour) ; (2) **variante d'oracle** `…error_macros.dev.cpp`
  (`-DDEV_ENABLED`) : DEV_ASSERT/DEV_CHECK_ONCE et, via `fork()`, les appels faits avant
  le piège + le **signal** de fin (`CRASH_NOW`, `CRASH_BAD_INDEX`, `DEV_ASSERT`) ; (3) sortie
  stderr réelle du moteur (`stderr_errors.json`) pour le formatage de error_macros.cpp.
- Outils :
  - `run.py --cpp-standalone` compile aussi les variantes `<slug>.<variante>.cpp`, qui
    déclarent leurs options par `// oracle: defines -DNOM …` (champ `defines` du golden).
  - `run.py` : un script GDScript marqué `# oracle: capture-stderr` produit
    `stderr_errors.json` (lignes ERROR/WARNING/SHADER ERROR du moteur) et peut émettre des
    erreurs sans échouer.
  - `port.py` : `FIXME`, `XXX` et `@godot-stub` dans un **commentaire** comptent désormais
    comme marqueurs de travail inachevé (avant : ignorés dans les commentaires).
- Décisions : détail de mise en œuvre ajouté à ADR-0012 (syntaxe `expr => "texte C++"`,
  `function_str!`, conversions arithmétiques usuelles pour les index, `GENERATE_TRAP` =
  même instruction machine que `__builtin_trap`).
- Piège de test : la liste des handlers est globale au processus → enregistrer le handler
  de test une seule fois (`Once`), sinon les appels sont multipliés d'un test à l'autre.
- Prochaine étape : étape 3 du core — ADR `posmod(INT64_MIN, -1)`, `core/math/math_funcs`
  (compacter d'abord la sortie de `golden.gd`), `core/os/memory`,
  `core/os/{safe_binary_mutex, semaphore, thread_safe}`,
  `core/templates/{safe_refcount, self_list, sort_array, span}`, `core/input/input_enums`.

## 2026-12-08 — session initiale (suite 5) — `core/math/math_funcs` (en cours), ADR-0016/0017
- **in_progress** (réservé, note détaillée dans `port/claims/core__math__math_funcs.toml`) :
  `core/math/math_funcs` — 140/151 symboles portés (`rust/crates/gd-core/src/math/math_funcs.rs`)
  et prouvés par l'oracle autonome `port/oracle/standalone/core__math__math_funcs.cpp`
  (141 goldens : toutes les surcharges double/float/int8…int64/uint32/64, entrées
  déterministes splitmix64 + bassins de valeurs limites régénérés à l'identique côté Rust,
  golden = [nb de jetons, FNV-1a du flux complet, 400 premiers jetons]).
  **Reste, dans cet ordre** :
  1. vérifier les goldens GDScript listés dans `PENDING` du test
     `every_gdscript_golden_is_accounted_for` (puis vider la liste) ;
  2. porter les 45 `TEST_CASE` de `tests/core/math/test_math_funcs.h` (`// @godot-test:`) ;
  3. les 11 symboles RNG (`rand`, `seed`, `randomize`, `random`…, `default_rand`) avec
     `core/math/random_pcg` (dépend de `Vector`, `OS`, `vformat` → cycle core).
- Décisions :
  - surcharges `(double)`/`(float)` = UNE fonction générique sur `MathReal` (f32/f64) ;
    `MathReal::_c(v)` reproduit `(float)PI`, `2.0f`… ; `Math::abs` générique sur `MathAbs`
    (flottants + i8…i64) ; `is_equal_approx(a, b, tol)` → `is_equal_approx_tol`.
  - Fonctions transcendantes via FFI libm (`sin`, `asinh`…), jamais les implémentations Rust
    (`f64::asinh/acosh/atanh` ne sont PAS la libm) ; opérations exactes (sqrt, floor, fmod…)
    en Rust.
  - `_cpp_trunc_to_i32` : conversion flottant→int comme compilée (x86 : `INT32_MIN` hors
    bornes/NaN, mesuré ; ARM : saturation).
  - **ADR-0016** (arithmétique entière UB : bouclage ; `MIN / -1`, `MIN % -1` → résultat en
    complément à deux au lieu du SIGFPE C++). **ADR-0017** (signe/charge des NaN produits par
    l'arithmétique comparés par classe seulement : GCC compile `fmod` en x87 `fprem`, replie
    `-a+b` en `b-a` ; Godot canonicalise lui-même les NaN). Jeton `nan*` dans les goldens.
- Outils : goldens GDScript compactés (`golden.gd`, contenu identique vérifié, 12 → 6 Mo) ;
  `PORT_ORACLE_FULL=<dir>` fait écrire les flux complets par l'oracle math_funcs et le test
  Rust indique alors le premier jeton différent avec ses entrées (diagnostic, rien n'est commité).
- Piège : une commande Bash refusée annule TOUT son contenu (un `python3` d'édition placé
  dans la même commande qu'un `rm` refusé n'a pas été exécuté).
- Prochaine étape : finir `core/math/math_funcs` (points 1–2 ci-dessus), puis étape 3 du core :
  `core/os/memory`, `core/os/{safe_binary_mutex, semaphore, thread_safe}`,
  `core/templates/{safe_refcount, self_list, sort_array, span}`, `core/input/input_enums`.

## 2026-12-08 — session initiale (suite 6) — `math_funcs` : goldens GDScript vérifiés
- `core/math/math_funcs` (toujours **in_progress**, réservé) : les 47 goldens GDScript du
  moteur qui appellent directement `Math::` sont maintenant comparés au Rust (tests
  `gdscript_goldens_*`, NaN par classe selon ADR-0017) ; tous concordent. Les 7 autres
  (`floori`, `ceili`, `roundi`, `snappedi`, `signf`, `clampf`, `nearest_po2`) appartiennent
  à `core/variant/variant_utility` / `math_funcs_binary` (liste `OTHER_UNITS` du test
  `every_gdscript_golden_is_accounted_for`, qui échoue si un golden n'est pas couvert).
- **Décision de l'utilisateur pour le RNG : option A** — porter dès maintenant
  `core/math/random_pcg` sans ses dépendances lourdes (`thirdparty/misc/pcg` +
  `RandomPCG::{seed, rand, randf, randd, randfn, random}`), puis les 11 symboles RNG de
  `math_funcs` ; seuls `RandomPCG::randomize` (OS) et `rand_weighted` (Vector, vformat)
  attendront le cycle core (l'unité random_pcg restera alors in_progress pour ces deux-là).
- **Prochaine étape (session suivante, dans cet ordre)** :
  1. porter les 45 `TEST_CASE` de `tests/core/math/test_math_funcs.h` (`// @godot-test:`)
     par lots d'une dizaine, commit + push après chaque lot (crédit limité côté utilisateur) ;
  2. option A ci-dessus (réserver `core/math/random_pcg`, oracle autonome possible :
     `pcg.cpp` + `random_pcg.h` en ligne, sans OS) ;
  3. `port.py verify core/math/math_funcs` puis `release`.

## 2026-12-08 — session initiale (suite 7) — politique des bibliothèques tierces, briefing
- **ADR-0018** (décision de l'utilisateur, sur recommandation) : parité des bibliothèques
  tierces en trois niveaux — identité stricte pour tout ce qui est persisté, échangé ou
  observable par un script/la simulation ; équivalence à tolérance mesurée pour le rendu
  purement perceptuel ; FFI transitoire en attendant. Complète ADR-0007.
- Briefing (`port.py brief`, hook SessionStart) : injecte §1–2 de RULES.md, les notes de
  passation et la prochaine étape, en restant sous ~9 Ko (au-delà, la sortie d'un hook
  n'est pas injectée — seulement un aperçu de 2 Ko).
- **Prochaine étape (dans cet ordre)** — toujours la recopier en entier dans la dernière
  entrée du journal, c'est elle que le briefing injecte :
  1. porter les 45 `TEST_CASE` de `tests/core/math/test_math_funcs.h` (`// @godot-test:`)
     par lots d'une dizaine, commit + push après chaque lot ;
  2. option A : réserver `core/math/random_pcg`, porter `thirdparty/misc/pcg` +
     `RandomPCG::{seed, rand, randf, randd, randfn, random}` (oracle autonome sans OS), puis
     les 11 symboles RNG de `math_funcs` (`randomize`/`rand_weighted` attendent OS/Vector) ;
  3. `port.py verify core/math/math_funcs`, puis `release` ;
  4. suite de l'étape 3 du core : `core/os/memory`, `core/os/{safe_binary_mutex, semaphore,
     thread_safe}`, `core/templates/{safe_refcount, self_list, sort_array, span}`,
     `core/input/input_enums`.

## 2026-12-09 — session de revue — critique d'architecture externe (Gemini) vérifiée, aucun code modifié
- Contexte : l'utilisateur a demandé si une revue de Gemini était juste. Constats vérifiés
  dans le dépôt ou mesurés avec l'oracle (à réutiliser, ne pas re-dériver) :
  - **`port.py next` bloque le cycle core** : 5 des 150 unités `todo` du cycle sont prêtes.
    `ready_units` exige qu'une dépendance d'interface interne au cycle soit `ported` ; or
    `error_macros` (in_progress, attend `core/os/os`, étape 20) en bloque 22 dont
    `core/os/memory`, `math_funcs` en bloque 11 dont `core/math/random_pcg`, `ustring`
    (seulement `ttrc!`) en bloque 21. Compter « in_progress du même cycle » comme disponible
    débloquerait 12 unités : l'étape 3, `random_pcg`, `hashfuncs`, et à tort `vector3` et
    `ip_address` (`String` n'existe pas encore). 72/163 unités du cycle ont 153 dépendances
    d'implémentation vers une étape ultérieure. `claim` ne vérifie pas la disponibilité.
  - **Noyau objet trop tôt** : `next` propose `core/variant/variant_caster` et
    `core/object/method_bind_common` (cycle d'interface de 9 unités, ADR-0008) ; `class_db`
    est à l'étape 6, `variant/array` à l'étape 4 ; le pilote ADR-0008 est prévu avant l'étape 14.
  - **Variant** : `_mem` = max(sizeof(ObjData), 4·sizeof(real_t)) (`core/variant/variant.h:266`)
    → 24 octets en single, 40 en double ; aucun type ne passe d'inline au tas selon la
    précision (`Vector3` inline : `variant.cpp:2431`) ; `Color` est en `float` (16 octets
    dans les deux). ADR-0008 ne mentionne que 24 octets.
  - **Packed arrays** (mesuré, oracle 4.8) : `var b = a; b[0] = 99` modifie `a`, de même via
    un argument de fonction ou une lecture de Dictionary (doc : « always passed by
    reference ») ; seules les propriétés/méthodes natives renvoient une copie.
  - **zlib** : Godot embarque zlib 1.3.2 (madler) ; zlib-rs suit zlib-ng, dont les flux
    compressés diffèrent de zlib → la note de `port/thirdparty.toml` « vise la sortie
    identique » est probablement fausse (à mesurer).
  - **ADR-0018** : « toute valeur lisible par un script = niveau 1 » vide presque le niveau 2
    (`Image.load_jpg_from_buffer`/`load_svg_from_string` + `get_pixel`,
    `TextServer.font_get_texture_image`).
  - **`port.py symbols`** : une seule configuration (linuxbsd editor single) ; les fonctions
    des branches `#if` inactives manquent à la checklist (ex. `Thread` sans threads,
    `core/os/thread.h:148`) ; 202 unités platform/drivers (≈ 94 k LOC) n'ont pas d'unité de
    traduction propre dans `compile_commands.json`. Macros (toutes branches) et templates
    (définitions) sont couverts. Build oracle `precision=double` toujours à faire.
  - **Tests Rust** : un binaire de test par unité (`tests/<slug>.rs`), chacun lié à toute la
    crate : à regrouper par crate avant que leur nombre explose.
  - Déjà couvert (la revue l'ignorait) : ADR-0015, ADR-0018, syntaxe `expr => "texte C++"`
    (ADR-0012), module `cpp_modules` dans l'oracle précompilé, options exactes de
    `compile_commands.json` pour l'oracle autonome (`run.py`, `engine_flags`), tri de `next`
    par couche, pre-commit limité à `cargo fmt --check` (+ `port.py status/check`).
- À décider par l'utilisateur (rien n'est appliqué) : ADR sur les dépendances aval dans un
  cycle + règle de `ready_units` ; pilote ADR-0008 avancé et noyau objet retenu dans `next` ;
  build oracle double + ADR de layout (`#[repr(C)]`, tailles/offsets prouvés en single et
  double) avant l'étape 5 ; ADR mémoire (`OS.get_static_memory_usage`,
  `Performance.MEMORY_STATIC` lisibles par script) avant `core/os/memory` ; ADR précisant
  les niveaux 1/2 ; extraction de symboles multi-configuration ; regroupement des tests ;
  oracle lié à un moteur `library_type=static_library`.
- **Prochaine étape (dans cet ordre)** — toujours la recopier en entier dans la dernière
  entrée du journal, c'est elle que le briefing injecte :
  1. porter les 45 `TEST_CASE` de `tests/core/math/test_math_funcs.h` (`// @godot-test:`)
     par lots d'une dizaine, commit + push après chaque lot ;
  2. option A : réserver `core/math/random_pcg`, porter `thirdparty/misc/pcg` +
     `RandomPCG::{seed, rand, randf, randd, randfn, random}` (oracle autonome sans OS), puis
     les 11 symboles RNG de `math_funcs` (`randomize`/`rand_weighted` attendent OS/Vector) ;
  3. `port.py verify core/math/math_funcs`, puis `release` ;
  4. suite de l'étape 3 du core : `core/os/memory`, `core/os/{safe_binary_mutex, semaphore,
     thread_safe}`, `core/templates/{safe_refcount, self_list, sort_array, span}`,
     `core/input/input_enums`.
  Note : `random_pcg` (point 2) et la plupart des unités du point 4 apparaissent « non
  prêtes » dans `port.py next` (blocage par `math_funcs`/`error_macros` in_progress, entrée
  du 2026-12-09) ; le plan les prévoit quand même : raison écrite ici (skill `port-unit` §1).

## 2026-12-09 — session de revue (suite) — ADR-0019 : unités « en attente » dans un cycle
- Fait (décision de l'utilisateur : « Commence » sur le point 1 de la revue) :
  **ADR-0019** + `port.py` : marqueur `// @godot-wait: <id> -- <unité>[, …] [: raison]` et
  `// @godot-stub: <unité>[, …] -- <explication>` ; qualificatif calculé « en attente »
  (tout ce qui manque attend des unités du même cycle pas encore portées) ; dans un cycle,
  une dépendance d'en-tête en attente compte comme disponible pour `next` ; attente levée
  → « à reprendre » (en tête de `next`, colonne de `STATUS.md`, avertissement de `check`) ;
  `check` refuse les attentes invalides (mal formée, id inconnu ou déjà porté, doublon,
  unité inconnue, elle-même, hors cycle). `coverage` montre ce qui attend quoi.
  Docs : RULES §3–4, ROADMAP §2, skills `port-unit` §1/§4/§7, `port-review` §9,
  `port-status`, index des ADR.
- Tests (copie isolée, rien de commité) : sans marqueur, `next` est inchangé (480 prêtes) ;
  `error_macros` annotée → 488 prêtes, cycle core 5 → 13 (toute l'étape 3) ; plus les
  tests de `math_funcs` faits et ses 11 symboles RNG en attente de `core/math/random_pcg`
  → 490, `random_pcg` et `hashfuncs` prêtes ; scénarios d'erreur tous refusés ; attente
  levée → « à reprendre » et dépendants de nouveau bloqués.
- **Non appliqué aux unités réservées** par `session_015bucxhHys7vCaDk1x4kkQi` (inactive,
  RULES §7 : accord de l'utilisateur requis). Annotations validées pour `error_macros` :
  `#define WARN_VERBOSE` -- `core/string/print_string` ;
  `_physics_interpolation_warning(const char *, const char *, int, ObjectID, const char *)`
  -- `core/os/os, core/config/project_settings, core/object/object_id, core/object/object,
  core/string/ustring` (partie Node : point d'extension ADR-0004) ;
  `#define PHYSICS_INTERPOLATION_WARNING` et `#define PHYSICS_INTERPOLATION_NODE_WARNING`
  -- mêmes unités que `_physics_interpolation_warning` ; stubs `error_macros.rs:235`
  → `core/os/os, core/object/script_language`, `:266` → `core/os/os`.
- Reste de la revue (non commencé) : retenir le noyau objet dans `next` (`variant_caster`,
  `method_bind_common` y figurent encore) en attendant le pilote ADR-0008, etc.
- **Prochaine étape (dans cet ordre)** — toujours la recopier en entier dans la dernière
  entrée du journal, c'est elle que le briefing injecte :
  1. porter les 45 `TEST_CASE` de `tests/core/math/test_math_funcs.h` (`// @godot-test:`)
     par lots d'une dizaine, commit + push après chaque lot ;
  2. option A : réserver `core/math/random_pcg`, porter `thirdparty/misc/pcg` +
     `RandomPCG::{seed, rand, randf, randd, randfn, random}` (oracle autonome sans OS), puis
     les 11 symboles RNG de `math_funcs` (`randomize`/`rand_weighted` attendent OS/Vector) ;
  3. `port.py verify core/math/math_funcs`, puis `release` ;
  4. suite de l'étape 3 du core : `core/os/memory`, `core/os/{safe_binary_mutex, semaphore,
     thread_safe}`, `core/templates/{safe_refcount, self_list, sort_array, span}`,
     `core/input/input_enums`.
  Note (ADR-0019) : tant que `math_funcs` et `error_macros` ne déclarent pas leurs attentes,
  `random_pcg` (point 2) et l'étape 3 (point 4) restent « non prêtes » dans `next`. Après le
  point 1, déclarer `@godot-wait: <symbole> -- core/math/random_pcg` sur les 11 symboles RNG
  de `math_funcs` ; avant le point 4, poser les annotations d'`error_macros` listées dans
  l'entrée « ADR-0019 » du 2026-12-09.

## 2026-12-09 — session de revue (suite 2) — `error_macros` en attente (ADR-0019)
- Fait, **avec l'accord explicite de l'utilisateur** (réservation de
  `session_015bucxhHys7vCaDk1x4kkQi`, session inactive, RULES §7) : `core/error/error_macros`
  annotée selon l'ADR-0019 (commentaires seulement, aucun code modifié) — 4 `@godot-wait`
  (`WARN_VERBOSE` → `print_string` ; `_physics_interpolation_warning` et les deux macros
  `PHYSICS_INTERPOLATION_*` → `os`, `project_settings`, `object_id`, `object`, `ustring`)
  et les 2 stubs nomment ce qu'ils attendent (`os`, `script_language`). L'unité est
  « en attente » ; réservation libérée (ADR-0019 §5). `cargo fmt --check` OK, tests
  `core__error__error_macros` 10/10, `check` OK.
- Effet : 488 unités prêtes (480 avant) ; toute l'étape 3 du core est prête
  (`memory`, `safe_binary_mutex`, `semaphore`, `thread_safe`, `safe_refcount`,
  `self_list`, `sort_array`, `span`, `input_enums`).
- **Prochaine étape (dans cet ordre)** — toujours la recopier en entier dans la dernière
  entrée du journal, c'est elle que le briefing injecte :
  1. porter les 45 `TEST_CASE` de `tests/core/math/test_math_funcs.h` (`// @godot-test:`)
     par lots d'une dizaine, commit + push après chaque lot ;
  2. option A : réserver `core/math/random_pcg`, porter `thirdparty/misc/pcg` +
     `RandomPCG::{seed, rand, randf, randd, randfn, random}` (oracle autonome sans OS), puis
     les 11 symboles RNG de `math_funcs` (`randomize`/`rand_weighted` attendent OS/Vector) ;
  3. `port.py verify core/math/math_funcs`, puis `release` ;
  4. suite de l'étape 3 du core : `core/os/memory`, `core/os/{safe_binary_mutex, semaphore,
     thread_safe}`, `core/templates/{safe_refcount, self_list, sort_array, span}`,
     `core/input/input_enums`.
  Note (ADR-0019) : l'étape 3 (point 4) est prête. Pour le point 2, `random_pcg` reste
  « non prête » tant que `math_funcs` n'est pas en attente : après le point 1, déclarer
  `@godot-wait: <symbole> -- core/math/random_pcg` sur les 11 symboles RNG de `math_funcs`.

## 2026-12-09 — session de revue (suite 3) — ADR-0020 (statistiques mémoire), ADR-0021 (noyau objet retenu)
- Fait, à la demande de l'utilisateur (suite de la critique Gemini, points 2 et 3) :
  - **ADR-0020 — statistiques mémoire.** Mesuré à l'oracle (`--headless --script`) :
    usage au démarrage stable sur 3 lancements (45 670 155 octets) mais −7 104 octets avec
    1 thread au lieu de 4 ; `PackedByteArray.resize(1000000)` → +1 000 032, libération
    −1 000 032. Décision : API, disponibilité (0 sans `debug-features`, `u64::MAX` pour
    `get_mem_available`), ce qui est compté et l'écart exact de chaque appel direct à
    `Memory` sont identiques et prouvés ; la valeur absolue et l'écart d'une opération
    composite ne sont pas comparés ; invariants testés (`test_hash_set` et `test_os` portés
    tels quels, tests du compteur global seuls dans leur binaire de test). RULES §2 y renvoie.
  - **ADR-0021 + `port/gates.toml`** : barrière ADR-0008 sur 12 unités (le cycle
    d'interface de 9 unités, plus `variant/variant`, `object/ref_counted`,
    `variant/callable`). `next` ne propose plus `variant_caster` ni `method_bind_common`
    (affichées « retenues ») ; `claim` les refuse sauf `--override-gate` (pilote) ;
    STATUS.md et le briefing les listent ; `check` valide `gates.toml`. Testé : refus,
    `--override-gate`, 6 cas invalides, barrière ouverte, TOML illisible, code sur une unité
    retenue. ADR-0008 (Proposé) : statut précisé ; index, ROADMAP §3, RULES §4, skills
    `port-unit` et `port-status` mis à jour. `check` OK.
- Effet : 486 unités prêtes (488 avant, les 2 retenues en moins). Seul effet indirect avant
  l'étape 14 : `core/profiling/profiling` (en-têtes → `main/performance` → `Object`), qui
  attendait déjà le noyau objet.
- Reste de la critique (non demandé pour l'instant) : build oracle `precision=double` ; ADR
  de disposition mémoire / ABI (`repr(C)`), à faire avec le pilote ADR-0008 ; checklists de
  symboles multi-configurations (`#ifdef`) ; regroupement des tests.
- **Prochaine étape (dans cet ordre)** — toujours la recopier en entier dans la dernière
  entrée du journal, c'est elle que le briefing injecte :
  1. porter les 45 `TEST_CASE` de `tests/core/math/test_math_funcs.h` (`// @godot-test:`)
     par lots d'une dizaine, commit + push après chaque lot ;
  2. option A : réserver `core/math/random_pcg`, porter `thirdparty/misc/pcg` +
     `RandomPCG::{seed, rand, randf, randd, randfn, random}` (oracle autonome sans OS), puis
     les 11 symboles RNG de `math_funcs` (`randomize`/`rand_weighted` attendent OS/Vector) ;
  3. `port.py verify core/math/math_funcs`, puis `release` ;
  4. suite de l'étape 3 du core : `core/os/memory`, `core/os/{safe_binary_mutex, semaphore,
     thread_safe}`, `core/templates/{safe_refcount, self_list, sort_array, span}`,
     `core/input/input_enums`.
  Note (ADR-0019) : l'étape 3 (point 4) est prête. Pour le point 2, `random_pcg` reste
  « non prête » tant que `math_funcs` n'est pas en attente : après le point 1, déclarer
  `@godot-wait: <symbole> -- core/math/random_pcg` sur les 11 symboles RNG de `math_funcs`.
  Note (ADR-0020) : `core/os/memory` (point 4) suit l'ADR-0020 : oracle autonome pour les
  écarts exacts de l'API `Memory`, tests du compteur global dans un binaire de test dédié.
  Note (ADR-0021) : ne jamais réserver une unité retenue (noyau objet) avant le pilote ADR-0008.

## 2026-12-11 — session de revue (suite 4) — `core/templates/safe_refcount` vérifiée
- Ordre : `safe_refcount` passe avant `core/os/memory`, car `memory.cpp` utilise
  `SafeNumeric<uint64_t>` pour ses compteurs (ADR-0020). Réservations prises ensemble
  (`be8aa50c1`).
- core/templates/safe_refcount : verified — `SafeNumeric<T>`, `SafeFlag`, `SafeRefCount`,
  les deux macros `*_TYPE_PUN_GUARANTEES` ; 37/37 symboles, aucun `TEST_CASE` C++.
  - Oracle autonome `port/oracle/standalone/core__templates__safe_refcount{,.dev}.cpp`,
    18 goldens : chaque opération pour u8…i64/size_t aux bornes MIN/MAX, `float`/`double`
    (-0, NaN, inf, dénormaux ; bits exacts), une énumération, `SafeFlag`, `SafeRefCount`
    (débordements compris), tailles et alignements ; variante `DEV_ENABLED` :
    `_check_unref_safety` (mêmes enregistrements d'erreur, arrêt par SIGILL comme le C++,
    testé dans un processus enfant).
  - Disponibilité des méthodes par type identique au C++17 du moteur (`-std=gnu++17`) :
    entiers = tout ; flottants = constructeur, `set`, `get`, `exchange_if_greater`,
    `conditional_increment` ; énumérations = constructeur, `set`, `get`,
    `exchange_if_greater`. Arithmétique des résultats en `wrapping` (ADR-0016). Constructeur
    `const` (compteurs `static` de `memory`).
  - Tests vérifiés par mutation : 3 erreurs volontaires toutes détectées (dont `>` au lieu
    de `>=` dans `exchange_if_greater`, visible seulement avec 0.0 / -0.0).
  - Auto-relecture `port-review` : aucun écart de comportement ; 2 renforcements
    (`#[repr(transparent)]` sur `SafeRefCount` ; contrat `PartialOrd` documenté pour les
    énumérations, ordre par valeur comme le C++, vérifié). Une relecture par une autre
    session reste bienvenue.
  - fmt, clippy (défaut et `dev`), `cargo test` (défaut, `dev`, `double-precision`),
    `verify`, `check` OK ; réservation libérée.
- core/os/memory : réservée par cette session, portage en cours (voir la note de passation).
- **Prochaine étape (dans cet ordre)** — toujours la recopier en entier dans la dernière
  entrée du journal, c'est elle que le briefing injecte :
  1. porter les 45 `TEST_CASE` de `tests/core/math/test_math_funcs.h` (`// @godot-test:`)
     par lots d'une dizaine, commit + push après chaque lot ;
  2. option A : réserver `core/math/random_pcg`, porter `thirdparty/misc/pcg` +
     `RandomPCG::{seed, rand, randf, randd, randfn, random}` (oracle autonome sans OS), puis
     les 11 symboles RNG de `math_funcs` (`randomize`/`rand_weighted` attendent OS/Vector) ;
  3. `port.py verify core/math/math_funcs`, puis `release` ;
  4. suite de l'étape 3 du core : `core/os/memory` (en cours), puis
     `core/os/{safe_binary_mutex, semaphore, thread_safe}`,
     `core/templates/{self_list, sort_array, span}`, `core/input/input_enums`
     (`core/templates/safe_refcount` : faite).
  Note (ADR-0019) : l'étape 3 (point 4) est prête. Pour le point 2, `random_pcg` reste
  « non prête » tant que `math_funcs` n'est pas en attente : après le point 1, déclarer
  `@godot-wait: <symbole> -- core/math/random_pcg` sur les 11 symboles RNG de `math_funcs`.
  Note (ADR-0020) : `core/os/memory` (point 4) suit l'ADR-0020 : oracle autonome pour les
  écarts exacts de l'API `Memory`, tests du compteur global dans un binaire de test dédié.
  Note (ADR-0021) : ne jamais réserver une unité retenue (noyau objet) avant le pilote ADR-0008.

## 2026-12-11 — session de revue (suite 5) — `core/os/memory` portée, en attente de `profiling`
- core/os/memory : in_progress, **en attente** de `core/profiling/profiling` (ADR-0019) —
  56/56 symboles ; seul marqueur : `@godot-stub: core/profiling/profiling` sur
  `GodotProfileAlloc` / `GodotProfileFree`, vides dans la build sans profileur
  (profiling.h:237-266). Réservation libérée. `verify` refuse tant que le stub existe (voulu).
  - Oracle autonome : `memory.cpp` compilé tel quel dans le programme (erreurs
    enregistrées), 3 variantes (défaut avec `DEBUG_ENABLED`, `.release` avec
    `-UDEBUG_ENABLED`, `.dev` avec `-DDEV_ENABLED`), aides communes dans
    `core__os__memory_oracle.h`, 20 goldens. Mesuré : écart exact des compteurs pour chaque
    appel direct (ADR-0020 §1 ; chaque cas part d'une « marge 0 » entre usage et pic),
    en-têtes, échecs à 2^62 octets, `realloc` raté (compteurs et en-tête mis à jour avant
    l'échec, reproduit ; cas exécuté dans un processus enfant), décalage des blocs alignés
    selon l'adresse `malloc`, ordre allocation → constructeur et destructeur → libération,
    tableaux (dont `8 × 2^61` qui boucle à 0), placements, `_GlobalNil`, `DEV_ASSERT` (SIGILL).
  - Allocateur : `malloc`/`calloc`/`realloc`/`free` de la bibliothèque C par FFI (comme la
    libm de `math_funcs`) : mêmes échecs, même alignement, même `realloc(p, 0)`.
    `MAX_ALIGN` = `alignof(max_align_t)` de chaque cible, mesuré avec clang 18 et GCC 13
    (16 ou 8) ; une cible non mesurée ne compile pas.
  - Traits explicites (ADR-0014 §4) : `memnew_result` (spécialisation + surcharges de
    `postinitialize_handler` / `predelete_handler` ; le noyau objet l'implémentera,
    ADR-0008), `is_trivially_constructible`, `is_trivially_copyable` ; « trivialement
    destructible » = `!needs_drop`. Fonctions d'allocation `unsafe` (préconditions du C++).
  - **À relire** (comportements indéfinis du C++, documentés dans le code) : (1) une
    allocation de `memnew!` qui rend null → piège (le C++ construit à l'adresse 0 et
    plante) ; (2) `get_aligned_address(x, 0)` → panique (ADR-0016 §3, jamais atteint) ;
    (3) type plus aligné que `MAX_ALIGN` dans `memnew!` → refusé à la compilation (le C++
    n'a pas de surcharge `align_val_t`).
  - 20 tests (tous les goldens), sérialisés dans leur binaire (ADR-0020 §3), vérifiés par
    5 mutations (dont l'ordre allocation/constructeur) ; fmt, clippy et tests en défaut,
    `dev`, sans `debug-features` et `double-precision` : OK.
  - Reprise : quand `core/profiling/profiling` sera portée, appeler ses macros portées à la
    place des deux fonctions vides, retirer le `@godot-stub`, puis `verify`.
  - Constat (ouvert) : le scan ne voit les dépendances de `profiling` (string_name,
    paged_allocator, main/performance) que par les branches `#ifdef` Tracy/Perfetto
    (checklists mono-configuration, point ouvert de la critique Gemini).
- **Prochaine étape (dans cet ordre)** — toujours la recopier en entier dans la dernière
  entrée du journal, c'est elle que le briefing injecte :
  1. porter les 45 `TEST_CASE` de `tests/core/math/test_math_funcs.h` (`// @godot-test:`)
     par lots d'une dizaine, commit + push après chaque lot ;
  2. option A : réserver `core/math/random_pcg`, porter `thirdparty/misc/pcg` +
     `RandomPCG::{seed, rand, randf, randd, randfn, random}` (oracle autonome sans OS), puis
     les 11 symboles RNG de `math_funcs` (`randomize`/`rand_weighted` attendent OS/Vector) ;
  3. `port.py verify core/math/math_funcs`, puis `release` ;
  4. suite de l'étape 3 du core : `core/os/{safe_binary_mutex, semaphore, thread_safe}`,
     `core/templates/{self_list, sort_array, span}`, `core/input/input_enums`
     (`core/templates/safe_refcount` : faite ; `core/os/memory` : en attente de
     `core/profiling/profiling`).
  Note (ADR-0019) : l'étape 3 (point 4) est prête. Pour le point 2, `random_pcg` reste
  « non prête » tant que `math_funcs` n'est pas en attente : après le point 1, déclarer
  `@godot-wait: <symbole> -- core/math/random_pcg` sur les 11 symboles RNG de `math_funcs`.
  Note (ADR-0020) : les conteneurs portés allouent par le port de `Memory` (`memalloc`,
  `memnew!`, `memnew_arr!`…) partout où le C++ passe par `Memory`.
  Note (ADR-0021) : ne jamais réserver une unité retenue (noyau objet) avant le pilote ADR-0008.

## 2026-12-11 — session de revue (suite 6) — `math_funcs` repris : tests C++ et aléatoire ; `random_pcg`
- Reprise de `core/math/math_funcs` avec l'accord de l'utilisateur (l'autre session,
  `session_015bucxhHys7vCaDk1x4kkQi`, n'a plus de quota ; aucun travail non envoyé sur une
  autre branche). Réservation reprise (`--force`, `ebc6037df`) puis libérée.
- core/math/math_funcs : in_progress, **en attente** de `core/math/random_pcg` —
  - les 45 `TEST_CASE` de `tests/core/math/test_math_funcs.cpp` (le journal disait `.h`)
    sont portés en 5 lots commités (`cpp_doctest_*`, `// @godot-test:`), avec chaque CHECK
    et `static_assert`, les conversions C++ (`(T)x * Math::TAU` est un `double`, etc.) et
    `doctest::Approx` à l'identique (`gd_parity::doctest_approx` / `check_approx` : epsilon
    `FLT_EPSILON * 100`, échelle 1). Base confirmée sur l'oracle (83 tests `[Math]` C++
    au vert) ; 2 mutations de `math_funcs.rs` détectées ;
  - les symboles aléatoires sont portés (`default_rand` initialisé à la compilation et
    protégé par un verrou : mêmes valeurs en usage séquentiel, plus de course de données ;
    `rand_from_seed`, `seed`, `rand`, `randd`, `randf`, `randfn`, `random` / `random_f` /
    `random_i`) et prouvés par la variante d'oracle `core__math__math_funcs.rng.cpp`
    (3 goldens ; les 141 goldens existants régénérés à l'octet près). Seul
    `Math::randomize()` attend `random_pcg` (lui-même en attente de `core/os/os`).
- ADR-0022 : `thirdparty/misc/pcg` porté en Rust au niveau 1 (identité stricte), dans
  `gd-core/src/thirdparty/misc/pcg.rs`, rattaché à l'unité `random_pcg` ;
  `port/thirdparty.toml` (`misc` : stratégie `port`) et index des ADR mis à jour.
- core/math/random_pcg : in_progress, **en attente** de `core/os/os` (`randomize`) et de
  `core/templates/vector`, `core/variant/variant`, `core/string/ustring` (`rand_weighted`,
  qui prend un `Vector<float>` et formate ses erreurs avec `vformat`) — 22/24 symboles,
  `Vector` (déclaration anticipée) en `@godot-na` (ADR-0013). Oracle autonome :
  `random_pcg.cpp` et `pcg.cpp` compilés tels quels, `-ffunction-sections -Wl,--gc-sections`
  écarte `randomize` et `rand_weighted` (et donc OS, Vector, vformat) ; 14 goldens (les
  vecteurs de test officiels de PCG32 sont retrouvés). 15 tests ; ordre des deux tirages de
  `randd` mesuré (celui de gauche d'abord) ; `randfn(float)` mêle `float` et `double`
  comme le C++ ; 3 mutations détectées. Réservation libérée.
- fmt, clippy (défaut, `dev`, sans `debug-features`, `double-precision`) et tous les tests :
  OK. `check` OK.
- **Prochaine étape (dans cet ordre)** — toujours la recopier en entier dans la dernière
  entrée du journal, c'est elle que le briefing injecte :
  1. fin de l'étape 3 du core : `core/os/{safe_binary_mutex, semaphore, thread_safe}`,
     `core/templates/{self_list, sort_array, span}`, `core/input/input_enums` ;
  2. étape 4 : `core/os/{condition_variable, thread}`, `core/string/print_string`,
     `core/templates/{hashfuncs, list, rb_map, rb_set}`, `core/io/delta_encoding`,
     `core/variant/{array, variant_pools}` (`core/math/random_pcg` : en attente de
     `core/os/os`, `vector`, `variant`, `ustring`).
  Note (ADR-0019) : `core/os/memory`, `core/math/math_funcs`, `core/math/random_pcg` et
  `core/error/error_macros` sont en attente ; quand une unité attendue devient `ported`,
  `next` et `check` signalent la reprise : porter alors le symbole et retirer le marqueur.
  Note (ADR-0020) : les conteneurs portés allouent par le port de `Memory` (`memalloc`,
  `memnew!`, `memnew_arr!`…) partout où le C++ passe par `Memory`.
  Note (ADR-0021) : ne jamais réserver une unité retenue (noyau objet) avant le pilote ADR-0008.

## 2026-12-11 — session de revue (suite 7) — fin de l'étape 3 du core
- Réservations de l'étape 3 (`4aaaab937`) ; une unité à la fois, chacune libérée dès sa
  vérification :
  - core/input/input_enums : verified (`24771ec05`) — 8 énumérations / 97 énumérateurs,
    générés depuis l'en-tête, en types `#[repr(transparent)]` sur `i32` (une `enum class`
    C++ peut porter une valeur hors énumérateurs) ; `mouse_button_to_mask` avec le message
    d'erreur C++. 4 goldens, 4 tests.
  - core/templates/span : verified (`50195f983`) — 18 goldens (base, `DEV_ENABLED`, et
    `release` : le contrôle du pointeur nul du constructeur n'existe qu'avec
    `DEBUG_ENABLED`), 17 tests dont les 2 `TEST_CASE`. Erreurs de `operator[]` et du
    constructeur écrites à la main pour garder le nom de fonction C++ (ADR-0012).
  - core/templates/self_list : verified (`6b40a31ee`) — ADR-0005 : classe imbriquée
    `Outer::Inner` → `Outer_Inner`, mot-clé interdit → suffixe `_` (`self()` → `self_()`).
    5 goldens, 6 tests, 1 mutation détectée.
  - core/templates/sort_array : verified (`0525f7651`) — option `Validate` en paramètre
    const (défaut : `debug-features`), `ERR_BAD_COMPARE` exporté. 7 goldens, 17 tests dont
    les 10 `TEST_CASE` ; 1 mutation (suivi du pivot) détectée.
  - core/os/semaphore : verified (`c07d0ace6`) — `parking_lot` (ADR-0015) ; `post(n)`
    cesse de réveiller dès qu'aucun thread n'attend (mêmes effets ; 46 s → 0,05 s pour
    `UINT32_MAX`) ; l'avertissement `~Semaphore` (`DEBUG_ENABLED`) est testé par un point
    d'entrée de test caché (`_test_add_awaiter`), car en Rust sûr un thread en attente
    empêche la destruction. 5 goldens (avec et sans threads), 5 tests.
  - core/os/safe_binary_mutex : verified (`681a298f5`) — la donnée par thread de chaque
    `Tag` (en C++ un membre statique `thread_local` que chaque utilisateur définit) est
    déclarée par l'utilisateur et passée au constructeur (ADR-0014 §6, nouvelle) ;
    `MutexLock<SafeBinaryMutex<Tag>>` → `MutexLock_SafeBinaryMutex` (ADR-0005, nouvelle
    ligne) ; `_get_lock()` prend une fermeture. Le verrou par thread est un
    `MutexLock<'static, PlainMutex>` grâce à `MutexLock::new_deferred`
    (`std::unique_lock(m, defer_lock)`, complément de l'ADR-0015) : `core/os/mutex` a donc
    été modifié et **revérifié** (12 tests, dont 2 nouveaux). Oracle en 3 builds (base,
    `DEV_ENABLED`, sans threads), 12 goldens : compteur `uint32_t` qui fait le tour sans
    `DEV_ASSERT`, second objet du même `Tag` qui partage la donnée, thread qui se termine
    en tenant le mutex (libéré par le destructeur du `unique_lock`), pièges `DEV_ASSERT`
    (`unlock`, `~SafeBinaryMutex`, signal 4). 10 tests ; 3 mutations détectées.
  - core/os/thread_safe : verified (`0b36db603`) — `_thread_safe_class_!` (prend la
    définition de la structure et y ajoute le champ), `_thread_safe_method_!(self)`,
    `_thread_safe_lock_!(self)`, `_thread_safe_unlock_!(self)` (ajout à l'ADR-0014 §1) ;
    drapeau `thread_local`. Oracle avec et sans threads (`thread_safe.cpp` et `mutex.cpp`
    compilés tels quels), 4 goldens, 2 tests ; 2 mutations détectées.
- fmt, clippy `--all-targets` (défaut, `dev`, sans fonctionnalités, `threads` seul) et
  tous les tests du workspace : OK. `check` OK. 20 unités vérifiées.
- À relire par un humain : la donnée par `Tag` passée au constructeur (ADR-0014 §6), le
  point d'entrée de test de `Semaphore`, les nouveaux nommages (ADR-0005, ADR-0014 §1).
- **Prochaine étape (dans cet ordre)** — toujours la recopier en entier dans la dernière
  entrée du journal, c'est elle que le briefing injecte :
  1. étape 4 du core (prête) : `core/os/condition_variable` (attendre sur le
     `std::unique_lock` d'un `MutexLock<BinaryMutex>` comme sur celui d'un
     `SafeBinaryMutex` : un seul type, `MutexLock<PlainMutex>`, ADR-0015 ; conditions sur
     `parking_lot_core`), `core/os/thread`, `core/string/print_string`,
     `core/templates/{hashfuncs, list, rb_map, rb_set}`, `core/io/delta_encoding`,
     `core/variant/variant_pools` ;
  2. `core/variant/array` n'est pas encore prête (dépend de `vector`, `callable`,
     `dictionary`, `script_language`…) : la prendre quand `next` la propose ;
     `core/math/random_pcg` : en attente de `core/os/os`, `vector`, `variant`, `ustring`.
  Note (ADR-0019) : `core/os/memory`, `core/math/math_funcs`, `core/math/random_pcg` et
  `core/error/error_macros` sont en attente ; quand une unité attendue devient `ported`,
  `next` et `check` signalent la reprise : porter alors le symbole et retirer le marqueur.
  Note (ADR-0020) : les conteneurs portés allouent par le port de `Memory` (`memalloc`,
  `memnew!`, `memnew_arr!`…) partout où le C++ passe par `Memory`.
  Note (ADR-0021) : ne jamais réserver une unité retenue (noyau objet) avant le pilote ADR-0008.

## 2026-12-11 — session de revue (suite 8) — étape 4 du core : conditions, hachage, arbres rouge-noir, listes
- Réservations (`ae9d2c34a`) ; une unité à la fois, chacune libérée dès sa vérification :
  - core/os/condition_variable : verified (`2996a5474`) — sur `parking_lot_core`
    (dépendance directe ajoutée) avec les mutex de `core/os/mutex` : le thread est mis en
    file **avant** de libérer son mutex, comme `pthread_cond_wait` (pas de notification
    perdue ni de réveil parasite ; mesuré : `notify_one` avec deux threads en attente en
    réveille un seul). `wait` / `wait_safe_binary_mutex` (suffixe ADR-0005) attendent sur le
    même modèle de `std::unique_lock`. Attendre sans tenir le mutex : panique, vérifiée avant
    la mise en file (complément de l'ADR-0015) ; `MutexImpl::std_mutex()` (`pub(crate)`)
    ajouté pour cela, donc `core/os/mutex` **revérifié**. Oracle avec et sans threads,
    6 goldens stables sur plusieurs exécutions ; 2 mutations détectées.
  - core/templates/hashfuncs : verified (`c7ae778c1`) — djb2, Thomas Wang, murmur3 (32/64
    bits, flottants avec ±0 et NaN normalisés, tampons), fmix32, rotl32, table de nombres
    premiers et `fastmod` (= `%` partout, mesuré). `HashMapHasherDefault` /
    `HashMapComparatorDefault` : traits implémentés par type, et des macros pour les
    spécialisations partielles C++ (énumérations, types avec `hash()` / `is_same()`, `==`)
    — ajout à l'ADR-0014 §4. Une clé chaîne C est un `&CStr` (hachée par contenu, comparée
    par adresse comme le C++). Oracle simple et double précision, 22 goldens ; 3 mutations.
  - core/templates/rb_set : verified (`3f6cc1de5`) et core/templates/rb_map : verified
    (`6e3ed7526`) — sentinelle `_GlobalNil` partagée lue par le préfixe `#[repr(C)]` commun,
    jamais écrite (pas de course entre arbres de threads différents) ; résultats
    `Option<&Element>` sûrs, itérateurs à pointeurs ; les deux `operator[]` de `RBMap` sont
    `index` (CRASH_COND nommé `operator[]`) et `index_mut` (insère une valeur par défaut),
    pas `Index`/`IndexMut`. Oracles compilés avec `-fno-access-control` : la **forme exacte
    de l'arbre** (couleurs, rotations) est comparée sur 300 opérations ; 9 + 12 goldens ;
    3 + 3 mutations détectées. ADR-0011 : une macro qu'aucune build ne définit
    (`GLOBALNIL_DISABLED`) n'est pas une option de build : branches non portées.
  - core/templates/list : verified (`dceda9a88`) — bloc `_Data` reproduit avec son cycle de
    vie C++ (libéré par `List::erase` du dernier élément, gardé par `Element::erase` et
    `transfer_to_back`, **perdu** par une affectation par déplacement et par `~List` quand la
    taille est fausse : comptes d'allocations identiques, mesurés avec un allocateur
    compteur). API non-`const` à pointeurs bruts (le code C++ garde ses `Element *`). Les
    28 `TEST_CASE` de `tests/core/templates/test_list.cpp` sont portés ; `String`/`Variant`
    non portés y sont remplacés par `String` de Rust et une petite énumération (le type des
    éléments n'est pas testé, comme `Vec<i32>` pour `sort_array`). 12 goldens ;
    3 mutations détectées.
- fmt, clippy `--all-targets` (défaut, `dev`, sans fonctionnalités, `threads` seul,
  `double-precision`) et tous les tests (336, et 307 sans threads) : OK. `check` OK.
  25 unités vérifiées.
- À relire par un humain : le remplacement des types d'éléments dans les tests de `List` ;
  les points d'accès de test (`_test_shape`, `_set_color` publics cachés) des arbres ;
  `MutexImpl::std_mutex()` ; la règle ADR-0011 sur les branches jamais définies.
- **Prochaine étape (dans cet ordre)** — toujours la recopier en entier dans la dernière
  entrée du journal, c'est elle que le briefing injecte :
  1. fin de l'étape 4 : `core/os/thread` (ses appels à `ScriptServer` attendent
     `core/object/script_language`), `core/string/print_string` (attend `core/os/os`),
     `core/io/delta_encoding` (attend `core/templates/vector`, `core/variant/variant`),
     `core/variant/variant_pools` (attend `core/math/{aabb, projection, transform_2d,
     transform_3d}`, `core/templates/paged_allocator`) : déclarer `@godot-wait` (ADR-0019)
     sur les seuls symboles qui en dépendent, ou porter d'abord ces dépendances si elles
     sont prêtes ;
  2. maintenant prêtes, avec des tests C++ : `core/math/{vector2i, vector3i, vector4i,
     vector2, vector4, color}`, `core/templates/rid`, `core/object/object_id` ;
     `core/variant/array` n'est pas encore prête (dépend de `vector`, `callable`,
     `dictionary`, `script_language`…).
  Note (ADR-0019) : `core/os/memory`, `core/math/math_funcs`, `core/math/random_pcg` et
  `core/error/error_macros` sont en attente ; quand une unité attendue devient `ported`,
  `next` et `check` signalent la reprise : porter alors le symbole et retirer le marqueur.
  Note (ADR-0020) : les conteneurs portés allouent par le port de `Memory` (`memalloc`,
  `memnew!`, `memnew_arr!`…) partout où le C++ passe par `Memory`.
  Note (ADR-0021) : ne jamais réserver une unité retenue (noyau objet) avant le pilote ADR-0008.

## 2026-12-12 — session de revue (suite 9) — petites unités du core ; attribution des tests par cas
- Outil (`3f99024ae`) : `port/test_map.toml` accepte une section `[cases]`
  (`"<fichier>::<TEST_CASE>" = [unités]`) pour un fichier de tests qui teste plusieurs
  unités ; `cpp_test_cases_for` en tient compte. Premier usage : le cas
  `[RID_Owner] Thread safety` de `tests/core/templates/test_rid.cpp` appartient à
  `core/templates/rid_owner`, plus à `rid` (RULES §7 : correction de la cartographie).
- Générateurs de code commités dans `port/tools/gen/` (README) : extraction des tables de
  `ucaps.h`, `alt_codes.h`, `locales.h`, et génération conjointe de l'oracle et du test Rust
  de `pass_func`. Leur sortie, commitée, se reproduit à l'identique (après `cargo fmt`).
- Vérifiées (une réservation par lot, libérée dès la vérification) :
  - `core/object/object_id`, `core/templates/rid` (`ab8c97055`) — identifiants `u64`,
    opérateurs C++ (`PartialEq`, ordre total), conversions explicites (`From`,
    `from_u64`/`from_i64`, `assign_u64`/`assign_i64`), `hash()` et implémentations pour les
    conteneurs de hachage (ADR-0014 §4) ; les 5 `TEST_CASE` `[RID]` portés ; les attentes
    d'`error_macros` ne citent plus `object_id`.
  - `core/os/process_id`, `core/templates/iterable`, `core/os/time_enums`,
    `core/variant/variant_deep_duplicate`, `core/string/alt_codes`, `core/string/ucaps`
    (`42f9bcb52`) — énumérations C en types enveloppes sur le type sous-jacent **mesuré**
    (`Month` : `unsigned int`, `Weekday` : `uint8_t`, `ResourceDeepDuplicateMode` :
    `unsigned int`) ; tables comparées entrée par entrée, et `_find_upper`/`_find_lower`
    pour chaque point de code changé sous 0x20000.
  - `core/string/locales`, `core/templates/pass_func` (`c592a4226`) — tables de locales
    (sentinelles `nullptr` gardées en `None`, chaînes `char32_t` en tranches de points de
    code) ; les 32 macros `PASS*` (`PASSBASE` en premier argument, type de retour d'abord
    comme en C++), testées toutes.
  Le commit des générateurs a modifié la documentation de `ucaps`/`alt_codes` : leurs
  preuves, périmées, ont été refaites (une preuve suit le code, même un commentaire).
- fmt, clippy `--all-targets` (5 configurations) et tous les tests (358 ; 329 sans
  threads) : OK. `check` OK. **35 unités vérifiées.**
- Ce qui reste dans le core sans dépendance non vérifiée : `core/templates/tuple` (tuples
  variadiques : décision à écrire, voir ci-dessous), `core/version` et
  `core/input/default_controller_mappings` (contenu **généré** par SCons : un `build.rs`
  selon l'ADR-0011), `core/extension/libgodot` (déclarations de l'API C). Tout le reste du
  core attend `core/string/ustring` (5 677 lignes, encore un simple fichier de départ) ou
  le noyau objet (ADR-0008).
- **Prochaine étape (dans cet ordre)** — toujours la recopier en entier dans la dernière
  entrée du journal, c'est elle que le briefing injecte :
  1. `core/templates/tuple` : écrire d'abord la décision (ajout à l'ADR-0014 : `Tuple<...>`
     → tuples natifs de Rust, `TupleGet`/`tuple_get` → trait `TupleGet<I>` implémenté par
     macro jusqu'à une arité fixée, `is_zero_constructible` par élément), puis porter ;
  2. `core/version` et `core/input/default_controller_mappings` : générateur `build.rs`
     qui produit le même contenu que SCons (`version.py`, `build_name`, empreinte git ;
     base de manettes SDL), comparé à la build oracle (ADR-0011) ;
  3. fin de l'étape 4 avec `@godot-wait` : `core/os/thread`, `core/string/print_string`,
     `core/io/delta_encoding`, `core/variant/variant_pools` ; puis les types mathématiques
     (`core/math/{vector2i, vector2, vector3i, vector4i, vector4, color}`), dont seuls les
     `operator String()` (et les tests qui les utilisent) attendent `core/string/ustring` ;
  4. ensuite, décider avec l'utilisateur de l'attaque de `core/string/ustring`.
  Note (ADR-0019) : `core/os/memory`, `core/math/math_funcs`, `core/math/random_pcg` et
  `core/error/error_macros` sont en attente ; quand une unité attendue devient `ported`,
  `next` et `check` signalent la reprise : porter alors le symbole et retirer le marqueur.
  Note (ADR-0020) : les conteneurs portés allouent par le port de `Memory` (`memalloc`,
  `memnew!`, `memnew_arr!`…) partout où le C++ passe par `Memory`.
  Note (ADR-0021) : ne jamais réserver une unité retenue (noyau objet) avant le pilote ADR-0008.

## 2026-12-12 — session de revue (suite 10) — `tuple`
- `core/templates/tuple` : verified (`6474caf17`) — décision ajoutée à l'ADR-0014 §4 :
  `Tuple<Types...>` → tuple natif de Rust ; `TupleGet<I>` / `tuple_get` / `tuple_get_mut`
  et `is_zero_constructible` par macro jusqu'à 16 éléments (le moteur va jusqu'à 15). Mesuré
  avec l'oracle : la surcharge `const` de `tuple_get` ne compile pas en C++ dès qu'on
  l'instancie (le moteur ne l'utilise pas) ; la version Rust fonctionne, ce qu'aucun
  programme C++ ne peut observer (documenté dans le code). 1 golden ; 1 mutation détectée.
- `check` OK. **36 unités vérifiées.**
- **Prochaine étape (dans cet ordre)** — toujours la recopier en entier dans la dernière
  entrée du journal, c'est elle que le briefing injecte :
  1. `core/version` et `core/input/default_controller_mappings` : générateur `build.rs`
     qui produit le même contenu que SCons (`version.py`, `build_name`, empreinte git ;
     base de manettes SDL), comparé à la build oracle (ADR-0011) ;
  2. fin de l'étape 4 avec `@godot-wait` : `core/os/thread`, `core/string/print_string`,
     `core/io/delta_encoding`, `core/variant/variant_pools` ; puis les types mathématiques
     (`core/math/{vector2i, vector2, vector3i, vector4i, vector4, color}`), dont seuls les
     `operator String()` (et les tests qui les utilisent) attendent `core/string/ustring` ;
  3. ensuite, décider avec l'utilisateur de l'attaque de `core/string/ustring` (5 677 lignes,
     encore un simple fichier de départ), qui débloque presque tout le reste du core.
  Note (ADR-0019) : `core/os/memory`, `core/math/math_funcs`, `core/math/random_pcg` et
  `core/error/error_macros` sont en attente ; quand une unité attendue devient `ported`,
  `next` et `check` signalent la reprise : porter alors le symbole et retirer le marqueur.
  Note (ADR-0020) : les conteneurs portés allouent par le port de `Memory` (`memalloc`,
  `memnew!`, `memnew_arr!`…) partout où le C++ passe par `Memory`.
  Note (ADR-0021) : ne jamais réserver une unité retenue (noyau objet) avant le pilote ADR-0008.

## 2026-12-12 — session de revue (suite 11) — dépôt officiel ; `vector2` / `vector2i`
- **Dépôt officiel** (demande de l'utilisateur). Notre référence `3977c58c2` (4.8-rc) est un
  ancêtre du `master` officiel. Nouvel outil `port.py impact <rev>` (`59a75a700f`) : unités
  touchées entre la référence et une révision, par statut. Mesures (revérifiées le
  2026-12-12) :
  - tag officiel **`4.8-stable`** = `6b1d992` (2026-12-10) : 10 PR, 21 fichiers, aucun dans
    `core/`, aucune unité portée touchée ; `version.py` passe à `status = "stable"` ;
  - `master` (`f2547cf`, 2026-12-11) : 4.9-dev, 103 fusions, 211 fichiers. Aucune unité
    vérifiée ou en cours touchée. 10 unités `todo` du core touchées (`aabb` gagne
    `distance_to`, `array`, `dictionary`, `image`…), nouveau `core/variant/type_helpers`,
    tiers `enet`, `r128` 1.6.3, `xatlas` ;
  - **ADR-0023 (Proposé)** : passer la référence au tag `4.8-stable`, ne pas suivre `master`.
    Elle attend la décision de l'utilisateur.
- `core/math/vector2i` et `core/math/vector2` sont portées (`b82e205a8`), **en attente** de
  `core/string/ustring` (ADR-0019), réservations libérées :
  - attendent : les deux `operator String()` ; pour `Vector2`, aussi `slide` / `reflect` /
    `bounce`, dont le message `MATH_CHECKS` affiche la normale avec `operator String()` ;
    et les TEST_CASE `[Vector2] Operators` et `[Vector2] Plane methods`, dont les autres
    vérifications tournent déjà dans deux tests non marqués ;
  - 19 des 21 TEST_CASE C++ portés. Flottants bit à bit en simple et double précision ;
    `+ - *` entiers qui bouclent (ADR-0016). Les conversions flottant → `int32_t`
    (`operator Vector2i`, `snapped`, `float * Vector2i`) donnent la valeur mesurée sur la
    build de référence ;
  - piège Rust : une méthode inhérente `min(&self)` est masquée par `Ord::min(self)`, car
    la recherche de méthode essaie d'abord l'appel par valeur (bug trouvé par l'oracle). Les
    méthodes non mutantes des types `Copy` prennent donc `self` par valeur ;
  - oracles autonomes en 5 variantes : simple, double, release (sans `DEBUG_ENABLED` :
    `normalize` n'avertit pas), release_double, dev (`DEV_ASSERT` d'`operator[]`, vérifié
    dans un processus fils). 166 + 49 goldens ; 4 mutations détectées.
- **Outil partagé** pour les oracles à longs flux de sortie :
  `port/oracle/standalone/port_oracle_stream.h` et `gd_parity::stream` (générateur
  splitmix64, réserves de valeurs limites, n-uplets croisés, jetons hachés), à réutiliser
  pour les autres types mathématiques.
- **ADR-0024 (Proposé)** : un accès hors bornes que le C++ ne vérifie pas (UB) devient une
  panique Rust. La vérification C++ (`DEV_ASSERT`…) est d'abord reproduite à l'identique.
  L'ADR couvre aussi ce que `span` faisait déjà. Elle attend la décision de l'utilisateur.
- Tests : 398 (défaut), 398 (double), 368 (sans fonctionnalités par défaut), 395 (`dev`),
  0 échec. Clippy propre dans 5 configurations, `check` OK. **36 unités vérifiées** (les
  deux nouvelles sont en attente).
- **Prochaine étape (dans cet ordre)** — toujours la recopier en entier dans la dernière
  entrée du journal, c'est elle que le briefing injecte :
  1. décision de l'utilisateur sur l'ADR-0023 (référence `4.8-stable`) et l'ADR-0024. Si
     l'ADR-0023 est acceptée, l'exécuter d'abord : fusion de `6b1d992`, `reference.toml`,
     `port.py scan`, oracle reconstruit, goldens régénérés (valeurs identiques, seule la
     métadonnée `engine` change), re-vérification de toutes les unités. Puis porter
     `core/version` (générateur `build.rs`, ADR-0011) et
     `core/input/default_controller_mappings` ;
  2. suite de l'étape 4 avec `@godot-wait` : `core/os/thread`, `core/string/print_string`,
     `core/io/delta_encoding`, `core/variant/variant_pools`. Puis les types mathématiques
     `core/math/{vector3i, vector4i, vector4, color}` sur le modèle de `vector2`
     (`port_oracle_stream.h` / `gd_parity::stream`, `self` par valeur) ;
  3. ensuite, décider avec l'utilisateur de l'attaque de `core/string/ustring` (5 677 lignes,
     encore un simple fichier de départ), qui débloque presque tout le reste du core.
  Note (ADR-0019) : `core/os/memory`, `core/math/math_funcs`, `core/math/random_pcg`,
  `core/error/error_macros`, `core/math/vector2` et `core/math/vector2i` sont en attente.
  Quand une unité attendue devient `ported`, `next` et `check` signalent la reprise :
  porter alors le symbole et retirer le marqueur.
  Note (ADR-0020) : les conteneurs portés allouent par le port de `Memory` (`memalloc`,
  `memnew!`, `memnew_arr!`…) partout où le C++ passe par `Memory`.
  Note (ADR-0021) : ne jamais réserver une unité retenue (noyau objet) avant le pilote ADR-0008.

## 2026-12-12 — session de revue (suite 12) — référence `4.8-stable` ; chemin vers `ustring`
- **Décision de l'utilisateur** (message relayé, 2026-12-12) : ADR-0023 et ADR-0024 acceptées ;
  continuer le portage en privilégiant les dépendances qui débloquent le plus, notamment
  `core/string/ustring`.
- **ADR-0023 exécutée** :
  - fusion du tag officiel `4.8-stable` (`efe48fc99`, 21 fichiers hors core) et
    `reference.toml` → `6b1d9928d` ;
  - `port.py scan` (seuls des comptes de lignes changent) ;
  - oracle reconstruit (25 min) puis réemballé (`4.8.stable.custom_build.9fbd3603c`).
    Piège : au redémarrage de session, le hook `prebuilt.py install` a remplacé le binaire
    neuf par l'ancien (empreinte différente du manifeste). Il a fallu le relier (50 s), puis
    **`prebuilt.py pack` aussitôt après une reconstruction** ;
  - 698 goldens régénérés : 0 valeur changée, seule la métadonnée `engine` passe de `4.8.rc`
    à `4.8.stable` ;
  - listes de symboles régénérées (mêmes identifiants) ; 36 unités re-vérifiées (257 tests,
    0 échec) ; `473b6f1c9`.
- **ADR-0024** : la divergence est documentée à chaque site (accès C++, sa vérification, la
  panique Rust), avec un test qui affirme le message de la panique. Sites : `vector2`,
  `vector2i`, `span`, `sort_array` (insertion non gardée avec un comparateur invalide) et
  `hashfuncs` (tampon de plus de `INT_MAX` octets).
- `core/string/print_string` **en attente** (`70caf1435`) : tout prend une `String`. Chaque
  symbole attend les unités qu'appelle son C++ (`ustring`, `os`, `variant`, `color`).
  `is_printing` est porté ; `_print_func` est déclaré mais défini et utilisé nulle part
  (n/a, ADR-0013 §2). Cela débloque `cowdata`.
- `core/templates/cowdata` **porté, en attente** (`d54d3bbac`) :
  - seuls `reserve` / `reserve_exact` attendent (`WARN_VERBOSE` → `is_print_verbose_enabled()`
    → `OS::is_stdout_verbose()`) ;
  - oracle : 3 000 opérations aléatoires sur 4 poignées qui partagent leurs tampons, 600 avec
    un élément qui journalise son cycle de vie, script fixe, messages d'erreur, pièges
    `CRASH_BAD_INDEX` ; 9 tests ; 5 mutations sur 6 détectées (la 6e est équivalente) ;
  - trouvé avec l'oracle : `CowData::refcount()` ne compile pas en C++ dès qu'on l'utilise,
    donc le moteur ne l'appelle jamais (documenté) ;
  - nouvelle feature `asan` (`use_asan=yes`, `BUILD_OPTIONS.md`) ;
  - **ADR-0025 (Proposé)** : les éléments que le C++ laisse non initialisés
    (`resize<false>`…) sont initialisés en Rust (zéro ou défaut). Elle attend la décision
    de l'utilisateur.
- Goulot repéré : `core/os/os` (étape 20) est attendu par `print_string`, `reserve`,
  `error_macros`, `random_pcg`… Tout ce qui appelle `reserve` (Vector, String) attendra OS.
- Tests : 412 (défaut), 412 (double), 382 (sans fonctionnalités par défaut), 406 (`dev`),
  0 échec. Clippy propre dans 5 configurations, `check` OK. **36 unités vérifiées.**
- **Prochaine étape (dans cet ordre)** — toujours la recopier en entier dans la dernière
  entrée du journal, c'est elle que le briefing injecte :
  1. décision de l'utilisateur sur l'ADR-0025 (éléments non initialisés → initialisés en
     Rust) ;
  2. chemin vers `ustring` (décision de l'utilisateur) : `core/templates/vector` (prête :
     `cowdata` est en attente), puis `core/string/ustring`. Pour `ustring`, préparer un plan
     par familles de symboles : beaucoup attendront `os`, `variant`, `translation_server`…
     (ADR-0019). Après une reconstruction de l'oracle, toujours `prebuilt.py pack` tout de
     suite ;
  3. ensuite, la suite de l'étape 4 avec `@godot-wait` : `core/os/thread`,
     `core/io/delta_encoding`, `core/variant/variant_pools`, les types mathématiques
     `core/math/{vector3i, vector4i, vector4, color}` (modèle `vector2`), puis `core/version`
     (générateur `build.rs`, ADR-0011, sur la `version.py` de `4.8-stable`) et
     `core/input/default_controller_mappings`.
  Note (ADR-0019) : en attente : `core/os/memory`, `core/math/math_funcs`,
  `core/math/random_pcg`, `core/error/error_macros`, `core/math/vector2`,
  `core/math/vector2i`, `core/string/print_string`, `core/templates/cowdata`. Quand une
  unité attendue devient `ported`, `next` et `check` signalent la reprise : porter alors le
  symbole et retirer le marqueur.
  Note (ADR-0020) : les conteneurs portés allouent par le port de `Memory` (`memalloc`,
  `memnew!`, `memnew_arr!`…) partout où le C++ passe par `Memory`.
  Note (ADR-0021) : ne jamais réserver une unité retenue (noyau objet) avant le pilote ADR-0008.

## 2026-12-12 — session de revue (suite 13) — délégation ; `vector` ; correction de `sort_array` ; plan d'`ustring`
- **Délégation de l'utilisateur** (2026-12-12) : « fais ce qui sera le mieux et plus pro dans
  les choix, je te fais confiance tant que le final soit identique ou mieux que Godot C++ ».
  Notée dans `port/decisions/README.md` avec sa limite : une ADR technique conforme à RULES
  §2 peut être acceptée par la session ; comportement observable, portée et référence C++
  restent à l'utilisateur. **ADR-0025 acceptée** à ce titre.
- `core/templates/vector` **porté, en attente** (`b553d1540`) :
  - seuls `reserve` / `reserve_exact` attendent (OS, par `CowData::reserve`) ;
  - 21 TEST_CASE sur 23. En attente : « To byte array (variant call) » (Variant…) et « Sort
    custom » (String) ;
  - « Cyclic Reference » : en Rust, l'accès C++ par pointeur brut pendant la destruction
    serait un UB (alias du `&mut` du drop). L'élément tient donc un `Weak` : même
    vérification (le vecteur existe, n'expose plus son tableau) ;
  - `write` est un proxy qui tient le vecteur, les itérateurs sont des pointeurs comme en
    C++. `to_byte_array` est limité aux types `PlainBytes` (sans octets non initialisés) ;
  - oracle : messages, piège du proxy, tables exhaustives de `slice` / `find`, 4 000
    opérations aléatoires, script d'éléments suivis ; 29 tests, 4 mutations détectées.
- **Correction de `core/templates/sort_array`** (vérifiée, `23cc0d473`) :
  - trouvé par le script de `vector` : le tri ne faisait pas les mêmes copies, affectations
    et destructions que le C++ (le Rust déplaçait et écrivait `a[i] = a[j].clone()`) ;
  - maintenant `clone()` partout où le C++ passe un élément par valeur, `clone_from` partout
    où il affecte ;
  - nouveau cas d'oracle `lifecycle` (24 lignes identiques ; 2 mutations détectées) ;
    re-vérifiée.
  - Leçon pour les conteneurs : une affectation C++ se porte `clone_from`, un passage par
    valeur d'une lvalue `clone()`, et chaque oracle de conteneur garde un élément suivi.
- **Plan d'`ustring`** (réservée, 383 symboles : 274 méthodes de `String`, 35 fonctions,
  `CharStringT`, `CharProxy`, comparateurs ; 6 669 lignes) :
  - 218 fonctions sur 249 (≈3 750 lignes) ne dépendent d'aucune unité ultérieure.
  - 31 attendront :
    - `vformat` (Variant) dans les messages d'erreur des conversions Unicode (`utf8`,
      `utf16`, `ascii`, `append_*`), plus `hex_to_int`, `erase`, `format`, `sprintf`,
      `get_with_code_lines`, `print_unicode_error` ;
    - `crypto_core` (md5 / sha) ; `translation_server` (`TTR`, `RTR`…) ; `ip_address`,
      `color`, `os` (1 chacun) ;
  - `num_scientific` utilise le tiers `thirdparty/grisu2` (824 lignes, hors du cycle), à
    porter avant (ADR-0018). `num_real` n'en dépend pas.
  - Goulot : Variant dépend de `core/object/object`, retenue jusqu'à l'ADR-0008 (pilote du
    modèle objet). Tout ce qui attend Variant (dont `utf8()`) attendra cette décision.
- Tests : 442 (défaut), 442 (double), 412 (sans fonctionnalités par défaut), 436 (`dev`),
  0 échec. Clippy propre dans 5 configurations, `check` OK. **36 unités vérifiées.**
- **Prochaine étape (dans cet ordre)** — toujours la recopier en entier dans la dernière
  entrée du journal, c'est elle que le briefing injecte :
  1. `core/string/ustring` (réservée), par étapes, chacune avec oracle, tests, commit :
     a) ADR-0026 « `String` en Rust » (`CowData<char32_t>` terminé par `\0` comme en C++,
        nom `String` et `std::string::String` explicite, conversions depuis `&str`) ;
     b) base : constructeurs, taille, accès, comparaisons, concaténation, hachage,
        `CharStringT`, `CharProxy`, `StrRange` ;
     c) recherche et édition : `find*`, `begins_with`, `substr`, `replace*`, `split*`,
        `join`, `strip*`, `pad*`… ;
     d) nombres : `num*`, `to_int` / `to_float`, `itos` / `rtos`… ; porter
        `thirdparty/grisu2` pour `num_scientific` ;
     e) casse, chemins, échappements, similarité, comparateurs naturels ;
     les 31 fonctions dépendantes en `@godot-wait` ;
  2. proposer à l'utilisateur de lancer le pilote de l'ADR-0008 (modèle objet) : il retient
     Variant, donc `utf8()`, `vformat`, `format`, `sprintf`… ;
  3. ensuite : `core/os/thread`, `core/io/delta_encoding`, `core/variant/variant_pools`,
     `core/math/{vector3i, vector4i, vector4, color}`, `core/version`,
     `core/input/default_controller_mappings`.
  Note (ADR-0019) : en attente : `core/os/memory`, `core/math/math_funcs`,
  `core/math/random_pcg`, `core/error/error_macros`, `core/math/vector2`,
  `core/math/vector2i`, `core/string/print_string`, `core/templates/cowdata`,
  `core/templates/vector`. Quand une unité attendue devient `ported`, `next` et `check`
  signalent la reprise : porter alors le symbole et retirer le marqueur.
  Note (ADR-0020) : les conteneurs portés allouent par le port de `Memory` (`memalloc`,
  `memnew!`, `memnew_arr!`…) partout où le C++ passe par `Memory`.
  Note (ADR-0021) : ne jamais réserver une unité retenue (noyau objet) avant le pilote ADR-0008.

## 2026-12-12 — session de revue (suite 14) — `ustring` étape b : la base de `String`

- **ADR-0026 et ADR-0027** acceptées (délégation). Précisions ajoutées à l'ADR-0026 :
  - un paramètre pointeur que le C++ teste contre `nullptr` devient un `Option` ; un
    pointeur suivi d'une longueur devient une tranche ; `char` est `c_char` (signé sur x86) ;
  - `From<&str>` garde un U+FEFF initial (comme `U"..."`) ; `String::utf8()`, lui, le saute.
- **`core/string/ustring`, étape b (base)** (`5f53d7a38`) :
  - `String`, `CharStringT` (`CharString`, `Char16String`), `CharProxy` : constructeurs
    depuis une chaîne C Latin-1, taille et accès, comparaisons (avec `String`, `Span`,
    chaînes C `char` et `char32_t`), concaténation, hachage, `casecmp_to` /
    `nocasecmp_to`, `is_valid_string`, `unicode_at`, `NoCaseComparator`, `strlen` /
    `strnlen` / `str_compare`, macros `TPL` / `PNAME` / `GNAME` ;
  - 28 symboles attendent (ADR-0019) : `print_unicode_error` et tout ce qui peut
    l'atteindre (`append_latin1(Span)`, `append_utf32`, `append_wstring`, les surcharges
    `char32_t` et `wchar_t`, `chr`), plus `reserve` (OS, par `CowData`) ;
  - ADR-0027 appliquée deux fois : `String(const char *)` (la chaîne C n'a pas de `\0`
    intérieur) et `From<&str>` (un `char` Rust est un scalaire Unicode valide) ;
  - ADR-0024 : une écriture après un redimensionnement qui a échoué (seulement si
    l'allocation échoue) passe par une tranche vérifiée. Un test lance un processus enfant
    dont l'espace d'adressage est limité : `Memory` puis `CowData` signalent l'échec, puis
    l'écriture panique (le C++ écrirait hors du tampon) ;
  - `WINDOWS_ENABLED` → `cfg(windows)` (ligne ajoutée dans `port/BUILD_OPTIONS.md`).
- **Oracle d'un `.cpp` entier** (nouvelle technique, à réutiliser) : l'oracle autonome
  compile le vrai `core/string/ustring.cpp`. Ce qu'il référence dans des unités non portées
  (Variant, StringName, TranslationServer, RefCounted, `print_error`) y est défini par
  `abort()` : un cas qui l'atteindrait planterait. `-ffunction-sections -Wl,--gc-sections`
  élimine le reste. 13 goldens (comparaisons de 43 chaînes deux à deux, chaînes C, hachages,
  `CharString`, proxys, messages d'erreur, 3 000 opérations aléatoires avec partage).
  L'oracle évite `h += h` sur le même tampon (lecture d'un tampon réalloué : UB en C++).
- 25 tests (7 TEST_CASE du C++, 9 en attente). 18 mutations sur 19 détectées ; la 19ᵉ est
  équivalente (le `\0` final de `CharString +=` est déjà écrit par la mise à zéro de
  l'ADR-0025).
- Tests : 467 (défaut), 467 (double), 437 (sans fonctionnalités par défaut), 461 (`dev`),
  0 échec. Clippy propre dans 5 configurations, `check` OK. 36 unités vérifiées.
- **Prochaine étape (dans cet ordre)** — toujours la recopier en entier dans la dernière
  entrée du journal, c'est elle que le briefing injecte :
  1. `core/string/ustring` (réservée), suite des étapes, chacune avec oracle (même
     technique : le vrai `ustring.cpp`), tests, mutations, commit :
     c) recherche et édition : `find*`, `begins_with`, `substr`, `replace*`, `split*`,
        `join`, `strip*`, `pad*`… ;
     d) nombres : `num*`, `to_int` / `to_float`, `itos` / `rtos`… ; porter
        `thirdparty/grisu2` pour `num_scientific` ;
     e) casse, chemins, échappements, similarité, comparateurs naturels ;
     chaque fonction qui peut atteindre `print_unicode_error` ou une autre unité ultérieure
     en `@godot-wait` (ADR-0019), sauf justification ADR-0027 au site d'appel ;
  2. proposer à l'utilisateur de lancer le pilote de l'ADR-0008 (modèle objet) : il retient
     Variant, donc `utf8()`, `vformat`, `format`, `sprintf`… ;
  3. ensuite : `core/os/thread`, `core/io/delta_encoding`, `core/variant/variant_pools`,
     `core/math/{vector3i, vector4i, vector4, color}`, `core/version`,
     `core/input/default_controller_mappings`.
  Note (ADR-0019) : en attente : `core/os/memory`, `core/math/math_funcs`,
  `core/math/random_pcg`, `core/error/error_macros`, `core/math/vector2`,
  `core/math/vector2i`, `core/string/print_string`, `core/templates/cowdata`,
  `core/templates/vector`. Quand une unité attendue devient `ported`, `next` et `check`
  signalent la reprise : porter alors le symbole et retirer le marqueur.
  Note (ADR-0020) : les conteneurs portés allouent par le port de `Memory` (`memalloc`,
  `memnew!`, `memnew_arr!`…) partout où le C++ passe par `Memory`.
  Note (ADR-0021) : ne jamais réserver une unité retenue (noyau objet) avant le pilote ADR-0008.

## 2026-12-12 — session de revue (suite 15) — `ustring` étape c : recherche, édition, découpe

- **`core/string/ustring`, étape c** (3 commits : `42e89f326`, `d3a8d03fe`, `e0564af77`) :
  - recherche : `substr`, `find*` / `rfind*` (String et chaîne C), `find_char` /
    `rfind_char`, `findmk`, `begins_with` / `ends_with`, `contains*`, `count*`,
    `is_subsequence_of(n)`, `is_quoted`, `is_lowercase`, `bigrams`, `similarity`, `match` /
    `matchn` ;
  - édition : `insert`, `remove_char(s)`, `replace_first`, `replace_char(s)`, `repeat`,
    `reverse`, `left` / `right`, `indent` / `dedent`, `strip_edges`, `lstrip` / `rstrip`,
    `trim_*`, `lpad` / `rpad`, `quote` / `unquote` ;
  - découpe : `get_slice_count` / `get_slice` / `get_slicec`, `split` / `rsplit` /
    `split_spaces`, `join`.
- **Fidélité mesurée** (le C++ a été compilé et lancé sur chaque cas limite) :
  - une chaîne C d'un seul caractère est cherchée comme un `char` étendu par le signe (sur
    x86, `"\xe9"` ne trouve jamais U+00E9), une plus longue comme des octets non signés ;
    `begins_with` / `ends_with` / `replace_first` (C) étendent aussi le signe : reproduit ;
  - `substr(4, INT_MAX)` et `repeat` au-delà de `INT_MAX` caractères débordent en C++ puis
    lisent ou écrivent hors du tampon (plantage mesuré) : le Rust panique (ADR-0024, tests) ;
  - `rpad` / `lpad` près de `INT_MIN` débordent et demandent un remplissage énorme (le
    processus C++ a été tué faute de mémoire) : même calcul en Rust (ADR-0016), pas de test ;
  - `split(const char *)` appelle `strlen` avant son test de `nullptr` : la forme Rust prend
    un `&CStr` (`nullptr` ne marche en C++ que pour une chaîne vide, avec le résultat de `""`).
- En attente (ADR-0019) : `erase` (vformat), `strip_escapes` (append_utf32), et `replace` /
  `replacen` / `_replace_common`, qui utilisent `LocalVector` (pas encore porté).
- `indent` ajoute son `'\n'` sans contrôle (ADR-0027 : caractère valide).
- Oracle : 21 goldens (8 nouveaux : `search`, `predicates`, `count`, `substr`, `findmk`,
  `edit`, `edit_errors`, `slices`) ; il compile aussi `char_range.cpp`. 57 tests (20
  TEST_CASE du C++, 19 en attente : leurs `MULTICHECK` construisent aussi des chaînes
  `U"..."` et `L"..."`). Mutations : 20/20, 20/20, 11/11 détectées.
- Tests : 499 (défaut), 499 (double), 469 (sans fonctionnalités par défaut), 493 (`dev`),
  0 échec. Clippy propre dans 5 configurations, `check` OK. 36 unités vérifiées.
- **Prochaine étape (dans cet ordre)** — toujours la recopier en entier dans la dernière
  entrée du journal, c'est elle que le briefing injecte :
  1. `core/templates/local_vector` (387 lignes, utilisée par 85 unités, dont `ustring`) :
     `reserve` attend l'OS (`WARN_VERBOSE`), mais ce chemin est inatteignable depuis
     `push_back`, `_resize` et les constructeurs (ADR-0027) ; puis porter dans `ustring`
     `_replace_common`, `replace` et `replacen` ;
  2. `core/string/ustring` (réservée), étapes suivantes, chacune avec oracle (le vrai
     `ustring.cpp`), tests, mutations, commit :
     d) nombres : `num*`, `to_int` / `to_float`, `itos` / `rtos`, `pad_decimals` /
        `pad_zeros`, `split_floats` / `split_ints`… ; porter `thirdparty/grisu2` pour
        `num_scientific` ;
     e) casse, chemins, échappements, comparateurs naturels et de fichiers ;
     chaque fonction qui peut atteindre `print_unicode_error` ou une autre unité ultérieure
     en `@godot-wait` (ADR-0019), sauf justification ADR-0027 au site d'appel ;
  3. proposer à l'utilisateur de lancer le pilote de l'ADR-0008 (modèle objet) : il retient
     Variant, donc `utf8()`, `vformat`, `format`, `sprintf`… ;
  4. ensuite : `core/os/thread`, `core/io/delta_encoding`, `core/variant/variant_pools`,
     `core/math/{vector3i, vector4i, vector4, color}`, `core/version`,
     `core/input/default_controller_mappings`.
  Note (ADR-0019) : en attente : `core/os/memory`, `core/math/math_funcs`,
  `core/math/random_pcg`, `core/error/error_macros`, `core/math/vector2`,
  `core/math/vector2i`, `core/string/print_string`, `core/templates/cowdata`,
  `core/templates/vector`. Quand une unité attendue devient `ported`, `next` et `check`
  signalent la reprise : porter alors le symbole et retirer le marqueur.
  Note (ADR-0020) : les conteneurs portés allouent par le port de `Memory` (`memalloc`,
  `memnew!`, `memnew_arr!`…) partout où le C++ passe par `Memory`.
  Note (ADR-0021) : ne jamais réserver une unité retenue (noyau objet) avant le pilote ADR-0008.

## 2026-12-12 — session de revue (suite 16) — `local_vector` ; `replace` / `replacen`

- **`core/templates/local_vector`** (`2dbb7db46`, réservation libérée : elle n'attend plus que
  l'OS, ADR-0019 §5) :
  - `LocalVector<T, U, TIGHT>` (index `uint32_t` ou `uint64_t`, arithmétique modulaire comme
    l'entier non signé du C++ ; `force_trivial` omis : un `static_assert` n'admet que
    `false`), `TightLocalVector`, itérateurs, toutes les méthodes ; bloc alloué par
    `Memory::realloc_static` (ADR-0020) ;
  - `reserve` attend l'OS (`WARN_VERBOSE`) ; `push_back`, `_resize` et les constructeurs
    utilisent le reste de `reserve`, où l'avertissement est inatteignable (ADR-0027) ;
  - les déplacements suivent les libérations du C++ (une affectation par déplacement libère
    sa cible) ; `operator=(Vector &&)` copie en fait les éléments (`Vector::operator[]` est
    `const`) : la forme Rust prend une référence ;
  - nouvelle fonctionnalité Cargo `deprecated` (par défaut, `DISABLE_DEPRECATED` non
    défini) pour `invert()`, ligne ajoutée dans `port/BUILD_OPTIONS.md` ;
  - oracle : capacités (normale et serrée), erreurs, 3 plantages d'index (processus
    enfants), script d'éléments suivis, 3 000 + 800 opérations aléatoires, index 64 bits,
    itérateurs ; 7 TEST_CASE sur 8 (le 8ᵉ appelle `reserve`) ; 18/18 mutations détectées.
- **`ustring`** (`0f6b543ec`) : `_replace_common`, `replace`, `replacen` (String et chaîne C ;
  la version C accepte `nullptr` comme remplacement, via `String(p_with)`). Nouveau golden
  `replace` ; 5/5 mutations détectées. L'oracle d'`ustring` définit aussi
  `is_print_verbose_enabled()` par `abort()`.
- Tests : 516 (défaut), 516 (double), 485 (sans fonctionnalités par défaut), 510 (`dev`),
  0 échec. Clippy propre dans 5 configurations, `check` OK. 36 unités vérifiées.
- **Prochaine étape (dans cet ordre)** — toujours la recopier en entier dans la dernière
  entrée du journal, c'est elle que le briefing injecte :
  1. `core/string/ustring` (réservée), étapes suivantes, chacune avec oracle (le vrai
     `ustring.cpp`), tests, mutations, commit :
     d) nombres : `num*`, `to_int` / `to_float`, `itos` / `rtos`, `pad_decimals` /
        `pad_zeros`, `split_floats` / `split_ints`… ; porter `thirdparty/grisu2` pour
        `num_scientific` ;
     e) casse, chemins, échappements, comparateurs naturels et de fichiers ;
     chaque fonction qui peut atteindre `print_unicode_error` ou une autre unité ultérieure
     en `@godot-wait` (ADR-0019), sauf justification ADR-0027 au site d'appel ;
  2. proposer à l'utilisateur de lancer le pilote de l'ADR-0008 (modèle objet) : il retient
     Variant, donc `utf8()`, `vformat`, `format`, `sprintf`… ;
  3. ensuite : `core/os/thread`, `core/io/delta_encoding`, `core/variant/variant_pools`,
     `core/math/{vector3i, vector4i, vector4, color}`, `core/version`,
     `core/input/default_controller_mappings`.
  Note (ADR-0019) : en attente : `core/os/memory`, `core/math/math_funcs`,
  `core/math/random_pcg`, `core/error/error_macros`, `core/math/vector2`,
  `core/math/vector2i`, `core/string/print_string`, `core/templates/cowdata`,
  `core/templates/vector`, `core/templates/local_vector`. Quand une unité attendue devient
  `ported`, `next` et `check` signalent la reprise : porter alors le symbole et retirer le
  marqueur.
  Note (ADR-0020) : les conteneurs portés allouent par le port de `Memory` (`memalloc`,
  `memnew!`, `memnew_arr!`…) partout où le C++ passe par `Memory`.
  Note (ADR-0021) : ne jamais réserver une unité retenue (noyau objet) avant le pilote ADR-0008.

## 2026-12-12 — session de revue (suite 17) — `ustring` étape d : les nombres ; `grisu2`

- **Nombres** (`53ce90aa1`) :
  - `num` passe par la même fonction que le C++ : `snprintf` de la plateforme (par FFI,
    `_snprintf_s` sous Windows comme le `#define` du C++), puis la même suppression des
    zéros finaux ; `num_real` (double et float : `log10` / `log10f` de la bibliothèque C,
    conversion `(int64_t)` de la cible : `INT64_MIN` hors bornes sur x86) ;
  - `num_int64`, `num_uint64`, `num_characters`, `itos`, `uitos`, `rtos`, `to_int(const char *)`
    (comme en C++, `"9223372036854775808"` donne `INT64_MIN` sans erreur : le contrôle ne
    commence qu'au 20ᵉ chiffre), `built_in_strtod`, `to_float` (4 formes), `is_numeric`,
    `is_valid_int` / `_hex_number` / `_float`, `pad_decimals` / `pad_zeros`,
    `split_floats(_mk)`, `hex_encode_buffer`, `md5` ;
  - `ErrorText` pour `String` (ADR-0026 §5) ;
  - texte des erreurs : le C++ stringifie `m_retval` après expansion des macros, donc
    `_to_int` affiche l'`INT64_MAX` des en-têtes de glibc (propre à la plateforme de
    référence) ;
  - en attente : `hex_to_int`, `bin_to_int`, `to_int()`, `to_int(wchar_t)`,
    `to_int(char32_t)`, `split_ints(_mk)`, `hex_decode`, `humanize_size`.
- **`thirdparty/grisu2`** (ADR-0028, acceptée sous délégation, `6e41f50cb`) : portage Rust en
  identité stricte, comme `pcg` ; `num_scientific` (double et float), `rtoss`.
- Oracle : 4 nouveaux goldens (`numbers` : ~770 doubles × 16 nombres de décimales, floats,
  entiers × 10 bases ; `parse` : 86 chaînes ; `number_errors` ; `scientific` : ~3 800 doubles
  et 3 300 floats). 67 tests ; mutations : 18/20 et 10/12 détectées, les 4 autres sont
  équivalentes (dont une vérifiée sur tous les floats positifs et 2·10⁸ doubles).
- Tests : 525 (défaut), 525 (double), 494 (sans fonctionnalités par défaut), 519 (`dev`),
  0 échec. Clippy propre dans 5 configurations, `check` OK. 36 unités vérifiées.
- **Prochaine étape (dans cet ordre)** — toujours la recopier en entier dans la dernière
  entrée du journal, c'est elle que le briefing injecte :
  1. `core/string/ustring` (réservée), étape e, par familles, chacune avec oracle (le vrai
     `ustring.cpp`), tests, mutations, commit :
     - casse : `char_lowercase` / `char_uppercase`, `to_lower` / `to_upper`, `capitalize`,
       `_separate_compound_words`, `to_camel_case` / `to_pascal_case` / `to_snake_case` /
       `to_kebab_case` ;
     - comparateurs naturels et de fichiers (`naturalcasecmp_to`…, `NaturalNoCaseComparator`,
       `FileNoCaseComparator`) ;
     - chemins (`get_base_dir`, `get_file`, `get_extension`, `path_join`, `simplify_path`…) ;
     - échappements et identifiants (`c_escape`, `json_escape`, `xml_*`,
       `is_valid_*_identifier`, `validate_*`…) ;
     chaque fonction qui peut atteindre `print_unicode_error` ou une autre unité ultérieure
     en `@godot-wait` (ADR-0019), sauf justification ADR-0027 au site d'appel ;
  2. proposer à l'utilisateur de lancer le pilote de l'ADR-0008 (modèle objet) : il retient
     Variant, donc `utf8()`, `vformat`, `format`, `sprintf`… ;
  3. ensuite : `core/os/thread`, `core/io/delta_encoding`, `core/variant/variant_pools`,
     `core/math/{vector3i, vector4i, vector4, color}`, `core/version`,
     `core/input/default_controller_mappings`.
  Note (ADR-0019) : en attente : `core/os/memory`, `core/math/math_funcs`,
  `core/math/random_pcg`, `core/error/error_macros`, `core/math/vector2`,
  `core/math/vector2i`, `core/string/print_string`, `core/templates/cowdata`,
  `core/templates/vector`, `core/templates/local_vector`. Quand une unité attendue devient
  `ported`, `next` et `check` signalent la reprise : porter alors le symbole et retirer le
  marqueur.
  Note (ADR-0020) : les conteneurs portés allouent par le port de `Memory` (`memalloc`,
  `memnew!`, `memnew_arr!`…) partout où le C++ passe par `Memory`.
  Note (ADR-0021) : ne jamais réserver une unité retenue (noyau objet) avant le pilote ADR-0008.

## 2026-12-12 — session de revue (suite 18) — `ustring` étape e : casse, comparateurs, chemins, échappements ; l'unité ne fait plus qu'attendre

- **Casse** (`7a654e349f`) : `char_uppercase` / `char_lowercase`, `to_upper` / `to_lower`,
  `_separate_compound_words`, `capitalize`, `to_camel_case` / `to_pascal_case` /
  `to_snake_case` / `to_kebab_case`. Oracle `case` : ~90 chaînes (dont les entrées des tests
  C++ en attente : cyrillique, grec, arménien), le jeu `SPOOL`, et les tables de casse de
  0 à 0x2000. Mutations : 7/7.
- **Comparateurs naturels et de fichiers** (`9567852208`) : `naturalcasecmp_to`,
  `naturalnocasecmp_to`, `filecasecmp_to`, `filenocasecmp_to`, leurs 4 fonctions statiques,
  `NaturalNoCaseComparator`, `FileNoCaseComparator`. Particularités mesurées et reproduites :
  "." est plus grand que ".", "" est plus grand que ".", "01" égale "1", les variantes sans
  casse comparent les `_find_upper` en `int` (les valeurs à partir de 0x80000000 passent en
  premier). Oracle `natural` : toutes les paires de 148 chaînes, puis deux tris par
  `Vector::sort_custom`. Mutations : 14/14. 2 tests C++ portés.
- **Chemins** (`4e31a8d820`) : `simplify_path`, `get_base_dir`, `get_file`, `get_extension`,
  `get_basename`, `path_join`, `path_to`, `path_to_file`, `is_absolute_path`,
  `is_relative_path`, `is_resource_file`, `is_network_share_path`, `has_extension` (×2),
  `is_valid_filename` / `validate_filename` et leur table. Oracle `paths` : 102 chemins,
  puis les paires de 45 répertoires. Mutations : 28/29, la survivante est équivalente (une
  seule passe de `//` → `/` dans `simplify_path` : `split("/", false)` jette de toute façon
  les morceaux vides). Le test C++ « Path functions » est porté. Un commentaire `FIXME`
  recopié du C++ a été reformulé (l'outil refuse ce marqueur dans une unité).
- **Échappements et identifiants** (`112351f4e3`) : `c_escape`, `c_escape_multiline`,
  `c_unescape`, `json_escape`, `xml_escape`, `property_name_encode`, `validate_*_identifier`,
  `is_valid_*_identifier`, `is_valid_identifier`, `validate_node_name`,
  `get_invalid_node_name_characters` (ADR-0027 : `String::chr` de la table ASCII fixe),
  `to_utf32_buffer`, `lower_case` et `_humanize_digits` (statiques en C++, publiques
  `doc(hidden)` pour les tests), `ETR`, `ETRN`, `sarray` (macro). Oracle `escapes` :
  105 entrées. Mutations : 25/25. 3 tests C++ portés (« c-escape/unescape », « pad »,
  « Checking string is empty when it should be »).
- **Tout le reste attend une unité nommée** (ADR-0019) : les encodages (`utf8`, `utf16`,
  `ascii`, `latin1`, leurs `append_*`, `to_*_buffer`, `uri_*`) signalent les caractères
  invalides par `print_unicode_error(vformat(...))` ; `xml_unescape` passe par
  `to_int(const char32_t *, int, bool)` ; les hachages attendent `core/crypto/crypto_core` ;
  `format`, `sprintf`, `get_with_code_lines` attendent Variant ; `is_valid_html_color` et
  `is_valid_ip_address` attendent `core/math/color` et `core/io/ip_address` ; `parse_url`
  passe par `to_int()` ; `TTR` / `DTR` / `RTR` (et pluriels) attendent
  `core/string/translation_server`. `core/string/ustring` est donc **en attente** :
  83 symboles et 58 tests C++, tous marqués avec leur raison. Réservation libérée
  (ADR-0019 §5).
- Tests : 536 (défaut), 536 (double), 506 (sans fonctionnalités par défaut), 531 (`dev`),
  0 échec. Clippy propre dans 5 configurations, `check` OK. 36 unités vérifiées.
- À proposer à l'utilisateur (décision de méthode) : lever une attente au niveau du symbole
  (et pas seulement de l'unité) quand les symboles précis utilisés sont portés et testés.
  Cela terminerait `core/math/vector2` et `vector2i` (leur `operator String()` n'utilise que
  `num_real`, `itos` et `+`, portés ; le message ASCII de `MATH_CHECKS` passe par
  `ErrorText`, ADR-0027). Pas appliqué sans accord.
- **Prochaine étape (dans cet ordre)** — toujours la recopier en entier dans la dernière
  entrée du journal, c'est elle que le briefing injecte :
  1. proposer à l'utilisateur de lancer le pilote de l'ADR-0008 (modèle objet) : il retient
     Variant, donc `utf8()`, `vformat`, `print_unicode_error`, `format`, `sprintf`…, et avec
     eux la fin de `ustring` (83 symboles, 58 tests), de `print_string`, `error_macros`,
     `cowdata`, `vector`, `local_vector`, `random_pcg` ; lui proposer aussi les attentes au
     niveau du symbole (voir ci-dessus) ;
  2. en attendant sa décision (ces unités n'en dépendent pas), par la procédure
     `port-unit` : `core/math/color` (attendue par `print_string`, `vector` et `ustring`),
     `core/os/thread`, `core/io/delta_encoding`, `core/variant/variant_pools`,
     `core/math/{vector3i, vector4i, vector4}`, `core/version`,
     `core/input/default_controller_mappings`, `core/crypto/crypto_core`.
  Note (ADR-0019) : en attente : `core/os/memory`, `core/math/math_funcs`,
  `core/math/random_pcg`, `core/error/error_macros`, `core/math/vector2`,
  `core/math/vector2i`, `core/string/print_string`, `core/templates/cowdata`,
  `core/templates/vector`, `core/templates/local_vector`, `core/string/ustring`. Quand une
  unité attendue devient `ported`, `next` et `check` signalent la reprise : porter alors le
  symbole et retirer le marqueur.
  Note (ADR-0020) : les conteneurs portés allouent par le port de `Memory` (`memalloc`,
  `memnew!`, `memnew_arr!`…) partout où le C++ passe par `Memory`.
  Note (ADR-0021) : ne jamais réserver une unité retenue (noyau objet) avant le pilote ADR-0008.

## 2026-12-12 — session de revue (suite 19) — ADR-0029 ; `vector2` et `vector2i` vérifiées ; pilote ADR-0008 lancé

- **Décision de l'utilisateur** (« Fait ce qu'il faut », après l'explication des deux
  propositions de la suite 18) : attentes au niveau du symbole, puis pilote de l'ADR-0008.
- **ADR-0029** (`b6d680a280`, acceptée) : une attente peut nommer les symboles attendus,
  `<unité>{<symbole>; …}` ; elle se lève dès qu'ils sont couverts (et que l'unité n'a aucun
  stub) ; `check` refuse une liste vide, une unité sans checklist, un symbole inconnu. La
  preuve d'une unité couvre aussi les fichiers des unités non portées de son cycle dont
  elle dépend (calcul fondé sur la couverture, sans circularité) ; nouvelle commande
  `port.py verify --stale`. Mesure : 12 unités vérifiées utilisaient déjà des symboles
  portés d'unités inachevées (`error_macros`, `memory`, `math_funcs`, `ustring`) ; leur
  preuve, périmée une fois, a été refaite. RULES §3-4, skill `port-unit`, ADR-0019 mis à
  jour. Testé sur 5 cas (levée, attente maintenue, 3 refus).
- **`core/math/vector2` et `vector2i` vérifiées** (`b0162cd4aa`) : `operator String()`
  (`From<…> for String`), `slide` / `reflect` / `bounce` et leur message `MATH_CHECKS`
  (ASCII, ADR-0027 ; l'espace manquante du C++ « …(3.0, 4.0)must be normalized. » est
  conservée). L'oracle partagé compile désormais `ustring.cpp` (en premier : il vérifie
  qu'`Array`, `Dictionary` et `Object` sont incomplets) ; les 166 goldens existants sont
  inchangés, 19 nouveaux. Les tests C++ « Operators » et « Plane methods » sont portés en
  entier. Mutations : 11/11. **38 unités vérifiées.**
- Autres unités en attente examinées : `math_funcs` (`randomize` → `os`), `random_pcg`
  (`os`, Variant), `local_vector` et `cowdata` (`reserve` → `print_string`, `os`) : rien à
  lever avec l'ADR-0029.
- **Pilote de l'ADR-0008, étape 1** (`3296f456fd`) : plan, questions, étapes et critères
  dans `port/pilot/ADR-0008.md`. Disposition mesurée par un oracle (en-têtes seuls), dans
  les deux précisions : `Variant` 24 / 40 octets (type `u32` à 0, données à 8), `ObjData`
  (`ObjectID` à 0, pointeur à 8), `ObjectID` (39 bits de validateur, 24 de case, bit 63),
  case d'ObjectDB 16 octets, `Callable` et `Signal` 16, `StringName` et `Ref<T>` 8. Accord
  avec les tailles que publie `extension_api_dump.cpp`. `object_id` a gagné un test de
  disposition (revérifiée).
- Tests : 539 (défaut), 539 (double), 509 (sans fonctionnalités par défaut), 534 (`dev`),
  0 échec. Clippy propre dans 5 configurations, `check` OK.
- **Prochaine étape (dans cet ordre)** — toujours la recopier en entier dans la dernière
  entrée du journal, c'est elle que le briefing injecte :
  1. pilote de l'ADR-0008 (`port/pilot/ADR-0008.md`), étape 2 : un oracle qui exécute le
     vrai `ObjectDB::add_instance` / `remove_instance` (`object.cpp` compilé, ce qui n'est
     pas atteint en `abort()`) sur des suites aléatoires de créations et destructions ; un
     prototype Rust (crate temporaire `rust/crates/gd-pilot-object`, sans marqueur
     `@godot-unit`) qui produit les mêmes `ObjectID` et les mêmes erreurs ; tests de stress
     multithread. Puis les étapes 3 à 7 du plan ; à la fin, soumettre l'ADR-0008 complétée
     à l'utilisateur (il décide seul de l'accepter) ;
  2. entre deux étapes du pilote, par la procédure `port-unit` : `core/math/color`
     (attendue par `print_string`, `vector` et `ustring`), `core/os/thread`,
     `core/io/delta_encoding`, `core/variant/variant_pools`,
     `core/math/{vector3i, vector4i, vector4}`, `core/version`,
     `core/input/default_controller_mappings`, `core/crypto/crypto_core`.
  Note (ADR-0019, ADR-0029) : en attente : `core/os/memory`, `core/math/math_funcs`,
  `core/math/random_pcg`, `core/error/error_macros`, `core/string/print_string`,
  `core/templates/cowdata`, `core/templates/vector`, `core/templates/local_vector`,
  `core/string/ustring`. Nommer les symboles attendus quand on les connaît ; après une
  modification d'une unité non portée, `port.py verify --stale` revérifie ses dépendants.
  Note (ADR-0020) : les conteneurs portés allouent par le port de `Memory` (`memalloc`,
  `memnew!`, `memnew_arr!`…) partout où le C++ passe par `Memory`.
  Note (ADR-0021) : ne jamais réserver une unité retenue (noyau objet) avant l'acceptation
  de l'ADR-0008 ; le pilote travaille hors des unités.

## 2026-12-12 — session de revue (suite 20) — pilote ADR-0008, étape 2 : ObjectDB

- **Oracle d'ObjectDB** (`core__object__object{,.release}.cpp`) : le vrai `object.cpp`
  exécute `add_instance`, `remove_instance`, `get_instance` et `debug_objects` sur 6 000
  opérations aléatoires et sur les cas limites (base neuve, case hors limites, validateur
  périmé, objet ou validateur qui ne correspondent pas, case occupée, retour du compteur de
  validation à 1). ObjectDB ne lit que `_ancestry` et `_instance_id` : il reçoit des tampons
  de la taille d'un `Object` avec ces deux champs, sans lier le constructeur d'`Object`.
- **Prototype** (crate temporaire `rust/crates/gd-pilot-object`, hors unités, sans marqueur
  `@godot-unit`) : mêmes `ObjectID`, mêmes états, mêmes erreurs que le C++, en debug et en
  release ; stress à 8 threads sans échec ; mutations 11/11. Choix consignés dans
  `port/pilot/ADR-0008.md` : ObjectDB est une valeur derrière un `SpinLock` ; `slot_max`
  atomique ; case hors tableau → arrêt (ADR-0024) ; `add_instance` / `remove_instance` en
  `unsafe fn` (« objet vivant pendant l'appel ») ; `SpinLock` local en attendant le portage
  de `core/os/thread` et `core/os/spin_lock`.
- Écueil évité : le crate du pilote imposait d'abord les options `threads` et `deprecated`
  de `gd-core`, si bien que `--no-default-features` ne testait plus `gd-core` sans elles
  (540 tests au lieu de 509). Il les transmet désormais sans les imposer.
- Tests : 541 (défaut), 541 (double), 510 (sans fonctionnalités par défaut), 536 (`dev`),
  0 échec. Clippy propre dans 5 configurations, `check` OK. 38 unités vérifiées.
- **Prochaine étape (dans cet ordre)** — toujours la recopier en entier dans la dernière
  entrée du journal, c'est elle que le briefing injecte :
  1. pilote de l'ADR-0008 (`port/pilot/ADR-0008.md`), étape 3 : `Object`, `RefCounted`,
     `Ref<T>` dans le prototype. Mesurer d'abord avec l'oracle la sémantique des compteurs
     (`init_ref`, `reference`, `unreference`, `refcount_init`, `get_reference_count`) et
     l'appel de `ObjectDB::add_instance` / `remove_instance` par la construction et la
     destruction ; puis les étapes 4 à 7 du plan ; à la fin, soumettre l'ADR-0008 complétée
     à l'utilisateur (il décide seul de l'accepter) ;
  2. entre deux étapes du pilote, par la procédure `port-unit` : `core/os/thread` puis
     `core/os/spin_lock` (le vrai ObjectDB en aura besoin), `core/math/color` (attendue par
     `print_string`, `vector` et `ustring`), `core/io/delta_encoding`,
     `core/variant/variant_pools`, `core/math/{vector3i, vector4i, vector4}`,
     `core/version`, `core/input/default_controller_mappings`, `core/crypto/crypto_core`.
  Note (ADR-0019, ADR-0029) : en attente : `core/os/memory`, `core/math/math_funcs`,
  `core/math/random_pcg`, `core/error/error_macros`, `core/string/print_string`,
  `core/templates/cowdata`, `core/templates/vector`, `core/templates/local_vector`,
  `core/string/ustring`. Nommer les symboles attendus quand on les connaît ; après une
  modification d'une unité non portée, `port.py verify --stale` revérifie ses dépendants.
  Note (ADR-0020) : les conteneurs portés allouent par le port de `Memory` (`memalloc`,
  `memnew!`, `memnew_arr!`…) partout où le C++ passe par `Memory`.
  Note (ADR-0021) : ne jamais réserver une unité retenue (noyau objet) avant l'acceptation
  de l'ADR-0008 ; le pilote travaille hors des unités, dans `gd-pilot-object`, qui transmet
  les options de `gd-core` sans les imposer.

## 2026-12-12 — session de revue (suite 21) — pilote ADR-0008, étape 3 (première partie) : RefCounted et Ref<T>

- Question de l'utilisateur : « prototype » ne veut pas dire travail à moitié. Le pilote est
  un essai de conception, prouvé contre le vrai C++ sur tout ce qu'il couvre ; ce qu'il ne
  couvre pas est listé ; il ne compte pas dans l'avancement, et les unités retenues seront
  portées en entier par la procédure normale une fois l'ADR-0008 acceptée.
- **Oracle** `core__object__ref_counted.cpp` : le vrai `ref_counted.cpp` sur 4 000
  opérations des compteurs (dont `reference` / `init_ref` sur un objet mort), 6 000
  opérations de `Ref<T>`, et l'ordre de `ref_pointer` (le nouvel objet est pris avant que
  l'ancien soit relâché). Son `predelete_handler` enregistre chaque destruction demandée,
  libère le `Ref` membre de l'objet (ce que ferait son destructeur) et refuse.
- **Prototype** `gd-pilot-object/src/ref_counted.rs` : mêmes compteurs, mêmes destructions
  au même moment, même ordre ; mutations 10/11 (la survivante est équivalente). `memnew!`
  d'une classe dérivée de `RefCounted` rend un `Ref<T>` et `memdelete` passe par son
  `predelete_handler`, grâce au trait `memnew_result` du portage de `memory`, sans
  changement ; un objet est réellement détruit et libéré par son dernier `Ref`.
- Tests : 545 (défaut), 545 (double), 514 (sans fonctionnalités par défaut), 540 (`dev`),
  0 échec. Clippy propre dans 5 configurations, `check` OK. 38 unités vérifiées.
- **Prochaine étape (dans cet ordre)** — toujours la recopier en entier dans la dernière
  entrée du journal, c'est elle que le briefing injecte :
  1. pilote de l'ADR-0008 (`port/pilot/ADR-0008.md`), étape 3b : `Object` — disposition,
     enregistrement dans ObjectDB à la construction et retrait à la destruction,
     `postinitialize_handler` / `predelete_handler`, hiérarchie et `cast_to` (bits
     d'ascendance), destruction par un pointeur de base (table de classe propre à chaque
     objet) ; mesurer d'abord avec l'oracle ce qui est mesurable sans le reste du moteur.
     Puis les étapes 4 à 7 du plan ; à la fin, soumettre l'ADR-0008 complétée à
     l'utilisateur (il décide seul de l'accepter) ;
  2. entre deux étapes du pilote, par la procédure `port-unit` : `core/os/thread` puis
     `core/os/spin_lock` (le vrai ObjectDB en aura besoin), `core/math/color` (attendue par
     `print_string`, `vector` et `ustring`), `core/io/delta_encoding`,
     `core/variant/variant_pools`, `core/math/{vector3i, vector4i, vector4}`,
     `core/version`, `core/input/default_controller_mappings`, `core/crypto/crypto_core`.
  Note (ADR-0019, ADR-0029) : en attente : `core/os/memory`, `core/math/math_funcs`,
  `core/math/random_pcg`, `core/error/error_macros`, `core/string/print_string`,
  `core/templates/cowdata`, `core/templates/vector`, `core/templates/local_vector`,
  `core/string/ustring`. Nommer les symboles attendus quand on les connaît ; après une
  modification d'une unité non portée, `port.py verify --stale` revérifie ses dépendants.
  Note (ADR-0020) : les conteneurs portés allouent par le port de `Memory` (`memalloc`,
  `memnew!`, `memnew_arr!`…) partout où le C++ passe par `Memory`.
  Note (ADR-0021) : ne jamais réserver une unité retenue (noyau objet) avant l'acceptation
  de l'ADR-0008 ; le pilote travaille hors des unités, dans `gd-pilot-object`, qui transmet
  les options de `gd-core` sans les imposer.

## 2026-12-12 — session de revue (suite 22) — pilote ADR-0008, étape 3b : Object

- **Prototype d'`Object`** (`gd-pilot-object/src/object.rs`) : construction en place à
  l'adresse définitive (le constructeur d'`Object` inscrit l'objet dans ObjectDB avant ceux
  des classes dérivées, comme en C++) ; pointeurs fins et table de classe portée par l'objet
  (le `vptr`, qui suit la classe en construction ou en destruction) ; classes `#[repr(C)]`,
  parent en premier ; destruction par un pointeur de base (`predelete_handler` et
  `cancel_free`, puis corps, membres, destructeur du parent jusqu'à `Object`, qui quitte
  ObjectDB) ; notifications dans les deux sens en sautant les classes sans `_notification` ;
  `cast_to` par les bits d'ascendance ou la chaîne de classes. Toute fonction qui reçoit un
  pointeur d'objet brut est `unsafe` ; la couche sûre est l'étape 5. ObjectDB du prototype
  rendu générique.
- Les ordres attendus sont **lus dans le code C++** (lignes citées), pas encore mesurés :
  il faut le moteur complet (module d'oracle C++) ; prévu avant l'acceptation de l'ADR.
- Écueil mesuré : sans THREADS_ENABLED, le verrou d'ObjectDB ne fait rien (comme en C++),
  mais l'outil de test est multithread : 7 échecs sur 60 exécutions ; les tests qui touchent
  l'état global du moteur passent désormais l'un après l'autre (0 sur 60). À retenir pour le
  vrai portage (ObjectDB, ClassDB…).
- Mutations : 10/11 (la survivante est équivalente pour les classes natives).
- Tests : 548 (défaut), 548 (double), 517 (sans fonctionnalités par défaut), 543 (`dev`),
  0 échec. Clippy propre dans 5 configurations, `check` OK. 38 unités vérifiées.
- **Prochaine étape (dans cet ordre)** — toujours la recopier en entier dans la dernière
  entrée du journal, c'est elle que le briefing injecte :
  1. pilote de l'ADR-0008 (`port/pilot/ADR-0008.md`), étape 4 : `Variant` réduit (NIL,
     BOOL, INT, FLOAT, STRING, OBJECT) avec la disposition mesurée à l'étape 1 (24 / 40
     octets, type à 0, données à 8, `ObjData` = `ObjectID` + pointeur), copie et
     destruction sans comportement indéfini, objet libéré détecté par son `ObjectID`
     (`get_validated_object`) ; mesurer d'abord ce qui l'est avec un oracle autonome
     (`variant.cpp` ou ses parties). Puis les étapes 5 à 7 du plan (réentrance, ClassDB /
     MethodBind, conclusions) ; à la fin, soumettre l'ADR-0008 complétée à l'utilisateur
     (il décide seul de l'accepter) ;
  2. entre deux étapes du pilote, par la procédure `port-unit` : `core/os/thread` puis
     `core/os/spin_lock` (le vrai ObjectDB en aura besoin), `core/math/color` (attendue par
     `print_string`, `vector` et `ustring`), `core/io/delta_encoding`,
     `core/variant/variant_pools`, `core/math/{vector3i, vector4i, vector4}`,
     `core/version`, `core/input/default_controller_mappings`, `core/crypto/crypto_core`.
  Note (ADR-0019, ADR-0029) : en attente : `core/os/memory`, `core/math/math_funcs`,
  `core/math/random_pcg`, `core/error/error_macros`, `core/string/print_string`,
  `core/templates/cowdata`, `core/templates/vector`, `core/templates/local_vector`,
  `core/string/ustring`. Nommer les symboles attendus quand on les connaît ; après une
  modification d'une unité non portée, `port.py verify --stale` revérifie ses dépendants.
  Note (ADR-0020) : les conteneurs portés allouent par le port de `Memory` (`memalloc`,
  `memnew!`, `memnew_arr!`…) partout où le C++ passe par `Memory`.
  Note (ADR-0021) : ne jamais réserver une unité retenue (noyau objet) avant l'acceptation
  de l'ADR-0008 ; le pilote travaille hors des unités, dans `gd-pilot-object`, qui transmet
  les options de `gd-core` sans les imposer ; ses tests qui touchent l'état global du
  moteur passent l'un après l'autre.

## 2026-12-13 — session de revue (suite 23) — pilote ADR-0008, étape 4 : Variant réduit

- **Oracle** `port/oracle/standalone/core__variant__variant.objects.cpp` : le vrai
  `variant.cpp` (avec `object.cpp`, `ref_counted.cpp`, `ustring.cpp`, `memory.cpp`) exécute
  6 000 opérations aléatoires sur 6 Variants (construction des 6 types et de l'objet nul,
  affectation par déplacement et par copie, copie d'un temporaire, remise à NIL, libération
  d'un objet simple). Nouveau golden `port/golden/core__variant__variant/variants.json` ; les
  autres goldens de l'unité sont inchangés (régénération identique).
- **Prototype** (`gd-pilot-object/src/variant.rs`) : structure `#[repr(C)]` à la disposition
  mesurée (24 / 40 octets, fixés par des assertions à la compilation), union lue au champ du
  type actif, copie / affectation / destruction pas à pas comme le C++, `ObjData::ref` et
  `unref` comme `Ref<T>`, objet libéré détecté par ObjectDB. `RefCounted` est maintenant une
  classe construite sur l'`Object` de l'étape 3b (compteurs partagés avec le
  `PilotRefCounted` de l'étape 3).
- Mêmes valeurs, mêmes compteurs, mêmes détections que le C++, dans les deux précisions et
  sans THREADS_ENABLED. Hors oracle : mort par le dernier Variant, objet mourant, `clear()`,
  ordre de `ObjData::ref` (vu par la notification PREDELETE de l'ancien objet).
- **Constat pour l'étape 5** : en C++, `v = obj->membre` reste valide quand `v` tenait la
  dernière référence de `obj` ; en Rust, libérer la mémoire d'un argument `&Variant` pendant
  l'appel est un comportement indéfini (modèle d'aliasing que vérifie Miri). La couche sûre
  devra l'exclure (copies plutôt que références dans l'objet, ou source prise par valeur).
- Mutations : 9/10 (la survivante, le retour anticipé de `ObjData::ref` sur un même
  identifiant, est équivalente même dans le moteur complet ; raison dans le plan du pilote).
- Tests : 554 (défaut), 554 (double), 523 (sans fonctionnalités par défaut), 549 (`dev`),
  0 échec. Clippy propre dans 5 configurations, `check` OK. 38 unités vérifiées.
- **Prochaine étape (dans cet ordre)** — toujours la recopier en entier dans la dernière
  entrée du journal, c'est elle que le briefing injecte :
  1. pilote de l'ADR-0008 (`port/pilot/ADR-0008.md`), étape 5 : réentrance et couche sûre.
     Scénarios réels du C++ (un récepteur de signal rappelle l'objet émetteur, le modifie
     ou le détruit ; `v = obj->membre` quand `v` tenait la dernière référence ; destruction
     pendant une notification) ; options (a) pointeurs, `&self` et mutabilité intérieure,
     (b) poignées à emprunt vérifié à l'exécution, (c) combinaison ; poignées typées
     vérifiées par ObjectDB ; même comportement observable que le C++, aucun comportement
     indéfini (Miri si disponible), coût mesuré (appel de méthode, `get_instance`). Puis
     les étapes 6 et 7 (ClassDB / MethodBind / `ptrcall`, conclusions) et la mesure des
     ordres du cycle de vie d'`Object` avec le moteur complet (module d'oracle C++) ; à la
     fin, soumettre l'ADR-0008 complétée à l'utilisateur (il décide seul de l'accepter) ;
  2. entre deux étapes du pilote, par la procédure `port-unit` : `core/os/thread` puis
     `core/os/spin_lock` (le vrai ObjectDB en aura besoin), `core/math/color` (attendue par
     `print_string`, `vector` et `ustring`), `core/io/delta_encoding`,
     `core/variant/variant_pools`, `core/math/{vector3i, vector4i, vector4}`,
     `core/version`, `core/input/default_controller_mappings`, `core/crypto/crypto_core`.
  Note (ADR-0019, ADR-0029) : en attente : `core/os/memory`, `core/math/math_funcs`,
  `core/math/random_pcg`, `core/error/error_macros`, `core/string/print_string`,
  `core/templates/cowdata`, `core/templates/vector`, `core/templates/local_vector`,
  `core/string/ustring`. Nommer les symboles attendus quand on les connaît ; après une
  modification d'une unité non portée, `port.py verify --stale` revérifie ses dépendants.
  Note (ADR-0020) : les conteneurs portés allouent par le port de `Memory` (`memalloc`,
  `memnew!`, `memnew_arr!`…) partout où le C++ passe par `Memory`.
  Note (ADR-0021) : ne jamais réserver une unité retenue (noyau objet) avant l'acceptation
  de l'ADR-0008 ; le pilote travaille hors des unités, dans `gd-pilot-object`, qui transmet
  les options de `gd-core` sans les imposer ; ses tests qui touchent l'état global du
  moteur passent l'un après l'autre.

## 2026-12-13 — session de revue (suite 24) — pilote ADR-0008, étape 5 : réentrance

- **Scénarios** (`gd-pilot-object/tests/reentrance.rs`, comportement attendu lu dans
  `object.cpp`) : un récepteur de signal lit l'émetteur, le modifie et le fait réémettre,
  le libère (refusé en debug par `OBJ_DEBUG_LOCK` ; sans debug, détruit là avec le message
  de `~Object`), un crochet détruit l'objet pendant une de ses méthodes, un récepteur
  relâche la dernière référence d'un émetteur RefCounted (gardé par `Variant source`
  jusqu'à la fin de l'émission), et `v = holder->membre`.
- **Option (b)** (emprunt vérifié sur tout l'objet) écartée : le premier scénario, permis
  en C++, panique. **Option (c) retenue** : méthodes `&self`, membres dans des cellules, et
  poignées `Gd<T>` vérifiées par ObjectDB dont l'emprunt garde le stockage de l'objet (la
  destruction a lieu au moment du C++, seule la libération de la mémoire attend).
- **Miri** installé (nightly) : il a trouvé un vrai défaut, qui est corrigé. Refaire un
  pointeur vers une classe dérivée depuis une référence `&Object` est un comportement
  indéfini pour Stacked Borrows. Chaque objet garde donc son adresse complète
  (`Object::as_ptr`). Les scénarios passent ensuite sous Stacked Borrows et Tree Borrows,
  en debug et sans debug. Mutations : 10/10, dont 4 détectées par Miri seul.
- **Correction de l'étape 3b** : en 4.8, `get_class()` rend la classe mise en cache par
  `_initialize()` (la plus dérivée), même pendant la destruction ; le prototype et son test
  sont corrigés.
- **Coût** (`port/pilot/bench`) : `get_instance` 8,1 ns en C++ et 8,3 ns en Rust ; un appel
  par une poignée vérifiée coûte 8,2 ns ; un appel direct 0,3 ns.
- Règles du portage du noyau objet ajoutées au plan du pilote. Points ouverts :
  - les fils d'exécution (compteur d'emprunts atomique ou non, objets partagés) ;
  - `Ref<T>` à raccorder à la classe `RefCounted` ;
  - deux avertissements du compilateur nightly dans des unités vérifiées (`memory`,
    `rw_lock`).
- Tests : 562 (défaut), 562 (double), 531 (sans fonctionnalités par défaut), 557 (`dev`),
  0 échec. Clippy propre dans 5 configurations, `check` OK. 38 unités vérifiées.
- **Prochaine étape (dans cet ordre)** — toujours la recopier en entier dans la dernière
  entrée du journal, c'est elle que le briefing injecte :
  1. pilote de l'ADR-0008 (`port/pilot/ADR-0008.md`), étape 6 : `ClassDB` / `MethodBind`
     réduits (une classe, une méthode, une propriété, un signal ; appel générique et
     `ptrcall` compatible GDExtension), mesurés par un oracle autonome quand c'est
     possible ; y trancher les points ouverts de l'étape 5 (fils d'exécution : compteur
     d'emprunts atomique ou non, avec une mesure ; `Ref<T>` raccordé à la classe
     `RefCounted`). Puis l'étape 7 (conclusions) et la mesure des ordres du cycle de vie
     d'`Object` avec le moteur complet (module d'oracle C++) ; à la fin, soumettre
     l'ADR-0008 complétée à l'utilisateur (il décide seul de l'accepter) ;
  2. entre deux étapes du pilote, par la procédure `port-unit` : `core/os/thread` puis
     `core/os/spin_lock` (le vrai ObjectDB en aura besoin), `core/math/color` (attendue par
     `print_string`, `vector` et `ustring`), `core/io/delta_encoding`,
     `core/variant/variant_pools`, `core/math/{vector3i, vector4i, vector4}`,
     `core/version`, `core/input/default_controller_mappings`, `core/crypto/crypto_core`.
  Note (ADR-0019, ADR-0029) : en attente : `core/os/memory`, `core/math/math_funcs`,
  `core/math/random_pcg`, `core/error/error_macros`, `core/string/print_string`,
  `core/templates/cowdata`, `core/templates/vector`, `core/templates/local_vector`,
  `core/string/ustring`. Nommer les symboles attendus quand on les connaît ; après une
  modification d'une unité non portée, `port.py verify --stale` revérifie ses dépendants.
  Note (ADR-0020) : les conteneurs portés allouent par le port de `Memory` (`memalloc`,
  `memnew!`, `memnew_arr!`…) partout où le C++ passe par `Memory`.
  Note (ADR-0021) : ne jamais réserver une unité retenue (noyau objet) avant l'acceptation
  de l'ADR-0008 ; le pilote travaille hors des unités, dans `gd-pilot-object`, qui transmet
  les options de `gd-core` sans les imposer ; ses tests qui touchent l'état global du
  moteur passent l'un après l'autre ; Miri (`cargo +nightly miri test -p gd-pilot-object`)
  vérifie l'absence de comportement indéfini.

## 2026-12-13 — session de revue (suite 25) — pilote ADR-0008, étape 6 (première partie) : MethodBind

- **Oracles** :
  - script `port/oracle/project/units/core__object__method_bind.gd`, sur le moteur de
    référence (rien à recompiler) : `MethodInfo` et empreinte de compatibilité des 66
    méthodes d'`Object` et de `RefCounted`, puis 20 appels `callv` (erreurs captées sur
    stderr, valeurs reçues et rendues) ;
  - oracle autonome `core__variant__method_ptrcall.cpp` : encodages du `ptrcall`.
- **Prototype** (`gd-pilot-object/src/method_bind.rs`, `class_db.rs`) : `MethodBind`
  (informations, empreinte, appel générique, `ptrcall` par le point d'entrée de
  GDExtension), `ClassDB` réduit (classes, `bind_methodfi` et ses contrôles, recherche
  dans la hiérarchie, `callp` / `callv`), 9 méthodes d'`Object` et de `RefCounted` liées.
  `Variant` : empreinte, conversions, `StringName` provisoire (type 21, texte en `String`).
- **Faits mesurés** :
  - en debug, un argument du mauvais type n'empêche pas l'appel : la méthode s'exécute avec
    la valeur convertie, puis l'erreur est signalée ;
  - avec deux arguments faux, le premier est nommé (GCC convertit de droite à gauche ; le
    C++ ne fixe pas l'ordre) ;
  - sans debug, rien n'est contrôlé.
- **Résultats** :
  - mêmes empreintes pour les 66 méthodes, mêmes `MethodInfo` pour les 9 méthodes liées ;
  - mêmes erreurs, valeurs reçues et rendues pour les 20 appels ;
  - mêmes octets pour le `ptrcall` ;
  - sous Miri, aucun comportement indéfini ;
  - mutations : 18/18.
- **Points ouverts de l'étape 5** :
  - `Ref<T>` est raccordé à la classe `RefCounted` (suppression par la table de classe) ;
  - fils d'exécution mesurés : un compteur d'emprunts atomique coûte environ 15 ns par
    emprunt. Options T1 / T2 écrites dans le plan, recommandation T2 ; choix soumis à
    l'utilisateur avec l'ADR.
- Tests : 570 (défaut), 570 (double), 538 (sans fonctionnalités par défaut), 565 (`dev`),
  0 échec. Clippy propre dans 5 configurations, `check` OK. 38 unités vérifiées.
- **Prochaine étape (dans cet ordre)** — toujours la recopier en entier dans la dernière
  entrée du journal, c'est elle que le briefing injecte :
  1. pilote de l'ADR-0008 (`port/pilot/ADR-0008.md`), seconde partie de l'étape 6 :
     propriétés (`ADD_PROPERTY`, accesseurs, `Object::set` / `get`), signaux
     (`ADD_SIGNAL`, table de signaux, `connect` / `emit_signal` avec arguments, drapeaux
     `CONNECT_DEFERRED` et `CONNECT_ONE_SHOT`), arguments objets (`Node *`, contrôle de
     classe), méthodes variadiques et statiques, `validated_call`, méthodes virtuelles ;
     mesurés par l'oracle GDScript `core__object__method_bind.gd` (ou un nouveau) quand
     c'est possible. Puis l'étape 7 (conclusions) et la mesure des ordres du cycle de vie
     d'`Object` avec le moteur complet (module d'oracle C++) ; à la fin, soumettre
     l'ADR-0008 complétée à l'utilisateur (il décide seul de l'accepter, et choisit entre
     T1 et T2 pour les fils d'exécution) ;
  2. entre deux étapes du pilote, par la procédure `port-unit` : `core/os/thread` puis
     `core/os/spin_lock` (le vrai ObjectDB en aura besoin), `core/math/color` (attendue par
     `print_string`, `vector` et `ustring`), `core/io/delta_encoding`,
     `core/variant/variant_pools`, `core/math/{vector3i, vector4i, vector4}`,
     `core/version`, `core/input/default_controller_mappings`, `core/crypto/crypto_core`.
  Note (ADR-0019, ADR-0029) : en attente : `core/os/memory`, `core/math/math_funcs`,
  `core/math/random_pcg`, `core/error/error_macros`, `core/string/print_string`,
  `core/templates/cowdata`, `core/templates/vector`, `core/templates/local_vector`,
  `core/string/ustring`. Nommer les symboles attendus quand on les connaît ; après une
  modification d'une unité non portée, `port.py verify --stale` revérifie ses dépendants.
  Note (ADR-0020) : les conteneurs portés allouent par le port de `Memory` (`memalloc`,
  `memnew!`, `memnew_arr!`…) partout où le C++ passe par `Memory`.
  Note (ADR-0021) : ne jamais réserver une unité retenue (noyau objet) avant l'acceptation
  de l'ADR-0008 ; le pilote travaille hors des unités, dans `gd-pilot-object`, qui transmet
  les options de `gd-core` sans les imposer ; ses tests qui touchent l'état global du
  moteur passent l'un après l'autre ; Miri (`cargo +nightly miri test -p gd-pilot-object`)
  vérifie l'absence de comportement indéfini.

## 2026-12-13 — session de revue (suite 26) — pilote ADR-0008, étape 6 (seconde partie, a) : signaux

- **Oracle** `port/oracle/project/units/core__object__object.gd` (moteur de référence, rien à
  recompiler) : un `Object` émet ses signaux natifs vers la méthode native `notification`
  d'autres objets, dont le script journal note les appels. 22 étapes : connexions et leurs
  erreurs, émissions et leurs erreurs d'appel, signaux bloqués, déconnexions et leurs
  erreurs, `CONNECT_ONE_SHOT`, `CONNECT_REFERENCE_COUNTED`, récepteur et émetteur détruits,
  récepteur détruit par un autre pendant l'émission.
- **Prototype** (`gd-pilot-object/src/signals.rs`) :
  - `Callable` standard (16 octets, retrouve et emprunte son objet à chaque appel) ;
  - table des signaux de l'émetteur et liste des connexions de la cible ;
  - `connect`, `disconnect`, `is_connected`, `emit_signalp` avec les messages du C++ ;
  - nettoyage par `~Object`.
- **Faits mesurés** :
  - émettre un signal inexistant n'est une erreur que si l'objet a un script ;
  - les récepteurs sont appelés dans l'ordre des connexions ;
  - un récepteur détruit pendant l'émission est sauté sans erreur.
- **Résultats** :
  - les 22 étapes sont identiques (résultats, appels dans l'ordre, erreurs ; les
    identifiants d'objets des messages sont mis en correspondance) ;
  - sous Miri (deux modèles), aucun comportement indéfini ;
  - mutations : 10/10, après l'ajout de l'étape 22 qu'une mutation a révélée.
- Tests : 572 (défaut), 572 (double), 539 (sans fonctionnalités par défaut), 567 (`dev`),
  0 échec. Clippy propre dans 5 configurations, `check` OK. 38 unités vérifiées.
- **Prochaine étape (dans cet ordre)** — toujours la recopier en entier dans la dernière
  entrée du journal, c'est elle que le briefing injecte :
  1. pilote de l'ADR-0008 (`port/pilot/ADR-0008.md`), suite de l'étape 6 :
     - propriétés (`ADD_PROPERTY`, accesseurs, `Object::set` / `get`, liste des
       propriétés) ;
     - arguments objets (`Node *`, contrôle de classe) ;
     - méthodes variadiques et statiques ;
     - `validated_call` et méthodes virtuelles ;

     mesurés par un oracle GDScript quand c'est possible (la forme personnalisée de
     `Callable` et `CONNECT_DEFERRED` peuvent attendre le portage des unités, à noter dans
     l'ADR). Puis l'étape 7 (conclusions) et la mesure des ordres du cycle de vie d'`Object`
     avec le moteur complet (module d'oracle C++) ; à la fin, soumettre l'ADR-0008
     complétée à l'utilisateur (il décide seul de l'accepter, et choisit entre T1 et T2 pour
     les fils d'exécution) ;
  2. entre deux étapes du pilote, par la procédure `port-unit` : `core/os/thread` puis
     `core/os/spin_lock` (le vrai ObjectDB en aura besoin), `core/math/color` (attendue par
     `print_string`, `vector` et `ustring`), `core/io/delta_encoding`,
     `core/variant/variant_pools`, `core/math/{vector3i, vector4i, vector4}`,
     `core/version`, `core/input/default_controller_mappings`, `core/crypto/crypto_core`.
  Note (ADR-0019, ADR-0029) : en attente : `core/os/memory`, `core/math/math_funcs`,
  `core/math/random_pcg`, `core/error/error_macros`, `core/string/print_string`,
  `core/templates/cowdata`, `core/templates/vector`, `core/templates/local_vector`,
  `core/string/ustring`. Nommer les symboles attendus quand on les connaît ; après une
  modification d'une unité non portée, `port.py verify --stale` revérifie ses dépendants.
  Note (ADR-0020) : les conteneurs portés allouent par le port de `Memory` (`memalloc`,
  `memnew!`, `memnew_arr!`…) partout où le C++ passe par `Memory`.
  Note (ADR-0021) : ne jamais réserver une unité retenue (noyau objet) avant l'acceptation
  de l'ADR-0008 ; le pilote travaille hors des unités, dans `gd-pilot-object`, qui transmet
  les options de `gd-core` sans les imposer ; ses tests qui touchent l'état global du
  moteur passent l'un après l'autre ; Miri (`cargo +nightly miri test -p gd-pilot-object`)
  vérifie l'absence de comportement indéfini.

## 2026-12-13 — session de revue (suite 27) — pilote ADR-0008, étape 6 (seconde partie, b) : propriétés

- **Oracle** `port/oracle/project/units/core__object__class_db.gd`, sur la classe native
  `Resource` du moteur de référence : la liste des propriétés que garde `ClassDB`, puis 13
  étapes de `set` / `get` et de `ClassDB.class_set_property` / `class_get_property` :
  - valeurs du bon type, valeurs d'un autre type ;
  - nom inconnu, nom d'une méthode, nom d'un signal ;
  - émissions de `changed` notées par un script journal.
- **Prototype** :
  - `ClassDB` réduit : groupes et propriétés (avec les contrôles de
    `GDType::add_property`), `get_property_list`, `set_native` / `get_native`,
    `Object::set` / `get`, `class_set_property` / `class_get_property` ;
  - base installée par fil pour le code du moteur qui l'atteint sans paramètre ;
  - le script remplaçant d'`Object` gagne des méthodes (le `callp` du script passe avant
    celui de la classe, comme en C++).
- **Fait mesuré** : une écriture d'un autre type appelle quand même l'accesseur avec la
  valeur convertie (`resource_name = 5` donne « 5 » et émet `changed`). Seul le résultat
  le signale (`ERR_INVALID_DATA`), sans message d'erreur.
- **Résultats** :
  - même liste de propriétés ; 13 étapes identiques, sans erreur ;
  - sous Miri, aucun comportement indéfini ;
  - mutations : 5/5.
- Tests : 575 (défaut), 575 (double), 540 (sans fonctionnalités par défaut), 570 (`dev`),
  0 échec. Clippy propre dans 5 configurations, `check` OK. 38 unités vérifiées.
- **Prochaine étape (dans cet ordre)** — toujours la recopier en entier dans la dernière
  entrée du journal, c'est elle que le briefing injecte :
  1. pilote de l'ADR-0008 (`port/pilot/ADR-0008.md`), fin de l'étape 6 :
     - arguments objets (`T *` : contrôle de classe dans l'appel générique, pointeur vers
       le pointeur dans le `ptrcall` ; un objet libéré passé en argument est un
       comportement indéfini en C++, à définir par ObjectDB et à noter dans l'ADR) ;
     - méthodes variadiques (`MethodBindVarArgT`, appel générique seul) et statiques ;
     - `validated_call` ; une esquisse des méthodes virtuelles (`GDVIRTUAL` : script, puis
       extension).

     Puis l'étape 7 : conclusions (ADR-0008 complétée, avec les choix et les preuves de
     chaque étape) ; décider si la mesure des ordres du cycle de vie d'`Object` avec le
     moteur complet (module d'oracle C++, recompilation) est nécessaire ou si l'oracle
     GDScript suffit. À la fin, soumettre l'ADR-0008 complétée à l'utilisateur (il décide
     seul de l'accepter, et choisit entre T1 et T2 pour les fils d'exécution) ;
  2. entre deux étapes du pilote, par la procédure `port-unit` : `core/os/thread` puis
     `core/os/spin_lock` (le vrai ObjectDB en aura besoin), `core/math/color` (attendue par
     `print_string`, `vector` et `ustring`), `core/io/delta_encoding`,
     `core/variant/variant_pools`, `core/math/{vector3i, vector4i, vector4}`,
     `core/version`, `core/input/default_controller_mappings`, `core/crypto/crypto_core`.
  Note (ADR-0019, ADR-0029) : en attente : `core/os/memory`, `core/math/math_funcs`,
  `core/math/random_pcg`, `core/error/error_macros`, `core/string/print_string`,
  `core/templates/cowdata`, `core/templates/vector`, `core/templates/local_vector`,
  `core/string/ustring`. Nommer les symboles attendus quand on les connaît ; après une
  modification d'une unité non portée, `port.py verify --stale` revérifie ses dépendants.
  Note (ADR-0020) : les conteneurs portés allouent par le port de `Memory` (`memalloc`,
  `memnew!`, `memnew_arr!`…) partout où le C++ passe par `Memory`.
  Note (ADR-0021) : ne jamais réserver une unité retenue (noyau objet) avant l'acceptation
  de l'ADR-0008 ; le pilote travaille hors des unités, dans `gd-pilot-object`, qui transmet
  les options de `gd-core` sans les imposer ; ses tests qui touchent l'état global du
  moteur passent l'un après l'autre ; Miri (`cargo +nightly miri test -p gd-pilot-object`)
  vérifie l'absence de comportement indéfini.

## 2026-12-13 — session de revue (suite 28) — pilote ADR-0008, fin de l'étape 6

- **Prototype** :
  - arguments objets (`ObjPtr<T>`) : contrôle de classe dans l'appel générique, pointeur
    vers le pointeur dans le `ptrcall`. Un objet libéré est cherché dans ObjectDB : il est
    traité comme un objet d'une autre classe (null et argument invalide), là où le C++ lit
    la mémoire libérée ;
  - méthodes variadiques (`call` et `emit_signal` d'`Object`, `ptrcall` et appel validé
    refusés avec le message du C++) et méthodes statiques ;
  - `validated_call` ;
  - méthodes virtuelles (`add_virtual_method`, debug seulement, et `call_virtual` : le
    script d'abord).
- **Oracle** `core__object__method_bind.gd` complété par 5 appels variadiques (jeu de
  référence régénéré, les 20 premiers cas inchangés).
- **Résultats** :
  - 16 `MethodInfo` identiques au moteur (11 sans debug) ;
  - 25 appels `callv` identiques, dont la double erreur d'`emit_signal` sans argument ;
  - sous Miri, aucun comportement indéfini ;
  - mutations : 8/8.
- **L'étape 6 est terminée.** Le plan du pilote liste ce qui reste pour le portage des
  unités, avec des mécanismes identiques à ceux validés : `CallableCustom`,
  `CONNECT_DEFERRED`, propriétés indexées, etc.
- Tests : 579 (défaut), 579 (double), 543 (sans fonctionnalités par défaut), 574 (`dev`),
  0 échec. Clippy propre dans 5 configurations, `check` OK. 38 unités vérifiées.
- **Prochaine étape (dans cet ordre)** — toujours la recopier en entier dans la dernière
  entrée du journal, c'est elle que le briefing injecte :
  1. pilote de l'ADR-0008, étape 7 (conclusions) :
     - réécrire `port/decisions/ADR-0008-modele-objet.md` en ADR complète, avec la
       décision proposée, les règles du portage du noyau objet, les définitions de ce qui
       est indéfini en C++, les preuves de chaque étape et les points laissés au portage
       des unités ;
     - décider si la mesure des ordres du cycle de vie d'`Object` avec le moteur complet
       (module d'oracle C++, recompilation) est nécessaire, ou si l'oracle GDScript
       suffit ;
     - puis soumettre l'ADR-0008 à l'utilisateur : il décide seul de l'accepter, et
       choisit entre T1 et T2 pour les fils d'exécution (recommandation : T2). Une fois
       acceptée, la barrière d'ADR-0021 s'ouvre et le portage des 12 unités retenues
       commence, par la procédure `port-unit` ;
  2. entre deux étapes, par la procédure `port-unit` : `core/os/thread` puis
     `core/os/spin_lock` (le vrai ObjectDB en aura besoin), `core/math/color` (attendue par
     `print_string`, `vector` et `ustring`), `core/io/delta_encoding`,
     `core/variant/variant_pools`, `core/math/{vector3i, vector4i, vector4}`,
     `core/version`, `core/input/default_controller_mappings`, `core/crypto/crypto_core`.
  Note (ADR-0019, ADR-0029) : en attente : `core/os/memory`, `core/math/math_funcs`,
  `core/math/random_pcg`, `core/error/error_macros`, `core/string/print_string`,
  `core/templates/cowdata`, `core/templates/vector`, `core/templates/local_vector`,
  `core/string/ustring`. Nommer les symboles attendus quand on les connaît ; après une
  modification d'une unité non portée, `port.py verify --stale` revérifie ses dépendants.
  Note (ADR-0020) : les conteneurs portés allouent par le port de `Memory` (`memalloc`,
  `memnew!`, `memnew_arr!`…) partout où le C++ passe par `Memory`.
  Note (ADR-0021) : ne jamais réserver une unité retenue (noyau objet) avant l'acceptation
  de l'ADR-0008 ; le pilote travaille hors des unités, dans `gd-pilot-object`, qui transmet
  les options de `gd-core` sans les imposer ; ses tests qui touchent l'état global du
  moteur passent l'un après l'autre ; Miri (`cargo +nightly miri test -p gd-pilot-object`)
  vérifie l'absence de comportement indéfini.

## 2026-12-13 — session de revue (suite 29) — pilote ADR-0008, étape 7 : ADR complétée et soumise

- `port/decisions/ADR-0008-modele-objet.md` est réécrite en ADR complète. Elle contient :
  - la décision proposée (dispositions fixes, ObjectDB, objets et classes, poignées qui
    gardent la mémoire d'un objet emprunté, `RefCounted` / `Ref<T>`, `MethodBind` /
    `ClassDB` / `ptrcall`, signaux et `Callable`, propriétés) ;
  - les 9 règles du portage du noyau objet ;
  - le tableau de ce qui est indéfini en C++ et défini par le portage ;
  - le choix des fils d'exécution (T1 / T2, recommandation T2), les coûts mesurés, les
    options écartées, les preuves de chaque étape, ce qui reste au portage des unités et
    les conséquences de l'acceptation.
- **Décision de la session** : la mesure du cycle de vie avec le moteur complet n'est pas
  nécessaire avant l'acceptation. L'ordre entre les classes est garanti par le C++, et ce
  que voit un script a été mesuré. Elle viendra avec le portage de `core/object/object`.
- Statut inchangé : **Proposé**. L'ADR est soumise à l'utilisateur, qui décide seul ; la
  barrière d'ADR-0021 reste fermée jusque-là.
- **Prochaine étape (dans cet ordre)** — toujours la recopier en entier dans la dernière
  entrée du journal, c'est elle que le briefing injecte :
  1. attendre la décision de l'utilisateur sur l'ADR-0008 (acceptation, et choix entre T1
     et T2). Une fois acceptée :
     - passer son statut à « Accepté » (date, décision de l'utilisateur, option choisie) ;
     - ouvrir la barrière dans `port/gates.toml` selon ADR-0021 ;
     - porter `core/os/thread` puis `core/os/spin_lock`, puis les 12 unités du noyau objet,
       dans l'ordre de leurs dépendances, par la procédure `port-unit`, en suivant les
       règles du § 4 et les définitions du § 10 de l'ADR.
     
     Si l'utilisateur demande des changements, les faire dans l'ADR (et dans le pilote si
     besoin), puis la soumettre de nouveau ;
  2. en attendant, par la procédure `port-unit` : `core/os/thread` puis `core/os/spin_lock`,
     `core/math/color` (attendue par `print_string`, `vector` et `ustring`),
     `core/io/delta_encoding`, `core/variant/variant_pools`,
     `core/math/{vector3i, vector4i, vector4}`, `core/version`,
     `core/input/default_controller_mappings`, `core/crypto/crypto_core`.
  Note (ADR-0019, ADR-0029) : en attente : `core/os/memory`, `core/math/math_funcs`,
  `core/math/random_pcg`, `core/error/error_macros`, `core/string/print_string`,
  `core/templates/cowdata`, `core/templates/vector`, `core/templates/local_vector`,
  `core/string/ustring`. Nommer les symboles attendus quand on les connaît ; après une
  modification d'une unité non portée, `port.py verify --stale` revérifie ses dépendants.
  Note (ADR-0020) : les conteneurs portés allouent par le port de `Memory` (`memalloc`,
  `memnew!`, `memnew_arr!`…) partout où le C++ passe par `Memory`.
  Note (ADR-0021) : ne jamais réserver une unité retenue (noyau objet) avant l'acceptation
  de l'ADR-0008 ; le pilote (`gd-pilot-object`) reste la référence jusqu'à ce que les
  unités le remplacent ; Miri (`cargo +nightly miri test -p gd-pilot-object`) vérifie
  l'absence de comportement indéfini.

## 2026-12-13 — ADR-0008 acceptée (décision de l'utilisateur, option T2)

- L'utilisateur accepte l'ADR-0008 et choisit l'option **T2** pour les fils d'exécution :
  le compteur d'emprunts du portage est atomique (environ 15 ns par accès par poignée), la
  mémoire d'un objet survit à tout emprunt quel que soit le fil.
- Statut de l'ADR-0008 : « Accepté (2026-12-13, décision de l'utilisateur après le pilote ;
  option T2) ». Index des décisions mis à jour.
- La barrière d'ADR-0021 est ouverte : l'entrée ADR-0008 est retirée de `port/gates.toml`.
  Les 12 unités du noyau objet sont désormais proposées par `next` (498 unités prêtes).
- Le pilote est terminé. `gd-pilot-object` reste la référence jusqu'à ce que les unités le
  remplacent.
- **Prochaine étape (dans cet ordre)** — toujours la recopier en entier dans la dernière
  entrée du journal, c'est elle que le briefing injecte :
  1. porter le noyau objet par la procédure `port-unit`, en suivant les règles du § 4 et
     les définitions du § 10 de l'ADR-0008 (option T2 : compteur d'emprunts atomique) :
     - d'abord `core/os/thread`, puis `core/os/spin_lock` (le vrai ObjectDB en a besoin) ;
     - puis les unités retenues jusqu'ici, dans l'ordre de leurs dépendances (`port.py
       next`) : `core/object/object` (avec `object_id` déjà vérifiée),
       `core/object/ref_counted`, `core/object/class_db`, `core/object/method_bind`,
       `core/object/method_bind_common`, `core/variant/type_info`,
       `core/variant/method_ptrcall`, `core/variant/variant_caster`,
       `core/variant/binder_common`, `core/variant/variant_internal`,
       `core/variant/callable`, `core/variant/variant`.

     Chaque unité garde ses propres preuves (oracle, goldens, tests), même là où le pilote
     a déjà mesuré : le pilote a validé la conception, pas les unités. Ajouter au module
     d'oracle C++ les cas de l'ordre des notifications classe par classe avec
     `core/object/object` ;
  2. entre deux unités du noyau objet, si une attente l'impose : `core/math/color`
     (attendue par `print_string`, `vector` et `ustring`), `core/io/delta_encoding`,
     `core/variant/variant_pools`, `core/math/{vector3i, vector4i, vector4}`,
     `core/version`, `core/input/default_controller_mappings`, `core/crypto/crypto_core`.
  Note (ADR-0019, ADR-0029) : en attente : `core/os/memory`, `core/math/math_funcs`,
  `core/math/random_pcg`, `core/error/error_macros`, `core/string/print_string`,
  `core/templates/cowdata`, `core/templates/vector`, `core/templates/local_vector`,
  `core/string/ustring`. Beaucoup attendent `core/variant/variant` et `core/object/object` :
  les reprendre (`port.py next` signale « à reprendre ») dès que ces unités sont portées.
  Après une modification d'une unité non portée, `port.py verify --stale` revérifie ses
  dépendants.
  Note (ADR-0020) : les conteneurs portés allouent par le port de `Memory` (`memalloc`,
  `memnew!`, `memnew_arr!`…) partout où le C++ passe par `Memory`.
  Note (ADR-0008) : Miri (`cargo +nightly miri test`) vérifie l'absence de comportement
  indéfini dans le noyau objet ; ses tests qui touchent l'état global du moteur passent
  l'un après l'autre.
