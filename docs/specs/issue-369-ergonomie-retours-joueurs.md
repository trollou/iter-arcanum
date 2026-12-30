# #369 — Ergonomie : dernier tour, points à générer, validation des choix

- Statut : implémentée (PR #370), validée (Mathieu, 2026-12-25)
- Issue : #369 (milestone v0.7.0)
- Dépend de : spec #277 (combat), spec #20 (fenêtres de choix), spec 060 (tactiques), spec #198 (fantôme à plusieurs),
  spec #192 (annonce nommée), spec 074 (barre de menu) ; toutes implémentées
- Livret : MKUE p. 6, 3 ; p. 9 et p. 10 (phases) ; p. 11, 5 et 6.b. Aucune règle nouvelle ni changée
- Crates touchées : arcanum-ui, assets/i18n
- Maquette : branche `maquette/369-ergonomie-retours-joueurs`, captures plus bas
- Sans objet : Actions et événements, Critères mesurés

## Objectif

Le joueur voit que c'est son dernier tour de la manche, et la fenêtre de Provisions le lui rappelle. Il sait combien de
points générer pour parer ou vaincre avant de jouer sa première carte. Et il ne prend plus une carte ou une compétence par un
clic malheureux : il encadre, change d'avis, puis valide.

Origine : retours de joueurs (Mathieu, 2026-12-25), reproduits en 1600 × 900.

## Règles

- **Dernier tour de la manche** (MKUE p. 6, 3) : inchangé. La spec le montre mieux.
- **Provisions** (carte *Sparing Power* ; spec 060) : inchangé. Le choix d'avant le dernier tour est la dernière occasion de
  prendre les cartes posées ; poser une carte de plus reste permis.
- **Au bon moment** (carte *The Right Moment* ; Compendium, *Tactic Cards*, *The Right Moment* ; spec 060) : annoncé, un tour
  de plus suit, donc le tour en cours n'est pas le dernier (C4).
- **Points à atteindre** (MKUE p. 9, *Block Phase* ; p. 10, *Attack Phase*) : valeurs déjà calculées par le moteur.
- **Niveau pair et récompenses** (MKUE p. 11, 5 et 6.b) : mêmes choix, même ordre. Seul le geste change.

## Modèle

Termes d'interface nouveaux, au glossaire :

| Français | Code | Sens |
|---|---|---|
| Bandeau du dernier tour | `GameScreen::round_last_turn` (UI) | Bande sous la barre de menu pendant le dernier tour de la manche du joueur de l'écran. |
| Valeur à atteindre | `EnemyCard::goal` (UI) | « À parer : 4 » ou « À vaincre : 3 », en évidence sur la carte d'un ennemi. |
| Carte encadrée | `GameSession::framed_card` (UI) | La carte choisie dans une fenêtre de choix, pas encore prise : « Valider » la prend. |

Écran (`arcanum-ui`), rien dans l'état du moteur ni dans les sauvegardes :

- `GameScreen::round_last_turn: Option<String>`, lu aussi par la barre de menu et par Provisions (une seule fonction).
- `TacticDecision::warning: Option<String>`.
- `EnemyCard::goal: Option<IconValue>` ; `EnemyCard::stakes` ne garde que « Si non paré… ».
- `CombatScreen::expected: Option<InProgressPanel>` : le panneau de l'attaque ou de la parade qui s'ouvrirait, à 0 point,
  construit par la même fonction que `in_progress`.
- `ChoiceCard` remplace `LevelCard` et sert à `CardChoiceWindow` comme à `LevelChoiceWindow` : la carte hors zone, `selected`,
  `select: Option<Command>` et l'infobulle d'une carte refusée. `validate: Option<PurchaseButton>` sur les deux fenêtres ;
  absent des fenêtres de consultation (défausses), qui réutilisent `CardChoiceWindow`.
- `Command::SelectCard(usize)` encadre la carte de cette place. L'encadré vit dans la session et non dans `ScreenMode` : un
  effet « gagner » occupe déjà le mode (`ChoosingGain`). Toute autre commande l'efface, sauf `SelectSkill` (C17).

## Comportements attendus

### Dernier tour de la manche

- **C1** — Partie `fantome-annonce` (Première reconnaissance, Tovak, fantôme Goldyx), le fantôme a annoncé : bandeau « Dernier
  tour de la manche : le joueur fantôme a annoncé la fin ». Il reste jusqu'à la fin du tour, cartes jouées ou non.
  (`round_last_turn_banner_names_the_dummy`) — MKUE p. 6, 3
- **C2** — À deux (Sam et Léa), Léa a annoncé : Sam lit « Dernier tour de la manche : Léa a annoncé la fin ». Léa, qui a
  annoncé, n'a pas de bandeau, ni personne sans annonce. (`round_last_turn_banner_names_the_announcer`) — MKUE p. 6, 3
- **C3** — Même tour : la barre de menu dit « Manche 1/4 (dernier tour) » au lieu de « Manche 1/4 (tour 3) ». Le bandeau et la
  barre sont là pendant un combat aussi. (`menu_bar_says_last_turn_of_the_round`)
- **C4** — Au bon moment annoncé pendant ce tour (`TacticView::right_moment`) : plus de bandeau, et la barre redonne le numéro ;
  ils reviennent au tour de plus. (`right_moment_hides_the_last_turn_banner`)
- **C5** — Manche suivante, choix de la tactique ouvert, retrait d'une tactique par l'équipe, ou partie finie : pas de bandeau.
  (`no_last_turn_banner_between_rounds`)
- **C6** — Provisions avant le dernier tour, 5 cartes dessous : la fenêtre ajoute « Dernier tour de la manche : dernière
  occasion de prendre ces 5 carte(s) en main. », et « Retourner et prendre 5 carte(s) » est mis en avant
  (`PurchaseButton::primary`). « Poser la carte du dessus du deck » garde sa commande.
  (`sparing_power_warns_on_the_last_turn`)
- **C7** — Provisions avant un autre tour, ou sans carte dessous : ni avertissement ni bouton mis en avant. Longue Nuit :
  jamais. (`sparing_power_warns_only_with_cards_on_the_last_turn`)

### Points à générer

Départ : bac à sable, partie `combat-deux-ennemis`, Rôdeurs (armure 3, attaque 4) et Creuseurs (armure 3, attaque 3, fortifiés).

- **C8** — Phase de parade : la carte des Rôdeurs a pour valeur à atteindre « À parer : 4 » avec l'icône de parade, celle des
  Creuseurs « À parer : 3 ». Chevaucheurs de loups (attaque 3, vifs) : « À parer : 6 ([[swift]], 2 × 3) ». Un ennemi paré,
  vaincu, qui n'attaque pas, ou dont la parade a échoué n'en a pas. (`block_goal_on_each_attacker`) — MKUE p. 9, *Block Phase*
- **C9** — Phases à distance et d'attaque : « À vaincre : 3 » sur chaque ennemi qu'une attaque de la phase peut viser
  (`Combat::attack_targets`), avec l'icône de la phase, l'armure étant celle qui compte (réduite par Bouclier de glace :
  « À vaincre : 1 »). Rien en phase des dégâts. (`attack_goal_on_each_target`) — MKUE p. 10, *Attack Phase*
- **C10** — Rôdeurs seuls, phase de parade, aucune carte jouée : la barre d'action montre « 0 / 4 », à la place où « 2 / 4 »
  s'affichera après Rage, et sous la consigne. Les lignes utiles de ce panneau (vif, règle de l'élément) y sont aussi.
  (`single_attacker_shows_the_counter_at_once`)
- **C11** — Rôdeurs seuls, phase d'attaque : « 0 / 3 » et « Rôdeurs : armure 3 » avant la première carte ; de même à distance.
  (`single_target_shows_the_counter_at_once`)
- **C12** — Rôdeurs et Creuseurs : pas de compteur avant « Parer » ou « Cibler ». « Parer » sur les Rôdeurs, puis « 0 / 4 ».
  Un des deux paré, C10 s'applique à l'autre. (`several_enemies_wait_for_the_choice`) — D1
- **C13** — Tous les ennemis vaincus ou parés : pas de compteur. (`no_counter_without_a_goal`)

### Encadrer, puis valider

Départ : partie `niveau-pair-choix` (Tovak, niveau 2 ; Marche forcée et Vision nocturne révélées, Attaque givrante dans
l'offre commune ; Magie pure, Chemins de traverse, Agilité dans l'offre d'actions avancées).

- **C14** — À l'ouverture : rien d'encadré, « Choisissez d'abord une compétence. », cartes lisibles mais sans commande,
  « Valider » grisé. Plus de « Prendre » sur les cartes. (`level_window_starts_without_a_frame`)
- **C15** — Vision nocturne encadrée, puis Chemins de traverse : les deux sont encadrées, rien n'est joué, « Valider » s'active.
  Il joue `ChooseSkill` puis `GainAdvancedAction` (`Command::TakeLevelReward`). (`validate_takes_skill_and_card`) — MKUE
  p. 11, 6.b
- **C16** — Attaque givrante encadrée : seule Agilité s'encadre. Les autres sont grisées et gardent l'infobulle
  `skill.choice.common_note`. (`common_skill_leaves_only_the_lowest_card`) — MKUE p. 11, 6.b
- **C17** — Chemins de traverse encadrée, changer de compétence : Marche forcée garde la carte encadrée ; Attaque givrante, qui
  ne la permet pas, la retire et « Valider » se grise. (`changing_skill_keeps_an_allowed_card`)
- **C18** — Offre d'actions avancées vide : un clic encadre la compétence et « Valider » la prend seule. Compétence déjà prise
  (sauvegarde faite entre les deux choix) : les cartes s'encadrent aussitôt. (`skill_alone_is_validated_too`) — spec #20, C7
- **C19** — Fenêtres de l'artefact, du sort, de l'action avancée et de l'unité d'une récompense, de la carte d'un effet
  « gagner » et de Préparation : un clic encadre, un second clic ailleurs déplace l'encadré, « Valider » prend.
  (`choice_windows_frame_then_validate`, un cas par fenêtre)
- **C20** — Unité d'une récompense sans jeton de commandement libre : « Valider » ouvre le choix de l'unité à renvoyer, comme
  « Prendre » aujourd'hui (`ChooseDisband`). « Renoncer » et « Annuler » restent des clics simples, à côté.
  (`validating_a_unit_without_token_asks_for_a_disband`) — spec 045, C39
- **C21** — Touches : 1 à 3 encadrent la carte de cette place (sans effet sur une carte refusée), Entrée valide, sans effet si
  rien n'est encadré. (`number_frames_and_enter_validates`)
- **C22** — Deux choix de suite (deux artefacts, deux niveaux pairs) : la seconde fenêtre s'ouvre sans carte encadrée.
  (`next_window_starts_without_a_frame`)
- **C23** — Fenêtre de la tactique : son bouton « Prendre cette tactique » devient « Valider » ; rien d'autre n'y change.
  (`tactic_window_says_validate`) — D2

### Tests existants modifiés

La suite d'arcanum-ui passe sur la maquette quand `stakes` et `take` y sont gardés. Le modèle ci-dessus change donc :

- **`stakes` réduit à une ligne** : `block_stakes_on_two_lines` (`combat_et_offres.rs`),
  `block_phase_shows_summoned_monster_and_stakes` et `swift_block_shows_doubled_target` (`deroule_combat.rs`),
  `combat_shows_city_bonus` (`cites.rs`) : la ligne « À parer » se lit dans `goal`. Ces quatre tests échouent si on la retire.
- **« Prendre » devient l'encadré et « Valider »** (lecteurs de `take` et touches 1 à 3) : `competences.rs`, `offres.rs`,
  `ruines.rs`, `sites_fortifies.rs`, `villages_et_monasteres.rs`, `cartes_des_fenetres.rs`, `actions_avancees_mana.rs`,
  `artefacts.rs`, `tactiques.rs` (Préparation ; libellé de C23), `parcours_tutoriel_ecran.rs`, `tutoriel.rs`.
- Sans changement : le choix d'une couleur de cristal (`sites_d_aventure.rs`), et la fenêtre Offres, dont les
  « Apprendre », « Lancer » et « Recruter » restent.

## Cas limites et refus

- **L1** — Distorsion temporelle (spec 057) annoncée pendant le dernier tour : le tour de plus n'est pas dans la vue avant
  d'avoir commencé, le bandeau reste donc pendant les deux tours. Accepté : c'est rare, et la manche finit bien après.
- **L2** — Dernier tour de la **partie** (cité révélée, dernière cité conquise) : son message reste celui des specs 063 et 064,
  dans un bandeau orange à part sous la barre de menu (issue #470). Il n'est jamais en même temps que celui de la manche à plusieurs
  (`GameState::on_last_turn`).
- **L3** — Tour d'un ordinateur, pause de fin de tour ou bandeau de passage : pas de bandeau du dernier tour, il ne concerne
  que le joueur qui joue.
- **L4** — Fenêtre plus haute que l'écran : les cartes défilent, « Valider » reste visible sous la zone qui défile.
- **L5** — Double-clic sur une carte : il l'encadre, il ne la prend pas.
- **L6** — Une carte encadrée qui n'est plus prenable est ignorée (« Valider » grisé).

## Interactions avec l'existant

| Point | Question | Cas |
|---|---|---|
| Nombre de joueurs | Solo avec fantôme, à plusieurs, coopération avec fantôme | C1, C2 |
| Ordinateur | Rien : ni action ni vue nouvelles ; pas de bandeau pendant son tour | L3 |
| Retour en arrière | Encadrer n'est pas joué, donc rien à défaire ; un retour en arrière efface l'encadré | C15 |
| Sauvegarde | Format inchangé ; l'encadré n'est pas gardé au chargement | C18 |
| Tutoriel et explications | Étape 2.16 : la cible passe de l'offre à « Valider » une fois la carte encadrée ; Entrée sert d'abord à la bulle d'explication | C24 |

- **C24** — Tutoriel 2.16 : compétence, carte puis « Valider » sont visés l'un après l'autre, et le parcours du tutoriel par
  l'écran va jusqu'au bout. (`tutorial_played_through_the_screen_reaches_the_end`, existant, adapté)

Non concernés : temps de calcul (aucune action légale de plus).

## Information cachée

Rien de nouveau. Tout se lit déjà dans `PlayerView` : `dummy.announced`, `round_announced_by`, `tactic.right_moment`,
`tactic.stored`, `tactic_choice`, `game_end`, `combat`, `skill_choice_cards`.

## Libellés (i18n)

| Clé | fr | en | Paramètres |
|---|---|---|---|
| `round.last_turn.banner` | Dernier tour de la manche : {name} a annoncé la fin | Last turn of the round: {name} announced the end | nom, ou la clé suivante |
| `round.last_turn.dummy` | le joueur fantôme | the dummy player | |
| `menu.round_last` | Manche {round}/{limit} (dernier tour) | Round {round}/{limit} (last turn) | |
| `tactic.sparing_last_turn` | Dernier tour de la manche : dernière occasion de prendre ces {count} carte(s) en main. | Last turn of the round: last chance to take these {count} card(s) into your hand. | |
| `combat.enemy.armor_goal` | À vaincre : {armor} | To defeat: {armor} | armure qui compte |
| `choice.validate` | Valider | Confirm | |

Réutilisées : `combat.enemy.stakes_block` « À parer : {block} », `level_choice.skill_first`, `skill.choice.common_note`,
`turn_order.announced` et `dummy.announced` (gardées dans le panneau). Retirées si plus rien ne les lit : `tactic.take`,
`offers.take`, `reward.take`.

## Interface

Disposition vérifiée à l'œil ; captures de la maquette en 1600 × 900 dans
[`images/issue-369-ergonomie-retours-joueurs/`](images/issue-369-ergonomie-retours-joueurs/).

- **Bandeau du dernier tour** (C1 à C5) : bande orange, texte blanc, sur toute la largeur sous la barre de menu. Elle prend sa
  place au lieu de couvrir le plateau. [Capture](images/issue-369-ergonomie-retours-joueurs/dernier-tour.png)
- **Provisions** (C6, C7) : l'avertissement en orange au-dessus des boutons.
  [Capture](images/issue-369-ergonomie-retours-joueurs/provisions.png)
- **Valeur à atteindre** (C8, C9) : icône et texte en gras, plus gros, dans un cadre jaune, sous les valeurs de l'ennemi.
  [Parade à deux ennemis](images/issue-369-ergonomie-retours-joueurs/parade-deux-ennemis.png)
- **Compteur** (C10 à C13) : dans la barre d'action, plus gros qu'aujourd'hui, avant comme après la première carte.
  [Attaque contre un ennemi](images/issue-369-ergonomie-retours-joueurs/attaque-un-ennemi.png) (le compteur de parade a la même
  forme)
- **Fenêtre du niveau pair** (C14 à C18) : la carte entière se clique, encadrée comme une tactique ; « Valider » au centre,
  en bas. [Sans choix](images/issue-369-ergonomie-retours-joueurs/niveau-sans-choix.png),
  [encadrées](images/issue-369-ergonomie-retours-joueurs/niveau-encadre.png),
  [offre commune](images/issue-369-ergonomie-retours-joueurs/niveau-offre-commune.png)
- **Fenêtres de choix** (C19, C20) : même geste, même bouton.
  [Artefact](images/issue-369-ergonomie-retours-joueurs/recompense.png)

**Ce que la maquette apporte au code** : `round_last_turn` (`screen/turn_order.rs`), `expected` et `goal`
(`screen/combat.rs`), la bande (`app/mod.rs`), le cadre cliquable (`app/window_cards.rs`) et `frame_choices`
(`session/screen.rs`). À refaire : `ChoiceCard` au lieu des places comparées au dessin, les touches, le tutoriel, C4 et L3 à L6.

**Parties préparées** : `fantome-annonce` (C1, C3 ; finir deux tours), `combat-deux-ennemis` (C8 à C13), `niveau-pair-choix`
(C14 à C17), `sombre-terrier` (C19, artefact). Une nouvelle, `provisions-dernier-tour` : manche 2, Nuit, Provisions prise, cartes
dessous, fantôme ayant annoncé ; elle s'arrête sur la fenêtre de Provisions (C6). On y arrive depuis `fantome-annonce` par des
actions légales (fait à la maquette : manche 2, tour 6, 5 cartes dessous).

### Raccourcis clavier

`docs/raccourcis.md` : 1 à 3 **encadrent** la carte de cette place au lieu de la prendre ; Entrée prend la carte encadrée
(« Valider »), dans toutes les fenêtres de C14 à C20 (C21).

## Hors périmètre

- **Combat entre joueurs** (specs #252 et #284) : son écran ne change pas.
- **Couleur d'un cristal, sorts contre les autres joueurs** (spec #206) : fenêtres sans carte à encadrer ou décision d'un autre
  type, inchangées.
- **Achats et recrutements** (monastère, tour de mage, fenêtre Offres) : inchangés : on y vient exprès, et un achat s'annule
  tant qu'il ne révèle rien.
- **Dernier tour de la partie** (L2).

## Questions ouvertes

Aucune.

## Décisions

- **D1** (Mathieu, 2026-12-25) — Contre plusieurs ennemis, « À parer » en évidence suffit ; le compteur attend le clic sur
  « Parer ». Même mise en évidence pour l'attaque. Cas : C8, C9, C12.
- **D2** (Mathieu, 2026-12-25) — Le bouton s'appelle « Valider », comme dans les autres fenêtres. La fenêtre de la
  tactique, qui disait « Prendre cette tactique », prend le même libellé (confirmé à la validation). Cas : C15, C19, C23.
- **D3** (Mathieu, 2026-12-25) — « Encadrer puis valider » vaut aussi pour les fenêtres de récompense. Les deux autres
  fenêtres du même type, l'effet « gagner » et Préparation, suivent (confirmé à la validation). Cas : C19.
- **D4** (Mathieu, 2026-12-25) — Une seule spec pour les trois retours.

Précisions de l'implémentation (2026-12-25) :

- **Une seule fenêtre de choix à la fois**, dans l'ordre des actions légales (artefact, sort, niveau pair, action avancée, unité,
  effet « gagner », Préparation) : écran, touches et encadré lisent la même fonction (`open_choice`).
- **Unité à renvoyer** (C20) : pendant ce choix, encadrer une autre unité le quitte. Depuis l'issue #377, l'unité choisie reste
  encadrée, « Choisir l'unité à renvoyer » et « Annuler » remplacent « Valider » dans la fenêtre (plus de bandeau par-dessus),
  et la fenêtre se place au-dessus du panneau des unités.
- **Barre de menu pendant la pause d'un ordinateur ou le bandeau de passage** : L3 ne porte que sur le bandeau ; la barre dit déjà
  « (dernier tour) » pour le joueur qui va jouer.
- **Touches** (C21) : 1 à 9 au lieu de 1 à 3, car Préparation montre jusqu'à une dizaine de cartes.
- **Touche dite au survol** : le comportement C22 de la spec 071 est retiré pour les cartes à choisir, qui n'ont plus de bouton
  « Prendre » pour porter « Raccourci : 2 » ; il reste pour la couleur du cristal et les paiements de l'offrande. Ses trois tests
  sont supprimés (`numbered_choices_show_shortcut`, `spell_take_shows_shortcut`, `unit_reward_take_shows_shortcut`). Choix du
  coordinateur (cartes sans rappel des touches, comme sur la maquette), facile à changer, pas encore confirmé par Mathieu.
