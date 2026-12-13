# Décisions d'architecture (ADR)

Toute décision transverse (qui engage plus d'une unité) est écrite ici **avant** d'être
appliquée. Format : `ADR-NNNN-titre.md`, statut `Proposé` → `Accepté` (→ `Remplacé par …`).
Une ADR acceptée ne se modifie plus : on en écrit une nouvelle qui la remplace.
Les annotations `@godot-na` doivent citer l'ADR qui justifie l'absence d'équivalent.

Délégation (2026-12-12) : l'utilisateur confie les choix techniques à la session (« fais ce
qui sera le mieux et plus pro dans les choix […] tant que le final soit identique ou mieux
que Godot C++ »). Une ADR technique qui respecte RULES §2 (identique, ou « mieux » seulement
pour ce qu'aucun projet ne peut observer) peut donc être acceptée par la session, qui le
note dans son statut et dans le journal. Une décision qui changerait un comportement
observable, la portée du portage ou la référence C++ reste soumise à l'utilisateur.

| ADR | titre | statut |
|---|---|---|
| 0001 | Stratégie : réécriture complète, C++ figé comme oracle | Accepté |
| 0002 | Pipeline : unités, statuts dérivés, preuves invalidables | Accepté |
| 0003 | Vérification de parité V1–V4, oracle et goldens | Accepté |
| 0004 | Crates par couche, inversions de couche par points d'extension | Accepté |
| 0005 | Nommage mécanique C++ → Rust | Accepté |
| 0006 | Flottants, `real_t`, déterminisme | Accepté |
| 0007 | Bibliothèques tierces, shaders, glue plateforme | Accepté |
| 0008 | Modèle objet (Object, RefCounted, ObjectDB, Variant, ClassDB) | Proposé — pilote terminé (2026-12-13), soumis à l'utilisateur ; ses unités restent retenues (0021) jusqu'à l'acceptation |
| 0009 | Écrire et exporter des jeux en Rust | Proposé |
| 0010 | Compatibilité GDExtension (ABI C) et C# | Accepté |
| 0011 | Build : Cargo remplace SCons | Accepté |
| 0012 | Macros d'erreur (`ERR_FAIL_*`, `WARN_*`) | Accepté |
| 0013 | Symboles C++ sans équivalent Rust (`@godot-na`) — catégories admises | Accepté (étendue par 0014) |
| 0014 | Macros, métaprogrammation C++, lints de nommage | Accepté |
| 0015 | Primitives de synchronisation | Accepté |
| 0016 | Arithmétique entière : comportements indéfinis du C++ (dépassement, `MIN / -1`) | Accepté |
| 0017 | Signe et charge utile des NaN produits par l'arithmétique | Accepté |
| 0018 | Bibliothèques tierces : trois niveaux de parité (complète 0007) | Accepté |
| 0019 | Dépendances vers l'aval dans un cycle : unités « en attente » (`@godot-wait`) | Accepté |
| 0020 | Statistiques mémoire (`get_mem_usage`, moniteurs `MEMORY_STATIC*`) : invariants, pas valeurs | Accepté |
| 0021 | Unités retenues jusqu'à une décision (`port/gates.toml`) | Accepté |
| 0022 | `thirdparty/misc/pcg` (PCG32) : portage Rust, identité stricte | Accepté |
| 0023 | Référence C++ : passer de 4.8-rc au tag officiel `4.8-stable` | Accepté |
| 0024 | Accès hors bornes que le C++ ne vérifie pas (UB) : panique Rust | Accepté |
| 0025 | Éléments que le C++ laisse non initialisés : initialisés en Rust | Accepté |
| 0026 | `String` en Rust : représentation identique, chaînes C, conversions propres à Rust | Accepté |
| 0027 | Appels à une fonction en attente dont le chemin d'erreur est inatteignable | Accepté |
| 0028 | `thirdparty/grisu2` : portage Rust, identité stricte | Accepté |
| 0029 | Attentes au niveau du symbole ; preuves qui couvrent les dépendances non portées | Accepté |
