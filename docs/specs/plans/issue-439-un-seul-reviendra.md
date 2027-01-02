# Plan de développement — spec #439 Un seul reviendra

- Statut : découpage de la spec validée (Mathieu, 2027-01-01).
- Spec : [`issue-439-un-seul-reviendra.md`](../issue-439-un-seul-reviendra.md). Branche : `feature/439-un-seul-reviendra`.
- Méthode : celle de `CLAUDE.md` (tests rouges, code minimal, refactor ; `scripts/verifier.sh` vert avant chaque push).

## Découpage en PR et en fils

Une seule PR (505), deux fils successifs sur la même branche : étapes 1 à 5 (moteur, ordinateurs, persistance), puis 6 à 9.

## Étapes

| # | Étape | Cas | Fichiers |
|---|---|---|---|
| 1 | Scénario et version épique | C1 à C4, C41 | `scenario.rs` |
| 2 | Élimination, portail fermé, fin | C5 à C22, L1 à L3 | `engine/events/round.rs`, `engine/apply/turn.rs`, `engine/mod.rs`, `state.rs`, `game_end.rs`, `view.rs` |
| 3 | Persistance | C25 | `arcanum-persistance/tests/` |
| 4 | Ordinateurs et arène | C23, C24 | `heuristic/note.rs`, `search/mod.rs`, `arena/` |
| 5 | Mesures | A1 à A6 | arène, spec |
| 6 | Nouvelle partie | C26 à C29 | `arcanum-i18n`, `arcanum-ui` |
| 7 | Barre, bandeaux, portail fermé, éliminés | C30 à C36 | `arcanum-ui`, image |
| 8 | Fenêtre de fin, tableau des scores, son | C37 à C40 | `arcanum-persistance` (scores), `arcanum-ui` |
| 9 | Parties préparées, vérification à l'œil | — | `arcanum-persistance/tests/parties_preparees.rs` |

## Notes de fils et mesures intermédiaires

### Fil 1 : moteur, ordinateurs, persistance (étapes 1 à 5)

Fait : C1 à C25, C41, L1 à L4, A1 à A6. La maquette est fusionnée dans la branche ; `maquette/439-un-seul-reviendra` reste jusqu'à la fin.

**Ce que le fil 2 doit savoir**

- **Tout est dans la vue** : `view.eliminated` (soi), `view.opponents[..].eliminated` ; les éliminés sont à la fin de `view.opponents`,
  figurine `None`, et absents de `view.turn_order`. Scénario : `view.scenario` avec `portal_closes()` et `epic_version()`. Le portail est
  fermé quand `portal_closes()` et `view.round > 1` ; qui le tient : la figurine sur `Hex::ORIGIN`, parmi `view.figure` et les adversaires.
  `GameState::portal_closed()` dit la même chose côté moteur.
- **Fin** : `view.final_scores` contient tous les joueurs, éliminés compris, même quand il n'en reste qu'un. `winners` : celui qui est sur
  le portail, ou vide. Les points y sont calculés mais ne comptent pas (`FinalScoring::OnPortal`) : ne pas les afficher (C37, C39).
- **Version épique** : `Scenario::with_epic_version()` sans effet sur un autre scénario ; `for_players` la garde, dans les deux ordres.
  Elle change `allows_megapolis()` à quatre joueurs : l'appeler après elle (C27).
- **Libellés déjà posés**, sans lesquels l'écran montrerait des clés : `scenario.one_to_return.*`, `score.reason.everyone_eliminated`,
  `game.everyone_eliminated`. Les autres de la spec restent à écrire. Le scénario est déjà dans `ScenarioId::ALL`, donc dans la liste.
- **À corriger à l'écran** : le récapitulatif ne dit pas encore « assaut coopératif » pour ce scénario (`arrows_choose_and_switch_steps` changera
  alors) ; `screen/players.rs` demande `turn_order.len() > 1` pour « à plusieurs », faux avec un seul survivant ; `screen/score.rs`
  montre encore points et titres.
- **Scores (C39)** : `ScoreRecord` et `ScoreRecordPlayer` n'ont pas encore de champ pour l'éliminé, le portail ou la version épique ; les
  ajouter avec `#[serde(default)]`.
- **Espace disque** : chaque changement d'`arcanum-core` laisse d'anciens binaires de test ; `target/` a atteint 59 Go et l'éditeur de liens
  s'est arrêté sur « Bus error ». `rm -rf target/debug/build/arcanum-*` suffit.

**Écarts et découvertes**

- L'arène a montré deux vainqueurs dans une partie : un joueur sans carte entrait par une compétence sur le portail occupé, puis annonçait
  la fin de la manche sans combat ni retraite. Il n'entre plus sur la case d'un autre (L1 ; spec #194, L15), dans tous les scénarios.
  Puis une deuxième fois chez Expert, avec des cartes en main : arrivé par une unité, il annonçait. Ce n'est plus permis (L17).
- Le même joueur peut encore se déplacer ailleurs avant d'annoncer, alors que MKUE p. 6, 3.b et 4 lui fait passer son tour : écart connu,
  hors de cette spec, signalé à Mathieu.
- À quatre, la manche 1 éliminait des ordinateurs qui attaquaient les voisins du portail : voir « Essai de faisabilité » de la spec.

### Fil 2 : écran (étapes 6 à 9)

- **Source unique** : `PlayerView::portal()` ; l'écran ne recompare ni manche ni figurine.
- **Étape Options** : six options ; au-delà de quatre, les aides passent en 18 et 15 px pour tenir avec la graine en 1366 × 768.
- **Étape Scénario** : le huitième scénario débordait en 1366 × 768 ; lignes resserrées, et la liste défile désormais (E6).
- **Seuil de score** : la spec dit « 50 et plus », le filtre du jeu commence à « 100 et plus » ; le cas vaut pour tout seuil.
- **Attaque sur le portail** : tant que l'attaquant et le défenseur y sont tous deux, chacun lit « Portail : » avec son propre nom.
  C'est la lettre de C30 et C33 (« dessus »), le temps d'un combat.
- **Conditions éprouvées** : 23 retirées une à une ; deux assertions ajoutées (seuil, tri des autres colonnes), deux conditions
  simplifiées, `with_epic_version()` étant déjà sans effet ailleurs.
