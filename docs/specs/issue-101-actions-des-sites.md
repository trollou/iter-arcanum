# #101 — Actions des sites plus visibles

- Statut : à valider
- Issue : #101 (Epic #96 Ergonomie, milestone v0.3.0)
- Dépend de : spec 075 (boutons d'action sur les cases, essai d'animation), spec #5 (préférence « Animations »), spec #159
  (avancement du tour)
- Livret : aucune règle (MKUE p. 6, 6 pour le tour normal, inchangé)
- Crates touchées : arcanum-ui

## Objectif

Quand le héros arrive sur un site où il peut agir (interagir, piller, incendier, entrer, faire une offrande), les boutons
de ce site sur la case attirent l'œil un court instant, puis redeviennent comme aujourd'hui. Rien de permanent : le joueur
expérimenté n'est pas encombré (Mathieu, 2026-12-02, raffinage de la v0.3.0).

Origine : retour d'un joueur sur la v0.1.0 (issue #101) : les actions propres à la case du héros passent inaperçues. Elles
sont pourtant sur la case depuis la spec 075 (`crates/arcanum-ui/src/screen/board_actions.rs`), mais ce sont de petits
disques à icône, sans texte, au-dessus du site (capture `captures/i159-depart.png` des fichiers du projet : bulle et sac
au-dessus du village). Rien ne signale qu'ils viennent d'apparaître.

## Règles

Aucune. L'écran lit les boutons qu'il pose déjà (spec 075) ; ni le moteur, ni la vue, ni les événements ne changent.

## Modèle

Termes du glossaire : Site, Interaction, Pillage, Offrande. Nouveau terme d'écran, hors glossaire (il ne nomme rien du jeu) :
**l'appel des boutons de site**.

- **Boutons de site** : les boutons du plateau du lieu du héros de genre `Interact`, `Plunder`, `Burn`, `Enter` ou `Tribute`
  (`BoardActionKind`, spec 075), y compris un bouton grisé (offrande sans mana). Pas « Défier » ni « Engager le combat » :
  l'ennemi porte déjà son « ! » de provocation (spec 030), et ces boutons sont sur la case de l'ennemi, pas sur celle du héros.
  Pas le bouton bulle qui replie le menu pendant l'interaction (spec 075, C30) : l'action est déjà commencée.
- **Appel** : pendant `SITE_CALL_SECONDS` (2 s, Q1), chaque bouton de site grandit et rétrécit trois fois (rayon jusqu'à
  +25 %), entouré d'un halo doré qui s'efface ; ensuite, rayon et dessin de la spec 075.
- **Début de l'appel** : la première image où l'ensemble des boutons de site (case et genre de chacun) contient un bouton
  absent de l'image d'avant, une fois la figurine arrivée sur sa case (fin du glissement, spec 075 C35). Cela couvre l'arrivée
  sur un site par un déplacement, le début d'un tour sur un site, le chargement d'une partie, le retour en arrière qui ramène
  sur un site (Q3). Tant que l'ensemble ne change pas, pas de nouvel appel.
- Comme le glissement et l'effacement (spec #5), l'appel est une fonction pure du temps : `BoardInput` reçoit le début de
  l'appel (`site_call: Option<f64>`), l'application le retient d'une image à l'autre (comme `walk_start`).

## Actions et événements

Aucune action ni aucun événement nouveaux.

## Comportements attendus

Tests dans `crates/arcanum-ui/tests/actions_des_sites.rs`, sur `board_screen` (rayon des `BoardAction`, `board_animated`) et
sur la fonction qui décide du début de l'appel. Bac à sable, partie préparée `interaction` (Norowas, figurine sur le village
(2, −3), voisine des Rôdeurs (3, −3) ; `docs/reference/bac-a-sable.md`).

- **C1** — Figurine sur le village, appel commencé à t : à t + 0,25 s (milieu de la première pulsation), les boutons
  « Interagir » et « Piller » ont un rayon plus grand que celui de la spec 075 (`site_buttons_grow_during_call`).
- **C2** — À t + `SITE_CALL_SECONDS` et après, ils ont le rayon de la spec 075 (`site_buttons_settle_after_call`).
- **C3** — Pendant l'appel, le bouton « Défier » sur les Rôdeurs (3, −3) garde le rayon de la spec 075
  (`challenge_button_is_not_called`).
- **C4** — Préférence « Animations » décochée (spec #5) : aucun appel, rayon constant (`no_call_without_animations`, comme C14
  de la spec #5).
- **C5** — Le plateau demande une image suivante pendant l'appel, plus après (`board_animated` ; `call_keeps_board_animated`,
  comme C11 de la spec #5).
- **C6** — Début de l'appel : d'aucun bouton de site à « Interagir, Piller » sur le village, l'appel commence ; d'une image à
  l'autre avec le même ensemble, il ne recommence pas (`call_starts_when_site_buttons_appear`).
- **C7** — Pendant le glissement de la figurine vers le village (spec 075, C35), l'appel n'a pas commencé ; il commence à la
  première image où elle est arrivée (`call_waits_for_the_walk`).
- **C8** — Après « Interagir », le bouton bulle du menu (spec 075, C30) ne déclenche pas d'appel
  (`site_menu_toggle_is_not_called`).
- **C9** — Fin du tour sur le village, tour suivant : les boutons reviennent après la fenêtre de fin du tour (spec 075, C33 :
  aucun bouton pendant ce mode), l'appel recommence (`call_again_next_turn_on_site`).

Tests existants touchés : aucun attendu. `BoardInput` gagne un champ : les tests qui le construisent champ par champ le
reçoivent à `None` (`grep -rn "BoardInput {" crates` à l'implémentation : `affichage_plateau.rs`, `actions_du_plateau.rs`,
`disparition.rs` et d'autres) ; leurs assertions ne changent pas.

## Cas limites et refus

- **L1** — Héros déjà sur un site au début de la partie (bac à sable) : appel à la première image (C6).
- **L2** — Site sans bouton (village déjà pillé ce tour et interaction finie, monastère incendié, donjon conquis à revisiter
  hors de son action) : l'ensemble est vide, pas d'appel.
- **L3** — Les boutons changent sur la case sans déplacement (pillage fait : « Piller » disparaît, « Interagir » reste) :
  l'ensemble change mais ne s'agrandit pas ; pas d'appel (Q3, seul un ensemble qui gagne un bouton appelle).
- **L4** — Tour d'un autre joueur, fantôme compris : pas de bouton (spec 075), pas d'appel.

## Information cachée

Rien : l'appel lit les boutons déjà affichés.

## Libellés (i18n)

Aucun.

## Interface

- Boutons de site : rayon multiplié par `1 + 0,25 × |sin(3π·u)|` avec `u` = temps écoulé / `SITE_CALL_SECONDS`, et halo doré
  (`CHOICE_STROKE`, opacité 1 − u) autour, pendant l'appel (C1 à C3). Le reste du bouton (disque, bord doré, icône,
  infobulle, raccourci) est celui de la spec 075.
- Vérification à l'œil : `scripts/verif-manuelle.sh charger interaction` avec `ARCANUM_VERIF_RALENTI=10`, capture au départ
  (appel en cours) puis après ; déplacement hors du village et retour.

## Hors périmètre

- Libellé texte permanent sous les icônes (écarté au profit d'un appel bref, Q2).
- Explication de ce qu'on fait sur un site : tutoriel (#156, #157).
- Son à l'arrivée sur un site (spec 081 : éventuelle issue à part).

## Questions ouvertes

- **Q1** — Forme et durée : trois pulsations en 2 s, rayon +25 % et halo doré (proposé), ou une seule pulsation plus lente ?
- **Q2** — Forme retenue : appel bref (proposé, rien de permanent), ou libellé permanent (« Interagir », « Piller »…) à côté
  de l'icône ?
- **Q3** — Quand appeler : à chaque fois que des boutons de site apparaissent ou s'ajoutent (proposé : arrivée, début du
  tour, chargement, retour en arrière), ou seulement à l'arrivée par un déplacement ?
- **Q4** — Animations décochées : rien (proposé), ou un halo fixe de 2 s sans mouvement ?
