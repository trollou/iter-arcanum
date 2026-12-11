# #198 — Scénarios coopératifs Coopération totale et Coopération éclair

- Statut : à valider
- Issue : #198 (Epic #196, milestone v0.5.0)
- Dépend de : spec #191 (moteur à plusieurs), #192 (écran partagé), #193 (conquêtes à plusieurs : `BlitzRule`,
  formes ouvertes, cités à plusieurs, dernier tour par conquête), 060 (tactiques), 061 (joueur fantôme), #21 (encart
  du fantôme), 062 (cités), 064 (Conquête en solitaire : `ConquestScore`), #74 (tableau des scores)
- Livret : MKUE p. 20 (*Full Cooperation*, *Blitz Cooperation*) ; p. 15 (*Dummy Player*, *Team Rules*, *Standard
  Achievements Scoring*) ; p. 14 (*Fully Open Map*) ; p. 4, 3 (ordre du tour) ; p. 6, 3 (fin de la manche) ; carte
  de score, *Co-op and Solo Scenarios* (`cartes/sites-et-cites.md`)
- Compendium : *Scenarios* Q8, S9, O30 ; *Dummy Player* S1 à S3 ; *Final Scoring* S3 ; *Skill Tokens* S4, S5
- Crates touchées : arcanum-core, arcanum-persistance (empreinte du format, tableau des scores), arcanum-i18n
  (libellés), arcanum-ui
- Implémentation proposée en **deux fils** (moteur, contenu et persistance ; puis libellés, écran, parties préparées,
  vérification à l'œil et docs) : le moteur et l'écran changent tous deux (CLAUDE.md, grosse spec). L'issue est
  estimée Medium : à passer en High si Mathieu est d'accord (Q6).

## Objectif

À 2 ou 3 joueurs (Q1), on peut choisir à la nouvelle partie **Coopération totale** (*Full Cooperation*, 6 manches) ou
**Coopération éclair** (*Blitz Cooperation*, 4 manches) : les héros forment une seule équipe contre le jeu, avec un
joueur fantôme qui donne le tempo, et doivent conquérir toutes les cités. À la fin, l'équipe a un seul score et gagne
ou perd ensemble.

## Règles

- **Joueurs** (MKUE p. 20, *Players: 2 or 3* ; p. 15, *Dummy Player*, Note 3) : 2 ou 3 humains, plus le joueur
  fantôme. Le jeu de base n'a que 4 héros et le fantôme en prend un : à 4 joueurs, il n'en reste aucun (Q1).
  L'issue disait « de 2 à 4 » : le livret dit 2 ou 3.
- **Plateau** (MKUE p. 20, *Map* ; p. 14, *Fully Open Map*) : forme **ouverte sur 5 colonnes** (`MapShape::Open
  (Columns::Five)`, déjà jouée par la Conquête totale à 4, spec #193), tuile de départ B et trois tuiles révélées,
  tuiles de campagne mélangées :

  | | 2 joueurs | 3 joueurs |
  |---|---|---|
  | Tuiles de campagne, totale / éclair | 8 / 7 | 10 / 8 |
  | Tuiles royaume de cité, totale / éclair | 3 / 2 | 4 / 3 |
  | Tuiles royaume sans cité, totale / éclair | 2 / 1 | 3 / 2 |
  | Niveaux des cités dans l'ordre de révélation, totale | 5, 5, 8 | 5, 5, 5, 11 |
  | Niveaux des cités dans l'ordre de révélation, éclair | 5, 8 | 5, 8, 11 |

  Les niveaux suivent l'ordre de révélation (`CityLevels`, spec 062) : en Coopération totale, *the final one
  revealed* est la dernière de la liste. Le plus grand cas (totale à 3 : 10, 4, 3) tient dans le jeu de base
  (11, 4, 4). La variante « niveaux au choix » et la Mégapole (*Variants*) sont hors périmètre.
- **Manches** : Coopération totale 6 (Jour, Nuit, Jour, Nuit, Jour, Nuit) ; Coopération éclair 4.
- **Contenu** (MKUE p. 20, *Cards and Skills*) : unités d'élite et les 28 actions avancées, comme les conquêtes ;
  les quatre sorts compétitifs retirés (`SpellSet::WithoutCompetitive`) ; compétence interactive compétitive absente
  du contenu (spec #191, D2). **Compétence coopérative** (Compendium, *Skill Tokens* S5 ; `cartes/heros-et-competences.md`,
  *Compétences coopératives*) : en coopératif elle remplace la compétitive, et un allié peut la « rendre » pour en
  tirer l'avantage. Proposition : retirée dans cette spec comme à plusieurs (9 compétences par joueur, spec #191 C4
  corrigé), le retour par un allié dans une issue à part (Q2).
- **Joueur fantôme** (MKUE p. 15, *Dummy Player*) : celui de la spec 061, à plusieurs pour la première fois :
  - son héros est tiré parmi ceux qu'aucun joueur n'a pris (à 3 joueurs, le seul restant), ou choisi dans les Options
    parmi eux comme en solo (Q5) ; trois cristaux d'après son héros (`heroes.ron`, `dummy_crystals`) ;
  - il ne compte pas pour les dés de la Source ni pour l'offre d'unités (*Note*) : `source_size` et `unit_offer_size`
    du nombre de joueurs humains, comme aujourd'hui (spec #191) ;
  - **pas de compétences** : il n'en ajoute à l'offre commune qu'en solo (Compendium, *Dummy Player* S1) ; ses jetons
    de compétence ne sont pas tirés ;
  - **son tour** est celui de la spec 061 (trois cartes, plus une par cristal de la couleur de la dernière ; deck vide
    au début de son tour : il annonce la fin de la manche), à sa place dans l'ordre du tour (ci-dessous) ;
  - **nouvelle manche** : l'action avancée la plus basse de l'offre va dans son deck, le sort le plus bas lui donne un
    cristal de sa couleur, comme en solo (spec 061).
- **Tactiques** (MKUE p. 20, *Special Rules* ; Compendium, *Scenarios* Q8) :
  - au début de chaque manche, le fantôme **tire d'abord** une tactique au hasard parmi celles qui restent, puis les
    joueurs choisissent par Gloire croissante, à égalité le plus bas dans l'ordre du tour (MKUE p. 4, 3.a ; comme
    spec #191) ;
  - l'ordre du tour suit les numéros des tactiques, **fantôme compris** (MKUE p. 4, 3.c) : il peut jouer entre deux
    joueurs ;
  - **retrait** : à la fin de chaque manche, l'équipe retire de la partie **une** des tactiques prises par les joueurs
    (pas celle du fantôme), d'un commun accord ; les autres reviennent. Pas de retrait à la fin des deux dernières
    manches (*This does not matter on the last day and the last night*). Qui valide le choix à l'écran : Q3.
- **Règles d'équipe** (MKUE p. 15, *Team Rules*, *except you are all one team* ; Compendium, *Scenarios* S9) :
  - pas de combat entre joueurs (`player_combat` faux) : finir son déplacement sur la case d'un allié, hors cité
    conquise et portail, donne la retraite forcée au dernier arrivé, comme à plusieurs sans combat (spec #191 ;
    #193 C14 pour la cité conquise) ;
  - **forteresse d'un allié** : y entrer quand elle est vide ne déclenche ni combat ni perte de Réputation, et l'on
    peut y recruter ses unités. Allié présent : entrée refusée, comme la forteresse d'un autre joueur présent (spec
    #191, D3) ;
  - **limite de main** : sur une forteresse de l'équipe ou à côté (la sienne ou celle d'un allié), +1 par forteresse
    **qu'on possède soi-même** (MKUE p. 15 ; Compendium, *Scenarios* S9) ; aujourd'hui seule la proximité d'une de
    ses propres forteresses compte (`keep_hand_bonus`, spec 043) ;
  - pas d'échange de cristaux, d'artefacts ni d'unités : rien à faire, le jeu n'en propose pas ;
  - la main d'un allié reste cachée (bandeau « à vous de jouer », spec #192) ;
  - cités : chacun attaque seul et pose ses Boucliers, le Seigneur est celui qui en a le plus (spec #193, *Cités à
    plusieurs*). L'assaut coopératif (MKUE p. 13) est l'issue #197.
- **Règles spéciales de Coopération éclair** (MKUE p. 20, *Additional Special Rules*) : exactement celles de Conquête
  éclair (`BlitzRule::Blitz`, spec #193) : 1 Gloire et Réputation +2 au départ, Gloire de ligne, un dé de plus dans la
  Source et une unité de plus dans l'offre.
- **Fin de la manche** (MKUE p. 6, 3 ; p. 15) : un joueur annonce la fin de la manche : chaque autre joueur, fantôme
  compris, joue encore un tour (le dernier tour du fantôme retourne des cartes, ou rien si son deck est vide, sans
  annoncer de nouveau ; spec 061, L2). Le fantôme annonce (deck vide au début de son tour) : chaque joueur humain
  joue encore un tour.
- **Fin du scénario** (MKUE p. 20, *Scenario End* ; Compendium, *Scenarios* O30) : quand la dernière cité est
  conquise, tous les joueurs **sauf le fantôme** jouent un dernier tour, à partir du suivant dans l'ordre du tour, le
  conquérant en dernier ; si la manche finit pendant ces tours, la partie finit aussitôt (O30, comme spec 064 et
  #193). « Toutes les cités » : celles du scénario, révélées ou non (Compendium, *Final Scoring* S3). Sinon, fin à la
  limite de manches.
- **Décompte** (MKUE p. 20, *Scoring* ; carte de score, *Co-op and Solo Scenarios*) : **un score d'équipe** :
  - base : la **plus faible Gloire** des joueurs (Gloire de ligne comprise en éclair) ;
  - Hauts Faits : dans chaque catégorie, seul compte le **meilleur** joueur ; pour La Victime, celui qui perd le plus
    (le plus de Blessures). **Pas de titres** ;
  - cités et temps, les lignes de la Conquête en solitaire (`ConquestScore`, spec 064) : +10 par cité conquise ; +15
    si toutes le sont ; +30 par manche non jouée ; +1 par carte du deck du fantôme ; +5 si la fin de la dernière
    manche n'a pas été annoncée (par un joueur ou le fantôme). Comme la spec 064 (Q2), les trois dernières lignes ne
    comptent que si la mission est accomplie (Q4) ;
  - **+10 si chaque joueur est Seigneur d'au moins une cité conquise** (carte de score, *co-op only*), même en cas
    d'échec : la carte ne le lie pas au succès (Q4) ;
  - **issue** : toutes les cités conquises, l'équipe a gagné (*you are all victorious*), sinon elle a échoué ; pas de
    vainqueur individuel. La variante « seul le plus faible score compte » (*Variants*) est hors périmètre.

## Modèle

Termes du glossaire : Joueur fantôme, Tactique, Retirer (une tactique) de la partie, Seigneur de la cité, Bouclier,
Hauts Faits, Gloire de ligne, forme ouverte. **Termes nouveaux**, ajoutés au glossaire par cette PR :

| Livret EN | Français | Code |
|---|---|---|
| Full Cooperation | Coopération totale (Q7) | `ScenarioId::FullCooperation` |
| Blitz Cooperation | Coopération éclair (Q7) | `ScenarioId::BlitzCooperation` |
| Team (all one team) ; ally, allied | Équipe ; allié | `Scenario::team` |
| Team score | Score d'équipe | `TeamScore` |
| Every player is a city leader | Chaque joueur Seigneur d'une cité | `ConquestLine::EveryoneLeader` |

Données nouvelles :

- **Scénario** : deux identifiants ; `PlayerCount::Cooperative` (2 ou 3) ; une règle d'équipe (`team` : alliés, pas
  de combat entre joueurs, forteresses partagées) ; `TacticOrder::DummyFirst` (le fantôme tire, puis les joueurs par
  Gloire croissante) et `TacticRemoval::OneByTeam` (une tactique de joueur retirée par l'équipe, sauf aux deux
  dernières manches) ; `DummyRule::Standard` à plusieurs (le refus `ConfigError::DummyWithSeveralPlayers` ne vaut plus
  pour ces scénarios) ; décompte `FinalScoring::Cooperative`. `Scenario::for_players` donne la table des Règles.
  Champs nouveaux en `#[serde(default)]` : une sauvegarde d'avant se recharge sans migration ; l'empreinte du format
  est régénérée (spec #52, C12).
- **État** : le fantôme prend place dans l'ordre du tour de la manche ; l'annonce de la fin de la manche peut venir
  de lui (aujourd'hui `round_announced` ne porte qu'un joueur, spec #192) ; le retrait de tactique en attente à la
  fin d'une manche, tant que l'équipe n'a pas choisi.
- **Décompte** : `TeamScore` : la Gloire de base (et de quel joueur), pour chaque Haut Fait la valeur retenue (et de
  quel joueur), le `ConquestScore` avec la ligne « chaque joueur Seigneur », le total, l'issue. Chaque joueur garde
  son `FinalScore` pour le détail.

## Actions et événements

| Action | Validation (refusée si…) | Événements produits |
|---|---|---|
| Nouvelle partie (`GameConfig`) | coopération avec 1 ou 4 héros (`ConfigError::CooperativePlayerCount`, L1) ; héros du fantôme pris par un joueur (`DummyHeroIsPlayerHero`, existant) | `GameStarted`… avec le fantôme ; en éclair, Gloire et Réputation de départ |
| Début de manche | — | `DummyTacticDrawn` **avant** les choix des joueurs (aujourd'hui après, Conquête en solitaire) |
| `TakeTactic` | comme aujourd'hui (tour de choix, tactique libre) | `TacticTaken` ; après le dernier joueur, l'ordre du tour (fantôme compris) et le premier tour |
| `RemoveTactic { tactic }` (nouvelle) | pas de retrait en attente ; tactique non prise par un joueur cette manche (celle du fantôme, une libre) ; joueur autre que celui qui valide (Q3) | `TacticRemovedByTeam { tactic }`, puis la suite de la fin de manche (nouvelle manche) |
| Fin du tour d'un joueur suivi du fantôme | inchangée | `TurnEnded`, `DummyTurnPlayed` ou `DummyAnnouncedEndOfRound`, puis `TurnStarted` du joueur suivant |
| `Move` dans la forteresse vide d'un allié | inchangée (allié présent : refusée, D3 #191) | `HeroMoved` seul : ni Réputation −1, ni garnison, ni combat |

| Événement | Effet de `apply` | Révèle une information ? | Point de non-retour ? |
|---|---|---|---|
| `TacticRemovedByTeam { tactic }` | la tactique quitte la partie (`removed_tactics`) | non (publique) | oui : il ferme la manche, comme `RoundEnded` |

`DummyTacticDrawn`, `DummyTurnPlayed`, `DummyAnnouncedEndOfRound` existent (spec 061) ; ils gagnent leur place dans
l'ordre du tour à plusieurs, sans nouveau champ si l'implémentation n'en a pas besoin.

## Comportements attendus

Tests moteur dans `crates/arcanum-core/tests/cooperation.rs` (nouveau), à **état posé** comme `conquetes.rs` (spec
#193) : la conquête de toutes les cités ne s'atteint pas en quelques tours sur une graine. Pas de parcours de bout en
bout nouveau. Joueurs des exemples : Léa (Arythea), Sam (Tovak), Max (Goldyx) ; fantôme Norowas (`dummy_crystals` :
White, White, Green).

**Mise en place**

- **C1** — Coopération totale à 2 : ouverte à 5 colonnes, tuile B et trois tuiles révélées, 8 tuiles de campagne
  mélangées, 3 de cité, 2 sans cité, 6 manches, cités 5, 5, 8 dans l'ordre de révélation, élites et 28 actions
  avancées, sans sorts compétitifs, fantôme, tactiques `DummyFirst` et `OneByTeam`, pas de combat entre joueurs,
  décompte `Cooperative`, fin `AllCitiesConquered` (`full_cooperation_for_two_players`) — MKUE p. 20.
- **C2** — Coopération totale à 3 : 10 / 4 / 3, cités 5, 5, 5, 11 (`full_cooperation_for_three_players`) — MKUE p. 20.
- **C3** — Coopération éclair à 2 puis à 3 : 7 / 2 / 1 et cités 5, 8 ; 8 / 3 / 2 et cités 5, 8, 11 ; 4 manches ; même
  forme (`blitz_cooperation_map_by_player_count`) — MKUE p. 20.
- **C4** — Coopération éclair à 2 : 1 Gloire et Réputation +2 par joueur, 5 dés dans la Source et 5 unités dans
  l'offre (2 joueurs + 2, + 1 éclair ; le fantôme ne compte pas) ; Coopération totale à 2 : 0, 0, 4 et 4
  (`cooperation_dice_units_and_starting_values`) — MKUE p. 20 ; p. 15, *Note* ; FAQ p1.
- **C5** — Coopération totale, Léa Arythea et Sam Tovak : le fantôme est Goldyx ou Norowas, au hasard de la graine,
  avec ses trois cristaux et son deck de 16 cartes mélangé ; à 3 avec Max Goldyx, c'est Norowas (`dummy_hero_is_a_free_hero`)
  — MKUE p. 15.
- **C6** — Le fantôme n'a pas de compétences (`DummyState::skills` vide) ; chaque joueur a 9 jetons de compétence
  (Q2) (`cooperative_dummy_has_no_skills`) — Compendium, *Dummy Player* S1.

**Tactiques et ordre du tour**

- **C7** — Début de la manche 1 (Jour) : le fantôme tire sa tactique avant tout choix (`DummyTacticDrawn` précède le
  premier `TacticTaken`) ; puis les joueurs choisissent par Gloire croissante, à égalité dans l'ordre du tour
  (`dummy_draws_its_tactic_first`) — MKUE p. 20.
- **C8** — Le fantôme a Planification (4), Léa Lève-tôt (1), Max Faux départ (2), Sam Départ flamboyant (5) : ordre du
  tour Léa, Max, fantôme, Sam ; à la fin du tour de Max, le fantôme joue (`DummyTurnPlayed`), puis le tour de Sam
  commence (`dummy_plays_at_its_place_in_turn_order`) — MKUE p. 4, 3.c ; p. 15.
- **C9** — Fin de la manche 1 : un retrait est en attente ; la nouvelle manche ne commence pas avant
  `RemoveTactic(Lève-tôt)` (`round_end_waits_for_team_removal`) — MKUE p. 20 ; Compendium, *Scenarios* Q8.
- **C10** — Retrait refusé pour Planification (celle du fantôme) et pour Au bon moment (prise par personne)
  (`team_removes_only_a_player_tactic`) — Compendium, *Scenarios* Q8.
- **C11** — Manche 3 (Jour) : Lève-tôt n'est plus proposée ; Planification, Faux départ et Départ flamboyant le sont ;
  le fantôme peut tirer Planification de nouveau (`removed_tactic_stays_out`) — MKUE p. 20.
- **C12** — Coopération totale : pas de retrait en attente à la fin des manches 5 et 6 ; Coopération éclair : à la fin
  des manches 3 et 4 (`no_team_removal_on_last_day_and_night`) — MKUE p. 20.
- **C13** — Coopération totale à 3 : il reste toujours une tactique pour chacun, fantôme compris (6, 5, 4 par moment
  de la journée) (`enough_tactics_for_three_and_the_dummy`).

**Fin de la manche**

- **C14** — Ordre Léa, Max, fantôme, Sam ; Max annonce la fin de la manche : le fantôme joue son dernier tour, puis
  Sam, puis Léa, et la manche finit (`player_announcement_gives_dummy_a_last_turn`) — MKUE p. 6, 3 ; spec 061.
- **C15** — Le fantôme commence son tour deck vide : il annonce (`DummyAnnouncedEndOfRound`) ; Sam, Léa et Max jouent
  encore un tour chacun, et la manche finit (`dummy_announcement_gives_everyone_a_last_turn`) — MKUE p. 15.
- **C16** — La vue dit qui a annoncé, fantôme compris, et que c'est le dernier tour de chacun
  (`view_shows_dummy_announcement`).

**Règles d'équipe**

- **C17** — Sam finit son déplacement sur la case de Léa (hors cité et portail) : pas de combat, retraite forcée de
  Sam en fin de tour (`ally_on_same_space_withdraws`) — MKUE p. 15 ; comme spec #191 (test
  `stopping_on_other_player_forces_withdrawal`, `multijoueur.rs`).
- **C18** — Léa possède une forteresse (Bouclier) ; Sam y entre, Léa absente : ni Réputation −1, ni garnison, ni
  combat ; il peut y recruter une unité (`ally_enters_and_recruits_in_allied_keep`) — Compendium, *Scenarios* S9 ;
  carte *Keep*.
- **C19** — Même forteresse, Léa présente : entrée refusée (`allied_keep_with_ally_refused`) — spec #191, D3.
- **C20** — Limite de main : Sam possède une forteresse, loin ; il finit son tour à côté de celle de Léa : +1 (une
  forteresse à lui) ; Max, sans forteresse, au même endroit : +0 (`allied_keep_hand_bonus_counts_own_keeps`) — MKUE
  p. 15 ; Compendium, *Scenarios* S9.
- **C21** — En compétitif (Conquête totale), rien ne change : la forteresse d'un autre reste une attaque
  (tests existants `assault_other_players_keep` et `entering_present_owners_keep_refused`, `multijoueur.rs`).

**Fin du scénario**

- **C22** — Ordre Léa, Max, fantôme, Sam ; Max conquiert la dernière cité : le fantôme ne joue plus ; Sam, Léa puis
  Max jouent un dernier tour, la partie finit, raison « toutes les cités conquises »
  (`last_city_gives_last_turns_without_dummy`) — MKUE p. 20.
- **C23** — La manche finit pendant ces derniers tours : la partie finit aussitôt
  (`round_end_during_cooperation_last_turns_ends_game`) — Compendium, *Scenarios* O30.
- **C24** — Coopération éclair : la 4e manche finit avec une cité non conquise : fin, raison « dernière manche »,
  mission échouée (`blitz_cooperation_ends_after_four_rounds`).

**Décompte** (état posé)

- **C25** — Coopération totale à 2, mission accomplie à la manche 5 : Léa 40 Gloire, Sam 33 ; Le Savant Léa 6, Sam 9 ;
  La Victime Léa 2 Blessures, Sam 4 ; le reste à 0 ; 3 cités conquises (Seigneurs : Léa, Léa, Sam) ; deck du fantôme
  5 cartes ; fin de manche non annoncée. Score d'équipe : 33 (Gloire de Sam) + 9 (Savant de Sam) − 8 (Victime de Sam)
  + 30 (cités) + 15 (toutes) + 10 (chaque joueur Seigneur) + 30 (une manche non jouée) + 5 (deck) + 5 (non annoncée)
  = 129 (`team_score_full_example`) — MKUE p. 20 ; carte de score.
- **C26** — Pas de titres : aucun +3 ni −3 dans le score d'équipe (`team_score_has_no_titles`) — MKUE p. 20.
- **C27** — Mêmes cités, mais Sam Seigneur d'aucune : pas de +10 (`everyone_leader_needs_each_player`).
- **C28** — Mission échouée (2 cités sur 3, fin de la 6e manche) : +20 pour les cités, +10 si chaque joueur est
  Seigneur d'une des deux, ni +15, ni temps, ni deck, ni non-annonce (Q4) ; issue « échec »
  (`failed_cooperation_scores_cities_only`) — spec 064, Q2.
- **C29** — `Standings` d'une coopération : tous les joueurs gagnants si la mission est accomplie, aucun sinon ; le
  `TeamScore` en plus des `FinalScore` de chacun (`cooperation_standings_are_shared`).

**Vue, sauvegarde et refus**

- **C30** — `PlayerView::final_scores` porte le score d'équipe (base, valeur retenue de chaque Haut Fait et son
  joueur, lignes de conquête, total, issue) ; `PlayerView::dummy` est rempli à plusieurs ; `PlayerView::tactics`
  montre la tactique du fantôme et le retrait en attente (`view_shows_team_score_and_dummy`).
- **C31** — Une partie de Coopération éclair à 3 se sauvegarde et se recharge à l'identique, fantôme, tactiques
  retirées et retrait en attente compris (`cooperation_save_round_trip`) ; l'empreinte du format est régénérée (spec
  #52, C12).
- **C32** — Tableau des scores : une coopération finie donne une ligne par joueur humain, place 1, total = score
  d'équipe, issue accomplie ou échouée, héros du fantôme (`cooperation_score_record`) — spec #74.

**Écran** (`crates/arcanum-ui/tests/cooperation.rs`, nouveau)

- **C33** — Nouvelle partie : la liste montre Première reconnaissance, Conquête en solitaire, Conquête éclair,
  Conquête totale, Coopération éclair, Coopération totale, Bac à sable (`ScenarioId::ALL`, Q7). Choisir une
  coopération avec un joueur passe à 2 ; avec 4, à 3 ; les boutons « 1 » et « 4 » sont grisés, la note
  `new_game.cooperative_only` s'affiche (`cooperation_needs_two_or_three_players`).
- **C34** — Options d'une coopération : pas de case « Joueur fantôme » (`new_game.options.dummy_required`, comme
  Conquête en solitaire) ; la liste « Héros du joueur fantôme » propose « Au hasard » et les héros libres
  (`cooperation_options_dummy_hero`) — Q5.
- **C35** — Fiche de chaque scénario : toutes ses clés existent en fr et en en (`cooperation_sheets_are_complete`).
- **C36** — Encarts dans l'ordre du tour (spec #192) : celui du fantôme (spec #21) prend sa place d'après sa tactique
  (`dummy_panel_in_turn_order`).
- **C37** — Retrait de tactique : à la fin d'une manche, le bandeau `tactic.team_removal.day` (ou `.night`) et la
  grille des tactiques de la manche finie, seules celles des joueurs cliquables ; un clic retire et ouvre la manche
  suivante (`team_removal_screen`).
- **C38** — Fenêtre de fin : le tableau par joueur (Gloire, Hauts Faits), la colonne « Équipe » avec la valeur retenue
  par ligne, puis les lignes de conquête, le total d'équipe, et « Victoire de l'équipe ! » ou l'échec
  (`final_window_shows_team_score`).
- **C39** — Après l'annonce du fantôme, le bandeau `dummy.announced` pour chaque joueur à son tour
  (`dummy_announcement_banner_in_multiplayer`).

### Tests existants touchés

- `crates/arcanum-core/tests/nouvelle_partie.rs`, `playable_scenarios_in_screen_order` : sept scénarios.
- `crates/arcanum-ui/tests/nouvelle_partie.rs`, test des clés de fiche : deux scénarios de plus.
- `crates/arcanum-ui/tests/tableau_des_scores.rs` : valeurs du filtre « Scénario », si le test les énumère.
- Lecteurs de `ConfigError::DummyWithSeveralPlayers` (`config.rs` et ses tests) : le refus reste pour les autres
  scénarios.
- Lecteurs de `GameState::round_order` et `RoundOrder` (`state.rs`, `view.rs`, `engine/events/dummy.rs`, écran
  `round_order.*`) : solo seulement aujourd'hui, à généraliser ou à garder pour le solo.
- `has_missing_line` (`new_game.rs`) et tout `match` exhaustif sur `ScenarioId`, `PlayerCount`, `TacticOrder`,
  `TacticRemoval`, `FinalScoring`, `ConquestLine` : bras de plus.
- `keep_hand_bonus` (spec 043) et la recrue en forteresse (`engine/legal/sites.rs`) : leurs tests solo et compétitifs
  doivent rester verts.
- Liste exacte à refaire au fil de code par `grep -rn` (gabarit), la spec ne la fige pas.

## Cas limites et refus

- **L1** — `GameConfig` d'une coopération avec 1 ou 4 héros : refusée (`ConfigError::CooperativePlayerCount`)
  (`cooperation_refuses_one_or_four_players`).
- **L2** — Héros du fantôme choisi parmi les héros des joueurs : refusé (`DummyHeroIsPlayerHero`, existant).
- **L3** — Le fantôme ne joue pas de tour pendant les derniers tours de fin de scénario (C22), ni après son annonce
  (spec 061).
- **L4** — Retrait de tactique : aucune action de jeu n'est légale tant qu'il est en attente, sauf `RemoveTactic`
  (et la sauvegarde) ; le retour en arrière ne remonte pas avant lui.
- **L5** — Au bon moment (*The Right Moment*) d'un joueur placé juste avant le fantôme : le tour de plus du joueur
  passe avant celui du fantôme (carte : « juste après celui-ci » ; comme spec 061).
- **L6** — Coopération éclair : la Gloire de ligne compte dans la Gloire de base de chacun ; les points du décompte
  n'en donnent pas (spec #193, D2).
- **L7** — Égalité pour la Gloire de base ou un Haut Fait : la valeur est la même, le joueur affiché est le premier
  dans l'ordre du tour.

## Information cachée

Le deck du fantôme reste caché (ordre), ses cristaux, sa défausse et sa tactique sont publics (spec 061). Tout le
décompte est public. Champs de la vue ajoutés ou étendus : `PlayerView::dummy` à plusieurs ; l'annonce de la fin de
la manche par le fantôme dans l'ordre du tour ; le retrait de tactique en attente (`PlayerView::tactics`) ; le
`TeamScore` dans `final_scores`.

## Libellés (i18n)

Clés nouvelles (fr / en) :

| Clé | fr | en |
|---|---|---|
| `scenario.full_cooperation.name` | Coopération totale | Full Cooperation |
| `scenario.full_cooperation.tagline` | Toutes les cités, ensemble | Every city, together |
| `scenario.full_cooperation.flavor` | Le Conseil vous envoie ensemble prendre toutes les cités du royaume. Vous gagnerez ou perdrez en équipe, jugés sur le plus faible d'entre vous et sur vos plus beaux exploits. | The Council sends you together to take every city of the realm. You win or lose as a team, judged by your weakest link and your best deeds. |
| `scenario.full_cooperation.length` | 6 manches (3 jours et 3 nuits) | 6 rounds (3 days and 3 nights) |
| `scenario.full_cooperation.players` | 2 ou 3 | 2 or 3 |
| `scenario.full_cooperation.kind` | Coopératif | Cooperative |
| `scenario.full_cooperation.objective` | Trouver et conquérir toutes les cités (une de plus que de joueurs), de niveau 5 sauf la dernière révélée : 8 à 2 joueurs, 11 à 3.\nToutes conquises, l'équipe gagne. | Find and conquer every city (one more than players), level 5 except the last revealed: 8 for 2 players, 11 for 3.\nAll conquered, the team wins. |
| `scenario.full_cooperation.special_rules` | Plateau ouvert sur 5 colonnes.\nUn joueur fantôme donne le tempo : il tire sa tactique en premier, puis vous choisissez les vôtres par gloire croissante.\nÀ la fin de chaque manche, sauf les deux dernières, l'équipe retire de la partie une des tactiques prises par les joueurs.\nVous formez une équipe : pas de combat entre vous, vous pouvez entrer dans la forteresse vide d'un allié et y recruter.\nLes quatre sorts qui visent les autres joueurs sont retirés. | Fully open map (5 columns).\nA dummy player sets the pace: it draws its tactic first, then you choose yours by lowest fame first.\nAt the end of each round except the last two, the team removes one of the players' tactics from the game.\nYou are one team: no combat between you; you may enter an ally's empty keep and recruit there.\nThe four spells that target other players are removed. |
| `scenario.full_cooperation.game_end` | Toutes les cités conquises : tous les joueurs, sauf le joueur fantôme, jouent un dernier tour. Si la manche se termine pendant ce tour, la partie s'arrête aussitôt.\nSinon, la partie s'arrête à la fin de la 6e manche. | All cities conquered: every player except the dummy plays one last turn. If the round ends during it, the game ends at once.\nOtherwise, the game ends after round 6. |
| `scenario.full_cooperation.scoring` | Un seul score pour l'équipe : la plus faible gloire, plus, pour chaque Haut Fait, le meilleur d'entre vous (pas de titres).\n+10 par cité conquise, +10 si chacun est Seigneur d'une cité, +15 si toutes le sont.\nMission accomplie : +30 par manche non jouée, +1 par carte du deck du joueur fantôme, +5 si la fin de la manche n'était pas annoncée. | One score for the team: the lowest fame, plus your best player in each achievement (no titles).\n+10 per conquered city, +10 if each of you leads a city, +15 if all are conquered.\nMission accomplished: +30 per unplayed round, +1 per card in the dummy's deck, +5 if the end of the round was not announced. |
| `scenario.blitz_cooperation.*` | mêmes rubriques ; `tagline` « La coopération en 4 manches » ; `length` « 4 manches (2 jours et 2 nuits) » ; `objective` « une cité par joueur, de niveau 5 puis 8 (puis 11 à 3 joueurs), dans l'ordre de révélation » ; `special_rules` avec en plus « Chacun commence avec 1 gloire et la réputation +2.\nChaque ligne franchie sur la piste de gloire rapporte 1 gloire de plus.\nUn dé de plus dans la Source et une unité de plus dans l'offre. » ; `game_end` « 4e manche » ; `flavor` à écrire au fil écran dans le ton des autres | same fields ; « Four-round cooperation » ; « 4 rounds (2 days and 2 nights) » ; « one city per player, level 5 then 8 (then 11 for 3 players), in reveal order » ; Blitz lines as in `blitz_conquest.special_rules` ; « after round 4 » |
| `new_game.cooperative_only` | Ce scénario se joue à 2 ou 3 joueurs. | This scenario is for 2 or 3 players. |
| `tactic.team_removal.day` | Fin du jour : retirez de la partie une des tactiques prises par les joueurs. Celle du joueur fantôme reste. | End of the day: remove one of the players' tactics from the game. The dummy's stays. |
| `tactic.team_removal.night` | Fin de la nuit : retirez de la partie une des tactiques prises par les joueurs. Celle du joueur fantôme reste. | End of the night: remove one of the players' tactics from the game. The dummy's stays. |
| `score.team` | Équipe | Team |
| `score.team_fame` | Gloire de base (la plus faible, {player}) : {points} | Base fame (lowest, {player}): {points} |
| `score.team_best` | {points} ({player}) | {points} ({player}) |
| `score.everyone_leader` | Chaque joueur Seigneur d'une cité : {points} | Every player leads a city: {points} |
| `score.no_titles_team` | Coopération : pas de bonus de titre ; pour chaque Haut Fait, seul le meilleur compte. | Cooperation: no title bonus; only the best player counts in each achievement. |
| `score.outcome.team_success` | Victoire de l'équipe ! | The team wins! |

`score.team_fame` avec `{player}` = « Sam », `{points}` = 33 : « Gloire de base (la plus faible, Sam) : 33 » ; en :
« Base fame (lowest, Sam): 33 ». `score.team_best` avec 9 et « Sam » : « 9 (Sam) ». `score.everyone_leader` avec 10 :
« Chaque joueur Seigneur d'une cité : 10 ».

Clés réutilisées, relues dans `assets/i18n/fr.json` de `main` : `score.cities` (« Cités conquises ({count}) :
{points} » → « Cités conquises (3) : 30 »), `score.all_cities` (« Toutes les cités conquises : {points} » → « … :
15 »), `score.unplayed_rounds` (« Manches non jouées ({rounds}) : {points} » → « Manches non jouées (1) : 30 »),
`score.dummy_deck` (« Deck du joueur fantôme ({cards} carte(s)) : {points} » → « Deck du joueur fantôme (5 carte(s)) :
5 »), `score.round_not_announced` (« Fin de manche non annoncée : {points} » → « … : 5 »), `score.total` (« Score
final : {score} »), `score.outcome.failure` (« Mission échouée : des cités restent à conquérir. »),
`scenario.cities_progress`, `scenario.last_turn_next_conquest`, `scenario.last_turn`, `dummy.*` (encart du fantôme,
spec #21 ; `dummy.announced` : « A annoncé la fin de la manche : c'est votre dernier tour. », juste à plusieurs aussi),
`new_game.options.dummy_required` (« Ce scénario se joue avec le joueur fantôme. »), `new_game.options.dummy_hero`,
`new_game.options.dummy_hero_random`. `dummy.skills` (« Compétences cachées : {count} ») ne s'affiche pas à plusieurs
(C6). Les clés `round_order.player_first` / `dummy_first` (« Vous jouez en premier ») restent pour le solo : à
plusieurs, l'ordre se lit dans les encarts (spec #192). Aucun symbole nouveau : lettres, chiffres, « + », « : »,
« ! » et parenthèses, déjà affichés.

| Enregistrement affiché | Variante | Clé |
|---|---|---|
| Ligne de conquête (`ConquestLine`) | `Cities` | `score.cities` |
| | `AllCities` | `score.all_cities` |
| | `EveryoneLeader` (nouvelle) | `score.everyone_leader` |
| | `UnplayedRounds` | `score.unplayed_rounds` |
| | `DummyDeck` | `score.dummy_deck` |
| | `RoundNotAnnounced` | `score.round_not_announced` |
| Issue d'une coopération | accomplie | `score.outcome.team_success` |
| | échouée | `score.outcome.failure` |
| Retrait de tactique en attente | Jour | `tactic.team_removal.day` |
| | Nuit | `tactic.team_removal.night` |

## Interface

- **Liste des scénarios, étape Joueurs** (C33, `NewGameScreen`, `PlayersStep::locked`) : boutons « 1 » et « 4 »
  grisés, note `new_game.cooperative_only`.
- **Options** (C34) : `new_game.options.dummy_required` à la place de la case, liste du héros du fantôme parmi les
  héros libres (`GameConfig::dummy_hero`).
- **Fiche du scénario** (C35) : les rubriques ci-dessus (spec 078).
- **Encarts** (C36, `PlayerView::dummy`, `PlayerView::turn_order`) : celui du fantôme à sa place ; mise en page :
  vérification à l'œil.
- **Choix des tactiques** (C7, `PlayerView::tactics`) : la tactique du fantôme déjà prise quand le premier joueur
  choisit ; vérification à l'œil.
- **Retrait de tactique** (C37, `PlayerView::tactics`) : bandeau et grille ; vérification à l'œil de la mise en page.
- **Bandeaux** (C39, C22 : `PlayerView::last_turn`) : annonce du fantôme, dernier tour.
- **Fenêtre de fin** (C38, `PlayerView::final_scores`) : tableau par joueur et colonne Équipe ; mise en page :
  vérification à l'œil.
- **Panneau de droite** : « Cités conquises : n/N » (`PlayerView::conquest_progress`, comme spec #193 C29).

**Parties préparées** (`docs/verification-manuelle.md`) :

- `cooperation-depart` : Coopération totale à 3 (Léa Arythea, Sam Tovak, Max Goldyx), graine fixe, juste après la mise
  en place : plateau ouvert, fantôme Norowas, tactique du fantôme tirée, Léa choisit la sienne ; on vérifie la fiche
  du scénario (étape Scénario), les encarts, la grille des tactiques.
- `cooperation-ordre` : manche 1 en cours, ordre Léa, Max, fantôme, Sam (C8) ; Max finit son tour : le fantôme joue,
  son encart montre ses cartes, puis le bandeau de Sam.
- `cooperation-retrait` : Coopération éclair à 2, dernier tour de la manche 1 (fin annoncée par le fantôme) ; le
  tour fini, le bandeau de retrait et la grille ; un clic ouvre la manche 2.
- `cooperation-fin` : Coopération totale à 2, dernière cité à un défenseur, Léa à côté avec de quoi le vaincre : la
  conquête, les derniers tours sans le fantôme, la fenêtre de fin avec le score d'équipe et « Victoire de l'équipe ! ».
  Défenseur et main choisis au fil d'implémentation et notés dans le tableau des parties.

### Raccourcis clavier

Aucun : le retrait se fait d'un clic dans la grille, comme le choix des tactiques (spec 060, sans touche).

## Hors périmètre

- Assaut coopératif de cité : issue #197.
- Retour d'une compétence coopérative par un allié (Q2) : issue à ouvrir si Mathieu retient la proposition.
- Coopération à 4 joueurs (Q1).
- Variantes du livret : niveaux des cités au choix, Mégapole, « seul le plus faible score compte » (*Variants*).
- Jeu en équipe compétitif (MKUE p. 19, *Team Game*) et autres scénarios (p. 21-22).
- Joueurs automatiques (v0.6.0).

## Questions ouvertes

- **Q1 — Nombre de joueurs** : le livret dit 2 ou 3, l'issue disait 2 à 4. Le jeu de base n'a que 4 héros : à 4, pas
  de héros pour le fantôme (sa *Note 3* propose un autre deck, mais d'un héros restant). **Proposition : 2 ou 3.**
  Autre choix : à 4, un fantôme sans héros (16 cartes du deck standard, cristaux à définir), règle maison.
- **Q2 — Compétence coopérative** (*Ritual of Pain*, *Source Opening*, *Calming the Weather*, *Mana Overload* :
  posées au centre, un allié peut les rendre pour en tirer l'avantage ; Compendium, *Skill Tokens* S4, S5). En
  coopératif elle remplace la compétitive. **Proposition : la retirer dans cette spec (9 compétences, comme à
  plusieurs aujourd'hui) et ouvrir une issue dans l'Epic #196 pour la remettre avec le retour par un allié.** Autre
  choix : la traiter ici (spec plus grosse, un fil de plus).
- **Q3 — Qui valide le retrait de tactique** (« d'un commun accord ») : en écran partagé, tous regardent le même
  écran. **Proposition : le joueur qui choisira sa tactique en premier à la manche suivante (la plus faible Gloire)
  clique, après accord.** Autres choix : le dernier à avoir joué ; tirage au hasard sans choix.
- **Q4 — Bonus de temps en cas d'échec** : comme la spec 064 (Q2), le deck du fantôme et le +5 seulement si la
  mission est accomplie ; le +10 « chaque joueur Seigneur » compte même en cas d'échec (la carte ne le lie pas au
  succès). **Proposition : oui aux deux.**
- **Q5 — Héros du fantôme** : liste dans les Options parmi les héros libres (« Au hasard » par défaut), comme en
  solo ; à 3 joueurs, un seul héros libre, imposé. **Proposition : oui.**
- **Q6 — Effort** : moteur et écran à la fois, l'issue passe de Medium à High (deux fils de code, Opus pour le
  moteur). **Proposition : oui.**
- **Q7 — Noms et place dans la liste** : « Coopération totale » et « Coopération éclair », sur le modèle des
  conquêtes (spec #193, D1) ; dans la liste, après les conquêtes et avant le bac à sable. **Proposition : oui.**
