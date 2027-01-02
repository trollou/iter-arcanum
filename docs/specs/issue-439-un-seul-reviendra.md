# #439 — Un seul reviendra (One to Return)

- Statut : implémentée (validée par Mathieu le 2027-01-01, D1 à D3)
- Issue : #439 (milestone v0.8.0)
- Dépend de : #193 (conquêtes compétitives), #194 (combat entre joueurs), #191 (moteur à plusieurs), #192 (écran partagé, fenêtre
  de fin), #307 (détail du tableau des scores), #438 (réglage des cités), #201 et #303 (ordinateurs), #502
  (Mégapole) ; bug #504 (corrigé, voir Modèle)
- Livret : MKUE p. 22, *One to Return* ; p. 7, 7.d, 8.d et 8.e ; p. 12, 1 ; p. 13 ; p. 14, *Map Shape*
- Crates touchées : arcanum-core, arcanum-players (note, arène), arcanum-persistance (score inscrit, empreinte du format, parties
  préparées), arcanum-i18n (libellés), arcanum-audio (rien d'autre que l'issue transmise), arcanum-ui
- Maquette : branche `maquette/439-un-seul-reviendra`
- Sans objet : Raccourcis clavier (cases de la nouvelle partie, à la souris comme les autres options)
- Implémentation en **deux fils** : moteur, ordinateurs et persistance (C1 à C25, C41, A1 à A6), puis écran (C26 à C40)

## Objectif

Un scénario de plus, de 2 à 4 joueurs, humains ou ordinateurs, sans décompte : le portail se ferme à la fin du premier Jour, et
gagne celui dont la figurine est dessus quand la dernière Nuit finit. On passe la partie à se renforcer, puis on se dispute la
case. Une case à cocher donne la version épique, plus longue.

## Règles

- **Mise en place** (MKUE p. 22, *Map* ; p. 14) : plateau **en coin** de 2 à 4 joueurs (pas de tuile royaume sur la côte) ; tuiles
  campagne 7, 8, 10 ; tuiles royaume avec cité 1, 2, 3 ; sans cité 1, 2, 3. Cités de niveau 3. 4 manches.
- **Tactiques, Gloire, niveaux, offres, Source** : règles générales à plusieurs, comme en Conquête totale. Rien des avantages de
  départ de la Conquête éclair.
- **Fermeture du portail** (p. 22, *Special Rules*) : à la fin du Jour 1, toute figurine sur le portail est éliminée, même si une
  autre y est aussi. « Fin du Jour 1 » est lue comme la fin de la manche 1, tous les derniers tours joués.
- **Portail fermé** (même paragraphe) : à partir de la manche 2, une case de plaine vide : une figurine au plus, combat entre
  joueurs et retraite forcée y valent (p. 7, 8.e ; p. 12, 1). Il ne rouvre pas dans les règles : c'est toujours une case de plaine
  à la fin.
- **Fin** (p. 22, *The Winner*) : dès que la dernière Nuit finit. Le joueur sur le portail gagne ; s'il n'y en a pas, personne. Ni
  décompte ni Hauts Faits, la Gloire ne compte pas.
- **Après l'annonce de la fin de la Nuit** (p. 22, *Note*) : plus d'attaque entre joueurs, règle déjà générale (#194, L2). Un
  portail occupé est donc gagné, sauf si son occupant le quitte ; un portail libre peut encore être pris au dernier tour.
- **Assaut coopératif de cité** (p. 13, *Cooperative City Assault*, 1) : permis en compétition si les joueurs sont d'accord ;
  l'option existante (#274) est proposée.
- **Version épique** (p. 22, *Variants*) : 6 manches, une tuile de plus de chaque sorte, cités de niveau 4. À 4 joueurs : 11
  campagne, 4 et 4 royaume, soit toutes les tuiles du jeu de base.
- **Livret muet sur l'éliminé**. Interprétations : sa figurine quitte le plateau ; il ne joue plus ; ses Boucliers restent, sa
  forteresse se prend comme celle d'un joueur absent ; le nombre de dés et d'unités de l'offre ne change pas.
- **Un seul survivant** : la partie continue jusqu'au bout, et il doit encore être sur le portail pour gagner (lecture littérale, D2).

## Modèle

Termes du glossaire : Portail, Manche, Retraite forcée, Combat entre joueurs, Tuile royaume. Nouveaux, ajoutés par cette PR : *One
to Return*, **Un seul reviendra** ; *Epic version*, **Version épique** ; *Eliminated*, **Éliminé**.

- **Scénario** : un nouvel identifiant, placé après les coopérations et avant le bac à sable ; un nouveau décompte, « sur le
  portail », sans points ; l'option **version épique** (non par défaut), que `Scenario::for_players` garde. Fin : limite de
  manches, comme un scénario sans autre fin.
- **Joueur** : **éliminé** ou non. Un joueur éliminé garde son numéro, son héros, ses cartes et sa Gloire (affichage), mais sort
  de l'ordre du tour et n'a plus de figurine.
- **Portail fermé** : pas de donnée nouvelle, il se déduit du scénario et de la manche (2 et plus).
- **Préalable, bug #504** : un joueur qui commençait sans carte en main ni dans son deck et attaquait un autre joueur bloquait la
  partie (3 parties d'ordinateurs sur 50 de l'essai). Corrigé dans `main` par la PR #506.

**Essai de faisabilité** (arène, ordinateurs, maquette ; sans l'élimination, sans la version épique) :

| Série | Parties avec un vainqueur |
|---|---|
| Normal × 2, graines 1 à 16, joueur d'aujourd'hui | 0 sur 16 : il finit de 3 à 12 cases du portail |
| Normal × 2, mêmes graines, avec le terme « retour » (ci-dessous) | 15 sur 16 |
| Normal × 2, graines 101 à 124 | 19 sur 24, dont une bloquée par #504 |
| Normal × 4, graines 101 à 110 | 8 sur 10, dont une bloquée par #504 |
| Difficile × 2, graines 101 à 104 | 4 sur 4 |

Le **terme « retour »** s'ajoute à la note d'une situation : pendant la dernière manche, 60 points au plus, la moitié selon la
proximité du portail (nulle à 40 points de mouvement), l'autre si la figurine est dessus, seule ; pendant la manche 1, 10 points
de moins sur le portail. Le faire agir dès l'avant-dernière manche ramène les héros trop tôt : leur Gloire tombe de 13,5 et 17,5 à
8,5 et 13,1, pour un seul vainqueur de plus (16 sur 16). Décision la plus longue de Normal :
0,46 s. À quatre, une figurine a fini le Jour 1 sur le portail : l'ordinateur y était revenu avant qu'un autre annonce la fin (C23, A3).

Au code, un écart de plus : en manche 1, ces 10 points se perdent aussi sur la case d'un autre joueur. Sans cela, à quatre, Normal
attaquait les voisins du portail, et la retraite l'y ramenait (graines 101 à 124 : 4 éliminés sur 96 et 23 vainqueurs sur 24
avant, aucun et 24 après).

La maquette apporte au code le scénario, le portail fermé, le vainqueur, ce terme et l'option `--scenario one-to-return` de
l'arène. Ses poids lus dans `RETOUR_POIDS` passent dans les fichiers de réglage, ses traces `RETOUR` et `RETOUR_FIN` ne sont pas
reprises. Commande :

```sh
cargo run --release -p arcanum-players --bin arena -- --scenario one-to-return --seats normal,normal --seed 101 --games 24
```

## Actions et événements

Aucune action nouvelle. `MoveHero`, `AttackPlayer`, `EndTurn` et le repoussement d'un combat entre joueurs gardent leur
validation, avec le portail fermé traité comme une plaine.

| Événement | Effet de `apply` | Révèle une information ? | Point de non-retour ? |
|---|---|---|---|
| `HeroEliminated { player }` (nouveau), après `RoundEnded` | le joueur est éliminé : plus de figurine, hors de l'ordre du tour, plus de bannière à reprendre | non (public) | oui (suit `RoundEnded`) |
| `GameEnded { reason }` | raison nouvelle `EveryoneEliminated` | non | oui (inchangé) |

Ordre à la fin de la manche 1 : `RoundEnded`, un `HeroEliminated` par figurine sur le portail dans l'ordre du tour, puis soit
`GameEnded { EveryoneEliminated }`, soit la suite habituelle (bannières à reprendre, nouvelle manche) pour les joueurs restants.

## Comportements attendus

« Sur le portail » : case de départ. « Éclair » : Conquête éclair. Les états de départ sont posés comme dans
`combat_entre_joueurs.rs` et `multijoueur.rs`.

### Scénario

- **C1** — À 2, 3 et 4 joueurs : en coin ; 7, 8, 10 tuiles campagne ; 1, 2, 3 royaume avec cité ; 1, 2, 3 sans ; 4 manches ; cités
  de niveau 3 ; pas de fantôme ; tactiques par Gloire croissante, toutes reprises (`one_to_return_setup_by_player_count`) — MKUE
  p. 22 ; p. 4, 2.f et 3.
- **C2** — Version épique, à 2, 3 et 4 : 8, 9, 11 campagne ; 2, 3, 4 et 2, 3, 4 royaume ; 6 manches ; cités de niveau 4
  (`epic_version_adds_a_tile_of_each_kind`) — MKUE p. 22, *Variants*.
- **C3** — Une partie à un seul joueur est refusée (`one_to_return_needs_two_players`).
- **C4** — Il suit les options existantes : niveau des cités +1 donne 4 (épique : 5), cités au hasard, assaut coopératif,
  compétences et sorts contre les autres joueurs, avec ou sans version épique (`one_to_return_keeps_the_other_options`).
- **C41** — Mégapole permise avec trois cités au plus : de 2 à 4 joueurs, et en version épique à 2 et 3 ; à 4 en épique, quatre
  cités, elle est refusée. À 2, la seule cité du plateau de jeu est alors la Mégapole
  (`one_to_return_allows_a_megapolis_up_to_three_cities`) — MKUE p. 18, *Megapolis* ; spec #502.

### Portail et élimination

- **C5** — Manche 1, A et B sur le portail : pas d'attaque possible, A peut y finir son tour (`open_portal_holds_several_figures`)
  — MKUE p. 7, 8.d.
- **C6** — Fin de la manche 1, A ailleurs et B sur le portail (3 joueurs, C ailleurs) : B est éliminé ; manche 2, seuls A et C
  choisissent une tactique et jouent (`hero_on_the_portal_at_end_of_day_one_is_eliminated`) — MKUE p. 22.
- **C7** — B et C tous deux sur le portail : les deux sont éliminés, A continue seul jusqu'à la manche 4
  (`last_survivor_keeps_playing`) — MKUE p. 22 ; D2.
- **C8** — Toutes les figurines sur le portail : la partie finit aussitôt, sans vainqueur, raison « tous éliminés »
  (`everyone_eliminated_ends_the_game`).
- **C9** — Celui qui a annoncé la fin de la manche 1 est sur le portail : il est éliminé comme un autre, et la manche 2 commence
  (`announcing_player_can_be_eliminated`).
- **C10** — B, sur le portail, avait une bannière assignée à une unité : B éliminé, on ne lui demande pas de la reprendre
  (`eliminated_player_has_no_decision_left`).
- **C11** — B avait posé au centre sa compétence Source gelée : B éliminé, A prend de nouveau son dé à la manche 2, comme
  aujourd'hui (`RoundStarted` vide le centre) (`eliminated_player_frees_the_center`) — spec #206.
- **C12** — La forteresse de B, éliminé, garde son Bouclier ; A l'attaque comme celle d'un absent : un défenseur tiré
  (`eliminated_players_keep_stays_defended`) — carte *Keep*.
- **C13** — Fin de la manche 2 ou 3, A sur le portail : pas d'élimination (`portal_eliminates_only_once`).
- **C14** — En éclair, fin de la manche 1 sur le portail : rien ne change (`portal_never_closes_in_other_scenarios`).

### Portail fermé

- **C15** — Manche 2, d'une case voisine, le portail est libre : y entrer coûte 2, Jour ou Nuit
  (`closed_portal_costs_like_a_plain`) — MKUE p. 7, 3.a.
- **C16** — Manche 2, B sur le portail, A y entre : A peut attaquer B et ne peut pas finir son tour sans l'avoir fait
  (`closed_portal_occupant_can_be_attacked`) — MKUE p. 12, 1.
- **C17** — B, sur le portail fermé, repoussé par A pour le coût d'une case voisine sécurisée et libre : A reste seul sur le
  portail. Autre cas, combat sur une case voisine du portail libre : B peut y être repoussé, pour 2
  (`push_back_from_and_onto_the_closed_portal`) — MKUE p. 13, 2.b.
- **C18** — Dernière manche, fin annoncée, B sur le portail, A y passe à son dernier tour : pas d'attaque, et A subit la retraite
  forcée à la fin de son tour (`occupied_portal_is_safe_after_the_announcement`) — MKUE p. 22, *Note* ; p. 7, 8.e.
- **C19** — Même moment, portail libre : A y finit son dernier tour, et gagne (`free_portal_can_be_taken_on_the_last_turn`).

### Fin

- **C20** — Fin de la manche 4, A sur le portail, B avec plus de Gloire : A seul vainqueur
  (`hero_on_the_portal_wins_whatever_the_fame`) — MKUE p. 22, *The Winner*. Épique : rien à la fin de la manche 4, le vainqueur à
  celle de la 6.
- **C21** — Personne sur le portail : pas de vainqueur (`no_one_on_the_portal_no_winner`).
- **C22** — Toutes les cités conquises avant la fin : la partie continue, sans dernier tour
  (`conquering_every_city_does_not_end_the_game`).

### Ordinateurs et sauvegarde

- **C23** — Ordinateur Normal. Manche 1, sur le portail avec du mouvement en main : il finit son tour ailleurs. Dernière manche,
  portail libre à portée : il finit son tour dessus (`normal_leaves_then_returns_to_the_portal`).
- **C24** — Le terme « retour » vaut 0 dans tout autre scénario : les choix de Normal y sont ceux d'aujourd'hui, à graine égale
  (`homecoming_is_only_for_one_to_return`). Le juge entraîné d'Expert, qui prédit un écart de score, ne sert pas ici.
- **C25** — Sauvegarder puis charger après une élimination : même état, même suite (`elimination_save_round_trip`). Les
  sauvegardes des versions gardées se chargent sans migration (témoins existants).

### Nouvelle partie

- **C26** — Le scénario est proposé après les coopérations, sa fiche dit 2 à 4 joueurs, compétitif, 4 manches ; aucun libellé n'y
  manque en fr ni en en (`one_to_return_sheet_is_complete`).
- **C27** — Étape Options : case « Version épique », décochée, pour ce scénario seulement ; pas de fantôme ; niveau des cités,
  cités au hasard, Mégapole (sauf en épique à 4, comme #502, C28), assaut coopératif et interactions proposés. Cochée, « Niveaux : 3 » devient « Niveaux : 4 » à 2 joueurs
  (`epic_option_changes_the_levels`).
- **C28** — Cochée puis un autre scénario choisi : la partie ne la porte pas ; en revenant, elle est encore cochée. « Nouvelle
  partie… » depuis une partie épique la reprend (`epic_option_survives_the_form`).
- **C29** — Récapitulatif : « version épique » s'ajoute, comme les cités au hasard (`recap_tells_the_epic_version`).

### Pendant la partie

- **C30** — Barre de menu, à la place de « Cités conquises » : manche 1, « Portail ouvert » ; ensuite « Portail : libre » ou «
  Portail : Léa » (`menu_bar_shows_the_portal`). Deux héros dessus : celui qui y était le tient, tant que l'arrivant ne l'en a pas
  délogé (`portal_is_held_by_its_occupant_until_it_leaves`).
- **C31** — Son infobulle : ce qui va se passer (`scenario.portal_open_help` en manche 1, `scenario.portal_closed_help` ensuite),
  puis les niveaux des cités et leur tirage au hasard, comme l'infobulle de « Cités conquises »
  (`portal_tooltip_lists_city_levels`).
- **C32** — Manche 1, sa figurine sur le portail : bandeau « Le portail se ferme à la fin du Jour : quittez-le, ou vous êtes
  éliminé. ». Il disparaît dès que la figurine en sort (`portal_warning_while_standing_on_it`).
- **C33** — Dernière manche : bandeau « Dernière Nuit : soyez sur le portail à la fin pour gagner. », ou, pour qui le tient (C30),
  « Vous tenez le portail : gardez-le jusqu'à la fin de la Nuit. » (`last_night_reminds_the_goal`,
  `portal_still_held_by_the_other_hero`).
- **C34** — Survol du portail à partir de la manche 2 : « Portail fermé en plaine », et l'image du portail éteint ; manche 1 et
  autres scénarios inchangés (`closed_portal_hover_and_image`).
- **C35** — Un joueur éliminé garde son encart, avec « Éliminé », sans case dans le ruban de l'ordre du tour ; sa figurine n'est
  plus sur le plateau de jeu. Pendant toute la manche 2, un bandeau le dit à tous : « Portail fermé. Hors jeu : Sam. »
  (`eliminated_player_card`).
- **C36** — Le seul humain éliminé, deux ordinateurs restants : l'écran reste celui de l'humain, qui regarde les tours des
  ordinateurs jusqu'à la fenêtre de fin ; aucune action ne lui est proposée (`eliminated_human_watches_the_computers`).

### Après la partie

- **C37** — Fenêtre de fin : la raison (« La dernière manche est jouée. »), « Victoire de Léa (Arythea) », puis une ligne par
  joueur : « Léa (Arythea) : sur le portail », « Sam (Tovak) : éliminé à la fin du premier Jour », « Zoé (Norowas) : loin du
  portail ». Ni points, ni total, ni phrase sur les titres (`one_to_return_end_window`).
- **C38** — Sans vainqueur : « Personne sur le portail : pas de vainqueur. » à la place de la victoire ; tous éliminés : raison «
  Tous les héros ont été éliminés. » (`end_window_without_a_winner`).
- **C39** — Tableau des scores : vainqueur « Léa », ou « — » sans vainqueur ; score « — », rangé après les autres au tri par score
  et écarté par « 50 et plus ». Détail : la ligne de chaque joueur de C37, et « Version épique » s'il y a lieu ; aucun point. Les
  parties d'avant se lisent sans perte (`scores_of_one_to_return_have_no_points`).
- **C40** — Son de fin : victoire si un humain gagne, sinon défaite (`one_to_return_sound_follows_the_winner`).

### Critères mesurés

Arène, `--threads 1` pour les temps. Réglage : graines 1 à 24 et 101 à 124, déjà vues. Confirmation : à partir de 439 000, jamais
vues.

- **A1** — Normal × 2, 100 parties : un vainqueur dans 75 % au moins (erreur 4 points ; maquette : 34 sur 40).
- **A2** — Normal × 4, 50 parties : un vainqueur dans 65 % au moins (erreur 7 points ; maquette : 8 sur 10).
- **A3** — Sur A1 et A2 ensemble (400 figurines) : 2 % au plus d'éliminées.
- **A4** — Aucune partie bloquée, aucune anomalie, sur A1, A2 et 20 parties épiques (Normal × 3).
- **A5** — Difficile × 2, 30 parties : un vainqueur dans 75 % au moins (erreur 8 points). Expert × 2, 10 parties : sans anomalie,
  résultat noté sans seuil (#387 traite de sa force).
- **A6** — Normal sur A1 : 99 % des décisions sous 0,3 s, la plus longue sous 1 s ; Gloire moyenne d'au moins 11 par joueur, pour
  qu'un retour trop précoce se voie (maquette : 13,5 et 17,5).

**Résultats** (2027-01-01, 4 cœurs, graines à partir de 439 000). Jouées une première fois, une partie d'Expert finissait à
deux vainqueurs (L1) ; rejouées sur le code corrigé, sans autre réglage, jamais plus d'un vainqueur :

| Critère | Résultat |
|---|---|
| A1 | 93 vainqueurs sur 100 |
| A2 | 48 sur 50 |
| A3 | aucune figurine éliminée sur 400 |
| A4 | aucune partie bloquée ni anomalie ; 20 parties épiques à trois : 17 vainqueurs, Gloire moyenne 27,6 |
| A5 | Difficile : 29 vainqueurs sur 30 ; Expert : 10 vainqueurs sur 10, sans anomalie |
| A6 | 99 % des décisions sous 0,22 s, la plus longue 0,59 s ; Gloire moyenne 13,7. À quatre (hors critère) : 0,28 s et 1,19 s |

### Tests existants modifiés

- `playable_scenarios_in_screen_order` (`arcanum-core/tests/nouvelle_partie.rs`) : un scénario de plus.
- `game_over_tells_victory_or_defeat` (`arcanum-ui/tests/audio.rs`) : `game_outcome` reçoit aussi si un humain a gagné ; les cas
  existants gardent leur résultat.
- Listes de tous les scénarios, un de plus : `new_game_lists_solo_conquest`, `conquest_scenarios_need_two_players`,
  `cooperation_needs_two_or_three_players`, et `scenario_list_shows_taglines`, `choosing_a_scenario_updates_sheet_and_recap`,
  `new_game_window_prefills_current_choice`, `arrows_choose_and_switch_steps` (`arcanum-ui/tests/`) ; configurations de l'arène,
  19 au lieu de 16 (`arcanum-players/src/arena/args.rs`).
- `setup_events_come_in_order` (`arcanum-core/tests/scenario_mise_en_place.rs`) : une variante d'événement de plus à nommer.
- `SHORT_SERIES` (`arcanum-players/tests/arene.rs`) : une configuration à 2 joueurs s'ajoute, si la limite de 10 s tient ; son
  commentaire compte les configurations.
- `every_new_game_key_exists_in_french` (`arcanum-ui/tests/nouvelle_partie.rs`) : clés ajoutées.
- Constructions de `ScoreRecord` et de `ScoreRecordPlayer` champ par champ (`arcanum-persistance/tests/scores.rs`,
  `parties_preparees.rs`, `arcanum-ui/tests/tableau_des_scores.rs`) : champs nouveaux, vides.
- Empreinte du format (`arcanum-persistance/tests/format/sauvegarde.yaml`) : régénérée.

## Cas limites et refus

- **L1** — Deux figurines sur le portail fermé à la fin : impossible. Un joueur qui finit son tour sur la case d'un autre doit
  l'attaquer (C16) ou subit la retraite forcée (C18), et un effet qui déplace suit la même règle.
  Sans carte en main ni dans le deck, il ne peut qu'annoncer la fin de la manche (MKUE p. 6, 3.b), pas attaquer : il n'entre
  donc pas sur la case d'un autre (`no_entry_onto_another_hero_when_end_of_round_must_be_announced`, trouvé en arène : deux
  vainqueurs). Avec des cartes, arrivé là par une unité ou une compétence, il ne peut plus annoncer
  (`no_announcement_from_another_heros_space`). Les deux valent pour tous les scénarios (spec #194, L15 et L17).
- **L2** — Retraite forcée hors du portail fermé : il compte comme case sécurisée s'il est libre, pas s'il est occupé (MKUE p. 7,
  7.d et 8.e).
- **L3** — Un joueur éliminé n'est la cible d'aucun sort ni compétence, et n'est pas invité à un assaut coopératif : les listes
  d'autres joueurs (`GameState::rivals_of`) l'écartent (`eliminated_player_is_never_a_target`).
- **L4** — Première manche où un joueur n'a pas assez de mouvement pour quitter le portail à son dernier tour : il est éliminé,
  sans exception. L'avertissement de C32 est là dès le premier tour.

## Interactions avec l'existant

| Point | Question | Cas |
|---|---|---|
| Nombre de joueurs | 2 à 4, éliminés compris ; pas de solo | C1, C3, C6 à C8 |
| Ordinateur | Les quatre niveaux et Hasard jouent. Aucune décision nouvelle, un terme de plus dans la note | C23, C24, A1 à A6 |
| Retour en arrière | La fin d'une manche est déjà un point de non-retour | — |
| Sauvegarde | Champs et variantes ajoutés, pas de migration | C25 |
| Tutoriel et explications | Le tutoriel se joue en Première reconnaissance | — |
| Temps de calcul | Distance au portail mémorisée pendant un choix, comme les autres trajets | A6 |
| Combat entre joueurs | Le portail n'est plus à part | C16 à C18 |
| Cités réglables (#438) | Le réglage part de 3, ou de 4 en épique | C4, C27 |
| Mégapole (#502) | Proposée avec trois cités au plus, donc partout sauf en épique à 4 | C41, C27 |

Non concernés : joueur fantôme, Hauts Faits.

## Information cachée

Rien de nouveau n'est caché : figurines, manche, élimination et version épique sont publiques. Le terme « retour » ne lit que la
vue.

Champs ajoutés à la vue : `eliminated`, pour le joueur et pour chaque autre ; l'état du portail (ouvert, libre, occupé par qui) se
calcule depuis la vue (scénario, manche, figurines).

## Libellés (i18n)

| Clé | fr | en | Paramètres |
|---|---|---|---|
| `scenario.one_to_return.name` | Un seul reviendra | One to Return | |
| `….tagline` | Un portail, une place | One portal, one seat | |
| `….flavor` | Le portail se referme derrière vous. À la dernière aube, il ne laissera passer qu'un héros : soyez celui qui se tient dessus. | The portal shuts behind you. At the last dawn it will let a single hero through: be the one standing on it. | |
| `….length` | 4 manches (2 jours et 2 nuits) ; 6 en version épique | 4 rounds (2 days and 2 nights); 6 in the epic version | |
| `….players` | 2 à 4 | 2 to 4 | |
| `….kind` | Compétitif | Competitive | |
| `….objective` | Être sur le portail à la fin de la dernière nuit. | Stand on the portal when the last night ends. | |
| `….special_rules` | Plateau en coin ; pas de tuile royaume sur la côte. Cités de niveau 3, une de moins que de joueurs.⏎Le portail se ferme à la fin du premier jour : qui s'y trouve est éliminé.⏎Ensuite, il ne tient qu'une figurine, et on peut s'y battre.⏎Tactiques choisies par gloire croissante ; toutes sont reprises à chaque manche.⏎Finir sur la case d'un autre, hors cité et portail ouvert, oblige à l'attaquer. | Wedge map; no core tile on the coast. Cities of level 3, one fewer than players.⏎The portal closes at the end of the first day: anyone on it is eliminated.⏎After that it holds a single figure, and can be fought over.⏎Tactics are chosen by lowest fame first; all return each round.⏎Ending on another player's space, outside cities and the open portal, means attacking them. | |
| `….game_end` | La partie s'arrête à la fin de la dernière manche.⏎Une fois la fin de la manche annoncée, on ne peut plus attaquer un joueur : qui tient le portail le garde. | The game ends after the last round.⏎Once the end of the round is announced, players can no longer be attacked: whoever holds the portal keeps it. | |
| `….scoring` | Pas de décompte : le héros sur le portail gagne.⏎Personne dessus : pas de vainqueur. | No scoring: the hero on the portal wins.⏎No one on it: no winner. | |
| `new_game.options.epic` | Version épique | Epic version | |
| `new_game.options.epic_help` | Trois jours et trois nuits, une tuile de plus de chaque sorte, et des cités de niveau 4. | Three days and three nights, one more tile of each kind, and level 4 cities. | |
| `new_game.recap_epic` | version épique | epic version | |
| `scenario.portal_open` | Portail ouvert | Portal open | |
| `scenario.portal_free` | Portail : libre | Portal: free | |
| `scenario.portal_held` | Portail : {player} | Portal: {player} | « Léa » |
| `scenario.portal_open_help` | Il se ferme à la fin du premier jour : qui s'y trouve est éliminé. | It closes at the end of the first day: anyone on it is eliminated. | |
| `scenario.portal_closed_help` | Le héros sur le portail à la fin de la dernière nuit gagne. | The hero on the portal when the last night ends wins. | |
| `scenario.portal_warning` | Le portail se ferme à la fin du Jour : quittez-le, ou vous êtes éliminé. | The portal closes at the end of the Day: leave it or be eliminated. | |
| `scenario.portal_goal` | Dernière Nuit : soyez sur le portail à la fin pour gagner. | Last Night: be on the portal at the end to win. | |
| `scenario.portal_keep` | Vous tenez le portail : gardez-le jusqu'à la fin de la Nuit. | You hold the portal: keep it until the end of the Night. | |
| `site.portal_closed.name` | Portail fermé | Closed portal | |
| `turn_order.eliminated` | Éliminé | Eliminated | |
| `scenario.portal_out` | Portail fermé. Hors jeu : {players}. | Portal closed. Out of the game: {players}. | « Sam, Zoé » |
| `score.no_portal_winner` | Personne sur le portail : pas de vainqueur. | No one on the portal: no winner. | |
| `score.on_portal` | {player} : sur le portail | {player}: on the portal | « Léa (Arythea) » |
| `score.off_portal` | {player} : loin du portail | {player}: away from the portal | |
| `score.eliminated` | {player} : éliminé à la fin du premier Jour | {player}: eliminated at the end of the first Day | |
| `score.reason.everyone_eliminated` | Tous les héros ont été éliminés. | Every hero was eliminated. | |
| `game.everyone_eliminated` | Partie terminée : tous les héros ont été éliminés. | Game over: every hero was eliminated. | |
| `scores.epic` | Version épique | Epic version | |

« ⏎ » : saut de ligne, une puce par ligne. Clés réutilisées : `score.winner` (« Victoire de {player} »), `score.reason.last_round`
(« La dernière manche est jouée. »), `scores.no_winner` (« — »), `scenario.city_levels`, `scenario.random_cities`.

## Interface

- **Étape Options** (formulaire, C27, C28) : case « Version épique » au-dessus de « Niveau des cités », son aide à droite. Avec
  l'assaut coopératif, les interactions, les cités et la Mégapole, six options : doit tenir en 1366 × 768, vérification à l'œil.
- **Barre de menu** : l'indicateur du portail et son infobulle (C30, C31 ; scénario, manche, figurines ; `scenario.portal_*`).
- **Bandeaux** : au même endroit que « Dernier tour de la partie », qui passe devant (C32, C33), et celui des éliminés de la
  manche 2 (C35).
- **Plateau de jeu** : image du portail fermé, créée par nous (ADR 0009) à partir de `portal.svg`, éteinte (C34) ; lisible sous
  une figurine, vérification à l'œil.
- **Encart du joueur éliminé** (C35, `eliminated`, `turn_order.eliminated`).
- **Fenêtre de fin** et **tableau des scores** (C37 à C39) : une ligne par joueur, vainqueur d'abord, sans tableau de points.

**Parties préparées** :

| Nom | Départ | À vérifier |
|---|---|---|
| `portail-qui-se-ferme` | Un seul reviendra à 3 (Léa, Sam, Zoé), manche 1, fin annoncée, dernier tour de Léa ; Léa et Sam sur le portail, Zoé ailleurs, du mouvement en main | Bandeau d'avertissement ; Léa sort ou non ; fin du tour : Sam éliminé, encart, portail éteint, manche 2 |
| `portail-dispute` | À 2, manche 4, avant toute annonce ; Sam sur le portail, Léa à côté avec de quoi l'attaquer | Indicateur « Portail : Sam » ; entrer, attaquer, repousser Sam ; bandeau « Vous tenez le portail » ; fenêtre de fin et tableau des scores |
| `portail-vide` | À 2, manche 4, fin annoncée, dernier tour de Léa, à une case du portail libre | Y entrer et gagner ; ou passer : pas de vainqueur |

## Hors périmètre

- Jeu en équipes : #449. Autre forme de plateau : #442.
- Le son de fin d'une conquête compétitive, aujourd'hui toujours celui de la défaite (`game_outcome`) : à dire au bilan, pas
  changé ici.
- Un juge entraîné pour ce scénario, et la force d'Expert dans le combat pour le portail : #387.

## Questions ouvertes

Aucune.

## Décisions

- **D1** (Mathieu, 2027-01-01) — La version épique est comprise, par une case à cocher (ancienne Q2). Cas : C2, C4, C20, C27 à C29, C39.
- **D2** (Mathieu, 2027-01-01) — Un seul survivant : la partie continue, et il doit être sur le portail à la fin (ancienne Q3). Cas : C7.
- **D3** (Mathieu, 2027-01-01) — Nom français **provisoire** : « Un seul reviendra ». Le nom officiel reste à retrouver ; en changer ne
  touche que les libellés, le glossaire et cette spec (ancienne Q1).
