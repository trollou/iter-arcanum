# #303 — Niveaux Difficile et Expert de l'ordinateur

- Statut : validée (Mathieu, 2026-12-25), implémentée le 2026-12-25 ; A1 manqué et A5 partiel ; mesurés à nouveau après la spec #358 : toujours 62 % contre Normal
- Issue : #303 (Epic #301, milestone v0.7.0)
- Dépend de : spec #302 (états tirés), #201 (joueur heuristique, simulateur scellé, ADR 0011), #300 (choix regroupés), #299 (arène), #200 (sièges, `Threaded`)
- Livret : MKUE p. 5 (*Reverting*), p. 10 (*City Assaults*), p. 13 (*Cooperative City Assault*), p. 19 et 20 (scénarios)
- Crates touchées : arcanum-players ; arcanum-core (`AiLevel`, `simulate`) ; arcanum-persistance (empreinte du format) ; arcanum-ui (menu, libellés)
- Maquette : branche `maquette/303-recherche-plate`
- Sans objet : Actions et événements, Raccourcis clavier

## Objectif

L'ordinateur gagne deux niveaux au-dessus de Normal. **Difficile** bat nettement Normal, **Expert** bat nettement Difficile. Tous deux sont mesurés
sur le but du scénario, pas seulement sur la Gloire. L'attente reste supportable pour un humain à l'écran.

Mathieu fixe les objectifs de jeu ; l'essai de faisabilité dit quelle méthode les approche (D1).

## Objectifs de jeu

Proposés par Mathieu le 2026-12-24. La colonne Normal est mesurée.

| Mesure | Normal aujourd'hui | Difficile | Expert |
|---|---|---|---|
| Duel en Conquête éclair | 66,5 % contre Facile (spec #201, A2) | 65 % contre Normal | 65 % contre Difficile |
| Victoires en Conquête en solitaire | 0 sur 80 | 50 % | 75 % |
| Victoires en Coopération éclair à deux | 0 sur 60 | 50 % | 75 % |
| Attente par tour de l'ordinateur | non mesurée par tour ; 0,58 s au pire par coup | 5 s | 15 s |

- **Une victoire en solo ou en coopération demande toutes les cités** (MKUE p. 19 et 20) : niveaux 5 puis 8. Normal n'en a pris aucune en 80 parties
  en solitaire, et une seule en 60 Coopérations éclair.
- **Le héros de Normal est trop faible pour cela.** Posé au pied d'une cité de niveau 5 au début des manches 4 à 6 (43 assauts, 16 parties, oracle
  `cities`), il a en moyenne le niveau 4,4 et 2,2 unités, et vainc 0,7 défenseur sur 3 ; une seule cité est prise en un assaut.
- 50 % et 75 % restent les objectifs de Difficile et d'Expert, portés par l'issue #358 (D4). Deux paliers se mesurent avant : la part des parties où **une** cité est prise, puis où
  **toutes** le sont.

## Essai de faisabilité

Maquette `maquette/303-recherche-plate` : `crates/arcanum-players/src/search.rs`, commandes en tête de
`crates/arcanum-players/tests/essai_recherche.rs`. Un seul fil de calcul par partie. ± : erreur de la moyenne.

**Ce qui est essayé.** Une **recherche plate** : quelques suites de coups sont jouées sur les mêmes états tirés (#302), puis une **politique** (le
planificateur de Normal, à petit budget) continue pour tous les joueurs jusqu'à la fin de l'horizon. La suite de meilleure note moyenne gagne, si elle
dépasse celle de Normal d'une erreur type. Les suites viennent soit de Normal seul, soit de plusieurs **stratégies** : Normal, et quatre variantes de
ses poids (cités, recrutement, exploration, audace).

### Conquête en solitaire

40 parties, graines 1000 à 1039, sauf mention contraire.

| Joueur | Gloire | Score | Calcul par partie |
|---|---|---|---|
| **Normal** | **40,9 ± 1,9** | **66,0 ± 2,8** | 9 s |
| Suites de Normal, fin du tour, politique très rapide | 37,0 ± 2,1 | 65,4 | 25 s |
| Suites de Normal, fin du tour suivant, politique très rapide | 37,7 ± 1,9 | 65,8 | 77 s |
| Suites de Normal, fin du tour, Normal entier pour politique | 39,1 ± 1,6 | 67,5 ± 2,4 | 218 s |
| **Stratégies, trois tours** | **46,2 ± 2,2** | **77,8 ± 3,4** | 316 s |

Sur les mêmes graines, la recherche entre stratégies gagne 5,3 ± 2,0 de Gloire par partie de plus que Normal. C'est le meilleur de plusieurs réglages
essayés sur ces graines, donc confirmé sur 40 graines neuves (3000 à 3039) : 45,2 ± 2,1 de Gloire contre 39,0 ± 1,6, soit 6,2 ± 2,4 de plus par partie,
et un score de 75,0 contre 63,7.

Sur 80 parties (graines 1000 à 1079) : Normal fait 38,8 ± 1,5 de Gloire, 39,1 avec quatre fois plus de coups simulés, et 34,7 s'il suit sa suite sans
la revoir à chaque coup. Aucun joueur de cette section ne prend une cité.

### Conquête éclair à deux, contre Normal

Sièges alternés, moitié des parties à chaque siège.

| Joueur | Parties | Victoires | Gloire | Gloire de Normal | Calcul par partie |
|---|---|---|---|---|---|
| Suites de Normal, fin du tour, plan revu à chaque coup | 60 | 73 % ± 6 | 27,2 | 21,9 | 90 s |
| Stratégies, trois tours | 40 | 75 % ± 7 | 30,7 | 21,9 | 332 s |

### Régler seulement les poids de Normal

Conquête en solitaire, 80 parties par réglage.

| Réglage changé | Gloire | Parties avec une cité prise |
|---|---|---|
| Aucun | 38,8 | 0 % |
| `city_reward` 20 | 39,2 | 5 % |
| `city_reward` 40 | 38,7 | 10 % |
| `city_reward` 80 | 37,0 | 5 % |
| `city_reward` 40, `exploration` 4 | 33,4 | 11 % |
| `city_reward` 40, `units` 5 | 36,4 | 1 % |
| `city_reward` 40, `recruitment` 2 | 23,7 | 0 % |

Aucune partie n'est gagnée, quel que soit le réglage.

### Lecture

- **Le choix entre stratégies est ce qui marche.** Donner plus de calcul à Normal, ou chercher entre ses seules suites jusqu'à la fin du tour, ne le
  dépasse pas en solitaire. L'essai qui réussit change deux choses à la fois, les stratégies et l'horizon de trois tours : leur part respective est à
  mesurer pendant le réglage.
- **En duel, l'objectif de 65 % contre Normal est à portée.** Les deux recherches donnent un résultat voisin ; la plus simple coûte presque quatre
  fois moins.
- **Les victoires en solo et en coopération ne le sont pas.** Il faut deux cités, et la recherche ne propose que des suites d'un tour : elle ne sait
  pas qu'un héros doit se renforcer, puis assaillir la même cité plusieurs tours de suite (un défenseur vaincu le reste).
- **Attente.** Une recherche entre stratégies coûte en moyenne 11 s de calcul par tour en solitaire, 17 s en duel, et 67 s dans le pire coup. Répartie
  sur quatre cœurs, la moyenne passe à 3 à 5 s (estimation), mais les pires tours dépassent 5 s : le budget par tour (D2) doit les couper.
- **Non mesuré** : Difficile contre Facile, la coopération, l'écart entre Difficile et Expert, et l'arbre de la recherche académique (codé dans la
  maquette, `tree_search`).

## Règles

Aucune règle ne change. Les nouveaux niveaux choisissent parmi les actions légales (ADR 0002) et ne voient que leur vue, le simulateur scellé et des
états tirés (ADR 0011).

## Modèle

- **Niveaux** : `AiLevel::Hard` (Difficile) et `AiLevel::Expert` (Expert). Ordre du menu : Facile, Normal, Difficile, Expert, Hasard ; Normal reste
  sélectionné quand un siège passe à l'ordinateur (spec #201, D3).
- **`simulate`** engage les combats forcés comme la boucle de partie (`with_forced_engagement`), ce qu'elle ne fait pas aujourd'hui (spec #302, Hors
  périmètre).

La suite décrit la méthode retenue (D1), celle de la maquette (`SearchPlayer`), à reprendre après les tests.

- **Quand chercher** : une fois par segment de tour, c'est-à-dire entre deux frontières. Les règles de Normal (`heuristic::rules`) passent d'abord, et
  une décision réglée par elles ne se cherche pas.
- **Suites comparées** : pour chaque stratégie, la meilleure suite vers chacune de ses meilleures destinations (`plan_ends`). Celle de Normal est
  toujours parmi elles.
- **Simulation** : la suite est jouée dans un état tiré, puis la politique joue tous les joueurs, chacun avec sa propre vue, jusqu'à la fin de
  l'horizon. Les suites sont comparées sur les mêmes états tirés, et la moitié la moins bonne est écartée à chaque passe.
- **Valeur** : la note de fin du tour de Normal pour le joueur qui choisit, la même pour toutes les stratégies. En coopération aussi : la note
  collective demandée par l'issue #303 n'est à essayer que si A2 déçoit.
- **Ensuite** : les coups du segment visent la destination choisie, avec un plan revu à chaque coup, comme Normal.
- **Paramètres** : un fichier RON par niveau (`content/ai/difficile.ron`, `expert.ron`) : stratégies, nombre de suites, de simulations par décision et
  par tour, horizon, budget de la politique. **Expert** ne diffère que par ces nombres.
- **Budget** : compté en simulations, jamais en temps, pour que le choix ne dépende pas de la machine (D3). Le plafond par tour borne l'attente (D2) ;
  une fois épuisé, le joueur finit son tour comme Normal.

## Comportements attendus

C1 à C11 valent quelle que soit la méthode. C12 à C17 sont ceux de la méthode retenue (D1).

- **C1** — Menu de nouvelle partie : un siège passé à l'ordinateur propose Facile, Normal, Difficile, Expert, Hasard, Normal sélectionné
  (`ai_levels_in_new_game_menu`, réécrit).
- **C2** — L'encart d'un siège Difficile porte « Ordinateur, niveau Difficile » (`ai_seat_shows_its_level`, complété).
- **C3** — Étant donné un coup qui provoque un ennemi et ne laisse que « Engager le combat », `simulate` rend le même état que la boucle de partie
  (`simulate_engages_forced_combats`).
- **C4** — Même partie, même graine : mêmes coups avec un seul fil de calcul ou quatre (`choice_does_not_depend_on_threads`).
- **C5** — Une partie sauvegardée puis rechargée deux fois donne deux fois la même suite (`reloaded_search_game_is_reproducible`) — spec #200, C6.
- **C6** — Aucune fuite : deux états identiques sauf l'ordre de la pioche, les tuiles et les jetons cachés donnent la même suite de coups pour un tour
  entier (`search_ignores_hidden_information`, modèle : spec #201, C23).
- **C7** — Une décision réglée par une règle, ou à un seul choix, ne lance aucune simulation (`forced_decisions_are_not_searched`).
- **C8** — Un retour en arrière ou la fermeture de la partie pendant une longue réflexion l'interrompt en moins de 100 ms. Aujourd'hui, `Threaded`
  attend la fin du calcul en cours, ce qui figerait l'écran plusieurs secondes (`long_thinking_is_interrupted`). À l'écran, seule la fermeture
  (retour au menu, chargement) peut l'interrompre : « Revenir en arrière » est grisé quand l'ordinateur décide (spec #200, C23).
- **C9** — Un siège Difficile, budget minimal, finit une partie de chaque scénario à chaque nombre de joueurs, sans anomalie
  (`hard_plays_every_scenario`).
- **C10** — Une sauvegarde garde les niveaux Difficile et Expert ; une sauvegarde de la v0.6.0 se charge sans changement (`hard_seat_survives_save`).
- **C11** — L'arène accepte `hard` et `expert` dans `--seats` et `--level` (`arena_knows_the_new_levels`).
- **C12** — Une suite nettement meilleure dans tous les états tirés est choisie, même si le planificateur la classait après celle de Normal
  (`clearly_better_line_wins`).
- **C13** — Un gain inférieur à une erreur type laisse la suite de Normal (`unclear_gain_keeps_the_normal_line`).
- **C14** — Entre deux frontières, seul le premier coup lance des simulations ; les suivants mènent à la destination choisie
  (`one_search_per_segment`).
- **C15** — Le plafond de simulations d'un tour épuisé, le joueur joue les coups de Normal jusqu'à la fin du tour
  (`spent_budget_plays_like_normal`).
- **C16** — Dans une simulation, chaque joueur, adversaire compris, ne choisit que d'après sa propre vue de l'état tiré
  (`policy_plays_from_each_players_view`).
- **C17** — À l'écran, une recherche prend la moitié des cœurs de la machine, un au moins et quatre au plus ; dans l'arène, un seul
  (`search_uses_half_the_cores`).

### Critères mesurés

Sur des graines jamais vues pendant le réglage.

- **A1** — Duels : Difficile contre Normal, puis Expert contre Difficile, Conquête éclair à deux, 200 parties, sièges alternés : au moins 65 %.
- **A2** — Conquête en solitaire et Coopération éclair à deux, 100 parties : parties où une cité est prise, puis victoires. Mesuré sans seuil (D4,
  issue #358).
- **A3** — Conquête en solitaire, Gloire moyenne au moins égale à celle de Normal, 100 parties : une force gagnée en duel ne se paie pas ailleurs.
- **A4** — Difficile contre Facile, Conquête éclair, 100 parties : au moins autant de victoires que Normal contre Facile.
- **A5** — Attente d'un tour complet de l'ordinateur, sur 4 cœurs, 99e centile : 5 s pour Difficile, 15 s pour Expert (D2).

### Résultats

Mesures du 2026-12-25, graines 7000 et suivantes, jamais vues pendant le réglage ; ± : erreur de la moyenne. Réglages essayés :
`docs/specs/plans/issue-303-difficile-expert.md`.

| Critère | Résultat | Cible | |
|---|---|---|---|
| A1, Difficile contre Normal | 62 % ± 3 | 65 % | manqué |
| A1, Expert contre Difficile | 58 % ± 3 | 65 % | manqué |
| A2, solitaire : une cité prise / victoires | Normal 1 %, Difficile 4 %, Expert 2 % / 0 | sans seuil | #358 |
| A2, coopération : une cité prise / victoires | Normal 0 %, Difficile 2 %, Expert 0 % / 0 | sans seuil | #358 |
| A3, Gloire en solitaire | Normal 38,9 ± 1,3, Difficile 41,4 ± 1,2, Expert 42,9 ± 1,3 | au moins Normal | atteint |
| A4, contre Facile | Difficile 83 % ± 4, Normal 65 % ± 5 | au moins Normal | atteint |
| A5, duel, 99e centile | Difficile 2,6 s, Expert 14,8 s | 5 s, 15 s | atteint |
| A5, solitaire, 99e centile | Difficile 5,3 s, Expert 9,6 s | 5 s, 15 s | manqué de peu pour Difficile |
| A5, coopération, 99e centile | Difficile 9,8 s, Expert 25 s | 5 s, 15 s | manqué |

- A1 : 200 parties par série ; A2 à A4 : 100. Expert, en A2 et A3, est mesuré avec une marge nulle au lieu d'une erreur type (`margin`, C13) ; en duel contre
  Difficile, les deux marges donnent le même résultat (57 % et 58 %).
- Ces mesures précèdent trois corrections de la relecture, qui changent quelques coups : l'annonce de la fin de la manche compte comme un tour de
  l'horizon (MKUE p. 6, 3), un tirage unique ne donne jamais de gain clair (C13), et Normal reprend la main une fois la destination atteinte.
  La prochaine mesure (D6) les prend en compte.
- A5 : deux fils de calcul. Expert, en solitaire et en coopération, n'est mesuré que sur deux parties chacun.
- La part de l'horizon et celle des stratégies : avec un horizon d'un tour, la recherche marque moins que Normal en solitaire (35,1 de Gloire).
- Plus de calcul n'aide presque plus : tous les réglages essayés gagnent entre 62 % et 75 % des duels contre Normal, à ± 7 points.

### Tests existants modifiés

- `ai_levels_in_new_game_menu` et `seat_choice_per_line` (`crates/arcanum-ui/tests/sieges_ia.rs`) : la liste passe de trois à cinq niveaux.
- `tests/format/sauvegarde.yaml` (arcanum-persistance) : `AiLevel` gagne deux variantes, changement compatible.

## Cas limites et refus

- **L1** — Machine à un seul cœur : même choix, plus lentement (C4).
- **L2** — Un coup d'une suite devient illégal dans un état tiré : la simulation reprend un plan depuis cet état.
- **L3** — `--params` de l'arène attend, pour un siège `hard` ou `expert`, un fichier de `SearchParams` (issue #371), et pour `easy` ou `normal` un
  fichier d'`AiParams` ; un siège `random` n'en a pas.

## Interactions avec l'existant

| Point | Question | Cas |
|---|---|---|
| Nombre de joueurs | Solo, duel et coopération, chacun avec son but | A1 à A3, C9 |
| Retour en arrière | Interrompt la réflexion en cours dans le moteur ; grisé à l'écran pendant qu'elle dure | C8 |
| Sauvegarde | Deux variantes ajoutées, sans migration | C10 |
| Temps de calcul | L'arène joue une partie par cœur : un seul fil par décision | C4, A5 |

Non concernés : tutoriel et explications.

## Information cachée

La vue ne gagne aucun champ. C6 couvre tout le caché à la fois.

## Libellés (i18n)

| Clé | fr | en |
|---|---|---|
| `ai.level.hard` | Difficile | Hard |
| `ai.level.expert` | Expert | Expert |

Clé réutilisée : `player.ai`, « Ordinateur, niveau {level} » / « Computer, {level} level », soit « Ordinateur, niveau Expert » / « Computer, Expert
level ».

## Interface

- **Niveaux du menu** : deux lignes de plus dans la liste (C1, `AiLevel::ALL`, `ai.level.*`).
- **Encart** : le niveau du siège (C2, `PlayerView::seats`, `player.ai`).
- **Réflexion** : « {name} réfléchit… » (`ai.thinking`) existe déjà et suffit pour une attente de quelques secondes (vérification à l'œil).
- **Partie préparée** : `ordinateur-difficile`, comme `ordinateur-normal` avec un siège Difficile : durée du tour, écran fluide pendant la réflexion,
  retour au menu pendant qu'il réfléchit, « Revenir en arrière » grisé (C8).

## Hors périmètre

- Réglage fin par auto-jeu et classement Elo : #304. L'arbre (`tree_search` de la maquette) peut y être comparé à budget égal.
- Apprendre à l'ordinateur à préparer un assaut de cité sur plusieurs tours : issue #358 (D4).
- Apprentissage (imitation, renforcement, réseau) : écarté par Mathieu le 2026-12-17.

## Questions ouvertes

Aucune.

## Décisions

- **D1** (Mathieu, 2026-12-25) — Méthode : Difficile et Expert cherchent entre plusieurs stratégies, avec le même code et un budget plus grand pour
  Expert. L'écart entre les deux reste à prouver (A1) : si le budget ne suffit pas à le faire, la spec revient devant Mathieu. Cas : C12 à C16.
- **D2** (Mathieu, 2026-12-25) — Attente : au plus 5 s par tour pour Difficile et 15 s pour Expert, par ordinateur qui joue, sur une machine à quatre
  cœurs. Cas : C15, A5.
- **D3** (Mathieu, 2026-12-25) — Reproductibilité : « même sauvegarde, mêmes coups », donc un budget en simulations et non en secondes. Une machine
  deux fois plus lente attend deux fois plus. Cas : C4, C5.
- **D4** (Mathieu, 2026-12-25) — Cités : les objectifs de 50 % et 75 % de victoires en solo et en coopération sont portés par l'issue #358, dans la
  v0.7.0, juste après cette spec. Ici, A2 mesure les cités et les victoires sans seuil.
- **D5** (Mathieu, 2026-12-25) — Cœurs : la moitié des cœurs de la machine, quatre au plus. Cas : C4, C17.
- **D6** (Mathieu, 2026-12-25) — Force : l'écart entre Difficile et Normal est encore trop faible. Les deux niveaux restent, A1 est mesuré à nouveau
  après l'issue #358 ; si l'écart ne suffit toujours pas, des améliorations sont à chercher.
- **D7** (Mathieu, 2026-12-25) — Attente : le dépassement mesuré en solitaire et en coopération (A5) est accepté.
