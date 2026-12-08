# ADR-0015 — Primitives de synchronisation (Mutex, BinaryMutex, verrous, conditions)

Statut : Accepté (2026-12-08)

## Contexte
Godot utilise `std::recursive_mutex` (`Mutex`), `std::mutex` (`BinaryMutex`),
`std::unique_lock` (`MutexLock`, avec `temp_unlock`/`temp_relock`),
`std::condition_variable`, `std::shared_timed_mutex` (`RWLock`), sémaphores, spin locks,
et appelle `lock()`/`unlock()` séparément (pas seulement en RAII). La bibliothèque
standard Rust n'expose ni mutex réentrant ni `lock`/`unlock` bruts.

## Décision
- Implémentation sur `lock_api` + `parking_lot` (crates Rust pures, pas de bibliothèque
  tierce de Godot) : `parking_lot::RawMutex` pour `BinaryMutex`,
  `lock_api::RawReentrantMutex<RawMutex, RawThreadId>` pour `Mutex`. Les conditions
  (`ConditionVariable`) seront construites sur `parking_lot_core` avec ces mêmes mutex.
- Sémantique identique à la bibliothèque standard C++ pour tout usage défini : exclusion,
  réentrance (Mutex), non-réentrance (BinaryMutex), `try_lock`.
- **Usages indéfinis en C++** (déverrouiller un mutex non possédé par le thread courant,
  `temp_unlock` sans verrou, `temp_relock` déjà verrouillé — `std::unique_lock` lève alors
  `std::system_error`, et Godot compile sans exceptions → `std::terminate`) : en Rust,
  **panique** avec un message explicite (comportement défini, « ou mieux » au sens de
  RULES §2 : le C++ termine le processus ou a un comportement indéfini).
- `THREADS_ENABLED` absent (Web sans threads) → feature Cargo `threads` désactivée : verrous
  sans effet, `try_lock()` renvoie `true`, exactement comme la branche `#else` du C++.
- L'équité/l'ordonnancement ne sont pas observables par contrat (ni garantis par
  `std::mutex`) : non vérifiés.
