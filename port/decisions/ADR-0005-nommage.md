# ADR-0005 — Nommage mécanique C++ → Rust

Statut : Accepté (2026-12-08)

Règle : **mécanique, prévisible, sans créativité**, pour que n'importe quel agent
retrouve un symbole sans chercher.

| C++ | Rust |
|---|---|
| fichier `core/math/vector2.cpp` | `rust/crates/gd-core/src/math/vector2.rs` (module `gd_core::math::vector2`) |
| classe / struct / enum `Vector2`, `Error` | même nom |
| méthode / fonction `normalized`, `get_angle` | même nom (Godot est déjà en snake_case) ; méthodes `_privee` → `_privee` conservé si appelée telle quelle, sinon sans `_` initial |
| énumérateur `ERR_FILE_NOT_FOUND`, `OK` | UpperCamelCase mécanique : `ErrFileNotFound`, `Ok` (on garde les préfixes) |
| `enum class Foo { BAR_BAZ }` | `Foo::BarBaz` |
| constantes `#define`/`constexpr` `CMP_EPSILON` | même nom en SCREAMING_SNAKE_CASE |
| champ `real_t x` | même nom |
| paramètres `p_x`, `r_out` | `x`, `out` (préfixes retirés) |
| surcharges C++ | suffixe décrivant le type distinctif : `snapped`, `snapped_f` … le lien est fait par `@godot-symbol` avec la signature exacte |
| opérateurs | traits `std::ops` quand la sémantique est identique, sinon méthode nommée ; annotés `@godot-symbol: Vector2::operator+(const Vector2 &) const` |
| classe imbriquée `Outer::Inner` (ajout du 2026-12-11) | `Outer_Inner` dans le module de `Outer` : `SelfList<T>::List` → `SelfList_List<T>`, `List::Iterator` → `SelfList_List_Iterator<T>` |
| spécialisation partielle `A<B<T>>` (ajout du 2026-12-11) — Rust ne spécialise pas un type générique | type distinct `A_B<T>` dans le module de `B` : `MutexLock<SafeBinaryMutex<Tag>>` → `MutexLock_SafeBinaryMutex<'a, Tag>` |
| identifiant qui est un mot-clé Rust | identifiant brut `r#ref` ; s'il est interdit (`self`, `super`, `crate`, `Self`) : suffixe `_` (`self()` → `self_()`) |

Les noms visibles par les scripts (ClassDB, GDScript, GDExtension, docs) sont des
**données** enregistrées avec les chaînes exactes du C++ : ils ne dépendent jamais du
nommage Rust.
