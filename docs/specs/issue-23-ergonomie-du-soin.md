# #23 — Ergonomie du soin

- Statut : validée (Mathieu, 2026-12-01)
- Issue : #23 (milestone v0.2.0, Effort Medium : spec codée en un fil)
- Dépend de : spec 034 (Soin X, jeter une Blessure), spec 042 (réserve de points de soin, unités blessées, `SpendHealing`),
  spec 041 (soins achetés), spec 016 (mode fin du tour), spec 073 (cartes et unités en tuiles), spec 075 (actions du plateau
  et leurs infobulles), issue #22 (boutons en haut à droite des cartes) ; toutes implémentées
- Livret : aucune règle nouvelle. MKUE p. 11, *Wounds and Healing* 3.c et 3.d
- Crates touchées : arcanum-ui, `assets/i18n/` (fr.json et en.json). Rien dans arcanum-core ni arcanum-persistance.
- Maquette : branche `maquette/23-ergonomie-du-soin` (code jetable : boutons et ligne en dur, sans grisé ni infobulle) ;
  captures [Jeter (1)](images/issue-23-soin/jeter.png), [bandeau de fin du tour](images/issue-23-soin/fin-du-tour.png),
  [Soigner (2)](images/issue-23-soin/unites-soigner.png)

## Objectif

Les points de soin se dépensent là où ils servent : un bouton « Jeter (1) » sur chaque Blessure de la main, un bouton
« Soigner (2) » sur chaque unité blessée, au lieu des boutons du panneau de droite, peu visibles (issue #23). Et le joueur est
prévenu avant de perdre des points qu'il pouvait encore dépenser : à la fin du tour et en entrant en combat.

## Règles

- **Dépense des points** (MKUE p. 11, 3.c ; spec 042) : inchangée. 1 point jette une Blessure de la main, le niveau de l'unité
  retire une Blessure d'une unité. Les actions légales `SpendHealing` (spec 042) disent ce qui est possible ; l'écran ne
  décide rien de plus.
- **Perte des points** (MKUE p. 11, 3.d ; spec 042, C34) : à la fin du tour (`TurnEnded`) et en entrant en combat
  (`CombatStarted`). Le combat commence par « Engager le combat » (`StartCombat`, après un défi, une provocation ou un assaut),
  « Incendier » (monastère) ou « Entrer » (site d'aventure). Défier seul ne fait rien perdre : les points restent jusqu'à
  « Engager le combat » (vérifié dans `crates/arcanum-core/src/engine/decide/combat.rs` : `Challenge` ne produit que
  `EnemyChallenged`).
- **Points encore utiles** : des points dont au moins une dépense est légale (un `SpendHealing` dans les actions légales).
  Des points sans Blessure en main ni unité soignable sont perdus quoi qu'on fasse : on ne prévient pas (Q2).

## Modèle

Termes du glossaire : Points de soin, Jeter (une Blessure), Soin, Unité blessée. Aucun terme nouveau, aucune donnée nouvelle
dans l'état ni dans la vue : tout se lit dans `PlayerView::healing_points`, `PlayerView::hand`, les unités de la vue et les
actions légales.

## Actions et événements

Aucune action ni aucun événement nouveaux : les boutons envoient `SpendHealing { on }` (spec 042), comme ceux du panneau
aujourd'hui (`healing_buttons`, `crates/arcanum-ui/src/screen/units.rs`).

## Comportements attendus

Tests d'écran (`crates/arcanum-ui/tests/`), nouveaux dans `ergonomie_du_soin.rs` sauf mention.

Boutons sur les cartes :

- **C1** — Main : Blessure ×2, Marche ; 2 points de soin (Marche jouée de côté, Soin 2 posé comme dans `panel_offers_healing`).
  Chaque Blessure de la main porte un bouton « Jeter (1) » qui envoie `SpendHealing { on: Wound }`
  (`wound_cards_offer_throw_away`) — MKUE p. 11, 3.c.
- **C2** — Sans point de soin, aucune Blessure ne porte ce bouton (`no_throw_away_without_points`).
- **C3** — Gardes d'Utem blessés (units.ron, UtemGuardsmen : niveau 2) et 2 points : leur tuile porte « Soigner (2) », qui
  envoie `SpendHealing { on: Unit(gardes) }` (`wounded_unit_offers_healing`) — MKUE p. 11, 3.c.
- **C4** — Gardes d'Utem blessés et 1 point seulement : « Soigner (2) » est grisé, infobulle « 2 points de soin nécessaires »
  (`unit_healing_greyed_when_short`) — Q4.
- **C5** — Une unité non blessée ne porte aucun bouton de soin, même avec des points (`healthy_unit_has_no_healing_button`).
- **C6** — En combat (`Moment::Fighting`), aucun bouton de soin, ni sur les Blessures ni sur les unités : aucun `SpendHealing`
  n'est légal (spec 034, *Pas en combat*). Après la fin du combat, dans le même tour, les boutons reviennent
  (`healing_buttons_follow_combat`).
- **C7** — Hors du mode normal (mode fin du tour, mode choix d'une défausse, choix du mana…), aucun bouton de soin sur les
  cartes : le bouton en haut à droite est celui du mode (issue #22) (`healing_buttons_only_in_normal_mode`).
- **C8** — Le panneau de droite n'a plus de boutons de soin ; « Soin : 2 » reste sur la ligne des points (Q3). Remplace
  `panel_offers_healing` (`unites.rs`, spec 042 C43) et la fin de `healing_buttons_follow_the_points` (`panneaux.rs`, spec 075
  C32 : `player_buttons()` est vide, la fonction et le champ `GameScreen::healing` disparaissent).

Prévenir avant de perdre des points :

- **C9** — Mode fin du tour avec 1 point de soin et une Blessure en main : le bandeau ajoute « Il vous reste 1 point(s) de soin :
  ils seront perdus à la fin du tour. » (`end_turn_warns_of_unspent_healing`) — MKUE p. 11, 3.d.
- **C10** — Même mode avec 1 point de soin, sans Blessure en main ni unité soignable : pas de ligne (Q2)
  (`no_warning_when_healing_is_useless`).
- **C11** — Main vide, Gardes d'Utem blessés, 2 points : « Finir le tour… » ouvre le bandeau au lieu de finir le tour aussitôt
  (aujourd'hui, main vide = fin du tour directe, issue privée 25 et `docs/raccourcis.md`, touche Fin), pour montrer la ligne
  de C9. Sans dépense possible, la main vide finit toujours le tour directement (`empty_hand_opens_end_turn_when_healing_left`).
  Test de session : le libellé du bouton (« Finir le tour… » avec points de suspension) suit la même règle.
- **C12** — Héros voisin des Rôdeurs, 1 point et une Blessure en main : l'infobulle de « Défier » ajoute « Vos 1 point(s) de
  soin seront perdus en entrant en combat. » ; une fois l'ennemi défié, celle d'« Engager le combat » la rappelle dès qu'il
  reste des points (`challenge_warns_of_unspent_healing`) — MKUE p. 11, 3.d. Corrigé au codage (Q5) : après Défier, le
  moteur n'autorise plus que Défier ou Engager (Compendium, *Combat* Q1), aucun soin n'est légal, et la ligne, soumise à Q2,
  n'apparaîtrait jamais sur Engager.
- **C13** — Même ligne dans l'infobulle d'« Incendier » (monastère) et d'« Entrer » (site d'aventure), après la ligne des points
  perdus existante (`burn.lost_points`, `adventure.lost_points`) ; pas dans celle d'« Interagir », qui ne lance pas de combat
  (`site_buttons_warn_of_unspent_healing`).

## Cas limites et refus

- **L1** — Plusieurs Blessures en main : chacune porte « Jeter (1) », et toutes envoient la même action (les Blessures sont
  identiques, le moteur jette la première de la main, spec 034). Après un clic, une Blessure de moins ; les boutons restent
  tant qu'il reste des points.
- **L2** — Une unité à deux Blessures (toxique) garde « Soigner (2) » après le premier soin s'il reste assez de points
  (spec 042, C33).
- **L3** — Retour en arrière (spec 024) : après « Jeter (1) », Ctrl+Z rend la Blessure et le point ; rien de propre à cette spec.

## Information cachée

Rien de caché, rien d'ajouté à la vue : points de soin, main et unités sont déjà dans `PlayerView` (spec 042, C38).

## Libellés (i18n)

Nouvelles clés (fr / en) :

| Clé | fr | en |
|---|---|---|
| `healing.throw_away` | Jeter (1) | Throw away (1) |
| `healing.heal_unit` | Soigner ({cost}) | Heal ({cost}) |
| `healing.short` | {cost} points de soin nécessaires | {cost} Healing points needed |
| `healing.lost_at_end_turn` | Il vous reste {points} point(s) de soin : ils seront perdus à la fin du tour. | You have {points} Healing point(s) left: they will be lost at the end of the turn. |
| `healing.lost_in_combat` | Vos {points} point(s) de soin seront perdus en entrant en combat. | Your {points} Healing point(s) will be lost when entering combat. |

`healing.short` avec `{cost}` = 2 : « 2 points de soin nécessaires » / « 2 Healing points needed » (un coût d'unité vaut 1 à 4 ;
au niveau 1 le bouton n'est jamais grisé avec des points, donc pas de singulier à prévoir).

Clés réutilisées, relues dans `assets/i18n/fr.json` de `main` :

- `healing.points` = « Soin : {points} » : inchangée, sur la ligne des points.
- `healing.wound` = « Jeter une Blessure (1) » et `healing.unit` = « Soigner {name} ({cost}) » : deviennent les **infobulles**
  des boutons (`healing.unit` avec `{name}` = « Gardes d'Utem », `{cost}` = 2 : « Soigner Gardes d'Utem (2) »). Elles restent
  donc dans la liste du test des clés (`unites.rs`).

## Interface

- **« Jeter (1) »** en haut à droite de chaque Blessure de la main, à la place du bouton « Défausser » du mode fin du tour
  (issue #22), infobulle `healing.wound` (C1, C2, L1 ; `PlayerView::hand`, actions légales).
- **« Soigner (n) »** en haut à droite de la tuile d'une unité blessée, à la place de « Renvoyer » (issue #69), infobulle
  `healing.unit` ; grisé avec l'infobulle `healing.short` quand les points ne suffisent pas (C3 à C5 ; unités de la vue,
  `PlayerView::healing_points`). Les boutons de capacité de l'unité restent dessous, grisés comme aujourd'hui (la maquette
  les cache : à corriger au codage).
- **Panneau de droite** : plus de boutons de soin ; « Soin : n » reste à la suite des points (C8).
- **Bandeau de fin du tour** : ligne `healing.lost_at_end_turn`, sous les lignes de repos (C9 à C11).
- **Infobulles du plateau** : ligne `healing.lost_in_combat` sur « Défier », « Incendier », « Entrer » quand une dépense est
  possible, et sur « Engager le combat » dès qu'il reste des points (C12, C13, Q5).
- **Placement** des boutons et de la ligne : vérification à l'œil.

**Parties préparées** (existantes, rien à ajouter) :

- `soins` (Blessure ×3, Tranquillité, Rage, sur le village) : jouer Tranquillité (Soin 1) ; « Jeter (1) » sur les trois
  Blessures ; ouvrir « Finir le tour… » : la ligne de perte ; Échap, jeter une Blessure : boutons et ligne disparaissent.
- `unites` (Golems gardiens blessés, niveau 2 ; cristal vert ; voisin des Rôdeurs) : Tranquillité de base (Soin 1) : « Soigner
  (2) » grisé sur les Golems ; retour en arrière, Tranquillité renforcée (Soin 2) : « Soigner (2) » actif, et la ligne de
  perte dans l'infobulle de « Défier » sur les Rôdeurs (Q5). Sa ligne de `docs/verification-manuelle.md` est mise à
  jour (« Soigner Golems gardiens (2) » devient « Soigner (2) » sur la tuile).

### Raccourcis clavier

Aucune touche nouvelle : la cible du soin (quelle unité) se choisit à la souris. La ligne de la touche Fin dans
`docs/raccourcis.md` devient : « Ouvrir le mode fin du tour (main vide : finir le tour directement, sauf s'il reste des points
de soin à dépenser) ».

## Tests existants touchés

Cherchés par leurs usages (`grep -rn '\.healing\b\|player_buttons\|healing_buttons'` dans `crates/*/tests` et `crates/*/src`) :

- `panel_offers_healing` (`crates/arcanum-ui/tests/unites.rs`, spec 042 C43) : remplacé par C1 et C3.
- `healing_buttons_follow_the_points` (`crates/arcanum-ui/tests/panneaux.rs`, spec 075 C32) : sa seconde moitié devient C8
  (panneau sans bouton) ; `player_buttons()` (`screen/panels.rs`) disparaît avec `GameScreen::healing`.
- Les tests de la main vide qui finit le tour directement (`boucle_et_fenetre.rs`, issue privée 25) : inchangés, sans point
  de soin (C11 ne vaut qu'avec une dépense possible).

## Hors périmètre

- Les effets qui soignent une unité sans points (Rajeunissement « rendre disponible », sorts `HealUnit`) : leurs boutons restent
  sur la carte jouée (spec 042, 057).
- Les soins achetés au village et au monastère (spec 041) : le bouton d'achat reste dans le menu du site ; les points achetés
  profitent des nouveaux boutons.
- Une confirmation modale avant de perdre les points : écartée (Q1).

## Décisions

Validées par Mathieu le 2026-12-01, sur les propositions de la rédaction :

- **Q1 — Forme de l'avertissement** : une ligne dans le bandeau de fin du tour et dans l'infobulle des boutons qui lancent un
  combat, sans question Oui / Non ni clic de plus.
- **Q2 — Quand prévenir** : seulement si une dépense est encore possible (un `SpendHealing` légal).
- **Q3 — Panneau de droite** : ses boutons de soin disparaissent ; « Soin : n » reste.
- **Q4 — Unité trop chère** : « Soigner (n) » grisé, infobulle « n points de soin nécessaires ».
- **Q5 — Avertissement avant un combat contre un ennemi défié** (Mathieu, 2026-12-01, au codage) : sur les deux. « Défier »
  prévient tant qu'une dépense est possible (dernier moment où les points se dépensent) ; « Engager le combat » rappelle la
  perte dès qu'il reste des points, même inutilisables (exception à Q2) (C12).

## Questions ouvertes

Aucune.
