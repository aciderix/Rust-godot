---
name: port-status
description: Orientation for the Godot→Rust port. Use at the start of any session in this repository, or whenever someone asks where the port stands, what was done, what to do next, or how progress is measured.
---

# Où en est le portage ?

1. `python3 port/tools/port.py brief` — résumé (aussi affiché automatiquement au démarrage).
2. `port/STATUS.md` — état complet, **généré** (ne jamais éditer). Régénérer : `python3 port/tools/port.py status`.
3. `port/JOURNAL.md` — dernières entrées : ce que les sessions précédentes ont fait, leurs blocages.
4. `python3 port/tools/port.py next -n 30` — unités prêtes, dans l'ordre de la cartographie.
5. `port/claims/` — qui travaille sur quoi (une réservation = un fichier).
6. `port/ROADMAP.md` — cartographie, phases, jalons ; `port/RULES.md` — règles obligatoires.

Statuts (dérivés automatiquement, cf. RULES §4) : `todo → claimed → in_progress → ported → verified`.
Une unité `in_progress` peut être « en attente » d'unités ultérieures de son cycle, ou
« à reprendre » quand elles sont portées (ADR-0019, affiché par `next` et `STATUS.md`).
Une unité listée dans `port/gates.toml` est « retenue » jusqu'à l'acceptation de son ADR
(ADR-0021 ; aujourd'hui le noyau objet, en attente du pilote ADR-0008).
Une preuve (`evidence.json`) périmée fait redescendre l'unité : `python3 port/tools/port.py check` le signale.

Pour répondre « où en est-on », citer : % vérifié (LOC), unités actives, phase/jalon courant
(ROADMAP §4) et la dernière entrée du journal. Ne jamais estimer un avancement à la main.
