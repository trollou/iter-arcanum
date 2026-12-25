# Plan de développement — spec #303 Niveaux Difficile et Expert

- Statut : appliqué par le fil d'implémentation (2026-12-25).
- Spec : [`issue-303-difficile-expert.md`](../issue-303-difficile-expert.md). Branche : `feature/303-difficile-expert`, PR vers `v0.7`.
- Méthode : celle de `CLAUDE.md` (tests rouges, code minimal, refactor ; `scripts/verifier.sh` vert avant chaque push).
- Une PR, un fil : l'écran ne gagne que deux niveaux et leurs libellés.

## Étapes

| # | Étape | Cas | Rouge attendu | Fichiers |
|---|---|---|---|---|
| 1 | `simulate` engage les combats forcés | C3 | combat pas engagé | arcanum-core `engine/mod.rs` |
| 2 | Interruption d'une réflexion : `Interrupt` porté par le `Simulator`, `Player::cancel` appelé par le retour en arrière | C8 | la réflexion va au bout | arcanum-core `simulator.rs`, `player.rs`, `runner.rs` ; arcanum-players `threaded.rs` ; arcanum-ui `session/ai.rs` |
| 3 | Paramètres, suites vers chaque destination, recherche et budget (`search/`) | C4 à C7, C12 à C17 | le joueur suit Normal | arcanum-players `search/`, `heuristic/plan.rs` |
| 4 | Niveaux dans le menu, l'encart, l'arène et la sauvegarde | C1, C2, C9 à C11 | trois niveaux au lieu de cinq | arcanum-core `config.rs`, arcanum-players, arcanum-persistance, arcanum-ui, `assets/i18n` |
| 5 | Réglage et critères | A1 à A5 | — (mesures) | `content/ai/*.ron` |
| 6 | Partie préparée, vérification à l'œil, docs | — | — | `parties_preparees.rs`, `docs/` |

## Notes de fils et mesures intermédiaires

