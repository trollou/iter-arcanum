# Plan de développement — spec #191 Moteur : partie de 2 à 4 joueurs humains

- Statut : réalisé (fil 1, 2026-12-05 à 2026-12-08 ; fil 2, 2026-12-08).
- Spec : [`issue-191-moteur-multijoueur.md`](../issue-191-moteur-multijoueur.md). Branche : `feature/191-moteur-multijoueur`.
- Méthode : celle de `CLAUDE.md` (tests rouges, code minimal, refactor ; `scripts/verifier.sh` vert avant chaque push).

## Découpage en PR

Une seule PR, #205.

## Découpage en fils

Deux fils (Effort High, plus de 8 étapes). Fil 1 : étapes 1 à 7 (moteur, configuration et migration de sauvegarde, sans
quoi le témoin de format rougit). Fil 2 : étapes 8 à 10 (vue, persistance à plusieurs, parcours, docs). Aucun écran : la
vue (C23, C24) est la seule donnée que #192 lira, elle est faite au fil 2 avec son test arcanum-core.

## Étapes

| # | Étape | Cas | Rouge attendu | Fichiers | Isolée ? | Modèle |
|---|---|---|---|---|---|---|
| 0 | `GameConfig::heroes` + `GameConfig::solo` (D1), remplacement mécanique de `hero: Hero::X` | — | — (renommage, tests inchangés) | ~70 fichiers de tests, `config.rs` | oui | sed |
| 1 | Validation de la configuration ; migration du format 1 au format 2 | L1, C30 | L1 : configuration à 2 héros identiques acceptée ; C30 : `hero` non migré | `config.rs`, `arcanum-persistance/src/migration.rs` | non | fil principal |
| 2 | Mise en place à N joueurs | C1 à C4 | un seul joueur créé | `engine/mod.rs`, `scenario.rs`, `apply/map.rs` | non | fil principal |
| 3 | Tactiques et ordre du tour | C5 à C10, L3, L4 | `pending_decision` rend toujours le joueur 0 | `engine/events/order.rs` (nouveau), `state.rs`, `tactic.rs` | non | fil principal |
| 4 | Fin de manche et de partie | C11 à C15, L5 | la manche finit à l'annonce | idem, `game_end.rs` | non | fil principal |
| 5 | Plateau partagé | C16 à C18, C20 à C22, L6, L8 | actions légales sur la case d'un autre | `engine/legal/`, `movement.rs` | non | fil principal |
| 6 | Forteresse d'un autre joueur | C19, L7 | entrée sans assaut | `engine/mod.rs`, `engine/decide/map.rs` | non | fil principal |
| 7 | Score à plusieurs | C25 à C27 | pas de titre | `game_end.rs` | non | fil principal |
| 8 | Vue | C23, C24 | champs vides | `view.rs`, `event/` | non | fil 2 |
| 9 | Persistance à 3 et parcours | C28, C29 | — / graine à fixer | `arcanum-persistance/tests`, `parcours_multijoueur.rs` | non | fil 2 |
| 10 | Docs : architecture, glossaire (Titre, Vainqueur), index par notion | — | — | `docs/` | oui | Sonnet |

## Risques repérés

- Le solo ne doit pas bouger : toute la logique à plusieurs passe par une branche `players.len() > 1`, et les tests
  existants restent inchangés (hors étape 0).
