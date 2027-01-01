# #523 — Animer les figurines des héros

- Statut : implémentée (validée par Mathieu le 2027-01-01, décisions D1 à D7 ; D8 après la fusion)
- Issue : #523 (milestone v0.8.0) ; reprend la partie « héros » de #4, qui garde les monstres
- Dépend de : spec 075 (essai d'animation : respiration C34, glissement C35, L6, L7), spec #5 (préférence « Animations »),
  spec #200 (coups animés de l'ordinateur), spec #192 (figurines des autres joueurs), spec 081 (bruits de pas) ; toutes implémentées
- Livret : aucune règle de jeu
- Crates touchées : arcanum-ui (plateau, application, animations de l'ordinateur), `assets/images/`,
  arcanum-audio (bruits de pas). Rien dans arcanum-core ni arcanum-persistance
- Maquette : branche `maquette/animation-heros`, essayée et validée par Mathieu le 2027-01-01. Elle apporte les 57 images des
  pièces, les poses réglées des quatre héros (`board/hero_pose.rs`) et leur dessin (`paint_hero` d'`app/board.rs`). Il y manque
  C8, C10, C13, L1 et tous les tests
- Sans objet : Actions et événements, Information cachée, Libellés, Raccourcis clavier

## Objectif

Sur le plateau, les quatre héros prennent vie. Posé sur sa case, chacun joue toutes les 15 secondes une séquence d'environ 5
secondes qui lui est propre. En déplacement, il marche de case en case au lieu de glisser, assez lentement pour qu'on le voie.

## Règles

Aucune règle du livret : les animations ne changent rien à la partie. Ce que la spec fixe :

- **Séquence** : quelques pas sur place, puis le geste du héros, puis retour à la pose. Le héros ne quitte pas sa place : le
  site occupe le centre de la case et la figurine tient déjà le coin droit (D2).

| Héros | Geste après les pas sur place |
|---|---|
| Arythea | Elle lève son fléau, lui fait faire deux tours au-dessus de la tête avec une traînée de feu, puis le tient brandi, boule ardente. |
| Tovak | « La garde » : il arme l'épée à deux mains, tranche d'un côté puis de l'autre avec une traînée blanche, et replante la lame. |
| Goldyx | « Le jongleur de mana » : l'orbe quitte sa main et fait deux tours autour de lui, vert, puis blanc, puis bleu ; il le suit de la tête, sa queue balaie le sol ; l'orbe revient dans sa main avec un éclat. |
| Norowas | « L'escrimeur » : l'épée fait deux tours, pointe vers le ciel avec un reflet, puis il salue, lame devant le visage. |

- **Rythme** : une séquence de 4,9 s à la fin de chaque période de 15 s, comptée depuis l'arrivée du héros sur sa case.
- **Marche** : deux pas par case, 300 ms par case au lieu de 150 (D8), pour tous les héros. La vitesse de l'ordinateur la
  multiplie comme ses autres animations (spec #200, C19) : 0,6 s, 0,3 s ou 0,15 s par case.
- **Animations coupées** : l'image fixe d'aujourd'hui, posée aussitôt sur sa case.

## Modèle

Termes nouveaux du glossaire (section du code), ajoutés par cette PR :

| Terme | Code | Sens |
|---|---|---|
| Séquence (d'un héros) | `HeroMotion::Flourish` (UI) | Le geste animé que joue un héros posé sur sa case, toutes les 15 s. Pas un terme du livret. |
| Pièce (d'une figurine) | `HeroPart` (UI) | Une partie mobile de la figurine (tête, bras, arme…), une image à part posée par le code. Pas un terme du livret. |

Données nouvelles, toutes dans arcanum-ui :

- **Images** : un dossier `assets/images/figure-<héros>/` par héros, une image par pièce, toutes sur le gabarit 120 × 160 de
  `assets/images/figure/README.md`. L'image entière `figure/<héros>.svg` reste : panneau de droite et animations coupées.
- **Mouvement** : au repos, en marche (nombre de pas faits) ou en séquence (secondes depuis son début). Les pièces et leurs
  places sont une fonction pure du héros et du mouvement.
- **Plateau** : chaque figurine de héros porte son mouvement (`Overlay::motion`), rien quand les animations sont coupées.
- **Application** : l'heure d'arrivée de chaque joueur sur sa case, retenue d'une image à l'autre comme `walk_start`, et donnée
  au plateau.

## Comportements attendus

### Séquence

- **C1** — Un héros posé sur sa case depuis 5 s est au repos ; à 12 s, il est en séquence ; à 16 s, de nouveau au repos ; à 27 s,
  en séquence (`hero_plays_its_sequence_every_fifteen_seconds`).
- **C2** — Au premier et au dernier instant de la séquence, chaque pièce est à la place qu'elle a au repos, à un point du gabarit
  près : pas de saut (`sequence_starts_and_ends_at_rest`, sur `Hero::ALL`).
- **C3** — Entre deux, chaque héros fait son geste : la boule du fléau d'Arythea, la lame de Norowas passent au-dessus de leur
  tête ; la lame de Tovak passe d'un côté à l'autre du corps ; l'orbe de Goldyx passe devant puis derrière lui, deux fois
  (`each_hero_has_its_own_gesture`).
- **C4** — L'orbe de Goldyx est toujours dessiné, et toujours opaque : il ne pâlit ni ne disparaît en changeant de couleur
  (`goldyx_orb_never_fades`). Origine : rupture vue par Mathieu sur la maquette.
- **C5** — Toute pièce dessinée, à n'importe quel instant, fait partie des images chargées d'avance pour ce héros
  (`every_part_is_preloaded`). Sans cela, l'image fixe revient le temps du chargement (même origine que C4).

### Déplacement

- **C6** — Après un pas vers une voisine, la figurine est en marche, à mi-chemin à 150 ms, et sur sa case au repos à 300 ms ; sur
  un trajet de trois cases, elle en suit les cases dans l'ordre (`figure_slides_along_its_route`, adapté ;
  `moving_hero_walks_two_steps_per_space`).
- **C7** — Un déplacement pendant une séquence l'interrompt : la figurine marche aussitôt, et la séquence suivante se compte
  depuis l'arrivée (`move_restarts_the_sequence_clock`).
- **C8** — L'ordinateur marche au même rythme, multiplié par sa vitesse, et son coup suivant attend la fin de sa marche
  (`ai_walk_follows_its_cards`, adapté ; `ai_walk_lasts_as_long_as_the_figure_walks`). Aujourd'hui `AI_WALK_STEP` répète la valeur
  de `WALK_STEP_SECONDS` : la maquette n'a changé que la seconde, et le coup suivant y partirait trop tôt.

### Plusieurs héros

- **C9** — Chaque figurine de héros du plateau joue la séquence de son héros, celles des autres joueurs aussi
  (`other_players_heroes_play_their_sequence`).
- **C10** — Au départ, avant tout déplacement, les séquences sont décalées d'un joueur à l'autre de 15 s divisées par le nombre
  de joueurs : 3,75 s à quatre (D7) (`sequences_are_staggered`).

### Bruits de pas

- **C13** — Un déplacement de trois cases fait entendre six pas, deux par case, un à chaque pied posé : délais 0 ; 0,15 s ; 0,3 s…
  (`footsteps_follow_the_walk`, adapté) (D6). Le bruit reste celui du trajet : aucun pendant une séquence.

### Animations coupées, images

- **C11** — Case « Animations » décochée : aucun mouvement, image entière, figurine aussitôt sur sa case, aucune image redemandée
  (`no_board_animation_when_disabled`, étendu).
- **C12** — Chaque pièce des quatre héros a son fichier SVG (`every_board_image_exists`, étendu).

### Tests existants modifiés

| Test | Pourquoi |
|---|---|
| `actions_du_plateau.rs` : `figure_slides_along_its_route` | suit `WALK_STEP_SECONDS` ; seul son commentaire (« 75 ms », « 150 ms ») change |
| `animations_ia/mod.rs` : `ai_walk_follows_its_cards` | suit `AI_WALK_STEP`, qui prend la valeur de `WALK_STEP_SECONDS` |
| `affichage_plateau.rs` : `every_board_image_exists` | compte : 90 images, plus les pièces |
| `disparition.rs` : `no_board_animation_when_disabled` | vérifie aussi l'absence de mouvement |
| `arcanum-audio`, `effets.rs` : `events_map_to_cues`, `at_most_four_cues_per_frame` ; `ecran_partage.rs` : `cues_follow_screen_player` | attendaient un seul `Footstep` pour une case ; deux depuis C13 |
| `arcanum-audio`, `effets.rs` : `footsteps_follow_the_walk` | deux bruits par case au lieu d'un (C13) ; les autres tests qui comptent des `Footstep` (`directeur.rs`, `echantillons.rs`, `ecran_partage.rs`) sont à relire |

La spec 075 (C35 : 150 ms par pas) et la spec #200 (« pas de figurine 0,15 s ») sont corrigées dans la même PR.

## Cas limites et refus

- **L1** — Un autre joueur se déplace : la séquence d'un héros déjà posé continue sans saut, car son heure d'arrivée est gardée
  (`another_move_does_not_disturb_a_sequence`).
- **L2** — Retour en arrière ou chargement pendant une marche : la figurine est aussitôt sur sa case (spec 075, L6 ;
  `walk_is_dropped_on_undo`, inchangé). Sa séquence se compte alors de cet instant
  (`undone_move_restarts_the_sequence_clock`). Une partie nouvelle ou chargée par-dessus une autre repart du décalage de C10, et
  son premier déplacement est animé (`every_shown_game_has_its_own_clocks`).
- **L3** — Fenêtre sans focus : aucune image redemandée (spec 075, L7 ; `animation_repaints_only_with_focus`, inchangé).
- **L4** — Plateau masqué (combat, fenêtre) pendant une séquence : le temps continue, rien n'est rejoué au retour (comme la spec #5, L2).
- **L5** — Pièce absente ou illisible : l'image entière du héros, puis le disque de couleur de la spec 075 (vérification à l'œil).
- **L6** — La nuit, les pièces prennent la teinte du voile comme l'image entière (vérification à l'œil).

## Interactions avec l'existant

| Point | Question | Cas |
|---|---|---|
| Nombre de joueurs | Jusqu'à quatre héros animés | C9, C10, L1 |
| Ordinateur | Ses tours s'allongent de 0,15 s par case à vitesse normale ; « Accélérer » les coupe toujours | C8 |
| Boutons de site | Leur appel attend l'arrivée de la figurine, donc 0,15 s de plus par case ; les boutons, eux, répondent aussitôt | `call_waits_for_the_walk`, inchangé |
| Bruits de pas | Deux par case, calés sur `WALK_STEP_SECONDS` | C13 |
| Temps de calcul | Une quinzaine de pièces par héros, 30 images par seconde au plus ; chargement d'avance une seule fois par héros | vérification à l'œil |

Non concernés : sauvegarde, tutoriel (aucune étape n'attend la fin d'un trajet), retour en arrière au-delà de L2.

## Interface

- **Séquence** de chaque héros sur sa case (C1 à C5, C9, C10 ; `PlayerView::figure`, `hero`, et `opponents` pour les autres).
  Fluidité et allure des gestes : vérification à l'œil, d'après la maquette.
- **Marche** pendant un déplacement (C6 à C8 ; `GameSession::last_walk`). Arythea et Norowas ont le pas vif, Tovak un pas lourd,
  épée contre lui, Goldyx se dandine en balançant la queue. Vérification à l'œil.
- L'arme ou l'orbe peut déborder brièvement de la case et passer devant le site ; les boutons d'action restent au-dessus.

**Ergonomie** (`docs/ergonomie.md`) : G9 (les animations se coupent et n'empêchent jamais de consulter ni de jouer), M2 (rien n'est
dit par la seule animation). **Exception à M1** (« moins d'une seconde ») : la séquence dure 4,9 s et ne montre aucun changement.
C'est un mouvement d'ambiance demandé par Mathieu, qui ne bloque rien et reste absent 10 s sur 15. Un trajet de quatre
  cases ou plus dépasse aussi la seconde (D8).

**Parties préparées** : aucune nouvelle. `monastere` (Arythea), `competences` (Tovak), `competences-goldyx`,
`competences-norowas` : attendre une séquence, puis jouer un déplacement de deux cases. Une partie à plusieurs pour C9 et C10.

## Hors périmètre

- Monstres : issue #4.
- Écran de combat, panneau de droite, écran de nouvelle partie : image fixe, comme aujourd'hui.
- Son propre à une séquence ; vue de dos ou de profil pendant la marche.

## Questions ouvertes

Aucune.

## Décisions

- **D1** (Mathieu, 2027-01-01) — Séquences choisies parmi deux à quatre propositions par héros : A (marche et arme brandie, avec le
  moulinet) pour Arythea, T2 pour Tovak, G1 pour Goldyx, N1 pour Norowas. Cas C3.
- **D2** (Mathieu, 2027-01-01) — Marche sur place, sans pas de côté : les cases sont trop chargées. Jugée « parfaite », son rythme ne
  change pas.
- **D3** (Mathieu, 2027-01-01) — 550 ms par case ; 350 ms étaient trop rapides pour voir la marche. Cas C6, C8. Remplacée par D8.
- **D4** (Mathieu, 2027-01-01) — La même marche sert aux déplacements. Cas C6.
- **D5** (Mathieu, 2027-01-01) — Maquette des quatre héros validée, après correction de la rupture de Goldyx. Cas C4, C5.
- **D6** (Mathieu, 2027-01-01) — Deux bruits de pas par case, un à chaque pied posé. Cas C13. La spec 081 (C14 : un bruit par case)
  est corrigée dans la même PR.
- **D7** (Mathieu, 2027-01-01) — À plusieurs, tous les héros jouent leur séquence, décalées au départ. Cas C9, C10.
- **D8** (Mathieu, 2027-01-01, après la fusion) — 300 ms par case : en jeu, 550 ms sont trop lents. La marche garde deux pas
  et deux bruits par case ; les séquences ne changent pas. Cas C6, C8, C13.
