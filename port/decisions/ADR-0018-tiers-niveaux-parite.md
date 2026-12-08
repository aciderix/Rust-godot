# ADR-0018 — Bibliothèques tierces : trois niveaux de parité

Statut : Accepté (2026-12-08, décision de l'utilisateur sur recommandation) — complète
ADR-0007 (option 1 « crate Rust existante »), qui reste en vigueur pour le reste.

## Contexte
Les 69 bibliothèques de `thirdparty/` font 2,8 M lignes (deux fois le moteur). ADR-0007
n'admet une crate Rust existante que si ses sorties sont identiques octet par octet. Or
des implémentations indépendantes diffèrent souvent sur des détails sans effet sur un
projet (anticrénelage d'un glyphe, arrondis d'IDCT JPEG — que la norme JPEG tolère).
Appliquée partout, cette exigence imposerait de réécrire toutes ces bibliothèques.

Critère retenu : **un projet ou un jeu existant se comporterait-il différemment ?**

## Décision
Chaque bibliothèque reçoit, dans son ADR dédiée (ADR-0007), l'un de ces niveaux, par
surface utilisée par Godot (une bibliothèque peut avoir plusieurs surfaces) :

1. **Identité stricte** (bit à bit, mêmes erreurs) — obligatoire pour tout ce qui est
   persisté, échangé ou observable par un script ou par la simulation :
   formats de fichiers lus/écrits, compression, sérialisation, réseau, hachages,
   cryptographie (sorties et vérifications), syntaxe/sémantique visibles par les scripts
   (ex. `RegEx` = PCRE2 : la crate `regex` est **exclue**, sémantique différente),
   physique (Jolt, Godot Physics : déterminisme du gameplay), audio/vidéo décodé quand
   il alimente une logique de jeu, tout ce qui est renvoyé à un script.
2. **Équivalence mesurée** — admise seulement pour des sorties **purement perceptuelles**
   qui ne reviennent jamais dans la logique d'un projet (rendu de glyphes et de SVG,
   anticrénelage, décodage d'images avec perte quand la norme admet une tolérance).
   Conditions : tolérance chiffrée (ex. écart max par canal, proportion de pixels)
   fixée dans l'ADR de la bibliothèque, mesurée par l'oracle sur un corpus, mêmes entrées
   acceptées/refusées, mêmes erreurs visibles, mêmes métriques renvoyées aux scripts
   (taille de texte, avance des glyphes, dimensions d'image : **identiques**, niveau 1).
   Toute valeur qu'un script peut lire relève du niveau 1.
3. **Bibliothèque d'origine via FFI, transitoire** (ADR-0007 option 3) tant qu'aucun
   remplaçant n'est prouvé au niveau 1 ou 2 ; listée comme dette dans `THIRDPARTY.md`.

En cas de doute sur le niveau d'une surface : niveau 1.

## Conséquences
- Les crates Rust existantes (ex. ICU4X pour Unicode, rustls pour TLS) restent possibles,
  mais seulement au niveau exigé par chaque surface, prouvé par l'oracle.
- Aucune fonctionnalité n'est retirée : le niveau 2 tolère un écart visuel borné et
  documenté, jamais une capacité en moins.
