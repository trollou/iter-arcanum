# #502 — Mégapole : deux cités voisines qui n'en font qu'une

- Statut : implémentée (validée par Mathieu le 2027-01-01)
- Issue : #502 (milestone v0.8.0), détachée de #438 (spec #438, D2)
- Dépend de : spec #438, fusionnée (niveaux réglables, tirage d'une carte de cité, ligne « Niveau des cités ») ;
  spec 062 (cités), #28 (défenseurs sur le plateau), #197, #273 et #274 (assaut coopératif), 064, #193 et #198 (scénarios à cités),
  057 (Attaque souterraine, Restauration), #402 et #303 (assaut estimé par l'ordinateur)
- Livret : MKUE p. 18, *Megapolis* ; p. 19 et 20, *Variants* ; p. 7, 5.f et 5.g ; p. 10, *City Assaults* ; p. 13, *Cooperative City
  Assault*. Compendium, *Cities* S19
- Crates touchées : arcanum-core, arcanum-players (estimation, arène), arcanum-persistance (score inscrit, empreinte du format, parties
  préparées), arcanum-i18n (libellés), arcanum-ui, arcanum-cli (affichage)
- Maquette : branche `maquette/502-megapole`. À reprendre : les huit images des moitiés, avec `scripts/figurines/sites.py` et le README des
  sites (C40), et la limite des plans d'assaut de l'ordinateur (Critères mesurés, A1). À ne pas reprendre : la variable d'environnement
  `MEGAPOLE=n` de `content.rs`, qui n'a servi qu'à mesurer
- Sans objet : Raccourcis clavier (case et boutons de la nouvelle partie, à la souris comme les autres options)
- Implémentation en **deux fils** : moteur, ordinateurs et persistance, puis libellés, écran et parties préparées

## Objectif

À l'étape Options de la nouvelle partie, le joueur peut faire de la **dernière cité révélée** une **Mégapole** : deux cités voisines
traitées comme une seule, avec les défenseurs et les bonus des deux. Il en choisit le niveau, de 2 à 22. Sans cocher l'option, la partie
est exactement celle de la spec #438.

## Règles

- **Parties concernées** (MKUE p. 18, *This can only be done in scenarios with three or less cities*) : cités ouvertes et trois cités au
  plus. Conquête en solitaire, Conquête éclair et totale à 2 et 3 joueurs, Coopération éclair à 2 et 3, Coopération totale à 2, et le bac
  à sable (sa seule cité). Donc ni les parties à quatre cités (conquêtes à 4, Coopération totale à 3), ni Première reconnaissance.
- **Une seule Mégapole** (D2) : la dernière cité du scénario (*always the last city revealed*). Les autres restent ordinaires.
- **Niveau** (D1) : un réglage à elle, de **2 à 22**. Le livret dit 24, mais chaque moitié est une cité, et les figurines et cartes de cité
  s'arrêtent au niveau 11 : 11 + 11 = 22 (D3). Partage : la moitié arrondie au-dessus à gauche, l'autre à droite (9 = 5 + 4).
- **Révélation** : la **moitié gauche** est la cité de la tuile (ou la couleur tirée, avec les cités aléatoires de #438). La **moitié droite**
  est tirée parmi les cartes de cité pas encore en jeu, moitié gauche comprise, et posée sur la case à l'**est** du centre. Le terrain de cette case ne
  compte plus. L'ennemi errant imprimé non plus : sur la tuile de la cité verte (royaume 5), aucun orque n'y est posé.
- **Garnison** : les défenseurs des deux moitiés, chacun selon sa couleur et son niveau (`cities.ron`), n'en font qu'une.
- **Une grande cité à deux cases.** Tout ce que les specs 062, #28, #197 et #273 disent de « la cité » vaut pour les deux cases à la fois :
  - **à côté** de la Mégapole : à côté de l'une ou de l'autre case (défenseurs retournés, de nuit aussi ; invitation à un assaut
    coopératif ; limite de main) ;
  - **assaut** depuis toute case voisine, contre tous les défenseurs restants, fortifiés, avec les **bonus des deux** couleurs, créatures
    invoquées comprises ; on entre dans la moitié voisine de sa case, au choix si les deux le sont ;
  - **conquise** quand il ne reste aucun défenseur ; un seul Seigneur, compté sur tous les Boucliers des deux moitiés ;
  - **interaction** depuis l'une ou l'autre moitié : les achats des deux couleurs, et le bonus d'Influence de tous ses Boucliers ;
  - **décompte** : une seule cité, dans la progression comme dans le score ; le niveau n'y change rien.
- **Deux cases quand même** : la figurine est dans une moitié précise. Passer de l'une à l'autre coûte **2**, une fois conquise. On ne sort que
  vers une case voisine de sa moitié, et on ne provoque ou ne défie un ennemi errant que depuis une case voisine de lui (règles
  ordinaires, MKUE p. 7).

## Modèle

Termes du glossaire : Mégapole, Cité, Niveau de la cité, Carte de cité, Défenseur, Seigneur de la cité, Cités aléatoires. Nouveau terme, ajouté
au glossaire par cette PR : **moitié** (gauche, droite) d'une Mégapole.

- **Scénario** : le niveau de la Mégapole, absent par défaut. `Scenario::for_players` le garde. Un niveau hors de 2 à 22, des cités fermées ou
  plus de trois cités : configuration refusée (erreur typée, L1).
- **Cité** : une Mégapole est **une** cité de l'état et de la vue, avec une seconde moitié (case, couleur, niveau). Les Boucliers, le
  Seigneur et le compte des cités n'existent qu'une fois. Demander « la cité de cette case » donne la même cité depuis les deux cases.
- **Plateau de jeu** : chaque case porte la cité de sa couleur, par le moyen de #438 pour une cité aléatoire. La case de droite est donc
  accessible (coût 2) même là où la tuile imprime un Lac.
- **Défenseurs** : chaque jeton est posé sur la moitié pour laquelle il a été tiré, pour le dessin seulement ; toute règle les prend ensemble.
- **Combat** : un défenseur porte les couleurs des deux moitiés, au lieu d'une.
- **Hasard** : la seconde carte de cité sort du générateur des cartes de cité de #438. Aucun autre usage n'est décalé, mais les piles
  d'ennemis donnent plus de jetons.
- **Score inscrit** (`ScoreRecord`) : le niveau de la Mégapole, absent d'une partie sans elle.

## Actions et événements

Aucune action nouvelle.

| Action | Validation | Événements produits |
|---|---|---|
| `Explore` (#438, étendue) | inchangée | dernière cité d'une partie à Mégapole : pas de jeton errant pour la case à l'est du centre ; `CityPlaced` (moitié gauche), `MegapolisPlaced`, puis un `DefenderPlaced` par défenseur, moitié gauche d'abord ; puis les `EnemyTokenRevealed` si la figurine est à côté (C5) |
| `MoveHero`, `FollowRoute`, Attaque souterraine (062, étendues) | l'une ou l'autre case est une cité à assaillir ; un trajet ne traverse ni l'une ni l'autre avant la conquête | inchangés ; `AssaultStarted` donne la case où l'on est entré |
| `StartCombat`, `EndCombat` (062, étendues) | inchangée | tous les défenseurs des deux cases ; un `CityShieldPlaced` par vaincu, puis **un** `CityConquered`, ou `HeroWithdrew` |
| `ProposeCooperativeAssault` (#197, étendue) | une seule proposition possible pour la Mégapole, avec tous les héros voisins de l'une ou de l'autre case | inchangés ; les parts sont tirées sur toute la garnison |
| `Interact`, `RecruitUnit`, `BuySpell`, `BuyArtifact`, `BuyAdvancedAction`, `BuyAdvancedActionFromDeck`, `AddEliteUnit` (062, étendues) | permis si l'une des deux couleurs le permet | inchangés |

| Événement | Effet de `apply` | Révèle une information ? | Point de non-retour ? |
|---|---|---|---|
| `MegapolisPlaced { city, hex, color, level }` (nouveau) | la cité de la case `city` gagne sa seconde moitié : case, couleur, niveau ; la case `hex` porte la cité de cette couleur | oui (la couleur tirée) | oui (avec la tuile) |

`city`, dans les événements et dans l'assaut coopératif, désigne la moitié gauche. Noms indicatifs. Sauvegardes : champs et événement ajoutés, pas de
migration ; l'empreinte du format est régénérée.

## Comportements attendus

Sauf mention : bac à sable, Arythea, tuile de cité arrangée en tête de pioche et couleur de la moitié droite fixée par le test (tirage arrangé
ou état posé). « Gauche » est le centre de la tuile, « droite » la case à l'est.

### Révélation

- **C1** — Mégapole de niveau 9, tuile royaume 6 (bleue), verte tirée : bleue de niveau 5 au centre, verte de niveau 4 à l'est ; six
  défenseurs face cachée : violet, violet, blanc, puis gris, marron, blanc (`megapolis_is_two_cities_on_one_tile`) — MKUE p. 18.
- **C2** — Partage du niveau : 2 donne 1 + 1 ; 9 donne 5 + 4 ; 22 donne 11 + 11, dix défenseurs (`megapolis_level_is_split_left_first`) —
  MKUE p. 18.
- **C3** — Tuile royaume 5 (verte) : pas d'orque sur la case à l'est ; ceux de la case sud-ouest (Maraudeurs orques) sont posés comme
  d'habitude (`megapolis_covers_the_printed_enemy`) — MKUE p. 18.
- **C4** — Conquête en solitaire, Mégapole 8 : la première cité révélée est ordinaire, de niveau 5 ; la seconde est la Mégapole, 4 + 4. Sur une
  vingtaine de graines, sa moitié droite n'a jamais la couleur d'une cité déjà en jeu, et sort de plusieurs couleurs ; de même avec les
  cités aléatoires (`last_city_becomes_the_megapolis`) — MKUE p. 18.
- **C5** — La figurine explore l'emplacement (1, 1) depuis la case (6, −5) de la tuile (2, 0), de nuit : elle est voisine de la moitié droite
  (5, −5), donc tous les défenseurs, des deux moitiés, sont retournés aussitôt (`megapolis_next_to_the_explorer_is_revealed`) — MKUE p. 18.
- **C6** — Tuile royaume 6 : la case à l'est imprime un Lac ; une fois la Mégapole conquise, y entrer coûte 2, de jour comme de nuit
  (`megapolis_right_half_ignores_its_terrain`) — MKUE p. 18.
- **C7** — Tuile royaume 7 (blanche), dont la case à l'est imprime une forêt : dans cette moitié conquise, Restauration (spec 057) ne donne pas son
  bonus de forêt (`megapolis_right_half_is_no_forest`) — MKUE p. 18.

### Assaut

- **C8** — Un pas sur une case voisine de la seule moitié droite retourne tous les défenseurs, de jour et de nuit
  (`stepping_next_to_either_half_reveals_all`) — MKUE p. 18.
- **C9** — Assaut par la moitié droite : coût 2, Réputation −1 une seule fois ; le combat oppose les défenseurs des **deux** moitiés, tous
  fortifiés, et les ennemis errants provoqués par ce pas (`megapolis_assault_faces_both_garrisons`) — MKUE p. 18 ; p. 10.
- **C10** — Case voisine des deux moitiés : les deux pas sont proposés, et sont tous deux un assaut contre la même garnison
  (`either_half_can_be_entered`) — MKUE p. 18.
- **C11** — Bleue et blanche : les Mages de glace (violet, donc tirés pour la bleue : armure 6, attaque de glace 5) ont une armure de 7 et une
  attaque de 7 ; les Mages d'Altem (blanc) tirés pour la blanche, une attaque de feu glacé de 5 au lieu de 4
  (`megapolis_defenders_have_both_bonuses`) — MKUE p. 18 ; p. 10, *City Assaults* 1.
- **C12** — Rouge et verte, Gargouille (attaque physique 5) : Brutale et Toxique à la fois, 10 dégâts non parée ; la créature qu'invoquent des
  Illusionnistes a aussi les deux bonus (`red_and_green_megapolis_adds_both_abilities`) — MKUE p. 18 ; Compendium, *Cities* S4.
- **C13** — Assaut repoussé : les vaincus laissent leurs Boucliers, la figurine revient sur sa case de départ ; un nouvel assaut par l'autre moitié ne
  combat que les restants (`megapolis_keeps_shields_from_either_side`) — MKUE p. 10, 1.a et 3.d.
- **C14** — Dernier défenseur vaincu : une seule conquête ; la figurine reste dans la moitié où elle est entrée, et les deux cases
  deviennent des cases ordinaires et sécurisées (`megapolis_falls_as_one_city`) — MKUE p. 18.
- **C15** — Attaque souterraine : les deux cases sont des arrivées possibles, pour un assaut contre toute la garnison
  (`underground_attack_reaches_either_half`) — spec 062, C18.

### Assaut coopératif

- **C16** — Coopération éclair à 2, un héros voisin de la seule moitié gauche, l'autre de la seule moitié droite : une seule proposition pour la
  Mégapole, l'autre est invitable ; les parts sont tirées sur toute la garnison (`cooperative_assault_from_both_sides`) — MKUE p. 18 ; p. 13, 2.d et 5.
- **C17** — Chacun entre par la moitié voisine de sa case ; s'il reste des défenseurs, chacun revient à sa case de départ ; sinon, chacun reste dans sa
  moitié (`cooperative_participants_enter_their_own_side`) — MKUE p. 13, 6 et 7.

### Mégapole conquise

- **C18** — D'une moitié à l'autre : 2 points de Mouvement, sans assaut ; un trajet la traverse (`moving_between_halves_costs_two`) — MKUE p. 18.
- **C19** — Un ennemi errant voisin de la seule moitié droite ne se défie pas depuis la gauche ; il se défie depuis la droite
  (`challenge_needs_the_adjacent_half`) — MKUE p. 18.
- **C20** — Bleue et rouge, 4 Boucliers du joueur en tout, figurine à gauche puis, un autre tour, à droite : Influence +4 à chaque fois, sorts
  à 7 Influence et un mana, artefacts à 12 (`megapolis_sells_what_both_cities_sell`) — MKUE p. 18 ; p. 8, 4.e.
- **C21** — Verte et blanche, figurine dans la moitié verte : toutes les unités de l'offre se recrutent, une unité d'élite s'ajoute pour 2, les
  actions avancées s'achètent pour 6 ; les lieux de recrutement montrés de loin (spec #355) donnent la même chose sur les deux cases
  (`white_half_recruits_from_either_space`) — MKUE p. 18 ; p. 8, 4.e.
- **C22** — Fin du tour à côté de la seule moitié droite, Seigneur : limite de main +2, une seule fois même à côté des deux
  (`megapolis_hand_bonus_counts_once`) — MKUE p. 18 ; p. 11, 7.b.
- **C23** — Conquête éclair à 2, trois Boucliers chacun : celui qui a posé le premier est le Seigneur, quelle que soit la moitié des vaincus ;
  7 points pour lui, 4 pour l'autre, une seule fois (`megapolis_has_one_leader_and_scores_once`) — MKUE p. 18 ; p. 19.
- **C24** — Conquête en solitaire : progression « 1/2 » après la première cité, puis « 2/2 » et dernier tour annoncé à la prise de la Mégapole ;
  décompte de deux cités (`megapolis_ends_the_conquest_as_one_city`) — MKUE p. 19.

### Nouvelle partie

- **C25** — Étape Options, Conquête en solitaire : case « Mégapole » décochée, sous « Cités aléatoires ». Cochée : un compteur à 8 et « Niveaux : 5,
  Mégapole 8 » (`options_offer_a_megapolis`).
- **C26** — Tant qu'on ne touche pas au compteur, il suit le niveau de la dernière cité, réglage global compris, 2 au moins : 8 en solitaire, 10 avec
  +2, 3 en Conquête éclair, 11 en Coopération éclair à 3, 5 au bac à sable. Une fois touché, il ne bouge plus tout seul, et le réglage global ne change que les
  autres cités : « Niveaux : 7, Mégapole 9 » (`megapolis_level_follows_the_last_city_until_changed`).
- **C27** — « − » est grisé à 2, « + » à 22 (`megapolis_level_stops_at_the_bounds`).
- **C28** — Pas de case à quatre cités ni en Première reconnaissance ; la partie n'a alors pas de Mégapole. En revenant à trois cités ou moins,
  la case et son niveau sont encore là (`megapolis_needs_three_cities_or_less`) — MKUE p. 18.
- **C29** — Récapitulatif, solitaire, réglage +2, Mégapole 9 : « Conquête en solitaire · Arythea · niveau des cités +2 · Mégapole 9 ». Case décochée :
  la configuration est la même qu'avant cette spec (`recap_tells_the_megapolis`).
- **C30** — « Nouvelle partie… » depuis une partie à Mégapole reprend la case et le niveau (`new_game_keeps_the_megapolis`) — spec #438, C18.

### Pendant et après la partie

- **C31** — Infobulle des deux cases, la même : « Mégapole (Cité bleue + Cité verte), niveau 9 », tous les défenseurs, les bonus des deux, vos Boucliers, le
  Seigneur, les achats des deux et la limite de main (`megapolis_tooltip_is_the_same_on_both_spaces`).
- **C32** — Partout ailleurs où l'écran nomme la cité (assaut coopératif, fait du tour « Mégapole conquise »), il dit « Mégapole », puisqu'il n'y
  en a qu'une (`screen_names_the_megapolis`).
- **C33** — Interaction : les boutons d'achat des deux couleurs, chacun une fois (`megapolis_interaction_shows_both_purchases`).
- **C34** — Infobulle de « Cités conquises » : « Niveaux des cités, dans l'ordre de révélation : 5, Mégapole 8 »
  (`cities_progress_tooltip_tells_the_megapolis`) — spec #438, C19.
- **C35** — Score inscrit d'une partie à Mégapole : ligne « Mégapole de niveau 9 » dans le détail. La ligne « Niveau des cités +2 : 7 » de #438 ne donne
  que les autres cités. Partie sans Mégapole, ou d'avant : pas de ligne (`score_records_the_megapolis`).
- **C36** — Sauvegarder puis charger avant la révélation, entre deux assauts, puis conquise : même état, et la même moitié droite est tirée
  (`megapolis_save_round_trip`).

- **C40** — Chaque moitié a son image, de sa couleur : `megapolis_left_blue` à gauche et `megapolis_right_red` à droite pour une Mégapole bleue et rouge ; une
  cité ordinaire garde la sienne (`each_half_has_its_own_image`).

### Ordinateurs

- **C37** — Un ordinateur voisin de la seule moitié droite estime l'assaut contre toute la garnison avec les deux bonus, et la valeur est la même que
  depuis l'autre moitié, main et ennemis errants égaux ; la Mégapole compte pour une cité à prendre, pas deux (`computer_sees_one_megapolis`).
- **C38** — La valeur d'explorer et le choix de Normal ne dépendent pas de la couleur à venir de la moitié droite
  (`exploration_ignores_the_megapolis_color`) — modèle : `exploration_ignores_the_hidden_tile`.
- **C39** — Jusqu'à cinq défenseurs, les plans d'assaut sont ceux d'aujourd'hui ; au-delà, leur nombre ne dépasse pas celui de cinq défenseurs, et un plan qui en
  vainc un reste proposé quand la main le permet (`large_garrison_keeps_the_plans_bounded`).

### Critères mesurés

Essai de rédaction (31 décembre 2026, Conquête en solitaire, un fil par recherche). Aujourd'hui l'ordinateur compare quatre sorts par défenseur, soit
4 puissance n plans : avec 10 défenseurs au lieu de 5, la décision la plus longue de Normal passe de 0,23 à 3,1 s, et un tour à 12,8 s ; à 8, elle reste à
0,33 s. Difficile ne finit plus deux parties en 170 s, au lieu de 70 s environ. La limite essayée dans la maquette (au-delà de 1 024 plans, les défenseurs les
plus durs sont comptés comme laissés) ramène Normal à 0,29 s sur 6 parties, avec les mêmes statistiques de jeu, et Difficile à 1,5 s, comme sans Mégapole.
Dans ces parties, l'ordinateur n'est jamais entré dans une cité à dix défenseurs. L'outil `oracle`, qui l'y force, met environ deux fois plus de temps à 8
défenseurs qu'à 5 (54 s contre 28 s pour cinq assauts) et dépasse 80 s à 10 : le temps d'une décision en plein combat reste à mesurer (A3).

- **A1** — Conquête en solitaire, Mégapole 22, graines 1 à 20 pour Normal et 1 à 6 pour Difficile : aucune décision de plus de 2 s pour
  Normal, de plus de 5 s pour Difficile (arène, qui gagne l'option `--megapolis <niveau>`).
- **A2** — Même série, Mégapole 8 : aucune anomalie de l'arène (partie bloquée, action illégale, plantage, rejeu différent).

- **A3** — Combat engagé contre dix défenseurs (départ de la partie préparée `megapole-assaut`), joué par Normal puis par Difficile : mêmes seuils
  qu'en A1 pour chaque décision.

**Mesuré** à l'implémentation (fil 1, mode release, 4 cœurs, quatre parties à la fois pour A1 et A2, pire décision) :

| Critère | Normal | Difficile |
|---|---|---|
| A1, Mégapole 22 | 0,59 s (20 parties) | 2,82 s (6 parties) |
| A2, Mégapole 8 | 0,43 s, aucune anomalie | 2,77 s, aucune anomalie |
| A3, combat engagé contre dix défenseurs, trois graines | 0,54 s | 2,76 s |

Hors critères, Coopération éclair à deux Normal, Mégapole 22, 10 parties : 1,15 s. A3 se rejoue avec le test
`fight_against_ten_defenders_is_decided_in_time` (ignoré par défaut). Avant deux corrections de lenteur (voir le plan), A3 donnait 1,70 s et 9,91 s.

La **force** des ordinateurs contre une Mégapole n'est ni mesurée ni promise, comme pour les niveaux réglés de #438.

### Tests existants modifiés

- `usages` (`arcanum-core/tests/generateurs.rs`) : inchangé, le tirage prend l'usage ajouté par #438.
- `cites.rs` (`arcanum-core/tests`), lecture de `CombatEnemy::city` : deux couleurs possibles, même sens pour une cité ordinaire.
- `every_new_game_key_exists_in_french` (`arcanum-ui/tests/nouvelle_partie.rs`) : clés ajoutées.
- Constructions de `ScoreRecord` champ par champ (`arcanum-persistance/tests/scores.rs`, `parties_preparees.rs`,
  `arcanum-ui/tests/tableau_des_scores.rs`) : un champ de plus, vide.
- `every_board_image_exists` (`arcanum-ui/tests/affichage_plateau.rs`) : 90 images au lieu de 82.
- Empreinte du format (`arcanum-persistance/tests/format/sauvegarde.yaml`) : régénérée.
- `scenario_mise_en_place.rs` (`arcanum-core/tests`) : un bras de plus pour `MegapolisPlaced` dans un filtre d'événements.
- `cites_reglables.rs` (`arcanum-core/tests`) : ses aides d'exploration passent dans `arene/mod.rs`, inchangées.
- `a_combat_tells_what_changes_an_enemy` (`arcanum-cli/tests/screen.rs`) : la couleur du bonus devient un `CityColors`, même texte attendu.
- `parties_preparees.rs` (`arcanum-persistance/tests`) : la partie de démonstration à cités aléatoires des scores gagne une Mégapole de niveau 10
  (`scripts/parties/scores/scores-remplis.json` régénéré).
- `megapole.rs` et `assaut_cooperatif.rs` (`arcanum-core/tests`) : leurs décors de Mégapole passent dans `arene/mod.rs` et `cooperatif/mod.rs`, inchangés,
  pour servir aussi aux tests de l'écran.

## Cas limites et refus

- **L1** — Niveau 1 ou 23, scénario à quatre cités ou à cités fermées : partie refusée à la création, avec une erreur typée
  (`megapolis_configuration_is_checked`). L'écran n'y mène jamais (C27, C28).
- **L2** — Une pile de jetons et sa défausse vides (dix jetons blancs dans la boîte) : le défenseur vient d'une autre pile, règle
  existante (spec 033 ; spec #438, L1).
- **L3** — Bornes du réglage global : celles de #438, comme si la dernière cité était ordinaire. Une fois le niveau de la Mégapole choisi à la
  main, un appui peut donc ne rien changer aux niveaux montrés (toujours, au bac à sable).
- **L4** — Moitié droite et bord de la tuile : la case à l'est du centre est toujours sur la même tuile, donc jamais occupée à la révélation.

## Interactions avec l'existant

| Point | Question | Cas |
|---|---|---|
| Nombre de joueurs | Permise selon le nombre de cités, donc de joueurs | C16, C23, C28 |
| Ordinateur | Aucune décision nouvelle ; estimation étendue aux deux moitiés, plans bornés | C37 à C39, A1 à A3 |
| Retour en arrière | Révélation : déjà un point de non-retour ; le reste comme une cité | — |
| Sauvegarde | Champs et événement ajoutés, pas de migration | C36 |
| Tutoriel et explications | Le tutoriel se joue en Première reconnaissance, sans Mégapole | C28 |
| Temps de calcul | Dix défenseurs : 1 023 groupes de cibles possibles au lieu de 31, plans d'assaut bornés | C39, A1, A3 |
| Son | Une seule conquête, donc un seul son | C14 |

Non concernés : combat entre joueurs (interdit dans une cité conquise), joueur fantôme, tactiques.

## Information cachée

Le niveau de la Mégapole est public dès le départ (`PlayerView::scenario`). La couleur de la moitié droite est tirée à la révélation : avant, elle
n'existe nulle part (C38). Vue : la seconde moitié s'ajoute à la cité de `PlayerView::cities` ; aucun autre champ.

## Libellés (i18n)

| Clé | fr | en | Paramètres |
|---|---|---|---|
| `new_game.options.megapolis` | Mégapole | Megapolis | |
| `new_game.options.megapolis_help` | La dernière cité révélée devient une Mégapole : deux cités voisines qui n'en font qu'une, avec les défenseurs et les bonus des deux. Son niveau se partage entre elles. Au score, elle compte pour une seule cité. | The last city revealed becomes a Megapolis: two neighboring cities that act as one, with the defenders and bonuses of both. Its level is split between them. It scores as a single city. | |
| `scenario.megapolis_level` | Mégapole {level} | Megapolis {level} | « 9 » ; dernier élément des listes de niveaux, et récapitulatif |
| `site.megapolis` | Mégapole | Megapolis | |
| `site.megapolis_halves` | Mégapole ({first} + {second}) | Megapolis ({first} + {second}) | `site.city.*` : « Cité bleue », « Cité verte » |
| `scores.megapolis` | Mégapole de niveau {level} | Level {level} Megapolis | « 9 » |

Clés réutilisées : `board.hover.city.level` (« {city}, niveau {level} » → « Mégapole (Cité bleue + Cité verte), niveau 9 » ; « Megapolis (Blue City +
Green City), level 9 ») ; `site.conquered.city` (« {site} conquise » → « Mégapole conquise » ; « Megapolis conquered ») ; `cooperative.propose_city`,
`cooperative.title`, `cooperative.invitation` et `cooperative.panel_title`, avec « Mégapole » pour {city} ; `board.hover.city.bonus_*` et `offer_*`, une
ligne par couleur ; `new_game.options.city_level_result`, `scenario.city_levels` et `scores.city_level` de #438.

## Interface

- **Étape Options** (formulaire, C25 à C28), sous les options de #438 :

  ```
  Niveau des cités       [−]  +2  [+]
    Niveaux : 7, Mégapole 9
  [ ] Cités aléatoires
  [x] Mégapole           [−]  9  [+]
  ```

  À droite, l'aide, comme les autres options. Le compteur n'apparaît que si la case est cochée. Le tout doit tenir en 1366 × 768 : vérification à l'œil.
- **Plateau de jeu** (`PlayerView::map`, `cities`, `enemy_tokens`, `face_down_defenders`) : une image par moitié (C40), huit SVG au cadre plus large que
  celui d'un site (240 × 240, 1,56 rayon, `assets/images/site/README.md`). Les deux se rejoignent sur le bord commun, au milieu d'une grande porte, à tout
  zoom et sans filet entre elles. Sur chaque case, ses propres
  défenseurs, en arc comme aujourd'hui (cinq au plus, spec #28) ; une fois conquise, le drapeau du Seigneur sur les deux. L'infobulle est commune
  (C31). Pendant un assaut coopératif, les cases d'entrée montrées sont celles des moitiés voisines de la figurine. Vérification à l'œil.
- **Combat** (`PlayerView::combat`) : jusqu'à dix ennemis, plus les errants ; leurs cartes doivent rester lisibles et accessibles en 1366 × 768, et les deux
  bonus se lisent sur chaque défenseur (`combat.enemy.city_ability`). Vérification à l'œil.
- **Interaction** (C33, `PlayerView::interaction`), **barre de menu** (C34), **tableau des scores** (C35, `ScoreRecord`).
- **Ligne de commande** (`arcanum-cli`) : la cité affichée avec ses deux cases et ses deux couleurs.

**Parties préparées** :

| Nom | Départ | À vérifier |
|---|---|---|
| `megapole` | Bac à sable, Mégapole 9, Arythea, jour, début du tour ; figurine à côté de l'emplacement libre, tuile royaume 5 (cité verte) sur la pioche | Explorer : les deux moitiés et leur porte commune, six défenseurs, pas d'orque à l'est, infobulle commune ; s'approcher : tous retournés. « Nouvelle partie… » : l'option reprise |
| `megapole-assaut` | Bac à sable, Mégapole rouge et blanche de niveau 22 (cinq défenseurs par moitié), défenseurs retournés, figurine voisine des deux moitiés, de quoi entrer | Choisir sa moitié ; écran de combat à dix ennemis, les deux bonus sur chacun |
| `megapole-conquise` | Bac à sable, Mégapole bleue et blanche conquise par le joueur, figurine dans la moitié gauche, de l'Influence et un mana | Achats des deux couleurs, passage d'une moitié à l'autre, drapeaux, limite de main |

Le détail du score se vérifie avec une partie de démonstration existante, qui gagne une Mégapole.

## Hors périmètre

- Deux Mégapoles dans une même partie (D2) ; le jeu en équipes, à qui le livret les destine surtout (MKUE p. 19, *Team Game*).
- Niveaux 23 et 24 (D3).
- Réglage des ordinateurs pour battre une Mégapole : #387 vise les scénarios du livret.

## Questions ouvertes

Aucune.

## Décisions

- **D1** (Mathieu, 2026-12-31) — Un réglage à part pour la Mégapole, de 2 à 22, qui part du niveau de la dernière cité ; le réglage global de #438 garde
  les autres cités. Cas : C2, C25 à C27.
- **D2** (Mathieu, 2026-12-31) — Une seule Mégapole par partie, la dernière cité révélée. Cas : C4.
- **D3** (Mathieu, 2027-01-01, spec validée) — Niveau **22 au plus**. Le livret dit 24, donc 12 + 12, mais aucune carte ni figurine de cité ne va
  au-delà de 11, et ni la FAQ ni le compendium n'en parlent : on n'invente pas de niveau 12. Cas : C2, C27, L1.
- **D4** (Mathieu, 2027-01-01) — Des illustrations dédiées aux Mégapoles, au lieu de deux images de cité côte à côte. Cas : C40.
