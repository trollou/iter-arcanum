# Plan de développement — spec #74 Tableau des scores

- Statut : fil 1 terminé (2026-12-02), étapes 1 à 5 poussées ; le fil 2 reprend à l'étape 6.
- Spec : [`issue-74-tableau-des-scores.md`](../issue-74-tableau-des-scores.md). Branche : `feature/74-tableau-des-scores`.
- Méthode : celle de `CLAUDE.md` (tests rouges, code minimal, refactor ; `scripts/verifier.sh` vert avant chaque push).

## Découpage en PR

Une seule PR, #126 (rédaction puis implémentation).

## Découpage en fils

Deux fils successifs sur la même branche (Effort High, moteur et écran à la fois) :

1. **fil 1 : étapes 1 à 5** (persistance et session) ;
2. **fil 2 : étapes 6 à 11** (fenêtre, accès, libellés, parties préparées, vérification à l'œil, docs).

**Contrôle** : la fenêtre (C19 à C24) ne lit que le fichier des scores (`arcanum_persistance::scores::load`, étape 1) et le
catalogue ; l'inscription lit `PlayerView::game_end`, `final_score`, `scenario`, `hero`, `dummy`, tous déjà dans la vue.
Aucun champ de vue à ajouter.

## Étapes

| # | Étape | Cas | Rouge attendu | Fichiers | Isolée ? | Modèle |
|---|---|---|---|---|---|---|
| 1 | Fichier des scores : `FinalScore` et `ConquestScore` sérialisables, module `scores` (`ScoreTable`, `ScoreRecord`, `load`, `append`) | C1 à C5 | squelette : `load` rend une table vide, `append` n'écrit rien | `arcanum-core/src/game_end.rs`, `arcanum-persistance/src/scores.rs`, `tests/scores.rs` | non | fil principal |
| 2 | Dossier des scores `choose_scores_dir`, `.gitignore` | C6 | squelette rend `None` | `arcanum-ui/src/saves.rs`, `tests/sauvegarde_ui.rs` | non | fil principal |
| 3 | `GameId`, `game_id` et `played_seconds` dans `SaveGame` (empreinte du format régénérée, sans changer `EVENT_FORMAT_VERSION`) | C7, C8 | `SaveGame::game_id` rend un identifiant vide, champs non écrits | `arcanum-persistance/src/lib.rs`, `tests/sauvegarde.rs`, `tests/temoins.rs`, `tests/format/sauvegarde.yaml` | non | fil principal |
| 4 | Session : identifiant et temps de jeu (`advance_play_time`), écrits et relus ; câblage dans `ClientSession` et l'application | C9 à C12 | `advance_play_time` ne compte rien ; identifiant constant | `arcanum-ui/src/session.rs`, `client.rs`, `app/mod.rs`, `tests/tableau_des_scores.rs` | non | fil principal |
| 5 | Session : inscription à la fin (`with_scores_dir`), `Notice::ScoreNotRecorded` et son libellé, câblage `main.rs` | C13 à C17 | rien n'est écrit ; pas de message | `session.rs`, `controls.rs`, `client.rs`, `main.rs`, `assets/i18n/*.json`, `tests/tableau_des_scores.rs` | non | fil principal |
| 6 | `score_window` découpé : `score_lines(&FinalScore, catalog)` (refactor, tests de la fenêtre de fin inchangés) | — | — (refactor) | `arcanum-ui/src/screen/score.rs` | non | fil principal |
| 7 | Libellés `scores.*` de la spec dans `fr.json` et `en.json` | — | — | `assets/i18n/*.json` | oui | Haiku |
| 8 | Fenêtre calculée `ScoresWindow` : commandes `OpenScores`, `CloseScores`, `SortScores`, `FilterScores`, lignes, cellules, infobulle, tri, filtres, message vide ou illisible ; relue à l'inscription | C19 à C24, L1 à L3 | fenêtre sans ligne, tri et filtres sans effet | `arcanum-ui/src/screen/scores.rs`, `session.rs`, `tests/tableau_des_scores.rs` | non | fil principal |
| 9 | Accès : élément du Menu, bouton de l'écran de lancement et de la fenêtre de fin ; Échap ; tests existants touchés | C18, C25 | élément absent, Échap sans effet | `menu_bar.rs`, `new_game.rs`, `screen/score.rs`, `client.rs`, tests de la spec | non | fil principal |
| 10 | Dessin egui (`TableBuilder`, listes déroulantes, infobulle), « ▲ » et « ▼ » gardés par un test de police | — (vérification à l'œil) ; test de police | glyphe absent | `app/windows.rs` ou nouveau `app/scores.rs` | non | fil principal |
| 11 | Parties préparées `scores-remplis` et `conquete-fin`, `ARCANUM_SCORES_DIR` dans `verif-manuelle.sh`, captures ; docs (glossaire, architecture, vérification manuelle, index par notion) | — | — | `scripts/`, `docs/` | captures : oui | Sonnet |

## Où le fil 1 s'arrête

Étapes 1 à 5 faites, `scripts/verifier.sh` vert. Ce que le fil 2 trouve en place :

- `arcanum_persistance::scores` : `ScoreTable` (`games`, `unreadable`), `ScoreRecord`, `ScoreRecordPlayer`, `Outcome`,
  `load(path)` (fichier absent = table vide), `append(path, record)` → `Appended`, `SCORES_FILE`.
- `arcanum_persistance::GameId` ; `SaveGame::with_game`, `SaveGame::game_id()` (`legacy-…` sans identifiant),
  `SaveGame::played_seconds` (pas écrit à 0 : les parties préparées n'ont pas changé).
- `arcanum_ui::choose_scores_dir`, `SCORES_DIR_ENV_VAR` ; `main.rs` le passe à `ClientSession::with_scores_dir`, qui le
  donne à chaque partie (`GameSession::with_scores_dir`). `scripts/verif-manuelle.sh` pose `ARCANUM_SCORES_DIR` sur
  `$ETAT/scores` sauf valeur de l'appelant (à garnir pour `scores-remplis`) ; `essai-lancement.sh` aussi.
- `GameSession` : `game_id()`, `played_seconds()`, `advance_play_time` (appelé par `IterArcanumApp::count_play_time`),
  inscription dans `run_frame` (`record_score`, fonction pure `score_record`), `Notice::ScoreNotRecorded` et la seule
  clé `scores.not_recorded` dans `fr.json` et `en.json` (groupe `scores` à compléter à l'étape 7).
- Tests : `arcanum-persistance/tests/scores.rs` (C1 à C5), `sauvegarde.rs` (C7), `temoins.rs` (C8),
  `arcanum-ui/tests/tableau_des_scores.rs` (C6, C7 côté session, C9 à C17), à compléter par C18 à C25.
- L1 (fenêtre ouverte relue à l'inscription) : à brancher sur `record_score` à l'étape 8.

## Risques repérés

- L'empreinte du format (`tests/format/sauvegarde.yaml`) change à l'étape 3 : changement compatible (champs par défaut),
  régénérée, `EVENT_FORMAT_VERSION` inchangé.
- Le temps de jeu dépend des images d'egui : l'application ne compte un intervalle que si la fenêtre était active au début et
  à la fin, pour qu'un retour au premier plan ne compte pas le temps passé en arrière-plan.
