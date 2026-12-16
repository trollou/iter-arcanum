# #277 — Ergonomie du combat contre les monstres

- Statut : à valider
- Issue : #277 (milestone v0.5.0)
- Dépend de : 031 et 070 (déroulé et écran du combat), #130 (barre des étapes, panneau en cours), 042 (unités,
  assignation des dégâts), #98 (vol de la carte jouée), 081 (son), #156 (tutoriel, bulles 2.x), #252 (combat entre
  joueurs : bandeau d'action, bouton principal)
- Livret : MKUE p. 8, *Combat with Enemies* 3.a à 3.d ; p. 9 et p. 10 ; rien de nouveau dans les règles
- Crates touchées : arcanum-core (attaque ou parade ouverte par la première carte, trois champs de vue), arcanum-i18n
  (libellés), arcanum-audio (son de coup), arcanum-ui
- Origine : issue #277, constats de Mathieu **M1 à M4** et constats joués **C1 à C10** (notés ici **#M1**, **#C1**…
  pour ne pas les confondre avec les cas de test), propositions **P1 à P9** ; captures `i277-01` à `i277-45` des fichiers
  du projet (`captures/`), parties `combat-deux-ennemis` et `unites`. Décisions de Mathieu du 2026-12-15 (Q1 à Q5 de
  l'issue) : barre d'action en bas, étapes cliquables en plus du bouton principal, pas de « (facultative) »,
  assignation pas à pas par des boutons qui disent leur conséquence, « Fin du combat » mis en avant sans fin
  automatique.
- Maquette : aucune (schéma ci-dessous ; voir Questions ouvertes, Q3).
- Implémentation en **trois fils** successifs sur la même branche (Effort High) :
  **fil 1** moteur et vue (C1 à C11) ; **fil 2** barre d'action, étapes, bouton principal, ciblage, raccourci,
  tutoriel (C12 à C25) ; **fil 3** assignation, dégâts montrés, son, victoire, retouches, parties préparées,
  vérification à l'œil de tout le combat, docs, PR prête (C26 à C38). Chaque fil écrit ses tests rouges, son code,
  passe `scripts/verifier.sh` et pousse ; seul le fil 3 passe la PR « prête ».

## Objectif

Combattre les monstres avec moins de clics et moins de trajets de souris. Toute l'action se commande en bas, juste
au-dessus de la main : une barre d'action dit quoi faire, et son bouton principal, toujours à la même place, dit ce
qu'il fait (« Passer à la parade », « Valider l'attaque », « Fin du combat »). Contre un seul ennemi, la première carte
jouée ouvre l'attaque ou la parade : plus de bouton « Attaquer » ni « Parer ». L'assignation des dégâts annonce la
conséquence de chaque clic, et l'écran montre les coups reçus et la victoire.

## Règles

Aucune règle nouvelle. Les renvois utiles :

- **Choisir les cibles, puis jouer** (MKUE p. 9, *Ranged and Siege Attack Phase* 2 et 3 ; p. 10, *Attack Phase* 1) :
  l'ordre ne change pas, l'attaque est toujours déclarée (`AttackDeclared`) avant sa première carte. Quand une seule
  déclaration est possible, le moteur la fait lui-même, avec la première action qui en a besoin (C1 à C7).
- **Une seule cible pour une parade** (MKUE p. 9, *Block Phase* 3) : de même, quand une seule parade peut être
  déclarée, la première carte de Parade la déclare (C4 ; à confirmer, Q2).
- **Pas de réserve de points** (MKUE p. 9, *Ranged and Siege Attack Phase* 8 ; *Block Phase* 10) : inchangé. Une carte
  d'Attaque ne se joue toujours que dans une attaque ; avec plusieurs cibles possibles, il faut d'abord en choisir
  (C6, spec 031 C10 et C15 restreints à ce cas).
- **Assignation des dégâts** (MKUE p. 9, *Assign Damage Phase* 3 à 5 ; p. 10, 6 ; spec 042) : moteur inchangé,
  toujours pas à pas (un clic envoie les dégâts restants d'un ennemi sur une cible). La vue annonce le résultat de
  chaque assignation possible, calculé par le moteur lui-même (C8, C9).
- **Fin du combat** (MKUE p. 10, *Combat Outcomes* 1) : inchangé (`EndCombat`) ; pas de fin automatique quand le
  dernier ennemi tombe (décision Q5) : le joueur peut encore jouer un effet.

## Modèle

Termes du glossaire : attaque, parade, attaque à distance et de siège, phase, assignation des dégâts, Blessure,
Gloire, Réputation, unité blessée. Aucun terme de jeu nouveau. « Barre d'action » et « bouton principal » sont des
termes d'interface (spec #252).

**Moteur, sans donnée nouvelle dans l'état sauvegardé** :

- **Ouverture implicite** : pendant un combat contre des monstres (pas un combat entre joueurs), sans attaque ni
  parade en cours, quand exactement **une** action `DeclareAttack` est légale, toute action qui ne serait légale
  qu'une fois cette attaque déclarée (carte d'Attaque, de côté, renforcée par Concentration, capacité d'unité,
  compétence, conversion de Mouvement) devient légale ; décidée, elle produit d'abord l'`AttackDeclared` de cette
  déclaration, puis ses propres événements. Une action déjà légale sans l'attaque (Concentration de base, qui donne
  du mana) n'ouvre rien. `ResolveAttack` n'est jamais rendue légale ainsi (une attaque vide ne se valide pas).
  Même règle pour la parade avec exactement une action `DeclareBlock` légale (Q2). Les actions `DeclareAttack` et
  `DeclareBlock` restent légales : un joueur automatique peut toujours déclarer d'abord.
- Aucun événement ni action nouveaux : le format des sauvegardes ne change pas (elles rejouent des événements).

**Vue (arcanum-core)** :

- `Combat::fame` : la Gloire gagnée par les ennemis vaincus ou détruits de ce combat (après la moitié de la
  forteresse d'un autre joueur, spec #191), cumulée par l'application des événements comme `Combat::history` (C10).
  La Réputation du combat se lit déjà dans l'historique (`CombatRecord::Reputation`).
- `PlayerView::damage_previews` : pendant l'assignation, pour chaque `AssignDamage` légale, ce que ferait ce clic,
  calculé en décidant l'action (pas de second calcul des règles) : Blessures de l'unité (0, 1 ou 2), unité détruite,
  dégâts qui restent à assigner, et ce qui part sur le héros dans le même clic (Blessures, toxique, paralysant,
  assommé) (C8).
- `PlayerView::undamageable_units` : pendant l'assignation, les unités du joueur qui ne peuvent pas recevoir de dégâts
  et pourquoi : déjà blessée, déjà touchée dans ce combat (`damaged`), aucune unité ce tour (modificateur
  `NoDamageToUnits`). Les unités écartées par un incendie ou un donjon ont déjà leur ligne (`burn.no_units`) (C9).

**Session (arcanum-ui, jamais sauvegardée)** :

- Plus de cibles cochées (`CombatChoice::targets` retiré) : la cible choisie est l'attaque déclarée du moteur (C19).
- Le rang, dans `Combat::history`, de la première ligne pas encore montrée en bilan (dégâts reçus), remis à jour à
  chaque commande du joueur (C29).
- L'instant où le bouton principal a changé de sens, pour la garde contre le double-clic (C17).

**Repères de l'écran** (le combat garde sa zone ; la barre d'action remplace le panneau en cours et, en combat, le
bandeau du choix en cours) :

```
┌ Combat ──────────────────────────────────────────────────────────────────────────────────────────┐
│ [✓ Distance et siège] — [✓ Parade] — [✓ Dégâts] — (4 Attaque) — [Fin du combat]  [Voir le plateau] │ étapes (C12, C13)
│ ┌───────────────┐ ┌───────────────┐                                                               │
│ │ Rôdeurs  🛡3 ⚔4 │ │ Creuseurs ... │  cartes d'ennemi : clic = cibler (C19), « Parer » si plusieurs│
│ └───────────────┘ └───────────────┘                                                               │
│                                                                                                    │
│ ┌ barre d'action ─────────────────────────────────────────────────────────────────────────────┐   │
│ │ Rôdeurs : jouez des cartes d'Attaque, ou finissez le combat.      (consigne ou bilan, C20)   │   │
│ │ Rage, Concentration · Rôdeurs : armure 3 · ⚔ 6 / 3                        [Annuler] [Valider │   │
│ │ (ou : choix de Concentration, boutons d'assignation, dégâts reçus)                l'attaque] │   │ bouton principal
│ └──────────────────────────────────────────────────────────────────────────────────────────────┘   │ à place fixe (C15)
├ Unités ─────────── Main ──────────────────────────────────────────────────────────────────────────┤
```

Les icônes du schéma sont celles du jeu (images), pas des caractères.

## Actions et événements

Aucune action ni aucun événement nouveaux. Ce qui change dans la légalité :

| Action | Validation (refusée si…) | Événements produits |
|---|---|---|
| Une action qui ne serait légale qu'avec une attaque en cours, sans attaque ni parade en cours | plus d'une `DeclareAttack` légale, ou aucune ; refusée même avec l'attaque déclarée ; combat entre joueurs ; `ResolveAttack` | `AttackDeclared { targets }` de la seule déclaration légale, puis ceux de l'action |
| Une action qui ne serait légale qu'avec une parade en cours, sans attaque ni parade en cours (Q2) | plus d'une `DeclareBlock` légale, ou aucune ; refusée même avec la parade déclarée ; `ResolveBlock` | `BlockDeclared { target }`, puis ceux de l'action |

Aucun point de non-retour nouveau : l'action et sa déclaration s'annulent ensemble (un seul retour en arrière).

## Comportements attendus

### Fil 1 : moteur et vue (arcanum-core)

Départ : partie arrangée (`fight`, `fight_prowlers_with` de `crates/arcanum-core/tests/deroule_combat.rs`), Rôdeurs
(`enemies.ron`, Prowlers : armure 3, attaque physique 4, gloire 2) sur les orques ②, Creuseurs (Diggers : armure 3,
attaque 3, fortifiés, gloire 2) sur la colline.

- **C1** — Contre les Rôdeurs seuls, en phase d'attaque, sans attaque en cours : Rage, option Attaque 2, est légale ;
  la jouer produit `AttackDeclared { targets: [Rôdeurs] }` puis la carte jouée, et l'attaque en cours compte 2.
  Rage de côté (Attaque 1) aussi. (`playing_an_attack_card_opens_the_attack_on_the_only_enemy`) — MKUE p. 10,
  *Attack Phase* 1
- **C2** — Contre les Rôdeurs seuls, en phase d'attaque à distance : Célérité renforcée avec le dé blanc (Attaque à
  distance 3) est légale et ouvre l'attaque ; Rage (Attaque 2, mêlée) et toute carte de côté restent refusées.
  (`ranged_card_opens_the_ranged_attack`) — MKUE p. 9, *Ranged and Siege Attack Phase* 3 et 3.b
- **C3** — Concentration de base (un jeton de mana), légale sans attaque, ne déclare rien ; Concentration renforcée
  sur Rage (Attaque 4 + 2) ouvre l'attaque. (`mana_card_opens_nothing_boost_on_attack_does`) — MKUE p. 8, 6
- **C4** — Contre les Rôdeurs seuls, en phase de parade : Rage, option Parade 2, est légale et produit
  `BlockDeclared { target: Rôdeurs }` puis la carte ; la parade en cours compte 2. Avec deux ennemis dont un déjà
  paré, la première Parade vise l'autre. (`playing_a_block_card_opens_the_block_on_the_only_attacker`) — MKUE p. 9,
  *Block Phase* 3 (selon Q2)
- **C5** — La capacité « Attaque ou Parade 2 » des Paysans (partie `unites`), option Attaque, ouvre l'attaque contre
  les Rôdeurs seuls, comme une carte. (`unit_ability_opens_the_attack`) — spec 042
- **C6** — Contre les Rôdeurs et les Creuseurs, aucune carte d'Attaque n'est légale sans attaque déclarée : trois
  déclarations sont possibles (spec 031 C10, test `fortified_enemy_is_a_target_in_both_attack_phases`). Une fois un
  ennemi vaincu, il n'en reste qu'une : C1 s'applique. (`several_possible_targets_need_a_declared_attack`) — MKUE p. 9,
  *Ranged and Siege Attack Phase* 2
- **C7** — Après C1, un retour en arrière (`undo`) ramène avant la carte **et** la déclaration : plus d'attaque en
  cours, « Fin du combat » de nouveau légale. (`undo_closes_the_attack_the_card_opened`) — spec 024
- **C8** — Partie `unites` (Arythea niveau 3, armure 3 ; Paysans disponibles, armure 3 ; Golems gardiens blessés) :
  en assignation des 4 dégâts des Rôdeurs, `damage_previews` a deux entrées. Sur les Paysans : une Blessure à
  l'unité, et, plus aucune autre unité ne pouvant en recevoir, le reste (1) va au héros, 1 Blessure. Sur le héros :
  2 Blessures. Chaque aperçu est égal à ce que produit l'action une fois jouée.
  (`damage_preview_matches_the_assignment`) — MKUE p. 9, *Assign Damage Phase* 4.a et 5.a
- **C9** — Dans la même situation, `undamageable_units` cite les Golems gardiens, « déjà blessée ». Sous le
  modificateur « pas de dégâts aux unités ce tour » (spec 053), toutes les unités y sont, avec cette raison.
  (`undamageable_units_say_why`) — MKUE p. 9, *Assign Damage Phase* 4
- **C10** — Les Rôdeurs vaincus, `Combat::fame` vaut 2 ; les deux ennemis vaincus, 4. Un ennemi détruit par un sort
  compte aussi (spec 054). (`combat_fame_adds_the_defeated_enemies`) — MKUE p. 9, *Ranged and Siege Attack Phase* 5.b
- **C11** — Les variantes d'aperçu sont couvertes : unité résistante qui n'est pas blessée (Golems gardiens sains,
  armure 3 et résistance physique, contre les 3 dégâts physiques des Creuseurs, `unit_absorbs`), toxique (2 Blessures à l'unité), paralysant (unité détruite), héros
  assommé (partie `combat-assomme`). (`damage_preview_variants`) — MKUE p. 9, 4.b ; p. 10, 6

Tests existants qui changent de sens (fil 1, à signaler en PR) : dans `crates/arcanum-core/tests/deroule_combat.rs`,
`attack_cards_need_an_open_attack` (spec 031 C10) et `block_cards_need_an_open_block` (C15) jouent contre les
Rôdeurs seuls : ils passent à deux ennemis (le refus reste vrai quand plusieurs déclarations sont possibles), C1 et
C4 couvrent l'ennemi seul. Les autres tests qui supposent une carte d'Attaque injouable contre un ennemi seul sans
déclaration apparaîtront au premier passage complet ; le fil 1 les liste dans la PR. Les joueurs automatiques et les
parcours rejoués par l'explorateur voient plus d'actions légales en combat : le fil 1 vérifie les parcours
(`parcours_*.rs`) et le note.

### Fil 2 : barre d'action, étapes, bouton principal, ciblage (arcanum-ui)

Ces cas se testent sur `combat_screen` et `GameSession`, sans fenêtre (ADR 0006).

- **C12** — Les étapes s'appellent « Distance et siège », « Parade », « Dégâts », « Attaque », « Fin du combat »
  (cinq étapes ; la dernière est faite quand le combat est fini). (`combat_steps_have_short_labels`) — #M4
- **C13** — Seule l'étape suivante a une commande, la même que le bouton principal (C15), et une infobulle qui dit la
  suite : en phase à distance, « Ensuite, ils attaquent : Rôdeurs » ; en parade, ce que coûte de ne rien parer (C35) ;
  en phase d'attaque, « Fin du combat » a pour infobulle les ennemis non vaincus, s'il en reste. Les autres étapes n'ont
  pas de commande. (`only_the_next_step_is_clickable`) — P2
- **C14** — Pendant une attaque ou une parade en cours, l'étape suivante reste affichée, sans commande, avec
  l'infobulle « Validez ou annulez l'attaque en cours » (ou la parade). (`next_step_is_locked_during_an_attack`) — #M1
- **C15** — Le bouton principal (`CombatScreen::primary`, qui remplace `phase_button` et le `resolve` du panneau en
  cours) dit ce qu'il fait :
  - phase à distance, rien en cours : « Passer à la parade » ;
  - phase de parade, rien en cours, au moins un ennemi qui attaque non paré : « Ne pas parer » ; tous parés :
    « Passer à l'attaque » ;
  - phase d'attaque, rien en cours : « Fin du combat » ;
  - attaque ou parade en cours : « Valider l'attaque » ou « Valider la parade », sans commande si elle ne suffit pas ;
  - Invocateurs en attente (issue #8) : « Laisser invoquer » ;
  - dégâts à assigner : pas de bouton principal (les boutons d'assignation sont dans la barre, C26).
  (`primary_button_says_what_it_does`) — P1
- **C16** — Entrée déclenche le bouton principal quand il a une commande, hors mode choix (étend la ligne Entrée de
  `docs/raccourcis.md`, qui ne validait que l'attaque ou la parade) ; Échap annule toujours l'attaque ou la parade
  insuffisante. (`enter_triggers_the_primary_button`) — #C6
- **C17** — Garde contre le double-clic : pendant 0,5 s après un changement de libellé du bouton principal, ni un clic
  sur lui ou sur l'étape suivante, ni Entrée n'agissent. Fonction pure `primary_armed(changed_at, now)`, testée seule.
  (`primary_button_ignores_a_double_click`) — #C1
- **C18** — Plus de bouton « Attaquer » (`CombatScreen::attack` retiré) : contre les Rôdeurs seuls, la main propose
  Rage en Attaque (C1), et la jouer affiche l'attaque en cours dans la barre. En phase à distance sans carte d'attaque
  à distance (partie `combat-deux-ennemis`, Rôdeurs seuls défiés : Marche, Promesse, Concentration, Rage), rien ne s'ouvre et « Passer à la parade » reste.
  (`no_attack_button_a_card_opens_the_attack`) — #M1, P5
- **C19** — Plusieurs cibles possibles (Rôdeurs et Creuseurs) : la carte de chaque ennemi ciblable porte une commande
  (`EnemyCard::toggle`, qui remplace la case « Cibler »). Sans attaque en cours, un clic déclare l'attaque contre cet
  ennemi ; la carte est marquée ciblée (`EnemyCard::targeted`). Tant qu'aucune carte ni unité n'a été jouée dans
  l'attaque, cliquer un autre ennemi revient en arrière puis déclare l'attaque contre les deux, dans l'ordre du combat,
  et recliquer un ennemi ciblé le retire (sans cible, plus d'attaque en cours). Une fois une carte jouée, les cartes
  d'ennemi n'ont plus de commande et disent « Annulez l'attaque pour changer de cibles ».
  (`clicking_enemy_cards_chooses_the_targets`) — P5, #C5
- **C20** — La consigne de la barre (`CombatScreen::hint`, qui remplace `phase_hint`, montée de la tête de l'écran) :
  contre un seul ennemi, elle le nomme (« Rôdeurs : jouez des cartes d'Attaque, ou finissez le combat. ») ; contre
  plusieurs, elle dit de cliquer les cibles. (`hint_names_the_only_enemy`) — P1
- **C21** — Attaque contre une seule cible : « Rôdeurs : armure 3 » au lieu de « Il faut la somme des armures : 3 »,
  gardé pour plusieurs cibles. Attaque ou parade insuffisante : « il manque 1 » à côté du total (« 2 / 3 »).
  (`in_progress_says_what_is_missing`) — #C8
- **C22** — Le bouton « Annuler » de l'attaque ou de la parade insuffisante passe à gauche du bouton principal
  (`CombatScreen::cancel`), même commande qu'aujourd'hui (spec 070, `cancel_command`). (`cancel_sits_by_the_primary`)
- **C23** — En combat, le bandeau du choix en cours (carte à renforcer avec Concentration, mana, carte à défausser)
  s'affiche dans la barre d'action, à la place de la consigne, et non plus au-dessus d'elle ; la barre garde une
  hauteur fixe. Vérification à l'œil (partie `combat-deux-ennemis`, Concentration renforcée) — #C7
- **C24** — Tutoriel (spec #156) : la bulle 2.11 (« Attaquez les Chevaucheurs de loups ») est fondue dans la 2.12 (jouer
  la Rage renforcée ouvre l'attaque) ; selon Q2, la 2.5 (« Parez leur attaque… ») dans la 2.6, son texte sur Vif repris.
  Le parcours du tutoriel par l'écran va jusqu'au bout. (`tutorial_played_through_the_screen_reaches_the_end`,
  existant, et ses cibles de bulles) — P5
- **C25** — L'explication de la phase à distance finit par « Rien à faire ? Passez à la parade. » (au lieu de « à la
  phase suivante »). (`explications`, texte seul)

### Fil 3 : assignation, dégâts montrés, victoire, retouches (arcanum-ui, arcanum-audio)

- **C26** — Assignation dans la barre d'action, plus en tête d'écran : un groupe par ennemi (« Rôdeurs : 4 dégâts à
  assigner »), un bouton par cible légale dont le libellé dit la conséquence, tiré de `damage_previews` (C8) :
  « Paysans : 1 Blessure, le reste au héros : 1 Blessure(s) » et « Héros : 2 Blessure(s) ». Un clic assigne, puis les
  boutons se recalculent. (`damage_buttons_say_their_outcome`) — P6, #M3, #C3
- **C27** — Les unités écartées sont citées sous les boutons avec leur raison (`undamageable_units`, C9) :
  « Golems gardiens : déjà blessée ». (`excluded_units_are_listed`) — #C3
- **C28** — Le bouton d'une unité porte l'unité qu'il vise (`Button::unit`) ; au survol, sa tuile du panneau des unités
  est mise en évidence (dessin : vérification à l'œil, partie `unites`). (`damage_button_names_its_unit`) — P6
- **C29** — Bilan des coups reçus : après des dégâts (assignés ou automatiques sans unité), la barre montre une ligne par
  ennemi qui a frappé, tirée des lignes nouvelles de `Combat::history` (`CombatRecord::Damage`, `UnitDamage`,
  `UnitDestroyed`, `KnockedOut`) : « Rôdeurs : 4 dégât(s), 2 Blessure(s) ». Elle reste jusqu'à la commande suivante du
  joueur. (`damage_taken_stays_until_next_command`) — P7, #C2
- **C30** — L'ennemi qui frappe tremble : fonction pure `struck_enemies(history_before, history_now)` (les ennemis
  d'une ligne de dégâts nouvelle), testée seule ; le tremblement se dessine, vérification à l'œil.
  (`struck_enemies_are_the_new_damage_lines`) — P7
- **C31** — Chaque Blessure reçue en main vole de la carte de l'ennemi à sa place dans la main, comme le vol de la
  carte jouée (spec #98, `card_flight.rs`), animations actives seulement : fonction pure testée seule.
  (`wounds_fly_from_the_enemy_to_the_hand`) — P7
- **C32** — Son de coup : un repère nouveau `Cue::Hit` joue sur `WoundsTaken` et `DamageAssignedToUnit` (un ennemi
  frappe), à la place de `Cue::Wound`, qui reste pour `WoundFromCard` et `UnitWounded`. Le fichier
  `assets/sounds/effects/hit.ogg` (CC0, CC BY ou CC BY-SA, ligne dans `LICENSES.md`, ~-16 LUFS) est choisi par Mathieu
  à l'oreille sur une planche d'écoute (`scripts/sons/`). (`enemy_hit_plays_the_hit_cue`, test `audio.rs`) — P7
- **C33** — Victoire : quand le dernier ennemi tombe, la consigne devient « Tous les ennemis sont vaincus : +2 Gloire,
  Réputation +1 » (Rôdeurs errants, `Combat::fame` et `CombatRecord::Reputation` ; sans changement de réputation, la
  seconde partie manque), et le bouton principal « Fin du combat » est mis en avant (`PrimaryButton::emphasized`).
  (`victory_is_announced_and_end_is_emphasized`) — P8, #C4
- **C34** — Un ennemi paré est marqué (`EnemyCard::blocked`) : bouclier et attaque barrée sur sa carte (dessin :
  vérification à l'œil, partie `combat-deux-ennemis`). (`blocked_enemy_is_flagged`) — P9, #C9
- **C35** — En phase de parade, avec au moins deux ennemis qui attaquent non parés, la barre dit ce que coûte de ne
  rien parer, si tout va au héros : « Sans parade : 7 dégât(s), 4 Blessure(s) » (Rôdeurs 4 et Creuseurs 3 contre
  l'armure 2 d'Arythea niveau 1, chaque ennemi compté à part) ; c'est aussi l'infobulle de « Ne pas parer » et de
  l'étape suivante, même contre un seul ennemi. (`no_block_cost_is_totalled`) — P9, #C9 ; MKUE p. 9, *Assign Damage
  Phase* 5.b ; Compendium, *Combat* S38
- **C36** — Docs : `docs/raccourcis.md` (Entrée, Échap : « jusqu'avant la carte qui l'a ouverte »), spec #130 (C10,
  C11 : renvoi à cette spec), `docs/architecture.md` (barre d'action), `docs/reference/index-par-notion.md` (colonne
  Spec des quatre phases), `docs/verification-manuelle.md` si une partie change. (sans test)
- **C37** — Libellés : tous ceux du tableau existent en fr et en en, et les clés retirées n'existent plus (test
  existant des libellés manquants). — ADR 0003
- **C38** — Vérification à l'œil de tout le combat sur les parties `combat-deux-ennemis` (un puis deux ennemis,
  Concentration), `unites` (assignation) et `combat-assomme` ; captures `i277-v*`. (sans test)

## Cas limites et refus

- **L1** — Ennemi doublement fortifié en phase à distance : aucune `DeclareAttack` légale, rien ne s'ouvre ; le
  bouton principal est « Passer à la parade » (spec 043, ennemi non ciblable).
- **L2** — Combat entre joueurs : l'ouverture implicite ne s'y applique pas (actions de duel à part, spec #194) ; son
  écran ne change pas dans cette spec (Q1).
- **L3** — Invocateurs en attente (`summons_held`, issue #8) : seules la Bannière de terreur et « Laisser invoquer »
  sont légales, rien ne s'ouvre.
- **L4** — Retour en arrière impossible (point de non-retour juste avant) : changer de cibles (C19) passe par un retour
  en arrière ; s'il est refusé, la carte d'ennemi n'a pas de commande. Le tutoriel, qui interdit « Annuler », n'a qu'un
  ennemi.
- **L5** — Assaut coopératif (spec #197) : chaque joueur combat ses propres ennemis ; l'ouverture implicite suit ses
  propres actions légales, comme la barre.
- **L6** — La garde contre le double-clic ne touche ni « Annuler », ni les boutons d'assignation, ni les cartes.
- **L7** — Animations coupées (`ARCANUM_ANIMATION_SCALE` à 0 ou préférence) : pas de tremblement ni de vol ; le bilan
  (C29) reste.

## Information cachée

Rien de caché : le combat ne concerne que le joueur. Champs de vue ajoutés : `Combat::fame` (C10),
`PlayerView::damage_previews` (C8), `PlayerView::undamageable_units` (C9). Tout le reste se lit déjà dans la vue
(`Combat::history`, `Combat::in_progress`, `CombatEnemy::blocked`, armure du héros).

## Libellés (i18n)

Clés nouvelles ou dont la valeur change (fr / en) :

| Clé | fr | en | Cas |
|---|---|---|---|
| `combat.phase.ranged` (valeur) | Distance et siège | Ranged and siege | C12 |
| `combat.phase.block` (valeur) | Parade | Block | C12 |
| `combat.phase.damage` (valeur) | Dégâts | Damage | C12 |
| `combat.phase.attack` (valeur) | Attaque | Attack | C12 |
| `combat.phase.end` | Fin du combat | End of combat | C12 |
| `combat.primary.to_block` | Passer à la parade | Move on to blocking | C15 |
| `combat.primary.no_block` | Ne pas parer | Don't block | C15 |
| `combat.primary.to_attack` | Passer à l'attaque | Move on to attacking | C15 |
| `combat.primary.end` | Fin du combat | End the combat | C15, C33 |
| `combat.next.attackers` | Ensuite, ils attaquent : {enemies} | Next, they attack: {enemies} | C13 |
| `combat.next.undefeated` | Non vaincus : {enemies} | Not defeated: {enemies} | C13 |
| `combat.next.locked_attack` | Validez ou annulez l'attaque en cours | Resolve or cancel the current attack | C14 |
| `combat.next.locked_block` | Validez ou annulez la parade en cours | Resolve or cancel the current block | C14 |
| `combat.hint.ranged_one` | {enemy} : jouez une attaque à distance ou de siège, ou passez à la parade. | {enemy}: play a ranged or siege attack, or move on to blocking. | C20 |
| `combat.hint.block_one` | {enemy} : jouez des cartes de Parade, ou ne parez pas. | {enemy}: play Block cards, or don't block. | C20 |
| `combat.hint.attack_one` | {enemy} : jouez des cartes d'Attaque, ou finissez le combat. | {enemy}: play Attack cards, or end the combat. | C20 |
| `combat.phase_hint.ranged` (valeur) | Cliquez les ennemis à attaquer à distance ou de siège, ou passez à la parade. | Click the enemies to hit with ranged or siege attacks, or move on to blocking. | C20 |
| `combat.phase_hint.attack` (valeur) | Cliquez les ennemis à attaquer, puis jouez des cartes d'Attaque. | Click the enemies to attack, then play Attack cards. | C20 |
| `combat.target_add` | Cibler {enemy} | Target {enemy} | C19 |
| `combat.target_remove` | Retirer {enemy} de l'attaque | Remove {enemy} from the attack | C19 |
| `combat.target_locked` | Annulez l'attaque pour changer de cibles | Cancel the attack to change targets | C19 |
| `combat.armor_one` | {enemy} : armure {armor} | {enemy}: armor {armor} | C21 |
| `combat.missing` | il manque {count} | {count} short | C21 |
| `combat.no_block_cost` | Sans parade : {damage} dégât(s), {wounds} Blessure(s) | Without blocking: {damage} damage, {wounds} Wound(s) | C13, C35 |
| `combat.victory` | Tous les ennemis sont vaincus : +{fame} Gloire | All enemies are defeated: +{fame} Fame | C33 |
| `combat.victory_reputation` | , Réputation {change} | , Reputation {change} | C33 |
| `damage.unit_wound` | {name} : 1 Blessure | {name}: 1 Wound | C26 |
| `damage.unit_wounds` | {name} : {count} Blessures | {name}: {count} Wounds | C26 |
| `damage.unit_no_wound` | {name} : aucune Blessure (résistance) | {name}: no Wound (resistance) | C26 |
| `damage.unit_destroyed` | {name} : unité détruite | {name}: unit destroyed | C26 |
| `damage.left` | , {damage} dégât(s) restent | , {damage} damage left | C26 |
| `damage.rest_to_hero` | , le reste au héros : {wounds} Blessure(s) | , the rest to the hero: {wounds} Wound(s) | C26 |
| `damage.hero` | Héros : {wounds} Blessure(s) | Hero: {wounds} Wound(s) | C26 |
| `damage.poison` | , {count} de plus dans la défausse | , {count} more in the discard pile | C26 |
| `damage.paralyze` | , main défaussée | , hand discarded | C26 |
| `damage.knocked_out` | , assommé | , knocked out | C26 |
| `damage.excluded.wounded` | {name} : déjà blessée | {name}: already wounded | C27 |
| `damage.excluded.damaged` | {name} : déjà touchée dans ce combat | {name}: already hit in this combat | C27 |
| `damage.excluded.no_units` | Aucune unité ne peut recevoir de dégâts ce tour | No unit can take damage this turn | C27 |
| `combat.taken.hero` | {enemy} : {damage} dégât(s), {wounds} Blessure(s) | {enemy}: {damage} damage, {wounds} Wound(s) | C29 |
| `combat.taken.unit` | {enemy} : {unit} touchée, {wounds} Blessure(s) | {enemy}: {unit} hit, {wounds} Wound(s) | C29 |
| `combat.taken.unit_destroyed` | {enemy} : {unit} détruite | {enemy}: {unit} destroyed | C29 |
| `combat.taken.knocked_out` | Assommé : {count} carte(s) défaussée(s) | Knocked out: {count} card(s) discarded | C29 |
| `tutorial.explain.combat_ranged` (fin de la valeur) | … Rien à faire ? Passez à la parade. | … Nothing to do? Move on to blocking. | C25 |
| `tutorial.step.s2_12`, `s2_6` (valeurs, selon Q2) | reprennent ce que disaient 2.11 et 2.5 | idem | C24 |

Clés retirées (plus d'appel) : `combat.next_phase` (« Phase suivante »), `combat.end` (« Terminer le combat »),
`combat.attack` (« Attaquer »), `combat.target` (« Cibler »), `damage.to_unit` (« Sur {name} (armure {armor}) »),
`damage.to_hero` (« Sur le héros ») ; `tutorial.step.s2_11` et, selon Q2, `s2_5`.

Clés réutilisées, relues dans `assets/i18n/fr.json` de `main` : `combat.resolve_attack` (« Valider l'attaque »),
`combat.resolve_block` (« Valider la parade »), `combat.cancel` (« Annuler »), `combat.call_summons` (« Laisser
invoquer »), `combat.needed_armor` (« Il faut la somme des armures : {sum} », plusieurs cibles), `combat.phase_hint.block`
et `.damage` (inchangées), `damage.remaining` (« {enemy} : {damage} dégâts à assigner », avec `{enemy}` = « Rôdeurs »,
`{damage}` = 4 : « Rôdeurs : 4 dégâts à assigner »), `burn.no_units`.

Composition des textes cités (paramètres réels, pluriel en « (s) » après un nombre) :

- C26, Paysans : `damage.unit_wound` (« Paysans : 1 Blessure ») + `damage.rest_to_hero` avec `{wounds}` = 1 :
  « Paysans : 1 Blessure, le reste au héros : 1 Blessure(s) ». Héros : `damage.hero`, `{wounds}` = 2 :
  « Héros : 2 Blessure(s) ».
- C33 : `combat.victory` (`{fame}` = 2) + `combat.victory_reputation` (`{change}` = « +1 », signé) : « Tous les ennemis
  sont vaincus : +2 Gloire, Réputation +1 ».
- C35 : `combat.no_block_cost`, `{damage}` = 7, `{wounds}` = 4 : « Sans parade : 7 dégât(s), 4 Blessure(s) ».

Une variante affichée, une clé :

| Événement ou enregistrement | Variante | Clé |
|---|---|---|
| Aperçu d'assignation, unité | 1 Blessure | `damage.unit_wound` |
| | 2 Blessures (toxique) | `damage.unit_wounds` |
| | aucune Blessure (résistance) | `damage.unit_no_wound` |
| | détruite (paralysant) | `damage.unit_destroyed` |
| | dégâts qui restent à assigner | `damage.left` |
| | reste envoyé au héros dans le même clic | `damage.rest_to_hero` |
| Aperçu d'assignation, héros | Blessures | `damage.hero` |
| | toxique | `damage.poison` |
| | paralysant | `damage.paralyze` |
| | assommé | `damage.knocked_out` |
| Unité écartée | déjà blessée | `damage.excluded.wounded` |
| | déjà touchée dans ce combat | `damage.excluded.damaged` |
| | pas de dégâts aux unités ce tour | `damage.excluded.no_units` |
| `CombatRecord` du bilan (C29) | `Damage` | `combat.taken.hero` |
| | `UnitDamage` | `combat.taken.unit` |
| | `UnitDestroyed` | `combat.taken.unit_destroyed` |
| | `KnockedOut` | `combat.taken.knocked_out` |
| Bouton principal | phase à distance | `combat.primary.to_block` |
| | parade, ennemi non paré | `combat.primary.no_block` |
| | parade, tout paré | `combat.primary.to_attack` |
| | phase d'attaque, victoire | `combat.primary.end` |
| | attaque, parade en cours | `combat.resolve_attack`, `combat.resolve_block` |
| | Invocateurs en attente | `combat.call_summons` |

Aucun caractère nouveau : les textes n'emploient que des lettres, la ponctuation courante et « · » (déjà affiché par
le panneau du héros). Pas de flèche.

## Interface

- **Étapes** de la tête d'écran, libellés courts, l'étape suivante cliquable et colorée, infobulle (C12 à C14,
  `PhaseStep::command`, `PhaseStep::tooltip`). Couleur : vérification à l'œil.
- **Barre d'action** en bas de la zone de combat, juste au-dessus du panneau des unités et de la main, hauteur fixe,
  pleine largeur : à gauche la consigne ou le bilan (C20, C29, C33), le panneau en cours (C21, `in_progress`),
  le choix en cours (C23) ou les boutons d'assignation (C26 à C28) ; à droite, toujours à la même place,
  « Annuler » (C22) puis le bouton principal (C15, mis en avant en C33). Placement : vérification à l'œil.
- **Cartes d'ennemi** : clic pour cibler, cadre de la cible (C19, `EnemyCard::toggle`, `targeted`) ; « Parer » reste
  sur la carte quand plusieurs ennemis peuvent être parés ; ennemi paré marqué (C34, `EnemyCard::blocked`) ; ennemi
  qui frappe qui tremble (C30) ; vol des Blessures vers la main (C31).
- **Panneau des unités** : tuile mise en évidence au survol d'un bouton d'assignation (C28).
- Plus de bouton « Attaquer », plus de case « Cibler », plus d'encart d'assignation en tête d'écran, plus de consigne
  bleue en tête d'écran.

**Parties préparées** (existantes, rien de nouveau) :

- `combat-deux-ennemis` : défier les Rôdeurs puis engager seul (C18, C20, C21, C23 Concentration renforcée sur Rage,
  C33) ; rejouée en défiant les deux (C19, C34, C35).
- `unites` : assignation des Rôdeurs entre les Paysans et le héros, Golems écartés (C26 à C29).
- `combat-assomme` : héros assommé (C26 variante, C29).

### Raccourcis clavier

- **Entrée** : le bouton principal du combat, quand il a une commande, hors mode choix (C16). Remplace la ligne
  « Valider l'attaque ou la parade en cours » de `docs/raccourcis.md` pour le combat contre les monstres.
- **Échap** : inchangé (annuler l'attaque ou la parade insuffisante), texte de la ligne mis à jour (C36).

## Hors périmètre

- La carte d'ennemi plus grande ou centrée (#C10), à revoir une fois la barre posée.
- Les deux clics « Défier » puis « Engager » sur le plateau.
- La barre d'action dans le combat entre joueurs (Q1).

## Questions ouvertes

- **Q1. Combat entre joueurs.** Décision Q1 (a) de l'issue : barre d'action en bas pour les deux combats, « dans cette
  spec ou une issue qui la suit ». Proposition : **une issue qui suit** (Feature, v0.5.0, à son Rank), qui reprend la
  barre de cette spec dans `app/duel.rs` et revient sur la décision Q2 de la spec #252. Cette spec a déjà trois fils ;
  le duel en ajouterait un quatrième, sur un autre écran.
- **Q2. Parade ouverte par la carte.** L'issue ne retire que « Attaquer ». Proposition : **la même règle pour la
  parade** (C4, C24) : contre un seul ennemi à parer, la première carte de Parade ouvre la parade, et « Parer » ne reste
  que sur les cartes quand plusieurs ennemis peuvent l'être. Même mécanisme moteur, un clic de moins à chaque parade ;
  la bulle 2.5 du tutoriel se fond dans la 2.6.
- **Q3. Maquette.** Proposition : **pas de maquette de code** ; le schéma ci-dessus suffit, le fil 2 capture la barre
  dès sa première étape d'écran et la montre avant de poursuivre.
- **Q4. Son de coup** (C32) : proposition, `Cue::Hit` **remplace** `Cue::Wound` quand un ennemi frappe (un seul son
  par coup) ; `wound.ogg` reste pour les Blessures venues d'une carte.
