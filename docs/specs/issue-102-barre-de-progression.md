# #102 — Barre de progression du héros

- Statut : à valider
- Issue : #102 (Epic #96 Ergonomie, milestone v0.3.0)
- Dépend de : spec 035 (gloire et niveaux), spec 073 (en-tête du joueur, C23), spec #20 (niveau pair)
- Livret : MKUE p. 3 (*Fame and Reputation board*, *Player Area*) ; p. 11 (*End of the Turn* 6.a et 6.b)
- Crates touchées : arcanum-ui, assets/i18n

## Objectif

Sous le portrait du héros, une barre montre la Gloire gagnée depuis le niveau atteint et ce qu'il reste jusqu'au suivant ;
une ligne dit ce que donne le niveau suivant, et l'infobulle de la barre liste les dix niveaux et ce que chacun apporte.
Rien ne change dans le moteur.

Origine : retour d'un joueur sur la v0.1.0 (Epic #96) : la progression du héros et son effet sur les unités qu'il peut
commander se voient peu. Aujourd'hui, l'en-tête montre « Niveau 2 » et « 6 / 8 » à côté de l'icône Gloire (spec 073, C23),
et la ligne « Limite de main 5 · Jetons de commandement 1 » ; ce que le prochain niveau apporte n'est écrit nulle part.

## Maquette

Code de maquette sur la branche `maquette/102-barre-de-progression` (jamais fusionnée) : module
`crates/arcanum-ui/src/screen/maquette.rs` (textes en dur) et `portrait` dans `crates/arcanum-ui/src/app/side_panel.rs`.
Captures dans les fichiers du projet, partie préparée `niveau-3` (Arythea, Gloire 6, niveau 2) :

- `captures/m102-panneau.png` : barre dorée pleine aux trois cinquièmes (6 de Gloire, niveau 2 à 3, niveau 3 à 8), puis
  « Niveau 3 : Armure 3, un jeton de commandement de plus » ;
- `captures/m102-infobulle.png` : au survol de la barre, « Progression du héros » et les niveaux, le niveau actuel en gras ;
- `captures/m102-niveau-3.png` : l'écran entier.

La maquette commence la table au niveau 2 ; la spec ajoute le niveau 1 (C5), pour qu'une ligne soit toujours en gras.

## Règles

- **Piste de gloire** (MKUE p. 3, *Fame and Reputation board* ; seuils de la spec 035, `content/levels.ron`) : le niveau
  est celui de la ligne où se trouve la Gloire. La barre va du seuil de ce niveau au seuil du suivant.
- **Changement de niveau à la fin du tour** (MKUE p. 9, 5.b ; p. 11, 6) : une ligne franchie pendant le tour ne change le
  niveau qu'à la fin du tour (spec 035, `PlayerView::pending_level`). Ce que la barre montre alors : Q1.
- **Ce que donne un niveau** (MKUE p. 11, 6.a et 6.b ; valeurs des jetons de niveau, spec 035) : niveau impair, le jeton
  de niveau suivant (l'armure ou la limite de main monte, lue dans `levels.ron` en comparant au niveau d'avant) et un
  jeton de commandement de plus ; niveau pair, une compétence et une action avancée (spec #20).
- **Au-delà du niveau 10** (Compendium, *Miscellaneous* S8 (9)) : la Gloire continue de compter, le niveau non ; barre
  pleine, pas de niveau suivant.
- Aucune règle nouvelle, aucun changement du moteur ni des événements.

## Modèle

Termes du glossaire : Gloire, Niveau, Piste de gloire, Jeton de niveau, Armure, Limite de main, Jeton de commandement,
Compétence, Action avancée. Le mot de l'issue, « emplacement d'unité », n'est pas repris : le glossaire dit Jeton de
commandement, et le panneau aussi (« Jetons de commandement 1 », « Unités : 0/1 ») (Q4).

Pas de donnée nouvelle dans l'état ni dans la vue. Un nouveau morceau d'écran, **la barre de Gloire** (`FameBar`, dans
`GameScreen`), calculé depuis `PlayerView::fame`, `level` et `pending_level`, et depuis la piste de gloire du contenu
(`GameContent::embedded().fame_track()`, publique et fixe, comme les bandeaux de la spec 035 dans `screen/level.rs`) :

- **niveau de la barre** : `pending_level` s'il y en a un, sinon `level` (Q1) ;
- **niveau en attente** : vrai quand `pending_level` existe ; la barre est alors dessinée pleine en jaune (le niveau acquis à
  la fin du tour), et le remplissage par-dessus, en blanc doré (Q1, Mathieu, 2026-12-03) ;
- **remplissage** : Gloire gagnée depuis le seuil du niveau de la barre, sur l'écart jusqu'au seuil suivant (6 de Gloire au
  niveau 2 : 3 sur 5) ; pleine au niveau 10 ;
- **niveau suivant** : la ligne « Niveau N : … », absente au niveau 10 ;
- **table des niveaux** : dix lignes, celle du niveau actuel (`level`) marquée.

`player_fame` (« 6 / 8 », spec 073 C23) garde sa forme, mais son seuil devient celui du niveau suivant le niveau de la
barre (C3).

## Actions et événements

Aucun.

## Comportements attendus

Tests de l'écran (`crates/arcanum-ui/tests/gloire_et_niveaux.rs`), depuis `arena_at(VILLAGE, …, gloire, niveau)` comme les
tests de la spec 035.

- **C1** — Niveau 2, Gloire 6 : barre remplie à 3 sur 5, `player_fame` « 6 / 8 » (`fame_bar_fills_toward_next_level`) —
  MKUE p. 3, piste de gloire.
- **C2** — Niveau 10, Gloire 104 : barre pleine, pas de ligne du niveau suivant, `player_fame` « 104 » comme aujourd'hui
  (spec 035 C15, test `panel_shows_fame_level_and_stats`) (`fame_bar_full_at_top_level`) — Compendium, *Miscellaneous* S8 (9).
- **C3** — Niveau 4, Gloire 26, une carte jouée (niveau 5 à la fin du tour, comme le test `pending_level_shown_and_used_for_draw_count`) :
  barre du niveau 5, remplie à 2 sur 11 ; `player_fame` « 26 / 35 » au lieu de « 26 / 24 » aujourd'hui ; ligne
  « Niveau 6 : une compétence et une action avancée » ; « Niveau 5 à la fin du tour » (`fame.pending`) inchangé
  ; la barre est marquée « niveau en attente » (`fame_bar_follows_pending_level`) — MKUE p. 9, 5.b ; p. 11, 6. Selon Q1.
  Sans ligne franchie (C1), elle ne l'est pas.
- **C4** — Ligne du niveau suivant (`next_level_line_says_what_it_brings`) — MKUE p. 11, 6.a et 6.b :
  - niveau 1 : « Niveau 2 : une compétence et une action avancée » ;
  - niveau 2 : « Niveau 3 : armure 3, un jeton de commandement de plus » ;
  - niveau 4 : « Niveau 5 : limite de main 6, un jeton de commandement de plus ».
- **C5** — Table des niveaux, au niveau 3 : dix lignes, de « Niveau 1 (0 Gloire) : armure 2, limite de main 5, un jeton de
  commandement » à « Niveau 10 (99 Gloire) : une compétence et une action avancée », dont « Niveau 3 (8 Gloire) : armure 3,
  un jeton de commandement de plus » et « Niveau 9 (80 Gloire) : limite de main 7, un jeton de commandement de plus » ;
  seule la ligne du niveau 3 est marquée (`level_table_lists_ten_levels_and_marks_current`) — MKUE p. 3 ; p. 11, 6.
- **C6** — En anglais, niveau 2 : « Level 3: armor 3, one more Command token » (`next_level_line_in_english`).

Tests existants : aucun ne change. Lecteurs de `player_fame` cherchés (`grep -rn 'player_fame' crates/arcanum-ui/tests`) :
`gloire_et_niveaux.rs` (C15 de la 035, sans niveau en attente), `icones.rs`, `panneaux.rs` (C23 de la 073) et
`deroule_combat.rs` (2 de Gloire au niveau 1, sans ligne franchie) gardent leurs valeurs ; aucun n'a de niveau en attente.

## Cas limites et refus

- **L1** — Deux lignes franchies au même tour (niveau 2, Gloire 16, niveau 4 à la fin du tour) : la barre est celle du
  niveau 4 (le plus haut atteint), la ligne dit le niveau 5. Couvert par la même fonction que C3, sans test à part.
- **L2** — Gloire tout juste au seuil (niveau 2, Gloire 8) : barre du niveau 3, en attente ; jaune pleine, sans blanc doré.
- **L3** — Combat en cours : l'en-tête du joueur reste affiché (spec 073) ; la barre aussi, inchangée jusqu'à la victoire.

## Information cachée

Tout est public (spec 035) : Gloire, niveau, niveau à la fin du tour, piste de gloire. Aucun champ de vue ajouté.

## Libellés (i18n)

Clés réutilisées, relues dans `assets/i18n/fr.json` de `main` :

- `panel.fame` : « {fame} / {next} », avec 26 et 35 : « 26 / 35 » (en : « 26 / 35 ») ;
- `fame.pending` : « Niveau {level} à la fin du tour », avec 5 : « Niveau 5 à la fin du tour ».

Nouvelles clés, dans le groupe `level` (qui n'a pas de libellé `reward` ni `next` ni `row`) :

| Clé | Paramètres | fr | en |
|---|---|---|---|
| `level.next` | `level`, `reward` | Niveau {level} : {reward} | Level {level}: {reward} |
| `level.row` | `level`, `fame`, `reward` | Niveau {level} ({fame} Gloire) : {reward} | Level {level} ({fame} Fame): {reward} |
| `level.track_title` | | Progression du héros | Hero progression |
| `level.current` | | (niveau actuel) | (current level) |
| `level.reward.start` | `armor`, `hand_limit` | armure {armor}, limite de main {hand_limit}, un jeton de commandement | armor {armor}, hand limit {hand_limit}, one Command token |
| `level.reward.armor` | `armor` | armure {armor} | armor {armor} |
| `level.reward.hand_limit` | `hand_limit` | limite de main {hand_limit} | hand limit {hand_limit} |
| `level.reward.command` | | un jeton de commandement de plus | one more Command token |
| `level.reward.skill` | | une compétence et une action avancée | a Skill and an Advanced Action |

Un niveau impair assemble `level.reward.armor` ou `level.reward.hand_limit` (ce qui monte), puis `level.reward.command`,
séparés par « , » ; si les deux montaient (ce n'est le cas d'aucun niveau du contenu), les deux, dans cet ordre.
Aucun caractère hors de la ponctuation courante.

## Interface

- **Barre de Gloire** : sous la ligne du portrait (nom, « Niveau 2 », « 6 / 8 » à droite), sur toute la largeur du panneau,
  fine (une dizaine de points de haut), dorée (C1 à C3 pour le remplissage ; couleur, hauteur et place : vérification à
  l'œil). Calculée depuis `PlayerView::fame`, `level`, `pending_level`.
- **Ligne franchie pendant le tour** : la barre jaune pleine, et par-dessus, depuis la gauche, une barre blanc doré de la
  Gloire déjà gagnée vers le niveau d'après (C3 ; teinte exacte : vérification à l'œil).
- **Ligne du niveau suivant** : sous la barre, en texte atténué (C4 ; `PlayerView::level`, `pending_level`) (Q3).
- **Infobulle de la barre** : `level.track_title` en titre, puis les dix lignes `level.row`, celle du niveau actuel en gras
  suivie de `level.current` (C5 ; `PlayerView::level`) (Q2).
- `fame.pending` reste à sa place (spec 035) ; la ligne « Limite de main · Jetons de commandement » et l'en-tête des unités
  ne changent pas.

Parties préparées existantes, pour la vérification à l'œil (aucune nouvelle) :

| Partie | Ce qu'on y vérifie |
|---|---|
| `niveau-3` | Au chargement : barre aux trois cinquièmes, « Niveau 3 : armure 3, un jeton de commandement de plus », infobulle avec le niveau 2 en gras. Vaincre les Rôdeurs (Gloire 8) : barre du niveau 3 vide, « 8 / 15 », « Niveau 4 : une compétence et une action avancée », et « Niveau 3 à la fin du tour ». |
| `competences` | Tovak, Gloire 15, niveau 3 (niveau 4 à la fin du tour) dès le chargement : barre du niveau 4 vide, « 15 / 24 », « Niveau 5 : limite de main 6, un jeton de commandement de plus ». |

### Raccourcis clavier

Aucun : la barre se lit, elle ne fait rien.

## Hors périmètre

- Dessin de la piste de gloire ou des jetons de niveau, icônes dans la table des niveaux (iconographie : issue #150).
- Animation du remplissage quand la Gloire monte.
- Rappel de ce qu'est un jeton de commandement (tutoriel, issue #157).

## Questions ouvertes

- **Q1 — Ligne franchie pendant le tour.** Le niveau ne change qu'à la fin du tour, mais la Gloire a déjà passé le seuil.
  Aujourd'hui l'en-tête affiche alors « 26 / 24 ».
  - A : la barre et « 26 / 35 » suivent le niveau que la Gloire atteint ; « Niveau 5 à la fin du tour » dit que ce n'est
    pas encore acquis.
  - B : la barre reste celle du niveau actuel, pleine, et « 26 / 24 » ne change pas jusqu'à la fin du tour.
  - **C (retenue, Mathieu, 2026-12-03)** : la barre jaune du niveau actuel reste pleine, et une seconde barre, blanc doré,
    s'y superpose depuis la gauche avec la Gloire déjà gagnée vers le niveau d'après (2 sur 11 dans C3) ; compteur
    « 26 / 35 » et « Niveau 5 à la fin du tour » comme en A. Blanc doré plutôt que vert, couleur du mana vert ailleurs
    dans le jeu ; teinte ajustée à l'œil au fil d'implémentation.
- **Q2 — La table des dix niveaux.**
  - **A (proposé)** : en infobulle de la barre, comme la maquette. Aucune place prise dans le panneau.
  - B : dans une fenêtre ouverte par un clic sur la barre (plus visible, mais un bouton de plus).
- **Q3 — La ligne du niveau suivant, toujours visible ?**
  - **A (proposé)** : oui, sous la barre. C'est le constat de l'issue (« se voit peu ») ; une ligne de plus dans le panneau.
  - B : seulement dans l'infobulle.
- **Q4 — « Jeton de commandement » ou « emplacement d'unité ».** L'issue dit « emplacement d'unité », plus parlant pour un
  joueur qui débute.
  - **A (proposé)** : garder « jeton de commandement », le terme du glossaire et du reste du panneau.
  - B : « une unité de plus » dans les seules lignes de la barre (le reste du jeu inchangé).
