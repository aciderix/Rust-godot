# ADR-0029 — Attentes au niveau du symbole ; preuves qui couvrent les dépendances non portées

Statut : Accepté (2026-12-12, décision de l'utilisateur sur recommandation)

Modifie ADR-0019 §2 (forme du marqueur) et §5 (reprise).

## Contexte
ADR-0019 lève une attente quand **toutes** les unités qu'elle cite sont `ported` ou
`verified`. Or un symbole n'appelle en général que quelques symboles d'une unité attendue.
Mesure du 2026-12-12 :
- `core/math/vector2` attend `core/string/ustring` pour `operator String()` et pour les
  messages `MATH_CHECKS` de `slide` / `bounce` / `reflect`. Ils n'utilisent que
  `String::num_real`, la concaténation et la conversion d'un message `String` pour les
  erreurs, déjà portés et prouvés. Mais `ustring` restera inachevée jusqu'après le pilote
  d'ADR-0008 (83 symboles attendent Variant). Même chose pour `core/math/vector2i`
  (`itos` et la concaténation).
- Appeler des symboles portés d'une unité inachevée se fait déjà, par les dépendances
  d'en-tête qu'ADR-0019 §4 déclare disponibles : 12 des 36 unités vérifiées appellent des
  symboles portés de `error_macros`, `memory`, `math_funcs` ou `ustring`, toutes
  `in_progress`. Leur preuve (`evidence.json`) ne couvre que leurs propres fichiers : une
  modification de ces symboles ne la périme pas.

## Décision
1. **Attente sur des symboles.** Dans un `@godot-wait`, une unité attendue peut être suivie,
   entre accolades et séparés par `;`, des symboles de sa checklist qu'appelle le code C++
   du symbole (ou du `TEST_CASE`) en attente. Exemple :
   `// @godot-wait: Vector2i::operator String() const -- core/string/ustring{itos(int64_t); operator+(const char *, const String &)} : raison`.
   Une unité citée sans liste garde la règle d'ADR-0019 (toute l'unité). Aucun identifiant
   de symbole ne contient `{`, `}` ni `;` (mesuré sur les 2 232 de l'inventaire).
2. **Levée.** L'attente sur une unité citée avec une liste est levée quand chaque symbole
   listé y est couvert (`@godot-symbol` ou `@godot-na`) et que l'unité ne porte aucun
   marqueur de travail inachevé : un `@godot-stub` peut être la branche absente d'un
   symbole couvert. Quand toutes les unités d'une attente sont levées, `next`, `STATUS.md`
   et `check` signalent l'unité « à reprendre », comme dans ADR-0019 §5. On porte alors le
   symbole, qui appelle directement les symboles listés (le compilateur refuse tout appel à
   un symbole absent), et on retire le marqueur.
3. **Contrôles.** `check` refuse une liste vide, une unité citée avec une liste mais sans
   checklist (`port.py symbols <unité>`), et un symbole absent de la checklist de l'unité
   citée. Les autres contrôles d'ADR-0019 §6 sont inchangés.
4. **Preuves.** La preuve d'une unité couvre, en plus de ses fichiers Rust, de ses tests, de
   sa checklist et de ses goldens, les fichiers Rust de chaque unité de son cycle
   d'implémentation dont elle dépend (`deps` de l'inventaire) et qui n'est pas encore
   `ported`. Une modification de ces fichiers périme la preuve : l'unité est à revérifier
   (`port.py verify <unité>`, ou `port.py verify --stale` pour toutes). Une dépendance qui
   devient `ported` sort du calcul : sa propre couverture la prouve désormais, et sa
   dernière modification a de toute façon périmé la preuve. Le calcul ne dépend que de la
   couverture des unités, jamais des preuves : il n'y a pas de circularité dans un cycle.
5. Rien d'autre ne change. Le statut reste dérivé ; une unité n'est `ported` que si toute
   sa checklist est couverte (RULES §1.2) ; ses tests de parité comparent ses résultats à
   l'oracle C++, y compris ce qui passe par les symboles qu'elle appelle.

## Conséquences
- `vector2` et `vector2i` peuvent être terminées et vérifiées avant `ustring`.
- Les 12 unités vérifiées qui dépendent d'unités non portées de leur cycle voient leur
  preuve périmée une fois, puis revérifiée : elle couvre désormais le code dont elles
  dépendent. Chaque modification ultérieure de ces unités non portées les périme de
  nouveau ; `verify --stale` les revérifie toutes.
- La revue (`port-review`) vérifie que la liste d'une attente nomme bien les symboles que
  le code C++ appelle.
