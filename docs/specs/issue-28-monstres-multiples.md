# #28 — Monstres multiples sur le plateau

- Statut : à valider
- Issue : #28 (milestone v0.2.0)
- Dépend de : spec 043 (défenseurs, brouillard), 062 (cités), 075 (plateau isométrique, éléments debout), #5 (disparition
  des monstres vaincus), #14 (socle de catégorie) ; toutes implémentées
- Livret : MKUE p. 7, 5.g (défenseurs d'une cité) ; p. 10 *Combat Outcomes*, 3.c (monstres restés sur un site)
- Crates touchées : arcanum-ui (plateau, disparition). Rien dans arcanum-core ni dans la vue. Aussi : tests d'arène
  (`crates/arcanum-core/tests/arene/mod.rs`), parties préparées, `docs/verification-manuelle.md`
- Maquette : branche `maquette/28-monstres-multiples` (jamais fusionnée) ; captures `captures/m28-*.png` des fichiers du
  projet

## Objectif

Une cité montre sur le plateau **tous** ses défenseurs, et non plus le seul premier : autant de brouillards, chacun à la
couleur de sa pile, tant qu'ils sont face cachée ; autant de figurines une fois retournés. Le joueur voit d'un coup d'œil
combien d'ennemis l'assaut lui opposera.

## Règles

- **Nombre et couleur publics** (MKUE p. 7, 5.g) : un jeton face cachée par cercle de la figurine de cité, de la couleur du
  cercle. Le dos d'un jeton dit sa couleur ; la vue les donne déjà (`PlayerView::face_down_defenders` : une couleur par
  défenseur, spec 043 et 062). La spec ne fait que les dessiner tous.
- **Défenseurs restants** (spec 062, « Toujours les mêmes » ; Compendium, *Cities* S23) : après un assaut repoussé, les
  défenseurs non vaincus restent face visible (`PlayerView::enemy_tokens`) : on les dessine tous.
- **Sites d'aventure et ruines** (MKUE p. 10, 3.c) : les monstres restés y sont déjà tous dessinés, en paire réduite
  (spec 044, C41 ; spec 045). Inchangé.

Où plusieurs monstres partagent une case, d'après le contenu du jeu :

| Case | Monstres | Dessin aujourd'hui | Après la spec |
|---|---|---|---|
| Cité (`cities.ron`) | 1 à 5 défenseurs (niveaux 1 à 11) | le premier seul | tous, en arc |
| Sombre Terrier, ruines (`ruins.ron`) | 2 au plus | paire réduite | inchangé |
| Forteresse, tour de mage, repaire | 1 | à gauche du site | inchangé |
| Ennemi errant | 1 | sur le symbole imprimé | inchangé |

## Modèle

Aucun terme nouveau. Termes du glossaire : défenseur, brouillard, élément debout, figurine, disparition.

Rien de nouveau dans l'état ni dans la vue. Dans arcanum-ui :

- **Rang des défenseurs** : la place de chaque défenseur d'un site fortifié dépend de sa place parmi les `n` défenseurs de
  la case, dans l'ordre de la vue (celui de `cities.ron`, cercle par cercle). Pour `n = 1`, la place d'aujourd'hui, à gauche
  du site (`DEFENDER`). Pour `n ≥ 2`, un arc devant le site, de gauche à droite, le milieu plus en avant ; figurines à la
  taille du défenseur seul jusqu'à 3, réduites à 4 et 5 pour tenir dans la case. Valeurs de la maquette (unités du plateau
  depuis le centre de la case) : pieds de x = −0,6 à +0,6, y = 0,25 aux bouts et 0,45 au milieu ; taille 0,45 × 0,6, puis
  0,38 × 0,5. L'implémentation peut les ajuster à l'œil.
- **Disparition** (`DepartingEnemy::place` et `of`, spec #5) : un défenseur vaincu s'efface à sa place dans l'arc d'avant
  le combat. Face cachée avant le combat, sa place est celle du premier brouillard de sa couleur qu'aucun autre vaincu du
  même combat n'a déjà pris : deux défenseurs violets vaincus prennent les places 0 et 1, pas deux fois la 0. Les
  brouillards d'une même couleur se ressemblent, l'échange ne se voit pas.

## Actions et événements

Aucune action ni événement nouveau.

## Comportements attendus

Exemples pris du contenu : cité bleue niveau 5 de l'arène (`City::default()`, `blue_defenders()` : Mages de glace
`IceMages` et Mages de feu `FireMages`, violets ; Glaceurs `Freezers`, blanc) en (4, −5) ; cité bleue niveau 10
(`cities.ron` : gris, violet, violet, blanc, blanc), défendue par Gardes `Guardsmen`, Mages de glace, Mages de feu,
Glaceurs, Canonniers `Gunners` ; forteresse de l'arène gardée par les Gardes (`Fortified::default()`).

Tests du plateau dans `crates/arcanum-ui/tests/cites.rs`, sauf mention.

### Plateau

- **C1** — Cité bleue niveau 5, défenseurs face cachée : trois éléments `Defender` sur la cité, tous `FOG_IMAGE`, teints et
  soclés violet, violet, blanc dans cet ordre, pieds de gauche à droite (`every_face_down_city_defender_stands_in_fog`) —
  MKUE p. 7, 5.g.
- **C2** — Même cité, défenseurs retournés (`face_up: true`) : trois `Defender`, images des Mages de glace, des Mages de feu
  et des Glaceurs, de gauche à droite, sans teinte, chacun le socle de sa pile
  (`every_revealed_city_defender_stands`).
- **C3** — Cité à cinq défenseurs face cachée (niveau 10) : cinq `Defender`, tous les pieds dans la case de la cité, plus
  petits que ceux de C1 (`five_city_defenders_fit_on_their_hex`). La cité rejoint aussi la liste de
  `screens_with_standing_elements` du test `standing_elements_stand_on_their_hex` (spec 075, C15,
  `plateau_isometrique.rs`).
- **C4** — Cité où il ne reste que les Glaceurs, face visible, après un assaut repoussé (état posé : un seul défenseur
  `Freezers`, `face_up: true`) : un seul `Defender`, à la place du défenseur seul, celle de la forteresse
  (`single_city_defender_stands_left_of_the_site`).
- **C5** — Comme aujourd'hui, la forteresse garde son unique défenseur à gauche du site, brouillard gris face cachée,
  figurine des Gardes retournée (spec 075, C18, `site_enemies_stand_or_hide_in_fog` ; spec #14, C11,
  `defenders_have_a_category_base`, inchangés, `plateau_isometrique.rs`).
- **C6** — Comme aujourd'hui, le Sombre Terrier montre ses deux monstres en paire réduite (spec 044, C41,
  `site_enemies_stand_or_hide_in_fog`) ; une cité conquise n'a plus de défenseur et porte le drapeau (spec 062, C37,
  `conquered_city_shows_a_flag`).

### Disparition

- **C7** — Plateau d'avant le combat : cité bleue niveau 5, défenseurs retournés ; les Glaceurs vaincus : la disparition les
  place 2 sur 3 (test unitaire de `departure.rs`, `revealed_city_defender_departs_from_its_place`).
- **C8** — Même cité, défenseurs face cachée avant le combat ; les Mages de glace et les Mages de feu vaincus : places 0 et
  1 sur 3 ; les Glaceurs seuls : place 2 sur 3 (test unitaire de `departure.rs`,
  `face_down_city_defenders_depart_from_their_fog`). Aujourd'hui tous prendraient la place 0 sur 1.
- **C9** — Le plateau dessine un défenseur de cité qui disparaît (place 2 sur 3) là où C2 dessinait le troisième défenseur,
  au premier instant de l'effacement (`departing_city_defender_starts_where_it_stood`, `disparition.rs`).
- **C10** — Comme aujourd'hui, le défenseur unique d'une forteresse disparaît à sa place, place 0 sur 1 (spec #5, C3,
  `defeated_defender_departs`, `disparition.rs`).

## Cas limites et refus

- **L1** — Défenseurs face cachée et retournés ne coexistent pas sur une case : la vue les retourne tous ensemble
  (`GameState::face_down` est par case, spec 043). Rien à prévoir pour un mélange.
- **L2** — Aucune figurine du héros ne partage la case avec les défenseurs : on n'entre dans une cité que par l'assaut, et
  la retraite ramène sur la case de départ (spec 062). Le drapeau, à gauche du site, n'apparaît qu'une fois la cité
  conquise, sans défenseur.
- **L3** — Sous `OVERLAY_MIN_ZOOM`, rien n'est dessiné, comme aujourd'hui.

## Information cachée

Rien de nouveau : la vue donne déjà le nombre et la couleur des défenseurs face cachée (`PlayerView::face_down_defenders`)
et les jetons retournés (`PlayerView::enemy_tokens`). L'écran ne montre d'un défenseur face cachée que sa couleur.

## Libellés (i18n)

Aucun. L'infobulle de la cité liste déjà tous les défenseurs (spec 062, C37, `city_tooltip_lines`) : inchangée.

## Interface

- **Défenseurs de cité** en arc devant le site, un brouillard par défenseur face cachée, une figurine par défenseur
  retourné (C1 à C4, `PlayerView::face_down_defenders`, `PlayerView::enemy_tokens`). Placement et tailles exacts :
  vérification à l'œil.
- **Disparition** d'un défenseur de cité à sa place dans l'arc (C7 à C9).

**Parties préparées** :

- `cite-bleue` (existante) : trois brouillards devant la cité bleue ; avancer sur la colline (3, −4) les retourne en trois
  figurines ; assaut, vaincre un défenseur, finir le combat : il s'efface à sa place, les deux autres restent.
- `cite-blanche` (existante) : trois figurines retournées (Gardiens, deux Canonniers).
- `cite-cinq-defenseurs` (nouvelle) : comme `cite-bleue`, de jour, cité bleue niveau 10 et ses cinq défenseurs face
  cachée (Gardes, Mages de glace, Mages de feu, Glaceurs, Canonniers), figurine sur le village (2, −3) à deux pas. Cinq
  brouillards ; avancer sur la colline (3, −4) les retourne en cinq figurines réduites. Le décor `City` de l'arène reçoit un
  champ `level` (5 par défaut) pour que l'infobulle dise « niveau 10 ».

### Raccourcis clavier

Aucun.

## Hors périmètre

- L'infobulle de la cité et l'écran de combat : inchangés.
- Plus de deux monstres sur un site d'aventure ou une ruine : aucun cas dans le jeu de base.
- Les extensions (Volkare, cités d'autres scénarios) : hors périmètre du projet.

## Questions ouvertes

- **Q1** — Disposition des défenseurs d'une cité. Proposé : **arc devant le site**, de gauche à droite, comme sur la
  maquette (captures `m28-cite-blanche-zoom.png`, `m28-maquette-28-cinq-caches-zoom.png`,
  `m28-maquette-28-cinq-retournes-zoom.png`). Autres possibles : un rang droit au pied du site ; la moitié de chaque côté
  du site.
- **Q2** — Le jeton de coût de l'assaut (rond « ✗ 2 », en bas à droite de la case) couvre en partie les défenseurs de
  droite quand la case est atteignable (maquette). Proposé : **le laisser tel quel** (il est petit et disparaît hors de
  portée ; l'infobulle nomme tous les défenseurs). Autre : décaler le jeton ou l'arc sur une cité.
- **Q3** — Partie préparée `cite-cinq-defenseurs` : proposé **oui**, seul moyen de voir cinq défenseurs sans jouer jusqu'à
  une cité de niveau 10.
