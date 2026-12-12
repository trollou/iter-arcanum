# Plan de développement — spec #198 Coopération totale et Coopération éclair

- Statut : fil 1 (moteur) et fil 2 (écran) finis le 2026-12-12.
- Spec : [`issue-198-scenarios-cooperatifs.md`](../issue-198-scenarios-cooperatifs.md). Branche :
  `feature/198-scenarios-cooperatifs`.
- Méthode : celle de `CLAUDE.md` (tests rouges, code minimal, refactor ; `scripts/verifier.sh` vert avant chaque push).

## Découpage en fils

Moteur et écran à la fois (D6) : deux fils successifs sur la même branche. **Fil 1 : étapes 1 à 7** (fait) ;
**fil 2 : étapes 8 à 12**.

| # | Étape | Cas | Rouge vu | Fichiers |
|---|---|---|---|---|
| 1 | Scénarios, mise en place, refus | C1 à C6, L1, L2 | 8 failed | `scenario.rs`, `tactic.rs`, `config.rs`, `engine/mod.rs` (`dummy_setup`) |
| 2 | Le fantôme tire d'abord et joue à sa place | C7, C8, L5 | 3 failed ; L5 passait (tour du fantôme encore injecté comme en solo) | `state.rs` (`turn_seats`, `seats_after`), `dummy.rs` (`TurnSeat`), `engine/events/order.rs` (`next_turn`), `engine/events/dummy.rs` (`dummy_seat_turn`), `engine/events/round.rs` |
| 3 | Retrait de tactique par l'équipe | C9 à C13, L4 | 4 failed ; C10 passait (aucun retrait légal) | `Action::RemoveTactic`, `Event::TacticRemovedByTeam`, `GameState::team_removal`, `engine/events/order.rs` (`team_remover`) |
| 4 | Fin de la manche avec le fantôme à plusieurs | C14 à C16, L3 | 2 failed ; C14 passait (étape 2) | `GameState::round_end_announced`, `engine/apply/dummy.rs`, `engine/events/turn_end.rs` |
| 5 | Forteresse d'un allié | C17 à C21 | 2 failed ; C17 et C19 passaient (specs #191, #193) | `state.rs` (`keep_owner`, `allied_keep`, `keep_hand_bonus`), `engine/legal/sites.rs` |
| 6 | Fin du scénario | C22 à C24 | verts du premier coup (specs 064, #193 et étapes 2, 4) | — |
| 7 | Score d'équipe, vue, sauvegarde | C25 à C31, L6, L7 | 8 failed (dont l'empreinte du format) ; C31 passait | `game_end.rs` (`TeamScore`, `ConquestLine::EveryoneLeader`, `ConquestScore::lines`), `view.rs`, empreinte, parties préparées régénérées |
| 8 | Libellés fr et en (tableau de la spec), dont `score.everyone_leader` | — | — | `assets/i18n/*.json` |
| 9 | Liste et fiche des scénarios, joueurs 2 ou 3, Options du fantôme | C33 à C35 | 4 failed (dont `playable_scenarios_in_screen_order`) | `new_game.rs`, `ScenarioId::ALL` |
| 10 | Encarts dans l'ordre du tour, grille de retrait, bandeaux, fenêtre de fin | C36 à C39 | 4 failed ; C39 passait (spec #21) ; puis 1 failed (« Vous jouez en premier » à plusieurs, vu à l'œil) | `screen/`, `app/` |
| 11 | Ligne du tableau des scores | C32 | 1 failed | `session.rs` (`score_record`) |
| 12 | Parties préparées, vérification à l'œil, docs (glossaire, architecture, index par notion) | — | — | `scripts/parties/`, `docs/` |

## Notes pour le fil 2

- `ScenarioId::ALL` n'a **pas** encore les deux coopérations : les y mettre (après les conquêtes, avant le bac à
  sable, D7), avec leurs libellés, et mettre à jour `crates/arcanum-core/tests/nouvelle_partie.rs`
  (`playable_scenarios_in_screen_order`) et les tests d'écran qui énumèrent les scénarios.
- Ce que la vue donne déjà : `GameState::turn_seats()` (ordre du tour avec `TurnSeat::Dummy` à sa place, une fois
  toutes les tactiques prises ; pas encore dans `PlayerView` : l'ajouter si l'écran ne lit que la vue),
  `PlayerView::team_removal` (tactiques retirables, vide sans retrait), `TacticSlot::Dummy` dans
  `tactic_choice`, `PlayerView::dummy` à plusieurs (`announced` dit l'annonce du fantôme),
  `Standings::team` (`TeamScore` : base et son joueur, `achievements` avec valeur et joueur, `conquest` avec
  `everyone_leader`, `total`, `success`), `Standings::winners` (tous ou aucun).
- Le retrait se joue par `Action::RemoveTactic { tactic }`, seule action légale du joueur attendu (D3) ; l'écran
  la propose d'un clic dans la grille.
- `screen/score.rs` lit déjà `ConquestScore::lines()` et la clé `score.everyone_leader` (à créer) ;
  `screen/tactics.rs` traite `TacticSlot::Dummy` comme une case prise, sans nom (à revoir à l'œil).
- `score_record` (C32) : à plusieurs, `final_scores` est rempli ; la coopération doit donner place 1, le total
  d'équipe, l'issue et le héros du fantôme.
- Corrigé en passant au fil 1 : à plusieurs, le dernier à choisir une tactique à choix (Faux départ, Vol de mana,
  Préparation) restait « en choix » quand un autre jouait en premier (`TacticFollowUpDone` manquant).
