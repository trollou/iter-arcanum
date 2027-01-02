# #193 — Scénarios compétitifs Conquête éclair et Conquête totale

- Statut : validée (Mathieu, 2026-12-09)
- Issue : #193 (Epic #30, milestone v0.4.0)
- Dépend de : spec #191 (moteur à plusieurs), #192 (écran partagé, fenêtre de fin à plusieurs), 062 (cités), 064
  (Conquête en solitaire, fin par conquête), 012 (formes du plateau), 035 (piste de gloire), 040 (réputation)
- Livret : MKUE p. 19 (*Full Conquest*, *Blitz Conquest*) ; p. 14 (*Map Shape*) ; p. 15 (*Standard Achievements
  Scoring*) ; p. 10 (*City Assaults*) ; p. 7, 8.d ; p. 3 et 4, 2.c
- Crates touchées : arcanum-core, arcanum-persistance (empreinte du format), arcanum-i18n (libellés), arcanum-ui

## Objectif

À 2, 3 ou 4 joueurs, on peut choisir à la nouvelle partie **Conquête éclair** (*Blitz Conquest*, 4 manches)
ou **Conquête totale** (*Full Conquest*, 6 manches) : trouver et conquérir toutes les cités, chacun pour soi.
Le plateau, les cités et les règles spéciales suivent le nombre de joueurs ; à la fin, chacun marque ses
Hauts Faits avec titres et ses points de cités, et la plus grande Gloire l'emporte.

## Règles

- **Joueurs** (MKUE p. 19) : de 2 à 4, tous humains, sans joueur fantôme. Ces deux scénarios ne se jouent
  pas seuls (L1). Le combat entre joueurs reste interdit jusqu'à #194 : finir son déplacement sur la case
  d'un autre donne la retraite forcée, comme dans la Première reconnaissance à plusieurs (spec #191).
  #194 l'ouvrira dans ces deux scénarios.
- **Plateau** (MKUE p. 19, *Map* ; p. 14) :

  | | 2 joueurs | 3 joueurs | 4 joueurs |
  |---|---|---|---|
  | Forme, Conquête éclair | en pyramide standard | en pyramide standard | ouvert limité à 4 colonnes |
  | Forme, Conquête totale | en pyramide standard | en pyramide standard | ouvert (5 colonnes) |
  | Tuiles de campagne, éclair / totale | 6 / 8 | 7 / 9 | 9 / 11 |
  | Tuiles royaume de cité | 2 | 3 | 4 |
  | Tuiles royaume sans cité | 1 | 2 | 3 |

  « En pyramide » est la forme *Wedge Map* de la p. 14 : pas de tuile royaume sur la côte
  (`MapShape::StandardWedge`, spec 064). La forme ouverte part de la tuile B et révèle trois tuiles à la
  mise en place (`MapShape::Open`, spec 012, déjà testée : `scenario_mise_en_place.rs`). Tuiles de campagne
  mélangées. Le jeu de base a 11 tuiles de campagne, 4 de cité et 4 sans cité : le plus grand cas (totale à 4)
  tient.
- **Cités** (MKUE p. 19, *Cities*) : toutes de niveau 3 (éclair) ou 4 (totale), quel que soit l'ordre de
  révélation (`CityLevels` d'un seul niveau, le dernier valant pour les suivantes, spec 062). La variante
  « niveau des cités au choix » (*Variants*) est hors périmètre.
- **Manches** : Conquête éclair 4 (Jour, Nuit, Jour, Nuit) ; Conquête totale 6.
- **Contenu** : unités d'élite et les 28 actions avancées (*use all the game features*), comme Conquête en
  solitaire. Sorts compétitifs et compétence interactive retirés comme dans la Première reconnaissance à
  plusieurs (spec #191, D2 ; suite dans l'issue #206).
- **Tactiques** : comme à plusieurs (spec #191) : choisies par Gloire croissante, toutes reprises à chaque
  manche (MKUE p. 4, 3).
- **Règles spéciales de Conquête éclair** (MKUE p. 19, *Special Rules*) :
  - chaque joueur commence avec 1 Gloire ;
  - **ligne de la piste de gloire** : chaque fois que la Gloire d'un joueur franchit une ligne de la piste,
    il gagne 1 Gloire de plus. Une ligne est un seuil de niveau (`levels.ron` : 3, 8, 15, 24…, spec 035 ;
    Compendium, *Variants*, départ à un niveau supérieur : « add 1 Fame per level »). Le bonus vient aussitôt,
    dans le même enchaînement que la Gloire qui l'a provoqué ; deux lignes franchies d'un coup donnent 2. Le
    passage de niveau reste en fin de tour (MKUE p. 11, 6), sur la Gloire bonus comprise. La Gloire de
    ligne peut elle-même franchir une ligne ; elle reste dans la Gloire finale, mais les points du décompte
    final n'en donnent pas (D2) ;
  - chaque joueur commence avec la Réputation +2, soit +1 à l'interaction (`reputation.ron`) ;
  - un dé de plus dans la Source et une unité de plus dans l'offre, à la mise en place et à chaque nouvelle
    manche (FAQ p1, *Combien de dés et Unités* : « un de plus si vous jouez le scénario Conquête Eclair » ;
    Compendium, *Setup* S1).
- **Cités à plusieurs** (MKUE p. 10, *City Assaults*) : un joueur qui ne vainc pas tous les défenseurs pose
  ses Boucliers et se retire ; un autre peut ensuite attaquer les défenseurs restants (Compendium, *Cities*
  S23). La cité est conquise quand ses derniers défenseurs tombent ; son Seigneur est celui qui y a le plus de
  Boucliers, à égalité celui du premier posé (2.a ; `CityState::leader_of`, spec 062). L'assaut coopératif
  est hors périmètre (v0.5.0, Epic #196).
- **Cité conquise** : plusieurs figurines peuvent y être (MKUE p. 7, 8.d) ; y finir son déplacement sur un
  autre joueur n'est ni une attaque ni une cause de retraite forcée. Tout joueur peut y interagir, même sans
  Bouclier dessus (Compendium, *Cities* S19), avec +1 d'influence par Bouclier qu'il y a posé (S21) ; bonus de
  limite de main par joueur : +2 au Seigneur, +1 avec un Bouclier (carte de cité ; déjà par joueur,
  `GameState::city_hand_bonus`, spec 062). La figurine reste sur la case de la cité : la « carte de cité devant
  le Seigneur » n'est qu'un repère physique.
- **Fin du scénario** (MKUE p. 19, *Scenario End*) : quand la dernière cité du scénario est conquise, tous les
  joueurs, le conquérant compris, jouent un dernier tour, à partir du suivant dans l'ordre du tour ; si la
  manche finit pendant ces tours, la partie finit aussitôt. C'est le mécanisme de la Première reconnaissance à
  plusieurs (spec #191, `LastTurnAnnounced`) déclenché par la conquête (`conquest_last_turn`, spec 064).
  « Toutes les cités » : celles du scénario, révélées ou non (Compendium, *Final Scoring* S3). Sinon, fin à la
  limite de manches (MKUE p. 4, 5.a).
- **Décompte** (MKUE p. 19, *Scoring* ; carte de score, *Conquest Scenarios* : `cartes/sites-et-cites.md`) :
  Hauts Faits avec titres (spec #191), plus, pour chaque cité **conquise** : 7 Gloire à son Seigneur, 4 à
  chaque autre joueur qui y a au moins un Bouclier. Les Boucliers sur une cité non conquise ne comptent pas
  (Compendium, *Final Scoring* S2), ni dans Le Conquérant (MKUE p. 15 : forteresses, tours, monastères).
  **Le Conquérant de cités** (*Greatest City Conqueror*) : +5 à celui qui marque le plus de points de cités,
  +2 à chacun en cas d'égalité ; rien si personne n'en marque (D3). Vainqueur : la plus grande Gloire finale,
  égalité partagée (spec #191). « Mission accomplie » si toutes les cités sont conquises, sinon « échouée »
  (*If you conquered all the cities, your mission was successful*), sans effet sur le vainqueur.

## Modèle

Termes du glossaire : Seigneur de la cité, Bouclier, forme du plateau de jeu (en pyramide, ouverte), Titre,
Vainqueur. **Termes nouveaux**, ajoutés au glossaire par cette PR :

| Livret EN | Français | Code |
|---|---|---|
| Blitz Conquest | Conquête éclair (FAQ p1) | `ScenarioId::BlitzConquest` |
| Full Conquest | Conquête totale (D1) | `ScenarioId::FullConquest` |
| Greatest City Conqueror | Le Conquérant de cités | `PlayerStanding::city_title` |
| Line (on the Fame track) | Ligne de la piste de gloire ; Gloire de ligne (le bonus éclair) | `Event::LineFameGained` |
| City points (leader, contributor) | Points de cités (Seigneur, contributeur) | `CityPoints` |

Données nouvelles :

- **Scénario** : deux identifiants ; une règle « nombre de joueurs » (seul, à plusieurs, ou les deux) qui
  remplace le booléen `multiplayer()` ; un « coup de pouce éclair » (`BlitzRule` : Gloire et Réputation de
  départ, dé et unité en plus, Gloire de ligne), absent des autres scénarios ; un décompte
  `FinalScoring::CompetitiveConquest`. `Scenario::for_players` donne la table des Règles. Champs nouveaux en
  `#[serde(default)]` : une sauvegarde d'avant se recharge sans migration ; l'empreinte du format est
  régénérée (spec #52, C12).
- **Décompte** : par joueur, les points de cités (cités dont il est Seigneur, cités où il a contribué, total)
  et son éventuel titre de Conquérant de cités ; l'issue de la mission (toutes conquises ou non).
- Rien de neuf pour les Boucliers des cités, le Seigneur ou la progression de conquête : `CityState` et
  `conquest_progress` (spec 064) servent déjà à plusieurs.

## Actions et événements

| Action | Validation (refusée si…) | Événements produits |
|---|---|---|
| Nouvelle partie (`GameConfig`) | Conquête éclair ou totale avec un seul héros (`ConfigError::NeedsSeveralPlayers`, L1) | `GameStarted`… comme aujourd'hui, avec Gloire et Réputation de départ dans l'état initial du joueur en éclair |
| Toute action qui fait gagner de la Gloire | inchangée | en plus, en Conquête éclair, `LineFameGained` juste après l'événement qui fait franchir une ou plusieurs lignes |

| Événement | Effet de `apply` | Révèle une information ? | Point de non-retour ? |
|---|---|---|---|
| `LineFameGained { player, fame }` | Gloire du joueur + `fame` (une par ligne franchie) | Non (Gloire publique) | Non : il suit l'événement de Gloire, qui décide |

## Comportements attendus

Tests moteur dans `crates/arcanum-core/tests/conquetes.rs` (nouveau), à **état posé** comme
`conquete_en_solitaire.rs` : une cité à moitié assaillie ou la dernière cité à prendre ne s'atteignent pas en
quelques tours sur une graine. Pas de parcours de bout en bout nouveau : la conquête complète d'une partie à
plusieurs demanderait des dizaines de tours ; la fin et le décompte se vérifient sur des états posés, et la
mise en place sur une graine fixe.

**Mise en place**

- **C1** — Conquête éclair à 2 : coin standard, tuile A, 6 tuiles de campagne mélangées, 2 de cité, 1 sans
  cité, 4 manches, cités de niveau 3, élites et 28 actions avancées, sans sorts compétitifs, tactiques par
  Gloire croissante toutes reprises, pas de joueur fantôme, décompte `CompetitiveConquest`, fin
  `AllCitiesConquered` (`blitz_conquest_for_two_players`) — MKUE p. 19.
- **C2** — Conquête éclair à 3 puis à 4 : 7 / 3 / 2 en pyramide standard ; 9 / 4 / 3 en ouvert limité à 4 colonnes,
  tuile B et trois tuiles révélées (`blitz_conquest_map_by_player_count`) — MKUE p. 19 ; p. 14.
- **C3** — Conquête totale à 2, 3 et 4 : 8, 9, 11 tuiles de campagne ; cités = joueurs, sans cité = joueurs − 1 ;
  6 manches ; cités de niveau 4 ; coin standard à 2 et 3, ouvert à 5 colonnes à 4
  (`full_conquest_map_by_player_count`) — MKUE p. 19.
- **C4** — Conquête éclair à 3 : 6 dés dans la Source et 6 unités dans l'offre à la mise en place, puis encore
  6 et 6 à la nouvelle manche (`blitz_adds_a_die_and_a_unit`) ; Conquête totale à 3 : 5 et 5 comme aujourd'hui
  (`mana::source_size`, `unit_offer_size`, spec #191) — MKUE p. 19 ; FAQ p1.
- **C5** — Conquête éclair : chaque joueur commence à 1 Gloire, niveau 1, et Réputation +2 ; dans un village,
  son bonus de réputation à l'interaction est +1 (`blitz_starting_fame_and_reputation`) ; Conquête totale :
  0 et 0 (`full_conquest_starts_at_zero`) — MKUE p. 19 ; p. 3.

**Gloire de ligne (Conquête éclair)**

- **C6** — Léa a 7 Gloire ; elle vainc des Gardes (`enemies.ron`, Guardsmen : gloire 3) : 10, puis
  `LineFameGained` de 1 : 11. En fin de tour, elle passe au niveau 3 (`blitz_line_gives_one_fame`) — MKUE p. 19 ;
  p. 11, 6.
- **C7** — Léa a 2 Gloire ; une Gloire de 6 d'un coup franchit les lignes 3 et 8 : `LineFameGained` de 2, total
  10 (`blitz_two_lines_give_two_fame`).
- **C8** — Atteindre exactement un seuil compte comme franchir sa ligne : de 5 à 8 donne 9
  (`blitz_reaching_a_threshold_crosses_its_line`) — un seuil de `levels.ron` est la première case du niveau.
- **C9** — Chaînage (D2) : Léa a 7 Gloire, en gagne 7 : 14, ligne 8 franchie, +1 : 15, ligne 15 franchie, +1 :
  16 ; un seul événement `LineFameGained` de 2 (`blitz_line_fame_can_cross_a_line`).
- **C10** — Conquête totale : aucune Gloire de ligne (`full_conquest_has_no_line_fame`).
- **C11** — Une Gloire de ligne gagnée dans un combat se défait avec lui tant que le combat peut l'être : elle
  suit l'événement qui la provoque et n'est pas un point de non-retour (`line_fame_follows_its_fame_on_undo`) —
  spec 024.

**Cités à plusieurs**

- **C12** — Cité verte de niveau 3 (`cities.ron` : Grey, Grey, Brown, trois défenseurs) : Léa en vainc un, échoue et se retire (1 Bouclier) ; Sam
  vainc les deux autres : cité conquise, Seigneur Sam (2 contre 1) (`city_leader_is_most_shields`) — MKUE p. 10,
  *City Assaults* 2.a.
- **C13** — Même chose avec un défenseur pour Léa puis un pour Sam : égalité, Seigneur Léa, premier Bouclier
  posé (`city_leader_tie_goes_to_first_shield`) — MKUE p. 10, 2.a.
- **C14** — Léa est sur la cité conquise ; Sam y entre et y finit son déplacement : pas d'attaque, pas de
  retraite forcée en fin de tour, et il peut y interagir (`conquered_city_hosts_several_heroes`) — MKUE p. 7, 8.d.
  Aujourd'hui `other_player_on` n'excepte que le portail.
- **C15** — Sam, sans Bouclier sur la cité conquise par Léa, y interagit sans bonus de Bouclier ; avec un
  Bouclier, +1 d'influence (`any_player_interacts_in_a_conquered_city`) — Compendium, *Cities* S19, S21 ; comme
  en solo (spec 062, test `city_interaction_adds_shield_bonus`).
- **C16** — Bonus de limite de main à côté de la cité conquise : Seigneur +2, autre joueur avec Bouclier +1,
  sans Bouclier 0 (`city_hand_bonus_per_player`) — carte de cité ; `city_hand_bonus`, spec 062.

**Fin du scénario**

- **C17** — À 3 (Léa, Sam, Max dans l'ordre du tour), Sam conquiert la dernière cité : Max, Léa puis Sam jouent
  un dernier tour, puis la partie finit, raison « toutes les cités conquises »
  (`last_city_gives_everyone_one_last_turn`) — MKUE p. 19 ; comme spec #191, test
  `city_reveal_gives_everyone_one_last_turn`.
- **C18** — La manche finit pendant ces derniers tours (fin annoncée par Max) : la partie finit aussitôt
  (`round_end_during_conquest_last_turns_ends_game`) — MKUE p. 19.
- **C19** — Conquête éclair : la 4e manche finit avec une cité non conquise : fin, raison « dernière manche »
  (`blitz_ends_after_four_rounds`) — MKUE p. 4, 5.a.

**Décompte**

- **C20** — Conquête totale à 3, deux cités conquises : la bleue de niveau 4 (trois défenseurs) (Seigneur Léa, Boucliers Léa ×2, Sam ×1), la rouge (Seigneur Léa,
  Léa ×3) ; une verte révélée non conquise avec un Bouclier de Sam. Points de cités : Léa 14 (Seigneur de 2), Sam
  4 (contributeur de 1), Max 0 (`city_points_leader_and_contributors`) — carte de score ; Compendium, *Final
  Scoring* S2.
- **C21** — Le Conquérant de cités : Léa +5 ; si Sam était aussi Seigneur d'une cité et contributeur d'une autre
  (11 contre 11), +2 chacun ; si aucune cité n'est conquise, personne (`greatest_city_conqueror_bonus`) — MKUE
  p. 19 ; D3.
- **C22** — Les Boucliers des cités ne comptent pas dans Le Conquérant
  (`city_shields_stay_out_of_the_conqueror`) — MKUE p. 15 ; comme spec 064, test
  `city_shields_score_nothing_in_solo`.
- **C23** — Total = Gloire + Hauts Faits avec titres + points de cités + Conquérant de cités ; vainqueur la plus
  grande Gloire, égalité partagée ; mission accomplie si toutes les cités sont conquises
  (`competitive_conquest_total_and_outcome`) — MKUE p. 19 ; spec #191.

**Vue, sauvegarde et refus**

- **C24** — `PlayerView::final_scores` porte pour chaque joueur ses points de cités (Seigneur, contributeur,
  total) et son bonus de Conquérant de cités ; `PlayerView::conquest_progress` (« 1/3 ») est le même pour
  chaque joueur (`view_shows_city_points_for_everyone`).
- **C25** — Une partie de Conquête éclair à 2 se sauvegarde et se recharge à l'identique, Gloire de ligne
  comprise (`blitz_save_round_trip`) ; l'empreinte du format est régénérée (spec #52, C12).

**Écran** (`crates/arcanum-ui/tests/conquetes.rs`, nouveau)

- **C26** — Nouvelle partie : la liste montre Première reconnaissance, Conquête en solitaire, Conquête éclair,
  Conquête totale, Bac à sable (`ScenarioId::ALL`). Choisir Conquête éclair avec un seul joueur passe à 2 joueurs
  (le second avec le premier héros libre), grise le bouton « 1 » et affiche « Ce scénario se joue de 2 à
  4 joueurs. » (`conquest_scenarios_need_two_players`).
- **C27** — Fiche de chaque scénario : toutes ses clés existent en fr et en en, sans variante `several_`
  (`conquest_sheets_are_complete`).
- **C28** — Fenêtre de fin : sous les Hauts Faits, une ligne « Cités » par joueur (« Seigneur de 2,
  contributeur de 1 : 18 », titre « +5 » ou « +2 » comme les Hauts Faits), puis le total ; au-dessus du tableau,
  « Mission accomplie ! » ou l'échec (`final_window_lists_city_points`).
- **C29** — Barre du haut (issue #464 ; d'abord le panneau de droite) : « Cités conquises : 1/3 » pour chaque joueur, comme en solo (spec 064)
  (`conquest_progress_for_every_player`).
- **C30** — Après la conquête de la dernière cité, le bandeau `scenario.last_turn_next_conquest`, puis
  le bandeau « Dernier tour de la partie » (issue #470) pour chacun, à son tour (`conquest_last_turn_banners`).

### Tests existants touchés

- `crates/arcanum-core/tests/nouvelle_partie.rs`, `playable_scenarios_in_screen_order` : la liste passe à
  cinq scénarios.
- `crates/arcanum-ui/tests/nouvelle_partie.rs`, test des clés de fiche (ligne ~450) : deux scénarios de plus.
- `crates/arcanum-ui/tests/tableau_des_scores.rs` (~ligne 638) : valeurs du filtre « Scénario » dans l'ordre de
  `ScenarioId::ALL`, si le test les énumère.
- Lecteurs de `Scenario::multiplayer()` (`config.rs`, `scenario.rs`, `new_game.rs`) : remplacé par la règle du
  nombre de joueurs ; aucun test ne l'appelle directement.
- `has_missing_line` (`new_game.rs`) : `match` exhaustif, deux bras de plus.

## Cas limites et refus

- **L1** — `GameConfig` d'une Conquête éclair ou totale avec un seul héros : refusée
  (`ConfigError::NeedsSeveralPlayers`) (`conquest_refuses_one_player`).
- **L2** — Gloire de ligne au-delà du niveau 10 (99 Gloire) : plus de ligne, plus de bonus
  (`no_line_after_the_last_level`).
- **L3** — En Conquête éclair, les points du décompte final (Hauts Faits, titres, points de cités) ne donnent
  pas de Gloire de ligne, même s'ils franchissent une ligne ; la Gloire de ligne gagnée pendant la partie est
  dans la Gloire finale (D2) (`final_scoring_gives_no_line_fame`).
- **L4** — Finir son déplacement sur un autre joueur hors cité conquise et portail : retraite forcée comme en
  spec #191 (`ending_on_another_player_outside_a_city_withdraws`).
- **L5** — Une cité non conquise où un autre joueur a déjà échoué : y entrer reste un assaut contre les seuls
  défenseurs restants (spec 062, `second_assault_faces_remaining_defenders`), avec ses propres Boucliers à la
  suite des siens.

## Information cachée

Tout est public : Gloire (et Gloire de ligne), Boucliers des cités, Seigneur, points de cités. Champs de la vue
ajoutés : dans `final_scores`, les points de cités et le titre de Conquérant de cités de chaque joueur, et
l'issue de la mission. `conquest_progress` existe déjà (spec 064).

## Libellés (i18n)

Clés nouvelles (fr / en) :

| Clé | fr | en |
|---|---|---|
| `scenario.blitz_conquest.name` | Conquête éclair | Blitz Conquest |
| `scenario.blitz_conquest.tagline` | Conquête en 4 manches, à plusieurs | Four-round conquest for 2 to 4 |
| `scenario.blitz_conquest.flavor` | Deux jours et deux nuits pour prendre toutes les cités : le Conseil vous a donné plus de pouvoir, mais chacun joue pour sa propre gloire. | Two days and two nights to take every city: the Council gave you extra power, but each of you plays for their own fame. |
| `scenario.blitz_conquest.length` | 4 manches (2 jours et 2 nuits) | 4 rounds (2 days and 2 nights) |
| `scenario.blitz_conquest.players` | 2 à 4 | 2 to 4 |
| `scenario.blitz_conquest.kind` | Compétitif | Competitive |
| `scenario.blitz_conquest.objective` | Trouver et conquérir toutes les cités, de niveau 3 (une par joueur).\nLe plus de gloire gagne. | Find and conquer every city, all level 3 (one per player).\nMost fame wins. |
| `scenario.blitz_conquest.special_rules` | Plateau en pyramide à 2 ou 3 joueurs ; à 4, plateau ouvert limité à 4 colonnes. Pas de tuile royaume sur la côte de la pyramide.\nChacun commence avec 1 gloire et la réputation +2.\nChaque ligne franchie sur la piste de gloire rapporte 1 gloire de plus.\nUn dé de plus dans la Source et une unité de plus dans l'offre.\nTactiques choisies par gloire croissante ; toutes sont reprises à chaque manche.\nPas de combat entre joueurs pour l'instant : finir sur la case d'un autre oblige à se retirer. | Wedge map for 2 or 3 players, open map with 4 columns for 4; no core tile on the coast of a wedge.\nEveryone starts with 1 fame and reputation +2.\nEach line crossed on the fame track gives 1 extra fame.\nOne more die in the Source and one more unit in the offer.\nTactics are chosen by lowest fame first; all return each round.\nNo combat between players yet: ending on another player's space forces a withdrawal. |
| `scenario.blitz_conquest.game_end` | Toutes les cités conquises : tous les joueurs, le conquérant compris, jouent un dernier tour. Si la manche se termine pendant ce tour, la partie s'arrête aussitôt.\nSinon, la partie s'arrête à la fin de la 4e manche. | All cities conquered: every player, the conqueror included, plays one last turn. If the round ends during it, the game ends at once.\nOtherwise, the game ends after round 4. |
| `scenario.blitz_conquest.scoring` | Gloire et Hauts Faits, avec les titres.\nPar cité conquise : 7 à son Seigneur, 4 à chaque autre joueur qui y a un Bouclier ; +5 au plus de points de cités (+2 chacun à égalité).\nLe plus de gloire gagne ; en cas d'égalité, la victoire est partagée. | Fame and achievements, with titles.\nFor each conquered city: 7 to its leader, 4 to each other player with a shield on it; +5 to the most city points (+2 each if tied).\nMost fame wins; a tie shares the victory. |
| `scenario.full_conquest.*` | mêmes rubriques ; `length` « 6 manches (3 jours et 3 nuits) », `tagline` « La conquête complète, à plusieurs », `objective` niveau 4, `special_rules` sans les trois lignes éclair et « à 4, plateau ouvert », `game_end` « 6e manche » | same fields; « 6 rounds (3 days and 3 nights) », « The full conquest for 2 to 4 », level 4, no Blitz lines, « open map with 5 columns for 4 », « after round 6 » |
| `new_game.several_only` | Ce scénario se joue de 2 à 4 joueurs. | This scenario is for 2 to 4 players. |
| `score.city_points` | Cités (Seigneur de {leader}, contributeur de {contributor}) : {points} | Cities (leader of {leader}, contributor to {contributor}): {points} |
| `score.city_conqueror` | Le Conquérant de cités | Greatest City Conqueror |

`score.city_points` avec `{leader}` = 2, `{contributor}` = 1, `{points}` = 18 : « Cités (Seigneur de 2,
contributeur de 1) : 18 » ; en : « Cities (leader of 2, contributor to 1): 18 ». Le titre s'ajoute par la clé
existante `score.title_bonus` (« {points} (titre {bonus}) », relue dans `fr.json` sur `main`) : « 18 (titre +5) ».

Clés réutilisées, relues dans `assets/i18n/fr.json` de `main` : `scenario.cities_progress` (« Cités conquises :
{conquered}/{total} » → « Cités conquises : 1/3 ») ; `scenario.last_turn_next_conquest` (« Toutes les cités sont
conquises : après ce tour, encore un dernier tour. ») ; `scenario.last_turn` (« Dernier tour de la partie » depuis l'issue #470) ;
`score.outcome.success` (« Mission accomplie ! ») et `score.outcome.failure` (« Mission échouée : des cités
restent à conquérir. ») ; `score.reason.all_cities_conquered`, `score.reason.last_round`, `score.winner`,
`score.shared_victory`. Aucun symbole nouveau : lettres, chiffres, « + », « : » et parenthèses, déjà affichés.

## Interface

- **Liste des scénarios** et **étape Joueurs** (C26, `NewGameScreen`, `PlayersStep::locked`) : bouton « 1 »
  grisé, note `new_game.several_only` à la place de `new_game.solo_only`.
- **Fiche du scénario** (C27) : les rubriques ci-dessus, comme les autres fiches (spec 078).
- **Barre du haut** (C29, issue #464, `PlayerView::conquest_progress`) : « Cités conquises : n/N ».
- **Bandeaux de fin** (C30, `PlayerView::last_turn`) : comme la Conquête en solitaire.
- **Fenêtre de fin à plusieurs** (C28, `PlayerView::final_scores`) : ligne Cités et issue de la mission ; mise
  en page : vérification à l'œil.
- **Plateau ouvert à 4 joueurs** : vérification à l'œil (dessin des formes ouvertes déjà testé,
  `affichage_plateau.rs`, spec 075) ; **deux figurines sur une cité conquise** : décalées comme sur le portail
  (spec #192), vérification à l'œil.

**Parties préparées** (`docs/verification-manuelle.md`) :

- `conquete-eclair-depart` : Conquête éclair à 4 (Léa Arythea, Sam Tovak, Max Goldyx, Zoé Norowas), graine
  fixe, juste après la mise en place : plateau ouvert à 4 colonnes et trois tuiles, Source de 7 dés, offre de
  7 unités, Gloire 1 et Réputation +2 dans les encarts ; fiche du scénario à l'étape Scénario.
- `conquete-cite-partagee` : Conquête totale à 2, manche 3, Léa sur une cité bleue conquise (Seigneur Léa, un
  Bouclier de Sam), Sam à côté avec de quoi y entrer : il entre, les deux figurines se partagent la case, il
  interagit (+1 de Bouclier), la limite de main de chacun en fin de tour.
- `conquete-eclair-derniere-cite` (le nom `conquete-derniere-cite` était déjà pris par la Conquête en solitaire, spec 064) : Conquête éclair à 2, dernière cité verte niveau 3 dont il reste un défenseur,
  Léa voisine avec de quoi le vaincre, Gloire 13 : la victoire lui fait franchir la ligne 15 et donne 1 Gloire de ligne, le bandeau de
  dernier tour, le tour de Sam puis celui de Léa, la fenêtre de fin avec les lignes Cités et « Mission
  accomplie ! ». Défenseur et main choisis au fil d'implémentation et notés dans le tableau des parties.

### Raccourcis clavier

Aucun.

## Hors périmètre

- Combat entre joueurs dans ces scénarios : #194.
- Sorts compétitifs et compétences interactives : issue #206.
- Jeu en équipe (MKUE p. 19, *Team Game* ; p. 15), Mégapole, niveau des cités au choix (*Variants*).
- Autres scénarios compétitifs (MKUE p. 21-22), assaut coopératif et scénarios coopératifs (v0.5.0, Epic #196).
- Joueurs automatiques (v0.6.0).

## Questions ouvertes

Aucune.

## Décisions (Mathieu, 2026-12-09 ; spec validée le même jour)

- **D1 — Nom français** : « Conquête totale » pour *Full Conquest*, « Conquête éclair » pour *Blitz Conquest*
  (FAQ p1).
- **D2 — Gloire de ligne** : gagnée pendant la partie, elle peut elle-même franchir une ligne (C9) et reste
  dans la Gloire finale ; les points du décompte final (Hauts Faits, cités…) n'en donnent pas (L3).
- **D3 — Conquérant de cités** : aucun bonus quand personne n'a de points de cités, comme les Hauts Faits à
  égalité à 0 (MKUE p. 15).
