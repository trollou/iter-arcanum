# #159 — Avancement du tour

- Statut : à valider
- Issue : #159 (Epic #97 Tutoriel et aide aux règles en jeu, milestone v0.3.0)
- Dépend de : spec 074 (barre de menu), spec 040 (interaction), spec 030 et 031 (provocation, défi, combat), spec 044 et
  045 (sites d'aventure, offrande)
- Livret : MKUE p. 6, 6 (tour normal : déplacement puis une seule action)
- Crates touchées : arcanum-ui, assets/i18n

## Objectif

Le joueur voit d'un coup d'œil où il en est dans son tour : déplacement en cours ou terminé, action à faire, en cours ou
faite. Au survol, une infobulle rappelle que commencer l'action termine le déplacement. Rien ne change dans le moteur :
l'écran lit la vue.

Origine : retour d'un joueur sur la v0.1.0 (Epic #97), surpris de ne plus pouvoir se déplacer après avoir interagi ou
combattu. Aujourd'hui, seul le survol d'une case le dit (« Déplacement terminé pour ce tour », `board.hover.movement_ended`).

## Mises en forme proposées (maquette)

Code de maquette sur la branche `maquette/159-avancement-du-tour` (jamais fusionnée) : `ARCANUM_MAQUETTE_159=barre`,
`panneau`, `figurine` ou `pastilles` choisit la mise en forme ; module `crates/arcanum-ui/src/app/maquette_159.rs`.
Captures dans les fichiers du projet, partie préparée `interaction` (Norowas sur le village), au départ puis après
« Interagir » : `captures/m159-<forme>-depart.png` et `captures/m159-<forme>-interaction.png`.

| | Forme | Où | Pour | Contre |
|---|---|---|---|---|
| **A** | **Fil d'étapes** « Déplacement › Action › Fin du tour » | Barre du haut, après « Manche 1/4 (tour 1) » | Dit l'ordre du tour sans phrase ; à côté de la manche et du tour, là où l'on cherche « où en suis-je » ; reste visible pendant le combat (la barre ne change pas, spec 074) ; une ligne de texte, rien sur le plateau | Petit, en haut de l'écran : on peut ne pas le voir au début (le tutoriel #156 le montrera) |
| B | Deux lignes « Déplacement : en cours » / « Action : à faire » avec un rond de couleur | Haut du panneau de droite, au-dessus du héros | Le plus explicite | Deux lignes de plus dans un panneau déjà chargé ; du texte permanent |
| C | Deux médaillons « M » et « A » (coche quand c'est fini) | Plateau, à droite de la figurine du héros | Là où le joueur regarde quand il se déplace | Encombre le plateau près des boutons d'action des sites ; lettres à traduire ; caché par le combat |
| D | Deux pastilles de couleur « Déplacement » « Action » | Panneau de droite, au-dessus de « Offres… » et « Finir le tour… » | La forme d'origine de l'issue | Loin du plateau ; pastilles sans l'ordre du tour |

**Proposition : A**, le fil d'étapes. C'est la seule forme qui montre l'ordre (le déplacement *puis* l'action), qui est
justement la règle mal comprise, sans texte d'explication permanent (Mathieu, 2026-12-02 : les explications de déroulé vont
au tutoriel). Le reste de la spec décrit A ; B, C ou D ne changeraient que la section Interface (Q1).

## Règles

- **Tour normal** (MKUE p. 6, 6.a à 6.d) : d'abord le déplacement, facultatif, puis une seule action ; plus de déplacement
  après l'action. La spec ne fait que montrer où en est le joueur : le moteur décide déjà (`movement_ended`,
  `turn_action_taken`, issue privée 164 ; spec 057 pour le glossaire).
- **Points perdus au début de l'action** (MKUE p. 6, 6.e) : inchangé (spec 040). Non rappelé dans l'infobulle, pour rester
  courte (hors périmètre, tutoriel #157).
- **Repos** (MKUE p. 6, 7) : dans le jeu, le repos se choisit à la fin du tour (spec 034, cases Blessure de la fenêtre de fin
  du tour), il n'est pas un état du tour. Pas d'étape « Repos » (hors périmètre).
- Aucune règle nouvelle, aucun changement du moteur ni des événements.

## Modèle

Termes du glossaire : Phase de déplacement (`movement_ended` faux), Tour normal, Action du tour, Fin du tour. **« Déplacement »
et non « Mouvement »** : le glossaire nomme ainsi la phase (« Movement phase », `docs/glossaire.md`), comme l'infobulle
actuelle des cases ; « Mouvement » reste le nom des points (Q2).

Un nouveau type d'écran, sans donnée nouvelle dans l'état : **l'avancement du tour** (`TurnProgress`, dans `MenuBar`), calculé
depuis la vue seule.

**Étape Déplacement** :
- **terminée** si `PlayerView::movement_ended`, ou si l'action a commencé (voir ci-dessous) ;
- **en cours** sinon, même sans point de mouvement : une unité ou une carte peut encore en donner.

**Étape Action**, dans cet ordre :
- **en cours** si une interaction est ouverte (`PlayerView::interaction`, jusqu'à la fin du tour : on peut encore acheter ou
  recruter), si un combat n'est pas fini (`PlayerView::combat` avec `ended` faux), ou si des ennemis attendent le combat
  (`PlayerView::enemies_to_fight` non vide, sans combat : défi déclaré ou provocation) ;
- **faite** si un combat a eu lieu et est fini (`combat` avec `ended` vrai), ou si le héros est entré dans un site d'aventure
  ou a fait une offrande sans combat (`PlayerView::adventure`) ;
- **impossible** si `PlayerView::turn_action_taken` est vrai sans rien de tout cela (main faite seulement de Blessures, annonce
  de fin de manche obligatoire : MKUE p. 6, 3.b et 7.a) ;
- **à faire** sinon.

**Étape Fin du tour** : **à venir**, ou **prochaine** quand l'action est faite ou impossible (il ne reste qu'à finir le tour).

**Pas d'avancement** (la barre n'affiche rien à sa place) : pendant le choix des tactiques (`PlayerView::tactic_choice` non
vide) et une fois la partie finie (`PlayerView::game_end`).

## Actions et événements

Aucune action ni aucun événement nouveaux.

## Comportements attendus

Tests dans `crates/arcanum-ui/tests/avancement_du_tour.rs`, sur `MenuBar::turn_progress` (bac à sable, Arythea, sauf mention ;
cases et ennemis de `docs/reference/bac-a-sable.md`, les mêmes que les parties préparées `interaction` et
`combat-deux-ennemis`).

- **C1** — Au début du tour, le déplacement est en cours, l'action à faire, la fin du tour à venir
  (`turn_starts_with_movement_in_progress`) — MKUE p. 6, 6.a.
- **C2** — Après un pas du village (2, −3) à la plaine (1, −2), loin des Rôdeurs (Marche jouée, coût 2), le déplacement reste
  en cours et l'action à faire
  (`step_keeps_movement_in_progress`) — MKUE p. 6, 6.a.
- **C3** — Figurine sur le village (2, −3), « Interagir » : déplacement terminé, action en cours
  (`interaction_ends_movement`) — MKUE p. 6, 6.d.
- **C4** — Après un achat dans cette interaction (point de soin), l'action reste en cours (`interaction_stays_in_progress`).
- **C5** — Figurine sur la plaine (2, −2), défier les Rôdeurs (3, −3) sans engager le combat : déplacement terminé, action en
  cours (`challenge_starts_action`) — MKUE p. 6, 6.c.
- **C6** — Pendant le combat engagé contre eux, action en cours (`combat_in_progress`) ; le combat fini (ennemi vaincu ou
  phase d'attaque passée), action faite et fin du tour prochaine (`finished_combat_marks_action_taken`) — MKUE p. 6, 6.d.
- **C7** — Partie de la ruine à autel (campagne 8 en 2A, partie préparée `ruines-autel`), offrande payée : action faite,
  déplacement terminé (`altar_tribute_marks_action_taken`) — MKUE p. 6, 6.c.
- **C8** — Un pas du village (2, −3) à la plaine (2, −2), deux cases voisines des Rôdeurs (3, −3), les provoque (spec 030) :
  déplacement terminé, action en cours (`provocation_starts_action`) — MKUE p. 6, 6.b.
- **C9** — Main faite seulement de Blessures au début du tour : déplacement en cours, action impossible, fin du tour prochaine
  (`wounds_only_hand_makes_action_unavailable`) — MKUE p. 6, 7.a.
- **C10** — Après la fin du tour, le tour suivant repart comme C1 (`next_turn_resets_progress`).
- **C11** — Pendant le choix des tactiques (Première reconnaissance, début de manche) et après la fin de la partie, pas
  d'avancement (`no_progress_outside_a_turn`).
- **C12** — L'infobulle donne l'état des deux étapes puis le rappel de la règle, en fr et en en (`progress_tooltip_tells_rule`).
- **C13** — Les libellés s'affichent avec les polices par défaut d'egui, « › » compris (`default_fonts_draw_progress`, sur le
  modèle de `default_fonts_draw_sort_arrows` ; vu à la rédaction : « › » présent, « ● » et « ✓ » absents).

Tests existants touchés : aucun. `MenuBar` n'est construit que par `menu_bar()` (`crates/arcanum-ui/src/menu_bar.rs`) ; aucun
test ne l'écrit champ par champ (`grep -rn "MenuBar {" crates`).

## Cas limites et refus

- **L1** — Retour en arrière (spec 024) : l'avancement suit la vue, il revient avec elle (couvert par la vue, pas de test à
  part).
- **L2** — Tour supplémentaire (Distorsion temporelle, spec 057) : un tour comme un autre, C1 à son début.
- **L3** — Assaut d'un site fortifié (spec 043) : un combat, C6.
- **L4** — Après une retraite d'assaut, le combat est fini : action faite.

## Information cachée

Rien de nouveau : tous les champs lus sont publics et déjà dans la vue (`movement_ended`, `turn_action_taken`, `combat`,
`interaction`, `adventure`, `enemies_to_fight`, `tactic_choice`, `game_end`).

## Libellés (i18n)

Nouveau groupe `turn_progress` (vérifié absent de `assets/i18n/fr.json`) :

| Clé | fr | en |
|---|---|---|
| `turn_progress.movement` | Déplacement | Movement |
| `turn_progress.action` | Action | Action |
| `turn_progress.end` | Fin du tour | End of turn |
| `turn_progress.movement_current` | Déplacement en cours | Movement in progress |
| `turn_progress.movement_done` | Déplacement terminé | Movement over |
| `turn_progress.action_todo` | Action à faire | Action to take |
| `turn_progress.action_current` | Action en cours | Action in progress |
| `turn_progress.action_done` | Action faite | Action taken |
| `turn_progress.action_unavailable` | Pas d'action possible ce tour | No action possible this turn |
| `turn_progress.rule` | Le déplacement vient avant l'action : commencer l'action (combat, interaction, site) termine le déplacement. | Movement comes before your action: starting it (combat, interaction, site) ends your movement. |

Le séparateur « › » n'est pas un libellé (ponctuation, présente dans les polices par défaut : C13). Clé réutilisée, inchangée :
`board.hover.movement_ended` (« Déplacement terminé pour ce tour »).

## Interface

- **Fil d'étapes** dans la barre du haut, après la manche et avant les pioches de tuiles : « Déplacement › Action › Fin du
  tour » (C1 à C11, `MenuBar::turn_progress`, nourri par les champs de la vue listés au Modèle).
- **Étape en cours** à la couleur d'accent, soulignée ; **étape finie** pâlie et barrée ; **à venir** en gris ; action
  impossible en gris barré (vérification à l'œil). Couleurs de la maquette, reprises telles quelles.
- **Infobulle** sur tout le fil : les deux états, une ligne vide, puis `turn_progress.rule` (C12).
- **Rien** à la place du fil pendant le choix des tactiques et en fin de partie (C11).
- Le survol d'une case garde « Déplacement terminé pour ce tour » (inchangé).

**Parties préparées**, existantes (`docs/verification-manuelle.md`) :
- `interaction` : départ (C1), puis « Interagir » (C3), puis un achat (C4).
- `combat-deux-ennemis` : défier les Rôdeurs (C5), engager le combat (C6, fil visible au-dessus de l'écran de combat), le
  finir (C6, Fin du tour prochaine).
- `ruines-autel` : offrande (C7).

### Raccourcis clavier

Aucun : le fil ne se clique pas.

## Hors périmètre

- Mise en avant du fil par le tutoriel (#156) et explication à la première fin de déplacement (#157).
- Rappel des points de mouvement et d'influence perdus au début de l'action (MKUE p. 6, 6.e) : tutoriel.
- Étape « Repos » : le repos se choisit à la fin du tour (spec 034).
- Clic sur « Fin du tour » dans le fil pour finir le tour : le bouton « Finir le tour… » existe déjà.

## Questions ouvertes

- **Q1** — Quelle mise en forme : A (fil d'étapes dans la barre du haut, proposée), B (deux lignes en haut du panneau de
  droite), C (médaillons à côté de la figurine) ou D (pastilles au-dessus de « Finir le tour… ») ? Une combinaison est
  possible (A + C, par exemple), au prix d'un peu plus d'encombrement.
- **Q2** — « Déplacement » (glossaire, proposé) ou « Mouvement » (mot de l'issue) pour la première étape ?
- **Q3** — Garder l'étape « Fin du tour » dans le fil (proposé : elle dit que le tour finit par là et s'allume quand il ne
  reste rien à faire), ou s'en tenir à Déplacement et Action ?
- **Q4** — Une interaction reste « en cours » jusqu'à la fin du tour (on peut encore acheter), proposé ; ou « faite » dès
  qu'elle commence ?
