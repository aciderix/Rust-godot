# ADR-0024 — Accès hors bornes que le C++ ne vérifie pas (comportement indéfini) : panique Rust

Statut : Accepté (2026-12-12, décision de l'utilisateur sur recommandation, qui demande de
documenter précisément chaque divergence avec le C++ : point 4).

## Contexte
Beaucoup d'accès indexés du C++ ne vérifient leurs bornes qu'en build de développement
(`DEV_ASSERT`, actif seulement avec `DEV_ENABLED`) ou pas du tout. Exemples :
`Vector2::operator[]` / `Vector2i::operator[]` (`DEV_ASSERT((unsigned int)p_axis < 2);
return (&x)[p_axis];`), `Span::rfind`, `Span::max`, et à venir `Vector3/4`, `Color`,
`LocalVector::operator[]`…

Hors bornes, le C++ lit ou écrit en dehors de l'objet. C'est un comportement indéfini :
valeur arbitraire, corruption de la mémoire ou plantage, impossible à reproduire. En Rust
sûr, l'accès équivalent (tranche, `match`) panique. RULES §2 n'admet qu'un UB du C++
devienne une erreur propre en Rust que si une ADR le documente.

La même règle existe déjà pour d'autres domaines : ADR-0016 §3 (division par zéro que le
C++ ne garde pas) et ADR-0015 (usages indéfinis des verrous). `core/templates/span`
(vérifiée) l'applique déjà aux index, sans ADR propre.

## Décision
1. **Vérification du C++** : quand le C++ vérifie (`DEV_ASSERT`, `CRASH_COND`,
   `ERR_FAIL_INDEX`…), le Rust reproduit la vérification à l'identique (même condition,
   même message, même nom de fonction, ADR-0012), sous la même condition de build.
2. **Accès indéfini** : quand le C++ accède hors bornes, sans vérification ou après une
   vérification sans effet dans cette build, le Rust ne reproduit pas l'accès. Il
   panique (indexation Rust sûre, ou `panic!` avec le message de dépassement d'index de
   Rust). Il n'ajoute ni message Godot ni valeur inventée.
   C'est du « ou mieux » au sens de RULES §2 : un projet qui fonctionne n'atteint jamais
   ce cas. Les appels venant des scripts passent par des vérifications
   (`ERR_FAIL_INDEX` de Variant…) qui sont, elles, portées à l'identique.
3. Pas de `unsafe` pour imiter un accès hors bornes.
4. **Documentation de chaque divergence** : le site porté cite cette ADR dans un commentaire
   qui dit ce que fait le C++ (quel accès, quelle vérification, sous quelle build) et ce que
   fait le Rust à la place. Les oracles n'exécutent jamais l'accès indéfini. Un test Rust
   affirme la panique et son message (hors feature `dev`, où la vérification du C++
   s'arrête avant, au `GENERATE_TRAP`). Tout comportement valide (index dans les bornes,
   message de la vérification C++) reste prouvé par l'oracle comme le reste de l'unité.

## Conséquences
- `core/math/vector2` et `core/math/vector2i` relèvent de cette ADR, ainsi que
  `core/templates/span`, qui l'appliquait déjà.
- La revue de parité (`port-review`) vérifie que chaque vérification du C++ est reproduite
  avant l'accès, et que rien d'autre n'est ajouté.
