# #442 — Plateau : forme, nombre et orientation des tuiles

- Statut : validée (Mathieu, 2027-01-01)
- Issue : #442 (milestone v0.8.0)
- Dépend de : spec 012 (formes, pioche de tuiles), 015 (exploration), 038 (un générateur par usage du hasard), 061, 078 et #192
  (étapes de la nouvelle partie), #438 et #502 (options des cités, Mégapole), #307 (détail du tableau des scores) ; à coder
  après #523, #439 et #440, voir Interactions
- Livret : MKUE p. 16, *Map Variability* ; p. 14, *Map Shape* ; p. 3 ; p. 7, 5 ; p. 18, *Megapolis*
- Crates touchées : arcanum-core, arcanum-persistance (score inscrit, empreinte du format, parties préparées), arcanum-players
  (options de l'arène), arcanum-i18n (libellés), arcanum-ui
- Maquette : branche `maquette/442-plateau`
- Implémentation en **deux fils** : moteur, arène et persistance (C1 à C18, A1 à A3), puis écran (C19 à C35)

## Objectif

À la nouvelle partie, le joueur choisit la **forme** du plateau de jeu, le **nombre de tuiles** de chaque sorte, cités
comprises, et peut demander que chaque tuile révélée soit **tournée au hasard**. Ces réglages ont leur propre étape,
« Plateau », avec ceux des cités. Sans y toucher, la partie est exactement celle d'aujourd'hui.

## Règles

- **Forme et nombre de tuiles** (MKUE p. 16, *Map Shape and Number of Tiles*) : ceux du scénario sont une recommandation, tout
  autre choix est permis, nombre de cités compris. Le livret ne donne pas de bornes ; celles-ci sont les nôtres.
- **Formes proposées** (p. 14) : plateau en pyramide, plateau ouvert (5 colonnes), plateau ouvert limité à 4 ou 3 colonnes. Le plateau en pyramide refuse les tuiles royaume sur la côte ;
  seul le bac à sable garde son propre coin, sans cette règle. La forme donne la tuile de départ et les 2 ou 3 tuiles révélées
  d'avance : elle n'ajoute pas de tuiles, celles-ci sont comptées dans la campagne (Compendium, *Setup* S1).
- **Bornes** : campagne de **5 à 11**, royaume sans cité de **0 à 4**, cités de **1 à 4**. Le haut est tout ce que le jeu de
  base contient. En pyramide, à 3 tuiles campagne, les tuiles royaume ne trouvent souvent plus de place ; à 5, cela n'arrive presque
  jamais (voir Essai de faisabilité).
- **Cités en plus ou en moins** : leurs niveaux suivent la liste du scénario, le dernier valant pour les suivantes (spec 062).
  Conquête en solitaire : 5 avec une cité ; 5, 8, 8 avec trois. « Toutes les cités » (fin de partie, décompte) compte celles de
  la partie.
- **Ce qui ne change pas** : le nombre de manches, de dés et d'unités.
- **Orientation au hasard** (p. 16, *Random Tiles Orientation*) : chaque tuile révélée, à la mise en place ou en jeu, est
  tournée d'un nombre de sixièmes de tour tiré au hasard, les six positions à chances égales. La tuile de départ ne tourne pas.
  Une tuile occupe toujours les mêmes sept cases : où l'on peut explorer ne change pas.
- **Mégapole et orientation** (p. 18, *Megapolis*) : sa moitié droite reste à droite de la gauche, donc sur la case à l'**est**,
  quoi que la tuile tournée y imprime. Le livret fait ignorer le terrain et le symbole de la case couverte : pas de défenseur de
  forteresse, d'action avancée de monastère, de jeton de ruines ni d'ennemi errant pour elle.
- **Scénarios concernés** : tous, sauf **Première reconnaissance** : c'est le scénario d'apprentissage, que le livret conseille
  de jouer sans variante (p. 16), et ses tuiles sortent par numéro. Elle n'a pas non plus les options des cités (#438).

## Modèle

Termes du glossaire : Forme du plateau de jeu, Plateau en pyramide, Plateau ouvert, Colonne, Côte, Pioche de tuiles, Tuile royaume de cité / sans
cité, Emplacement de tuile. Nouveau, ajouté par cette PR : *Random Tiles Orientation*, **Orientation au hasard**.

- **Scénario** : la **forme choisie** (aucune par défaut : celle du scénario), un **écart** pour chacune des trois sortes de
  tuiles (0 par défaut) et l'**orientation au hasard** (non par défaut). Des écarts, comme pour le niveau des cités :
  `Scenario::for_players`, qui donne forme et tuiles selon le nombre de joueurs, ne les perd pas. `Scenario::shape()` et
  `Scenario::tile_deck()` rendent les valeurs réglées et ramenées aux bornes ; tout le reste du jeu passe déjà par elles, sauf
  les fonctions de `scenario.rs` qui lisent le champ (`city_levels`, `is_megapolis`, `allows_megapolis`, `form_tile_deck`), à
  corriger.
- **Bornes du niveau des cités** (#438) : calculées sur les cités de la partie, pas sur la liste du scénario. Conquête en
  solitaire à une cité : de −4 à +6, et non de −7 à +6.
- **Plateau de jeu** : chaque tuile posée a une **orientation**, de 0 à 5 sixièmes de tour. `Map::space` rend la case tournée.
  Le moteur lit aujourd'hui les sites et les ennemis d'une tuile dans sa définition (`tile_sites`, `rampaging_tokens`) : ces
  lectures passent par l'orientation.
- **Hasard** : un usage nouveau, l'orientation des tuiles, avec son propre générateur (spec 038). À graine égale, les mêmes
  tuiles sortent dans le même ordre avec ou sans l'option.
- **Score inscrit** (`ScoreRecord`) : la forme si elle diffère de celle du scénario, les nombres de tuiles s'ils en diffèrent,
  l'orientation au hasard. Absents d'une partie d'avant.

**Essai de faisabilité** (`cargo run --release -p arcanum-core --example plateau -- 1500 "en pyramide"`, maquette) : on révèle toute
la pioche en choisissant chaque emplacement au hasard parmi ceux qu'un héros peut atteindre à pied. 1500 graines en pyramide, 300
pour les autres formes.

| Plateau | Pioche bloquée, tuiles droites / tournées |
|---|---|
| En pyramide, 3 campagne (sous la borne, 300 graines) | 37 % / 38 % |
| En pyramide, 5 campagne | 0 % / 0,1 à 0,2 % |
| En pyramide, 6 campagne | 0 % / 0 à 0,1 % |
| En pyramide, 7 et 11 campagne | 0 % / 0 % |
| Ouvert sur 3, 4 ou 5 colonnes, de 5 à 11 campagne | 0 % / 0 % |

Une cité entourée de lacs et de montagnes, hors d'atteinte sans carte, reste rare et ne vient pas de l'orientation : de 1,4 à
3,2 % des plateaux en pyramide avec les tuiles droites, de 0,5 à 1,6 % avec les tuiles tournées. Aucune correction n'est prévue, le
livret n'en donne pas.

**Ordinateurs** : 15 parties d'essai (Conquête en solitaire petite, grande et tournée ; Conquête éclair à quatre cités) avec le
niveau Normal, toutes finies, sans anomalie, décisions aussi rapides qu'aujourd'hui (la plus longue : 0,62 s). Le niveau Expert
n'a pas pu être essayé : la seule partie lancée, sur une machine déjà occupée, n'était pas finie au bout de 110 s. À regarder au
premier fil (A3) ; son juge (`search/judge.rs`) lit la liste des niveaux du scénario, qui ne compte pas les cités ajoutées.

La maquette apporte au code : les réglages du scénario, l'orientation dans le moteur, l'étape Plateau et son schéma. Elle n'a ni
le score inscrit, ni le récapitulatif, ni les options de l'arène (une variable `PLATEAU` à ne pas reprendre), ni la case
couverte par une Mégapole, et ses textes anglais sont des « x ».

## Actions et événements

Aucune action nouvelle.

| Action | Validation | Événements produits |
|---|---|---|
| `Explore` (étendue) | inchangée | avec l'option, `TileRotated` juste après `TileRevealed`, sauf orientation 0 ; les jetons qui suivent sont sur les cases tournées |

| Événement | Effet de `apply` | Révèle une information ? | Point de non-retour ? |
|---|---|---|---|
| `TileRotated { position, rotation }` (nouveau), aussi à la mise en place | la tuile posée là est tournée | oui (l'orientation tirée) | oui (avec la tuile) |

Un événement à part, plutôt qu'un champ de `TileRevealed` : les sauvegardes et les tests d'avant restent tels quels, comme pour
`MegapolisPlaced` (#502). Pas de migration ; l'empreinte du format est régénérée.

## Comportements attendus

Sauf mention : Conquête en solitaire (en pyramide ; 7 tuiles campagne, 2 royaume sans cité, 2 cités).

### Forme et tuiles (moteur)

- **C1** — Forme « Plateau ouvert limité à 3 colonnes » : tuile de départ B, trois tuiles campagne révélées, 4 encore dans la pioche ; la côte
  est celle des trois colonnes (`chosen_shape_replaces_the_scenario_one`) — MKUE p. 14 ; p. 16.
- **C2** — Conquête totale à 4 joueurs (5 colonnes), forme « Plateau en pyramide » : tuile de départ A, deux tuiles révélées, et une tuile
  royaume est refusée sur la côte (`chosen_wedge_keeps_core_tiles_off_the_coast`) — MKUE p. 14, *Wedge Map*.
- **C3** — Écarts +2 campagne, −1 royaume, +1 cité : la pioche et les tuiles révélées ont 9 tuiles campagne, 1 royaume sans cité
  et 3 cités, les campagnes au-dessus (`tile_changes_resize_the_deck`) — MKUE p. 3.
- **C4** — Conquête éclair, forme 3 colonnes et +1 campagne, à 2, 3 et 4 joueurs : 7, 8 et 10 tuiles campagne, toujours 3
  colonnes (`board_settings_survive_the_player_count`).
- **C5** — Écarts très grands, positifs ou négatifs : jamais hors de 5 à 11, 0 à 4 et 1 à 4
  (`tile_counts_stay_within_the_bounds`).
- **C6** — Trois cités : niveaux 5, 8, 8 ; une seule : 5. Le réglage des niveaux va alors de −4 à +6
  (`city_levels_follow_the_number_of_cities`).
- **C7** — Trois cités, deux conquises : pas de dernier tour ; la troisième l'annonce, et le décompte en compte trois
  (`every_city_of_the_game_must_be_conquered`) — MKUE p. 19.
- **C8** — Conquête totale à 4 joueurs, trois cités au lieu de quatre : la Mégapole devient permise, et c'est la troisième
  révélée. Conquête en solitaire à quatre cités : elle est refusée (`megapolis_depends_on_the_number_of_cities`) — MKUE p. 18.
- **C9** — Sans réglage, chaque scénario a sa forme et ses tuiles d'aujourd'hui, à tous ses nombres de joueurs (tests existants
  `blitz_conquest_…`, `cooperation…` et `scenario_mise_en_place.rs`, inchangés).

### Orientation (moteur)

- **C10** — Tuile campagne 3 tournée d'un sixième de tour (dans le sens inverse des aiguilles) : la forteresse passe du nord-est
  au nord-ouest, le village du sud-ouest au sud-est, la mine blanche du sud-est à l'est ; la case centrale ne bouge pas
  (`rotated_tile_moves_its_six_sides`) — MKUE p. 16.
- **C11** — La même, révélée par une exploration : le défenseur de la forteresse est posé au nord-ouest, et finir son tour à
  l'est donne un cristal blanc. Campagne 1 tournée : les Orques sont sur la case tournée. Campagne 5 : son monastère ajoute une
  action avancée à l'offre, à la révélation puis à chaque manche (`rotated_tile_places_its_tokens_on_the_turned_spaces`).
- **C12** — Sur une soixantaine de graines : les six orientations sortent, à la mise en place comme à l'exploration, et la tuile
  de départ reste droite (`orientation_is_drawn_for_every_revealed_tile`) — MKUE p. 16.
- **C13** — À graine égale, avec et sans l'option : même pioche de tuiles, mêmes dés, mêmes offres de cartes, mêmes piles
  d'ennemis à la mise en place (`random_orientation_does_not_shift_other_draws`) — spec 038.
- **C14** — Pioche vide, tuile écartée révélée : elle est tournée aussi (`removed_tiles_are_rotated_too`) — MKUE p. 7, 5.e.
- **C15** — Mégapole sur la tuile royaume 7 (blanche) tournée de trois sixièmes : la moitié droite couvre la forteresse, qui n'a
  pas de défenseur à elle. Royaume 6 (bleue) tournée de cinq : elle couvre le monastère, qui n'ajoute pas d'action avancée, ni
  alors ni aux manches suivantes. Royaume 8 (rouge) tournée de quatre : elle couvre les ruines, sans jeton
  (`megapolis_hides_what_the_rotated_tile_prints`) — MKUE p. 18.
- **C16** — Sauvegarder puis charger avec tous ces réglages, avant et après une exploration : même état, même plateau, et la
  prochaine tuile sort avec la même orientation (`board_settings_save_round_trip`). Les sauvegardes des versions gardées se
  chargent sans migration (témoins existants).
- **C17** — Ordinateur : avec l'option, la valeur d'explorer et le choix de Normal sont les mêmes quelle que soit la graine de
  la partie, donc l'orientation à venir (`exploration_ignores_the_random_orientation`, sur le modèle
  d'`exploration_ignores_the_hidden_tile`).
- **C18** — Arène : `--shape open-3`, `--tiles 9,2,3` (campagne, royaume sans cité, cités) et `--random-orientation` ; une
  valeur hors bornes est refusée avec un message, et les trois vont au rapport et à la commande de rejeu
  (`arena_takes_the_board_settings`).

### Nouvelle partie

- **C19** — Les étapes sont Scénario, Joueurs, Héros, **Plateau**, Options ; ← et → les parcourent dans cet ordre
  (`board_step_comes_before_options`).
- **C20** — L'étape Plateau montre la forme, les tuiles, l'orientation, puis le niveau des cités, les cités aléatoires et la
  Mégapole. L'étape Options n'a plus ces trois-là ; elle garde le fantôme, l'assaut coopératif, les interactions et la graine
  (`city_options_move_to_the_board_step`).
- **C21** — Première reconnaissance : « Ce scénario se joue sur son propre plateau. » à l'étape Plateau, et rien d'autre,
  tutoriel ou non, à tout nombre de joueurs (`first_reconnaissance_has_no_board_setting`).
- **C22** — Bac à sable, étape Options : « Pas d'option pour ce scénario. » (`sandbox_options_step_says_it_is_empty`) —
  `ergonomie.md`, E7.
- **C23** — Liste des formes : les quatre, celle du scénario suivie de « (prévu) ». Conquête totale : « Plateau en pyramide (prévu) » à 2
  joueurs, « Plateau ouvert (prévu) » à 4. Choisir la forme prévue revient à ne rien régler
  (`shape_list_marks_the_planned_one`).
- **C24** — Compteurs : Conquête totale à 2 joueurs montre 8, 1 et 2. « + » deux fois sur Campagne : « 10 » et « prévu : 8 » à
  côté ; revenu à 8, la mention disparaît (`tile_counters_show_what_was_planned`).
- **C25** — « − » et « + » sont grisés aux bornes, avec la raison en infobulle : « 5 tuile(s) au moins », « 11 tuile(s) au
  plus » (`tile_counters_stop_at_the_bounds`).
- **C26** — Changer le nombre de cités met à jour « Niveaux : 4, 4, 4 » et, à quatre, retire la case Mégapole ; revenu à trois,
  elle est encore cochée (`city_count_updates_the_city_options`).
- **C27** — Changer de scénario ou de nombre de joueurs garde la forme choisie et les écarts, ramenés aux bornes : +3 campagne
  en Conquête totale à 2 (11) reste 11 à 4, et redevient 11 à 2 (`changing_scenario_keeps_the_board_settings`).
- **C28** — `form_config` donne le scénario réglé ; sans réglage, la configuration est la même qu'aujourd'hui
  (`default_board_settings_leave_the_config_unchanged`).
- **C29** — Récapitulatif, seulement ce qui diffère du scénario : « Conquête totale · 2 joueurs · assaut coopératif · plateau
  ouvert, 3 colonnes · 10 tuile(s) campagne · 3 cité(s) · orientation au hasard », avant les options des cités
  (`recap_tells_the_board_settings`).
- **C30** — « Nouvelle partie… » depuis une partie réglée reprend ces réglages (`new_game_keeps_the_board_settings`).
- **C31** — Le schéma de la forme se calcule depuis `MapShape` : la tuile de départ, les 2 ou 3 tuiles révélées d'avance, puis
  les emplacements permis, et aucun autre (`shape_preview_follows_the_rules`).

### Pendant et après la partie

- **C32** — Infobulle des deux pioches de tuiles, avec l'option et la pioche non vide : « Pioche de tuiles de campagne : 4 »,
  puis « Chaque tuile révélée est tournée au hasard » (`tile_deck_tooltip_tells_the_orientation`).
- **C33** — Infobulle d'un emplacement à explorer, coût, côte et tuiles interdites : ceux de la forme choisie (tests existants,
  avec `Scenario::shape`) ; vérification à l'œil sur chaque forme.
- **C34** — Score inscrit d'une Conquête en solitaire à 3 colonnes, 9 tuiles campagne, 2 royaume, 3 cités, tuiles tournées ; son
  détail dans le tableau des scores montre « Forme du plateau : Plateau ouvert limité à 3 colonnes », « Tuiles : 9 campagne, 2 royaume, 3
  cité(s) » et « Orientation au hasard » (`score_records_the_board_settings`).
- **C35** — Partie sans réglage, ou inscrite avant cette spec : aucune de ces lignes ; un fichier des scores de la v0.7.0 se lit
  sans perte (`score_without_board_settings_shows_nothing`).

### Critères mesurés

Arène, niveau Normal, graines à partir de 442 000, jamais vues.

- **A1** — Aucune partie bloquée ni anomalie sur 60 parties : Conquête en solitaire au plus petit (5, 0, 1, en pyramide, tournée) et
  au plus grand (11, 4, 4, 3 colonnes, tournée), Conquête éclair à 2 (5 colonnes, 4 cités, tournée), 20 chacune.
- **A2** — Sur ces parties, 99 % des décisions sous 0,6 s, la plus longue sous 1,5 s (essai : 0,45 s et 0,62 s).
- **A3** — Expert, Conquête en solitaire à quatre cités, 4 parties : sans anomalie. Son juge a appris sur les plateaux du
  livret : résultat noté sans seuil.

Le but du scénario (cités prises) n'a pas de critère : les ordinateurs ne sont pas réglés pour d'autres plateaux que ceux du
livret, et leur force y est ni mesurée ni promise, comme pour les niveaux de cité de #438.

### Tests existants modifiés

Relevés en lançant toute la suite sur la maquette (24 tests rouges), puis en lisant ce que la maquette ne couvre pas. Aucune
règle testée ne change : seuls changent la place des réglages et les fichiers générés.

- **Une étape de plus** (C19) : `new_game_opens_on_scenario_step`, `step_bar_switches_steps`, `arrows_choose_and_switch_steps`
  (`nouvelle_partie.rs`), `steps_include_players` (`ecran_partage.rs`), `options_step_toggles_dummy` (`joueur_fantome.rs`).
- **Options des cités à l'étape Plateau** (C20) : l'outil `options_client` de `cites_reglables.rs`, et
  `options_offer_a_global_city_level`, qui n'y attend plus la case du fantôme.
- **Bac à sable** (C22) : `sandbox_has_no_dummy_option` attend maintenant la phrase de l'étape Options vide.
- **Événement et usage du hasard nouveaux** : `setup_events_come_in_order` (`scenario_mise_en_place.rs`) et `usages`
  (`generateurs.rs`), qui les énumèrent.
- **Score inscrit** : les tests qui construisent un `ScoreRecord` champ par champ (`scores.rs`, `parties_preparees.rs`,
  `tableau_des_scores.rs`).
- **Fichiers régénérés** : l'empreinte du format (`sauvegarde.yaml`) et toutes les parties préparées (`scripts/parties/*.json`),
  où le scénario porte les nouveaux champs.

## Cas limites et refus

- **L1** — Pioche bloquée en pyramide avec très peu de tuiles (au pire 2 plateaux sur 1000 dans l'essai) : rien de particulier, la
  partie va jusqu'à sa dernière manche.
- **L2** — Onze tuiles campagne dans la pioche : il n'y a plus de tuile de campagne écartée à révéler ensuite, seulement des
  tuiles royaume sans cité, ou rien si les quatre sont prises. Règle et infobulle existantes (`NextTile`).
- **L3** — Quatre cités et cités aléatoires : chaque couleur sert une fois (#438, C6).
- **L4** — Réglages faits, puis Première reconnaissance choisie : la partie ne les porte pas ; en revenant à un autre scénario,
  ils sont encore là.
- **L5** — Bac à sable : ses tuiles campagne sortent par numéro, de 1 au nombre choisi.

## Interactions avec l'existant

| Point | Question | Cas |
|---|---|---|
| Nombre de joueurs | Les écarts s'ajoutent aux tuiles prévues pour ce nombre | C4, C27 |
| Ordinateur | Aucune décision nouvelle ; il lit les cases par `Map::space`, donc tournées | C17, A1 à A3 |
| Retour en arrière | La révélation d'une tuile est déjà un point de non-retour | — |
| Sauvegarde | Champs et événement ajoutés, pas de migration | C16 |
| Tutoriel et explications | Partie imposée, en Première reconnaissance. Le texte des étapes de la nouvelle partie n'y est pas cité | C21 |
| Temps de calcul | Plateau plus grand, plus de buts à estimer | A2 |
| Mégapole (#502) | Nombre de cités ; case couverte par la moitié droite | C8, C15 |
| Un seul reviendra (#439) | Passe avant. Toutes les options s'appliquent. Sa case « Version épique » reste à l'étape Options ; ses tuiles en plus sont celles du scénario, les écarts s'y ajoutent. Épique à 4 : tout est déjà au plus haut, seul « − » est actif | C4, à compléter alors |
| La libération des mines (#440, à valider) | Passe avant. Forme et orientation s'appliquent. Campagne de 5 à 11 : les quatre tuiles à mine restent toujours. Royaume de 0 à 3, celle sans mine restant écartée. Pas de compteur de cités : la sienne est imposée. Le total de mines se compte sur la pioche réglée | à ajouter alors |
| Animation des héros (#523) | Rien en commun : la figurine se dessine sur sa case, quelle que soit la tuile | — |

Non concernés : joueur fantôme, assaut coopératif, combat entre joueurs.

## Information cachée

La forme, les nombres de tuiles et l'option sont publics dès le départ (`PlayerView::scenario`). L'orientation d'une tuile
n'existe nulle part avant sa révélation : elle est tirée à ce moment, pas à la mise en place. Rien n'est donc à cacher, et un
ordinateur ne peut pas la lire (C17). Aucun champ ajouté à la vue.

## Libellés (i18n)

| Clé | fr | en | Paramètres |
|---|---|---|---|
| `new_game.step_board` | Plateau | Map | |
| `new_game.board.none` | Ce scénario se joue sur son propre plateau. | This scenario is played on its own map. | |
| `new_game.options.none` | Pas d'option pour ce scénario. | No option for this scenario. | |
| `new_game.board.shape` | Forme du plateau | Map shape | |
| `new_game.board.wedge` | Plateau en pyramide | Wedge | |
| `new_game.board.open_3` | Plateau ouvert limité à 3 colonnes | Open, 3 columns | |
| `new_game.board.open_4` | Plateau ouvert limité à 4 colonnes | Open, 4 columns | |
| `new_game.board.open_5` | Plateau ouvert | Open, 5 columns | |
| `new_game.board.planned_shape` | {shape} (prévu) | {shape} (default) | « Plateau en pyramide » |
| `new_game.board.wedge_help` | Étroit au départ, puis de plus en plus large. Les tuiles royaume ne vont pas sur la côte. Convient à 2 ou 3 joueurs. | Narrow at first, then wider and wider. Core tiles cannot go on the coast. Suits 2 or 3 players. | |
| `new_game.board.open_3_help` | Trois tuiles ouvertes au départ, puis un couloir de trois colonnes : les joueurs se croisent toute la partie. Convient à 2 ou 3 joueurs. | Three tiles open at the start, then a three-column corridor: players meet all game long. Suits 2 or 3 players. | |
| `new_game.board.open_4_help` | Trois tuiles ouvertes au départ, puis quatre colonnes. Convient à 3 joueurs qui veulent de la place, ou à 4 qui veulent se croiser. | Three tiles open at the start, then four columns. Suits 3 players who want room, or 4 who want to meet. | |
| `new_game.board.open_5_help` | Trois tuiles ouvertes au départ, puis cinq colonnes : le plus vaste. Convient à 4 joueurs. | Three tiles open at the start, then five columns: the widest map. Suits 4 players. | |
| `new_game.board.tiles` | Tuiles | Tiles | |
| `new_game.board.countryside` | Campagne | Countryside | |
| `new_game.board.core` | Royaume | Core | |
| `new_game.board.cities` | Cités | Cities | |
| `new_game.board.planned` | prévu : {count} | default: {count} | « 8 » |
| `new_game.board.at_least` | {count} tuile(s) au moins | At least {count} tile(s) | « 5 » |
| `new_game.board.at_most` | {count} tuile(s) au plus | At most {count} tile(s) | « 11 » |
| `new_game.board.tiles_help` | Plus de tuiles : plus à explorer, et des cités plus loin. Les tuiles royaume comptées ici sont celles sans cité ; chaque cité a sa propre tuile. Le nombre de manches ne change pas. | More tiles mean more to explore, and cities farther away. The core tiles counted here are those without a city; each city has its own tile. The number of rounds does not change. | |
| `new_game.board.rotation` | Orientation au hasard | Random orientation | |
| `new_game.board.rotation_help` | Chaque tuile révélée est tournée au hasard : les mêmes tuiles ne donnent plus les mêmes paysages. | Each revealed tile is turned at random: the same tiles no longer make the same landscapes. | |
| `new_game.board.legend` | Or : départ. Vert : tuiles déjà révélées. Gris : à explorer. | Gold: start. Green: tiles already revealed. Grey: to explore. | |
| `new_game.recap_wedge` | plateau en pyramide | wedge map | |
| `new_game.recap_open` | plateau ouvert, {columns} colonnes | open map, {columns} columns | « 3 » |
| `new_game.recap_countryside` | {count} tuile(s) campagne | {count} countryside tile(s) | « 10 » |
| `new_game.recap_core` | {count} tuile(s) royaume sans cité | {count} core tile(s) without a city | « 1 » |
| `new_game.recap_cities` | {count} cité(s) | {count} city tile(s) | « 3 » |
| `new_game.recap_rotation` | orientation au hasard | random orientation | |
| `menu.tiles.rotation` | Chaque tuile révélée est tournée au hasard | Each revealed tile is turned at random | |
| `scores.shape` | Forme du plateau : {shape} | Map shape: {shape} | « Plateau ouvert limité à 3 colonnes » |
| `scores.tiles` | Tuiles : {countryside} campagne, {core} royaume, {cities} cité(s) | Tiles: {countryside} countryside, {core} core, {cities} city | « 9 », « 2 », « 3 » |
| `scores.rotation` | Orientation au hasard | Random orientation | |

Les noms des formes sont ceux du livret de scénarios français (D4). Formes courtes : le récapitulatif garde « plateau ouvert,
{columns} colonnes ». Si un nom entier ne tient pas dans la liste ou dans le détail d'un score à 1366 × 768, on y écrit « Pyramide »,
« Ouvert », « Ouvert limité à 4 (ou 3) colonnes », et cette spec le note.

Clé réutilisée : `new_game.recap_choice`, dont le « · » sépare les ajouts du récapitulatif.

## Interface

Captures de la maquette (1366 × 768) dans les fichiers du projet, `captures/442/`.

- **Barre d'étapes** : « 4 Plateau », « 5 Options » (C19). Toutes les options dans une seule étape ne tiendraient plus : jusqu'à
  dix avec #439. L'étape est là pour tout scénario, pour que les autres ne changent pas de place (E2, E7). « Commencer » reste
  possible à toute étape : rien n'oblige à y passer (G2).
- **Étape Plateau**, à gauche (formulaire, C20 à C27) :

  ```
  Forme du plateau
  [ Plateau ouvert limité à 3 colonnes ▾ ]
  Tuiles
  Campagne   [−] 10 [+]  prévu : 8
  Royaume    [−]  1 [+]
  Cités      [−]  3 [+]  prévu : 2
  [x] Orientation au hasard

  Niveau des cités   [−]  0  [+]
    Niveaux : 4, 4, 4
  [ ] Cités aléatoires
  [ ] Mégapole
  ```

- **À droite** : le schéma de la forme (C31), son nom et son aide, puis l'aide de chaque option ; la fin défile (E6). Le schéma
  est dessiné par le code : chaque tuile par ses **sept cases, droites comme sur le plateau de jeu** (un seul hexagone par tuile
  serait penché), séparée de ses voisines par un trait plus épais que celui des cases ; tuile de départ en or, tuiles révélées
  d'avance en vert, emplacements permis en gris. Une ligne sous lui nomme ces couleurs, ce que la maquette ne fait pas encore
  (K3, `new_game.board.legend`).
- **Boutons grisés** : la raison en infobulle (C25, B4).
- **Plateau de jeu** : rien de nouveau à dessiner, chaque case l'est déjà séparément (C10, `PlayerView::map`) ; vérification à
  l'œil.
- **Barre de menu** : infobulle des pioches (C32, `PlayerView::scenario`, `menu.tiles.rotation`).
- **Tableau des scores** : les lignes du détail, à côté de celles des cités (C34, `ScoreRecord`, `scores.*`).
- **Fiche du scénario** : inchangée, elle décrit le scénario du livret ; le récapitulatif dit ce qui a été changé (C29).

**Parties préparées** :

| Nom | Départ | À vérifier |
|---|---|---|
| `plateau-oriente` | Conquête en solitaire, 3 colonnes, 9 tuiles campagne, 2 royaume, 3 cités, orientation au hasard, Arythea, jour, début du tour ; figurine à côté d'un emplacement libre, points de mouvement en main | Côte des trois colonnes ; explorer : tuile tournée, jetons sur leurs sites ; infobulle des pioches ; « Cités conquises : 0/3 » ; « Nouvelle partie… » : réglages repris |
| `megapole-orientee` | Bac à sable, Mégapole 9, orientation au hasard, graine choisie pour que la tuile royaume 7 sorte tournée de trois sixièmes ; figurine à côté de l'emplacement libre | Explorer : la moitié droite couvre la forteresse, sans défenseur à elle |

### Raccourcis clavier

← et → passent par l'étape Plateau ; ligne à mettre à jour dans `docs/raccourcis.md`. Pas d'autre touche : compteurs et cases à
la souris, comme ceux des cités.

## Hors périmètre

- Forme dessinée par le joueur, nombre de manches au choix.
- Choisir soi-même l'orientation d'une tuile : le livret ne le permet pas.
- Réglage des ordinateurs pour d'autres plateaux que ceux du livret : #387.
- Tailles prêtes (« petit », « grand ») : écartées au profit des compteurs (D1).

## Questions ouvertes

Aucune.

## Décisions

- **D1** (Mathieu, 2027-01-01) — Réglages **libres** : trois compteurs qui partent des nombres du scénario, pas de tailles prêtes
  (ancienne Q1). Cas : C3 à C5, C24, C25.
- **D2** (Mathieu, 2027-01-01) — Le **nombre de cités** se règle ici, avec les tuiles, et les options des cités (#438, #502)
  rejoignent l'étape « Plateau » (ancienne Q2). Cas : C20, C26.
- **D3** (Mathieu, 2027-01-01) — **Première reconnaissance** n'a pas ces réglages (ancienne Q3). Cas : C21, L4.
- **Schéma de la forme** : chaque tuile dessinée par ses sept cases droites, après la remarque de Mathieu sur les tuiles penchées
  de la première maquette (2027-01-01). Cas : C31.
- **D4** (Mathieu, 2027-01-02) — Noms français du livret de scénarios : « Plateau en pyramide », « Plateau ouvert » (5 colonnes),
  « Plateau ouvert limité à 4 ou 3 colonnes ».
