# ADR-0021 — Unités retenues jusqu'à une décision (`port/gates.toml`)

Statut : Accepté (2026-12-09, décision de l'utilisateur sur recommandation)

## Contexte
ADR-0008 (Proposé) confie à un pilote la conception du modèle objet : représentation du
`Variant` (24 octets, ABI GDExtension), ObjectDB, `Ref<T>`, ClassDB, `MethodBind` /
`ptrcall`. L'outil l'ignorait. Les 9 unités du cycle d'interface de `core` (`object`,
`class_db`, `method_bind`, `method_bind_common`, `variant_internal`, `variant_caster`,
`binder_common`, `method_ptrcall`, `type_info`) ne s'attendent pas entre elles dans
`ready_units`. Mesure du 2026-12-09 : `port.py next` proposait déjà
`core/variant/variant_caster` et `core/object/method_bind_common` (étape 0 du ROADMAP §3),
et aurait proposé `class_db` à l'étape 6, `callable` à l'étape 9 et `variant` à
l'étape 13, toutes avant l'étape 14 qu'ADR-0008 réserve au pilote. Une session qui les
porterait trancherait seule ce que le pilote doit décider ; revenir dessus ensuite
coûterait cher, tout le moteur s'appuyant sur ces unités.

## Décision
1. `port/gates.toml` liste des **barrières** : chacune nomme une ADR (`adr`), une raison
   (`reason`) et des unités (`units`).
2. Une barrière est **fermée** tant que la ligne « Statut : » de son ADR ne commence pas
   par « Accepté ». Elle s'ouvre d'elle-même quand l'ADR est acceptée ; on retire alors
   son entrée (`check` le rappelle).
3. Barrière fermée :
   - ses unités ne sont jamais « prêtes » : `next`, le briefing et STATUS.md ne les
     proposent pas. `next` et le briefing les citent comme retenues ; STATUS.md liste les
     barrières ;
   - `claim` les refuse. Seul le travail qui fait accepter l'ADR (son pilote) les réserve,
     avec `claim --override-gate` (la réservation porte alors `gate_override`) et la
     raison dans le journal ; un prototype hors unité n'a besoin d'aucune réservation.
     `--force` (écraser une réservation existante) ne lève pas une barrière ;
   - `check` avertit si une unité retenue a du code Rust ou une réservation sans
     `gate_override`.
4. Rien d'autre ne change : le statut reste dérivé ; une unité du même cycle peut
   déclarer qu'elle attend une unité retenue (`@godot-wait`, ADR-0019) ; une unité dont
   les en-têtes dépendent d'une unité retenue n'est de toute façon pas prête.
5. `check` refuse un `gates.toml` invalide : TOML illisible, clé inconnue, ADR
   inexistante ou dont le statut n'est ni « Accepté » ni « Proposé » (ADR remplacée :
   pointer la barrière vers l'ADR en vigueur), raison absente, unité inconnue, liste vide.

## Barrière initiale : ADR-0008 (12 unités)
- les 9 unités du cycle d'interface, conçues d'un bloc (ClassDB, MethodBind, `ptrcall`,
  accès internes au `Variant`) ;
- `core/variant/variant` : sa représentation est « à trancher par le pilote » ;
- `core/object/ref_counted` : `RefCounted` et `Ref<T>`, nommés par ADR-0008 ;
- `core/variant/callable` : un `Callable` (16 octets d'ABI) range un `CallableCustom`
  polymorphe derrière un pointeur mince, la même question que pour `Object`.

Ne sont pas retenues : `object_id` (un entier de 64 bits), `variant_pools` (allocateur par
tailles), `array` et `dictionary` (un pointeur vers des données privées ; ce qu'elles
attendent du `Variant` se déclare `@godot-wait`). Mesure : avec cette barrière, la seule
unité de `core` placée avant l'étape 14 dont les en-têtes dépendent d'une unité retenue
est `core/profiling/profiling`, à travers `main/performance`, qui a besoin d'`Object` :
elle attendait déjà le noyau objet.
