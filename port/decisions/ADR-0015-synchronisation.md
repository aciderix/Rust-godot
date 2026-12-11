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

## Complément — `RWLock` (core/os/rw_lock, 2026-12-08)
- `std::shared_mutex` → `parking_lot::RawRwLock`. Le C++ n'a **pas** de branche sans
  threads pour `RWLock` : le verrou est réel quelle que soit la feature `threads`.
- Lecteurs récursifs : sur la plateforme de référence (Linux/glibc), `std::shared_mutex`
  est un `pthread_rwlock` à préférence lecteurs : un thread qui reprend un verrou de
  lecture ne bloque jamais, même si un écrivain attend. Le Rust utilise
  `lock_shared_recursive` / `try_lock_shared_recursive` pour garder cette propriété (le
  verrou équitable de `parking_lot` bloquerait sinon le lecteur récursif derrière l'écrivain).
- Usages indéfinis détectables → panique : `write_lock` par le thread qui détient déjà
  l'écriture, `read_lock` par le thread écrivain, `write_unlock` par un thread qui ne
  détient pas l'écriture, `read_unlock` sans aucun lecteur. `read_try_lock` /
  `write_try_lock` par le thread écrivain renvoient `false` (comme glibc : `EBUSY`/`EDEADLK`).
  `write_lock` par un thread qui détient une lecture reste un interblocage, comme en C++
  (le détecter exigerait un registre par thread des lectures en cours).
- `write_lock`/`write_unlock` prennent `&self` (le C++ les déclare non-`const` : simple
  constance, sans effet observable ; en Rust le partage entre threads passe par `&`).

## Complément — `SafeBinaryMutex` (core/os/safe_binary_mutex, 2026-12-11)
- `std::unique_lock(m, std::defer_lock)` → `MutexLock::new_deferred` : le `MutexLock` Rust
  est le modèle de `std::unique_lock`. Le verrou par thread de `SafeBinaryMutex`
  (`TLSData::lock`) est donc un `MutexLock<'static, PlainMutex>`, le même type que celui
  que donne `MutexLock<BinaryMutex>::_get_lock()` : `ConditionVariable::wait` et
  `WorkerThreadPool::_thread_enter_unlock_allowance_zone` recevront un seul type.
- `std::mutex` du `SafeBinaryMutex` → `MutexImpl<PlainMutex>` (le `std::mutex` dans
  l'enveloppe à laquelle un `MutexLock` se lie ; même représentation).
- La donnée par `Tag` (`static thread_local`) : ADR-0014 §6. Comme en C++, toutes les
  opérations passent par elle (compteur, verrou lié à l'objet d'origine), quel que soit
  l'objet du même `Tag` sur lequel on les appelle.
- Compteur `uint32_t` : arithmétique modulo 2^32 (`wrapping_*`), comme le C++ sans
  `DEV_ENABLED` après un `unlock()` de trop (mesuré par l'oracle).
- Fin d'un thread qui détient le mutex : la donnée locale est détruite et son
  `MutexLock` libère le mutex, comme le destructeur de `std::unique_lock` (mesuré).

## Complément — `ConditionVariable` (core/os/condition_variable, 2026-12-11)
- Construite sur `parking_lot_core` (dépendance directe ajoutée ; déjà présente sous
  `parking_lot`), comme `parking_lot::Condvar`, mais avec les mutex de `core/os/mutex` :
  `wait` met le thread en file d'attente **puis** libère le mutex (`before_sleep`), et le
  reprend au réveil. Comme `pthread_cond_wait` : une notification envoyée par le thread
  qui prend le mutex ensuite n'est jamais perdue, et pas de réveil parasite (mesuré :
  `notify_one` avec deux threads en attente en réveille exactement un).
- Deux surcharges C++ → `wait(&MutexLock<PlainMutex>)` et `wait_safe_binary_mutex`
  (suffixe, ADR-0005) ; toutes deux attendent sur le même type de `std::unique_lock`.
- Attendre sans tenir le mutex (verrou relâché par `temp_unlock`, ou verrou d'un autre
  thread) est indéfini en C++ : panique, vérifiée **avant** la mise en file (une panique
  dans `before_sleep` laisserait une entrée invalide dans la file). Pour cela,
  `MutexImpl::std_mutex()` (`pub(crate)`) donne accès au `std::mutex`, comme
  `std::unique_lock::mutex()` le donne en C++.
- Le champ `condition` compte les threads en attente (chemin rapide de `notify_*` quand il
  n'y en a aucun, comme `parking_lot::Condvar`) ; son adresse est la clé de la file.
