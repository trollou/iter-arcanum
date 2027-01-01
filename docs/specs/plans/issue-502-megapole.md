# Plan de développement — spec #502 Mégapole

- Statut : découpage de la spec validée (Mathieu, 2027-01-01).
- Spec : [`issue-502-megapole.md`](../issue-502-megapole.md). Branche : `feature/502-megapole`.
- Méthode : celle de `CLAUDE.md` (tests rouges, code minimal, refactor ; `scripts/verifier.sh` vert avant chaque push).

## Découpage en PR et en fils

Une seule PR (503), deux fils successifs sur la même branche : étapes 1 à 7 (moteur, ordinateurs, persistance), puis 8 à 10.

## Étapes

| # | Étape | Cas | Fichiers |
|---|---|---|---|
| 1 | Scénario et révélation | C1 à C7, L1, L2 | `scenario.rs`, `config.rs`, `board/map.rs`, `engine/mod.rs`, `engine/decide/map.rs`, `engine/apply/map.rs` |
| 2 | Assaut | C8 à C15 | `engine/legal/`, `engine/decide/`, `combat.rs`, `state.rs` |
| 3 | Assaut coopératif | C16, C17 | `engine/legal/cooperative.rs`, `engine/decide/cooperative.rs` |
| 4 | Mégapole conquise | C18 à C24 | `engine/legal/sites.rs`, `engine/legal/cards.rs`, `state.rs` |
| 5 | Persistance | C35 (le champ), C36 | `arcanum-persistance`, `session.rs` |
| 6 | Ordinateurs et arène | C37 à C39 | `arcanum-players` |
| 7 | Mesures | A1 à A3 | arène, spec |
| 8 | Libellés et nouvelle partie | C25 à C30 | `arcanum-i18n`, `arcanum-ui` |
| 9 | Plateau, combat, interaction, scores, ligne de commande | C31 à C35, C40 | `arcanum-ui`, `arcanum-cli` |
| 10 | Parties préparées, vérification à l'œil | — | `arcanum-persistance/tests/parties_preparees.rs` |

## Notes de fils et mesures intermédiaires
