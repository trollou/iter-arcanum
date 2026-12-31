# #438 — Cités : niveaux réglables, couleurs au hasard

- Statut : à valider
- Issue : #438 (milestone v0.8.0)
- Dépend de : spec 062 (cités, niveaux, défenseurs), 064, #193 et #198 (scénarios à cités), 061 et #192 (étape Options), #307
  (détail du tableau des scores), 038 (un générateur par usage du hasard)
- Livret : MKUE p. 18, *City Levels* ; p. 16, *Random Cities* ; p. 7, 5.g ; p. 19 et 20, *Cities* et *Variants* de chaque scénario
- Crates touchées : arcanum-core, arcanum-persistance (score inscrit, empreinte du format, parties préparées), arcanum-i18n
  (libellés), arcanum-ui
- Maquette : aucune
- Sans objet : Raccourcis clavier (cases et boutons de la nouvelle partie, à la souris comme les autres options), Critères mesurés
- Implémentation en **un fil** si la Mégapole part à part (Q1)

## Objectif

À l'étape Options de la nouvelle partie, le joueur règle le **niveau des cités** d'un seul coup (« +1 », « +2 », « −1 »…), et peut
demander des **cités au hasard** : la couleur d'une cité ne dépend plus de sa tuile, elle est tirée quand la tuile est révélée. Sans toucher à ces options, la
partie est exactement celle d'aujourd'hui.

## Règles

- **Niveau de cité** (MKUE p. 18, *City Levels* ; *Variants* p. 19 et 20) : le scénario donne des niveaux, les joueurs peuvent les
  changer. Un **réglage global** s'ajoute au niveau de **toutes** les cités de la partie (D1). Chaque niveau reste entre 1 et 11, ce que
  montre la figurine : avec +5, les cités 5 et 8 de la Conquête en solitaire passent à 10 et 11. Un réglage négatif est permis aussi
  (*adjust*, p. 19 et 20).
- **Bornes du réglage** : il s'arrête quand toutes les cités sont au niveau 11, ou toutes au niveau 1. Conquête en solitaire (5 et 8) :
  de −7 à +6. Conquête éclair (3) : de −2 à +8.
- **Nombre de cités** : celui du scénario pour ce nombre de joueurs ; il ne se choisit pas ici.
- **Cités au hasard** (MKUE p. 16, *Random Cities*) : à la révélation d'une tuile de cité, une carte de cité est tirée parmi celles
  **pas encore en jeu**, et la cité de cette couleur est posée au centre, quelle que soit la couleur imprimée. Chaque couleur sert donc
  une fois au plus : quatre couleurs pour quatre cités au plus. La couleur imprimée peut sortir.
- **Ce que la couleur change** : tout ce que la spec 062 attache à la cité (défenseurs, bonus de combat, achats, image, nom). Le
  **terrain** de la case reste celui de la tuile ; il ne sert à rien pour le déplacement (coût 2, MKUE p. 7, 3.a, note).
- **Décompte** (MKUE p. 18, *Scoring does not take city level into account*) : inchangé, quels que soient les niveaux et les couleurs.
- **Scénarios concernés** : ceux dont les cités sont ouvertes : Conquête en solitaire, Conquête éclair et totale, Coopération éclair et
  totale, bac à sable. **Première reconnaissance** n'a pas ces options : ses cités sont fermées (MKUE p. 18), leur niveau et leur
  couleur n'y changeraient rien.

## Modèle

Termes du glossaire : Cité, Niveau de la cité, Carte de cité, Défenseur, Révéler. Nouveau terme, ajouté au glossaire par cette PR :
*Random Cities*, **Cités au hasard**.

- **Scénario** : le **réglage des niveaux** (un entier, 0 par défaut) et l'option **cités au hasard** (non par défaut). Les niveaux de la
  partie sont ceux du scénario **pour ce nombre de joueurs**, plus le réglage, ramenés entre 1 et 11 : `Scenario::for_players`, qui
  remplace la liste des coopérations à 3 joueurs, ne doit pas perdre le réglage (C3). `Scenario::cities()` rend les niveaux réglés :
  le reste du jeu, ordinateurs compris, la lit déjà, sans changement.
- **Plateau de jeu** : la case d'une cité au hasard porte la cité **tirée**. Toutes les règles et tout l'écran lisent la cité par le
  contenu de la case (`Map::space`) ou par `CityState::color` : les deux doivent toujours donner la même couleur (C8).
- **Hasard** : un usage nouveau, le tirage de la carte de cité, avec son propre générateur (spec 038). Il ne décale aucun autre tirage :
  à graine égale, tuiles, dés et pioches sont les mêmes avec ou sans l'option (C10).
- **Score inscrit** (`ScoreRecord`) : le réglage des niveaux s'il n'est pas 0, les niveaux obtenus, et l'option cités au hasard (Q2). Absents
  d'une partie d'avant.

## Actions et événements

Aucune action nouvelle.

| Action | Validation | Événements produits |
|---|---|---|
| `Explore` (062, étendue) | inchangée | inchangés ; avec les cités au hasard, `CityPlaced` porte la couleur tirée et les `DefenderPlaced` qui suivent sont ceux de cette couleur |

| Événement | Effet de `apply` | Révèle une information ? | Point de non-retour ? |
|---|---|---|---|
| `CityPlaced { hex, color, level }` (062) | en plus : la case porte la cité de cette couleur | oui (la couleur tirée) | oui (inchangé, avec la tuile) |

Sens d'`apply` changé : `CityPlaced`, sans effet sur une sauvegarde d'avant, où la couleur est toujours celle de la tuile. Pas de
migration ; l'empreinte du format est régénérée (champs ajoutés avec valeur par défaut, usage de générateur ajouté).

## Comportements attendus

### Niveaux (moteur)

- **C1** — Conquête en solitaire, réglage +2 : la première cité révélée est de niveau 7, la seconde de niveau 10, avec les défenseurs de
  `cities.ron` ; réglage +5 : 10 et 11 ; réglage −6 : 1 et 2 (`city_level_adjustment_applies_to_every_city`) — MKUE p. 18.
- **C2** — Sans réglage, chaque scénario garde les siens à 1, 2, 3 et 4 joueurs : 5 puis 8 en solitaire ; 3 en éclair ; 4 en
  totale ; 5, 8 puis 5, 8, 11 en Coopération éclair ; 5, 5, 8 puis 5, 5, 5, 11 en Coopération totale
  (`default_city_levels_are_the_rulebook_ones`) — MKUE p. 19 et 20.
- **C3** — Coopération totale à 3 joueurs, réglage +1 : 6, 6, 6 et 11 (la dernière est déjà au plus haut) ; Conquête éclair à 4,
  réglage +2 : les quatre cités au niveau 5 (`city_level_adjustment_survives_the_player_count`) — MKUE p. 20, *Variants*.
- **C4** — Aucun réglage ne donne un niveau hors de 1 à 11, même très grand, positif ou négatif (`adjusted_levels_stay_between_1_and_11`).

### Cités au hasard (moteur)

- **C5** — Bac à sable, cités au hasard, tuile royaume 6 (cité bleue imprimée) : sur une vingtaine de graines, les quatre couleurs sortent ;
  la cité est toujours au centre de la tuile et ses défenseurs sont ceux de la couleur tirée au niveau 5
  (`random_city_color_is_drawn_when_revealed`) — MKUE p. 16.
- **C6** — Conquête totale à 4 joueurs, cités au hasard : sur une vingtaine de graines, les quatre cités révélées ont quatre couleurs
  différentes (`random_cities_never_repeat_a_color`) — MKUE p. 16.
- **C7** — Sans l'option, chaque tuile donne la cité de sa couleur (test existant `revealed_city_gets_its_defenders`, inchangé).
- **C8** — Tuile de la cité bleue, cité **rouge** tirée : le plateau de jeu et la vue du joueur donnent une cité rouge ; un défenseur à
  attaque physique y est Brutal ; une fois conquise, on y achète un artefact (12 Influence) et pas de sort
  (`random_city_follows_its_drawn_color`) — MKUE p. 16 ; p. 10, *City Assaults* 1.c ; p. 8, 4.e.
- **C9** — La même cité, tirée rouge sur la plaine de la cité bleue : y entrer coûte 2 et le terrain de la case reste la plaine
  (`random_city_keeps_the_tile_terrain`) — MKUE p. 7, 3.a, note.
- **C10** — À graine égale, avec et sans l'option : même pioche de tuiles, mêmes dés de la Source, mêmes offres à la mise en place
  (`random_cities_do_not_shift_other_draws`) — spec 038.

### Nouvelle partie

- **C11** — Étape Options, Conquête en solitaire : une seule ligne « Niveau des cités », réglage 0, et dessous « Niveaux : 5, 8 » ; la case
  « Cités au hasard » décochée ; l'option du fantôme comme aujourd'hui (`options_offer_a_global_city_level`).
- **C12** — Les niveaux montrés suivent le scénario et les joueurs, un par cité : 4, 4, 4, 4 en Conquête totale à 4 ; 5, 8, 11 en Coopération
  éclair à 3 ; 5 au bac à sable. Ni réglage ni case en Première reconnaissance, seul ou à plusieurs
  (`city_options_follow_scenario_and_players`).
- **C13** — « + » deux fois en Conquête en solitaire : « +2 », « Niveaux : 7, 10 ». « − » le ramène à « +1 »
  (`city_level_buttons_show_the_result`).
- **C14** — « + » est grisé quand toutes les cités sont au niveau 11 (+6 en solitaire), « − » quand toutes sont au niveau 1 (−7)
  (`city_level_buttons_stop_at_the_bounds`).
- **C15** — Changer de scénario ou de nombre de joueurs garde le réglage et la case ; un réglage au-delà des nouvelles bornes y est ramené :
  +8 en Conquête éclair devient +6 en Conquête en solitaire (`changing_scenario_keeps_and_bounds_the_adjustment`).
- **C16** — `form_config` donne le scénario avec le réglage et l'option. Au réglage 0, case décochée, la configuration est la même
  qu'aujourd'hui (`default_city_options_leave_the_config_unchanged`).
- **C17** — Récapitulatif : Conquête en solitaire, Arythea, +2, cités au hasard : « Conquête en solitaire · Arythea · niveau des cités +2 ·
  cités au hasard » ; Conquête éclair à 2, −1 : « Conquête éclair · 2 joueurs · assaut coopératif · niveau des cités −1 ». Rien de plus au
  réglage 0 (`recap_tells_city_options`).
- **C18** — « Nouvelle partie… » depuis une partie avec ces options les reprend, comme l'assaut coopératif (`form_of`, spec #274, D2)
  (`new_game_keeps_the_city_options`).

### Pendant et après la partie

- **C19** — Infobulle de « Cités conquises : 0/2 », dans la barre de menu : « Niveaux des cités, dans l'ordre de révélation : 5, 8 »
  (une valeur par cité, même quand le scénario n'en donne qu'une : « 3, 3 » en éclair à 2), plus la ligne « Couleur des cités tirée au
  hasard » avec l'option (`cities_progress_tooltip_lists_levels`).
- **C20** — Conquête en solitaire finie avec le réglage +2 et les cités au hasard : le score inscrit les garde, et son détail dans le tableau des
  scores montre « Niveau des cités +2 : 7, 10 » et « Cités au hasard » (`score_records_city_options`).
- **C21** — Partie sans réglage ni cités au hasard, ou inscrite avant cette spec : ni l'une ni l'autre ligne ; un fichier des scores de la v0.7.0 se
  lit sans perte (`score_without_city_options_shows_nothing`).
- **C22** — Sauvegarder puis charger, option active, avant et après la révélation d'une cité : même état, et la prochaine cité tirée est la
  même (`random_cities_save_round_trip`). Une sauvegarde d'avant se charge avec ses niveaux et sans l'option (témoins existants).
- **C23** — Ordinateur : avec les cités au hasard, la valeur d'explorer et le choix de Normal sont les mêmes quelle que soit la graine de
  la partie, donc la couleur à venir (`exploration_ignores_the_random_city`, sur le modèle d'`exploration_ignores_the_hidden_tile`).

### Tests existants modifiés

- `sandbox_has_no_option` (`arcanum-ui/tests/joueur_fantome.rs`) : le bac à sable a maintenant les options des cités ; le test vérifie
  qu'il n'a pas de fantôme. Le libellé `new_game.options.none` (« Pas d'option pour ce scénario. ») n'a plus d'usage : retiré.
- `usages` (`arcanum-core/tests/generateurs.rs`) : l'usage nouveau s'ajoute à la liste.
- `every_new_game_key_exists_in_french` (`arcanum-ui/tests/nouvelle_partie.rs`) : clés ajoutées.
- Constructions de `ScoreRecord` champ par champ : `arcanum-persistance/tests/scores.rs`, `parties_preparees.rs` et
  `arcanum-ui/tests/tableau_des_scores.rs` gagnent les champs nouveaux, vides.
- Empreinte du format (`arcanum-persistance/tests/format/sauvegarde.yaml`) : régénérée.

## Cas limites et refus

- **L1** — Trop de jetons demandés : le jeu a 10 jetons blancs, et quatre cités de niveau 11 en demandent 13. Quand une pile et sa défausse sont
  vides, le défenseur vient d'une autre pile, choisie au hasard : règle existante (spec 033 ; spec 062, L1). Aucune combinaison
  n'est refusée (`four_level_eleven_cities_all_get_defenders`).
- **L2** — Le réglage n'écarte pas toujours les cités d'autant : près des bornes, elles se rejoignent (+6 en solitaire : 11 et 11). C'est
  voulu ; l'écran montre toujours les niveaux obtenus (C13).
- **L3** — Option « Cités au hasard » cochée, puis Première reconnaissance choisie : la partie ne la porte pas ; en revenant à une
  Conquête, la case est encore cochée. De même pour le réglage (C15).

## Interactions avec l'existant

| Point | Question | Cas |
|---|---|---|
| Nombre de joueurs | Bons niveaux par défaut, réglage gardé ? | C2, C3, C12 |
| Ordinateur | Aucune décision nouvelle. Il lit déjà le niveau et la couleur de chaque cité révélée, et les niveaux à venir (publics). Son réglage a été fait aux niveaux du livret : sa force à d'autres niveaux n'est ni mesurée ni promise | C23 |
| Retour en arrière | La révélation d'une tuile est déjà un point de non-retour | — |
| Sauvegarde | Champs ajoutés, pas de migration | C22 |
| Tutoriel et explications | Le tutoriel se joue en Première reconnaissance, sans ces options | C12 |
| Assaut coopératif | Il lit les défenseurs posés et la cité de la case : rien à changer | C8 |

Non concernés : temps de calcul, combat entre joueurs, joueur fantôme.

## Information cachée

Le réglage, les niveaux et l'option sont publics dès le départ (`PlayerView::scenario`). La couleur d'une cité au hasard n'existe nulle part avant la
révélation : elle est tirée à ce moment, pas à la mise en place. Rien n'est donc à cacher dans la vue, et un ordinateur ne peut pas la
lire (C23). Champs de la vue ajoutés : aucun.

## Libellés (i18n)

| Clé | fr | en | Paramètres |
|---|---|---|---|
| `new_game.options.city_level` | Niveau des cités | City level | |
| `new_game.options.city_level_result` | Niveaux : {levels} | Levels: {levels} | « 7, 10 » |
| `new_game.options.city_level_help` | S'ajoute au niveau de toutes les cités du scénario, entre 1 et 11 : plus le niveau est haut, plus les défenseurs sont redoutables. Le score n'en tient pas compte. | Added to the level of every city in the scenario, between 1 and 11: the higher the level, the tougher the defenders. Scoring does not take it into account. | |
| `new_game.options.random_cities` | Cités au hasard | Random cities | |
| `new_game.options.random_cities_help` | La couleur de chaque cité est tirée quand sa tuile est révélée, au lieu d'être celle de la tuile. Ses défenseurs, leur bonus et ce qu'on y achète suivent la couleur tirée. | Each city's color is drawn when its tile is revealed, instead of being the one on the tile. Its defenders, their bonus and what you can buy there follow the drawn color. | |
| `new_game.recap_city_level` | niveau des cités {change} | city level {change} | « +2 », « −1 » |
| `new_game.recap_random_cities` | cités au hasard | random cities | |
| `scenario.city_levels` | Niveaux des cités, dans l'ordre de révélation : {levels} | City levels, in reveal order: {levels} | « 5, 8 » |
| `scenario.random_cities` | Couleur des cités tirée au hasard | City colors drawn at random | |
| `scores.city_level` | Niveau des cités {change} : {levels} | City level {change}: {levels} | « +2 » ; « 7, 10 » |
| `scores.random_cities` | Cités au hasard | Random cities | |

Clé réutilisée : `new_game.recap_choice` (« {scenario} · {hero} »), dont le « · » sépare déjà les ajouts du récapitulatif. « + » et
« − » sont dessinés par egui comme les autres boutons ; le signe moins est à voir s'afficher (vérification à l'œil), sinon un tiret.

## Interface

- **Étape Options** (formulaire, pas de vue), sous les options existantes (C11 à C15) :

  ```
  Niveau des cités       [−]  +2  [+]
    Niveaux : 7, 10
  [ ] Cités au hasard
  ```

  À droite, l'aide de chaque option, comme celle de l'assaut coopératif. Le tout doit tenir en 1366 × 768 avec le fantôme ou les deux
  cases à plusieurs : vérification à l'œil.
- **Fiche du scénario** : inchangée, elle décrit le scénario du livret ; le récapitulatif en bas de l'écran dit ce qui a été changé (C17).
- **Barre de menu** : infobulle sur « Cités conquises » (C19, `PlayerView::scenario` et `PlayerView::conquest`).
- **Plateau de jeu** : image, nom et infobulle de la cité tirée, sans changement de code attendu (C8, `PlayerView::map` et
  `PlayerView::cities`) ; vérification à l'œil.
- **Tableau des scores** : les deux lignes sous le tableau du détail, comme celle du joueur fantôme (C20, `ScoreRecord`).

**Parties préparées** :

| Nom | Départ | À vérifier |
|---|---|---|
| `cites-au-hasard` | Conquête en solitaire, réglage +2 (niveaux 7 et 10), cités au hasard, Arythea, jour, début du tour ; figurine à côté de l'emplacement libre, tuile royaume 6 (cité bleue) sur la pioche, graine choisie pour qu'une autre couleur sorte | Infobulle de « Cités conquises » ; explorer : image, nom, défenseurs et bonus de la couleur tirée, niveau 7. « Nouvelle partie… » : les options reprises à l'étape Options |

Le tableau des scores se vérifie avec les parties de démonstration existantes, dont une Conquête gagne ces deux lignes.

## Hors périmètre

- **Mégapole** (MKUE p. 18, *Megapolis*) : issue à part (Q1).
- Un niveau différent choisi pour chaque cité (D1).
- Nombre de cités et de tuiles au choix : #442 (variante Plateau).
- Réglage des ordinateurs à d'autres niveaux que ceux du livret : #387 vise les scénarios du livret.
- Classer ou filtrer le tableau des scores selon le niveau des cités.

## Questions ouvertes

- **Q1 — La Mégapole à part ?** Proposition : oui, une issue `Feature` à elle, dans la v0.8.0, juste après #438 (Rank 15). Une cité sur deux
  cases touche presque tout ce qui lit une cité : révélation, déplacement d'une moitié à l'autre, assaut depuis les deux cases,
  deux bonus en même temps, assaut coopératif, achats des deux cartes, limite de main, dessin sur le plateau, estimation des
  ordinateurs. Les deux options de cette spec se codent en un fil ; avec la Mégapole, il en faudrait trois ou quatre.
- **Q2 — Le tableau des scores garde-t-il ces réglages ?** Proposition : oui, dans le détail d'une partie, seulement quand ils diffèrent du
  livret. Le décompte ne change pas avec le niveau : sans cette ligne, une victoire contre des cités très affaiblies se confond avec une
  vraie. Les colonnes du tableau ne changent pas.

## Décisions

- **D1** (Mathieu, 2026-12-31) — Un réglage global des niveaux (« +1 », « +2 »), pas un niveau par cité : plus simple à l'écran. Cas : C1, C3,
  C4, C11 à C17, C20.
