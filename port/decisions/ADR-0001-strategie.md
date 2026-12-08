# ADR-0001 — Stratégie : réécriture complète bottom-up, C++ figé comme oracle

Statut : Accepté (2026-12-08)

## Contexte
Objectif : moteur 100 % Rust, compatible avec les projets existants, sans aucune perte
de fonctionnalité. Options envisagées :
1. *Strangler* : remplacer les fichiers C++ un par un via FFI dans le moteur C++.
   Rejeté comme stratégie principale : le cœur (templates `Vector<T>`, `String`,
   `Variant`, macros) est inliné partout, un FFI à ce niveau est irréaliste et
   produirait une architecture Rust dictée par l'ABI C++.
2. *Transpilation automatique* (c2rust-like). Rejeté : produit du Rust non maintenable
   et ne règle pas le modèle objet.
3. **Réécriture manuelle unité par unité, de bas en haut, chaque unité prouvée
   équivalente au C++ par comparaison différentielle.** Retenu.

## Décision
- Le code C++ du dépôt est la **référence figée** (commit dans `port/inventory/summary.json`).
  Il est compilé tel quel et sert d'**oracle** (ADR-0003). Il n'est pas modifié.
- Le Rust vit dans `rust/` (workspace Cargo). Aucune dépendance FFI vers le C++ de
  Godot dans le produit final ; FFI autorisé uniquement dans l'outillage d'oracle/tests.
- L'ordre de portage est donné par le graphe (`port/ROADMAP.md` §3, `port.py next`).
- Une montée de version de la référence Godot se fait par ADR : nouveau commit de
  référence, `port.py scan`, diff des unités modifiées, re-vérification ciblée.

## Conséquences
Le moteur Rust n'est exécutable de bout en bout qu'à partir de la phase 3 ; avant cela
la confiance vient des preuves unitaires (V1–V3) et des jalons V4 partiels.
