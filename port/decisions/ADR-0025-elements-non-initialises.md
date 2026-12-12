# ADR-0025 — Éléments que le C++ laisse non initialisés : initialisés en Rust

Statut : Accepté (2026-12-12, choix délégué par l'utilisateur : « fais ce qui sera le mieux et
plus pro dans les choix […] tant que le final soit identique ou mieux que Godot C++ »).

## Contexte
Les conteneurs du core créent parfois des éléments **sans les initialiser** :
- `CowData<T>::resize<false>` ;
- `Vector::resize` pour un `T` trivialement constructible (`resize<!std::is_trivially_constructible_v<T>>`) ;
- `Vector::resize_uninitialized`, et les mêmes chemins de `String`, `LocalVector`…

La valeur de ces éléments est **indéterminée**, comme le dit le commentaire de `vector.h` :
« any newly added elements have an unknown value, and are expected to be set after the
`resize_uninitialized` call ». Le moteur les écrit toujours juste après. Lire une valeur
indéterminée est un comportement indéfini en C++, et c'en est un aussi en Rust : un
conteneur Rust qui expose ses éléments par des accès sûrs (`get`, tranches) ne peut pas
contenir de mémoire non initialisée.

## Décision
1. Là où le C++ laisse des éléments non initialisés, le Rust les initialise comme le ferait
   la variante qui initialise : `memnew_arr_placement`, c'est-à-dire des octets à zéro pour
   un type `is_zero_constructible`, sinon `T::default()`. Le nombre d'éléments, la
   capacité, les erreurs et leurs messages restent ceux du C++.
2. C'est du « ou mieux » au sens de RULES §2 : un programme correct écrit ces éléments
   avant de les lire, donc il n'observe aucune différence. Un programme qui les lirait
   obtiendrait en C++ une valeur arbitraire (souvent zéro sur une mémoire neuve, l'ancien
   contenu après un `realloc`), et en Rust toujours zéro ou la valeur par défaut.
3. Les API à pointeurs bruts restent fidèles au C++ : `memnew_arr_template` (port de
   `core/os/memory`) laisse non initialisés les éléments d'un type trivialement
   constructible, sans accès sûr, et c'est à l'appelant de les écrire. Seuls les
   conteneurs à accès sûrs sont concernés.
4. Chaque site porté cite cette ADR dans un commentaire qui nomme le chemin C++ non
   initialisé. Les oracles ne lisent jamais ces éléments avant de les écrire.

## Conséquences
- `core/templates/cowdata` (`resize<false>`), puis `core/templates/vector`,
  `core/string/ustring` et `core/templates/local_vector` relèvent de cette ADR.
- Coût : une mise à zéro de plus sur ces chemins. C'est une performance, pas un
  comportement observable (RULES §2).
