# Générateurs de code (portage)

Scripts qui extraient du C++ de référence des données à porter telles quelles (tables), ou
qui génèrent un oracle et son test Rust ensemble. Leur sortie est commitée ; les relancer
doit la reproduire à l'identique (après `cargo fmt` pour le Rust).

| script | sortie |
|---|---|
| `ucaps_alt_codes_tables.py <racine> <dossier>` | tables de `core/string/ucaps.h` et `core/string/alt_codes.h` (`ucaps_tables.rs`, `alt_codes_tables.rs`, insérées dans `rust/crates/gd-core/src/string/{ucaps,alt_codes}.rs`) |
| `locales_tables.py <racine> <fichier>` | tables de `core/string/locales.h` (insérées dans `rust/crates/gd-core/src/string/locales.rs`) |
| `pass_func_tests.py <racine>` | `port/oracle/standalone/core__templates__pass_func.cpp` et `rust/crates/gd-core/tests/core__templates__pass_func.rs` |
