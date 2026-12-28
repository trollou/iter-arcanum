# Plan de développement — spec #304 Réglage par auto-jeu et classement des niveaux

- Statut : rédigé par le fil d'implémentation (2026-12-27).
- Spec : [`issue-304-reglage-par-auto-jeu.md`](../issue-304-reglage-par-auto-jeu.md). Branche : `feature/304-reglage-par-auto-jeu`.
- Une seule PR (#406), un seul fil : une seule crate, sans écran ni règle du jeu.

| # | Étape | Cas | Rouge attendu | Fichiers |
|---|---|---|---|---|
| 1 | Phase `Duel` et poids de duel, ceux de l'essai en attendant l'étape 6 | C9 à C12 | la phase vaut `Normal`, les poids sont ceux de Normal | `search/campaign.rs`, `search/params.rs`, `expert.ron` |
| 2 | Outil de réglage `tune` : plan, essais, moyenne | C1 à C8 | squelette sans mouvement ni refus | `tuning/`, `bin/tune.rs`, `arena/series.rs`, `scripts/reglage/duel.ron` |
| 3 | Classement `--ranking` | C13 à C17 | classement vide | `arena/ranking.rs`, `args.rs` |
| 4 | Garde-fou `--check` | C18 à C20 | aucune alerte | `arena/merge.rs`, `args.rs`, `scripts/series/` |
| 5 | Workflow : entrées `tune` et `tune_games`, lundi, contrôle | — | — | `.github/workflows/mesures.yml`, `docs/ci.md` |
| 6 | Réglage définitif, lecture de ce qu'il a trouvé, relecture, critères mesurés | A1 à A7 | — | `expert.ron` |
| 7 | Docs, classement publié, bilan | — | — | `docs/` |

La relecture précède les longues séries de confirmation ; le réglage, lui, produit une donnée du code et se lance avant.
