# CARTOGRAPHIE ET FEUILLE DE ROUTE — Godot → Rust

> Document d'analyse (écrit à la main, mis à jour quand la stratégie change).
> L'avancement **vivant** est dans `port/STATUS.md` (généré). Les données brutes sont
> dans `port/inventory/*.json` (générées par `python3 port/tools/port.py scan`).
> Chiffres ci-dessous : scan du 2026-12-08, référence Godot 4.8-rc,
> commit `3977c58c202fc13f62a41b0899656714d87844d7`.

## 1. Taille du chantier

| | |
|---|---|
| Unités de portage (paire `.h`/`.cpp` + `.inc`/`.compat.inc` rattachés) | **2 658** |
| Lignes non vides hors `thirdparty/` | **1 467 179** |
| dont C/C++/ObjC | 1 364 673 (1 938 unités) |
| dont shaders GLSL du moteur | 32 360 (139 unités) |
| dont « glue » plateforme Java/Kotlin/JS | 58 824 (263 unités) |
| dont logique de build Python/SCons (générateurs) | 11 322 (318 unités) |
| Bibliothèques tierces (`thirdparty/`) | 69 bibliothèques, **2 799 690** lignes |
| Tests C++ doctest | 215 fichiers, **1 385 `TEST_CASE`**, 1 375 `SUBCASE` |
| Tests de scripts GDScript (`modules/gdscript/tests/scripts`) | **703** scripts avec sortie attendue |
| API documentée (`doc/classes`, `modules/*/doc_classes`) | **1 112 classes**, 25 277 éléments (méthodes, propriétés, signaux, constantes, opérateurs, constructeurs) |

Par couche (LOC non vides) :

| couche | unités | LOC | rôle |
|---|---:|---:|---|
| core | 270 | 151 143 | types de base, Variant, Object/ClassDB, String, conteneurs, IO, ressources, GDExtension |
| servers | 361 | 175 855 | rendu (138 k à lui seul), audio, physique (API), affichage, texte (API), XR, navigation (API) |
| scene | 370 | 277 741 | Node/SceneTree/Viewport, 2D, 3D, GUI, ressources, animation |
| modules | 580 | 256 192 | GDScript, physique Godot/Jolt, text_server_adv/fb, glTF/FBX, formats d'image, réseau, OpenXR, C# … |
| drivers | 152 | 106 326 | Vulkan, GLES3, D3D12, Metal, audio (ALSA, Pulse, WASAPI, CoreAudio…), SDL, AccessKit |
| platform | 489 | 174 058 | linuxbsd (X11/Wayland), windows, macos, android, ios, visionos, web |
| editor | 430 | 319 506 | éditeur complet (+ parties éditeur des modules) |
| main | 6 | 6 358 | boucle principale, arguments, splash, performance |

## 2. La structure réelle du code (ce que dit le graphe)

L'outil construit trois graphes à partir des `#include` (fichiers suivis par git
uniquement, includes `#ifdef TOOLS_ENABLED` séparés) :

1. **Graphe d'interface** (includes depuis les en-têtes) : c'est presque un DAG.
   Un seul cycle, de 9 unités — **le noyau objet** :
   `core/object/{object, class_db, method_bind, method_bind_common}` +
   `core/variant/{variant_internal, variant_caster, binder_common, method_ptrcall, type_info}`.
   Ces 9 unités se conçoivent ensemble (ADR-0008, modèle objet).
2. **Graphe d'implémentation** (includes depuis les `.cpp`) : fortement cyclique à
   l'intérieur de chaque couche. 57 cycles, dont 3 géants :
   - **core** : 163 unités / 100 k LOC (tout le cœur s'appelle mutuellement) ;
   - **scene** : 109 unités / 110 k LOC ;
   - **editor** : 212 unités / 216 k LOC ;
   - puis servers/rendering (33), drivers/gles3 (14), modules/gdscript (12), jolt (31)…
   Conséquence : **une couche = une crate** pour core, servers, scene, editor (Rust
   interdit les cycles entre crates, pas entre modules d'une crate). À l'intérieur d'un
   cycle, on avance dans l'ordre du graphe d'**interface** (`iface_depth`) ; ce qu'une
   unité attend d'une unité ultérieure du cycle est déclaré `@godot-wait` (ADR-0019).
3. **Inversions de couche** : 195 arêtes où une couche basse appelle une couche haute
   (`port/inventory/layer_inversions.json`). Exemples : `core/io/resource_loader.cpp →
   servers/rendering/rendering_server`, `core/io/resource_format_binary.cpp →
   scene/resources/packed_scene`, `servers/audio/audio_server.cpp →
   scene/resources/audio/audio_stream`, `servers/display/display_server.cpp →
   drivers/vulkan/…`, `platform/* → editor/export/*`. En Rust elles deviennent des
   **points d'extension explicites** (traits enregistrés au démarrage, exactement comme
   Godot enregistre déjà ses singletons), cf. ADR-0004. Elles sont exclues du graphe de
   portage et chacune doit être fermée (hook porté des deux côtés + test d'intégration).

Le graphe de portage (interface + implémentation, sans inversions ni includes éditeur)
donne **24 vagues** topologiques et l'ordre de démarrage ci-dessous.

## 3. Par où commencer : le noyau `core` (ordre exact)

Le cycle d'implémentation de `core` (163 unités) se traverse par profondeur
d'interface. Chaque ligne ne dépend (en interface) que des lignes au-dessus :

| étape | unités (préfixe `core/` omis) | LOC |
|---:|---|---:|
| 0 | error/error_list · object/method_bind_common · os/keyboard · variant/variant_caster | 1 618 |
| 1 | typedefs · crypto/crypto_core | 699 |
| 2 | error/error_macros · math/math_defs · math/math_funcs_binary · os/mutex · os/rw_lock · string/char_utils · templates/{bit_field, pair, sort_list} | 1 932 |
| 3 | math/math_funcs · os/memory · os/{safe_binary_mutex, semaphore, thread_safe} · input/input_enums · templates/{safe_refcount, self_list, sort_array, span} | 2 701 |
| 4 | math/random_pcg · os/{condition_variable, thread} · string/print_string · templates/{hashfuncs, list, rb_map, rb_set} · io/delta_encoding · variant/{array, variant_pools} | 4 688 |
| 5 | math/{color, vector2, vector2i, vector3i, vector4, vector4i} · object/object_id · os/spin_lock · templates/{a_hash_map, cowdata, hash_map, hash_set, rid} | 5 339 |
| 6 | math/{rect2, rect2i} · templates/{lru, vector} · object/class_db (noyau) | 3 616 |
| 7 | string/ustring · templates/local_vector · math/{transform_2d, delaunay_2d, triangulate} · io/compression | 7 272 |
| 8 | math/vector3 · string/{string_name, string_buffer, string_builder} · variant/dictionary · io/{ip_address, remote_filesystem_client} · os/shared_object · templates/paged_allocator | 3 084 |
| 9 | math/{plane, projection, quaternion, geometry_2d} · string/node_path · variant/callable · config/engine · core_string_names · profiling · extension/gdextension_special_compat_hashes | 5 975 |
| 10–12 | math/{aabb, basis, transform_3d, delaunay_3d, face3} | 3 280 |
| 13 | **variant/variant** · math/geometry_3d | 5 550 |
| 14–17 | noyau objet (cycle d'interface) : object/{object, method_bind, property_info, method_info, script_instance, message_queue, gdtype} · variant/{binder_common, method_ptrcall, type_info, variant_internal, callable_bind, variant_callable, native_ptr, typed_array} · doc_data · os/midi_driver · io/{ip, resource_loader_constants} | 9 673 |
| 18 | object/{ref_counted, callable_mp, worker_thread_pool} · config/project_settings · io/resource_uid · os/{main_loop, time} | 4 686 |
| 19 | io/{file_access, dir_access, resource, marshalls, logger, stream_peer, net_socket} · string/{regex, translation_domain, plural_rules} · math/expression · debugger/{engine_debugger, engine_profiler, remote_debugger_peer} · extension/gdextension_loader · object/script_backtrace | 9 737 |
| 20 | io/{resource_loader, resource_saver, image, json, file_access_pack, file_access_memory, file_access_compressed, file_access_encrypted, zip_io} · os/os · object/script_language · string/translation · variant/variant_parser · input/input_event · extension/gdextension · … | 19 241 |
| 21–23 | core_bind · input/{input, input_map, shortcut} · io/{config_file, image_loader, resource_importer, stream_peer_tcp…} · string/translation_server · extension/gdextension_manager · debugger/* | 11 088 |

Hors cycle (51 k LOC, vagues 0–7, parallélisables dès que leurs dépendances sont là) :
`variant/{variant_op, variant_call, variant_construct, variant_setget, variant_utility…}`,
`math/{a_star, bvh*, convex_hull, quick_hull, dynamic_bvh, triangle_mesh…}`,
`io/{resource_format_binary, http_client*, packet_peer*, pck_packer, xml_parser…}`,
`crypto/*`, `core_constants`, `templates/{rid_owner, command_queue_mt, …}`,
données (`string/ucaps`, `string/locales`, `input/default_controller_mappings`), puis
`register_core_types` en dernier.

Le noyau objet (cycle d'interface des étapes 14–17, plus `variant/variant`,
`object/ref_counted`, `variant/callable`, et `object/method_bind_common`,
`variant/variant_caster`, `object/class_db` placés plus haut par leurs en-têtes) est
**retenu** par `port/gates.toml` tant qu'ADR-0008 n'est pas acceptée (ADR-0021) : il se
porte après le pilote, quelle que soit sa ligne dans la table.

`python3 port/tools/port.py next` donne à tout instant la liste exacte des unités
prêtes, triée selon cet ordre.

## 4. Phases et jalons (critères de sortie vérifiables)

Chaque phase a un **jalon d'intégration V4** en plus de la vérification unité par unité.

### Phase 0 — Infrastructure (FAIT pour l'essentiel, voir JOURNAL)
Inventaire, graphe, outil `port.py`, règles, skills, hooks, oracle C++ compilé,
workspace Rust, crate `gd-parity`, unité pilote `core/error/error_list`.
Module C++ d'oracle opérationnel (`port/oracle/cpp_modules`), CI Rust écrite.
Reste : build oracle `precision=double`, CI qui construit l'oracle et régénère les goldens.

### Phase 1 — Core (151 k LOC, crate `gd-core`)
Ordre : §3. Points durs : `Variant` (opérateurs × types : matrice complète générée par
l'oracle), `String` (UTF-32, toutes les méthodes, formatage des flottants = grisu2),
`Object`/`ClassDB`/`MethodBind` (ADR-0008), `Resource*`, `GDExtension` (ABI C exacte,
ADR-0010).
**Jalon M1** : tous les `TEST_CASE` de `tests/core/**` (≈ 60 % des tests C++) passent
en Rust ; matrice Variant identique ; `var_to_bytes`/`bytes_to_var`/`var_to_str`
identiques sur un corpus ; chargement d'un `.res` binaire et d'un `.tres` identiques
(en lecture comme en écriture, octet par octet).

### Phase 2 — Servers « API » + implémentations sans GPU (crate `gd-servers`)
Ordre interne donné par les vagues : texte (API), audio (serveur + effets, mixage
bit à bit), physique 2D/3D (API), navigation (API), display (headless), movie_writer,
rendering_server (API, `RenderingServerDefault`, dummy), RenderingDevice (abstraction).
**Jalon M2** : moteur headless capable de faire tourner des serveurs dummy ; mixage
audio identique échantillon par échantillon sur un corpus.

### Phase 3 — Scene (278 k LOC, crate `gd-scene`) + GDScript (module prioritaire)
`scene/main` (Node, SceneTree, Viewport, Window) → `scene/resources` (PackedScene,
formats .tscn/.tres) → 2d / 3d / gui / animation. En parallèle, `modules/gdscript`
(42 k LOC : tokenizer, parser, analyzer, compiler, VM, tokenizer binaire `.gdc`) car il
ne dépend que de core (136 arêtes) + un peu de scene/servers.
**Jalon M3** : les 703 tests `modules/gdscript/tests/scripts` produisent exactement les
`.out` attendus ; un projet headless réel (logique + physique + animation) donne la même
trace d'exécution que le C++ frame par frame.

### Phase 4 — Modules (580 unités, une crate par module)
Très parallélisable (chaque module est un îlot). Priorités : physique Godot 2D/3D,
text_server_fb puis text_server_adv (dépend de harfbuzz/ICU/freetype → piste thirdparty),
formats d'image/son, glTF/FBX, navigation, réseau (ENet, WebSocket, WebRTC, multiplayer),
noise, CSG, gridmap/tilemap, visual_shader, OpenXR/WebXR, mono (C#).
**Jalon M4** : `--doctool` produit une référence d'API identique à `doc/classes`.

### Phase 5 — Rendu, drivers et plateformes
`servers/rendering` (renderer_rd : forward+, mobile ; shaders GLSL réutilisés à
l'identique, ADR-0007) puis drivers Vulkan → GLES3 → D3D12 → Metal ; audio ; SDL ;
plateformes linuxbsd → windows → macos → android → ios → web → visionos.
**Jalon M5** : rendu image par image identique (Movie Maker, `--write-movie`, scènes
de démonstration) sur linuxbsd/Vulkan et GLES3 ; exports fonctionnels.

### Phase 6 — Éditeur (320 k LOC, crate `gd-editor`)
Cycle de 212 unités traversé par profondeur d'interface. Import (`.import`, `.godot/`
cache identiques), inspecteur, docks, éditeurs 2D/3D/script/shader, export, project manager.
**Jalon M6** : ouverture, import et export de projets réels donnent des fichiers
identiques à l'éditeur C++.

### Phase 7 — main, jeux en Rust, remplacement final
`main/` (arguments, boucle, splash), API de jeu Rust (ADR-0009), modèles d'export Rust,
compatibilité C#/GDExtension finale. **Jalon M7 (fin)** : la CI d'origine
(`.github/workflows/*`) passe avec le binaire Rust ; voir RULES §8.

### Piste transverse — Bibliothèques tierces (`port/THIRDPARTY.md`)
Démarre en phase 1 (zlib, zstd, brotli, minizip, pcre2, grisu2, mbedtls) et suit les
phases. Chaque bibliothèque : solution Rust choisie par ADR + tests de parité.

## 5. Parallélisation

- Phase 1 : le cycle core est séquentiel par étape §3 mais chaque étape contient 4 à
  20 unités indépendantes → plusieurs sessions en parallèle via `claim`.
- À partir de la phase 2, les crates de modules, drivers et plateformes sont des îlots :
  autant de sessions que de modules dont les dépendances sont prêtes.
- Les scripts d'oracle et goldens d'une unité peuvent être écrits **avant** son portage
  (tâche idéale pour une session secondaire).

## 6. Surfaces de compatibilité à garantir (checklist globale)

1. Formats : `project.godot`, `.tscn/.tres` (texte), `.scn/.res` (binaire), `.import`,
   `.godot/imported/*`, `.pck`/`.zip` (PCK), `.gdc` (tokens GDScript), `.uid`,
   `extension_list.cfg`, `.gdextension`, `override.cfg`, traductions `.po/.mo/.translation`.
2. Langages : GDScript (syntaxe, sémantique, erreurs, avertissements), shaders Godot
   (`shader_language` → GLSL identique), C# (glue mono), expressions (`Expression`).
3. ABI : GDExtension (`core/extension/gdextension_interface.json`, hashes de compat
   `gdextension_special_compat_hashes`), `extension_api.json` identique (`--dump-extension-api`).
4. Protocoles : débogueur distant (éditeur ↔ jeu), LSP GDScript, multiplayer/ENet,
   formats réseau `marshalls`.
5. Ligne de commande : toutes les options de `main/main.cpp`.
6. Comportement temps réel : ordre des notifications, `_process`/`_physics_process`,
   interpolation physique, ordre des signaux.

## 7. Risques identifiés et parades

| risque | parade |
|---|---|
| Modèle objet C++ (pointeurs bruts, `memdelete`, héritage multiple) difficile en Rust | ADR-0008 : noyau `unsafe` audité, invariants documentés, tests de stress ; pilote dédié ; unités retenues par `port/gates.toml` jusqu'à son acceptation (ADR-0021) |
| Flottants non bit-identiques (FMA, ordre, libm) | ADR-0006 ; comparaison bit à bit systématique ; mêmes fonctions libm |
| Bibliothèques tierces énormes (ICU 392 k, Vulkan headers 363 k, freetype, harfbuzz, mbedtls) | ADR-0007 : crates Rust prouvées équivalentes, sinon portage, jamais d'approximation |
| Taille (1,47 M LOC + 2,8 M tiers) | pipeline automatisé, unités fines, parallélisme, preuves invalidées automatiquement |
| Dérive de la référence Godot | commit figé ; montée de version = ADR + rescan + diff des unités touchées |
