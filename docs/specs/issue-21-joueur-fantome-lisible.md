# #21 — Joueur fantôme lisible

- Statut : validée (Mathieu, 2026-12-02)
- Issue : #21 (milestone v0.2.0)
- Dépend de : spec 061 (joueur fantôme), spec 073 (fenêtre de la défausse), spec #5 (préférence « Animations »), spec 081
  et spec #17 (sons)
- Livret : MKUE p. 15, *Dummy Player*
- Crates touchées : arcanum-ui, arcanum-audio, arcanum-persistance (partie préparée)

## Objectif

Le joueur voit d'un coup d'œil où en est le fantôme dans sa manche : son deck et sa défausse deviennent deux barres d'une case
par carte, la défausse aux couleurs des cartes. Quand le fantôme joue, ses cartes passent une à une du deck à la défausse avec
un son de carte qui glisse, et celles de son dernier tour restent encadrées : les 3 cartes normales d'une couleur, celles en
plus (gagnées par ses cristaux) en rouge.

Maquette : `/mnt/project-files/ihm/021/i21-maquette.png` (fichiers du projet ; script `maquette.py`), sur la capture
`captures/i21-avant.png` de l'écran actuel.

## Règles

- **Tour du fantôme** (MKUE p. 15, *Dummy Player*, son tour) : inchangé (spec 061). La spec ne fait que le montrer : les 3
  premières cartes retournées, puis, si la 3e est d'une couleur dont il a des cristaux, autant de cartes en plus.
- **Défausse, information ouverte** (Compendium, *Miscellaneous* S2 ; spec 061, C31) : ses cartes et leur couleur peuvent être
  montrées. L'ordre du deck reste caché : les cases du deck sont des dos de carte, toutes pareilles.
- Aucune règle nouvelle, aucun changement du moteur ni des événements.

## Modèle

Termes du glossaire : Joueur fantôme (`DummyPlayer`), Tour du fantôme (`Event::DummyTurnPlayed`), Retourner (des cartes du
deck du fantôme, `DummyTurnPlayed::cards`), deck, défausse. Aucun terme nouveau.

Rien de nouveau dans l'état ni dans la vue : `PlayerView::dummy` (`DummyView`, spec 061) a déjà tout ce qu'il faut :
`deck_size`, `discard` (de la plus ancienne à la plus récente ; le moteur ajoute les cartes retournées à la fin,
`engine/apply/dummy.rs`), `last_turn` (les cartes du dernier tour, qui sont donc les dernières de `discard`).

Côté client seulement :

- **Tour du fantôme relevé par la session** : comme la disparition des ennemis de la spec #5 (`DepartureTracker`), la session
  relève le dernier `DummyTurnPlayed` apparu dans le journal, avec un numéro qui change à chaque tour du fantôme et le nombre
  de cartes retournées. Un retour en arrière, un chargement ou une nouvelle partie l'oublient.
- **Retournement en cours** : pendant `n × INTERVALLE` après ce relevé, l'écran montre les cartes passées une à une ; la carte
  k (de 1 à n) passe à `(k − 1) × INTERVALLE`. `INTERVALLE` vaut 250 ms (multiplié par `ARCANUM_ANIMATION_SCALE`, issue
  #50), à ajuster à l'œil sans nouvelle validation.

## Actions et événements

Aucune action ni aucun événement nouveaux.

## Comportements attendus

Exemple commun : le décor des tests `crates/arcanum-ui/tests/joueur_fantome.rs` (`dummy_played_first`) : fantôme Goldyx,
cristaux bleu, vert, vert ; il joue en premier et retourne Rage (rouge), Célérité (blanc), Marche (vert, 3e carte), puis 2 de
plus pour ses 2 cristaux verts : Endurance (bleu), Promesse (blanc) (`basic_actions.ron`). Deck 11, défausse 5.

### Barres du deck et de la défausse

- **C1** — Section du fantôme, exemple commun : la ligne du deck dit « Deck (11) » et compte 11 cases, toutes des dos de
  carte ; la ligne de la défausse dit « Défausse (5) » et compte 5 cases, dans l'ordre de la défausse, chacune de la couleur
  de sa carte : rouge, blanc, vert, bleu, blanc (`dummy_piles_show_one_cell_per_card`) — spec 061, C31 ;
  `DummyView::deck_size`, `DummyView::discard`.
- **C2** — Même exemple : les 5 cases sont celles du dernier tour ; les 3 premières marquées « tour », les 2 dernières
  « en plus » (`last_turn_cells_mark_extra_cards`) — MKUE p. 15 ; `DummyView::last_turn`.
- **C3** — Exemple commun, puis le fantôme rejoue (tour posé : `DummyTurnPlayed` de Concentration, Détermination, Menace, 3
  cartes sans « en plus ») : la défausse a 8 cases ; les 5 premières ne sont plus marquées, les 3 dernières sont « tour »
  (`only_last_turn_cells_are_marked`).
- **C4** — Avant son premier tour (Lève-tôt prise, comme le test existant `dummy_panel_before_its_first_turn`) : « Deck (16) »
  et 16 cases, « Défausse (0) » sans case, aucune case marquée, pas de commande sur la défausse
  (`dummy_piles_before_its_first_turn`).
- **C5** — Après la nouvelle manche (`DummyDeckShuffled`, spec 061 C24) : 17 cases au deck, aucune à la défausse, aucune case
  marquée (`dummy_piles_after_reshuffle`).
- **C6** — Chaque case de la défausse a pour infobulle le nom de sa carte et la ligne `dummy.discard_hint` ; entre les
  deux, pour les cartes du dernier tour quand il en a retourné plus de 3, « vert : 2 carte(s) de plus »
  (`dummy.extra_cards`, issue #464, Mathieu, 2026-12-30 ; `last_turn_cells_tell_the_extra_cards`) ; un clic sur la
  barre de la défausse (n'importe où) donne `Command::OpenDummyDiscard`, qui ouvre la fenêtre de la défausse comme aujourd'hui
  (spec 061, C38, test `dummy_discard_window_lists_cards`) (`discard_cells_name_their_card`) — Q2.

### Retournement animé

- **C7** — Exemple commun, juste après le relevé du tour (0 ms) : la première carte (Rage) est passée, « Deck (15) » et 15
  cases, « Défausse (1) » et 1 case ; à 500 ms, 3 cartes passées (« Deck (13) », « Défausse (3) ») ; à 1 000 ms et après, l'état
  final de C1 (`dummy_flip_moves_one_card_per_interval`). Les cartes en plus de l'infobulle suivent : seules les cartes passées y sont
  comptées (issue #464).
- **C8** — Le relevé de la session : après le tour du fantôme, la session donne son numéro et 5 cartes ; un autre tour du
  fantôme change le numéro (`session_reports_each_dummy_turn`).
- **C9** — Après un retour en arrière, un chargement ou une nouvelle partie, aucun retournement en cours : la section montre
  l'état final aussitôt (`dummy_flip_is_dropped_on_load`), comme la disparition (spec #5, C7, `departure_is_dropped_on_undo`).
- **C10** — Préférence « Animations » décochée (spec #5) : l'état final aussitôt, sans étape (`no_dummy_flip_when_disabled`).
- **C11** — Pendant un retournement, l'écran demande une image suivante (au plus 30 par seconde) ; plus après
  (`dummy_flip_requests_repaints_until_done`, comme `departure_requests_repaints_until_done`).
- **C12** — Fantôme qui annonce la fin de la manche (`DummyAnnouncedEndOfRound`, deck vide) : aucun retournement, aucun son de
  carte (`announcement_flips_nothing`).

### Son

- **C13** — Le directeur audio reçoit `DummyTurnPlayed` de 5 cartes : 5 effets `Cue::CardSlide`, espacés de `INTERVALLE`
  (0, 250, 500, 750, 1 000 ms), comme les pas d'un trajet (spec 081) (`dummy_turn_slides_one_card_each`). Le son reste quand
  les animations sont décochées : il dit à lui seul combien de cartes le fantôme a retournées.
- **C14** — Les variantes `effects/card_slide_1.ogg` à `card_slide_4.ogg` alternent (spec 081, C16) et chacune a sa ligne
  dans `assets/sounds/LICENSES.md` (test existant de la spec 081) ; niveau des effets vers −16 LUFS (spec #17). Source :
  *Casino Audio* de Kenney (`card-slide-1.ogg` à `card-slide-8.ogg`), CC0, sur OpenGameArt
  (`https://opengameart.org/content/54-casino-sound-effects-cards-dice-chips`, archive vérifiée le 2026-12-02) ; choix des 4
  variantes à l'écoute par Mathieu.
- **C15** — Fin du tour du joueur suivie du tour du fantôme : le son de fin du tour (`TurnEnd`) et les glissements dans la même
  image ; le plafond de 4 effets différents par image (spec 081, C15) compte `CardSlide` pour un
  (`turn_end_and_card_slides_together`).

## Cas limites et refus

- **L1** — Beaucoup de cartes (Conquête en solitaire, manche 6 : 16 + 5 actions avancées = 21, spec 064 ; ou plus dans un
  scénario futur) : les barres ne débordent jamais à droite du panneau. Les cases gardent leur taille et **se superposent**,
  chacune posée sur la précédente, la plus récente au-dessus, comme des cartes en éventail ; le pas entre deux cases diminue
  juste assez pour tenir, et chaque case garde une bande visible d'au moins 3 points (son infobulle se déclenche sur cette
  bande). Même pas pour les deux barres, calculé sur deck + défausse, pour qu'elles restent alignées
  (`dummy_pile_cells_fit_panel_width`, sur la fonction qui place les cases ; vu à l'œil avec `conquete-echouee`) — retour de
  Mathieu du 2026-12-02.
- **L2** — Dernière carte retournée alors qu'il en faudrait plus (spec 061, L1) : seules les cartes retournées sont marquées ;
  rien de plus.
- **L3** — Tour du fantôme pendant qu'une fenêtre est ouverte (fenêtre du niveau pair à la fin du tour) : le retournement se
  joue dans le panneau derrière, sans attendre.
- **L4** — Fenêtre de la défausse ouverte pendant le retournement : elle montre la défausse finale (elle lit la vue, pas
  l'animation).

## Information cachée

Rien de nouveau : l'écran lit `PlayerView::dummy` (spec 061). Les cases du deck ne montrent ni carte ni couleur : seulement leur
nombre. Le relevé du tour vient du journal filtré du joueur, où `DummyTurnPlayed` est déjà visible.

## Libellés (i18n)

Clés nouvelles (fr / en), sans caractère hors des polices (parenthèses seulement) :

| Clé | fr | en |
|---|---|---|
| `dummy.deck_pile` | Deck ({count}) | Deck ({count}) |
| `dummy.discard_pile` | Défausse ({count}) | Discard ({count}) |
| `dummy.discard_hint` | Cliquer pour voir sa défausse. | Click to see their discard pile. |
| `dummy.deck_hint` | Cartes face cachée : leur ordre reste secret. | Face-down cards: their order stays secret. |

Clés retirées : `dummy.deck` (« Deck : {count} carte(s) ») et `dummy.discard` (« Défausse : {count} carte(s) »), relues dans
`assets/i18n/fr.json` de `main` ; seule `screen/dummy.rs` les lit.

Clés réutilisées, relues dans `fr.json` : le nom de chaque carte (infobulle des cases, comme la fenêtre de la défausse) ;
`dummy.discard_title` (« Défausse du joueur fantôme »), `dummy.last_turn`, `dummy.last_turn_extra`,
`dummy.last_turn_none`, inchangées (ces trois dernières retirées par l'issue #464, remplacées par `dummy.extra_cards`).

## Interface

Section « Joueur fantôme » du panneau de droite (maquette, colonne B) :

- **Ligne du deck** : `dummy.deck_pile`, puis une case par carte, en dos de carte (brun), infobulle `dummy.deck_hint` (C1, C4,
  C5 ; `DummyView::deck_size`).
- **Ligne de la défausse** : `dummy.discard_pile`, puis une case par carte, de la couleur de sa carte (`card_color`,
  `app/widgets.rs`, comme les cartes), la plus récente à droite, dans un cadre cliquable ; infobulle par case (C1, C6 ; `DummyView::discard`). Le bouton
  « Défausse : n carte(s) » disparaît.
- **Dernier tour encadré** : les 3 premières cases du dernier tour cerclées de blanc, celles en plus de rouge (C2, C3 ;
  `DummyView::last_turn`). Le cadre reste jusqu'au tour suivant du fantôme ou au mélange de la nouvelle manche.
- **Alignement** : les cases des deux barres commencent au même endroit, font 11 points de large avec 3 points d'écart, et se
  superposent quand deck + défausse ne tiennent pas dans la largeur (L1).
- **Retournement** : une case quitte la droite du deck et apparaît à droite de la défausse toutes les 250 ms, comptes compris
  (C7 à C11) ; un son de carte qui glisse par carte (C13).
- **Inchangé** : portrait, titre, tactique, cristaux, compétences cachées (retirées ensuite, issue #470), ligne « Dernier tour » (retirée ensuite, issue #464), annonce en orange (spec 061,
  C37 et C40).

Parties préparées :

- `fantome-tempo` (nouvelle) : Première reconnaissance, Tovak sur le village, fantôme Goldyx (cristaux vert, vert, bleu),
  manche 1, Lève-tôt prise, début du tour ; le fantôme a déjà joué un tour (Concentration, Détermination, Menace : 3 cases,
  cerclées de blanc). Son deck commence par Rage, Célérité, Marche, Endurance, Promesse (état posé : `DummySetUp::deck`, pour
  que la 3e carte soit verte). Finir le tour : 5 glissements, la défausse passe à 8, les 3 premières cases redeviennent simples,
  Rage, Célérité, Marche cerclées de blanc, Endurance et Promesse de rouge. Survol d'une case : son nom ; clic : la fenêtre.
- `fantome-annonce` (existante) : deck à 2 ; finir le tour retourne 2 cartes ; finir le suivant fait annoncer, sans glissement
  (C12).
- Barres de 21 cartes (L1) : `conquete-echouee` (manche 6, deck du fantôme entièrement retourné).

### Raccourcis clavier

Aucun : la défausse du fantôme reste à la souris, comme aujourd'hui.

## Hors périmètre

- Mise en évidence du fantôme ailleurs que dans son panneau (bandeau, plateau) : non demandée.
- Défausse et deck du joueur en barres : le panneau du joueur garde ses boutons (issue #131 pour la défausse).
- Animation ou son des autres événements du fantôme (cristal gagné, action avancée ajoutée, compétence révélée).

## Tests existants modifiés

Lecteurs de `DummySection::deck` et `DummySection::discard` (retirés ou changés), trouvés par
`grep -rn 'section.deck\|section.discard' crates/` : `dummy_panel_lines` et `dummy_panel_before_its_first_turn`
(`crates/arcanum-ui/tests/joueur_fantome.rs`), qui lisent « Deck : 11 carte(s) » et « Défausse : 5 carte(s) ». La commande
`Command::OpenDummyDiscard` reste. Le test des licences des sons (spec 081, `check_licenses`) exige une ligne par fichier de `assets/sounds/` : 4 lignes de plus.

## Décisions

- **Q1 — Couleurs des cases** (Mathieu, 2026-12-02) : colonne B de la maquette. Défausse aux couleurs des cartes, deck en dos
  de carte, dernier tour cerclé de blanc (3 cartes) puis de rouge (cartes en plus).
- **Q2 — Clic sur la défausse** (Mathieu, 2026-12-02) : toute la barre ouvre la fenêtre de la défausse ; infobulle par case
  avec le nom de la carte.
- **Débordement** (Mathieu, 2026-12-02) : beaucoup de cartes ne débordent pas à droite, les cases se superposent (L1).

## Questions ouvertes

Aucune.
