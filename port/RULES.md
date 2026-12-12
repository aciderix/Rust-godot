# RÈGLES DU PORTAGE GODOT → RUST (obligatoires, non négociables)

Ces règles s'appliquent à **tout agent, toute session, tout humain**. Un travail qui
viole une règle n'est pas « presque fini » : il est **non conforme** et doit être
corrigé ou retiré. En cas de doute, la règle la plus stricte s'applique.

## 0. Objectif

Réécrire **l'intégralité** du moteur Godot (référence : le code C++ de ce dépôt,
commit figé dans `port/inventory/summary.json` → `godot_commit`) en Rust, de sorte que :

1. le moteur entier (core, servers, scene, modules, drivers, platform, editor, main)
   soit en Rust ;
2. les projets Godot existants (`project.godot`, `.tscn/.tres/.res/.scn`, `.import`,
   `.godot/`, `.pck`, GDScript, shaders Godot, C#, GDExtension) fonctionnent **à
   l'identique** ;
3. les jeux puissent aussi être écrits **et exportés** en Rust (ADR-0009).

## 1. Interdictions absolues

1. **Interdit de rogner** : aucune fonctionnalité, option, branche de code, cas
   d'erreur, message d'erreur, avertissement, paramètre, propriété, signal, constante,
   plateforme ou format de fichier de Godot ne peut être omis, simplifié ou « reporté
   à plus tard » dans une unité marquée `ported`/`verified`.
2. **Interdit le travail partiellement équivalent** : une unité n'est jamais déclarée
   finie si un seul symbole de sa checklist n'est pas porté. Pas de `todo!()`,
   `unimplemented!()`, `FIXME`, `XXX`, `@godot-stub` dans une unité `ported` (l'outil
   le détecte et refuse le statut).
3. **Interdit de modifier un golden à la main**, de « régénérer jusqu'à ce que ça
   passe », d'affaiblir une assertion, de remplacer une comparaison exacte par une
   tolérance, ou de désactiver/ignorer un test pour obtenir du vert.
4. **Interdit d'écrire un statut à la main.** Le statut est **dérivé** des faits par
   `port/tools/port.py` (voir §4). `port/STATUS.md` est généré.
5. **Interdit de modifier le code C++ de référence** (core/, servers/, scene/, …) sauf
   ADR explicite. C'est l'oracle : il doit rester identique au commit de référence.
   Seul ajout autorisé : `port/oracle/` (scripts/modules d'oracle, hors arbre moteur).
6. **Interdit de remplacer une bibliothèque tierce par une « équivalente » non
   prouvée** (voir `port/THIRDPARTY.md`, ADR-0007).
7. **Interdit d'inventer un comportement** : si le comportement C++ n'est pas clair,
   on le **mesure** avec l'oracle, on ne le devine pas.

## 2. Ce que « équivalent » veut dire (trait pour trait, ou mieux)

Pour chaque unité, le Rust doit produire **les mêmes résultats observables** que le C++ :

- mêmes valeurs de retour, **bit à bit** pour les flottants (même ordre d'opérations,
  pas de FMA implicite, mêmes fonctions libm ; voir ADR-0006) ;
- mêmes effets de bord, même ordre d'appels/signaux/notifications ;
- mêmes erreurs : chaque `ERR_FAIL_*`, `ERR_PRINT`, `WARN_PRINT`, `CRASH_COND` a son
  équivalent Rust avec **le même message** et le même chemin de sortie ;
- mêmes formats octet par octet (sérialisation, fichiers, réseau, ABI GDExtension) ;
- même API publique (classes, méthodes, propriétés, signaux, constantes, valeurs par
  défaut, hints) telle que vue par ClassDB / `extension_api.json` ;
- `precision=single` **et** `precision=double` (feature `double-precision`).

« **ou mieux** » est autorisé **uniquement** pour ce qui n'est pas observable par un
projet : performance, mémoire (statistiques mémoire visibles des scripts : ADR-0020),
absence de comportement indéfini. Un crash/UB C++ peut
devenir une erreur propre en Rust **si et seulement si** une ADR le documente. Toute
différence observable — même une « correction de bug » — exige une ADR et doit rester
compatible avec les projets existants.

## 3. Correspondance code ↔ code (traçabilité)

- Arborescence miroir : `core/math/vector2.cpp` → `rust/crates/gd-core/src/math/vector2.rs`.
- Chaque fichier Rust porte `// @godot-unit: <unité>` (ex. `core/math/vector2`).
- Chaque symbole C++ porté est annoté **à l'endroit du code Rust** :
  `// @godot-symbol: <id>` avec l'id exact de `port/units/<slug>/symbols.json`.
- Un symbole sans équivalent Rust (ex. constructeur de copie implicite rendu
  inutile par `Copy`) : `// @godot-na: <id> -- <raison> (ADR-xxxx)`. La référence à une
  ADR est **obligatoire** ; l'outil refuse sinon.
- Chaque `TEST_CASE` C++ de l'unité est porté dans le fichier de test de l'unité avec
  `// @godot-test: <nom exact du TEST_CASE>` et **tous** ses `SUBCASE`/`CHECK`.
- Un symbole (ou `TEST_CASE`) qui ne peut pas encore être porté parce que son C++ appelle
  une unité ultérieure du même cycle : `// @godot-wait: <id> -- <unité>[, …]`, ou
  `<unité>{<symbole>; …}` pour n'attendre que les symboles appelés (ADR-0029) ; un stub
  provisoire nomme aussi ce qu'il attend : `// @godot-stub: <unité> -- <explication>`
  (ADR-0019). Ni l'un ni l'autre ne compte comme porté.
- Nommage : ADR-0005 (mécanique, pas de créativité).
- Les commentaires de doc C++ utiles sont conservés.

## 4. Cycle de vie d'une unité (statuts dérivés, jamais déclarés)

| statut | condition (calculée par `port.py`) |
|---|---|
| `todo` | rien n'existe |
| `claimed` | `port/claims/<slug>.toml` existe (réservation, commitée et poussée) |
| `in_progress` | du Rust porte `@godot-unit` mais la checklist n'est pas couverte |
| `ported` | 100 % des symboles couverts, 100 % des `TEST_CASE` C++ mappés, 0 placeholder |
| `verified` | `ported` + `port/units/<slug>/evidence.json` frais (hash = sources Rust + checklist + goldens actuels, et sources des unités non portées de son cycle dont elle dépend, ADR-0029), ≥ 1 test, 0 échec |

Toute modification ultérieure du Rust, de la checklist ou des goldens **invalide
automatiquement** la preuve : l'unité retombe en `ported` jusqu'au prochain `verify`.

Une unité `in_progress` est dite **en attente** (qualificatif calculé, ADR-0019) quand
tout ce qui lui manque est déclaré `@godot-wait`/`@godot-stub` vers des unités de son
cycle pas encore portées. Elle n'est pas finie, mais les unités de son cycle qui en
dépendent peuvent démarrer ; quand ce qu'elle attend est porté (l'unité entière, ou les
symboles nommés : ADR-0029), elle est « à reprendre ».

Une unité listée dans `port/gates.toml` sous une ADR pas encore acceptée est **retenue**
(ADR-0021) : `next` ne la propose pas et `claim` la refuse, sauf `--override-gate`,
réservé au pilote qui fait accepter cette ADR (aujourd'hui : le noyau objet, ADR-0008).

## 5. Niveaux de vérification (tous obligatoires selon ce qui s'applique)

- **V1 — Couverture de symboles** : checklist clang (`port.py symbols`) 100 % couverte.
- **V2 — Tests C++ portés** : chaque `TEST_CASE` de `tests/` et `modules/*/tests/`
  associé à l'unité est réécrit en Rust, assertions identiques.
- **V3 — Oracle différentiel** : goldens générés par le moteur C++ (`port/oracle/`)
  couvrant l'API de l'unité, y compris cas limites (NaN, ±0, ±inf, vides, bornes,
  entrées invalides et messages d'erreur). Le test Rust compare **exactement**.
- **V4 — Intégration** (par jalon, voir ROADMAP) : suite `modules/gdscript/tests/scripts`
  (703 scripts + sorties attendues), chargement/sauvegarde de projets réels octet par
  octet, rendu image par image (Movie Maker, `--write-movie`, comparaison exacte),
  ABI GDExtension (`gdextension_interface.json`), `--doctool` identique.

## 6. Méthode de travail (résumé — détail dans le skill `port-unit`)

1. `python3 port/tools/port.py brief` puis `next` : choisir une unité **prête**.
2. `claim` → commit + push immédiat de la réservation.
3. Lire **tout** le C++ de l'unité (`.h`, `.cpp`, `.inc`, `.compat.inc`) et ses tests.
4. `symbols <unité>` → checklist. Écrire le script oracle, générer les goldens.
5. Porter. Annoter. Porter les tests. `coverage` jusqu'à 0 manque.
6. `verify <unité>` → preuve. `check` → OK. `status`.
7. Entrée dans `port/JOURNAL.md`, `release`, commit, push.

## 7. Règles de collaboration multi-sessions

- Une unité réservée par une autre session ne se touche pas (sauf réservation > 7 jours
  sans commit : la mentionner dans le journal avant de la reprendre avec `--force`).
- Toujours `git pull`/merge avant de commencer ; `STATUS.md` en conflit → le régénérer.
- Les décisions transverses passent par une ADR (`port/decisions/`), jamais par un choix
  local silencieux.
- Une découverte qui contredit la cartographie (dépendance manquante, cycle) :
  corriger l'outil `port.py`, relancer `scan`, noter dans le journal.

## 8. Définition de « fini » pour le projet

Le portage est fini quand : 100 % des unités (`port/inventory/units.json`) sont
`verified`, toutes les bibliothèques tierces ont une solution Rust validée
(`port/THIRDPARTY.md`), V4 passe sur toutes les plateformes, et le binaire Rust
remplace le binaire C++ sur la CI d'origine (tests, exports, projets de démonstration).
