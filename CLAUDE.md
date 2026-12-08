# Godot Engine → Rust : portage complet

Ce dépôt contient **le moteur Godot C++ de référence** (core/, servers/, scene/, modules/,
drivers/, platform/, editor/, main/, thirdparty/) **et** son portage en Rust (`rust/`),
piloté par le dossier `port/`.

## À faire au début de CHAQUE session
1. Lire `port/RULES.md` (obligatoire, non négociable : aucune fonctionnalité rognée,
   parité trait pour trait prouvée par l'oracle C++).
2. `python3 port/tools/port.py brief` — injecté automatiquement par le hook `SessionStart`
   au démarrage, à la reprise **et après chaque compression de contexte** : il contient les
   §1–2 de `port/RULES.md` (interdictions, équivalence), les notes de passation des
   réservations actives et la prochaine étape du journal. Il reste sous ~9 Ko (au-delà, la
   sortie d'un hook n'est plus injectée). Après une compression, s'y fier plutôt qu'au résumé.
3. Lire la fin de `port/JOURNAL.md`.

## Où est quoi
| quoi | où |
|---|---|
| Règles | `port/RULES.md` |
| Cartographie, phases, ordre de portage | `port/ROADMAP.md` |
| Avancement (GÉNÉRÉ, ne pas éditer) | `port/STATUS.md`, `port/THIRDPARTY.md` |
| Décisions d'architecture | `port/decisions/ADR-*.md` |
| Journal des sessions (à compléter) | `port/JOURNAL.md` |
| Outil unique du pipeline | `port/tools/port.py` (`brief`, `next`, `show`, `claim`, `symbols`, `coverage`, `verify`, `check`, `status`, `scan`) |
| Inventaire généré du C++ | `port/inventory/*.json` |
| Réservations en cours | `port/claims/*.toml` |
| Checklists et preuves par unité | `port/units/<slug>/{symbols,evidence}.json` |
| Oracle C++ (scripts, projet, goldens) | `port/oracle/`, `port/golden/` |
| Code Rust | `rust/` (workspace ; `gd-core`, `gd-parity`, …) |

## Skills
- `port-status` — s'orienter, répondre « où en est-on ».
- `port-unit` — procédure pour porter une unité (la seule façon autorisée d'avancer).
- `port-oracle` — construire l'oracle C++, écrire des scripts d'oracle, générer des goldens.
- `port-review` — revue de parité d'une unité.

## Rappels essentiels
- Le statut d'une unité est **calculé** (`todo → claimed → in_progress → ported → verified`),
  jamais écrit à la main. Une preuve devient périmée dès que le code change.
- Ne jamais modifier le C++ de référence ni un golden. Ne jamais stubber (`todo!()` interdit
  dans une unité finie). Ne jamais affaiblir un test.
- Toute décision transverse → ADR. Toute fin de session → entrée dans `port/JOURNAL.md`,
  commit, push.
- Commandes Rust : `cd rust && cargo fmt && cargo clippy --all-targets -- -D warnings && cargo test`.
- Le C++ d'origine garde ses propres conventions (`CONTRIBUTING.md`) mais n'est pas modifié.
