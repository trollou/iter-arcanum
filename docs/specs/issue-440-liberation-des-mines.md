# #440 — Libération des mines (Mines Liberation)

- Statut : validée
- Issue : #440 (milestone v0.8.0)
- Dépend de : #193 (conquêtes compétitives), #194 (combat entre joueurs), #191 (moteur à plusieurs), #192 (écran partagé, fenêtre
  de fin), 044 et 045 (sites d'aventure, ruines), 062 (cités), #307 (détail du tableau des scores), #201 et #303 (ordinateurs) ; à
  coder après #439 (One to Return), voir Interactions
- Livret : MKUE p. 20, *Mines Liberation* ; p. 7 ; p. 8, 3.a ; p. 11 ; p. 12, 1 ; p. 14, *Map Shape* ; p. 15 ; Compendium,
  Scenarios S11 à S13
- Crates touchées : arcanum-core, arcanum-players (buts, combats, arène), arcanum-persistance (score inscrit, empreinte du format,
  parties préparées), arcanum-i18n (libellés), arcanum-ui, arcanum-cli (mine et cité à l'écran)
- Maquette : branche `maquette/440-mines`
- Sans objet : Raccourcis clavier (ceux de l'entrée d'un site d'aventure servent tels quels)
- Implémentation en **deux fils** : moteur, ordinateurs et persistance (C1 à C27, A1 à A5), puis écran (C28 à C43)

## Objectif

Un scénario de plus, de 2 à 4 joueurs, humains ou ordinateurs, en 4 manches. Des ennemis tiennent toutes les mines du royaume :
les vaincre libère la mine, qui rapporte des points, de la Réputation et un cristal à chaque nouvelle manche. La cité, amicale, est
ouverte à tous. Le plus de Gloire gagne.

## Règles

- **Mise en place** (MKUE p. 20, *Map* ; p. 14) : en pyramide à 2 ou 3 joueurs, ouvert limité à 4 colonnes à 4. Tuiles campagne 8, 9, 11,
  en n'écartant que des tuiles sans mine ; une tuile royaume de cité, la rouge ; tuiles royaume sans cité 1, 2, 3, celle sans mine
  toujours écartée. 4 manches. Avec le jeu de base, cela fait **6, 7 ou 8 mines** : les 4 de campagne (tuiles 2, 3, 5, 6), celle
  de la tuile de la cité rouge (royaume 8) et 1, 2 ou 3 autres du royaume (tuiles 2, 3, 4).
- **Tactiques, Gloire, niveaux, offres, Source, combat entre joueurs** : règles générales à plusieurs, comme en Conquête totale.
  Rien des avantages de départ de la Conquête éclair.
- **Cité amicale** (p. 20, *Cities*) : un Bouclier de chaque joueur, pas de Seigneur. Elle se comporte comme une cité conquise :
  entrer coûte 2, sans assaut ni perte de Réputation, plusieurs figurines y tiennent ; Influence +1 par son Bouclier (p. 8, 3.a) ;
  limite de main +1 dedans ou à côté (p. 11) ; on y recrute et on y achète des artefacts.
- **Mine occupée** (p. 20, *Special Rules*) : à sa révélation, un ennemi vert (campagne) ou rouge (royaume) visible, et un marron
  caché. C'est une case sécurisée : on la traverse et on y finit son tour sans combattre, elle ne provoque personne, et y être ne
  révèle pas le marron (Compendium, S11).
- **Entrer** (même paragraphe) : depuis sa case, comme action du tour. On combat les deux, aux Règles de Nuit, avec ses unités.
  Les ennemis vaincus donnent leur Gloire aussitôt ; les autres restent sur la case, visibles, et se rattaquent plus tard, par
  n'importe qui.
- **Libérer** : celui qui vainc le dernier ennemi marque la mine et gagne Réputation +1, ou +2 au royaume. Vaincre l'ennemi vert
  ou rouge d'une mine ne donne pas la Réputation d'un ennemi errant : il n'en est pas un.
- **Cristaux** : pas de cristal sur une mine occupée. Une mine libérée en donne un à qui y finit son tour, dès le tour de sa
  libération (p. 11, 4.b). Au début de chaque manche à partir de la 2, un cristal par mine qu'on a libérée, où qu'on soit ;
  au-delà de 3 d'une couleur il est perdu, sans jeton de mana (Compendium, S13).
- **Ennemi marron : tiré à la première entrée**, et non à la révélation de la mine. La note du livret (p. 20) permet ce tirage
  tardif quand les jetons manquent ; le faire toujours ne change aucune chance, et rien de caché n'existe dans l'état. Le jeu de
  base a 10 jetons marron : ils ne manquent donc jamais pour la mise en place.
- **Fin** (p. 20, *Scenario End*) : toutes les tuiles révélées et toutes les mines libérées, chacun joue un dernier tour, le
  libérateur compris ; la manche qui finit pendant ce tour finit la partie. Sinon, la partie finit avec la manche 4.
- **Décompte** (p. 20, *Scoring*) : Hauts Faits avec leurs titres, 4 points par mine de campagne libérée, 7 par mine du royaume,
  +5 au joueur qui en marque le plus ainsi. Livret muet sur l'égalité : +2 à chacun (D2). Les mines ne comptent ni pour Le
  Conquérant ni pour L'Aventurier (p. 15 liste leurs sites). Toutes libérées : la mission est accomplie, sans effet sur le
  vainqueur.
- **Tuiles écartées** (Compendium, Map Revealing S4, déjà en place) : la pioche vide, on peut encore en explorer. Une mine révélée
  ainsi est occupée comme les autres et s'ajoute au total à libérer. Interprétation : le livret ne prévoit pas ce cas.
- **Pas de version solo** (Mathieu, issue #440), alors que le Compendium (S12) en propose une.

## Modèle

Termes du glossaire : Mine, Cité, Bouclier, Manche, Site d'aventure, Règles de Nuit, Tuile royaume. Nouveaux, ajoutés par cette
PR : *Mines Liberation*, **Libération des mines** ; *Friendly city*, **Cité amicale** ; **Mine occupée** et **Libérer (une mine)** ;
*Greatest Liberator*, **Le Libérateur du Royaume**.

- **Scénario** : un nouvel identifiant, placé après One to Return s'il est là, avant le bac à sable ; une règle de cité « amicale » ;
  une fin « toutes les mines libérées » ; un décompte « mines ». La pioche garde d'abord les tuiles qui portent une mine, d'après
  leur contenu (`tiles.ron`), sans liste de numéros.
- **Mines** : les mines déjà entrées (une fois au moins) forment un ensemble public de cases. Une mine est **occupée** tant
  qu'aucun Bouclier n'y est. Une mine occupée jamais entrée cache un ennemi marron. Ses jetons visibles vont dans la table des
  jetons d'ennemis, le Bouclier du libérateur dans celle des Boucliers.
- **Cité** : amicale ou non. Une cité amicale n'a ni niveau ni défenseur, et compte partout comme conquise.
- **Combat** : Règles de Nuit et unités permises à la fois, ce qu'aucun site ne demande aujourd'hui (donjon et tombeau : sans
  unités).
- **Décompte** : mines de campagne et du royaume d'un joueur, et le bonus du Libérateur.

**Essai de faisabilité** (arène, ordinateurs, maquette). Aucune partie bloquée, aucune anomalie.

| Série | Mines libérées par partie | Mines révélées | Score moyen par siège |
|---|---|---|---|
| Normal × 2, graines 1 à 16, joueur d'aujourd'hui | 0 : il n'y entre jamais | | 28 et 40 |
| Normal × 2, mêmes graines, avec les changements ci-dessous | 2,6 (1 à 4) | 4,6 | 40 et 53 |
| Normal × 2, graines 101 à 116 | 2,8 (1 au moins) | 4,3 | 43 et 49 |
| Normal × 3, graines 101 à 108 | 2,5 | 4,9 | |
| Normal × 4, graines 101 à 108 | 2,8 | 5,5 | 46, 25, 10 et 22 |
| Difficile × 2, graines 101 à 104 | 2,0 | 3,5 | 50 et 39 |

Les ordinateurs savent donc jouer ce scénario, avec trois changements : une mine occupée est un but, qui vaut ses points (4 ou 7),
4 points de plus, sa Réputation et ses cristaux à venir ; un combat qui n'en vainc qu'un sur deux garde une part (0,3) de cette
valeur ; pas de phase de duel pour Expert, dont les poids et le juge visent les cités. Limites constatées : ils libèrent presque
seulement des mines de campagne, n'utilisent presque jamais la cité, et aucune partie n'a fini par la libération de toutes les
mines. Un supplément de 8 points au lieu de 4 ne fait pas mieux (2,6 libérées, 3,6 révélées). Décision la plus longue de Normal :
0,54 s à 2, 0,82 s à 3 ; de Difficile, 6,9 s.

La maquette apporte au code le scénario, les mines, la cité amicale, le décompte, ces buts et l'option `--scenario mines-liberation`
de l'arène. Ses réglages lus dans `MINES_EXTRA` et `MINES_PART` passent dans les fichiers de `content/ai/`, sa trace `MINES` n'est
pas reprise telle quelle (A1 demande les mines libérées dans le rapport de l'arène), et sa cité « de niveau 0 » est remplacée par
l'événement ci-dessous. Commande :

```sh
MINES=1 MINES_EXTRA=4 cargo run --release -p arcanum-players --bin arena -- \
  --scenario mines-liberation --seats normal,normal --seed 101 --games 16
```

## Actions et événements

Aucune action nouvelle. `EnterAdventureSite`, depuis une mine occupée, suit sa validation d'aujourd'hui (figurine dessus, action
du tour pas prise). Une mine occupée n'offre rien d'autre ; une mine libérée n'offre aucune entrée.

| Événement | Effet de `apply` | Révèle une information ? | Point de non-retour ? |
|---|---|---|---|
| `FriendlyCityPlaced { hex, color }` (nouveau), après la révélation de la tuile | la cité est en jeu, amicale, un Bouclier de chaque joueur | non (public) | oui (suit la tuile révélée) |
| `EnemyTokenPlaced` | inchangé ; posé aussi sur une mine révélée (vert ou rouge), et à sa première entrée (marron) | oui, à tous | oui (inchangé) |
| `AdventureSiteEntered` | sur une mine : combat aux Règles de Nuit, avec unités ; la mine devient « déjà entrée » | non | non (inchangé) : à la première entrée, c'est le jeton marron tiré juste après qui l'est |
| `SiteConquered` | inchangé ; sur une mine, elle est libérée | non | inchangé |
| `LastTurnAnnounced` | inchangé ; aussi produit par la dernière mine libérée, pioche vide | non | inchangé |
| `CrystalGained` | inchangé ; aussi produit au début d'une manche, avant le choix des tactiques, dans l'ordre des joueurs | non | oui (suit la nouvelle manche) |
| `GameEnded { reason }` | raison nouvelle `AllMinesLiberated` | non | oui (inchangé) |

## Comportements attendus

« Mine de campagne » : celle de la tuile campagne 2 (verte). « Mine du royaume » : celle de la tuile royaume 8 (rouge). Les états
de départ sont posés comme dans les tests des ruines et de `multijoueur.rs`.

### Scénario

- **C1** — À 2, 3 et 4 joueurs : en pyramide, en pyramide, ouvert limité à 4 colonnes ; 8, 9, 11 tuiles campagne ; 1 royaume de cité ; 1, 2, 3
  sans cité ; 4 manches ; pas de fantôme ; tactiques par Gloire croissante, toutes reprises (`mines_setup_by_player_count`) — MKUE
  p. 20.
- **C2** — Sur vingt graines et chaque taille : la pioche et les tuiles de départ portent toutes les tuiles campagne à mine, la
  tuile royaume 8, jamais la royaume 1 ; 6, 7 ou 8 mines (`mine_tiles_are_never_removed`) — MKUE p. 20, *Map*.
- **C3** — Une partie à un seul joueur est refusée (`mines_need_two_players`).

### Cité amicale

- **C4** — La tuile royaume 8 révélée à 3 joueurs : la cité porte trois Boucliers, pas de Seigneur ni de défenseur
  (`friendly_city_has_a_shield_per_player`) — MKUE p. 20, *Cities*.
- **C5** — A à côté : y entrer coûte 2, sans combat ni Réputation perdue ; B, déjà dedans, n'empêche pas A d'y finir son tour
  (`friendly_city_is_entered_freely`) — MKUE p. 7.
- **C6** — A y interagit : Influence +1 ; il peut recruter et acheter un artefact pour 12 (`friendly_city_trades_with_everyone`) —
  MKUE p. 8, 3.a.
- **C7** — A finit son tour à côté : il pioche jusqu'à sa limite de main +1, jamais +2 (`friendly_city_hand_limit_is_one`) — MKUE
  p. 11.
- **C8** — Révéler la cité n'annonce pas de dernier tour (`friendly_city_does_not_end_the_game`).

### Mine occupée

- **C9** — Une tuile campagne à mine révélée : un jeton vert visible sur la mine ; une tuile royaume : un rouge ; de même pour les
  tuiles de la mise en place (`revealed_mine_is_occupied`) — MKUE p. 20.
- **C10** — A passe d'une case à l'autre autour de la mine occupée, la traverse, y finit son tour : ni combat, ni ennemi provoqué,
  ni marron révélé (`occupied_mine_is_a_safe_space`) — Compendium, Scenarios S11.
- **C11** — A voisin de la mine ne peut pas défier son ennemi, même avec l'attaque d'un ennemi errant
  (`occupied_mine_cannot_be_challenged`).
- **C12** — A finit son tour sur une mine occupée : pas de cristal (`occupied_mine_gives_no_crystal`) — MKUE p. 20.
- **C13** — A entre, pour la première fois, de jour : combat contre le vert et un marron tiré, mana noir permis et or refusé,
  unités jouables (`first_entry_fights_both_by_night_rules_with_units`) — MKUE p. 20.
- **C14** — A vainc le vert seulement : sa Gloire est gagnée, pas de Réputation, le marron reste visible sur la mine, A est
  toujours dessus (`undefeated_mine_enemies_stay`) — MKUE p. 20.
- **C15** — Puis B entre : il combat le marron seul, sans nouveau tirage ; il le vainc et libère la mine
  (`another_player_can_finish_the_job`) — MKUE p. 20.
- **C16** — A entre et ne vainc personne : les deux restent, visibles ; à l'entrée suivante, les deux mêmes
  (`failed_entry_keeps_both_enemies`).
- **C17** — Une mine de campagne libérée par A : Bouclier de A, Réputation +1 ; du royaume : +2 (`liberation_gives_reputation`) —
  MKUE p. 20.
- **C18** — A finit le tour de la libération sur la mine : un cristal de sa couleur. Plus tard, B y finit son tour : un cristal
  aussi (`liberated_mine_gives_crystals_at_once`) — MKUE p. 20 ; p. 11, 4.b.

### Cristaux d'une nouvelle manche

- **C19** — Début de la manche 2, A a libéré une verte et une rouge, sa figurine ailleurs : un cristal vert et un rouge, avant le
  choix des tactiques ; B, sans mine, rien (`each_round_starts_with_a_crystal_per_mine`) — MKUE p. 20.
- **C20** — A a déjà trois cristaux verts : pas de vert, pas de jeton de mana (`mine_gift_stops_at_three`) — Compendium, Scenarios
  S13.

### Fin et décompte

- **C21** — Pioche vide, une seule mine occupée, A la libère : dernier tour annoncé, chacun joue encore un tour, A compris ; puis
  la partie finit, raison « mines libérées » (`last_mine_gives_everyone_a_last_turn`) — MKUE p. 20, *Scenario End*.
- **C22** — Toutes les mines du plateau de jeu libérées, une tuile encore dans la pioche : pas d'annonce
  (`hidden_tiles_keep_the_game_going`).
- **C23** — Une mine du royaume et deux de campagne à A, une de campagne à B : 15 et 4 points, +5 à A, en plus de la Gloire et des
  Hauts Faits ; aucune ne compte pour Le Conquérant ni L'Aventurier (`mine_points_and_greatest_liberator`) — MKUE p. 20,
  *Scoring* ; p. 15.
- **C24** — A et B à égalité de points de mines : +2 chacun (D2) ; personne n'a de mine : aucun bonus
  (`tied_liberators_share_a_smaller_bonus`).

### Ordinateurs et sauvegarde

- **C25** — Normal, figurine sur une mine de campagne occupée, une main et des unités qui suffisent contre le vert visible et un
  marron moyen : il entre (`normal_enters_an_occupied_mine`).
- **C26** — Hors de ce scénario, la valeur d'une mine et les choix de Normal sont ceux d'aujourd'hui, à graine égale
  (`mine_goals_are_only_for_this_scenario`). Expert y joue sans ses poids ni son juge de duel, faits pour les cités.
- **C27** — Sauvegarder puis charger avec une mine entrée et non libérée, et au milieu de son combat : même état, même suite
  (`mine_save_round_trip`). Les sauvegardes des versions gardées se chargent sans migration (témoins existants).

### Nouvelle partie

- **C28** — La fiche du scénario dit 2 à 4 joueurs, compétitif, 4 manches ; aucun libellé n'y manque en fr ni en en
  (`mines_sheet_is_complete`).
- **C29** — Étape Options : les interactions entre joueurs sont proposées ; niveau des cités, cités aléatoires, Mégapole, assaut
  coopératif et joueur fantôme ne le sont pas (`mines_options_have_no_city_setting`).

### Pendant la partie

- **C30** — Barre de menu, à la place de « Cités conquises » : « Mines libérées : 3/6 », tous joueurs confondus ; le total compte
  les mines du plateau de jeu et celles encore dans la pioche (`menu_bar_counts_liberated_mines`).
- **C31** — Son infobulle donne, par joueur, ses mines et leurs points : « Léa : 2 (11 points) » (`mines_tooltip_lists_players`).
- **C32** — Plateau : une mine jamais entrée montre son ennemi visible et un jeton face cachée côte à côte ; après une entrée, les
  seuls ennemis restés ; libérée, le symbole de la mine et le drapeau du libérateur (`occupied_mine_tokens_on_the_board`).
- **C33** — Survol d'une mine occupée : « Mine verte », « Occupée : pas de cristal avant sa libération », « Vous y attendent : … »
  avec l'ennemi visible, puis « et un ennemi caché (donjon) » si elle n'a jamais été entrée, enfin « Entrer : combat, récompense :
  … » (`occupied_mine_hover`).
- **C34** — Survol d'une mine libérée : la ligne de gain d'aujourd'hui, et « Libérée par Léa : un cristal au début de chaque
  manche » (`liberated_mine_hover_names_its_owner`).
- **C35** — Entrer : le bouton et la fenêtre des sites d'aventure. Première fois : l'ennemi visible, un ennemi tiré au hasard,
  « Règles de Nuit ; vos unités peuvent combattre. », la récompense, « Pas de retour en arrière. ». Ensuite : les ennemis restés,
  sans cette dernière ligne (`mine_confirm_text`).
- **C36** — Faits du tour : « Mine verte libérée », à côté de « Réputation +1 » (`liberation_is_a_turn_fact`).
- **C37** — Survol de la cité amicale : « Cité rouge », sans niveau ; « Cité amicale : ouverte à tous, sans assaut ni Seigneur » ; un
  Bouclier ; l'achat d'artefacts ; limite de main +1 (`friendly_city_hover`).
- **C38** — Dernier tour annoncé pendant le tour de A : « Toutes les mines sont libérées : après ce tour, encore un dernier
  tour. » (`last_turn_line_names_the_mines`).
- **C39** — Explications : la première fois qu'une mine occupée est à côté du héros, une explication dit ce qu'elle est ; celle de
  la cité révélée, qui parle de reconnaissance et de conquête, ne s'affiche pas pour une cité amicale
  (`occupied_mine_is_explained_once`).

### Après la partie

- **C40** — Fenêtre de fin : la raison, « Mission accomplie ! » si toutes les mines sont libérées, sinon « Mission échouée : des
  mines restent occupées. », puis le vainqueur, présent dans les deux cas (`mines_end_window`).
- **C41** — Tableau de points : une ligne « Mines (2 campagne, 1 royaume) : 15 (titre +5) », « Le Libérateur » en titre
  (`score_table_has_a_mines_row`).
- **C42** — Tableau des scores et son détail : la même ligne ; les parties d'avant se lisent sans perte
  (`scores_keep_the_mines_row`).
- **C43** — Son de fin : victoire si un humain gagne, sinon défaite (`mines_sound_follows_the_winner`).

### Critères mesurés

Arène, `--threads 1` pour les temps. Réglage : graines 1 à 24 et 101 à 124, déjà vues en partie. Confirmation : à partir de
440 000, jamais vues. Le rapport de l'arène donne les mines libérées et révélées par partie.

- **A1** — Normal × 2, 100 parties : 2,2 mines libérées par partie au moins (maquette : 2,6 et 2,8 sur 16 parties chacune, de 1 à
  4 ; erreur de 0,1 environ), et au moins une dans 90 % des parties.
- **A2** — Normal × 4, 50 parties : 2,2 au moins (maquette : 2,8 sur 8 parties).
- **A3** — Aucune partie bloquée, aucune anomalie, sur A1, A2 et 20 parties de Normal × 3.
- **A4** — Difficile × 2, 30 parties : 1,6 au moins (maquette : 2,0 sur 4 parties, trop peu pour viser plus haut). Expert × 2, 10
  parties : sans anomalie, résultat noté sans seuil (#387 traite de sa force).
- **A5** — Normal sur A1 : la décision la plus longue sous 1 s (maquette : 0,54 s) ; Gloire moyenne d'au moins 18 par joueur, pour
  que les mines ne coûtent pas le reste du jeu (maquette : 21 à 27).

### Tests existants modifiés

- `playable_scenarios_in_screen_order` (`arcanum-core/tests/nouvelle_partie.rs`) : un scénario de plus.
- `game_over_tells_victory_or_defeat` (`arcanum-ui/tests/audio.rs`) : `game_outcome` reçoit aussi si un humain a gagné, sauf si
  #439 l'a déjà fait ; les cas existants gardent leur résultat.
- `SHORT_SERIES` (`arcanum-players/tests/arene.rs`) : une configuration à 2 joueurs s'ajoute, si la limite de 10 s tient.
- `every_new_game_key_exists_in_french` (`arcanum-ui/tests/nouvelle_partie.rs`) : clés ajoutées.
- Le compte des explications (`arcanum-ui/tests/explications.rs`) : 23 au lieu de 22.
- Constructions de `FinalScore` champ par champ (`arcanum-core/tests/premiere_reconnaissance.rs` et `conquete_en_solitaire.rs`,
  `arcanum-persistance/tests/scores.rs` et `parties_preparees.rs`, `arcanum-ui/tests/tableau_des_scores.rs` et
  `conquete_en_solitaire.rs`) : champ nouveau, vide.
- Empreinte du format (`arcanum-persistance/tests/format/sauvegarde.yaml`) : régénérée.
- Partie préparée `scripts/parties/scores/scores-remplis.json` (`demo_scores_file_matches_its_construction`) : régénérée, pour le même
  champ.

## Cas limites et refus

- **L1** — Deux figurines sur une mine : comme ailleurs, finir son tour sur la case d'un autre oblige à l'attaquer (MKUE p. 12,
  1) ; tant que les deux y sont, entrer est refusé (`shared_mine_cannot_be_entered`).
- **L2** — Pile verte, rouge ou marron vide : la règle en place (spec 033) reprend la défausse, puis une autre pile. À la mise en
  place, les 8 orques et 4 mines de campagne épuisent juste les 12 jetons verts.
- **L3** — Une tuile écartée révélée après la pioche : sa mine s'ajoute au total de C30. Si le dernier tour est déjà annoncé, il
  reste annoncé (`extra_tile_does_not_cancel_the_last_turn`).
- **L4** — La dernière mine libérée au dernier tour de la manche 4 : la manche finit, la partie aussi, et la mission est accomplie
  (C40).
- **L5** — Assommé dans une mine : combat perdu comme ailleurs, la figurine reste sur la mine.

## Interactions avec l'existant

| Point | Question | Cas |
|---|---|---|
| Nombre de joueurs | 2 à 4 ; pas de solo ni de coopération | C1 à C3, A1 à A3 |
| Ordinateur | Les quatre niveaux et Hasard jouent ; une entrée de mine est une entrée de site, aucune décision nouvelle | C25, C26, A1 à A5 |
| Retour en arrière | La première entrée tire un jeton : non-retour, comme les ruines ; la suivante s'annule | C35 |
| Sauvegarde | Champs et variantes ajoutés, pas de migration | C27 |
| Tutoriel et explications | Le tutoriel se joue en Première reconnaissance, mines libres ; une explication ajoutée, une écartée | C39 |
| Temps de calcul | Un but de plus par mine occupée | A5 |
| Sites d'aventure | La mine occupée en prend l'entrée, mais ne rend pas `Site::is_adventure` vrai (L'Aventurier, autres scénarios) | C13, C23 |
| Autres scénarios | Mines et cités y gardent leurs règles | C26 |

**Avec One to Return (#439)**, codé avant mais dont la spec n'est pas encore validée. Les deux touchent aux mêmes endroits : liste
des scénarios, décomptes, place de l'indicateur dans la barre de menu, son de fin, score inscrit, options de l'arène. Aucun
comportement de cette spec ne dépend de la sienne ; ce que son code aura déjà mis en place (`game_outcome`, indicateur propre à un
scénario) est repris au lieu d'être doublé.

Non concernés : joueur fantôme, assaut coopératif, Mégapole.

## Information cachée

L'ennemi marron n'existe pas avant la première entrée : il n'y a rien à cacher ni à deviner, et la vue dit seulement qu'une mine
en attend un. Les tuiles à venir restent cachées ; le nombre total de mines se déduit des règles, il est public.

Champs ajoutés à la vue : les mines occupées, avec pour chacune si elle a déjà été entrée ; la progression (libérées, total) ;
`friendly` sur une cité. Un cas vérifie que deux états identiques, sauf l'ordre de la pile marron, donnent le même choix à Normal
(`mine_entry_ignores_the_brown_pile`).

## Libellés (i18n)

| Clé | fr | en | Paramètres |
|---|---|---|---|
| `scenario.mines_liberation.name` | Libération des mines | Mines Liberation | |
| `….tagline` | On se bat dans les galeries | Fight in the tunnels | |
| `….flavor` | Sans cristaux, plus de magie, et l'ennemi tient toutes les mines de ce royaume ami. Descendez les lui reprendre. | No crystals, no magic, and the enemy holds every mine of this friendly realm. Go down and take them back. | |
| `….length` | 4 manches (2 jours et 2 nuits) | 4 rounds (2 days and 2 nights) | |
| `….players` | 2 à 4 | 2 to 4 | |
| `….kind` | Compétitif | Competitive | |
| `….objective` | Libérer les mines du royaume.⏎Le plus de gloire gagne. | Liberate the mines of the realm.⏎Most fame wins. | |
| `….special_rules` | Plateau en pyramide à 2 ou 3 joueurs, ouvert limité à 4 colonnes à 4.⏎Chaque mine est tenue par deux ennemis, dont un caché. Entrer est l'action du tour : règles de Nuit, avec vos unités. Les ennemis non vaincus restent.⏎Vaincre le dernier libère la mine : réputation +1, ou +2 au royaume.⏎Une mine occupée ne donne pas de cristal ; une mine libérée en donne un de plus à son libérateur au début de chaque manche.⏎La cité rouge est amie : ouverte à tous, sans assaut ni Seigneur.⏎Finir sur la case d'un autre, hors cité et portail, oblige à l'attaquer. | Wedge map for 2 or 3 players, open map with 4 columns for 4.⏎Each mine is held by two enemies, one of them hidden. Entering is your action: Night rules, with your Units. Undefeated enemies stay.⏎Defeating the last one liberates the mine: reputation +1, or +2 on a core tile.⏎An occupied mine gives no crystal; a liberated one gives its liberator an extra crystal at the start of each round.⏎The red city is friendly: open to all, no assault, no leader.⏎Ending on another player's space, outside cities and the portal, means attacking them. | |
| `….game_end` | Toutes les tuiles révélées et toutes les mines libérées : tous les joueurs, le libérateur compris, jouent un dernier tour. Si la manche se termine pendant ce tour, la partie s'arrête aussitôt.⏎Sinon, la partie s'arrête à la fin de la 4e manche. | All tiles revealed and all mines liberated: every player, the liberator included, plays one last turn. If the round ends during it, the game ends at once.⏎Otherwise, the game ends after round 4. | |
| `….scoring` | Gloire et Hauts Faits, avec les titres.⏎Par mine libérée : 4 en campagne, 7 au royaume ; +5 au plus de points de mines (+2 chacun à égalité).⏎Le plus de gloire gagne ; en cas d'égalité, la victoire est partagée. | Fame and achievements, with titles.⏎For each liberated mine: 4 on a countryside tile, 7 on a core tile; +5 to the most mine points (+2 each if tied).⏎Most fame wins; a tie shares the victory. | |
| `scenario.mines_progress` | Mines libérées : {liberated}/{total} | Mines liberated: {liberated}/{total} | « 3/6 » |
| `scenario.mines_player` | {player} : {count} ({points} points) | {player}: {count} ({points} points) | « Léa : 2 (11 points) » |
| `scenario.last_turn_next_mines` | Toutes les mines sont libérées : après ce tour, encore un dernier tour. | All mines are liberated: one last turn after this one. | |
| `board.hover.mine.occupied` | Occupée : pas de cristal avant sa libération | Occupied: no crystal until it is liberated | |
| `board.hover.mine.hidden_enemy` | et un ennemi caché ({group}) | and a hidden enemy ({group}) | « donjon » |
| `board.hover.mine.liberated_by` | Libérée par {player} : un cristal au début de chaque manche | Liberated by {player}: a crystal at the start of each round | |
| `board.hover.city.friendly` | Cité amicale : ouverte à tous, sans assaut ni Seigneur | Friendly city: open to all, no assault, no Leader | |
| `board.hover.city.hand_limit_friendly` | Finir le tour ici ou à côté : limite de main +1 | End your turn here or next to it: Hand limit +1 | |
| `adventure.confirm.night_with_units` | Règles de Nuit ; vos unités peuvent combattre. | Night rules; your Units can fight. | |
| `adventure.reward.mine` | la mine ({points} points et ses cristaux), Réputation +{reputation} | the mine ({points} points and its crystals), Reputation +{reputation} | « 4 », « 1 » |
| `site.conquered.mine` | {site} libérée | {site} liberated | « Mine verte » |
| `tutorial.explain.site_mine` | Une mine occupée : on y entre comme action du tour, avec ses unités, et le combat s'y joue avec les règles de la Nuit. Les ennemis non vaincus y restent pour la prochaine fois. Vaincre le dernier libère la mine. | An occupied mine: enter it as your action, with your Units, and fight by Night rules. Undefeated enemies stay for next time. Defeating the last one liberates the mine. | |
| `score.reason.all_mines_liberated` | Toutes les mines sont libérées et le dernier tour est joué. | All mines are liberated and the last turn is played. | |
| `score.outcome.failure_mines` | Mission échouée : des mines restent occupées. | Mission failed: some mines remain occupied. | |
| `score.mine_points` | Mines ({countryside} campagne, {core} royaume) : {points} | Mines ({countryside} countryside, {core} core): {points} | |
| `score.liberator` | Le Libérateur du Royaume | Greatest Liberator | |
| `scores.mines` | Mines | Mines | |
| `scores.mines_note` | campagne {countryside} · royaume {core} | countryside {countryside} · core {core} | |

« ⏎ » : saut de ligne, une puce par ligne. Clés réutilisées : `site.mine.*` (« Mine verte »), `board.hover.mine.gain`,
`board.hover.adventure.enemies_waiting` (« Vous y attendent : {enemies} ») et `.fight` (« Entrer : combat, récompense :
{reward} »), `adventure.enter` (« Entrer dans : {site} »), `adventure.confirm.fight_waiting`, `.fight_drawn` (« Combat contre 1 ennemi(s)
tiré(s) au hasard (donjon). »), `.reward`, `.no_undo`, `board.hover.city.shields`, `.offer_red`, `score.outcome.success`
(« Mission accomplie ! »), `score.winner`, `score.title_bonus`, `score.reason.last_round`.

## Interface

- **Barre de menu** : l'indicateur et son infobulle (C30, C31 ; progression et Boucliers de la vue ; `scenario.mines_*`). Une
  seule place pour l'objectif du scénario (E1, E4).
- **Plateau de jeu** : les jetons d'une mine à la place de son symbole, par deux comme au Sombre Terrier, le caché avec le visuel
  d'un ennemi face cachée déjà dans le jeu (C32 ; aucun visuel nouveau, K5). La couleur de la mine se lit alors en infobulle (K3,
  C33) : vérification à l'œil qu'on reconnaît une mine occupée d'un ennemi errant.
- **Survols** (C33, C34, C37 ; mines occupées, Boucliers, cité de la vue). Ce qui est caché se dit sans plus (G8).
- **Entrer** (C35) : bouton et fenêtre existants ; la conséquence se lit avant le clic (G5), et une confirmation qui peut
  s'annuler ne parle pas de non-retour (G3).
- **Dernier tour** : bandeau et ligne existants, avec le texte des mines (C38, G7).
- **Explication** de la première fois (C39, E5).
- **Nouvelle partie** : la fiche et l'étape Options (C28, C29).
- **Fenêtre de fin** et **tableau des scores** (C40 à C42) : une ligne de plus, comme celle des cités.

**Parties préparées** :

| Nom | Départ | À vérifier |
|---|---|---|
| `mine-occupee` | À 2 (Léa, Sam), jour, Léa sur une mine de campagne jamais entrée, une unité, de quoi vaincre un ennemi sur deux | Jetons du plateau, survol, fenêtre d'entrée, unités jouables de nuit ; finir le combat avec un ennemi restant : il reste, face visible |
| `mine-a-finir` | Même plateau, un seul ennemi resté ; Léa dessus avec de quoi le vaincre ; Sam a déjà une mine | Fenêtre sans « Pas de retour en arrière » ; libération : drapeau, faits du tour, cristal de fin de tour, indicateur et infobulle |
| `mines-nouvelle-manche` | Manche 1, fin annoncée, dernier tour de Léa ; elle a deux mines, dont une d'une couleur où elle a déjà 3 cristaux | Un seul cristal reçu au début de la manche 2, avant les tactiques |
| `cite-amie` | À 2, Léa à côté de la cité rouge, de l'Influence en main, Sam dedans | Survol sans niveau, entrer sans combat, Influence +1, artefact, limite de main +1 |
| `derniere-mine` | À 2, manche 3, pioche vide, une mine occupée avec un ennemi faible, Léa dessus | Annonce du dernier tour, tour de Sam puis de Léa, fenêtre de fin « Mission accomplie ! », ligne des mines, tableau des scores |

## Hors périmètre

- Version solo (Mathieu, 2026-12-29).
- Jeu en équipes : #449. Autre forme de plateau : #442.
- Des ordinateurs qui visent les mines du royaume ou se servent de la cité amicale mieux qu'aujourd'hui : à dire au bilan, d'après A1
  à A4.
- Le son de fin des conquêtes compétitives, aujourd'hui toujours celui de la défaite : même remarque que dans la spec #439.

## Questions ouvertes

Aucune.

## Décisions

- **D1** (Mathieu, 2027-01-01, remplacée le 2027-01-02) — Noms français du livret de scénarios : « Libération des mines »,
  « Cité amicale », « Le Libérateur du Royaume » ; « Le Libérateur » là où la place manque à l'écran (ancienne Q1).
- **D2** (Mathieu, 2027-01-01) — Égalité pour Le Libérateur : +2 à chacun, comme pour Le Conquérant de cités (ancienne Q2). Cas :
  C24.
- **D3** (Mathieu, 2027-01-01) — Spec validée telle quelle, D1 et D2 comprises.
