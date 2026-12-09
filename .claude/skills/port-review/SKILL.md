---
name: port-review
description: Parity review checklist for a ported Godot unit before or after it reaches "verified". Use when asked to review, audit or double-check a ported unit, or before releasing a claim.
---

# Revue de parité d'une unité

Entrée : une unité `<unit>`. Lire `port/RULES.md`, le C++ (`port.py show <unit>`), le Rust
(fichiers portant `@godot-unit: <unit>`), la checklist et les goldens.

Vérifier et **noter chaque point** (OK / problème + fichier:ligne) :
1. `python3 port/tools/port.py coverage <unit>` → 0 manque ; `check` → OK.
2. Chaque `@godot-na` relève d'une catégorie de l'ADR-0013 (sinon : problème).
3. Ligne à ligne, le Rust suit le même algorithme : mêmes branches, mêmes conditions
   limites, même ordre des opérations flottantes (ADR-0006), mêmes messages d'erreur
   (ADR-0012), mêmes `#ifdef` couverts par des features.
4. Aucun comportement « amélioré » observable non couvert par une ADR.
5. Les tests portés reprennent **toutes** les assertions des `TEST_CASE` C++ (comparer
   le nombre de `CHECK`), sans tolérance ajoutée.
6. Les goldens couvrent l'API de l'unité (comparer avec `doc/classes/*.xml` et
   `_bind_methods`) et les cas limites. Lister les manques → nouveaux cas d'oracle.
7. `unsafe` : chaque bloc a un `SAFETY:` correct.
8. Double précision testée si `real_t` apparaît.
9. Chaque `@godot-wait` est vrai : le code C++ du symbole appelle bien les unités citées
   (sinon, le symbole doit être porté maintenant) ; chaque `@godot-stub` reproduit
   exactement la branche que le C++ exécute quand la partie attendue est absente
   (ADR-0019).

Sortie : liste des problèmes ; s'il y en a, l'unité ne doit pas rester `verified` :
corriger (ou ouvrir une entrée « à corriger » dans le journal si ce n'est pas votre unité).
