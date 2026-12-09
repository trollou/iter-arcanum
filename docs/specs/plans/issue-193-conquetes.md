# Plan de développement — spec #193 Conquête éclair et Conquête totale

- Statut : fini, deux fils (moteur, puis écran), 2026-12-09.
- Spec : [`issue-193-conquetes-competitives.md`](../issue-193-conquetes-competitives.md). Branche : `feature/193-conquetes`.
- Méthode : celle de `CLAUDE.md` (tests rouges, code minimal, refactor ; `scripts/verifier.sh` vert avant chaque push).

## Découpage en fils

Moteur et écran à la fois : deux fils successifs sur la même branche. **Fil 1 : étapes 1 à 4** (fait) ; **fil 2 :
étapes 5 à 8** (fait).

| # | Étape | Cas | Rouge vu | Fichiers |
|---|---|---|---|---|
| 1 | Scénarios, mise en place, refus à un joueur | C1 à C5, L1 | 6 failed | `scenario.rs`, `config.rs`, `engine/mod.rs`, `engine/events/round.rs`, `engine/apply/map.rs` |
| 2 | Gloire de ligne | C6 à C11, L2 | 6 failed | `level.rs` (`FameTrack::line_fame`), `engine/events/turn_end.rs` (`with_line_fame`), `Event::LineFameGained` |
| 3 | Cités à plusieurs, fin du scénario | C12 à C19, L4, L5 | 2 failed (C14, C15) ; les autres passaient déjà (specs 062, 064, #191) | `engine/mod.rs` (`other_player_on`) |
| 4 | Décompte, vue, sauvegarde | C20 à C25, L3 | 5 failed ; C22 et C25 passaient déjà | `game_end.rs` (`CityPoints`, `city_title`, `all_cities_conquered`), empreinte du format |
| 5 | Libellés fr et en (tableau de la spec) | — | (avec C27) | `assets/i18n/*.json` |
| 6 | Écran : liste et fiche des scénarios, bouton « 1 » grisé | C26, C27 | 5 failed avec l'étape 7 (C26, C27, C28 ×2, `playable_scenarios_in_screen_order`) | `new_game.rs`, `client.rs`, `scenario.rs` |
| 7 | Écran : fenêtre de fin (ligne Cités, mission), panneau de droite, bandeaux | C28 à C30 | voir l'étape 6 ; C29 et C30 passaient déjà (code de la spec 064) | `screen/score.rs`, `app/windows.rs` |
| 8 | Parties préparées, vérification à l'œil, docs (glossaire, architecture, index par notion) | — | — | `scripts/parties/`, `docs/` ; `conquete-eclair-derniere-cite` au lieu de `conquete-derniere-cite`, déjà prise |

## Notes pour le fil 2

- `ScenarioId::ALL` n'a **pas** encore les deux conquêtes : les y mettre (entre Conquête en solitaire et le bac à
  sable) avec leurs libellés, et mettre à jour `crates/arcanum-core/tests/nouvelle_partie.rs`
  (`playable_scenarios_in_screen_order`) et les tests d'écran qui énumèrent les scénarios.
- `Scenario::multiplayer()` est remplacé par `Scenario::players()` (`PlayerCount` : `Solo`, `Several`,
  `SoloOrSeveral`) ; `arcanum-ui/src/new_game.rs` appelle déjà `players().allows_several()` ; le verrou « 2 à 4
  joueurs » (`new_game.several_only`) reste à faire.
- Vue : `PlayerView::final_scores` (`Standings`) porte `PlayerStanding::score.cities` (`CityPoints` : Seigneur,
  contributeur, `points()`), `PlayerStanding::city_title` (+5 ou +2) et `Standings::all_cities_conquered` ;
  `PlayerView::conquest` donne « n/N » à chaque joueur.
- `PlayerEvent::LineFameGained { player, fame }` est public : le journal de l'écran ne l'affiche pas encore.
- Seule Conquête éclair a le coup de pouce (`Scenario::blitz()`, `BlitzRule::Blitz`).
