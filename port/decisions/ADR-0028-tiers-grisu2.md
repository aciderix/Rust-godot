# ADR-0028 — `thirdparty/grisu2` : portage Rust, identité stricte

Statut : Accepté (2026-12-12, choix technique délégué par l'utilisateur ; aucune différence
observable, RULES §2 ; même démarche que l'ADR-0022 pour `pcg`).

## Contexte
- `thirdparty/grisu2/grisu2.h` (931 lignes, MIT : Florian Loitsch, adaptation de simdjson par
  Daniel Lemire, plus le correctif `patches/0001-godot-changes.patch` de Godot) convertit un
  `double` ou un `float` en texte décimal le plus court (algorithme Grisu2), au format
  proche de `%g` (notation fixe entre 10^-4 et 10^15, sinon exposant `e+NN`), sans le `.0`
  final (correctif Godot).
- Seul utilisateur : `core/string/ustring` (`String::num_scientific`, donc `rtoss`), et par lui
  tout texte de nombre « scientifique » renvoyé aux scripts (`String.num_scientific()`,
  sérialisation de certaines valeurs). Une valeur renvoyée à un script relève du niveau 1
  (identité stricte) de l'ADR-0018.
- `port/THIRDPARTY.md` : `grisu2` « undecided », candidat « portage (824 LOC) ».

## Décision
1. **Portage Rust** (option 2 d'ADR-0007), **niveau 1** : les mêmes caractères pour tout
   `double` et tout `float` fini (mêmes multiplications 64 bits arrondies de `diyfp`, même
   table de 79 puissances de dix, même génération de chiffres et même `grisu2_round`, même
   mise en forme, `kMaxExp = numeric_limits<double>::digits10` pour les deux types comme dans
   le C++). Pas de crate externe : `ryu` et le formatage de Rust donnent le plus court
   aussi, mais pas toujours les mêmes chiffres que Grisu2 (qui n'est pas toujours le plus
   court) ni le même format.
2. **Emplacement** : `rust/crates/gd-core/src/thirdparty/grisu2.rs`
   (`gd_core::thirdparty::grisu2`, chemin miroir du fichier C++), comme `pcg` (ADR-0022).
3. **Preuve** : l'oracle autonome de `core/string/ustring` compile le vrai `ustring.cpp`, donc
   le vrai `grisu2.h`, et enregistre `String::num_scientific` (et `rtoss`) sur un corpus de
   doubles et de floats : valeurs usuelles, extrêmes, dénormales, motifs de bits aléatoires,
   voisins des puissances de dix ; les tests Rust le reproduisent exactement.
4. Les entrées hors domaine du C++ (NaN, infini) ne l'atteignent pas : `num_scientific` les
   écrit avec `num(p_num, 0)` avant.

## Conséquences
- `port/thirdparty.toml` : `grisu2` passe en stratégie `port` et cite cette ADR.
- Comme `pcg`, `grisu2` n'a pas d'unité propre dans l'inventaire : il suit le statut de
  `core/string/ustring`, son seul utilisateur.
