# ADR-0019 — Dépendances vers l'aval dans un cycle : unités « en attente »

Statut : Accepté (2026-12-09, décision de l'utilisateur sur recommandation)

Modifiée par ADR-0029 (2026-12-12) : une attente peut nommer les symboles attendus
(`<unité>{<symbole>; …}`) et se lève dès qu'ils sont couverts ; la preuve d'une unité
couvre aussi les unités non portées de son cycle dont elle dépend.

## Contexte
À l'intérieur d'un cycle d'implémentation, on avance dans l'ordre des en-têtes
(`iface_depth`, ROADMAP §2–3). Mais les `.cpp` appellent souvent des unités placées plus
loin dans cet ordre : dans le cycle de `core`, 72 des 163 unités ont 153 dépendances
d'implémentation vers une étape ultérieure (ex. `ustring`, étape 7, appelle `OS`,
étape 20). Une telle unité ne peut pas être finie avant l'unité attendue : elle reste
`in_progress` (RULES §1.2, skill `port-unit` §1). C'est voulu.

En revanche, `port.py next` exigeait qu'une dépendance d'en-tête du même cycle soit
`ported`. Une unité inachevée parce qu'elle attend une unité ultérieure bloquait donc ses
dépendants, dont l'unité attendue a elle-même besoin : attente circulaire. Mesure du
2026-12-09 : 5 des 150 unités restantes du cycle de `core` étaient « prêtes » ;
`error_macros` (qui attend `core/os/os`) en bloquait 22, dont `core/os/memory` ;
`math_funcs` bloquait `core/math/random_pcg`. Trois pratiques improvisées existaient
(porter tôt le seul symbole utile d'une unité ultérieure, `@godot-stub` avec une note
libre dans la réservation, découper une unité), aucune lisible par l'outil.

## Décision
1. **`@godot-wait`** — `// @godot-wait: <id> -- <unité>[, <unité>…] [: raison]`, dans un
   fichier Rust de l'unité (de préférence là où le symbole sera écrit). Déclare qu'un
   symbole de la checklist, ou un `TEST_CASE` C++ de l'unité, ne peut pas encore être
   porté parce que son code C++ appelle les unités citées, qui sont du **même cycle
   d'implémentation** et pas encore portées. Le symbole reste manquant : l'unité reste
   `in_progress` et ne peut pas devenir `ported` (RULES §1.2 inchangée). Un symbole qui
   utilise un autre symbole de son unité, lui-même en attente, cite aussi les unités que
   ce dernier attend (sinon son attente serait levée trop tôt).
2. **`@godot-stub` nomme ce qu'il attend** — `// @godot-stub: <unité>[, …] -- <explication>`.
   Un stub ne peut reproduire **que la branche que le C++ exécute lui-même quand la
   partie attendue est absente** (singleton nul, serveur absent…). Sinon, on ne porte pas
   le symbole : on le déclare `@godot-wait`. Un stub reste un marqueur de travail
   inachevé (pas de `ported` tant qu'il existe). `todo!()`, `unimplemented!()`, `FIXME`,
   `XXX` et un `@godot-stub` qui ne nomme pas d'unité ne sont jamais une attente.
3. **Qualificatif dérivé « en attente »** (calculé, jamais écrit). Une unité
   `in_progress` est en attente quand : sa checklist existe ; chaque symbole et chaque
   `TEST_CASE` manquant porte un `@godot-wait` valide ; chaque marqueur de travail
   inachevé est un `@godot-stub` qui nomme ses unités ; et chaque attente a encore au
   moins une unité attendue qui n'est ni `ported` ni `verified`. Une attente est valide
   si ses unités existent, sont différentes de l'unité et appartiennent à son cycle
   d'implémentation. Le statut reste `in_progress` (RULES §4 inchangé).
4. **Disponibilité** (`port.py next`) : dans un cycle d'implémentation, une dépendance
   d'en-tête compte comme disponible si elle est `ported`, `verified` **ou en attente**.
   Hors du cycle, rien ne change. Une unité en attente a fait tout ce qui est possible
   avant les unités ultérieures. Si un dépendant a besoin d'un symbole encore en
   attente, il l'attend à son tour (`@godot-wait`), et le compilateur refuse tout appel
   à un symbole absent.
5. **Reprise** : quand toutes les unités attendues par une attente sont `ported` ou
   `verified`, l'attente est levée. L'unité n'est plus en attente, et `port.py next`,
   `STATUS.md` et `check` (avertissement) la signalent « à reprendre » : on porte alors le
   symbole et on retire le marqueur. Une unité en attente est libérée (`release`) :
   la reprise est décrite dans le code, une réservation n'a plus à la bloquer.
6. **Contrôles** : `port.py check` refuse un `@godot-wait` mal formé, un id absent de la
   checklist et des `TEST_CASE` de l'unité, un id déjà couvert (`@godot-symbol` ou
   `@godot-na`), une unité attendue inconnue, l'unité elle-même ou une unité hors de son
   cycle. La revue (`port-review`) vérifie que le code C++ du symbole appelle bien les
   unités citées, et que chaque stub est la branche « absent » du C++.

## Hors champ
Une dépendance vers une couche plus haute n'est pas une attente : c'est un point
d'extension (ADR-0004). Une dépendance hors du cycle est antérieure au cycle, donc doit
être portée avant (règle inchangée).

## Conséquences
- Le cycle de `core` avance dans l'ordre de la ROADMAP sans contourner l'outil, et sans
  stub caché : rien de ce qui manque n'est compté comme porté.
- Chaque unité en attente dit dans son propre code ce qu'elle attend : la reprise ne
  dépend plus d'une note de réservation.
