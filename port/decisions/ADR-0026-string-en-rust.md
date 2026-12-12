# ADR-0026 — `String` en Rust : représentation et conversions

Statut : Accepté (2026-12-12, choix technique délégué par l'utilisateur ; aucune différence
observable, RULES §2).

## Contexte
`core/string/ustring` (`String`, `CharStringT`, `CharProxy`) est le type texte du moteur.
Le C++ stocke une `String` dans un `CowData<char32_t>` : les caractères, puis un `\0`
final. `size()` compte ce `\0`, `length() = size() - 1`. Une chaîne vide n'a pas de tampon
(`size() == 0`). Le C++ prend aussi des chaînes C terminées par `\0` : `const char *`
(lu en Latin-1), `const char32_t *`, et `const wchar_t *` (32 bits sauf sous Windows, où il
est lu en UTF-16).

## Décision
1. **Représentation identique** : `pub struct String { _cowdata: CowData<char32_t> }`, même
   `\0` final, mêmes `size()` / `length()`, même partage copy-on-write. La disposition
   mémoire et les valeurs de `capacity()` sont celles de `CowData` (déjà prouvées).
2. **Nom** : `String` (ADR-0005), dans `gd_core::string::ustring`. Le code qui a besoin des
   deux types écrit `std::string::String` explicitement.
3. **Chaînes C** (ADR-0005, surcharges par type de paramètre) :
   - `const char *` → `&CStr` : la longueur s'arrête au `\0`, comme `strlen`. Le littéral
     Rust `c"abc"` remplace `"abc"` ;
   - `const char32_t *` → `&[char32_t]` lu jusqu'au premier `0` ou à la fin de la tranche
     (`strlen` sur une tranche bornée) ;
   - `const wchar_t *` → `&[wchar_t]` (`u32` hors Windows, `u16` sous Windows), avec le
     même choix UTF-32 / UTF-16 que le C++ (`#ifdef WINDOWS_ENABLED`) ;
   - (précision du 2026-12-12) un paramètre pointeur que la fonction C++ teste contre
     `nullptr` devient un `Option<…>` (`None` pour `nullptr`) ; les autres ne peuvent pas être
     nuls en C++ non plus. Un pointeur suivi d'une longueur (`const char *p_cstr, int p_len`)
     devient une tranche, sa longueur convertie en `int` comme aux sites d'appel C++ (règle
     déjà suivie par `hash_djb2_buffer`) ; `char` est `c_char` (signé sur x86, non signé sur
     ARM, comme en C++).
4. **Conversions propres à Rust** (ajouts, sans symbole C++) :
   - `From<&str>` : décode l'UTF-8 (toujours valide en Rust) en `char32_t` : les code points
     du texte, comme un littéral C++ `U"..."`. Un U+FEFF initial est donc gardé (précision du
     2026-12-12 : `String::utf8()`, lui, saute une marque d'ordre des octets en tête ; pour
     porter un `String::utf8("\xEF\xBB\xBF…")`, utiliser le port d'`utf8()`). La chaîne ne
     doit pas contenir de `\0` (le C++ n'en stocke jamais) : sinon panique ;
   - `Display` (UTF-8) et `Debug`, pour les messages Rust et les tests. Un code invalide (que
     le C++ peut stocker, par exemple une demi-paire de substitution) y devient U+FFFD.
     Cela n'a pas d'effet sur le moteur, dont les sorties passent par le port de `utf8()`.
5. Les messages d'erreur portés acceptent une `String` comme un `&str` (trait `ErrorText`).

## Conséquences
- Une `String` Rust a la même mémoire, les mêmes tailles et les mêmes partages qu'en C++.
- Les tests et le code porté écrivent leurs littéraux `c"..."` (là où le C++ écrit `"..."`)
  ou `"...".into()` (là où il écrit `U"..."` ou `String::utf8("...")`).
