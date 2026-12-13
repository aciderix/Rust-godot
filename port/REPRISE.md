# Brief de reprise (2026-12-13)

À donner à une nouvelle session (par exemple sur un autre compte). La source à jour reste
la dernière entrée de `port/JOURNAL.md` et `python3 port/tools/port.py brief`.

## Où est le travail
- Dépôt `aciderix/Rust-godot`. **Tout le portage est sur la branche
  `claude/ecstatic-planck-xolidr`**. La branche par défaut (`master`) n'en contient rien :
  pas de `port/`, pas de `rust/`, pas de `CLAUDE.md`, pas de hook de démarrage.
- Partir de cette branche :
  ```
  git fetch origin claude/ecstatic-planck-xolidr
  git checkout -B <ta-branche> FETCH_HEAD
  ```
- Si la session a démarré sur `master`, le hook de démarrage n'a pas tourné : le lancer à la
  main, puis lire le résultat.
  ```
  git config core.hooksPath port/tools/git-hooks
  python3 port/oracle/prebuilt.py install
  python3 port/tools/port.py brief
  ```
  `prebuilt.py install` restaure le moteur de référence (`bin/`), `compile_commands.json`
  et les en-têtes générés, depuis `port/oracle/prebuilt/`, qui est commité.
- Miri (pour le noyau objet) s'installe ainsi :
  `rustup toolchain install nightly --component miri --component rust-src`

## À lire d'abord
1. `CLAUDE.md`, puis `port/RULES.md` (obligatoire : aucune fonctionnalité rognée, parité
   prouvée par l'oracle C++).
2. La fin de `port/JOURNAL.md` : la dernière entrée, « ADR-0008 acceptée », donne la
   prochaine étape.
3. `port/decisions/ADR-0008-modele-objet.md` (acceptée le 2026-12-13, option T2) : règles
   du § 4 et définitions du § 10 pour tout le noyau objet. Détail du pilote :
   `port/pilot/ADR-0008.md`.
4. Le skill `port-unit` (`.claude/skills/port-unit/SKILL.md`) : la seule façon de porter
   une unité.

## État
- 38 unités vérifiées. 9 unités en attente de dépendances (ADR-0019, ADR-0029). Aucune
  réservation active.
- ADR-0008 acceptée par l'utilisateur, avec l'option T2 : le compteur d'emprunts des
  poignées est atomique. La barrière d'ADR-0021 est ouverte.
- Le prototype `rust/crates/gd-pilot-object` (hors unités, compté nulle part) est la
  référence de conception jusqu'à ce que les unités le remplacent.

## Prochaine étape
- Porter `core/os/thread`, puis `core/os/spin_lock`.
- Puis les 12 unités du noyau objet, dans l'ordre de `port.py next` : `object`,
  `ref_counted`, `class_db`, `method_bind`, `method_bind_common`, `type_info`,
  `method_ptrcall`, `variant_caster`, `binder_common`, `variant_internal`, `callable`,
  `variant`.
- Chaque unité a ses propres preuves (oracle, goldens, tests) : le pilote a validé la
  conception, pas les unités.

## Façon de travailler
- Répondre à l'utilisateur en français simple.
- **Délégation** : la session tranche les choix techniques conformes à RULES § 2. Un
  changement de comportement observable, de périmètre, ou du C++ de référence reste la
  décision de l'utilisateur.
- **Jamais** : modifier le C++ de référence ou un golden à la main, affaiblir un test,
  laisser un `todo!()` dans une unité finie. Pas de pull request sans demande de
  l'utilisateur.
- **Vérifications avant chaque commit** (dans `rust/`) :
  - `cargo fmt` ;
  - clippy avec `-D warnings` dans 5 configurations : défaut,
    `--features gd-core/double-precision`, `--no-default-features`,
    `--features gd-core/dev`, `--features gd-core/precise-math-checks` ;
  - `cargo test --workspace` dans 4 configurations : défaut, double précision, sans
    fonctionnalités par défaut, `dev` ;
  - `python3 port/tools/port.py check` ;
  - Miri sur le noyau objet.
- Tests de mutation : modifier une ligne, vérifier qu'un test échoue, restaurer. Une
  mutation qui survit est soit équivalente (le dire et le justifier), soit le signe d'un
  cas d'oracle manquant.
- Commiter et pousser après chaque étape. À la fin de chaque session, écrire une entrée
  dans `port/JOURNAL.md` qui recopie en entier la « Prochaine étape ».
