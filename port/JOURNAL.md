# JOURNAL des sessions

Une entrée par session (la plus récente en bas). Format :
`## AAAA-MM-JJ — <session> — <sujet>` puis des puces : fait / bloqué / prochaine étape.
Ce journal est ce qu'une nouvelle session lit pour reprendre le fil : être précis
(fichiers, commandes, unités), pas de prose vague.

## 2026-12-08 — session initiale — cartographie et pipeline
- Fait : inventaire complet du C++ (`port.py scan`) : 2 658 unités, 1,47 M LOC hors tiers,
  69 bibliothèques tierces (2,8 M LOC), 1 385 TEST_CASE, 703 tests GDScript, 1 112 classes.
- Fait : analyse de graphe (interface/implémentation/inversions) → ordre de portage
  (`port/ROADMAP.md` §3), 24 vagues, 3 cycles géants (core 163, scene 109, editor 212),
  noyau objet (cycle d'interface de 9 unités), 195 inversions de couche.
- Fait : règles (`port/RULES.md`), 13 ADR, outil `port/tools/port.py`, skills
  (`port-status`, `port-unit`, `port-oracle`, `port-review`), hooks Claude (brief au
  démarrage, STATUS à la fin), hook git pre-commit, CI Rust, workspace `rust/`
  (`gd-core`, `gd-parity`), oracle GDScript (`port/oracle/`).
- Fait : compilation de l'oracle C++ (`scons platform=linuxbsd target=editor tests=yes compiledb=yes`).
- Pilote : `core/error/error_list` (voir statut dans STATUS.md) ; `core/string/ustring`
  contient seulement `ttrc!` (in_progress, normal : cycle core).
- Prochaine étape : ADR-0008 (modèle objet) à prototyper ; continuer core étape 0–3
  (`port.py next`) ; module C++ d'oracle pour les internes ; décisions tierces de phase 1
  (zlib, zstd, brotli, minizip, pcre2, grisu2, mbedtls).
