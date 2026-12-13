# ADR-0008 — Modèle objet : Object, RefCounted, ObjectDB, Variant, ClassDB

Statut : Accepté (2026-12-13, décision de l'utilisateur après le pilote ; fils d'exécution :
option T2, § 11). La barrière d'ADR-0021 sur les 12 unités du noyau objet est ouverte.

Détail des mesures, des tests et des résultats de chaque étape : `port/pilot/ADR-0008.md`.
Prototype : `rust/crates/gd-pilot-object` (hors unités, compté nulle part).

## Contexte
- `Object` : héritage simple et `GDCLASS`. Création par `memnew`, destruction explicite par
  `memdelete`, ou comptage de références (`RefCounted`, `Ref<T>`).
- `ObjectID` (64 bits) et `ObjectDB` : on retrouve un objet qui a peut-être été détruit. Un
  `Variant` garde un `Object *` avec son `ObjectID`.
- `ClassDB` : réflexion complète (méthodes, propriétés, signaux, constantes ; `MethodBind`
  avec appel générique et `ptrcall`), utilisée par GDScript, GDExtension et l'éditeur.
- Signaux, `Callable`, notifications, scripts attachés, instances GDExtension.
- L'ABI GDExtension voit des pointeurs opaques : un objet a une adresse stable ; `Variant`
  (24 ou 40 octets) et `Callable` (16 octets) ont une disposition publiée.
- En C++, une méthode peut appeler du code (signal, script, notification) qui relit,
  modifie ou détruit l'objet. Le vérificateur d'emprunts de Rust l'interdit d'ordinaire.

## Décision proposée

### 1. Données à disposition fixe (ABI)
- **`Variant`** : structure `#[repr(C)]`, le type (`u32`) à l'octet 0, les données (union
  alignée sur 8) à l'octet 8 ; 24 octets en simple précision, 40 en double. Un objet y est
  un `ObjData` : son `ObjectID` à 0, son pointeur à 8.
- **`Callable`** : 16 octets, le `StringName` de la méthode et l'`ObjectID` (ou, pour la
  forme personnalisée, un pointeur vers un `CallableCustom`).
- **`ObjectID`** : validateur sur 39 bits, case sur 24 bits, bit 63 pour un objet compté
  par références.
- Les tailles et décalages sont fixés par des assertions à la compilation et comparés au
  C++ (étape 1).

### 2. ObjectDB
- Même algorithme que le C++ (cases, validateur, liste des cases libres, doublement) :
  **mêmes `ObjectID` et mêmes erreurs** pour les mêmes suites de créations et
  destructions.
- Une valeur derrière un `SpinLock` ; le moteur en garde une seule. `slot_max` est
  atomique.
- Une case hors du tableau (identifiant corrompu) arrête le programme (ADR-0024).

### 3. Objets et classes
- **Construction en place** : `memnew` réserve la mémoire, puis chaque classe se construit
  à l'adresse définitive, la classe parente d'abord. Le constructeur d'`Object` inscrit
  l'objet dans ObjectDB, comme en C++.
- **Pointeurs fins** : un `Object *` reste un pointeur de 8 octets. Chaque objet porte la
  table de sa classe (`ClassInfo`, l'équivalent du `vptr`), qui suit la classe en
  construction ou en destruction.
- **Héritage** : chaque classe est `#[repr(C)]`, sa classe parente en premier champ.
- **Destruction** par la table de classe : `predelete_handler` (qui peut annuler), puis les
  destructeurs de la classe la plus dérivée jusqu'à `Object` (qui quitte ObjectDB), puis la
  libération de la mémoire.
- **Notifications** dans les deux sens, le script en dernier à l'aller et en premier au
  retour. `get_class()` rend la classe mise en cache par `_initialize()`, même pendant la
  destruction (Godot 4.8).

### 4. Règles du portage du noyau objet
1. Les méthodes des classes prennent `&self`, jamais `&mut self`.
2. Les membres sont dans des cellules (`Cell`, `RefCell`). Aucun emprunt de cellule n'est
   tenu pendant un appel sortant (signal, notification, script, extension, `memdelete`,
   affectation d'un `Variant`). Une violation est une panique, donc un défaut du portage
   détecté, jamais un comportement indéfini.
3. Un destructeur exécute le corps du destructeur C++, puis vide ses membres dans l'ordre
   inverse de leur déclaration, en sortant chaque valeur de sa cellule (`take`). La valeur
   laissée ne détient rien.
4. Une référence `&T` vers un objet ne s'obtient que par un emprunt (`GdRef`) ou un
   `Ref<T>` vivant. Les accesseurs rendent des copies, jamais des références dans l'objet.
5. **Provenance** : pour descendre vers une classe dérivée, ou pour confier l'objet à un
   `Variant` ou à une poignée, on part de l'adresse complète de l'objet (`Object::as_ptr`),
   jamais d'une référence `&Object` (Miri le refuse).
6. Une fonction qui peut libérer l'objet sans le relire ensuite (le `free` de `callp`)
   prend un pointeur ou une poignée, pas `&self`.
7. Le verrou de débogage du C++ (`_lock_index`) est gardé tel quel. Le compteur d'emprunts
   (§ 5) est distinct et existe dans toutes les compilations.
8. Le code `unsafe` reste dans le noyau ; chaque bloc porte un commentaire `SAFETY:`. Les
   tests du noyau passent sous Miri (Stacked Borrows et Tree Borrows).
9. `ClassDB` est unique et global, derrière un verrou lecture / écriture comme en C++.

### 5. Poignées et durée de vie (réentrance)
- Une poignée `Gd<T>` (identifiant et pointeur) retrouve son objet par ObjectDB. Son
  emprunt (`GdRef`) **garde la mémoire** de l'objet.
- Un objet détruit pendant qu'il est emprunté l'est au moment du C++ (notifications,
  destructeurs, sortie d'ObjectDB, messages d'erreur). Seule la libération de la mémoire
  attend la fin du dernier emprunt.
- Ainsi un récepteur de signal peut lire, modifier ou détruire l'émetteur, comme en C++,
  sans comportement indéfini en Rust.

### 6. RefCounted et Ref<T>
- Compteurs identiques au C++ : `refcount` et `refcount_init`, compensation d'`init_ref`,
  `reference()` qui échoue à 0.
- `Ref<T>` prend le nouvel objet avant de relâcher l'ancien. Sa dernière référence
  supprime l'objet par la table de classe.
- `memnew` d'une classe dérivée de `RefCounted` rend un `Ref<T>`.

### 7. MethodBind, ClassDB, ptrcall
- Ce que le C++ produit par modèles (`MethodBindT<P...>`), une macro le produit, jusqu'au
  plus grand nombre d'arguments que lie le moteur : types et métadonnées des arguments,
  valeurs par défaut, appel générique, `ptrcall`, appel validé, empreinte.
- **Appel générique**, comme le C++ :
  - en debug, trop ou trop peu d'arguments est une erreur ;
  - un argument du mauvais type est signalé, **mais la méthode s'exécute quand même avec la
    valeur convertie** ;
  - les arguments sont convertis du dernier au premier (ordre du binaire GCC de référence),
    si bien que l'erreur nomme le premier argument faux ;
  - sans debug, rien n'est contrôlé.
- **`ptrcall`** : les encodages de `PtrToArg`, mesurés octet par octet.
- **Empreinte de compatibilité** : identique à celle du moteur pour les 66 méthodes
  d'`Object` et de `RefCounted`.
- Méthodes variadiques (sans `ptrcall`), statiques, virtuelles (le script d'abord, puis
  l'extension, trouvée par l'empreinte).

### 8. Signaux et Callable
- Les connexions sont des données des deux objets : la table des signaux de l'émetteur et
  la liste des connexions de la cible. La destruction de l'un les retire de l'autre.
- Une émission copie ses connexions avant d'appeler. Un récepteur devenu invalide est sauté
  sans erreur.
- `CONNECT_ONE_SHOT` et `CONNECT_REFERENCE_COUNTED` se comportent comme en C++.
- Un `Callable` retrouve et emprunte son objet à chaque appel.

### 9. Propriétés
- Écrire une propriété appelle son accesseur. Avec une valeur d'un autre type,
  **l'accesseur s'exécute quand même**, avec la valeur convertie, et seul le code de retour
  le signale. `Object::set` / `get` suivent l'ordre du C++ : script, extension,
  propriétés natives, `script`, `metadata/`, `_set` / `_get`.

### 10. Ce qui est indéfini en C++ et défini ici
RULES § 2 l'autorise si une ADR le documente. Par l'acceptation de cette ADR :

| situation | C++ | portage |
|---|---|---|
| objet détruit pendant qu'une de ses méthodes s'exécute, ou pendant un emprunt | la mémoire est libérée : relire `this` est indéfini | la mémoire attend la fin de l'emprunt ; une relecture voit les membres vidés |
| objet détruit passé en argument objet | lecture par le pointeur périmé | trouvé par ObjectDB : null, argument invalide |
| case d'ObjectDB hors du tableau (identifiant corrompu) | écriture hors limites | arrêt du programme (ADR-0024) |
| argument manquant sans debug | lecture hors limites des valeurs par défaut, arrêt (`CRASH_BAD_INDEX`) | même arrêt, même message |

Ce qui reste une erreur du projet, comme en C++ : deux fils qui modifient le même objet en
même temps (voir § 11).

### 11. Fils d'exécution : choix de l'utilisateur
Le compteur d'emprunts (§ 5) peut être simple ou atomique. Mesuré :
- compteur simple : 0,3 ns par emprunt ;
- compteur atomique : environ 15 ns par emprunt.

Un accès vérifié par une poignée passerait ainsi de 8,5 ns à environ 23 ns.

| option | ce qu'elle garantit | coût |
|---|---|---|
| **T1** | compteur simple ; les poignées restent sur un fil, un accès depuis un autre fil passe par un chemin `unsafe`, avec la même responsabilité qu'en C++ | aucun |
| **T2** | compteur atomique ; la mémoire d'un objet survit à tout emprunt, quel que soit le fil (les membres restent sans verrou, comme en C++) | ~15 ns par accès par poignée |

**Choix de l'utilisateur (2026-12-13) : T2**, comme recommandé. Le surcoût ne touche que
les accès par poignée : un appel de script coûte déjà bien davantage, et le code interne du
moteur travaille par références empruntées. Le compteur d'emprunts du portage est donc
atomique (le prototype garde le compteur simple qu'il a mesuré).

### 12. Coûts mesurés (même machine, `-O2`)

| opération | temps |
|---|---|
| `ObjectDB::get_instance`, C++ | 8,1 ns |
| `ObjectDB::get_instance`, Rust | 8,3 ns |
| méthode appelée par une poignée (recherche, appel, fin de l'emprunt) | 8,2 ns |
| appel direct par une référence | 0,3 ns |

## Options écartées
- **Emprunt vérifié sur tout l'objet** (`&mut self` pendant une méthode, à la manière de
  `RefCell`) : un récepteur qui relit l'émetteur, permis en C++, provoque une panique
  (démontré par un test). Le comportement observable change.
- **Méthodes `&self` sans garder la mémoire** : détruire l'objet pendant l'une de ses
  méthodes est un comportement indéfini en Rust. Miri l'a détecté (mutations de l'étape 5).
- **Pointeurs « gros »** (objets-traits) : un `Object *` doit rester un pointeur de
  8 octets (`Variant`, GDExtension). D'où les pointeurs fins avec une table de classe.
- **Constructeurs Rust qui rendent une valeur** : l'objet serait déplacé après son
  inscription dans ObjectDB. D'où la construction en place.
- **`Rc` / `Arc` pour `RefCounted`** : ils n'ont ni `refcount_init`, ni l'annulation par
  `predelete_handler`, ni un `Ref<T>` de la taille d'un pointeur. Les compteurs du C++ sont
  gardés.

## Preuves (résumé ; détail dans `port/pilot/ADR-0008.md`)

| étape | oracle | résultat |
|---|---|---|
| 1. dispositions | autonome (en-têtes) | `Variant`, `ObjData`, `ObjectID`, `Callable`, `Signal` identiques, deux précisions |
| 2. ObjectDB | autonome, vrai `object.cpp` | mêmes `ObjectID`, états, erreurs ; mutations 11/11 ; stress à 8 fils |
| 3. RefCounted, Ref<T>, Object | autonome, vrai `ref_counted.cpp` ; code lu pour `Object` | mêmes compteurs et destructions ; mutations 10/11 et 10/11 (survivantes équivalentes) |
| 4. Variant réduit | autonome, vrai `variant.cpp` | 6 000 opérations identiques ; mutations 9/10 (survivante équivalente) |
| 5. réentrance | code lu, Miri | 8 tests (6 scénarios, poignées, option écartée) sans comportement indéfini ; mutations 10/10, dont 4 par Miri seul |
| 6. MethodBind, ClassDB, signaux, propriétés | scripts GDScript sur le moteur de référence ; autonome pour `ptrcall` | 66 empreintes, 16 `MethodInfo`, 25 appels `callv`, 22 étapes de signaux, 13 de propriétés identiques ; mutations 18/18, 10/10, 5/5, 8/8 |

Tous les tests du prototype passent dans les configurations debug, release, double
précision et `dev`. Les tests ciblés passent aussi sous Miri. Les trois tests aléatoires de
6 000 opérations et le test de stress à 8 fils y sont trop lents (le test aléatoire de 4 000
opérations passe).

## Mesure du cycle de vie avec le moteur complet
Elle n'est pas nécessaire avant l'acceptation :
- l'ordre entre les classes C++ (constructeurs du parent à l'enfant, destructeurs à
  l'inverse) est garanti par le langage, et l'ordre des notifications est une boucle lue
  dans `object.cpp` ;
- ce que voit un script a été mesuré par les oracles GDScript (`PREDELETE` puis
  `PREDELETE_CLEANUP` reçus par le script, ordre des récepteurs).

Le portage de l'unité `core/object/object` ajoutera, par sa procédure normale, des cas au
module d'oracle C++ pour l'ordre des notifications classe par classe.

## Laissé au portage des unités
Les mécanismes sont validés ; restent à porter, avec leurs propres preuves :
- la forme personnalisée de `Callable` (`CallableCustom`, arguments liés) et
  `CONNECT_DEFERRED` (la file de messages) ;
- les propriétés indexées, `_set` / `_get`, `script` et `metadata/` ;
- la lecture d'une méthode ou d'un signal comme propriété ;
- les autres types du `Variant` ;
- les énumérations passées en argument comme entiers ;
- les instances de script et de GDExtension, les liaisons d'instance, les métadonnées ;
- le vrai `StringName` (le prototype utilise un remplaçant fondé sur `String`).

## Conséquences (ADR acceptée)
1. La barrière d'ADR-0021 s'ouvre. Les 12 unités retenues se portent par la procédure
   `port-unit`, dans l'ordre de leurs dépendances (`object_id`, puis `object` et
   `ref_counted`, `class_db`, `method_bind`, puis `variant` et la suite), avec
   `core/os/thread` et `core/os/spin_lock` d'abord.
2. Les règles du § 4 et les définitions du § 10 s'appliquent à ces unités et à toutes les
   classes du moteur.
3. `gd-pilot-object` reste la référence jusqu'à ce que les unités le remplacent ; il est
   alors retiré.
