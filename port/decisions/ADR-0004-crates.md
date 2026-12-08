# ADR-0004 — Crates par couche, inversions de couche par points d'extension

Statut : Accepté (2026-12-08)

## Contexte
`port/inventory/graph.json` (`crate_groups`) : les composants de core, servers, scene et
editor sont mutuellement cycliques **à l'intérieur** de leur couche ; les modules,
drivers et plateformes sont des îlots (sauf `drivers/metal` ↔ `modules/visionos_xr`).

## Décision
| crate | contenu (miroir des dossiers C++) |
|---|---|
| `gd-core` | `core/**` |
| `gd-servers` | `servers/**` |
| `gd-scene` | `scene/**` |
| `gd-mod-<nom>` | `modules/<nom>/**` (hors `editor/`) ; partie éditeur dans `gd-mod-<nom>-editor` |
| `gd-drv-<nom>` | `drivers/<nom>/**` |
| `gd-plat-<nom>` | `platform/<nom>/**` (code d'export → `gd-plat-<nom>-editor`) |
| `gd-editor` | `editor/**` |
| `gd-main` | `main/**` + binaire `godot` |
| `gd-parity` | support de tests (jamais une dépendance de production) |

- Une crate est créée au démarrage de sa première unité.
- Fonctionnalités optionnelles (modules désactivables `module_*_enabled`, `disable_3d`,
  `tools`, `tests`, plateformes) → features Cargo (ADR-0011).
- **Inversions de couche** (`layer_inversions.json`, 195 arêtes) : la couche basse expose
  un point d'extension (trait + registre, ou callback statique) que la couche haute
  remplit à l'initialisation — même mécanisme que les singletons/`register_*_types` de
  Godot. Le point d'extension est porté avec l'unité basse ; le test d'intégration qui
  prouve l'équivalence est rattaché à l'unité haute. Un point d'extension non encore
  rempli n'est **pas** un stub : il se comporte comme le C++ quand le module/serveur est
  absent (ex. `RenderingServer::get_singleton() == nullptr`).
