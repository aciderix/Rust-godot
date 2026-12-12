# ADR-0027 — Appels à une fonction en attente dont le chemin d'erreur est inatteignable

Statut : Accepté (2026-12-12, choix technique délégué par l'utilisateur ; aucune différence
observable, RULES §2).

## Contexte
Dans le cycle du core, des fonctions de base ont un chemin d'erreur qui appelle une unité
ultérieure. Exemple : `String::append_latin1` remplace un `\0` par U+FFFD et le signale par
`print_unicode_error`, qui appelle `vformat` (Variant) et `print_error` (OS). Selon
ADR-0019, ces fonctions attendent ; et toute fonction qui les appelle attend aussi.
Presque tout `ustring` attendrait ainsi Variant, lui-même retenu par le modèle objet
(ADR-0008, ADR-0021).

Or beaucoup d'appels ne peuvent pas atteindre ce chemin d'erreur. `String(const char *)`
passe `strlen(p_cstr)` caractères : aucun `\0` dedans. `String::num` passe des chiffres
ASCII. Pour ces appels, le comportement observable ne dépend pas du chemin d'erreur.

## Décision
1. Une fonction en attente (ADR-0019) reste en attente, avec tous ses chemins.
2. Un appelant peut être porté s'il appelle la fonction en attente uniquement avec des
   arguments pour lesquels le chemin qui attend est **inatteignable**. Le Rust appelle
   alors un utilitaire privé qui fait exactement le reste de la fonction, sans ce chemin.
3. Chaque site le justifie par un commentaire `ADR-0027` : quel chemin, et pourquoi il est
   inatteignable. Les raisons admises : le type (un `&CStr` n'a pas de `\0` intérieur, un
   `char` Rust est un scalaire Unicode valide) ; une construction locale (des chiffres
   écrits par l'appelant) ; un invariant prouvé de `String` (une `String` ne contient ni
   `\0` ni code invalide qu'elle n'ait reçu par un chemin vérifié).
4. Si l'argument peut atteindre le chemin, l'appelant attend, comme la fonction appelée.
5. La revue (`port-review`) vérifie chaque justification. Quand la fonction en attente est
   portée, ses appelants peuvent passer par elle : c'est une simplification, pas un
   changement de comportement.

## Conséquences
- `String(const char *)`, les opérateurs avec `const char *` et les fonctions qui
  construisent des chaînes à partir de caractères sûrs peuvent être portés tout de suite.
- Les fonctions dont l'entrée peut être invalide (`append_utf32` d'un `char32_t *`
  quelconque, `utf8()` d'une chaîne qui contient des demi-paires…) attendent Variant / OS,
  comme le veut ADR-0019.
