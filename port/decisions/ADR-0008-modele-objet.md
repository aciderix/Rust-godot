# ADR-0008 — Modèle objet : Object, RefCounted, ObjectDB, Variant

Statut : **Proposé** — à valider par un pilote avant d'attaquer le noyau objet
(cycle d'interface `object`/`class_db`/`method_bind`/`variant_internal`…, plus `variant`,
`ref_counted`, `callable`) : ces unités sont retenues par `port/gates.toml` tant que
cette ADR n'est pas acceptée (ADR-0021).

Pilote lancé le 2026-12-12 sur décision de l'utilisateur : plan, mesures et avancement dans
`port/pilot/ADR-0008.md`.

## Contraintes observées dans le C++
- `Object` : héritage simple + `GDCLASS`, allocation `memnew`, destruction explicite
  `memdelete` (non comptée) ou comptage de références (`RefCounted`, `Ref<T>`).
- `ObjectID` (64 bits, compteur + slot) + `ObjectDB` : accès sûr à un objet peut-être
  détruit ; `Variant` peut contenir un `Object*` + `ObjectID` (détection d'objets libérés).
- `ClassDB` : réflexion complète (méthodes, propriétés, signaux, constantes, `MethodBind`
  avec appel générique et `ptrcall`), utilisée par GDScript, GDExtension, l'éditeur.
- Signaux/`Callable`, `call_deferred`, `MessageQueue`, notifications, scripts attachés
  (`ScriptInstance`), extensions (`GDExtension` instance bindings).
- L'ABI GDExtension expose des `GDExtensionObjectPtr` (pointeurs opaques) : les objets
  doivent avoir une adresse stable.

## Proposition
- Objets alloués sur le tas avec **adresse stable** (`Box`/allocation brute), possédés
  par l'ObjectDB ; poignées typées `Gd<T>`-like (pointeur + `ObjectID`) ; `Ref<T>` =
  comptage atomique identique à `RefCounted` (`init_ref`, `reference`, `unreference`,
  sémantique de `refcount_init`).
- Hiérarchie de classes : *trait objects* + table de classe (`ClassInfo`) générée par
  macro équivalente à `GDCLASS` ; `Object::cast_to` = vérification par ClassDB,
  identique au C++ (`is_class_ptr`).
- `unsafe` confiné à un module noyau, chaque bloc avec un commentaire `SAFETY:` et des
  tests de stress (création/destruction concurrente, libération pendant un appel, etc.).
- `MethodBind` : génération par macros (équivalent `ClassDB::bind_method` +
  `method_bind_common`), `ptrcall` compatible ABI GDExtension.

## À trancher par le pilote
Représentation exacte du `Variant` (taille 24 octets, layout ABI imposé par GDExtension :
`GDExtensionVariantPtr`), stratégie de verrouillage de l'ObjectDB, interaction avec le
borrow checker pour les appels réentrants (signaux qui détruisent l'émetteur…).
