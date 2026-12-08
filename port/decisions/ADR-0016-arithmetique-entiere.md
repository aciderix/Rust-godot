# ADR-0016 — Arithmétique entière : comportements indéfinis du C++

Statut : Accepté (2026-12-08)

## Contexte
Le moteur C++ (core, scene, servers…) est compilé **sans** `-fwrapv` (seul
`modules/raycast` l'active pour embree). En C++ :

1. le dépassement d'un entier **signé** (`+ - *`, négation, `<<` hors bornes) est UB ;
2. `INT64_MIN / -1` et `INT64_MIN % -1` sont UB **et** font planter le processus sur
   x86/x86_64 (instruction `idiv` → SIGFPE ; mesuré le 2026-12-08 avec l'oracle :
   `posmod(-9223372036854775808, -1)` tue le moteur) ;
3. division / modulo par zéro : UB (SIGFPE sur x86). Godot le garde explicitement partout
   où c'est atteignable par un projet (`posmod`, opérateurs Variant « NZ » → erreur
   « Division by zero error »).

En pratique, GCC/Clang x86_64/ARM64 compilent `+ - *` signés en instructions qui
**bouclent** (complément à deux), et le comportement observé par les projets
(GDScript `9223372036854775807 + 1 == -9223372036854775808`) est le bouclage.

En Rust, `+ - *` paniquent en debug et bouclent en release ; `i64::MIN / -1` et
`i64::MIN % -1` paniquent toujours.

## Décision
1. **Dépassement `+ - *`, négation, décalages** : le Rust utilise explicitement
   `wrapping_add/sub/mul/neg/shl/shr` (ou `Wrapping<T>`) à chaque endroit où le C++
   opère sur des entiers signés dont la valeur vient de données (projet, fichiers,
   réseau, API). Comportement identique aux builds C++ réelles, en debug comme en
   release. Les tests de parité couvrent `MIN`/`MAX` aux bornes de chaque opération
   arithmétique portée.
   Là où le C++ *prouve* l'absence de dépassement (compteurs bornés, index vérifiés),
   l'arithmétique Rust ordinaire est admise.
2. **`MIN / -1` et `MIN % -1`** (crash C++, SIGFPE) : « ou mieux » au sens de RULES §2
   (absence de crash, non observable par un projet qui fonctionne). Le Rust rend le
   résultat de l'arithmétique en complément à deux, c'est-à-dire `wrapping_div` →
   `MIN` et `wrapping_rem` → `0`, ce qui est aussi le résultat mathématique pour le reste
   (`MIN = MIN·(-1)·(-1) + 0`). Pas de message d'erreur ajouté (il n'en existe pas dans le C++).
   Concerne : `Math::posmod`, les opérateurs `/` et `%` de Variant (int, Vector2i/3i/4i),
   `%` de GDScript, `snapped`/`wrapi` entiers et tout autre site identifié au portage.
   Le site porté cite cette ADR en commentaire ; les oracles **excluent** ces entrées
   (elles tuent le moteur de référence) et le test Rust affirme la valeur choisie.
3. **Division / modulo par zéro non gardé par le C++** : à reproduire comme une erreur
   fatale (`crash_now!`-like : message `FATAL` + `GENERATE_TRAP`) seulement si le site
   est atteignable ; sinon arithmétique Rust ordinaire (panique = invariant violé).
   Chaque cas est signalé dans le journal de l'unité.
4. **Conversions flottant → entier hors bornes** (`(int64_t)x` UB) : voir ADR-0006 —
   le résultat de la build C++ de référence est **mesuré par l'oracle** pour chaque site
   porté (il dépend de l'instruction émise et de l'optimisation : il n'est jamais
   supposé) et reproduit explicitement, jamais par un `as` saturant aveugle. Si la
   mesure n'est pas stable (constante repliée différemment selon le contexte), le site
   est documenté dans une ADR dédiée.

## Conséquences
- Les tests de parité excluent explicitement les entrées 2. côté oracle (commentaire
  citant ADR-0016) et les testent côté Rust.
- Clippy : `clippy::arithmetic_side_effects` n'est pas activé globalement ; la revue de
  parité (skill `port-review`) vérifie le point 1 pour chaque unité.
