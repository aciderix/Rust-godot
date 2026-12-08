# ADR-0013 — Symboles C++ sans équivalent Rust direct (`@godot-na`)

Statut : Accepté (2026-12-08)

Seules ces catégories peuvent être marquées `@godot-na: <id> -- <raison> (ADR-0013)` :

1. Constructeurs de copie/déplacement, opérateurs d'affectation et destructeurs
   **implicites ou triviaux** (`= default`, corps vide) remplacés par `Clone`/`Copy`/
   déplacement Rust / `Drop` automatique. Un destructeur ou constructeur avec logique
   n'est **pas** concerné : il est porté (`Drop`, `new`).
2. Déclarations purement techniques C++ sans comportement : `friend`, `typedef` internes
   remplacés par des types Rust équivalents, `static_assert` déjà garanti par le système
   de types (citer l'endroit), spécialisations de templates absorbées par un générique.
3. Champs de padding / unions anonymes dont l'équivalent Rust est un enum, si le layout
   n'est pas une contrainte ABI (sinon porter le layout, ADR-0010).
4. Symboles conditionnels d'une plateforme/feature portés dans une autre unité Rust :
   citer l'unité (ce n'est alors pas « n/a » mais déplacé — préférer `@godot-symbol` dans
   le fichier qui l'implémente).

Tout autre cas exige une nouvelle ADR. Un reviewer (skill `port-review`) vérifie chaque
`@godot-na`.
