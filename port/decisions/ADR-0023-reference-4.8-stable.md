# ADR-0023 — Référence C++ : passer de 4.8-rc au tag officiel `4.8-stable`

Statut : Accepté (2026-12-12, décision de l'utilisateur sur recommandation). Exécution :
voir « Exécution » et le journal (suite 12).

## Contexte
- La référence figée (ADR-0001, `port/reference.toml`) est le commit `3977c58c2` du
  2026-12-07, version **4.8.0-rc**.
- Le dépôt officiel `godotengine/godot`, relu le 2026-12-12 (`git fetch` anonyme,
  `refs/remotes/upstream/master`), a depuis :
  1. publié **`4.8-stable`** : tag `4.8-stable` = commit `6b1d9928d` (2026-12-10) ;
  2. puis ouvert **4.9-dev** sur `master` (`51f9f28a8`, « Bump version to 4.9-dev ») :
     `master` = `f2547cfee` (2026-12-11).
- Impact mesuré avec `port.py impact <rév>` (ajouté par cette ADR : fichiers modifiés →
  unités, classées par statut) :

| cible | commits (1er parent) | fichiers | unités vérifiées / en cours touchées | core touché |
|---|---|---|---|---|
| `4.8-stable` (`6b1d9928d`) | 10 | 21 | 0 / 0 | aucun |
| `master` 4.9-dev (`f2547cfee`) | 103 | 211 | 0 / 0 | 10 unités `todo` (`aabb`, `array`, `dictionary`, `image`, `zip_io`, `pck_packer`, `resource_format_binary`, `worker_thread_pool`, `local_debugger`, `gdextension_manager`) + nouveaux fichiers `core/variant/type_helpers.{h,cpp}` |

- rc → stable : corrections dans `visual_shader`, `gdscript_vm`, exports macOS/Android,
  `subviewport_container`, `mesh_library`, un correctif de `xatlas`, `version.py`
  (`status = "stable"`, `docs = "4.8"`), le CHANGELOG. Rien du core, rien de porté.
- 4.9-dev : nouvelles API (ex. `AABB::distance_to`), dictionnaires typés étendus,
  `r128` 1.6.3 (correction de retenue dans `r128__umul128`), `enet` mis à jour : une
  cible mouvante, avec des changements d'API publique.

## Décision
1. Passer la référence au tag **`4.8-stable`** (`6b1d9928d`) : une version publiée est la
   bonne ancre pour la compatibilité avec les projets existants, et l'écart rc → stable ne
   touche aucune unité portée.
2. **Ne pas suivre `master`** (4.9-dev) : n'avancer que de version publiée en version
   publiée (4.8.x, puis 4.9-stable), chaque fois par ADR, avec `port.py impact`.

## Exécution (après acceptation)
1. Fusionner le commit `6b1d9928d` dans la branche du portage (les dossiers C++ ne
   divergent pas : le portage ne les modifie jamais) ; `port/reference.toml` →
   `godot_commit = "6b1d9928daae3867beddb1110a99468b4b09cf34"`, `version = "4.8.0-stable"`.
2. `port.py scan` (inventaire, cartographie), puis reconstruire l'oracle C++
   (`version_generated.gen.h` passe à `4.8.stable`).
3. Régénérer tous les goldens : leurs valeurs doivent être **identiques à l'octet**, seule la
   métadonnée `engine` change (`4.8.rc.custom_build` → `4.8.stable.custom_build`) — à
   contrôler par un diff qui ignore ce seul champ ; toute autre différence arrête la
   montée et devient une analyse d'unité.
4. Refaire les preuves (`port.py verify`) des unités vérifiées (les goldens ont changé de
   métadonnée), `check`, journal.

## Conséquences
- Les unités à porter ensuite (dont `core/version`) suivent `4.8-stable`.
- `port.py impact` sert à chaque future montée (et pour juger les correctifs officiels).
