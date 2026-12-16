# #252 — Ergonomie de l'écran du combat entre joueurs

- Statut : validée (Mathieu, 2026-12-10)
- Issue : #252 (Epic #30, milestone v0.4.0)
- Dépend de : spec #194 (combat entre joueurs, son écran C35 à C44), #228 (effets spéciaux entre joueurs), #192 (écran
  partagé, bandeau de passage), #159 (avancement du tour), 031 et #130 (écran de combat : barre des phases, « Voir le
  plateau »), 081 et #209 (musique, jingles de fin de combat)
- Livret : MKUE p. 12 et 13 (*Player versus Player Combat*) ; rien de nouveau dans les règles
- Crates touchées : arcanum-core (un champ de vue), arcanum-i18n (libellés), arcanum-audio (jingle), arcanum-ui
- Origine : retours de Mathieu (issue #252, 2026-12-10) et plan joué à l'œil
  ([Plan d'ergonomie du combat entre joueurs](https://claude.ai/artifact/NjxnpG7aSQeb5UHoLVba1X), constats C1 à C20 du
  plan, notés ici **P1 à P20** ; captures `i252-01` à `i252-11` des fichiers du projet), validé par Mathieu le 2026-12-10.
- Maquette : branche `maquette/252-ergonomie-combat-entre-joueurs` (jamais fusionnée, textes en dur, sans tests),
  captures des fichiers du projet `i252-m1-attaque`, `i252-m2-parade`, `i252-m3-assignation`, `i252-m3b-apres-vol`,
  `i252-m4-resultat`. Le fil de code en reprend le dessin (`app/duel.rs`) après ses tests rouges ; le calcul de
  l'écran se réécrit avec les libellés et les tests.
- Implémentation en **cinq fils** successifs sur la même branche, un lot par fil (décision Q5 du plan) :
  **fil 1** lot A (C1 à C9) ; **fil 2** lot B (C10 à C19) ; **fil 3** lot C (C20 à C24) ; **fil 4** lot D (C25 à C34) ;
  **fil 5** lot E (C35 à C40), partie préparée `duel-nul`, vérification à l'œil de tout le combat, docs, PR prête.
  Chaque fil écrit ses tests rouges, son code, passe `scripts/verifier.sh`, capture son lot (`verif-manuelle.sh`) et
  pousse ; seul le fil 5 passe la PR « prête ».

## Objectif

Pendant un combat entre joueurs, l'écran dit en gros qui doit agir et quoi faire, avec le bouton à côté ; il annonce
ce que produira une parade ou une cible de dégâts avant de valider ; l'historique se lit par phase, en phrases. À la
fin, chaque joueur voit le résultat du combat une fois, puis revient au plateau, avec la musique de combat jusque-là.
Le moteur ne change pas, sauf un champ de la vue (la Gloire que gagnerait l'attaquant en repoussant).

## Règles

Aucune règle nouvelle : la spec réorganise l'écran de la spec #194. Les renvois utiles :

- **Phases et passes** (MKUE p. 12, 4 ; p. 13, *Combat Outcome* 2.a) : deux passes de suite finissent la phase à
  distance, puis, en mêlée, le combat (nul). Le bouton « Passer » le dit (C4).
- **Parade** (MKUE p. 12, 4.c ; p. 13, 1.d) : la réduction de l'attaque est déjà calculée par le moteur
  (`DuelBlockView::reduction`) ; l'écran ne fait que la formuler (C10).
- **Dégâts et cibles** (MKUE p. 12, 5 ; p. 13, 2) : coûts et cibles viennent de `DuelView::targets` ; l'écran les
  explique (C12 à C14).
- **Gloire du vainqueur** (MKUE p. 13, *Combat Outcome* 1) : calculée par `duel::winner_fame`, exposée dans la vue
  pour l'annoncer avant le repousser (C15).
- **Défense complète, fin de tour** (MKUE p. 12, 3.a ; spec #194, D2) : inchangé ; l'écran guide seulement le
  défenseur vers ses soins et sa fin de tour (C31).

## Modèle

Termes du glossaire : combat entre joueurs, défense complète / partielle, repousser, Blessure, Gloire, parade, attaque
à distance et de siège. Aucun terme nouveau.

**Données nouvelles** :

- Vue (arcanum-core) : `DuelView::win_fame`, la Gloire que gagnerait l'attaquant de l'échange en l'emportant, 0 hors de
  l'assignation des dégâts (C15). Rien d'autre dans le moteur ; le format de sauvegarde ne change pas.
- Session (arcanum-ui, jamais sauvegardé) : les joueurs qui n'ont pas encore vu le résultat du combat fini, et, pour
  celui qui le verra après la fermeture du combat dans le moteur, le combat tel qu'il a fini (C27 à C29).

**Repères de l'écran**, d'après la maquette (captures `i252-m1` à `i252-m4`, schéma ci-dessous) :

```
┌ Combat contre Sam ─────────────────────────────────────────────────────────────────┐
│ [1 Distance et siège] › 2 Mêlée › Issue          Léa a passé            [Voir le plateau] │  barre des phases (A3)
│ ┌───────────────────────────────────────────────────────────────────────────────┐ │
│ │ Sam : attaquez à distance ou de siège, ou passez.   [Passer (fin des attaques   │ │  bandeau d'action (A1, A2)
│ │                                                       à distance)  Entrée]       │ │
│ └───────────────────────────────────────────────────────────────────────────────┘ │
│ ┌ Léa · Arythea ┐  ┌ Échange : attaque, parade, cibles ──────┐  ╔ Sam · Norowas ╗ │  colonnes (A5, B6)
│ │ Défense : —    │  │ ou panneau de résultat (D1)             │  ║ Défense complète║ │
│ └───────────────┘  ├ Historique par phase (C) ────────────────┤  ╚════════════════╝ │
│                    │ Attaques à distance et de siège          │                    │
│                    │  Sam attaque à distance : 3 …            │                    │
└────────────────────┴──────────────────────────────────────────┴────────────────────┘
```

## Actions et événements

Aucune action ni aucun événement nouveaux. Une commande d'écran nouvelle, sans effet sur la partie :

| Commande | Effet | Refusée si… |
|---|---|---|
| `Command::CloseDuelResult` (« Continuer », Entrée) | Le joueur de l'écran a vu le résultat (C26) | aucun résultat à voir pour ce joueur |

« Voir le plateau » réutilise `Command::ToggleCombatBoard` (spec 031), étendue au combat entre joueurs (C16).

## Comportements attendus

Chaque cas devient au moins un test (nom indicatif entre parenthèses), dans `crates/arcanum-ui/tests/
ergonomie_combat_entre_joueurs.rs` sauf mention contraire, sur l'état posé partagé de la spec #194
(`crates/arcanum-core/tests/duel/mod.rs`) : Conquête éclair à 2, **Léa** (A, Arythea, niveau 1, armure 2) attaque
**Sam** (B, Norowas, niveau 1, armure 2) sur la plaine (1, 0), venue du portail (0, 0) ; `duel_on(PLAIN, true)` :
défense complète ; `b_ranged_three` : Sam attaque à distance de 3 (Célérité renforcée, dé blanc) ;
`b_hits_a(true)` : Léa a paré de 2 (Détermination) ; `a_melee_eight` : en mêlée, Léa attaque de 8, Sam ne pare pas.

### Lot A : bandeau d'action et boutons (fil 1)

- **C1** — (Déplacée en bas par la spec #284 : barre d'action, bouton principal, C2 aussi.) Un **bandeau d'action** nomme le joueur qui agit et ce qu'il peut faire (`DuelScreen::action`, texte et
  bouton) : `duel_on(PLAIN, true)`, pour Sam : « Sam : attaquez à distance ou de siège, ou passez. » ; agresseur
  contre un défenseur fortifié (`duel_on(KEEP, true)` puis la passe de Sam), pour Léa : « Léa : attaquez de siège
  seulement (Sam est fortifié), ou passez. » ; en mêlée (`melee`) : « Léa : attaquez, ou passez. » ;
  `b_ranged_three`, pour Léa : « Léa : parez l'attaque de Sam (Attaque à distance 3), ou ne parez pas. » ; `b_hits_a(true)`,
  pour Sam : « Sam : assignez 2 dégât(s) à Léa ou à ses unités. » ; `a_melee_eight`, pour Léa : « Léa : assignez 8
  dégât(s) : blessures, vol d'un artefact ou repousser. » (`action_banner_names_player_and_step`). La consigne
  s'écrit sans le nom (`duel.action.*`), le bandeau la préfixe du nom (`duel.action.named`). Le bandeau remplace la
  ligne de l'étape (`DuelScreen::step`) et la ligne du siège seul (`siege_only`), retirées. P4.
- **C2** — Le **bouton principal** du bandeau est le bouton de l'étape, celui de `DuelScreen::resolve` aujourd'hui
  (« Valider l'attaque », « Passer », « Valider la parade », « Ne pas parer ») ou, à l'assignation, « Terminer (n
  perdu(s)) » ; Entrée le déclenche, sauf « Terminer » tant qu'une cible reste abordable (perdre des dégâts se
  choisit à la souris) (`action_banner_main_button_and_enter`). Comme partout dans le jeu, la touche se dit dans
  l'infobulle du bouton (« Entrée », `shortcut_button`, spec 071), pas dans son libellé ; la maquette l'écrivait dans le
  bouton, à ne pas reprendre. P4.
- **C3** — Tant que l'écran du combat entre joueurs est affiché (résultat compris, C25), le bouton « Finir le
  tour… » n'est pas dans le panneau de droite ; « Offres… » reste (`no_end_turn_button_on_duel_screen`). P5.
- **C4** — « Passer » dit sa suite quand l'autre vient de passer (`DuelView::passes` = 1) : « Passer (fin des
  attaques à distance) » à distance, « Passer (fin du combat : nul) » en mêlée ; sinon « Passer »
  (`pass_button_tells_what_follows`). P7.
- **C5** — La **barre des phases** : « Distance et siège », « Mêlée », « Issue », chacune faite, en cours ou à venir
  (`StepState` de l'écran de combat) ; une passe en attente s'écrit sous la barre : « Léa a passé »
  (`duel_phase_bar`). P6, P7.
- **C6** — La colonne du joueur qui agit est marquée (`DuelFighter::acting`) ; aucune une fois le combat fini
  (`acting_fighter_marked`). P10.
- **C7** — Quand l'étape change sans changer de joueur (Sam pare entièrement puis attaque), le bandeau le signale
  (`DuelAction::same_player` : le dernier enregistrement de l'historique, ici la parade, est du joueur qui agit) ;
  l'animation, un clignotement du bandeau à chaque nouvelle étape ainsi marquée : vérification à l'œil
  (`same_player_step_flagged`). P16.
- **C8** — Barre du haut du défenseur, pendant le combat et, en défense complète, jusqu'à sa fin de tour : une seule
  étape « Défense » au lieu de « Mouvement › Action » (`TurnProgress`, spec #159), avec l'infobulle « Vous vous
  défendez contre Léa : ce tour-ci ne compte pas comme votre tour. » en défense complète, « Vous vous défendez
  contre Léa. » en défense partielle (`defender_turn_progress_shows_defense`, `avancement_du_tour.rs`). P3.
- **C9** — Comme aujourd'hui (spec #194, C36, test `attendance_choice_shows_options`), le choix de défense reste une
  fenêtre ; la spec n'y touche pas.

### Lot B : conséquences annoncées avant de valider (fil 2)

- **C10** — Pendant la parade, la ligne de réduction dit le résultat (`DuelScreen::reduction`) : `b_ranged_three`
  plus Détermination (Parade 2) : « Votre parade 2 compte pour 1 : l'attaque passe de 3 à 2. » ; Parade égale à sa
  réduction (en mêlée, Sam pare de 2 l'Attaque 4 de Léa) : « Votre parade 2 : l'attaque passe de 4 à 2. » ; attaque entièrement parée : « Votre parade 4 :
  attaque entièrement parée. » (`block_line_tells_remaining_attack`). Elle remplace « Parade 2 ÷ 2 = 1 ». P8.
- **C11** — Pendant la parade, une ligne dit ce que l'autre pourra faire des dégâts restants
  (`DuelScreen::block_outcome`, une ou deux lignes) : `b_ranged_three` sans parade, Léa sans unité : « Si vous
  validez : 3 dégât(s) ; Sam pourra vous infliger jusqu'à 1 Blessure (armure 2). » ; avec une unité : « …(armure 2),
  ou blesser une de vos unités. » ; en mêlée, une seconde ligne : « En mêlée, Sam pourra aussi vous repousser ou voler
  un de vos artefacts (5). » ; aucun dégât : « Si vous validez : aucun dégât. » (`block_outcome_line`). Blessures = dégâts ÷ armure, arrondi en dessous
  (`PlayerView::armor`). P9.
- **C12** — À l'assignation, les cibles forment une **liste fixe**, une ligne par cible (`DuelTargetRow` : nom,
  coût, effet, bouton), dans l'ordre héros, unités, artefacts, repousser ; une cible prise dans l'échange reste à sa
  place, grisée, avec « fait » (unité blessée, artefact volé, lus dans l'historique de l'échange) ; le héros reste
  actif tant que ses dégâts suffisent (`targets_stay_in_place`). P12.
- **C13** — Libellés des lignes : « Léa (héros) : 1 Blessure · 2 », « Golems gardiens : 1 Blessure · 6 », « Anneau de
  rubis : voler · 5 », « Repousser : Forêt · 3 », « Repousser : Portail · 2 » (nom du site, sinon du terrain, comme
  aujourd'hui : `board::feature_key`, `board::terrain_key`) (`target_row_labels`). P11.
- **C14** — Effet de chaque ligne, écrit à droite du bouton (`DuelTargetRow::effect`, et en infobulle du bouton) : héros « 2 dégâts par Blessure (armure 2). » ; unité
  « Armure 3, doublée : elle résiste à l'élément de l'attaque. » quand le coût double, « Armure 3. » sinon ; artefact :
  « Volé : la carte passe dans votre défausse. », et la carte de l'artefact au survol, comme dans les offres
  (`DuelTargetRow::card`) ; repousser : « Sam va sur la case voisine : Forêt.
  Le combat finit : vous l'emportez, +5 gloire. » (C15) (`target_row_effects`). P11.
- **C15** — La vue donne la Gloire de la victoire avant le repousser : `DuelView::win_fame` vaut 5 quand Léa (niveau
  1) assigne contre Sam niveau 3 (`progressed(B, 10, 3)`), 0 à niveau et Gloire égaux, 0 hors de l'assignation
  (`view_shows_win_fame`, `crates/arcanum-core/tests/combat_entre_joueurs.rs`) — MKUE p. 13, *Combat Outcome* 1.
- **C16** — « Voir le plateau » dans la barre des phases montre le plateau à la place de l'écran du combat, « Retour au
  combat » y revient (`Command::ToggleCombatBoard`, `CombatChoice::viewing_board`, spec 031) ; à l'assignation en
  mêlée, les cases où repousser sont en évidence sur le plateau, comme les cases d'arrivée du Vol (spec 058), sans
  être cliquables (`duel_board_toggle_and_push_hexes`). P13.
- **C17** — Colonnes enrichies (`DuelFighter`), tout étant public : « Agresseur » pour l'agresseur, défense choisie
  pour le défenseur (« Défense
  complète », `duel.full` / `duel.partial`), Blessures reçues dans ce combat (« Blessures reçues : 1 », comptées dans l'historique), cartes en main
  (« Main : 3 »), Gloire et niveau avec l'icône de la Gloire, comme l'armure (« [[fame]]Gloire 1 · niveau 1 »), unités en texte normal avec blessure et résistances
  (`DuelUnitView::resistances`) (`fighter_columns_show_public_state`). P10.
- **C18** — Une unité blessée dans le combat n'est plus une cible (moteur, spec #194) mais reste dans la colonne de
  son joueur, « Blessée (1) » (`wounded_unit_stays_in_column`).
- **C19** — Les artefacts volables ne sont pas dans les colonnes (décision Q6) : ils n'apparaissent que dans la liste
  des cibles, en mêlée (C12 à C14) ; aucune colonne ne nomme d'artefact (`no_stealable_artifacts_in_columns`).

### Lot C : historique par phase, en phrases (fil 3)

- **C20** — L'historique est découpé en sections (`DuelScreen::history: Vec<HistorySection>`, titre et lignes) :
  « Attaques à distance et de siège », « Attaques de mêlée », « Issue » ; une section n'apparaît qu'avec sa première
  ligne ; la phase d'un enregistrement se déduit des passes (deux de suite à distance ouvrent la mêlée)
  (`history_by_phase`). P17.
- **C21** — Une phrase par enregistrement, sans doublon (tableau des variantes, section Libellés) :
  `b_hits_a(true)` puis le héros : « Sam attaque à distance : 3 », « Léa pare 2, qui compte pour 1 : reste 2 », « Sam
  blesse Léa (2 dégâts) : 1 Blessure » ; parade nulle : « Léa ne pare pas : 3 dégât(s) » ; parade entière : « Sam
  pare 4 : attaque entièrement parée » ; vol : « Léa vole un artefact à Sam : Anneau de rubis (5 dégâts) » ; repousser :
  « Léa repousse Sam : Forêt (3 dégâts) » (`history_sentences`). P17.
- **C22** — Les dégâts perdus ont leur ligne (`DuelRecord::DamageLost`) : `b_hits_a(false)`, Léa blessée puis
  « Terminer » : « 1 dégât(s) perdu(s) » (`history_shows_lost_damage`). P17.
- **C23** — Deux passes de suite font une ligne : « Léa et Sam passent : fin des attaques à distance », en mêlée
  « Léa et Sam passent : fin du combat, nul » ; une passe suivie d'une attaque reste « Sam passe »
  (`history_merges_double_pass`). P17.
- **C24** — L'issue clôt l'historique (section « Issue ») : « Léa l'emporte, +5 gloire » ; nul : « Nul : Léa revient
  sur sa case de départ » si sa figurine a quitté la case du combat, « Nul : Léa reste sur la case, retraite forcée à
  la fin du tour » sinon (`OpponentView::figure` ou `PlayerView::figure`) ; le choix de défense ouvre l'historique :
  « Sam choisit la défense complète » (`history_opens_and_closes`). Les effets sur les unités (spec #228) gardent leurs
  phrases. Cartes jouées : non (décision Q4 du plan).

### Lot D : une vraie fin de combat (fil 4)

- **C25** — Le combat fini, l'écran du combat montre, à la place de l'échange, le **panneau de résultat**
  (`DuelScreen::result`) : titre « Léa l'emporte » ou « Nul », puis une ligne par conséquence : « Léa : +5 [[fame]]Gloire »
  (absente à 0), « Léa : 1 Blessure reçue », « Sam : aucune Blessure », « Unité blessée : Golems gardiens (Sam) », « Artefact
  volé par Léa : Anneau de rubis », « Sam part sur la case voisine : Forêt » ou « Léa revient sur sa case de départ »
  (ou « Léa reste sur la case : retraite forcée à la fin du tour »), « Léa prend la forteresse de Sam » (case du combat qui est une forteresse,
  Bouclier de Léa, `PlayerView::shields`) ; bouton « Continuer » (Entrée) ; l'historique reste dessous
  (`result_panel_lines`). P18, P19.
- **C26** — Le joueur qui joue le coup final (dernier dégât, repousser, seconde passe en mêlée) voit aussitôt le
  panneau, sans bandeau de passage, même si la main passe à l'autre ; « Continuer » le ferme pour lui
  (`last_mover_sees_result_first`). P14, P18.
- **C27** — Si l'autre joueur est celui qui joue ensuite (défense complète de Sam après le coup final de Léa), son
  bandeau de passage vient après « Continuer », puis il voit le panneau à son tour ; « Continuer » lui rend le plateau
  (`other_player_sees_result_after_hand_over`). P18.
- **C28** — Si l'autre joueur ne joue pas ensuite (défense partielle de Sam, coup final de Léa ; ou défense complète,
  coup final de Sam), il voit le panneau la prochaine fois que l'écran passe à lui, après son bandeau, même si le
  combat est fermé dans le moteur entre-temps (la session garde le combat tel qu'il a fini) ; « Continuer » lui rend
  son écran (`result_waits_for_other_player`). P18.
- **C29** — Chacun voit le panneau une fois : après « Continuer », plus de panneau pour ce joueur, même si
  `PlayerView::duel` reste jusqu'à la fin du tour de l'agresseur (`result_seen_once`).
- **C30** — « Continuer » rend le plateau : plus d'écran du combat pour ce joueur, figurines à leur place
  (`continue_returns_to_board`). P19.
- **C31** — Après « Continuer », le défenseur en défense complète lit, en tête du plateau, « Défense finie : vos soins
  et effets spéciaux, puis Finir le tour » (`GameScreen::duel_aftermath`), jusqu'à sa fin de tour ; l'agresseur, rien
  de nouveau (`full_defender_guided_after_result`). P19.
- **C32** — Musique : combat tant que l'écran du combat entre joueurs est affiché (`GameScreen::duel`), bandeau de
  passage et panneau de résultat compris ; exploration après « Continuer » (`situation_of` reçoit si l'écran du
  combat est affiché) (`duel_music_lasts_until_continue`, `audio.rs`). P20.
- **C33** — Jingle de fin, à `DuelEnded` (décision Q3 du plan) : **écran partagé** (plusieurs humains) : victoire s'il y a un
  vainqueur, échec pour un nul ; **un seul humain** devant l'écran : victoire s'il a gagné, échec s'il a perdu ou pour
  un nul (`duel_end_jingle`, `crates/arcanum-audio/tests/effets.rs` sur `cue_of`). Aujourd'hui aucun jingle ne sonne :
  `DuelEnded` n'a pas d'effet sonore et le combat entre joueurs ne produit pas `CombatEnded`. P20.
- **C34** — Sans adversaire automatique (avant la v0.6.0), « un seul humain » ne se produit pas en partie : la
  session donne au directeur du son `humains > 1` (`GameSession::shared_screen`), testé avec une session à un seul
  humain posée par `GameSession::with_runner_players` (`shared_screen_counts_humans`).

### Lot E : autour de l'écran (fil 5)

- **C35** — Le bandeau de passage situe le joueur dans le combat (`HandOver::hint`) : au choix de défense, « Léa vous
  attaque : choisissez votre défense. » ; ensuite, une ligne « Combat contre Léa : » suivie de la consigne du bandeau
  d'action (C1) sans le nom (« parez l'Attaque à distance 3 de Léa, ou ne parez pas. ») ; le combat fini, « Combat
  contre Léa : fini. » (`hand_over_situates_duel`). P2, P15.
- **C36** — Le bandeau de passage résume ce qui s'est passé depuis le dernier coup de ce joueur
  (`HandOver::since`) : les phrases d'historique (C21 à C24) des enregistrements faits après son dernier
  enregistrement, dans l'ordre ; ainsi Sam, après l'assignation de Léa qui lui passe la main : « Léa blesse Sam (2
  dégâts) : 1 Blessure », « 1 dégât(s) perdu(s) » (`hand_over_summarizes_since_last_move`). P14, P15.
- **C37** — Hors combat, le bandeau de passage est inchangé (spec #192, test `hand_over_between_duel_steps` pour sa
  présence ; `hand_over.hint`).
- **C38** — Au survol d'une case où se tient un autre joueur, en Conquête éclair ou totale, l'infobulle du trajet
  prévient : « ⚔ Combat contre Sam si vous vous arrêtez ici » ; jeton de Sam retourné : « Sam passe son prochain tour :
  retraite forcée si vous vous arrêtez ici » ; Première reconnaissance : rien de nouveau
  (`hover_warns_player_combat`). P1.
- **C39** — Le bouton « Attaquer Sam » du panneau de droite est mis en avant (`PurchaseButton::primary`), comme le
  bouton principal d'une fenêtre (`attack_player_button_is_primary`). P1.
- **C40** — Encart de l'ordre du tour d'un joueur qui passera son prochain tour (spec #194, C42) : « Jeton retourné :
  passe son prochain tour » devient « Défense complète : passe son prochain tour » (`turn_order.flipped` réécrite ; le
  jeton d'ordre du tour n'existe pas à l'écran) (`turn_order_card_shows_flipped_token`, attente modifiée). Remarque de
  Mathieu sur la maquette.

### Tests existants touchés

Cherchés à la rédaction dans `crates/*/tests` et `crates/*/src` (lecteurs des champs retirés ou changés) :

- `combat_entre_joueurs.rs` : `duel_window_title_and_step` (lit `step`, retiré : C1), `duel_window_shows_reduction`
  (« Parade 2 ÷ 2 = 1 », « Parade 2 = 2 » : C10), `duel_damage_buttons_with_cost` (`targets` et leurs libellés : C12,
  C13), `turn_order_card_shows_flipped_token` (nouveau libellé : C40), `duel_siege_only_line` (`siege_only`, retiré : C1), `duel_history_lines` (phrases et sections : C20 à C24 ;
  « Léa l'emporte, +5 gloire » passe dans le panneau et la section « Issue »), `hand_over_between_duel_steps` (après la
  seconde passe de Léa, Léa voit d'abord le résultat : C26, C27 ; fil 4).
- `effets_entre_joueurs.rs` : `duel_history_names_unit_effects` (historique en sections : C20), `duel_units_show_changes`
  et son aide `unit_line` (lignes d'unités : C17).
- `audio.rs` : `combat_outcome_tells_whether_every_enemy_was_defeated` inchangé (le combat contre des ennemis garde
  `combat_outcome`) ; les appels de `situation_of` (deux, dans `client.rs` et `audio.rs`) prennent le nouvel argument
  (C32).
- `avancement_du_tour.rs` : inchangé hors défenseur (C8).

## Cas limites et refus

- **L1** — Le joueur de l'écran n'est pas celui qui agit (un seul humain, adversaire automatique plus tard) : le bandeau
  d'action nomme l'autre, sans bouton (aucune action légale) (`action_banner_without_button_when_waiting`).
- **L2** — Retour en arrière (spec 024) qui rouvre un combat fini : sans objet, `DuelEnded` est un point de non-retour
  (`Event::blocks_undo`) ; le retour en arrière est refusé et le panneau reste (`undo_cannot_reopen_finished_duel` ;
  écart constaté par le fil 4, voir la PR).
- **L3** — Sauvegarde puis chargement avec un résultat non vu : la mémoire n'est pas sauvegardée ; si la vue a encore
  le combat fini, le joueur de l'écran revoit le panneau ; un résultat gardé pour un joueur suivant est perdu
  (`load_shows_result_again_while_duel_in_view`).
- **L4** — Pendant le panneau de résultat, seules « Continuer », « Voir le plateau » et les commandes du Menu agissent ;
  la main ne se joue pas (`result_blocks_game_actions`).
- **L5** — Joueur de l'écran assommé dans le combat (spec 034) : comme aujourd'hui (`DuelScreen::knocked_out`,
  `combat.knocked_out`), sa ligne « Assommé : … » reste, sous le bandeau d'action puis dans le panneau de résultat
  (`knock_out_line_stays_in_result`).

## Information cachée

La main de l'autre reste cachée ; son **nombre** de cartes est déjà public (`OpponentView::hand_size`). Champ ajouté :

- `DuelView::win_fame: u32` (C15) : Gloire que gagnerait l'attaquant de l'échange en l'emportant ; publique, comme
  la Gloire et le niveau des deux joueurs dont elle se déduit.

Tout le reste se lit dans des champs existants : `DuelView` (phase, étape, attaquant, passes, attaque, parade,
dégâts, cibles, historique, issue, défense choisie, unités et leurs résistances), `PlayerView::armor`,
`OpponentView::{fame, level, hand_size, figure, units}`, `PlayerView::shields`.

## Libellés (i18n)

Clés nouvelles (fr, en). « (s) » après un nombre, selon l'usage du projet.

| Clé | fr | en |
|---|---|---|
| `duel.action.named` | {name} : {action} | {name}: {action} |
| `duel.action.attack_ranged` | attaquez à distance ou de siège, ou passez. | attack at range or with siege, or pass. |
| `duel.action.attack_siege` | attaquez de siège seulement ({other} est fortifié), ou passez. | siege attacks only ({other} is fortified), or pass. |
| `duel.action.attack_melee` | attaquez, ou passez. | attack, or pass. |
| `duel.action.block` | parez l'attaque de {other} ({attack}), ou ne parez pas. | block {other}'s attack ({attack}), or don't block. |
| `duel.action.damage_ranged` | assignez {damage} dégât(s) à {other} ou à ses unités. | assign {damage} damage to {other} or their units. |
| `duel.action.damage_melee` | assignez {damage} dégât(s) : blessures, vol d'un artefact ou repousser. | assign {damage} damage: wounds, stealing an artifact or pushing back. |
| `duel.pass_end_ranged` | Passer (fin des attaques à distance) | Pass (end of ranged attacks) |
| `duel.pass_end_melee` | Passer (fin du combat : nul) | Pass (end of the combat: draw) |
| `duel.phase.outcome` | Issue | Outcome |
| `duel.phase.short_ranged` | Distance et siège | Ranged and siege |
| `duel.phase.short_melee` | Mêlée | Melee |
| `duel.passed` | {name} a passé | {name} passed |
| `duel.block.reduced` | Votre parade {block} compte pour {reduction} : l'attaque passe de {attack} à {left}. | Your block {block} counts as {reduction}: the attack drops from {attack} to {left}. |
| `duel.block.plain` | Votre parade {block} : l'attaque passe de {attack} à {left}. | Your block {block}: the attack drops from {attack} to {left}. |
| `duel.block.full` | Votre parade {block} : attaque entièrement parée. | Your block {block}: attack fully blocked. |
| `duel.block.outcome` | Si vous validez : {damage} dégât(s) ; {name} pourra vous infliger jusqu'à {wounds} Blessure(s) (armure {armor}){units}. | If you resolve: {damage} damage; {name} may deal you up to {wounds} Wound(s) (armor {armor}){units}. |
| `duel.block.outcome_units` | , ou blesser une de vos unités | , or wound one of your units |
| `duel.block.outcome_melee` | En mêlée, {name} pourra aussi vous repousser ou voler un de vos artefacts (5). | In melee, {name} may also push you back or steal one of your artifacts (5). |
| `duel.block.no_damage` | Si vous validez : aucun dégât. | If you resolve: no damage. |
| `duel.target.hero` | {name} (héros) : 1 Blessure · {cost} | {name} (hero): 1 Wound · {cost} |
| `duel.target.unit` | {unit} : 1 Blessure · {cost} | {unit}: 1 Wound · {cost} |
| `duel.target.artifact` | {artifact} : voler · 5 | {artifact}: steal · 5 |
| `duel.target.push` | Repousser : {place} · {cost} | Push back: {place} · {cost} |
| `duel.target.done` | fait | done |
| `duel.target.hero_tip` | {cost} dégâts par Blessure (armure {armor}). | {cost} damage per Wound (armor {armor}). |
| `duel.target.unit_tip` | Armure {armor}. | Armor {armor}. |
| `duel.target.artifact_tip` | Volé : la carte passe dans votre défausse. | Stolen: the card goes to your discard pile. |
| `duel.target.unit_resist_tip` | Armure {armor}, doublée : elle résiste à l'élément de l'attaque. | Armor {armor}, doubled: it resists the attack's element. |
| `duel.target.push_tip` | {name} va sur la case voisine : {place}. Le combat finit : vous l'emportez, +{fame} gloire. | {name} goes to the neighbouring space: {place}. The combat ends: you win, +{fame} fame. |
| `duel.fighter.aggressor` | Agresseur | Aggressor |
| `duel.fighter.wounds` | Blessures reçues : {count} | Wounds taken: {count} |
| `duel.fighter.hand` | Main : {count} | Hand: {count} |
| `duel.fighter.fame` | [[fame]]Gloire {fame} · niveau {level} | [[fame]]Fame {fame} · level {level} |
| `duel.history.attended_full` | {name} choisit la défense complète | {name} chooses full defense |
| `duel.history.attended_partial` | {name} choisit la défense partielle | {name} chooses partial defense |
| `duel.history.attack_ranged` | {name} attaque à distance : {points} | {name} attacks at range: {points} |
| `duel.history.attack_melee` | {name} attaque : {points} | {name} attacks: {points} |
| `duel.history.points.physical` | {amount} | {amount} |
| `duel.history.points.fire` | {amount} de feu | {amount} fire |
| `duel.history.points.ice` | {amount} de glace | {amount} ice |
| `duel.history.points.cold_fire` | {amount} de feu glacial | {amount} cold fire |
| `duel.history.pass` (réécrite) | {name} passe | {name} passes |
| `duel.history.double_pass_ranged` | {first} et {second} passent : fin des attaques à distance | {first} and {second} pass: end of ranged attacks |
| `duel.history.double_pass_melee` | {first} et {second} passent : fin du combat, nul | {first} and {second} pass: end of the combat, draw |
| `duel.history.no_block` | {name} ne pare pas : {damage} dégât(s) | {name} does not block: {damage} damage |
| `duel.history.block_reduced` | {name} pare {total}, qui compte pour {reduction} : reste {damage} | {name} blocks {total}, counting as {reduction}: {damage} left |
| `duel.history.block_plain` | {name} pare {total} : reste {damage} | {name} blocks {total}: {damage} left |
| `duel.history.block_full` | {name} pare {total} : attaque entièrement parée | {name} blocks {total}: attack fully blocked |
| `duel.history.block_full_reduced` | {name} pare {total}, qui compte pour {reduction} : attaque entièrement parée | {name} blocks {total}, counting as {reduction}: attack fully blocked |
| `duel.history.wound_hero` | {name} blesse {other} ({cost} dégâts) : 1 Blessure | {name} wounds {other} ({cost} damage): 1 Wound |
| `duel.history.wound_unit` | {name} blesse une unité de {other} : {unit} ({cost} dégâts) | {name} wounds one of {other}'s units: {unit} ({cost} damage) |
| `duel.history.steal` (réécrite) | {name} vole un artefact à {other} : {artifact} (5 dégâts) | {name} steals an artifact from {other}: {artifact} (5 damage) |
| `duel.history.push` (réécrite) | {name} repousse {other} : {place} ({cost} dégâts) | {name} pushes {other} back: {place} ({cost} damage) |
| `duel.history.lost` | {lost} dégât(s) perdu(s) | {lost} damage lost |
| `duel.outcome.stay` | Nul : {name} reste sur la case, retraite forcée à la fin du tour | Draw: {name} stays on the space, forced withdrawal at the end of the turn |
| `duel.result.win` | {name} l'emporte | {name} wins |
| `duel.result.draw` | Nul | Draw |
| `duel.result.fame` | {name} : +{fame} [[fame]]Gloire | {name}: +{fame} [[fame]]Fame |
| `duel.result.wounds` | {name} : {count} Blessure(s) reçue(s) | {name}: {count} Wound(s) taken |
| `duel.result.no_wound` | {name} : aucune Blessure | {name}: no Wound |
| `duel.result.unit_wounded` | Unité blessée : {unit} ({name}) | Unit wounded: {unit} ({name}) |
| `duel.result.stolen` | Artefact volé par {name} : {artifact} | Artifact stolen by {name}: {artifact} |
| `duel.result.pushed` | {name} part sur la case voisine : {place} | {name} goes to the neighbouring space: {place} |
| `duel.result.back` | {name} revient sur sa case de départ | {name} goes back to their starting space |
| `duel.result.stay` | {name} reste sur la case : retraite forcée à la fin du tour | {name} stays on the space: forced withdrawal at the end of the turn |
| `duel.result.keep` | {name} prend la forteresse de {other} | {name} takes {other}'s keep |
| `duel.result.continue` | Continuer | Continue |
| `duel.aftermath` | Défense finie : vos soins et effets spéciaux, puis Finir le tour | Defense over: your healing and special effects, then End turn |
| `duel.hand_over.attacked` | {name} vous attaque : choisissez votre défense. | {name} attacks you: choose your defense. |
| `duel.hand_over.situation` | Combat contre {name} : {action} | Fight against {name}: {action} |
| `duel.hand_over.ended` | Combat contre {name} : fini. | Fight against {name}: over. |
| `duel.hand_over.since` | Depuis votre dernier coup : | Since your last move: |
| `turn_progress.defense` | Défense | Defense |
| `turn_progress.defense_full_tip` | Vous vous défendez contre {name} : ce tour-ci ne compte pas comme votre tour. | You are defending against {name}: this turn does not count as your turn. |
| `turn_progress.defense_partial_tip` | Vous vous défendez contre {name}. | You are defending against {name}. |
| `turn_order.flipped` (réécrite) | Défense complète : passe son prochain tour | Full defense: skips their next turn |
| `board.hover.player_combat` | ⚔ Combat contre {name} si vous vous arrêtez ici | ⚔ Fight against {name} if you stop here |
| `board.hover.player_skipped` | {name} passe son prochain tour : retraite forcée si vous vous arrêtez ici | {name} skips their next turn: forced withdrawal if you stop here |

**Lieu du repousser** (`{place}`) : le nom du site, sinon du terrain, de `board::feature_key` et `board::terrain_key`,
comme le bouton d'aujourd'hui (« Repousser : Forêt (3) ») : « Forêt », « Portail ».

**Réutilisées**, relues dans `assets/i18n/fr.json` de `main` : `combat.resolve_attack` (« Valider l'attaque »),
`combat.resolve_block` (« Valider la parade »), `duel.pass` (« Passer »), `duel.no_block` (« Ne pas parer »),
`duel.end_damage` (« Terminer ({left} perdu(s)) », avec 2 : « Terminer (2 perdu(s)) »), `duel.phase.ranged`
(« Attaques à distance et de siège »), `duel.phase.melee` (« Attaques de mêlée »), `combat.show_board` (« Voir le
plateau »), `combat.back` (« Retour au combat »), `units.wounded` (« Blessée ({wounds}) »), `unit.armor`,
`duel.outcome.win` (« {name} l'emporte, +{fame} gloire » : « Léa l'emporte, +5 gloire »), `duel.outcome.draw` (« Nul :
{name} revient sur sa case de départ »), `combat.knocked_out`, `duel.full` (« Défense complète »), `duel.partial` (« Défense partielle »),
`hand_over.title`, `hand_over.hint`, les clés
`duel.history.unit_*` (spec #228), `effect.*attack` (lignes d'attaque en cours).

**Retirées** : `duel.step.*`, `duel.siege_only`, `duel.reduction_ranged`, `duel.reduction_melee`, `duel.target_hero`,
`duel.target_unit`, `duel.steal`, `duel.push`, `duel.history.attack`, `duel.history.block`, `duel.history.wound`.

**Variantes affichées** (issue #241) :

| Enregistrement | Variante | Clé |
|---|---|---|
| `DuelRecord::Attended` | `full: true` | `duel.history.attended_full` |
| `DuelRecord::Attended` | `full: false` | `duel.history.attended_partial` |
| `DuelRecord::Attack` | `phase: Ranged` | `duel.history.attack_ranged` |
| `DuelRecord::Attack` | `phase: Melee` | `duel.history.attack_melee` |
| `DuelRecord::Pass` | seule | `duel.history.pass` |
| `DuelRecord::Pass` | deux de suite, à distance | `duel.history.double_pass_ranged` |
| `DuelRecord::Pass` | deux de suite, en mêlée | `duel.history.double_pass_melee` |
| `DuelRecord::Block` | `total` = 0 | `duel.history.no_block` |
| `DuelRecord::Block` | `damage` > 0, `reduction` < `total` | `duel.history.block_reduced` |
| `DuelRecord::Block` | `damage` > 0, `reduction` = `total` | `duel.history.block_plain` |
| `DuelRecord::Block` | `damage` = 0, `reduction` = `total` | `duel.history.block_full` |
| `DuelRecord::Block` | `damage` = 0, `reduction` < `total` | `duel.history.block_full_reduced` |
| `DuelRecord::Damage` | `Hero` | `duel.history.wound_hero` |
| `DuelRecord::Damage` | `Unit` | `duel.history.wound_unit` |
| `DuelRecord::Damage` | `Artifact` | `duel.history.steal` |
| `DuelRecord::Damage` | `PushBack` | `duel.history.push` |
| `DuelRecord::DamageLost` | — | `duel.history.lost` |
| `DuelRecord::UnitAffected` | ses cinq `DuelUnitChange` | inchangées (spec #228) |
| `DuelRecord::ContributionCancelled` | — | `duel.history.unit_cancelled` (inchangée) |
| `DuelRecord::Ended` | vainqueur | `duel.outcome.win` |
| `DuelRecord::Ended` | nul, figurine revenue | `duel.outcome.draw` |
| `DuelRecord::Ended` | nul, figurine restée | `duel.outcome.stay` |

**Polices** : aucun caractère nouveau ; « ⚔ » (`board.hover.assault`), « · » et « ÷ » s'affichent déjà. « › » de la
barre des phases est celui de la barre du haut (spec #159).

## Interface

- **Bandeau d'action** en tête de l'écran du combat entre joueurs, sous la barre des phases : la consigne en gros, le
  bouton principal à sa droite (décision Q2 du plan), Entrée (C1, C2, C4, `DuelView::step`, `attacker`, `passes`, actions
  légales). Taille, fond et place : vérification à l'œil (maquette `i252-m1`, `i252-m2`).
- **Barre des phases** et « Voir le plateau », comme l'écran de combat (C5, C16, `DuelView::phase`, `passes`,
  `outcome`). Vérification à l'œil.
- **Colonnes** : la colonne du joueur qui agit est encadrée comme l'encart de l'ordre du tour du joueur en cours (C6) ;
  défense, Blessures reçues, main, Gloire et niveau, unités en texte normal (C17, `DuelView::attendance`, `history`,
  `OpponentView::hand_size`, `fame`, `level`, `units`, `DuelUnitView`). Vérification à l'œil.
- **Signal du même joueur** : un clignotement du bandeau (C7). Vérification à l'œil.
- **Échange** : attaque en cours, cartes, parts annulées et cibles cochables (spec #228, inchangés), lignes de parade
  (C10, C11, `DuelBlockView`, `PlayerView::armor`, `DuelView::attack`), liste fixe des cibles avec leur effet
  (C12 à C14, `DuelView::targets`, `history`, `win_fame`), maquette `i252-m3`, `i252-m3b`.
- **Historique** dans sa zone, sous l'échange, qui prend la hauteur restante et défile jusqu'en bas (C20 à C24) ; les
  titres de section en gras. Vérification à l'œil.
- **Panneau de résultat** à la place de l'échange (décision Q1 du plan), titre en gros, « Continuer » (C25 à C30,
  `DuelView::outcome`, `history`, `OpponentView::figure`, `PlayerView::shields`), maquette `i252-m4`.
- **Panneau de droite** : sans « Finir le tour… » pendant l'écran du combat (C3) ; « Attaquer Sam » mis en avant (C39).
- **Barre du haut du défenseur** : « Défense » (C8).
- **Plateau** : ligne de guidage du défenseur après le combat (C31, `GameScreen::duel_aftermath`), à la place des
  autres bandeaux du plateau ; cases du repousser en évidence (C16) ; infobulle de la case d'un autre joueur (C38).
- **Bandeau de passage** : situation et résumé (C35, C36), sous le titre « Sam, à vous de jouer ».
- **Son** : musique de combat jusqu'à « Continuer », jingle selon Q3 (C32, C33).

**Parties préparées** (`docs/verification-manuelle.md`), toutes en Conquête éclair à 2 (Léa Arythea, Sam Norowas) :

- `duel-attaque` (existante) : survol de la case de Sam (C38), « Attaquer Sam » mis en avant (C39), bandeau « Léa vous
  attaque : choisissez votre défense. » (C35).
- `duel-distance` (existante) : bandeau d'action et « Passer » (C1, C2), barre des phases (C5), parade de Léa avec
  Détermination (C10, C11), « Passer (fin des attaques à distance) » après la passe de l'autre (C4), « Défense » dans
  la barre du haut de Sam (C8), bandeau de passage avec résumé (C36).
- `duel-melee` (existante) : liste fixe des cibles, infobulles, vol puis repousser (C12 à C16), panneau de résultat
  « Léa l'emporte » vu par Léa puis par Sam (C25 à C27), « Continuer » puis plateau et guidage de Sam (C30, C31).
- `duel-forteresse` (existante) : consigne du siège seul (C1).
- `duel-nul` (**nouvelle**, fil 5) : en mêlée, défense complète de Sam, Sam vient de passer ; Léa passe : « Passer (fin
  du combat : nul) » (C4), « Léa et Sam passent : fin du combat, nul » (C23), panneau « Nul » (C25), musique et retour au
  plateau (C30, C32).

### Raccourcis clavier

- **Entrée** : le bouton principal du bandeau d'action (C2), sauf « Terminer » tant qu'une cible reste abordable ; et
  « Continuer » du panneau de résultat (C25). Reporté dans `docs/raccourcis.md` (ligne Entrée du combat, spec #194).
- « Voir le plateau » : pas de touche, comme dans l'écran de combat (spec 031).

## Hors périmètre

- Cartes jouées dans l'historique (décision Q4 du plan) : elles demanderaient de les garder dans `DuelRecord::Attack` (moteur
  et format de sauvegarde).
- Repousser en cliquant la case sur le plateau (C16 la montre seulement).
- Le choix de défense (fenêtre de la spec #194, C9).
- Adversaire automatique : le jingle « un seul humain » (C33) servira à l'Epic #199 (v0.6.0), qui le branchera.

## Questions ouvertes

Aucune.

## Décisions (Mathieu, 2026-12-10)

- **Q1 du plan — Forme de la fin du combat** : panneau de résultat à la place de l'échange, dans l'écran du combat,
  pas de fenêtre (C25).
- **Q2 du plan — Place des boutons** : dans le bandeau d'action en haut, à côté de la consigne (C2), comme « Phase
  suivante » dans la barre des phases de l'écran de combat.
- **Q3 du plan — Jingle de fin** : victoire s'il y a un vainqueur, échec pour un nul, en écran partagé ; selon le
  joueur devant l'écran quand un seul humain joue (C33).
- **Q4 du plan — Cartes jouées dans l'historique** : non, écran seul (hors périmètre).
- **Q5 du plan — Périmètre** : tout le plan dans cette spec, compléments compris, codé en plus de fils (cinq).
- **Q6 — Artefacts volables dans les colonnes** (Mathieu, 2026-12-10) : non ; seulement dans la liste des cibles en
  mêlée, carte au survol. La défausse de l'autre reste hors de la vue, le moteur ne change pas pour cela (C19).

Remarques de Mathieu sur la maquette (2026-12-10), reportées dans les cas :

- Icône de la Gloire dans les colonnes et la ligne de Gloire du résultat (C17, C25).
- La touche d'un bouton se dit en infobulle, pas dans son libellé (C2).
- « Jeton retourné » n'a pas de sens à l'écran : « Défense complète : passe son prochain tour » (C40).

Écarts au plan, faute de place dans le moteur ou après lecture du code (à valider avec la spec) :

- Les artefacts volables des colonnes (B6) : retirés (décision Q6).
- « Même touche que contre des ennemis » pour « Voir le plateau » (B5) : l'écran de combat n'a pas de touche ; aucune ici.
- Le constat P20 (« le jingle est toujours celui de la victoire ») : le code montre qu'aucun jingle ne sonne dans un
  combat entre joueurs (C33) ; la décision Q3 s'applique telle quelle.
- D2 du plan (« l'autre après le bandeau de passage ») précisé par C27 et C28 : l'autre voit le résultat à son prochain
  bandeau, tout de suite s'il joue ensuite, plus tard sinon, sans bandeau de passage ajouté.
