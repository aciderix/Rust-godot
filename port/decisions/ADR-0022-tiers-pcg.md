# ADR-0022 — `thirdparty/misc/pcg` (PCG32) : portage Rust, identité stricte

Statut : Accepté (2026-12-11) — décision de l'utilisateur du 2026-12-08 (« option A » :
porter `core/math/random_pcg` sans attendre ses dépendances, avec `thirdparty/misc/pcg`).

## Contexte
- `thirdparty/misc/pcg.h` / `pcg.cpp` (74 lignes, « *Really* minimal PCG32 code »,
  M.E. O'Neill, Apache 2.0) : `pcg32_random_t`, `PCG_DEFAULT_INC_64`, `pcg32_random_r`,
  `pcg32_srandom_r`, `pcg32_boundedrand_r`. Seul utilisateur : `core/math/random_pcg`
  (`RandomPCG`), donc `Math::rand*`, `RandomNumberGenerator`, les fonctions `randi()`,
  `randf()`, `seed()`… des scripts, et tout tirage au hasard du moteur.
- `port/THIRDPARTY.md` : `misc` = « fichiers isolés : un par un (portage) », sans ADR
  (ADR-0007 en exige une par bibliothèque).
- Une graine donne une suite reproductible que les scripts observent : niveau 1
  (identité stricte) d'ADR-0018.

## Décision
1. **Portage Rust** (option 2 d'ADR-0007), **niveau 1** : mêmes sorties bit à bit pour
   tout état, graine et flux (arithmétique modulo 2^64 et 2^32, sortie XSH RR, rejet de
   `pcg32_boundedrand_r`). Pas de crate externe : `rand_pcg` n'a ni la même initialisation
   (`pcg32_srandom_r`) ni le même tirage borné, et le code fait 30 lignes.
2. **Emplacement** : `rust/crates/gd-core/src/thirdparty/misc/pcg.rs`
   (`gd_core::thirdparty::misc::pcg`, chemin miroir du fichier C). Le noyau en est le seul
   utilisateur et toutes les crates dépendent de `gd-core`. Les autres fichiers isolés de
   `misc` portés pour le noyau suivront ce chemin, chacun décidé par sa propre ADR.
3. **Preuve** : l'oracle autonome de `core/math/random_pcg` compile `thirdparty/misc/pcg.cpp`
   tel quel et enregistre des suites de `pcg32_*` ; les tests Rust les reproduisent
   exactement, ainsi que tout `RandomPCG` construit dessus.
4. `pcg32_boundedrand_r(rng, 0)` divise par zéro (`-bound % bound` : UB, SIGFPE sur x86) ;
   le moteur ne le fait jamais (`RandomPCG::random(int, int)` passe `diff + 1 ≥ 1`) :
   panique Rust ordinaire (ADR-0016 §3).

## Conséquences
- `port/thirdparty.toml` : `misc` passe en stratégie `port` et cite cette ADR pour `pcg`.
- Le statut de `pcg` suit celui de `core/math/random_pcg` (pas d'unité propre dans
  l'inventaire : ses symboles sont prouvés par l'oracle de son seul utilisateur).
