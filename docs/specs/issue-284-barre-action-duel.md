# #284 — Barre d'action en bas dans le combat entre joueurs

- Statut : à valider
- Issue : #284 (milestone v0.5.0)
- Dépend de : #277 (barre d'action du combat contre les monstres, bouton principal, garde contre le double-clic,
  étapes cliquables), #252 (écran du combat entre joueurs : bandeau d'action, liste des cibles, panneau de résultat),
  #194 et #228 (combat entre joueurs, effets spéciaux), #192 (écran partagé, bandeau de passage)
- Livret : MKUE p. 12 et 13 (*Player versus Player Combat*) ; rien de nouveau dans les règles
- Crates touchées : arcanum-i18n (libellés), arcanum-ui
- Origine : décision Q1 de la spec #277 (Mathieu, 2026-12-15 et 2026-12-16) : les deux combats gardent la même
  logique. Revient sur la décision Q2 de la spec #252 (bandeau d'action en haut).
- Maquette : aucune ; le fil de code capture la barre dès qu'elle est posée (partie `duel-distance`) et la montre
  avant de poursuivre.
- Implémentation en **un fil** (Effort Medium) : tests rouges, code, `scripts/verifier.sh`, vérification à l'œil des
  parties `duel-*`, docs, PR prête.

## Objectif

Dans le combat entre joueurs, l'action se commande en bas, juste au-dessus de la main, comme contre les monstres :
la barre d'action dit qui agit et quoi faire, montre l'échange en cours et porte le bouton principal, toujours à la
même place. Mêmes règles que la spec #277 : Entrée déclenche le bouton principal, garde contre le double-clic, étape
suivante de la tête d'écran cliquable quand le bouton principal y mène. Le centre de l'écran garde l'état du combat :
les deux colonnes, l'historique, le panneau de résultat.

## Règles

Aucune règle nouvelle : la spec déplace des éléments de l'écran de la spec #252. Les renvois utiles :

- **Deux passes de suite** finissent la phase à distance, puis, en mêlée, le combat (nul) (MKUE p. 12, 4 ; p. 13,
  *Combat Outcome* 2.a) : c'est le seul cas où le bouton principal mène à l'étape suivante de la barre des phases
  (C4). L'écran le lit dans `DuelView::passes` et `DuelView::phase`, comme le libellé de « Passer » (spec #252, C4).
- **Une attaque se valide avant de passer** : avec des points d'attaque en cours, `DeclareDuelAttack` remplace
  `PassDuelAttack` dans les actions légales (`engine/legal/duel.rs`) ; l'étape suivante n'a alors pas de commande (C5).

## Modèle

Termes du glossaire : combat entre joueurs, attaque à distance et de siège, parade, repousser, Blessure. « Barre
d'action », « bouton principal » et « étape » sont des termes d'interface (specs #252, #277). Aucun terme nouveau.

**Rien dans le moteur ni dans la vue**, rien de sauvegardé. Les données de l'écran viennent toutes de champs existants
de `DuelView` (`step`, `phase`, `passes`, `attack_in_progress`, `outcome`) et des actions légales.

**Écran (arcanum-ui)** :

- `DuelAction` (le contenu de la barre, `DuelScreen::action`) garde son nom, sa consigne `text` et `same_player` ; son
  bouton devient `primary: Option<PrimaryButton>`, le type du bouton principal du combat contre les monstres
  (`screen/combat.rs` : libellé, commande, touche, mise en avant, infobulle), à la place de `button: Option<Button>`.
- `DuelResult::button` est retiré : « Continuer » devient le bouton principal de la barre (C7, décision Q2).
- `PhaseStep::command` et `PhaseStep::tooltip`, déjà là pour le combat contre les monstres, sont remplis pour l'étape
  suivante de la barre des phases du duel (C4, C5).
- Le dessin de la barre (cadre, hauteur fixe, zone de gauche qui défile, « Annuler » puis bouton principal à droite,
  garde contre le double-clic) est **partagé** entre `app/combat.rs` et `app/duel.rs` au lieu d'être recopié ; le fil
  de code choisit la forme (fonction commune, module `app/action_bar.rs`) et la cite dans `docs/architecture.md`.

**Repères de l'écran** (le duel garde sa zone ; la barre remplace le bandeau d'action du haut) :

```
┌ Combat contre Sam ──────────────────────────────────────────────────────────────────────────────┐
│ [✓ Distance et siège] — [2 Mêlée] — (3 Issue)      Léa a passé                    [Voir le plateau] │ tête (C9)
│ ┌ Léa · Arythea ┐  ┌ Historique par phase ─────────────────────────┐  ╔ Sam · Norowas ═════╗     │
│ │ Agresseur      │  │ Attaques à distance et de siège               │  ║ Défense complète   ║     │ centre (C10)
│ │ Armure 2 …     │  │    Sam choisit la défense complète            │  ║ Armure 2 …         ║     │
│ └───────────────┘  │ (ou panneau de résultat, C7)                  │  ╚════════════════════╝     │
│                    └───────────────────────────────────────────────┘                             │
│ ┌ barre d'action ─────────────────────────────────────────────────────────────────────────────┐ │
│ │ Léa : assignez 8 dégât(s) : blessures, vol d'un artefact ou repousser.        (consigne, C1) │ │
│ │ Attaque 8 · Dégâts à assigner : 8                                                            │ │ échange (C2, C3)
│ │ [Sam (héros) : 1 Blessure · 2] [Golems gardiens : 1 Blessure · 6]            [Terminer     ] │ │ bouton principal
│ │ [Anneau de rubis : voler · 5] [Repousser : Forêt · 3] [Repousser : Portail · 2] [(8 perdu(s))]│ │ à place fixe (C1)
│ └──────────────────────────────────────────────────────────────────────────────────────────────┘ │
├ Unités ─────────── Main ─────────────────────────────────────────────────────────────────────────┤
```

## Actions et événements

Aucune action ni aucun événement nouveaux ; aucune commande d'écran nouvelle. L'étape cliquable (C4) envoie la même
commande que le bouton principal (`Command::Play` de `PassDuelAttack`), « Continuer » garde
`Command::CloseDuelResult`.

## Comportements attendus

Chaque cas devient au moins un test (nom indicatif entre parenthèses), dans `crates/arcanum-ui/tests/
ergonomie_combat_entre_joueurs.rs`, sur l'état posé partagé de la spec #194 (`crates/arcanum-core/tests/duel/mod.rs`) :
Conquête éclair à 2, **Léa** (A, Arythea, niveau 1, armure 2) attaque **Sam** (B, Norowas, niveau 1, armure 2) sur
la plaine (1, 0) ; `duel_on(PLAIN, true)` : défense complète, Sam attaque le premier ; `b_ranged_three` : Sam attaque
à distance de 3 ; `a_melee_eight` : en mêlée, Léa attaque de 8, Sam ne pare pas. La mise en page ne se teste pas
(ADR 0006) : elle se vérifie à l'œil (C12).

### La barre et son bouton principal

- **C1** — La barre d'action est en bas de la zone du duel, juste au-dessus de la main, à hauteur fixe, comme celle du
  combat contre les monstres (spec #277, C15, C23) ; le bandeau d'action du haut disparaît. Sa première ligne est la
  consigne de la spec #252 (C1, `duel.action.named`), en plus gros que le reste de la barre (le nom du joueur qui agit
  doit se lire de loin en écran partagé) ; à droite, toujours à la même place, le bouton principal. Ses libellés,
  sa commande et sa touche ne changent pas (spec #252, C2 et C4 : « Valider l'attaque », « Passer », « Passer (fin
  des attaques à distance) », « Passer (fin du combat : nul) », « Valider la parade », « Ne pas parer », « Terminer
  (n perdu(s)) ») ; il devient un `PrimaryButton`, toujours avec une commande, sans mise en avant
  (`action_bar_primary_button`, qui reprend `action_banner_main_button_and_enter` avec `primary`). Placement :
  vérification à l'œil.
- **C2** — L'échange en cours passe de la colonne du milieu à la barre, sous la consigne, dans cet ordre : attaque en
  cours ou validée (`DuelScreen::attack`), parts annulées (`cancelled`), cartes et unités jouées (`cards`), unités à
  viser par un effet (`effect_targets`, spec #228), réduction de la parade (`reduction`) et ce qu'en fera l'autre
  (`block_outcome`), dégâts à assigner (`damage_left`). Les champs ne changent pas (tests de la spec #252, C10, C11,
  et de la spec #228, inchangés) ; la zone de gauche de la barre défile si tout ne tient pas, comme contre les
  monstres. Vérification à l'œil (parties `duel-distance` et `duel-melee`).
- **C3** — À l'assignation, la liste des cibles (`DuelScreen::targets`, spec #252, C12 à C14) passe dans la barre :
  un bouton par cible, côte à côte et repliés sur plusieurs lignes, dans l'ordre de la liste fixe (héros, unités,
  artefacts, repousser) ; une cible prise reste à sa place, grisée, avec « fait ». L'effet de chaque cible n'est plus
  écrit à droite du bouton mais dans son infobulle (déjà le cas), la carte de l'artefact toujours au survol
  (décision Q1). Les lignes de la vue ne changent pas (`targets_stay_in_place`, `target_row_labels`,
  `target_row_effects`, inchangés). Vérification à l'œil (partie `duel-melee`, cinq cibles).

### Les étapes de la tête

- **C4** — Quand le bouton principal du joueur de l'écran est la passe qui finit la phase (l'autre vient de passer,
  `DuelView::passes` = 1), l'étape suivante de la barre des phases a la même commande que lui et une infobulle qui dit
  la suite : `duel_on(PLAIN, true)` puis la passe de Sam, pour Léa, « Mêlée » a la commande de « Passer (fin des
  attaques à distance) » et l'infobulle « Sam a passé : passez aussi pour finir les attaques à distance. » ; en
  mêlée, après la passe de Léa, pour Sam, « Issue » a la commande de « Passer (fin du combat : nul) » et l'infobulle
  « Léa a passé : passez aussi pour finir le combat sur un nul. » Les autres étapes n'ont pas de commande
  (`next_phase_step_passes_when_the_other_passed`) — MKUE p. 12, 4 ; p. 13, *Combat Outcome* 2.a
- **C5** — Sinon, l'étape suivante n'a pas de commande et son infobulle dit pourquoi :
  - personne n'a passé, ou à la parade et à l'assignation : en phase à distance, « Mêlée » : « La mêlée commence
    quand les deux joueurs passent l'un après l'autre. » ; en mêlée, « Issue » : « Le combat finit quand les deux
    joueurs passent l'un après l'autre, ou quand l'un repousse l'autre. » ;
  - attaque en cours (`DuelView::attack_in_progress` non nulle, Léa a joué Rage sans valider) : « Validez l'attaque
    en cours. » ;
  - combat fini : aucune infobulle.
  (`next_phase_step_explains_why_it_is_locked`)
- **C6** — Comme pour le combat contre les monstres (spec #277, C17), la garde contre le double-clic vaut pour le
  bouton principal du duel, l'étape cliquable (C4) et Entrée : rien n'agit pendant 0,5 s après un changement de
  libellé du bouton principal (`primary_armed`, déjà testée). L'écran du duel compte comme l'écran de combat pour
  cette garde (`primary_guard` n'est plus remis à zéro pendant le duel, `app/mod.rs`). Le cas visé : Sam pare
  entièrement puis attaque à son tour (spec #252, C7), le bouton passe de « Valider la parade » à « Passer » sous la
  souris. Vérification à l'œil (dessin et horloge de l'application, sans test).

### La fin du combat

- **C7** — Le combat fini, pour le joueur qui doit voir le résultat (`DuelScreen::result` présent), la barre reste :
  sa consigne est l'issue (`DuelScreen::outcome`, « Léa l'emporte, +5 gloire », « Nul : … ») et son bouton principal
  « Continuer » (`Command::CloseDuelResult`, Entrée), mis en avant comme « Fin du combat » après la victoire contre
  les monstres (`PrimaryButton::emphasized`, spec #277, C33) ; le panneau de résultat garde le centre (spec #252,
  décision Q1), sans bouton. Hors de ce cas, aucune barre une fois le combat fini, comme aujourd'hui
  (`result_continue_is_the_primary_button` ; `result_panel_lines` perd ses trois lignes sur `result.button`) — décision Q2

### Ce qui ne change pas, et l'écran

- **C8** — Comme aujourd'hui (spec #252, L1, test `action_banner_without_button_when_waiting`), le joueur de l'écran
  qui n'agit pas voit la consigne de l'autre, sans bouton principal ; la place du bouton reste vide. Pendant le bandeau
  de passage (spec #192), la barre est dessinée au-dessus du bandeau, sans changement de son contenu.
- **C9** — La tête de l'écran garde le titre, la barre des phases, « Léa a passé » et « Voir le plateau », puis la
  ligne « Assommé : … » (`knocked_out`). La barre des phases est dessinée comme celle du combat contre les monstres
  (traits entre les étapes au lieu de « › », même fonction `phase_step`). Vérification à l'œil.
- **C10** — Le centre garde les deux colonnes (spec #252, C6, C17) et, entre elles, l'historique par phase (C20 à C24)
  ou le panneau de résultat (C25) ; l'historique prend la hauteur libérée. Vérification à l'œil.
- **C11** — Le clignotement de l'étape qui change sans changer de joueur (spec #252, C7, `DuelAction::same_player`)
  passe au cadre de la barre. Les fenêtres de choix pendant le duel (mana, Concentration, carte à défausser)
  s'affichent dans la barre, à la place de la consigne, comme contre les monstres (spec #277, C23), au lieu du
  bandeau par-dessus le bas de l'écran. Vérification à l'œil : le fil de code choisit un choix accessible depuis une
  partie `duel-*` et le note dans la PR.
- **C12** — Vérification à l'œil de tout le duel sur les parties `duel-attaque`, `duel-distance`, `duel-melee`,
  `duel-nul` et `duel-forteresse` (barre, étapes cliquables, cibles, résultat, bandeau de passage) ; captures
  `i284-v*` dans les fichiers du projet. (sans test)
- **C13** — Docs : `docs/raccourcis.md` (ligne Entrée du combat : la garde de 0,5 s vaut aussi dans le combat entre
  joueurs, « Continuer » est le bouton principal), `docs/architecture.md` (barre partagée), `docs/verification-
  manuelle.md` (lignes `duel-*` : « bandeau » devient « barre d'action »), `docs/reference/index-par-notion.md`
  (ligne « Combat entre joueurs » : renvoi à cette spec), spec #252 (C1, C2 : renvoi à cette spec). (sans test)
- **C14** — Libellés : ceux du tableau existent en fr et en en (test existant des libellés manquants). — ADR 0003

**Tests existants qui changent** (recherche faite à la rédaction, `grep -rn '\.button\b'` et `'\.action\b'` dans
`crates/arcanum-ui/tests`) :

- `ergonomie_combat_entre_joueurs.rs` : `button_of` (lit `action.button`) et ses appelants
  (`action_banner_main_button_and_enter`, `pass_button_tells_what_follows`), `action_banner_without_button_when_waiting`
  (`action.button`), `result_panel_lines` (`result.button`), `action_banner_names_player_and_step` (ligne qui attend
  `action` absent sur un nul : vrai seulement une fois le résultat vu, C7 ; l'état posé sans session le montre encore).
- `combat_entre_joueurs.rs` : l'aide `main_button` (lit `action.button`), utilisée par `duel_window_shows_reduction`
  et `duel_damage_buttons_with_cost`.

## Cas limites et refus

- **L1** — Défenseur fortifié (partie `duel-forteresse`) : la consigne dit « attaquez de siège seulement » (spec #252,
  C1) ; rien ne change pour les étapes.
- **L2** — Repousser finit le combat sans passe : l'étape « Issue » n'a jamais de commande à l'assignation ; le combat
  fini, C7.
- **L3** — Pas de bouton « Annuler » dans la barre du duel : une attaque entre joueurs n'est jamais insuffisante, et
  une parade nulle se valide (« Ne pas parer ») ; revenir en arrière reste Ctrl+Z.
- **L4** — « Voir le plateau » (spec #252, C16) montre le plateau sans la barre, comme contre les monstres ; « Retour
  au combat » la retrouve.
- **L5** — Pendant le panneau de résultat, seuls Entrée (« Continuer »), Ctrl+Z, Ctrl+S et Ctrl+O agissent (spec #252,
  L4, inchangé).

## Information cachée

Rien de nouveau : la barre ne montre que ce que l'écran du duel montre déjà (spec #252, tout y est public).

## Libellés (i18n)

Clés nouvelles (fr / en) :

| Clé | fr | en | Cas |
|---|---|---|---|
| `duel.next.end_ranged` | {name} a passé : passez aussi pour finir les attaques à distance. | {name} passed: pass too to end the ranged attacks. | C4 |
| `duel.next.end_melee` | {name} a passé : passez aussi pour finir le combat sur un nul. | {name} passed: pass too to end the combat in a draw. | C4 |
| `duel.next.melee` | La mêlée commence quand les deux joueurs passent l'un après l'autre. | Melee starts when both players pass one after the other. | C5 |
| `duel.next.outcome` | Le combat finit quand les deux joueurs passent l'un après l'autre, ou quand l'un repousse l'autre. | The combat ends when both players pass one after the other, or when one pushes the other back. | C5 |
| `duel.next.locked_attack` | Validez l'attaque en cours. | Resolve the current attack. | C5 |

Clés réutilisées (valeurs relues dans `assets/i18n/fr.json`) : `duel.action.named` « {name} : {action} » (C1),
`duel.pass_end_ranged` « Passer (fin des attaques à distance) », `duel.pass_end_melee` « Passer (fin du combat :
nul) » (C4), `duel.result.continue` « Continuer » (C7), `duel.outcome.win` « {name} l'emporte, +{fame} gloire »,
`duel.outcome.draw` « Nul : {name} revient sur sa case de départ », `duel.outcome.stay` « Nul : {name} reste sur la
case, retraite forcée à la fin du tour » (C7). Aucune clé retirée.

## Interface

- **Barre d'action** en bas, hauteur fixe, consigne en tête (C1, `DuelScreen::action`) ; vérification à l'œil.
- **Bouton principal** à place fixe, Entrée, garde contre le double-clic (C1, C6, `DuelAction::primary`).
- **Échange en cours** dans la barre (C2, champs existants de `DuelScreen`) ; vérification à l'œil.
- **Cibles** en boutons dans la barre, effet en infobulle (C3, `DuelScreen::targets`) ; vérification à l'œil.
- **Étape suivante cliquable** quand la passe finit la phase, infobulle sinon (C4, C5, `PhaseStep::command`,
  `PhaseStep::tooltip`, nourris par `DuelView::passes`, `phase`, `step`, `attack_in_progress`).
- **« Continuer »** en bouton principal mis en avant (C7, `DuelView::outcome`).
- **Tête, centre, clignotement, choix dans la barre** (C9 à C11) : vérification à l'œil.

**Parties préparées** : aucune nouvelle. `duel-attaque` (bandeau de passage, C8), `duel-distance` (barre à distance,
parade, assignation contre le héros, étape « Mêlée » cliquable après la passe de Sam : C1, C2, C4), `duel-melee`
(cinq cibles dans la barre, C3), `duel-nul` (étape « Issue » cliquable, « Continuer » mis en avant : C4, C7),
`duel-forteresse` (L1).

### Raccourcis clavier

Aucune touche nouvelle. Entrée garde son effet (spec #252, C2 ; C25) ; la garde de 0,5 s après un changement du bouton
principal (spec #277, C17) vaut désormais aussi dans le combat entre joueurs (C6), reporté dans `docs/raccourcis.md`.

## Hors périmètre

- Un bouton « Annuler » dans le duel (L3).
- Les colonnes des joueurs et l'historique : inchangés (spec #252).
- La fenêtre du choix de défense (spec #252, C9) : reste une fenêtre.

## Questions ouvertes

- **Q1** — Où vont les cibles de l'assignation ? La liste de la spec #252 (une ligne par cible, l'effet écrit à droite)
  compte jusqu'à cinq lignes et plus (héros, unités, artefacts, une case par repousser) : elle ne tient pas dans la
  barre de 132 px.
  (a) **Proposé** : dans la barre, en boutons côte à côte repliés, l'effet en infobulle (C3) : toute l'action en bas,
  comme l'assignation contre les monstres ;
  (b) la liste reste au centre, à sa place actuelle avec ses effets écrits ; la barre ne porte que la consigne, les
  dégâts restants et « Terminer ».
- **Q2** — « Continuer », à la fin du combat, devient-il le bouton principal de la barre (C7) ? **Proposé** : oui, mis
  en avant, à la place de tous les autres boutons principaux ; le panneau de résultat garde le centre, sans bouton.
  Sinon, il reste dans le panneau et la barre disparaît une fois le combat fini.
