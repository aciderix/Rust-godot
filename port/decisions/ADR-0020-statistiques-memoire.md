# ADR-0020 — Statistiques mémoire (`Memory::get_mem_usage`, moniteurs `MEMORY_STATIC*`)

Statut : Accepté (2026-12-09, décision de l'utilisateur sur recommandation)

## Contexte
Godot compte la mémoire « statique », c'est-à-dire ce que le moteur alloue par son propre
allocateur (`core/os/memory.cpp`) :
- sous `DEBUG_ENABLED` (l. 42-45), deux compteurs atomiques `SafeNumeric<uint64_t>` :
  l'usage courant et le pic. `alloc_static` ajoute la taille demandée, en-tête exclu
  (l. 105-108) ; `realloc_static` ajoute ou retire l'écart (l. 135-141) ; `free_static`
  retire la taille mémorisée dans l'en-tête (l. 187-190). En debug, chaque bloc porte
  l'en-tête (`prepad` forcé, l. 83-87). Le pic est relevé (`exchange_if_greater`) à chaque
  augmentation ;
- sans `DEBUG_ENABLED`, `get_mem_usage()` et `get_mem_max_usage()` renvoient `0`
  (l. 204-218) ; `get_mem_available()` renvoie toujours `UINT64_MAX` (`-1`, l. 200-202) ;
  `alloc_aligned_static` ne compte jamais (l. 47-79).

Ces valeurs sont visibles par les projets : `OS.get_static_memory_usage()` /
`get_static_memory_peak_usage()` (`core/os/os.cpp:402-408`, `core/core_bind.cpp:609-615`,
doc : « Only works in debug builds »), `Performance.MEMORY_STATIC` (4) /
`MEMORY_STATIC_MAX` (5) (`main/performance.cpp:263-266`), champs `mem_usage` /
`mem_max_usage` des instantanés d'`objectdb_profiler` (`snapshot_collector.cpp:116-117`,
à côté d'un horodatage). Les allocations des GDExtensions (`mem_alloc`, `mem_alloc2`,
`gdextension_interface.cpp:266-287`) passent par ces compteurs. Deux tests C++ s'en
servent : `tests/core/templates/test_hash_set.cpp:109-147` (après avoir tout libéré,
l'usage revient exactement à sa valeur de départ) et `tests/core/os/test_os.cpp:165-172`
(en debug, usage ≥ 1 et pic ≥ 1).

Mesure du 2026-12-09 (oracle, build `editor` de référence, `--headless --script`,
machine à 4 processeurs) :
- usage au démarrage du script : 45 670 155 octets, identique sur 3 lancements ;
  45 663 051 avec `threading/worker_pool/max_threads=1` au lieu de 4 (−7 104 octets). La
  valeur absolue dépend donc du nombre de threads (par défaut, celui des processeurs de la
  machine) et, plus généralement, de la taille de chaque structure interne du moteur ;
- `PackedByteArray.resize(1000000)` : +1 000 032 octets (1 000 000 + 32 d'en-tête de
  `CowData`) ; libération : −1 000 032 ; bilan net 0 ; le pic reste ≥ à l'usage.

Le Rust n'aura pas exactement les mêmes structures internes (tailles, en-têtes, nombre
d'allocations) : c'est la « mémoire » que RULES §2 autorise à différer (« ou mieux »).
Comparer la valeur absolue à un golden est impossible. À l'inverse, ne rien compter, ou
compter autre chose, serait rogner une fonctionnalité (RULES §1.1).

## Décision
1. **Identique au C++ et prouvé** (oracle ou test), comme tout symbole :
   - **API** : mêmes méthodes et constantes (`OS.get_static_memory_usage`,
     `get_static_memory_peak_usage`, `Performance.MEMORY_STATIC = 4`,
     `MEMORY_STATIC_MAX = 5`, clés `mem_usage` / `mem_max_usage` des instantanés), même
     unité (octets), même type (`u64`, `int` côté script) ;
   - **disponibilité** : compteurs actifs avec la feature `debug-features` (=
     `DEBUG_ENABLED`, ADR-0011) ; sans elle, les deux valeurs valent `0` en permanence.
     `get_mem_available()` vaut `u64::MAX` dans tous les cas ;
   - **ce qui est compté** : la taille demandée (en-tête exclu) de chaque bloc vivant
     obtenu par le port de `Memory::alloc_static` / `realloc_static`, directement ou à
     travers `memalloc`, `memrealloc`, `memnew`, `memnew_arr`, `CowData`, `LocalVector`,
     `HashMap`…, ou `mem_alloc` / `mem_alloc2` de GDExtension. Tout bloc que le C++ obtient
     ainsi est obtenu en Rust par le port de `Memory` (ou par le port du conteneur, qui
     l'utilise). Comme en C++, `alloc_aligned_static` et les allocations propres des
     bibliothèques tierces ne comptent pas. Une allocation Rust sans équivalent C++ (détail
     d'implémentation : `Box` d'un objet-trait, fermeture…) n'est pas tenue de compter.
     Pas de `#[global_allocator]` compteur : il compterait ce que le C++ ne compte pas,
     dont le harnais de test ;
   - **effet de chaque appel direct à `Memory`**, à l'octet près : allocation de `n` →
     usage `+n` ; `realloc` d'un bloc de `a` à `b` octets → `+(b − a)` ; `realloc` à `0` →
     `−a`, bloc libéré, retour nul ; libération → `−taille` ; pic = `max(pic, usage)`
     après chaque augmentation, jamais diminué ; arithmétique modulo 2⁶⁴ (`SafeNumeric`) ;
     compteurs atomiques. Ces écarts ne dépendent d'aucune structure interne : l'oracle
     autonome de `core/os/memory` les mesure et le Rust les reproduit exactement.
2. **Non comparé à l'oracle** : la valeur absolue des compteurs, et l'écart produit par
   une opération composite (redimensionner un tableau, créer un nœud…), qui dépend de la
   disposition mémoire des structures Rust. Ils coïncident d'eux-mêmes là où cette
   disposition est identique (ex. en-tête de `CowData`) ; cette disposition relève de
   l'ADR qui la fixera, pas de celle-ci. Aucun golden ne contient ces valeurs ; un script
   d'oracle qui les affiche les exclut, comme un horodatage.
3. **Invariants testés en Rust** :
   - avec `debug-features` : usage ≥ 1 et pic ≥ 1 une fois le moteur initialisé
     (`test_os.cpp:165-172`) ; pic ≥ usage ; le pic ne diminue jamais ;
   - une opération qui libère tout ce qu'elle alloue laisse l'usage inchangé :
     `test_hash_set.cpp:109-147` se porte tel quel, égalité exacte comprise ;
   - sans `debug-features` : `0` et `0`.
   Un test qui compare le compteur global avant et après s'exécute **seul dans son
   processus** : fichier de test d'intégration dédié (`tests/…`, binaire séparé), ses tests
   sérialisés par un verrou. Le C++ (doctest) exécute ses tests l'un après l'autre dans un
   seul thread ; `cargo test` les exécute en parallèle, et un autre test modifierait le
   compteur pendant la mesure. L'assertion reste exacte : ce n'est pas un affaiblissement.

## Conséquences
- `core/os/memory` se porte normalement : tous ses symboles, branches debug et release,
  messages `ERR_FAIL_*`. Son oracle autonome mesure les écarts du point 1.
- Les conteneurs portés (`cowdata`, `local_vector`, `hash_map`, …) allouent par le port de
  `Memory`.
- Une valeur absolue différente du C++ n'est pas un défaut de parité. En sont un : un
  écart faux sur un appel direct à `Memory`, une allocation que le C++ compte et que le
  Rust ne compte pas, une valeur non nulle sans `debug-features`, un invariant du point 3
  violé.
