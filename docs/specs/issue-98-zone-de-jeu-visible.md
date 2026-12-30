# #98 — Zone de jeu plus visible

- Statut : validée (Mathieu, 2026-12-03)
- Issue : #98 (Epic #96, milestone v0.3.0)
- Dépend de : spec 073 (panneaux, zone de jeu, C26 à C27), spec #20 (la carte au survol d'un achat, `lone_card`), spec #5
  (case « Animations », `animation_time`, `ARCANUM_ANIMATION_SCALE`)
- Livret : MKUE p. 3, *Play Area* ; p. 4, 2 et 3.e ; p. 5, 1 (mana pur)
- Crates touchées : arcanum-ui seulement (le moteur n'est pas touché : tout est déjà dans `PlayerView::play_area`)
- Maquette : branche `maquette/98-zone-de-jeu` (jamais fusionnée), `ARCANUM_MAQUETTE_98=a` (défaut) ou `b`

## Objectif

Une carte jouée quitte la main et va dans la zone de jeu, à droite (spec 073), où elle n'est plus qu'une ligne de texte
qu'on remarque mal. Avec cette spec, la carte jouée « vole » de sa place dans la main jusqu'à la zone de jeu, y reste en
miniature (son image, le liseré de sa couleur, le mana qui l'a payée posé dessus) et se montre en entier au survol.

Piste retenue par Mathieu sur l'issue (commentaire du 2026-12-02) : la zone de jeu plus visible, avec la carte en
infobulle, une animation qui envoie la carte vers la zone, et les dés ou jetons « posés » sur la carte. Les autres pistes de
l'issue sont hors périmètre (voir la fin).

## Règles

- **Zone de jeu** (MKUE p. 3, *Play Area* ; p. 4, 2) : la carte jouée va dans la zone de jeu jusqu'à la fin du tour. La
  spec n'en change que l'affichage.
- **Carte de côté** (MKUE p. 4, 3.e) : montrée comme telle par l'icône « jouée de côté » (`Icon::Sideways`, celle des boutons de
  côté de la main, spec 071) posée sur la miniature ; l'effet obtenu reste dans sa ligne « (de côté) » (Q1, Mathieu).
- **Mana pur** (MKUE p. 5, 1.a) : le dé pris dans la Source ou le jeton dépensé pour renforcer la carte est montré posé sur
  elle, comme sur la table. Le cristal aussi, bien qu'il retourne à la réserve : la ligne le dit déjà (« renforcée, cristal
  rouge »), la pastille le montre.

## Modèle

Termes nouveaux, à ajouter au glossaire (section Panneaux) avec la spec :

| Français | Code | Sens |
|---|---|---|
| Miniature de carte jouée | `PlayedLine` (UI) | Petite image de la carte dans la zone de jeu, liserée de sa couleur, d'un second liseré doré si elle est renforcée, avec l'icône « jouée de côté » si elle l'est. Distincte de la *Vignette* (64 × 64, spec 072). |
| Mana posé | `PaidMana` (UI) | Pastille dessinée sur la miniature pour chaque mana qui a payé la carte : carré pour un dé, symbole de cristal (losange) pour un cristal comme pour un jeton (Q3), de la couleur du mana. |
| Vol de la carte | `CardFlight` (UI) | Animation courte de la carte jouée, de sa place dans la main à sa miniature. |

Aucune donnée nouvelle dans l'état ni dans la vue. `PlayedLine` (écran) gagne : la carte (`card`), son illustration, les
manas posés (`Vec<(PaidMana, ManaColor)>`, dans l'ordre du paiement), `strong`, l'effet de côté (`Option<SidewaysEffect>`), et la carte entière pour le survol
(`OfferCardView`, celle de `hand::window_card`, comme les fenêtres Offres de la spec #32). Son champ `tooltip` (spec 073, C27)
disparaît : le survol montre la carte (C9).

## Actions et événements

Aucun.

## Comportements attendus

Tous les cas sont des tests de `game_screen` (vue → écran), dans un fichier `crates/arcanum-ui/tests/zone_de_jeu.rs`, sauf C10
à C12 (fonctions pures du vol, même fichier).

- **C1** — Marche (basic_actions.ron, March, verte) jouée pour son effet de base : la ligne de la zone de jeu porte la carte,
  l'illustration de Marche, `strong` faux, sans effet de côté, aucun mana posé ; son texte reste « Marche : Mouvement 2 » (spec 073,
  test existant de `jouer_des_cartes.rs` qui lit `play_area[0].color`) (`played_line_carries_card_and_illustration`).
- **C2** — Marche renforcée par le dé vert de la Source : un mana posé, (dé, vert), `strong` vrai ; le texte reste
  « Marche (renforcée, dé vert) : Mouvement 4 » (`strong_with_die_puts_die_on_card`).
- **C3** — Un dé or pris pour renforcer de jour (MKUE p. 5, 1.b) : la pastille garde la face du dé, or, et pas la couleur de
  la carte (même source que la ligne : `view.source`, comme `play_area.line_strong_die`) (`gold_die_keeps_its_face`).
- **C4** — Rage (Rage, rouge) renforcée en combat, phase d'attaque, par un cristal rouge : un mana posé, (cristal, rouge)
  (`strong_with_crystal_puts_crystal_on_card`).
- **C5** — Concentration (Concentration, verte) de base donne un jeton rouge ; Rage renforcée par ce jeton, en phase
  d'attaque : la ligne de Rage porte (jeton, rouge) ; celle de Concentration, aucun mana (`strong_with_token_puts_token_on_card`).
- **C6** — Boule de feu (spells.ron, Fireball, rouge) lancée renforcée de nuit en phase à distance, payée par un cristal rouge
  et un jeton noir : deux manas posés, (cristal, rouge) puis (jeton, noir) (`spell_shows_its_color_then_black`).
- **C7** — Cristallisation (Crystallize, bleue) de base, option « Payer rouge : cristal rouge » payée par le dé rouge : un mana
  posé, (dé, rouge) ; `strong` faux (`paid_basic_option_shows_its_mana`).
- **C8** — Promesse (Promise, blanche) jouée de côté pour Mouvement 1 : effet de côté Mouvement, dessiné par l'icône « jouée
  de côté » (`Icon::Sideways`, spec 071 ; Q1), aucun mana posé (`sideways_card_shows_its_effect`).
- **C9** — Survol : la carte entière de la miniature est celle des fenêtres Offres pour la même carte
  (`hand::window_card`) : nom, illustration, effet de base, effet renforcé. Remplace C27 de la spec 073 : le test
  `played_card_tooltip` de `panneaux.rs` est **modifié** (il lisait `tooltip`), pour comparer la carte du survol
  (`hovered_card_is_the_whole_card`).
- **C10** — Vol : une carte qui entre dans la zone de jeu et qui était dans la main à l'image d'avant part de la place qu'elle
  y avait ; sa position avance de 0 à 1 en 0,35 s (fois `ARCANUM_ANIMATION_SCALE`), en ralentissant à l'arrivée, puis le vol
  s'arrête (`flight_goes_from_hand_to_play_area`).
- **C11** — Case « Animations » décochée (spec #5) : aucun vol, la miniature est posée tout de suite (`no_flight_without_animations`).
- **C12** — Une carte qui entre dans la zone de jeu sans venir de la main ne vole pas : sort lancé depuis l'offre (Don pour la
  magie, spec 054, ligne « (depuis l'offre) »), Effet maximum qui répète une carte de la main (spec #6, la carte répétée
  n'est pas une nouvelle ligne) (`card_not_from_hand_does_not_fly`).

- **C13** — Vol de mana (tactique, spec 060) : Endurance (Stamina, bleue) renforcée par le dé bleu posé sur la tactique :
  un mana posé, (dé, bleu), la face lue sur la tactique dans la vue (Q3) (`stolen_die_is_put_on_card`).
- **C14** — Invocation (compétence d'Arythea, spec 058) : une Blessure défaussée donne un jeton rouge qui renforce Rage en
  phase d'attaque : un mana posé, (jeton, rouge), la couleur payée (Q3) (`invocation_puts_token_on_card`).
- **C15** — Polarisation (compétence d'Arythea, spec 058) : Rage renforcée par un cristal bleu payé comme rouge : un mana
  posé, (cristal, bleu), le mana d'origine et non la couleur payée (Q3) (`polarized_mana_shows_its_origin`).

## Cas limites et refus

- **L1** — Zone vide : « Aucune carte jouée » (`play_area.empty`), comme aujourd'hui (spec 073, ligne vide de `mod.rs`).
- **L2** — Retour en arrière (spec 024) : la carte retourne dans la main sans animation inverse ; la jouer de nouveau la
  refait voler (`undo_then_replay_flies_again`).
- **L3** — Deux cartes jouées en une seule action (Concentration renforcée et la carte qu'elle renforce, spec 025) : seule
  la dernière ligne vole ; l'autre est posée (vérification à l'œil, le cas est rare).
- **L4** — Mana illimité d'un anneau renforcé (spec 055) et renforcé gratuit (Concentration, spec 025) : rien n'est dépensé,
  aucune pastille ; la ligne garde son texte (Q3).
- **L5** — Une ligne longue se replie sous la miniature sans élargir le panneau (comme aujourd'hui, spec 073), vérification à
  l'œil.

## Information cachée

Rien de nouveau : la zone de jeu est publique (MKUE p. 3). Tout vient de `PlayerView::play_area` et `PlayerView::source`
(face des dés, déjà lue par `line_strong_die`). Aucun champ de la vue ajouté.

## Libellés (i18n)

Aucune clé nouvelle (la spec [#473](issue-473-jetons-ronds.md) remplace depuis les `line_strong_*` par `play_area.line_strong`) : les lignes gardent les clés `play_area.*` (`play_area.line`, `play_area.line_strong_die` :
« {card} (renforcée, dé {color}) : {effect} », avec `{color}` = « vert » donne « Marche (renforcée, dé vert) : Mouvement 4 »).
La miniature et ses pastilles sont dessinées, sans texte ni symbole : rien à vérifier dans les polices.

## Interface

Captures de la maquette dans les fichiers du projet (`captures/`) : avant `m98-avant-1.png`, `m98-avant-2.png`,
`m98-avant-survol.png` ; variante A `m98-a-main.png`, `m98-a-panneau.png`, `m98-a-survol.png` ; variante B
`m98-b-panneau.png` ; vol `m98-vol.png` (ralenti 10).

- **Miniature** devant chaque ligne de la zone de jeu (variante A, Q1 tranchée), 64 × 42, recadrée au centre comme la bande des
  cartes (spec #9), à la place de la pastille de couleur actuelle (C1, `PlayerView::play_area`).
- **Liseré** de la couleur de la carte ; second liseré doré pour une carte renforcée (C2). Couleurs : vérification à l'œil.
- **Carte de côté** : l'icône « jouée de côté » au centre de la miniature, sur un disque sombre, au lieu du bandeau de la
  maquette (C8, Q1).
- **Mana posé** en bas à droite de la miniature, une pastille par mana, côte à côte (C2 à C7, C13 à C15, `PlayerView::play_area`,
  `PlayerView::source`).
- **Survol** de la ligne (miniature et texte) : la carte entière, comme l'infobulle d'un achat (spec #20), sous le pointeur,
  par-dessus le panneau (C9, Q4 tranchée).
- **Vol** de la carte, au premier plan, de la main à la miniature, la miniature cachée pendant le vol (C10 à C12).
- **Placement** : la zone de jeu reste dans le panneau de droite, à sa place ; vérification à l'œil.

Parties préparées existantes, aucune nouvelle :

- `combat-deux-ennemis` : Marche de base, Marche renforcée par le dé vert, Promesse de côté (C1, C2, C8, le vol, le survol) ;
  puis défier, Concentration pour un jeton rouge et Rage renforcée par ce jeton en phase d'attaque (C5).
- `combat-elements` (un cristal rouge) : Rage renforcée par le cristal en phase d'attaque (C4).
- `sorts` (nuit, cristal de chaque couleur, jeton noir) : un sort renforcé, deux pastilles (C6).
- `tactiques-de-vole` : Endurance renforcée par le dé bleu volé, une pastille de dé bleu (C13).
- `competences-arythea` (Blessures, Rage, cristal bleu) : Invocation puis Polarisation sur Rage renforcée en combat (C14, C15).
- Avec `ARCANUM_VERIF_RALENTI=10`, capture 0,4 s après le clic pour voir la carte en vol ; préférences, « Animations »
  décochée : plus de vol (C11).

### Raccourcis clavier

Aucun.

## Hors périmètre

- Les pistes 1 à 4 de l'issue sur la main elle-même (main remontée, centrée, agrandie ; zone « jouées ce tour » au-dessus de
  la main ; carte posée de biais dans la main) : non retenues par Mathieu. Le grisé dont parle l'issue n'existe plus : la
  carte jouée quitte la main (spec 073).
- Les cartes jouées en combat restent dans la même zone de jeu, à droite de l'écran de combat : rien de propre au combat.
- Animation de la carte qui part de la zone de jeu à la défausse en fin de tour.

## Décisions

- **Q1** (Mathieu, 2026-12-03) : variante A. Une carte de côté montre l'icône « jouée de côté » (précisé le 2026-12-03 : pas celle de l'effet obtenu) plutôt que le bandeau de la
  maquette.
- **Q2** (Mathieu, 2026-12-03) : vol de 0,35 s, à essayer ainsi.
- **Q4** (Mathieu, 2026-12-03) : la carte du survol s'affiche sur le panneau.
- **Q3** (Mathieu, 2026-12-03) : pastille du mana réellement dépensé (dé volé, Invocation, Polarisation : C13 à C15),
  rien pour l'anneau (L4). Deux symboles seulement : carré pour un dé, cristal pour un cristal comme pour un jeton.
  Remplacé par la spec [#473](issue-473-jetons-ronds.md) (D1) : l'image du dé, du cristal ou du jeton, trois formes.

## Questions ouvertes

Aucune.
