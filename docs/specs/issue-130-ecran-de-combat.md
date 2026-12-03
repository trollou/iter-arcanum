# #130 — Écran de combat mieux occupé

- Statut : à valider
- Issue : #130 (Epic #96 Ergonomie, milestone v0.3.0)
- Dépend de : spec 031 (écran de combat, phases), spec 070 (cartes d'ennemis, historique « Dans ce combat »), spec #14
  (socle de la figurine), issue #119 (rangée qui passe à la ligne) ; toutes implémentées
- Livret : MKUE p. 8, *Combat with Enemies*, 3 et 4 (les quatre phases) ; aucune règle changée
- Crates touchées : arcanum-ui (écran de combat), `assets/i18n/`. Rien dans arcanum-core.
- Maquette : branche `maquette/130-ecran-de-combat` (jamais fusionnée), `ARCANUM_MAQUETTE_130=bas` (défaut), `droite`
  ou `avant` (l'écran d'aujourd'hui). Captures `captures/m130-*.png` des fichiers du projet.

## Objectif

À 1600×900, les cartes d'ennemis n'occupent que le haut de l'écran de combat, avec des figurines de 72 px, et le reste
est un fond uni (`captures/m130-avant-cinq.png`). Avec cette spec, les cartes se partagent la largeur de la zone, les
figurines grandissent, une barre d'étapes dit où en est le combat et ce qu'il y a à faire, les ennemis vaincus se
replient en vignettes, et l'attaque ou la parade en cours a une place fixe en bas de la zone.

Les quatre propositions de l'issue sont reprises ; Q1 et Q2 disent lesquelles garder et où poser le panneau.

## Règles

- **Les quatre phases** (MKUE p. 8, *Combat with Enemies*, 3 et 4) : seul leur affichage change. La phrase de chaque phase
  résume ce que le joueur y fait, sans détailler la règle (pas de renvoi au livret dans le jeu).

## Modèle

Aucun terme de glossaire nouveau. Rien de nouveau dans l'état ni dans la vue (`PlayerView`) : l'écran se nourrit des
champs existants (`CombatScreen::phases`, `enemies`, `attack`, `in_progress`).

Ajouts à l'écran de combat (`crates/arcanum-ui/src/screen/combat.rs`) :

- `CombatScreen::phase_hint` : la phrase de la phase en cours (`Option<String>`, absente hors des quatre phases).
- Une fonction pure de mise en page des cartes, `enemy_grid(largeur disponible, ennemis restants) -> (cartes par rangée,
  largeur d'une carte, taille de la figurine)`, testée parce qu'elle porte des seuils (C4 à C7) ; son dessin, lui, se
  vérifie à l'œil.

## Actions et événements

Aucun.

## Comportements attendus

Tests dans `crates/arcanum-ui/tests/deroule_combat.rs` (C1 à C3, C8, C9) et à côté de la fonction de mise en page (C4 à C7).

**Barre d'étapes**

- **C1** — En phase d'attaque à distance, `phase_hint` vaut « Choisir les ennemis à attaquer à distance ou par siège, ou
  passer à la parade. » (`phase_hint_says_what_to_do_in_ranged_phase`) — MKUE p. 8, 3.
- **C2** — À chaque phase sa phrase : parade, assignation des dégâts, attaque (`each_phase_has_its_hint`, sur le parcours
  de `fighting()` : deux `NextCombatPhase` mènent à l'attaque, la phase d'assignation étant automatique quand aucune
  unité ne peut prendre de dégâts ; la phrase d'assignation se vérifie par `every_combat_key_exists_in_french`, C3).
- **C3** — Les quatre clés `combat.phase_hint.*` existent en français et en anglais (ajout à
  `every_combat_key_exists_in_french`, test existant).

**Cartes à la largeur de la zone**

Valeurs de la maquette : largeur de carte entre 340 et 520 points (cadre non compris), au plus 3 cartes par rangée,
figurine = 34 % de la largeur de la carte, entre 72 et 150 points.

- **C4** — Cinq ennemis restants dans 1228 points (fenêtre 1600×900) : 3 par rangée, cartes d'environ 390 points,
  figurines d'environ 130 points (`five_enemies_fill_three_per_row`).
- **C5** — Deux ennemis restants dans la même largeur : 2 par rangée, cartes plafonnées à 520, figurines de 150
  (`two_enemies_share_the_row_up_to_the_cap`).
- **C6** — Largeur trop étroite pour deux cartes de 340 (ex. 700) : une par rangée, figurine d'au moins 72
  (`narrow_area_keeps_one_card_per_row`).
- **C7** — Aucun ennemi restant (tous vaincus) : la fonction ne divise pas par zéro, une carte par rangée
  (`no_enemy_left_keeps_a_valid_layout`).

**Ennemis vaincus en vignettes**

- **C8** — Comme aujourd'hui (spec 031 C36 bis, `defeated_enemy_stays_on_the_combat_screen`), un ennemi vaincu reste dans
  `CombatScreen::enemies` avec `defeated` et son historique ; l'écran le sort de la grille et le dessine en vignette
  (figurine de 40 points, grisée, et son nom) après la grille, sous l'intitulé « Vaincus : » (vérification à l'œil,
  `captures/m130-bas-vaincu.png`). Son historique « Dans ce combat » passe dans l'infobulle de la vignette (Q3).
- **C9** — L'ordre des ennemis restants est celui de `CombatScreen::enemies` : la disparition d'un vaincu ne réordonne
  pas les autres (test existant inchangé ; vérification à l'œil).

**Panneau en cours à place fixe**

- **C10** — Le bouton « Attaquer » (`combat.attack`, « Attaquer ») et le panneau de l'attaque ou de la parade en cours
  (`CombatScreen::in_progress`) sont posés en bas de la zone de combat, au-dessus du bandeau du panneau du bas, et ne
  bougent plus quand une carte d'ennemi s'allonge (historique déplié, invocation) ; les cartes d'ennemis défilent
  au-dessus de lui si elles ne tiennent pas (vérification à l'œil, `captures/m130-bas-parade.png`,
  `captures/m130-bas-attaque.png`).
- **C11** — Sans attaque ni parade en cours et sans bouton « Attaquer » (phase de parade avant le choix, assignation),
  le panneau n'est pas dessiné (vérification à l'œil, `captures/m130-bas-deux.png` en phase de parade).

Tests existants touchés : aucun ne change. `CombatScreen` n'est construit littéralement que dans `screen/combat.rs`
(`grep -rn "CombatScreen {" crates`) ; le champ ajouté ne casse aucun lecteur. `every_combat_key_exists_in_french` gagne
les quatre clés de C3.

## Cas limites et refus

- **L1** — Invocation (spec 033) : la carte de l'Invocateur qui s'allonge sous sa créature invoquée ne déplace plus le
  panneau en cours (C10) ; partie `combat-capacites` (vérification à l'œil).
- **L2** — Fenêtre étroite (1280×800) : une ou deux cartes par rangée, la grille
  défile, le panneau reste visible en bas (vérification à l'œil).
- **L3** — Assignation des dégâts (spec 042) : ses groupes restent sous la barre d'étapes, en tête de l'écran, comme
  aujourd'hui (vérification à l'œil, partie `combat-assomme`).

## Information cachée

Rien de nouveau : tout vient de `CombatScreen`, déjà construit depuis la vue.

## Libellés (i18n)

Nouvelles clés (groupe `combat`, à côté de `combat.phase`) :

| Clé | fr | en |
|---|---|---|
| `combat.phase_hint.ranged` | Choisir les ennemis à attaquer à distance ou par siège, ou passer à la parade. | Choose enemies to hit with ranged or siege attacks, or move on to blocking. |
| `combat.phase_hint.block` | Parer un ennemi avec des cartes de Parade, ou passer : ses attaques non parées blessent. | Block an enemy with Block cards, or move on: unblocked attacks deal damage. |
| `combat.phase_hint.damage` | Répartir les dégâts des attaques non parées entre le héros et ses unités. | Assign damage from unblocked attacks to the hero and units. |
| `combat.phase_hint.attack` | Choisir les ennemis à attaquer et jouer des cartes d'Attaque. | Choose enemies to attack and play Attack cards. |
| `combat.defeated_row` | Vaincus : | Defeated: |

Clés réutilisées, relues dans `assets/i18n/fr.json` de `main` : `combat.phase.ranged` à `combat.phase.attack` (« Phase
d'attaque à distance », « Phase de parade », « Phase d'assignation des dégâts », « Phase d'attaque ») dans les étapes ;
`combat.attack` (« Attaquer ») ; `combat.history.count` (« Dans ce combat ({count}) », avec `{count}` = 1 : « Dans ce
combat (1) ») en tête de l'infobulle d'une vignette.

Aucun caractère nouveau : les numéros des étapes sont des chiffres, la coche d'une étape faite reste dessinée (comme
aujourd'hui), le trait entre deux étapes aussi.

## Interface

- **Barre d'étapes** (C1, C2 ; dessin : vérification à l'œil) : en tête, après le titre « Combat », les quatre phases en
  pastilles numérotées reliées par un trait (`CombatScreen::phases`) : phase en cours pleine en bleu, phases faites cerclées
  de vert avec la coche, phases à venir grisées. Les boutons « Phase suivante » (ou « Terminer le combat ») et « Voir le
  plateau » restent à droite de la barre. Dessous, la phrase de la phase en cours en bleu, un peu plus grande que le texte
  (`CombatScreen::phase_hint`). Capture `captures/m130-bas-cinq.png`.
- **Grille des ennemis** (C4 à C7 ; dessin : vérification à l'œil) : les cartes des ennemis restants
  (`CombatScreen::enemies`, `defeated` faux) en rangées de largeur égale ; le nom de l'ennemi un peu plus grand
  qu'aujourd'hui ; le reste de la carte inchangé.
- **Vignettes des vaincus** (C8) : voir C8.
- **Panneau en cours** (C10, C11) : en bas de la zone de combat, cadre doré comme aujourd'hui sur un fond un peu plus
  clair ; « Attaquer » en tête, puis le contenu actuel du panneau, inchangé. La maquette affiche une phrase d'attente
  quand « Attaquer » est seul : elle n'est pas reprise, la phrase de la phase suffit.

**Parties préparées** pour la vérification à l'œil : aucune nouvelle.

- `cite-cinq-defenseurs` : Marche ×2 et Endurance, colline (3, −4), assaut de la cité : cinq défenseurs, 3 par rangée
  (C4).
- `combat-deux-ennemis` : défier les Rôdeurs et les Creuseurs ; phase de parade, parer les Rôdeurs avec Rage (C10) ;
  passer, attaquer les Rôdeurs avec Rage renforcée par Concentration : vignette des Rôdeurs vaincus (C8).
- `combat-capacites` : L1. `combat-assomme` : L3.

### Raccourcis clavier

Aucun.

## Hors périmètre

- Les cartes de la main et le panneau du bas pendant le combat (spec 073) : inchangés.
- Le tutoriel guidé (spec #156) : la phrase de la phase en est proche mais ne dépend pas de lui ; le tutoriel pourra la
  reprendre ou la masquer.
- Les valeurs des cartes d'ennemis en plus grand (armure, attaque) : la maquette ne les a pas essayées.

## Questions ouvertes

- **Q1** — Garder les quatre propositions de l'issue (cartes à la largeur, panneau à place fixe, barre d'étapes,
  vaincus en vignettes) ? Proposition : oui, les quatre, comme dans la maquette.
- **Q2** — Panneau en cours en bas de la zone (`bas`) ou en colonne à droite des ennemis (`droite`) ? Proposition : en
  bas. À droite, la colonne prend 340 points : les cartes passent à 2 par rangée et cinq défenseurs ne tiennent plus sans
  défiler à 1600×900 (`captures/m130-droite-cinq.png`, contre `captures/m130-bas-cinq.png`). En bas, il reste du vide entre
  les cartes et le panneau avec un ou deux ennemis (`captures/m130-bas-deux.png`), mais le panneau ne bouge plus.
- **Q3** — L'historique « Dans ce combat » d'un ennemi vaincu : dans l'infobulle de sa vignette (proposition), ou perdu
  une fois vaincu ? La ligne « Ce tour » du panneau de droite dit déjà la gloire gagnée.
- **Q4** — Les phrases des phases (tableau des libellés) vous conviennent-elles ?
