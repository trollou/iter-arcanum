# #201 — Joueur IA heuristique (niveaux Facile et Normal)

- Statut : validée (Mathieu, 2026-12-19) ; avenant 1 validé (Mathieu, 2026-12-19) ; avenant 2 validé (Mathieu, 2026-12-22) ;
  avenant 3 validé (Mathieu, 2026-12-23)
- Issue : #201 (Epic #199, milestone v0.6.0)
- Dépend de : spec #200 (trait `Player`, sièges, `ai_player`, `Threaded`), #299 (arène), #300 (choix regroupés),
  #313 (tour de l'ordinateur lisible), 024 (retour en arrière, `Event::blocks_undo`), 060 (tactiques), 063 et 064
  (décomptes), #191, #193, #194, #197, #198 (scénarios à plusieurs, combat entre joueurs, assaut coopératif)
- Livret : MKUE p. 5 (*Reverting* 1 et 2), p. 4 (3, tactiques), p. 9, 10 et 24 (combat, avenant 2), p. 13 (*Player
  versus Player Combat*, issue 1 ; *Cooperative City Assault*), p. 18 à 20 (objectifs et fins des scénarios)
- Crates touchées : arcanum-core (simulateur, trait `Player`, vue, `AiLevel`), arcanum-players (module `heuristic`,
  paramètres RON, arène), arcanum-persistance (empreinte du format), arcanum-ui (niveaux du menu, libellés)
- ADR : [0011 — Simulation par les joueurs automatiques](../decisions/0011-simulation-par-les-joueurs.md) (proposée
  avec cette spec)

## Objectif

L'ordinateur gagne deux niveaux, **Facile** et **Normal**, joués par un joueur heuristique qui joue tous les scénarios
existants à n'importe quel siège : Première reconnaissance et Conquête en solitaire, Conquêtes éclair et totale (combat
entre joueurs compris), Coopérations éclair et totale (assaut coopératif compris : proposer, accepter, renoncer). Il juge
une situation par une **note** lue dans sa vue, et choisit son coup en **essayant ses suites de coups** jusqu'à la fin du
tour ou jusqu'au premier point de non-retour, comme un joueur qui joue son tour puis revient en arrière (MKUE p. 5,
*Reverting* 1). Ses réglages sont des données (`facile.ron`, `normal.ron`), remplaçables dans l'arène. Normal bat Facile,
qui bat le hasard, mesuré dans l'arène.

## Règles

Le joueur heuristique ne change aucune règle : il choisit parmi les actions légales que le moteur lui donne (ADR 0002),
en passant par les choix regroupés (spec #300).

- **Essayer puis revenir** (MKUE p. 5, *Reverting* 1 : « It is faster to play out your turn and change your mind than to
  attempt to plan everything in your head ») : un joueur peut jouer des coups puis les reprendre. Le joueur heuristique
  fait de même dans un **simulateur** : il joue des suites de coups sur une copie de la partie, sans rien journaliser, et
  ne garde que le premier coup de la meilleure.
- **Points de non-retour** (MKUE p. 5, *Reverting* 2 : tuile, jeton ou carte révélés, dé lancé, autre joueur qui réagit) :
  la simulation s'arrête **avant** tout événement qui bloque le retour en arrière (`Event::blocks_undo`, spec 024), fin
  du tour comprise (pioche). Le joueur ne voit jamais ce qu'il révélerait : c'est ce qui l'empêche de tricher, sans
  déterminisation (Epic #199 : déterminisation en v0.7.0, #302). Un coup qui atteint un point de non-retour reçoit une
  **valeur espérée** (voir Modèle).
- **Combat entre joueurs** (MKUE p. 12 et 13) : chaque coup qui fait réagir l'autre joueur est un point de non-retour
  (*Reverting* 2) ; le duel se joue donc coup par coup. Gloire de l'issue : MKUE p. 13, *Outcome* 1.a à 1.c (gagne
  seulement un joueur de niveau inférieur, ou de même niveau et de moindre Gloire) ; la valeur d'une attaque la reprend.
- **Objectifs** : Première reconnaissance (MKUE p. 18 : 1 Gloire par tuile révélée, fin quand une cité est révélée, cités
  ni conquises ni entrées) ; Conquête en solitaire (MKUE p. 19, spec 064) ; Conquêtes éclair et totale (MKUE p. 19,
  spec #193) ; Coopérations (MKUE p. 20, spec #198). La note en tient compte par le décompte provisoire et la distance
  aux cités (voir Modèle).
- **Tactiques** (MKUE p. 4, 3 ; texte : `cartes/tactiques.md`, spec 060) : choix et effets de tactique ont chacun une
  règle de décision (voir Décisions réglées par une règle), parce que la plupart révèlent ou tirent au hasard.

## Modèle

Termes du glossaire utilisés : siège, ordinateur, niveau de l'ordinateur, joueur aléatoire, arène, choix regroupé,
regroupement des actions, règle de défausse, point de non-retour, revenir en arrière, vue joueur, action légale, tactique,
Gloire, niveau, réputation, unité, cristal, Blessure, cité, combat entre joueurs, assaut coopératif.

**Nouveaux termes** (ajoutés au glossaire par cette PR, section joueurs automatiques) :

| Livret | Français | Code |
|---|---|---|
| — | Niveaux de l'ordinateur Facile et Normal | `AiLevel::Easy`, `AiLevel::Normal` |
| — | Joueur heuristique : l'ordinateur des niveaux Facile et Normal | `arcanum_players::heuristic::HeuristicPlayer` |
| — | Simulateur : copie scellée de la partie où un joueur automatique essaie ses coups jusqu'au premier point de non-retour | `arcanum_core::Simulator`, `SimNode` |
| — | Frontière : point de non-retour atteint par une simulation, avec ses raisons (fin du tour, tuile, ennemis, cartes, hasard, autre joueur) | `SimStep::Frontier`, `FrontierReason` |
| — | Note de situation : valeur d'une vue pour le joueur heuristique | `heuristic::note` |
| — | Planificateur : recherche en faisceau des suites de coups du tour | `heuristic::plan` |
| — | Paramètres du joueur heuristique (fichier RON par niveau) | `AiParams`, `content/ai/facile.ron`, `normal.ron` |

### Simulateur (arcanum-core, ADR 0011)

- **`Simulator`** : la racine d'une simulation, créée par `GameRunner` pour la décision en cours d'un joueur, avec une
  **copie** de l'état. Ses champs sont privés : rien ne donne accès à l'état. Il n'offre que des `SimNode`.
- **`SimNode`** (clonable) : un état simulé vu par **un seul joueur**, celui de la décision. Méthodes : `view()` (sa
  `PlayerView`), `legal_actions()` (vides si la décision n'est pas à lui), `deciding()` (vrai si la décision en attente est
  la sienne), `play(&Action) -> Result<SimStep, ActionError>`.
- **`play`** fait ce que fait le runner (`decide`, puis l'engagement forcé de l'issue #117, `with_forced_engagement`,
  rendue `pub(crate)`) avec un **générateur jetable** (`GameRngs::new(0)`, jamais celui de la partie) :
  - si un événement produit bloque le retour en arrière, rien n'est appliqué et `play` rend
    `SimStep::Frontier(Vec<FrontierReason>)` ;
  - sinon les événements sont appliqués à une copie et `play` rend `SimStep::Continue(SimNode)`, que la décision suivante
    soit encore au joueur ou non (`deciding()` le dit).
- **`FrontierReason`**, une par événement bloquant, qui dit sa **sorte** sans son contenu : `TurnEnd` (l'événement ferme
  le tour, `Event::closes_turn`), `Tile` (tuile révélée), `Enemies { colors }` (jetons révélés ou tirés, par la couleur de
  leur pile, déjà publique), `Cards { count }` (cartes piochées ou tirées), `Random` (dé, mélange, tirage),
  `OtherPlayer` (combat entre joueurs : l'autre joueur réagit). Une fonction de l'événement (`Event::frontier_reason`),
  à côté de `blocks_undo`, fait la correspondance, par un `match` exhaustif sur les thèmes.
- **Trait `Player`** : deux méthodes à défaut, sans effet sur les joueurs existants :
  - `fn simulates(&self) -> bool { false }` ;
  - `fn request_with_simulator(&mut self, view, legal_actions, simulator: Simulator)`, qui appelle `request` par défaut.
  `GameRunner::advance` ne clone l'état que pour un joueur qui `simulates()` ; sinon il appelle `request` comme
  aujourd'hui. Les enveloppes transmettent les deux : `Threaded` (le simulateur part avec la demande dans le fil, il est
  `Send`), `Timed` de l'arène, `GatedAi` de l'écran (`crates/arcanum-ui/src/session/ai.rs`).
- La fonction `simulate` existante (pour le MCTS, ADR 0002) ne change pas.

### Vue (arcanum-core)

Deux champs ajoutés à `PlayerView`, publics pour le joueur lui-même (déductibles de ce qu'il a vu) :

- `deck_cards: Vec<CardId>` : les cartes de sa pioche, **triées** (jamais leur ordre). Le joueur connaît sa pioche par
  différence (cartes possédées moins main, défausse et zone de jeu) ; sans ce champ, la note ignorerait les Blessures et
  les bonnes cartes de la pioche.
- `provisional_score: FinalScore` : son décompte si la partie finissait maintenant (`final_score(state, player)`, sans
  les titres qui comparent les joueurs) : Gloire, Hauts Faits, points de conquête ou de cités selon le scénario.

### Joueur heuristique (arcanum-players, module `heuristic`)

**Fonctionnement simplifié** (pseudo-algorithme ; le détail suit : note, planificateur, valeur espérée, règles) :

```
à chaque décision (vue, actions légales, simulateur) :
    choix ← choix regroupés des actions légales                        # spec #300
    si un seul choix : le jouer
    si une règle couvre cette décision (tactique, assaut, défense…) :
        jouer l'action de la règle                                     # table « Décisions réglées par une règle »
    faisceau ← [racine du simulateur]
    meilleure[c] ← −∞ pour chaque choix c de la racine
    tant que le faisceau n'est pas vide, l'horizon pas atteint, le budget de coups pas épuisé :
        candidats ← []
        pour chaque nœud du faisceau, pour chaque choix regroupé du nœud :
            résultat ← nœud.jouer(choix)                               # sur une copie, rien n'est journalisé
            c ← premier coup de la suite qui mène là
            si résultat = frontière(raisons) :                         # le coup révélerait ou tirerait au hasard
                valeur ← note(vue du nœud, ou note de fin du tour si la frontière ferme le tour)
                         + valeur espérée des raisons + gain connu du coup
                meilleure[c] ← max(meilleure[c], valeur)               # feuille
            sinon si la décision suivante n'est plus la mienne :
                meilleure[c] ← max(meilleure[c], note(vue suivante))   # feuille
            sinon :
                ajouter (nœud suivant, note(vue suivante), c) à candidats
        faisceau ← les beam_width meilleurs candidats
    les nœuds restants du faisceau deviennent des feuilles, à leur note
    jouer le choix c qui maximise meilleure[c] + bruit uniforme [0, noise)   # à égalité, le premier
```

Facile : tout le tour, faisceau de 4, 1 000 coups simulés, bruit (D13 ; horizon 1 au départ). Normal : tout le tour,
faisceau de 8, 4 000 coups, sans bruit. Le joueur ne garde rien d'une décision à l'autre : il refait ce calcul à chaque décision.


- **`HeuristicPlayer::new(seed, params: AiParams)`** ; `ai_player` le construit pour `AiLevel::Easy` et
  `AiLevel::Normal`, avec les paramètres embarqués du niveau et la graine mêlée au point de reprise (spec #200, C5, C6).
  `simulates()` est vrai. Il ne garde rien d'une décision à l'autre, sauf son générateur : une sauvegarde rechargée
  rejoue la même suite (même version du jeu).
- Il ne lit que sa vue et les `SimNode` (le module ne nomme jamais `GameState`, C26). Appelé sans simulateur
  (`request` seul), il joue le premier choix regroupé.
- **Note de situation** `note(view, &NoteParams) -> f64`, somme pondérée de termes lus dans la vue :

  | Terme | Lecture dans la vue | Sens |
  |---|---|---|
  | `score` | `provisional_score.total()` | acquis : Gloire, Hauts Faits (cristaux, Blessures, cartes, unités, Boucliers), conquête, cités |
  | `level_progress` | `fame / next_level_fame` (0 au niveau 10), `pending_level` | approche du niveau suivant |
  | `skill` | `skills` (valeur par compétence, défaut commun) | compétences gagnées |
  | `cards` | main, `deck_cards`, défausse, zone de jeu : valeur de chaque carte non-Blessure (par catégorie : action de base, action avancée, sort, artefact ; surcharges par carte) | qualité du deck |
  | `wound_in_hand` | Blessures de `hand` | main encombrée (en plus du Haut Fait) |
  | `units` | `units` : somme des niveaux, une unité blessée comptée avec un facteur | armée |
  | `crystals` | `inventory.total()` | mana en réserve |
  | `reputation` | `reputation` | interactions |
  | `round_reserve` | cartes non-Blessure de la main et de `deck_cards` | cartes encore jouables cette manche (jouer une carte pour rien la gaspille) |
  | `cities` | `cities` non conquises (par soi, ou par l'équipe en coopération), si le scénario permet la conquête : `prêt × proximité` d'une case voisine de la cité, prêt = `min(1, (niveau + niveaux des unités) / niveau de la cité)` | préparer un assaut (myopie) |
  | `exploration` | `tile_deck` non vide : `proximité` de la plus proche case d'où explorer un emplacement libre (voisine d'une de ses cases) | explorer (Première reconnaissance, cités à trouver) |
| proximité | `max(0, 1 − coût / reach)`, coût = points de déplacement du trajet le moins cher (`routes_avoiding` : ni ennemi errant, ni site fortifié traversé ; fil 3) | une pente constante par point de déplacement |
  | `urgency` | `round` et le nombre de manches du scénario | multiplie `cities` et `exploration` par `1 + urgency × manche / manches` |
  | `opponents` | `opponents` (scénarios compétitifs) : la plus haute Gloire adverse, en négatif | rester devant |
  | `team` | `opponents` (coopérations) : Gloire des coéquipiers | note de l'équipe |
  | `duel_opportunity` | `opponents` à au plus 2 cases, scénario avec combat entre joueurs : Gloire de l'issue (MKUE p. 13, 1.a à 1.c) × `max(0, 1 − taille de main / main de référence)` / `(1 + distance)` | attaquer un héros proche qui a peu de cartes |
  | `turn` | `move_points`, `influence_points`, `mana_tokens`, `healing_points`, attaque et parade accumulées de `combat` et `duel` | ressources du tour : départagent les suites en cours, **comptées 0 à la fin du tour** |
| `expected_wound` | Blessures à venir du combat engagé, dans l'issue de la suite (avenant 3 ; `damage_previews` avant) | en cours de combat, **comptées 0 à la fin du tour** |

- **Note de fin du tour** : la note sans le terme `turn` (les points du tour disparaissent, MKUE p. 11, *End of the
  Turn*).
- **Planificateur** `plan(root: &SimNode, params, rng) -> usize` (l'indice légal joué) :
  1. Les choix regroupés de la racine (`group_actions`). Un seul choix : joué sans recherche.
  2. **Faisceau** : chaque niveau développe les nœuds du faisceau, chaque choix regroupé de chacun par `play` :
     - `Continue(n)` avec `n.deciding()` : candidat pour le niveau suivant, de valeur `note(n.view())` ;
     - `Continue(n)` sans la décision (autre joueur, partie finie) : **feuille**, `note(n.view())` ;
     - `Frontier(raisons)` : **feuille**, valeur espérée (ci-dessous).
     Les `beam_width` meilleurs candidats forment le niveau suivant (à égalité, l'ordre de développement) ; les
     candidats écartés deviennent des feuilles, à leur note de fin du tour, sauf en combat ou juste avant (la note n'y
     voit les Blessures qu'à l'assignation des dégâts ; fil 3).
  3. **Arrêt** : à l'horizon (`horizon` niveaux ; aucun = jusqu'à ce que toutes les suites atteignent une feuille), ou
     quand `max_nodes` coups ont été joués : les nœuds du faisceau restants deviennent des feuilles, à leur note (à
     leur note de fin du tour quand le budget est épuisé : fil 3, des déplacements gratuits faisaient marcher en rond).
  4. La valeur d'un choix de la racine est celle de sa meilleure feuille, plus un **bruit** uniforme dans `[0, noise)`
     tiré du générateur du joueur. Le plus grand l'emporte ; à égalité, celui dont la meilleure feuille est la moins
     profonde (fil 3 : deux Herboristes qui se redressent l'un l'autre sans fin), puis le premier choix regroupé.
- **Valeur espérée d'une frontière** : la note du nœud d'où part le coup (note de fin du tour si une raison est
  `TurnEnd`), plus pour chaque raison sa valeur (`frontier` des paramètres : `tile`, `enemies` par couleur avec une pente
  par niveau du héros, `cards` par carte, `random`, `other_player` = valeur d'une attaque entre joueurs comme
  `duel_opportunity`), plus le **gain connu** du coup : la carte, l'unité, la compétence, la tactique ou l'artefact qu'il
  nomme (valeurs des tables de cartes, d'unités, de compétences et de tactiques), ou ce qu'il coûte à coup sûr (piller
  un village : Réputation ; finir le tour en défaussant : `round_reserve` par carte non-Blessure défaussée, fil 3). Une
  frontière atteinte en plein combat vaut en plus `frontier.combat` (convocation, dé : la note ne voit pas encore les
  Blessures ; fil 3).
- **Décisions réglées par une règle** (angle mort 2 de l'issue) : celles où la frontière tombe dès le premier coup et où la
  valeur espérée ne départage rien. Les autres décisions hors tour (récompenses de niveau, coups du duel, annonce de fin
  de manche, bannières) passent par le planificateur, avec le gain connu.

  | Décision | Actions | Règle |
  |---|---|---|
  | Choix de la tactique | `ChooseTactic` | la tactique disponible de plus grande valeur (`tactics` des paramètres, par tactique) |
  | Faux départ | `RethinkDiscard` | les Blessures de la main (au plus 3), sinon rien |
  | Vol de mana | `StealDie` | le dé de la couleur la plus demandée par les cartes non-Blessure de la main ; à égalité, le premier |
  | Longue Nuit | `UseLongNight`, `DeclineLongNight` | l'utiliser si la défausse a une carte non-Blessure |
  | Appel du mana | `ManaSearch` | relancer les dés inutilisables (noir de Jour, or de Nuit), puis ceux d'une couleur qu'aucune carte de la main ne demande, au plus 2 |
  | Méditation nocturne | `MidnightMeditation` | mélanger les Blessures de la main (1 à 5) ; sans Blessure, la carte la moins utile (spec #300, D4) |
  | Préparation | `PrepareCard` | la carte de plus grande valeur (table des cartes) |
  | Provisions | `SparingPower` | poser tant que la pioche a des cartes et que la fin de manche n'est pas annoncée ; sinon prendre |
  | Retrait de tactique (coopération) | `RemoveTactic` | la tactique proposée de plus faible valeur |
  | Proposer un assaut coopératif | `ProposeCooperativeAssault` | si sa part se gagne avec la main réelle, une fois payée l'entrée dans la cité ; parts au plus près de l'égalité, puis la meilleure issue ; plus aucune proposition du tour après un refus (avenant 3) |
  | Répondre à une invitation | `AnswerCooperativeAssault` | accepter si la main a au moins `assault_min_hand` cartes non-Blessure |
  | Renoncer à l'assaut | `GiveUpCooperativeAssault` | seulement sans carte non-Blessure en main, sans vider sa main pour en avoir le droit (avenant 3, C77) |
  | Défense d'un combat entre joueurs | `AttendDuel` | défense complète si la main a au plus `full_defense_hand` cartes non-Blessure, sinon partielle |

  Une règle choisit parmi les actions légales ; si aucune ne correspond (cas non prévu), le planificateur décide.
- **Paramètres** `AiParams` (`Deserialize`, `Serialize`, `Clone`), un fichier RON par niveau,
  **`crates/arcanum-players/content/ai/facile.ron` et `normal.ron`**, embarqués à la compilation (`include_str!`, esprit
  de l'ADR 0005 ; dans arcanum-players, seule crate qui s'en sert) et validés par un test. `ron` y devient une dépendance
  (déjà dans l'espace de travail, pour arcanum-core).
  Aucun poids en constante dans le code (Mathieu, 2026-12-17). Structure :
  - `planner` : `horizon` (`Some(n)` ou `None`), `beam_width`, `combat_beam_width` (avenant 1, fil 5 : places réservées aux suites en combat), `max_nodes`, `noise` ;
  - `note` : un poids par terme du tableau (`reach`, portée de la proximité, en points de déplacement), les valeurs des cartes par catégorie et leurs surcharges (`DeedCard` →
    valeur), la valeur d'une compétence et ses surcharges, le facteur d'une unité blessée, la main de référence du duel ;
  - `frontier` : `tile`, `enemies` (`EnemyColor` → valeur de base et pente par niveau), `cards`, `random`,
    `other_player`, `combat` ;
  - `rules` : `tactics` (`Tactic` → valeur), `assault_min_hand`, `full_defense_hand`.
  Validation (`AiParamsError`, `thiserror`) : `beam_width` ≥ 1, `max_nodes` ≥ 1, `horizon` ≥ 1 s'il est donné,
  `noise` ≥ 0 et fini, tout poids fini.
- **Niveaux** (valeurs de départ, réglées au codage par l'arène sans nouvelle validation de la spec ; seuls la structure et
  les critères d'acceptation sont validés) :

  | Paramètre | Facile | Normal |
  |---|---|---|
  | `horizon` | `None` (`Some(1)`, une décision, jusqu'à D13) | `None` (tout le tour) |
  | `beam_width`, `combat_beam_width` | 4 et 16 (1 et 1 au départ) | 8 (réglé au fil 3 ; 4 au départ) et 64 |
  | `max_nodes` | 1 000 (200 au départ) | 4 000 (2 000 au départ) |
  | `noise` | 0,8 (en points de note, soit 0,8 de Gloire ; 2 au départ, 1,25 avant l'avenant 3) | 0 |
  | poids | ceux de Normal (D13 ; prudents au départ) | réglés pour la Gloire et le score |

- **`AiLevel`** gagne `Easy` et `Normal` ; `AiLevel::ALL` suit l'ordre du menu : `[Easy, Normal, Random]` (D3). L'empreinte du format des
  sauvegardes (`crates/arcanum-persistance/tests/format/sauvegarde.yaml`) gagne les deux variantes ; une sauvegarde
  d'avant (niveau Hasard) se recharge sans changement (C30).
- **Arène** : `--seats` et `--level` acceptent `easy` et `normal` (`level_name`) ; `--params <siège>=<fichier.ron>`
  (siège compté de 1, comme « Seat 1 » du résumé ; répétable, un siège au plus une fois) remplace les paramètres d'un
  siège Facile ou Normal (D6 de la spec #299). Le rapport le garde (`config.params` : une entrée par siège, chemin ou
  `null`) et la commande qui rejoue une anomalie le reprend.

### Départ et préconditions : essai de faisabilité

Essai du 2026-12-19, gardé comme **maquette** sur la branche `maquette/201-essai-faisceau` (jamais fusionnée, CLAUDE.md :
`crates/arcanum-players/tests/essai_201.rs`, trois tests `#[ignore]` : coûts, faisceau, frontières par action), profil
release, machine à 4 cœurs, angle mort 1 de l'issue (coût du clone) :
parties de Conquête en solitaire, Conquête éclair à 2 et Coopération totale à 3, graines 1 et 2, jouées par un faisceau de
largeur 4 sur une note grossière (Gloire, niveau, unités, cristaux, points du tour, Blessures en main), sans fusion des
vues égales.

| Mesure, par appel | p50 | p99 |
|---|---|---|
| Clone de `GameState` | 1,5 à 1,9 µs | 3 à 4 µs |
| `view` | 50 à 80 µs | 210 à 240 µs |
| `legal_actions` | 11 à 19 µs | 62 à 66 µs |
| `group_actions` | 1 à 2 µs | 15 à 21 µs |
| Un coup simulé (`decide`, `apply`, clone) | 21 à 43 µs | 72 à 139 µs |

| Faisceau, par décision | Coups simulés p50 / p95 / max | Temps p50 / p95 / max | Profondeur p50 / max |
|---|---|---|---|
| largeur 1 | 34 à 52 / 93 à 139 / 312 | 2,3 à 7,4 ms / 10 à 25 ms / 100 ms | 5 à 8 / 23 |
| largeur 4 | 124 à 153 / 304 à 439 / 1 002 | 7 à 22 ms / 27 à 72 ms / 241 ms | 6 à 11 / 23 |
| largeur 8 | 227 à 284 / 574 à 846 / 1 909 | 12 à 39 ms / 53 à 133 ms / 413 ms | 7 à 14 / 23 |

- **Le clone ne coûte presque rien** : le coût d'un nœud est surtout la vue (`view`, pour la note), puis les actions
  légales. Ni allègement de l'état ni réduction du faisceau ne sont nécessaires ; une vue plus légère reste possible si
  l'arène le demande (Hors périmètre).
- **Normal** (largeur 4, tout le tour) tient en 7 à 22 ms par décision en médiane et 241 ms au pire ; `max_nodes: 2000`
  borne le pire à environ 0,3 s. Une partie de Conquête en solitaire jouée par un siège Normal dure environ 0,5 s.
- **Aucun tirage sans frontière** : sur environ 120 000 coups simulés avec le générateur jetable, aucun n'a avancé le
  générateur sans produire un événement bloquant ; aucun résultat de simulation ne dépend donc du générateur (C5).
- **Frontières** au premier coup, par action (5 scénarios, 20 parties aléatoires) : `EndTurn` toujours (fin du tour) ;
  `Explore`, `AttackPlayer`, `AttendDuel`, `DeclareDuelBlock`, `PrepareCard`, `ManaSearch`, `MidnightMeditation`,
  `RethinkDiscard`, `RemoveTactic`, `AnnounceEndOfRound`, `GainAdvancedAction` toujours ; `ChooseTactic` dans 61 % des
  cas (autre joueur ou révélation) ; `PlayCard` 3 % (cartes qui piochent) ; `MoveHero` 3 % ; combat contre des ennemis
  visibles (`Challenge`, `DeclareAttack`, `DeclareBlock`, `ResolveAttack`, `EndCombat`) jamais : un combat contre des
  ennemis face visible se simule en entier.
- Coût en profil de test (debug) : environ 10 fois plus. Les tests du planificateur prennent donc des paramètres réduits
  (`max_nodes` de quelques centaines), et la série courte heuristique (C27) se limite à la Première reconnaissance seule.

### Tests existants touchés

- `crates/arcanum-ui/tests/sieges_ia.rs:881` (`assert_eq!(levels, [("Hasard", true)])`, spec #200 C26) : la liste des
  niveaux du menu devient Facile, Normal, Hasard, Normal sélectionné ; et le niveau par défaut d'un siège passé à
  l'ordinateur (`new_game.rs:143`, `level.unwrap_or(AiLevel::Random)`) devient Normal (D3) : la commande attendue du
  bouton « Ordinateur » (`sieges_ia.rs:866`, `Command::SetSeat(1, RANDOM_AI)`) devient `SeatChoice::Ai(AiLevel::Normal)`.
  Les autres tests de `sieges_ia.rs` envoient déjà `RANDOM_AI` explicitement et ne changent pas.
- `crates/arcanum-persistance/tests/format/sauvegarde.yaml` (test d'empreinte de `format.rs`) : `AiLevel` gagne `Easy`
  et `Normal` ; `PlayerView` n'entre pas dans les sauvegardes.
- `json_report_has_stable_keys` (`crates/arcanum-players/tests/arene.rs`, spec #299 C13) : `config` gagne `params`, sans
  retirer de clé ; `arena::args` (tests unitaires) : niveaux `easy`, `normal`, argument `--params`.
- Les implémentations de `Player` (26, dont les joueurs de test) ne changent pas : les deux méthodes nouvelles ont un
  défaut. Seules les enveloppes `Threaded`, `Timed` et `GatedAi` les transmettent.
- `level_name` et `AiLevel::ALL` (arène, `every_configuration`, menu) : énumèrent les nouveaux niveaux.
- Tests qui construisent une `PlayerView` à la main (`crates/arcanum-ui/tests/source.rs:52`, `sites_d_aventure.rs:837`,
  `unites.rs:491`, `boucle_et_fenetre.rs:100`, `villages_et_monasteres.rs:526`) : tous complètent par `..view(…)`, les
  deux champs nouveaux n'y changent rien.

## Actions et événements

Aucune action ni aucun événement nouveaux. Le simulateur rejoue `decide` et `apply` sans journal.

| Argument de `arena` | Effet | Refusé si… |
|---|---|---|
| `--seats`, `--level` | acceptent aussi `easy` et `normal` | niveau inconnu (message existant) |
| `--params <n>=<fichier.ron>` | paramètres du siège n (compté de 1) | n hors des sièges ; siège qui n'est ni `easy` ni `normal` ; même siège deux fois ; fichier illisible ; RON invalide ou paramètres refusés par la validation (message qui nomme le fichier et l'erreur) ; avec `--scenario all` |

## Comportements attendus

Tests dans `crates/arcanum-core/tests/simulateur.rs` (simulateur, trait, vue), `crates/arcanum-players/tests/heuristique.rs`
(joueur heuristique) et `crates/arcanum-players/tests/arene.rs` (arène), sauf mention. Les états viennent du décor
`crates/arcanum-core/tests/arene/` (bac à sable construit par événements, Arythea par défaut ; `docs/reference/bac-a-sable.md`),
déjà partagé avec arcanum-players par `#[path]`. Cartes du deck d'Arythea (`heroes.ron` : deck standard avec Polyvalence
au combat à la place d'une Rage et Attraction de mana à la place de Source de mana) : Marche (Mouvement 2), Détermination
(Attaque 2 ou Parade 2), Endurance (Mouvement 2). Ennemis : Rôdeurs (`enemies.ron`, `Prowlers` : vert, armure 3, attaque 4,
Gloire 2) sur `ORCS_2` (3, -3), Creuseurs (`Diggers` : vert, armure 3, Fortifiés, Gloire 2) sur `ORCS_1` (1, -4).

**Simulateur**

- **C1** — La racine est la demande : pour la première décision d'une partie de Conquête éclair à 2, la vue et les
  actions légales du `Simulator` passé par le runner sont celles passées à `request_with_simulator`
  (`simulator_root_matches_request`).
- **C2** — Un coup simulé est le coup joué : depuis le village (`VILLAGE` (2, -3)), Marche n° 1 en main, jouer Marche de
  base puis se déplacer sur la plaine voisine (`PLAIN_W` (2, -2)) dans le simulateur donne les mêmes vues et actions
  légales que les mêmes coups joués par le runner ; le runner, lui, n'a pas bougé (`simulated_steps_match_runner`).
- **C3** — Frontières : depuis le village, Marche jouée, `Explore` vers l'emplacement A + B (exploration de
  `tests/cites.rs`) rend `Frontier([Tile])` ; `EndTurn` rend une frontière qui contient `TurnEnd` ; aucun nœud n'est
  rendu au-delà (`simulator_stops_at_point_of_no_return`) — MKUE p. 5, *Reverting* 2.
- **C4** — Raisons sans contenu : l'assaut de la forteresse du décor (`KEEP` (7, -5)), de nuit, défenseur face cachée,
  rend `Frontier([Enemies { colors: [Gris] }])` ; la raison ne nomme jamais le jeton (`frontier_reasons_hide_content`) ;
  chaque événement pour lequel `blocks_undo` est vrai a une raison (`every_blocking_event_has_reason`, test sur une
  liste d'événements de chaque thème).
- **C5** — Aucun tirage sans frontière : sur toutes les décisions de la série courte de l'arène (spec #299 C12), chaque
  choix regroupé joué dans le simulateur qui rend `Continue` laisse le générateur jetable à sa position de départ
  (`simulation_never_draws_without_frontier`, dans `arene.rs`).
- **C6** — Le combat contre un ennemi visible se simule en entier : défier les Rôdeurs depuis la plaine (`HILL` (3, -2),
  voisine de `ORCS_2`), puis `StartCombat`, `NextCombatPhase`… jusqu'à `EndCombat` : chaque coup rend `Continue`
  (`visible_combat_is_fully_simulated`).

**Trait `Player` et runner**

- **C7** — Le runner ne clone l'état que pour un joueur qui simule : un joueur de test qui compte ses appels reçoit
  `request_with_simulator` s'il `simulates()`, `request` sinon ; le joueur aléatoire et les joueurs de test existants
  reçoivent `request` (`only_simulating_players_get_simulator`).
- **C8** — Les enveloppes transmettent : `Threaded` autour d'un joueur qui simule répond `simulates()` vrai et son joueur
  reçoit le simulateur dans son fil ; de même pour `Timed` (arène) et `GatedAi` (écran, test dans
  `crates/arcanum-ui/tests/sieges_ia.rs`) (`wrappers_forward_simulator`).

**Vue**

- **C9** — `deck_cards` : dans l'arène construite avec la main `[Marche n° 1, Détermination n° 1]`, la vue donne les 14
  autres cartes du deck d'Arythea, triées ; après la pioche de fin de tour, les cartes piochées en sont retirées ; deux
  états qui ne diffèrent que par l'ordre de la pioche ont la même vue (`view_lists_deck_cards_sorted`).
- **C10** — `provisional_score` : sans partie finie, égal à `final_score(state, player)` ; une Blessure ajoutée à la
  défausse baisse son total du Haut Fait des Blessures (spec 063) (`view_has_provisional_score`).

**Paramètres et niveaux**

- **C11** — `facile.ron` et `normal.ron` embarqués se lisent et passent la validation ; tous deux ont
  `horizon: None` et `beam_width` ≥ 2 ; Facile a un bruit positif et moins de coups simulés, Normal aucun bruit (D13 ;
  `embedded_params_are_valid`).
- **C12** — Paramètres refusés : `beam_width: 0`, `max_nodes: 0`, `horizon: Some(0)`, `noise: -1.0`, un poids `NaN`
  donnent chacun son `AiParamsError` ; un RON mal formé, une erreur de lecture (`invalid_params_are_refused`).
- **C13** — `ai_player` rend un joueur qui simule pour `Easy` et `Normal`, et pas pour `Random` ; même siège, même
  point de reprise : mêmes coups sur une partie de Première reconnaissance seule ; une partie rechargée à mi-chemin
  (`GameRunner::resume`, point de reprise = taille du journal) rejoue la même suite que la partie d'origine
  (`heuristic_player_is_deterministic`, `reload_replays_same_moves`) — spec #200 C5, C6.

**Note de situation** (vues de parties réelles, dont le test change un champ : la note ne lit que la vue)

- **C14** — Sens des termes, chacun toutes choses égales : plus de Gloire (`provisional_score` et `fame`), un cristal de
  plus, une unité de plus, une compétence de plus, une action avancée de plus dans `deck_cards`, une meilleure réputation,
  plus de cartes dans la réserve de la manche montent la note ; une Blessure de plus en main la baisse ; en Conquête en
  solitaire, une figurine plus proche d'une cité non conquise la monte, et la même distance compte plus à la manche 5
  qu'à la manche 1 (`note_terms_have_their_sign`).
- **C15** — Ressources du tour : 3 points de Mouvement montent la note, mais pas la note de fin du tour
  (`turn_resources_vanish_at_turn_end`) — MKUE p. 11, *End of the Turn*.
- **C16** — Autres joueurs : en Conquête éclair, la plus haute Gloire adverse baisse la note ; en Coopération totale, la
  Gloire d'un coéquipier la monte ; en Coopération, une cité conquise par un coéquipier ne compte plus dans `cities`
  (`note_reads_opponents_and_team`).
- **C17** — Occasion d'attaque : en Conquête éclair (combat entre joueurs permis), un adversaire de niveau supérieur sur la
  case voisine avec 1 carte en main monte la note plus que le même adversaire avec 5 cartes ; un adversaire de même
  niveau et de moindre Gloire ne la monte pas (aucune Gloire à gagner, MKUE p. 13, 1.c)
  (`duel_opportunity_follows_outcome_fame`).

**Planificateur**

- **C18** — Horizon : combat engagé contre les Rôdeurs, passé en phase d'attaque par l'événement (`skip_to_attack_phase`),
  main `[Détermination n° 1, Marche n° 1, Marche n° 2]`, paramètres de test : poids `score` 1 et `round_reserve` 0,05,
  tous les autres à 0, aucun bruit. Normal (tout le tour, largeur 4) joue Détermination (Attaque 2) en première
  carte, puis une seule Marche de côté (Attaque 1), attaque résolue : Rôdeurs vaincus, +2 Gloire (fil 2 : le moteur
  déclare l'attaque avant ses cartes, spec 031 ; le test vérifie donc la suite jouée, pas le premier coup). Un joueur d'horizon 1 et de faisceau 1 (Facile jusqu'à D13), qui ne voit à une décision que la réserve baisser, ne joue ni Détermination ni une Marche
  (`normal_sees_whole_combat_easy_does_not`) — MKUE p. 9 (attaque contre l'armure).
- **C19** — Frontière et valeur espérée : depuis le village, Marche jouée, paramètres de test à 0 sauf `frontier.tile` :
  avec `frontier.tile` = 5, le planificateur choisit `Explore` ; avec −5, il ne l'explore pas
  (`frontier_value_decides_exploration`).
- **C20** — Gain connu : à un niveau pair, le choix entre deux actions avancées de l'offre (cartes réelles de
  `advanced_actions.ron` choisies au codage) suit les valeurs de `note.cards` (surcharges) quand l'une passe devant
  l'autre (`known_gain_ranks_rewards`).
- **C21** — Budget : avec `max_nodes: 10`, le planificateur ne joue pas plus de 10 coups simulés (compteur de nœuds du
  planificateur) et rend l'indice d'une action légale (`planner_respects_node_budget`).
- **C22** — Bruit : Facile, sur 50 graines, ne joue pas toujours le même choix quand deux choix ont des notes à moins
  de `noise` l'un de l'autre ; avec `noise: 0`, toujours le même (le premier à égalité) (`easy_noise_varies_choice`).
- **C23** — Sans triche : deux états jumeaux, même journal sauf l'ordre des cartes encore dans la pioche du joueur et
  l'ordre des tuiles de la pioche de tuiles (événements de mélange réécrits), donnent à Normal la même suite de coups pour
  un tour entier, coup après coup (`heuristic_ignores_hidden_information`).

**Décisions réglées par une règle** (`heuristique.rs`, une décision par cas, actions prises de `legal_actions`)

- **C24** — Tactiques : au choix de Jour, la tactique disponible de plus grande valeur dans `rules.tactics` est prise ;
  Faux départ défausse les deux Blessures de `[Blessure, Blessure, Marche n° 1, Détermination n° 1]` et rien d'autre ; Préparation
  prend la carte de plus grande valeur ; Appel du mana (tactique de Nuit) relance le dé or (fil 2 : « noir de Jour » ne se présente pas) ; Longue Nuit est utilisée quand la
  défausse a une Marche, refusée quand elle n'a que des Blessures (`tactic_rules`) — spec 060, `cartes/tactiques.md`.
- **C25** — Assaut coopératif (spec #197) : invité avec 4 cartes non-Blessure, Normal accepte ; avec 1, refuse ; il ne
  renonce pas avec une carte non-Blessure ; il propose l'assaut d'une cité de niveau 5 quand sa force seule est 3 et que
  celle d'un invité voisin la porte à 5, pas quand sa force seule suffit (`cooperative_assault_rules`) — MKUE p. 13.
- **C26** — Le module `heuristic` ne lit jamais l'état : aucun de ses fichiers sources ne nomme `GameState`
  (`heuristic_never_names_game_state`, lecture des sources par le test).

**Parties et arène**

- **C27** — Série courte heuristique (test ordinaire) : Facile puis Normal en Première reconnaissance seule, 1 partie
  chacun, graine 1, paramètres embarqués : partie finie, aucune anomalie, en moins de 30 s en profil de test sur la CI
  (`heuristic_short_series_has_no_anomaly`).
- **C28** — Tous les scénarios à tous les sièges : un siège Normal parmi des sièges aléatoires, à chaque place, dans
  chaque configuration de la série courte de la spec #299 (C12), paramètres embarqués : aucune anomalie
  (`heuristic_plays_every_seat_of_every_scenario`, `#[ignore]` : trop long pour la CI, lancé en release dans chaque PR
  de la spec, `cargo test --release -p arcanum-players --test arene -- --ignored`, résultat noté dans la PR).
- **C29** — `--params 2=<fichier>` : le siège 2 joue avec ces paramètres (un fichier qui met `horizon: Some(1)` rend
  le siège 2 identique à un siège Facile sans bruit) ; le rapport JSON a `config.params` `[null, "<fichier>"]` ; la
  commande de rejeu d'une anomalie le reprend (`params_replace_seat_parameters`).
- **C30** — Sauvegarde : une partie avec un siège Normal sauvegardée puis rechargée garde son niveau ; une sauvegarde
  d'avant la spec (siège Hasard, fichier de `crates/arcanum-persistance/tests`) se recharge
  (`normal_seat_survives_save`, arcanum-persistance).

**Écran** (`crates/arcanum-ui/tests/sieges_ia.rs`)

- **C31** — Menu de nouvelle partie : un siège passé à l'ordinateur propose les niveaux Facile, Normal, Hasard, dans cet
  ordre, avec leurs libellés, et Normal sélectionné (D3) ; choisir Facile met `AiLevel::Easy` dans la configuration
  (`ai_levels_in_new_game_menu`).
- **C32** — Encart : un siège Normal porte « Ordinateur, niveau Normal » (`player.ai` avec `{level}` =
  `ai.level.normal`) (`ai_seat_shows_its_level`).
- **C33** (fil 3) — Finir le tour en défaussant une carte non-Blessure vaut moins que sans défausse : `round_reserve` par
  carte (`turn_end_discard_costs_round_reserve`).
- **C34** (fil 3) — Une frontière atteinte en plein combat vaut en plus `frontier.combat`
  (`frontier_in_combat_costs_more`). C11 et C12 couvrent les paramètres ajoutés au fil 3 (`reach`, `expected_wound`,
  `frontier.combat`).

### Critères d'acceptation (arène, profil release, angle mort 5 de l'issue)

Mesurés dans la PR d'implémentation par l'arène (pas par un test : trop long), sur des **graines appariées** 1 à 100, et
reportés dans la spec (Notes d'implémentation). Les sièges des duels sont alternés : la moitié des parties avec chaque
niveau en siège 1.

- **A1** — Facile contre le hasard, Conquête éclair à 2 : Facile gagne au moins 90 % des parties.
- **A2** — Normal contre Facile, Conquête éclair à 2 : Normal gagne au moins 65 % des parties.
- **A3** — Conquête en solitaire : Gloire moyenne d'au moins 8 pour Facile et 20 pour Normal (hasard : 0,4 ; essai du
  2026-12-19, 50 parties) ; score moyen de Normal au-dessus de celui de Facile.
- **A4** — Coopération éclair à 2, deux sièges Normal : Gloire moyenne d'au moins 15 par siège ; taux de réussite
  (`TeamScore::success`) rapporté (hasard : 0 % et Gloire 0,3, essai du 2026-12-19).
- **A5** — `arena --scenario all --level easy --games 5` et `--level normal` : aucune anomalie.
- **A6** — Temps de réflexion de Normal : p99 ≤ 250 ms, pire décision ≤ 1 s (machine à 4 cœurs).
- **A7** — Hors de la PR : Mathieu joue une partie contre Normal avant de clore la v0.6.0 (issue #201).

Un critère manqué après réglage des poids est rapporté à Mathieu avec les mesures, avant tout changement de seuil.

## Cas limites et refus

- **L1** — Une seule action légale : jouée sans simulation (aucun coup simulé, compteur de nœuds à 0).
- **L2** — `play` d'une action que le moteur refuse (ne devrait pas arriver : elle vient de `legal_actions`) : l'erreur
  est rendue, le planificateur écarte ce choix sans planter ; si tous sont écartés, le premier choix regroupé est joué.
- **L3** — Partie finie dans la simulation (dernier coup) : `Continue` d'un nœud sans décision, feuille à sa note.
- **L4** — Retour en arrière d'un humain pendant la réflexion de l'ordinateur (spec #200, `Threaded` : demande plus
  récente) : le simulateur de l'ancienne demande est abandonné avec elle.
- **L5** — `--params` refusés (tableau de l'arène) : code 2, message en anglais qui nomme l'argument, rien n'est joué
  (`bad_params_are_refused`).
- **L6** — Décision d'un autre joueur au milieu de mon tour (invitation d'assaut, défense d'un duel) : le nœud qui la
  porte est une feuille ; le planificateur ne simule jamais les coups d'un autre joueur.

## Information cachée

- Le joueur heuristique ne reçoit que sa vue, ses actions légales et le simulateur. Le simulateur ne rend que des vues
  et des actions légales **du joueur de la décision**, et seulement en deçà du premier point de non-retour : exactement ce
  qu'un joueur humain peut voir en jouant puis en revenant en arrière (MKUE p. 5, *Reverting*). Au-delà, il ne rend que
  les sortes des événements (`FrontierReason`), dont le contenu reste caché (C4) ; le générateur jetable ne prédit rien
  du vrai hasard (C5).
- Champs de la vue ajoutés : `PlayerView::deck_cards` (triées, jamais l'ordre) et `PlayerView::provisional_score` (le
  décompte du joueur seul), tous deux déductibles par le joueur de ce qu'il a vu (D2). Les adversaires n'en voient rien
  (`OpponentView` inchangée).

## Libellés (i18n)

| Clé | fr | en |
|---|---|---|
| `ai.level.easy` | Facile | Easy |
| `ai.level.normal` | Normal | Normal |

Clés réutilisées, relues dans `assets/i18n/fr.json` de `main` :

- `ai.level.random` : « Hasard » / « Random ».
- `player.ai` : « Ordinateur, niveau {level} » / « Computer, {level} level ». Avec `{level}` = « Facile » :
  « Ordinateur, niveau Facile » / « Computer, Easy level » ; avec « Normal » : « Ordinateur, niveau Normal » /
  « Computer, Normal level ».
- `new_game.ai_level` : « Niveau » (titre des niveaux, inchangé).

| Enregistrement affiché | Variante | Clé |
|---|---|---|
| `AiLevel` (menu, encart) | `Random` | `ai.level.random` |
| | `Easy` | `ai.level.easy` |
| | `Normal` | `ai.level.normal` |

L'arène reste en anglais, dans le code (spec #299, D1) : `easy`, `normal`, messages de `--params`.

## Interface

- **Niveaux du menu de nouvelle partie** : Facile, Normal et Hasard dans cet ordre, Normal sélectionné quand un siège passe à l'ordinateur (C31 ; `AiLevel::ALL`).
- **Encart du joueur** : « Ordinateur, niveau Facile » ou « Normal » (C32 ; `PlayerView::seats`, `SeatKind::Ai`).
- Rien d'autre ne change : « … réfléchit », « Accélérer », la pause de fin de tour et le tour précédent (specs #200,
  #313) valent pour tous les niveaux.
- **Partie préparée** pour la vérification à l'œil : `ordinateur-normal` (Conquête éclair, Léa humaine contre un siège
  Normal, début de partie) : choisir une tactique, finir son tour, regarder le tour de l'ordinateur (bandeau, pause,
  tour précédent) ; on y vérifie à l'œil que ses coups ont l'air sensés (déplacement vers un site, combat gagné) et que la
  réflexion ne fige pas l'écran.

### Raccourcis clavier

Aucun.

## Hors périmètre

- Déterminisation et ISMCTS (niveaux Difficile et Expert) : #302, #303 ; réglage automatique par auto-jeu et Elo : #304.
- Simuler les coups des autres joueurs (modèle d'adversaire) ; transpositions au-delà des vues égales d'un même niveau.
- Budget de réflexion en temps (le budget en coups garde le joueur déterministe).
- Une vue plus légère pour la simulation (la vue est le coût principal d'un nœud) : seulement si A6 échoue.
- Paramètres sauvegardés avec la partie : une partie rechargée après une mise à jour des fichiers RON joue avec les
  nouveaux paramètres.

## Découpage proposé

Effort High : trois fils successifs sur la branche `feature/201-joueur-heuristique`, avec un plan
(`docs/specs/plans/issue-201-joueur-heuristique.md`) écrit par le premier fil.

1. **Moteur et cadre** : ADR 0011 acceptée, simulateur et `FrontierReason`, trait `Player` et runner, enveloppes,
   champs de la vue, `AiLevel` et empreinte du format, `AiParams` et fichiers RON, `--params` et niveaux de l'arène
   (C1 à C13, C29, C30, L5).
2. **Joueur heuristique** : note, planificateur, valeurs espérées, règles de décision, `ai_player`, séries de parties
   (C14 à C28, L1 à L4, L6).
3. **Écran, réglage et docs** : libellés, menu et encart (C31, C32), partie préparée et vérification à l'œil, réglage des
   poids dans l'arène et mesures A1 à A6 dans la spec, `docs/architecture.md`, glossaire, index par notion.

**Ce que la maquette apporte au code** : la boucle de partie sans runner (`new_game`, `decide`, `apply`) pour mesurer ;
la forme du faisceau (développement par choix regroupés, feuilles aux frontières, premier coup de la meilleure suite) ;
le contrôle « aucun tirage sans frontière » (positions du générateur jetable avant et après `decide`), à reprendre pour
C5 ; le classement des actions par frontière. Elle note aussi un piège : clippy refuse une énumération dont une variante
porte un `GameState` (`large_enum_variant`) ; `SimStep::Continue` portera un `SimNode` dont l'état est en `Box`.

Étape mécanique confiable à un modèle moins cher : la correspondance `Event::frontier_reason`, thème par thème, guidée
par le `match` exhaustif.

## Notes d'implémentation (fil 3, réglage, 2026-12-19)

Mesures de l'arène, profil release, graines 1 à 100 (duels : graines 1 à 50 dans chaque ordre des sièges), paramètres
embarqués du commit de la PR. Machine du fil cloud, 4 cœurs ; A6 mesuré seul (`--threads 1`).

| Critère | Cible | Mesure | |
|---|---|---|---|
| A1 Facile contre le hasard, Conquête éclair | ≥ 90 % | 80 % (76 % en siège 1, 84 % en siège 2) | manqué |
| A2 Normal contre Facile, Conquête éclair | ≥ 65 % | 90 % (88 % et 92 %) | atteint |
| A3 Conquête en solitaire, Gloire moyenne | Facile ≥ 8, Normal ≥ 20 | Facile 0,4, Normal 2,2 ; score Normal 5,5 > Facile −22,6 | manqué (score atteint) |
| A4 Coopération éclair, deux Normal | Gloire ≥ 15 par siège | 2,2 et 2,5 ; réussite 0 % | manqué |
| A5 `--scenario all`, 5 parties par configuration | aucune anomalie | aucune, Facile et Normal | atteint |
| A6 Temps de réflexion de Normal | p99 ≤ 250 ms, pire ≤ 1 s | Conquête en solitaire p99 406 ms, pire 1,7 s ; Conquête éclair p99 336 ms, pire 1,5 s, jusqu'à 11 s avec Chant du vent (déplacements gratuits) | manqué |

Avec le faisceau de départ (4, 2 000 coups), A6 passe presque (Conquête en solitaire p99 172 ms, pire 0,5 s) mais Normal
joue moins bien (Gloire 2,0 au lieu de 3,2 sur les mêmes 12 parties). Première reconnaissance : Gloire 2,5 au départ du
fil, 6 à 8 maintenant.

Défauts corrigés au fil 3 (lus dans les traces de l'arène, chacun noté à sa place dans la spec) :

- **Proximité** : `1 / (1 + distance)` à vol d'oiseau était trop plat au-delà de 3 pas et ignorait lacs, montagnes et
  ennemis errants : le héros restait sur place. Proximité linéaire en points de déplacement du trajet le plus court
  (`reach`), but d'une cité sur une case voisine (y entrer est l'assaut, que le planificateur juge).
- **Défausse de fin de tour** : gratuite pour la note du nœud de départ ; comptée par `round_reserve` (C33).
- **Blessures attendues** : comptées au poids de `turn` (0,05), presque rien ; poids propre `expected_wound`.
- **Frontière en combat** (convocation d'Illusionnistes) : valeur du nœud de départ, sans les Blessures à venir ; le héros
  repartait à l'assaut à chaque tour. `frontier.combat` (C34).
- **Faisceau** : un choix de la racine dont toutes les suites étaient écartées n'avait pas de valeur ; les suites écartées
  deviennent des feuilles, à leur note de fin du tour, hors combat.
- **Deux boucles sans fin** (partie bloquée au plafond de décisions) : deux Herboristes qui se redressent l'un l'autre,
  et des déplacements gratuits qui gardent les points du tour. À égalité, la suite la plus courte ; une suite arrêtée par
  le budget vaut sa note de fin du tour.
- **Coût** : les trajets sont calculés une fois par note.

Ce qui reste (rapport à Mathieu, D4) : Normal ne cherche pas le combat. Sans terme qui l'attire vers un ennemi qu'il peut
vaincre, il ne combat que ce que le faisceau croise dans le tour ; les ennemis cachés d'un site sont une frontière dont
la valeur ne dépend que de la couleur et du niveau. Le coût d'un nœud (la vue) fixe la largeur du faisceau sous A6.

## Avenant 1 — Normal cherche ses buts (validé, 2026-12-19)

Après le fil 3, Mathieu a gardé la spec ouverte pour améliorer Normal (jouer décemment, en temps correct), Facile
ensuite, d'abord en mode exploratoire puis de nouveau en spec et TDD (D6). Cet avenant fixe les mécanismes et les
comportements ; les poids restent des valeurs de départ réglées dans l'arène, comme au fil 3.

### Ce qu'a appris la phase exploratoire

- **Coût d'un coup simulé** : environ 2,8 ms par coup en release (Chant du vent : 4 000 coups, 11 s). Le profilage le
  place dans `SimNode::play` (copie de l'état, `decide`, `apply`) et dans `SimNode::view` ; les trajets des buts n'en
  prennent qu'environ 1 %. À ce coût, A6 borne le budget vers 350 coups par décision, trop peu pour le faisceau de 8.
- **Transpositions** : jouer deux cartes dans un ordre puis dans l'autre mène au même état, que le faisceau garde deux
  fois et développe deux fois. Elles occupent des places du faisceau et une part du budget.
- **Normal ne cherche pas le combat** (Notes d'implémentation du fil 3) : il ne combat que ce que le faisceau croise dans
  le tour. Il recrute quand il passe près d'un village, sans en faire un but, et renvoie parfois une unité pour une moins
  bonne (des Herboristes pour des Paysans).
- **Les buts s'additionnent** (`cities` + `exploration`) : ajouter combats et recrutement à la somme ferait hésiter le
  héros entre plusieurs directions.

### Doublons dans le faisceau

- **`SimNode::fingerprint() -> u64`** et **`SimNode::same_state(&self, other: &SimNode) -> bool`** (arcanum-core,
  `simulator.rs`) : deux nœuds du même joueur dont les états sont égaux, **à l'ordre près de la zone de jeu et des
  jetons de mana**, ont la même empreinte et sont le même état. L'ordre de ces deux listes ne change aucune règle (à
  vérifier au codage : une règle qui le lirait rend la comparaison exacte pour cette liste, noté dans la spec). Lu au
  fil 4 : aucune règle ne lit leur ordre (un jeton se dépense par sa couleur, une carte se retrouve par son identifiant) ;
  les cartes jouées du tour (`turn_cards`, spec #313) et les jetons dépensés (spec 073), que seul l'écran lit, suivent
  ces deux listes et sont comparés de même. Le
  simulateur reste scellé (ADR 0011) : ni l'empreinte ni la comparaison ne livrent l'état.
- **Planificateur** : un `Continue` dont l'état a déjà été atteint **au même niveau** du faisceau est écarté **avant** le
  calcul de sa vue et de sa note (lecture du fil 4 : la spec disait « à n'importe quel niveau » ; retrouvé plus profond par
  un autre choix de la racine, un état y perdait sa suite, que le faisceau avait pu écarter au niveau précédent, et C18
  changeait de choix : déclarer l'attaque puis jouer Détermination est l'état de Détermination jouée seule). Il compte dans le budget (le coup a été
  joué), mais n'est ni candidat ni feuille : la suite qui l'a atteint la première garde sa valeur, ce qui prolonge le
  départage du fil 3 (la suite la plus courte). `Plan` gagne `duplicates`, le nombre de nœuds écartés.

### Coût d'un coup simulé

Objectif : A6 (p99 ≤ 250 ms, pire décision ≤ 1 s) avec un faisceau d'au moins 8, sans changer les choix. C'est un
refactor sous les tests existants (C5, C6, C14 à C28 restent verts), guidé par le profil. Pistes, retenues ou non selon
la mesure :

- les doublons écartés avant leur vue (ci-dessus) ;
- les trajets d'une note mémorisés pendant un choix, par case de la figurine et cases des ennemis errants (le plateau ne
  change pas sans frontière : explorer révèle une tuile) ;
- une seule copie de l'état par coup dans `play`, et pas de calcul de la vue en double.

**Écarté** : un budget en temps de réflexion. Il rendrait les choix dépendants de la machine, contre la rejouabilité
(C5, C6, sauvegarde rechargée qui rejoue la même suite). Le budget reste en coups (`max_nodes`), réglé sous A6.

### Pas du tour (issue #327, D9)

Avec des déplacements gratuits (Chant du vent renforcé), se déplacer vaut autant que finir le tour, et le départage choisit
le déplacement : le héros allait et venait sans fin (Conquête en solitaire, graine 19). La vue gagne
**`PlayerView::turn_steps`**, le nombre de cases entrées pendant le tour (le trajet du tour, spec 052, sans sa case de
départ ; la retraite le raccourcit comme le trajet). Une **règle** de décision du joueur heuristique écarte du premier
coup du planificateur tout déplacement (`MoveHero`, `FollowRoute`) quand `turn_steps` atteint **20** (au plus 4 pas
par tour sur les graines 1 à 100 de Conquête en solitaire) : le joueur reste sans mémoire d'une décision à l'autre.

### Redressement entre jumelles (issue #328, D10)

Une unité prête qui redresse une unité identique (Herboristes, seule unité à le faire) s'épuise à sa place : seul le
numéro d'exemplaire change. La règle du jeu le permet autant de fois qu'on veut (Compendium, *Silver Units*, Herbalist S1
et S10), et Normal le faisait sans fin (Conquête totale à 4, graine 3). Une **règle** de décision écarte du premier coup du
planificateur l'`ActivateUnit` dont la cible est une unité du même type, dans le même état : mêmes Blessures, mêmes dégâts
reçus, aucune bannière, aucune des deux liée à une compétence (`bonds_unit`). Redresser une autre unité reste permis.

**Complété le 2026-12-22 (fil 6, C62)** : cette exception laissait la boucle entière entre deux Herboristes dont l'un est
lié par Loyauté sans faille (Conquête en solitaire, graine 5, au plafond de décisions) ; une bannière l'ouvrait de même.
Aucun test ne la couvrait. Désormais un seul sens est permis entre deux unités du même type : vers la plus utile (liée,
puis porteuse d'une bannière) ; à égalité, aucun. Une cible blessée reste permise : elle ne peut pas rendre la pareille.

### Indicateurs de l'arène

Pour régler les buts sans relire les traces : `SeatResult` gagne `enemies_defeated` (ennemis vaincus par le siège) et
`units_recruited` (unités recrutées, récompenses comprises) ; `SeatStats` gagne leurs moyennes et
`thinking_p99_us` (99e centile du temps de réflexion par décision). Le résumé texte les affiche ; le rapport JSON les
porte. La ligne A6 de la spec se lit alors dans le rapport.

### Terme « buts »

*Avenant 2 : la valeur et la faisabilité des buts `combat` ci-dessous sont remplacées par l'issue d'un combat (D11).*

`cities` et `exploration` deviennent deux sortes d'un même terme. Chaque **but** proposé par la vue vaut

```
poids de sa sorte × valeur × faisabilité × proximité(coût du trajet jusqu'à sa case)
```

et le terme vaut **le meilleur but plus `runner_up` × le deuxième** (le deuxième départage deux directions sans faire
hésiter ; D8), multiplié comme avant par `1 + urgency × manche / manches`. Un but de valeur nulle ou négative ne compte pas.
La proximité et les trajets sont ceux du fil 3 (`reach`, `routes_avoiding`).

| Sorte | Case du but | Valeur | Faisabilité |
|---|---|---|---|
| `cities` | voisine d'une cité non conquise (inchangé) | 1 | prêt (inchangé) |
| `exploration` | d'où explorer un emplacement libre (inchangé) | 1 | 1 |
| `combat` : ennemis errants visibles (MKUE p. 7, 4.c) | voisine de leur case | Gloire des jetons de la case − Blessures attendues × \|`expected_wound`\| | `min(1, attaque estimée / armure totale)` |
| `combat` : défenseurs visibles d'un site fortifié (forteresse, tour de mage ; MKUE p. 8, 1) | voisine du site | Gloire des jetons + valeur du site (`site_rewards`) − Blessures attendues | idem, avec la seule attaque de siège estimée (fortifiés, MKUE p. 9, 3.a) |
| `combat` : site d'aventure non conquis et défenseurs face cachée (D7) | le site, ou sa voisine s'il est fortifié | moyennes de Gloire, d'armure et d'attaque des jetons de ses couleurs **encore inconnus** (définitions − défausses − jetons visibles) + `site_rewards` − Blessures attendues | idem, avec ces moyennes |
| `recruitment` (MKUE p. 8, 4.a) | le site où l'unité se recrute | valeur de l'unité − valeur de l'unité renvoyée faute de jeton de commandement libre | `min(1, influence estimée / coût)` |

- **Estimations de la manche** (une fonction chacune, partagées par les buts) : la plus grande attaque (et de siège),
  parade et Influence d'un effet de chaque carte non-Blessure de la main, plus `deck_share` × la même chose pour
  `deck_cards`, plus les points du tour déjà acquis, plus les capacités des unités prêtes, plus les compétences dont un
  effet en donne. Les résistances des ennemis sont ignorées (approximation notée).
- **Blessures attendues** d'un combat : `max(0, attaque des ennemis − parade estimée) / armure du héros`.
- **Recrutement** : parmi les unités des offres d'unités qui se recrutent à ce site (`recruit` de leur définition) et
  sur un site où le héros peut interagir (MKUE p. 8, 4 : village, monastère non incendié, forteresse, tour de mage ou
  cité conquises par lui), la meilleure. Valeur d'une unité : son niveau × `units` × la part des manches restantes
  (`1 − (manche − 1) / manches`) ; l'unité renvoyée est celle de plus faible valeur, et un recrutement qui ne gagne rien
  n'est pas un but. Coût : l'Influence de l'unité moins le bonus de Réputation (au moins 0).
- **Aucun but ne doit valoir plus que sa réalisation** : au pied d'un ennemi errant qu'il peut vaincre, le héros gagne
  plus à le combattre (la Gloire entre dans `score`) qu'à rester à côté. Les poids des sortes restent donc sous 1 (C40,
  C44), sinon le héros « campe » près de son but.

**Paramètres** : une section **`goals`** d'`AiParams` regroupe `cities`, `exploration` et `reach`, `urgency` (déplacés
de `note`), et ajoute `combat`, `recruitment`, `runner_up`, `deck_share` et `site_rewards` (`Site` → valeur, défaut 0).
Validation : tout poids fini, `deck_share` et `runner_up` dans `[0, 1]`. Facile reçoit la même structure ; son réglage
vient après celui de Normal (Mathieu, 2026-12-19).

### Comportements attendus de l'avenant

- **C35** — Deux cartes jouées dans les deux ordres mènent à deux nœuds de même empreinte et de même état ; jouer une
  autre carte donne un état différent (`transposed_cards_share_state`, arcanum-core, `tests/simulateur.rs`).
- **C36** — Sur une main de deux cartes jouables sans frontière, le planificateur écarte au moins un doublon
  (`Plan::duplicates` ≥ 1), et choisit la même action qu'avec un faisceau assez large pour tout garder
  (`planner_drops_repeated_states`).
- **C37** — Arène : `enemies_defeated` et `units_recruited` d'un siège égalent les ennemis vaincus et les unités
  recrutées du journal de la partie ; `thinking_p99_us` est présent et au plus `max_thinking_us`
  (`arena_reports_fights_recruits_and_p99`, `tests/arene.rs`).
- **C38** — Deux buts de valeurs a > b : le terme vaut `a + runner_up × b`, pas `a + b`
  (`goals_keep_the_best_one`).
- **C39** — À distance égale, un ennemi errant que la main peut vaincre rend la note plus haute d'une case plus proche ;
  un ennemi que la main ne peut pas vaincre (attaque estimée sous son armure, Blessures attendues lourdes) ne l'attire
  pas (`winnable_enemy_attracts`).
- **C40** — Au pied d'un ennemi errant que la main peut vaincre, Normal le combat plutôt que de finir le tour à côté
  (`adjacent_winnable_enemy_is_fought`).
- **C41** (réécrit par l'avenant 2, D11) — Défenseurs visibles d'une forteresse : sans attaque de siège estimée, pas d'attraction ; avec, attraction
  (`fortified_site_needs_siege`).
- **C42** — Un site d'aventure non conquis vaut d'après les jetons encore inconnus de ses couleurs : retirer les plus
  faibles de la pile (dans la défausse) fait baisser sa valeur (`hidden_defenders_use_unknown_tokens`, D7).
- **C43** — Un village dont l'offre a une unité qui s'y recrute attire un héros qui a l'Influence de la manche et un
  jeton libre ; pas sans l'Influence, ni si l'unité ne se recrute pas au village (`recruit_site_attracts`).
- **C44** — Sans jeton libre, la valeur est celle de la nouvelle unité moins celle de l'unité renvoyée : une unité moins
  bonne que la plus faible n'attire pas ; au village, avec l'Influence, Normal recrute plutôt que de finir le tour
  (`recruit_counts_disbanded_unit`).
- **C45** — La même unité attire moins à la dernière manche qu'à la première (`recruit_value_fades_with_rounds`).
- **C46** — `turn_steps` compte les cases entrées pendant le tour (2 après deux pas), revient à 0 au tour suivant
  (`view_counts_turn_steps`, arcanum-core, `tests/simulateur.rs`).
- **C47** — À 20 pas du tour, la règle écarte tous les déplacements légaux ; à 19, aucun
  (`moves_capped_per_turn`, `tests/heuristique.rs`).
- **C48** — Avec deux Herboristes, un prêt et un épuisé, Normal finit son tour sans redresser l'un par l'autre
  (`twin_units_do_not_ready_each_other_forever`, `tests/heuristique.rs`).
- **C49** — La règle écarte le redressement d'une unité par sa jumelle ; pas si une Blessure ou une bannière les distingue
  (`readying_an_identical_unit_is_forbidden`, `tests/heuristique.rs`).

**Tests existants touchés** : C11 et C12 (structure et validation des paramètres : section `goals`),
`note_terms_have_their_sign` (`cities` et `exploration` lus dans `goals`). Critères A1 à A6 inchangés ; les mesures
ajoutent les moyennes de combats et de recrutements par partie.

### Découpage de l'avenant

Neuf étapes, en deux fils successifs sur la branche, Opus effort medium (plan ajouté à
`docs/specs/plans/issue-201-joueur-heuristique.md` par le premier) :

- **Fil 4 — budget** : empreinte et doublons (C35, C36), coût du coup simulé, indicateurs de l'arène (C37), mesure A6.
- **Fil 5 — buts** : terme « buts » et section `goals` (C38), combats visibles (C39 à C41), sites cachés (C42, D7),
  recrutement (C43 à C45), réglage et mesures A1 à A6, docs (`architecture.md`, index par notion).

Étape mécanique confiable à un modèle moins cher : les champs et moyennes des indicateurs de l'arène (C37).

### Notes d'implémentation (fil 4, budget, 2026-12-19)

- **Doublons** : écartés au même niveau seulement (lecture notée plus haut, C18).
- **Coût du coup simulé**, guidé par le profil (callgrind, une partie de Conquête en solitaire) : le calcul des actions
  légales prenait les trois quarts du temps, refait neuf fois par coup (validation de `decide`, décision suivante, vue,
  développement). Décision et actions légales calculées ensemble une fois par état (`decision_and_legal`), gardées par
  le nœud ; une action prise dans ces actions n'est pas validée de nouveau ; la vue reçoit ce calcul (offre d'assaut
  coopératif et choix de compétence compris). Le planificateur garde la note et la note de fin du tour de chaque nœud
  pour ses frontières ; les trajets d'une note sont mémorisés pendant un choix (case de la figurine, ennemis errants,
  règles de déplacement, plateau) ; la fin du tour sans tour du fantôme ne copie plus l'état. Instructions par partie
  divisées par 4,5 ; rapports de l'arène identiques, temps exceptés, sur Conquête en solitaire, Conquête éclair,
  Première reconnaissance et Coopération éclair.
- **Mesure A6** (release, `--threads 1`, faisceau 8, 4 000 coups) :

| Série | p99 | Pire décision |
|---|---|---|
| Conquête en solitaire, graines 1 à 100 sauf 19 | 73 ms (1 à 18), 79 ms (20 à 100) | 0,39 s |
| Conquête éclair, Normal contre Facile, graines 1 à 50 | 68 ms | 1,4 s |
| Conquête éclair, Facile contre Normal, graines 1 à 50 | 92 ms | 0,67 s |

  p99 atteint (≤ 250 ms, contre 336 à 406 ms au fil 3) ; une décision dépasse encore 1 s. Moyennes par partie de
  Normal : 0,4 à 0,6 ennemi vaincu, 1,2 à 1,5 unité recrutée. Conquête éclair : Normal gagne 88 % et 86 % contre Facile.
- **Graine 19 de Conquête en solitaire** : la partie ne finit pas. Avec Chant du vent renforcé, des déplacements gratuits
  sortent du faisceau au niveau 1 et valent leur note de fin du tour, autant que finir le tour ; le départage par
  l'indice choisit le déplacement, et le héros va et vient jusqu'au plafond de décisions. Défaut antérieur à l'avenant :
  l'élimination des doublons change seulement le cours de la partie, qui y arrive. Corrigé par D9 (pas du
  tour, issue #327) : la graine 19 finit (137 décisions), les 99 autres parties sont inchangées.

### Notes d'implémentation (fil 5, buts, 2026-12-20)

- **Paramètres** : `note(view, &AiParams)` et `turn_end_note` prennent tous les paramètres (la section `goals` est
  hors de `note`). `Site` et `BasicColor` dérivent `Ord` (clés de `site_rewards`). `runner_up` ou `deck_share` hors de
  `[0, 1]` : `AiParamsError::OutOfRange`.
- **Chaque cité est un but** (C38) : la meilleure cité ne l'emporte plus seule, la deuxième compte pour `runner_up`.
- **Estimations** (`estimate.rs`) : une carte non-Blessure compte au moins 1 d'attaque, de parade et d'Influence (jouée
  de côté, MKUE p. 4) ; une invocation (Orques invocateurs) compte 0 d'attaque. Les capacités Vif et Brutal sont ignorées
  comme les résistances.
- **Sites** : les défenseurs face cachée d'une forteresse ou d'une tour de mage valent d'après les jetons inconnus de leur
  couleur, comme un site d'aventure (D7) ; une ruine face cachée ne dit pas ses ennemis et ne compte pas ; un site
  d'aventure à Bouclier est conquis. Recrutement : la cité conquise est celle dont le héros est le Seigneur ; aucun but
  de recrutement sur la Réputation X (pas d'interaction).
- **C40 et le planificateur** (lecture du fil 5, validée par Mathieu le 2026-12-22) : Normal ne combattait pas les Rôdeurs voisins,
  pour deux raisons étrangères aux buts. 1. Un combat fini reste dans la vue jusqu'à la fin du tour : la fin du tour
  après une victoire prenait `frontier.combat` (−4) comme une frontière « en plein combat » ; corrigé (combat en cours =
  non fini). 2. La note d'un combat ne monte qu'à sa résolution (Gloire, Blessures évitées) ; triées avec les autres, les
  suites en combat sortaient du faisceau avant. Elles ont maintenant leurs places, **`planner.combat_beam_width`** en
  plus des `beam_width` autres (64 pour Normal, 1 pour Facile) : 16 et 32 ne suffisaient pas sur C40. Paramètre ajouté
  à la spec par ce fil. Une autre piste, valoir les points de combat en cours selon leur effet, n'a pas suffi au premier
  essai.
- **Tests existants touchés** : C16 (la cité y reste le seul but : sans exploration, ennemis ni offre d'unités, sinon un
  autre but plus grand ne laisse à la cité que `runner_up`) ; C40 a pris une main qui gagne sans Blessure (la première ne
  gagnait qu'avec deux Blessures, que Normal refusait à juste titre).
- **Réglage** (Conquête en solitaire, Normal, 20 parties) : `combat` et `recruitment` à 0,25, 0,5 ou 0,9, `runner_up`
  0,25 ou 0,5, `exploration` 2, 4 ou 6 : les valeurs de départ (0,5, 0,5, 0,25, 4) restent les meilleures (Gloire 10 à 11,
  écart type 6). Facile garde la même section, non réglée (D6 : après Normal).
- **Boucle des Herboristes** (A5) : en Conquête totale à 4 sièges Normal, graine 3, un siège redresse sans fin ses deux
  Herboristes l'un par l'autre (vue identique toutes les deux décisions) au lieu de finir son tour. Écarter une suite
  revenue à l'état de départ n'y change rien, car un seul redressement mène à un état différent, au numéro d'exemplaire
  près. Deux causes vues à la trace : sans carte jouée, finir le tour coûte une défausse que la valeur d'une suite
  écartée du faisceau ne compte pas (36,8 contre 36,7) ; et le redressement, gratuit, garde sa place dans le faisceau quand
  les autres premiers coups en sortent, et porte seul leurs suites. Compter cette défausse ne suffisait pas (C48 restait
  rouge) : corrigé par D10 (issue #328). La graine 3 finit ; six autres séries de 5 parties (Première reconnaissance,
  Conquête en solitaire, Conquête éclair à 2 et 4, Coopérations éclair et totale à 2) sont inchangées, temps exceptés.
- **Mesures** (release, machine à 4 cœurs ; A6 en `--threads 1` sur Conquête en solitaire) :

| Critère | Cible | Fil 3 | Fil 5 | Statut |
|---|---|---|---|---|
| A1 Facile contre le hasard, Conquête éclair, 50 parties par siège | ≥ 90 % | 80 % | 73 % (78 % et 68 %) | manqué (Facile non réglé) |
| A2 Normal contre Facile, Conquête éclair, 50 parties par siège | ≥ 65 % | 90 % | 99 % (100 % et 98 %) | atteint |
| A3 Conquête en solitaire, Gloire moyenne, 50 parties | Facile ≥ 8, Normal ≥ 20 | 0,4 et 2,2 | Facile 0,3, Normal 8,1 (2,4 ennemis vaincus, 1,7 unité par partie) | manqué |
| A4 Coopération éclair, deux Normal, 20 parties | Gloire ≥ 15 par siège | 2,2 et 2,5 | 6,0 et 6,4 ; réussite 0 % | manqué |
| A5 `--scenario all`, 5 parties par configuration | aucune anomalie | aucune | Facile : aucune. Normal, scénario par scénario : aucune, sauf Conquête totale à 4, graine 3, corrigée depuis (D10 : graines 1 à 5 sans anomalie) | atteint |
| A6 Temps de réflexion de Normal | p99 ≤ 250 ms, pire ≤ 1 s | 406 ms, 1,7 s | p99 255 ms, pire 0,85 s (Conquête en solitaire) ; Conquête éclair p99 237 à 272 ms, pire 1,2 s (4 parties en parallèle) | presque (p99 +2 %) |

### Diagnostic de la Gloire de Normal (2026-12-22)

Pourquoi A3 plafonne à 8,1 (cible 20). Mesures sur les 50 parties de Conquête en solitaire (graines 1 à 50, paramètres
embarqués, commit 0a6dc39) : traces de l'arène, et deux oracles de la branche `maquette/201-diagnostic-gloire`
(`examples/diag_combats.rs`, `examples/diag_sites.rs`, scripts `examples/diag/`). Ce diagnostic ne change ni les poids
ni le comportement.

- **Gloire par manche** : 1,4, 1,6, 2,1, 0,9, 1,5 et 0,6 (manches 1 à 6). Aucune cité conquise en 50 parties ;
  niveau final 1 à 5, le plus souvent 2 ou 3.
- **Tours sans progrès** : 52 % des tours (874 sur 1 679) ne bougent pas le héros, sans combat ni interaction ; 38 %,
  27 % et 38 % aux manches 1 à 3, puis 64 %, 68 % et 73 %. La main n'y est pas en cause (4,7 cartes hors Blessures au
  début de ces tours, contre 4,9 sinon). La Gloire suit : les trois parties à 20 de Gloire ou plus ont 2 à 4 tours sur
  place, celles à 0 en ont 21 à 33.
- **Le héros campe sur des sites d'aventure** : 55 % de ces tours (484, soit 29 % de tous les tours, dans 47 parties) se
  passent sur un site d'aventure où il peut entrer et n'entre pas. L'oracle qui triche (il tire les ennemis du site et
  joue le combat avec un faisceau de 32, 512 en combat, 40 000 coups) ne gagne que 6 de ces 82 sites avec au plus une
  Blessure (12 avec deux) : refuser d'entrer est juste. Le défaut est le but : la force estimée est celle de la
  manche (main plus `deck_share` de la pioche), sans résistances, capacités ni règles du site (donjon : sans unités, de
  nuit), et rien ne coûte de rester sur place. Le but attire le héros sur un site que le planificateur, qui voit le
  vrai tour, refuse ensuite ; il y reste. Sonde : rendre l'entrée positive par `frontier.enemies` fait entrer à
  l'aveugle (Gloire 6,7 et 8,1, score −26 et −37 contre +15) : ce n'est pas le levier.
- **Combats d'ennemis errants refusés** : 104 ennemis voisins jamais défiés de tout le tour ; l'oracle en gagne 41 avec
  au plus une Blessure, soit au plus 2,7 de Gloire par partie s'il les prenait chacun une fois. Le planificateur de Normal,
  forcé de défier et avec tout son budget pour ce combat, en gagne 63 % : la victoire est à sa portée, mais dans le
  vrai choix le budget se partage entre tous les premiers coups et le défi perd.
- **Biais connu** (issue #328) : sans carte jouée, `Candidate::settled` ne compte pas la défausse de fin de tour d'une
  suite écartée (0,1 pour les coups gratuits) ; sans effet visible sur ces mesures.

Ce que chaque piste peut rapporter, d'après ces mesures (estimations, pas des mesures) :

| Piste | Ce qu'elle corrige | Gain estimé |
|---|---|---|
| 3 Mieux estimer les combats | le camp sur les sites (force du tour, résistances, capacités, règles des sites) et les ennemis errants refusés | rendre une partie des 10 tours sur place par partie, à 0,5 de Gloire par tour actif, plus au plus 2,7 : de 3 à 7 |
| 2 Régler les poids automatiquement | aucun des deux défauts, qui sont de structure ; écart type 6, il faut environ 150 parties par essai pour voir +2 | faible avant la piste 3 |
| 4 Préparer le tour suivant | garder des cartes pour un site ou une cité ; aucune cité n'est conquise, le héros finit au niveau 2 ou 3 | incertain, gros chantier |

Recommandation : la piste 3, en commençant par les sites d'aventure, puis mesurer de nouveau avant de choisir entre la
piste 4 et une cible révisée : 20 suppose de conquérir une cité, hors de portée d'un héros de niveau 2 ou 3.

## Avenant 2 — Normal estime ses combats (validé, 2026-12-22)

Mathieu a choisi la piste 3 du diagnostic (2026-12-22) : mieux estimer les combats, d'abord les sites d'aventure, puis
les ennemis errants refusés, et mesurer de nouveau. Cet avenant remplace l'estimation de la manche des buts de combat
(avenant 1) par l'**issue d'un combat** estimée sur **un tour**, une seule fonction partagée par trois usages : les buts
de combat, l'entrée d'un site d'aventure et le seuil d'un combat contre des ennemis connus. Le recrutement garde
l'estimation de la manche (hors périmètre). Les poids restent réglés dans l'arène (D6).

### Ce que corrige l'avenant

D'après le diagnostic et la lecture du code de l'avenant 1 :

- **Une manche au lieu d'un tour** : la force d'un but de combat est la main plus `deck_share` de la pioche, environ deux
  mains, alors qu'un combat se joue en un tour, avec une main.
- **Chaque carte compte deux fois** : sa meilleure attaque et sa meilleure parade s'additionnent toutes les deux, alors
  qu'une carte se joue une fois.
- **Ni résistances, ni capacités, ni règles du site** : Vif, Brutal, Toxique, Paralysant et Fortifié sont ignorés, comme
  les Règles de Nuit et l'interdiction des unités du donjon et du tombeau (cartes de site, Dungeon et Tomb).
- **Effets renforcés sans mana** : le plus grand effet d'une carte, de base ou renforcé, compte pour chaque carte.
- **L'entrée d'un site ne regarde pas la main** : elle vaut `frontier.enemies` de la couleur tirée, une constante
  négative, donc jamais plus que rester sur le site, où le but est au plus haut. D'où le camp ; la sonde du diagnostic
  montre que la rendre positive fait entrer à l'aveugle.
- **Un défi ne vaut que par la fin du combat** : la note d'un combat ne monte qu'à sa résolution, que la recherche
  n'atteint pas quand le budget se partage entre tous les premiers coups (63 % gagnés quand le défi est forcé).
- **Lecture du site fortifié** : l'avenant 1 (C41) exige une attaque de siège contre les défenseurs d'un site fortifié.
  MKUE p. 9, 3.a ne limite que la phase d'attaque à distance ; en phase d'attaque, toutes les attaques comptent et les
  fortifications ne jouent plus (MKUE p. 10, *Attack Phase* 1.a). Corrigé par D11.

### Issue d'un combat (`heuristic/fight.rs`)

Une fonction pure, `outlook(ressources, ennemis, règles) -> Outlook`, rend la **probabilité de victoire** et les
**Blessures attendues** du héros. Sa valeur est

```
issue = victoire × (Gloire des ennemis + récompense du site) − Blessures × |expected_wound|
```

**Ressources** : des sources jouées chacune une fois, en attaque ou en parade.

- Chaque carte non-Blessure : sa meilleure attaque (élément, mêlée, à distance ou de siège) et sa meilleure parade
  (élément), effets de base ; jouée de côté, au moins 1 d'attaque et 1 de parade physiques, jamais en phase à distance
  (MKUE p. 9, 3.b). L'effet renforcé ne compte que pour **M cartes**, celles où il gagne le plus, M étant le mana du tour :
  un dé de la Source (sauf interdit), les cristaux et les jetons de mana. Avec la main réelle, chacun
  ne renforce qu'une carte ou une capacité d'unité de sa couleur, l'or toutes le jour (C63, complété au fil 7) ; la main
  type ignore les couleurs (approximation).
- Chaque unité prête et sans Blessure : sa meilleure capacité d'attaque et de parade. **Aucune** dans un donjon ou un
  tombeau (cartes de site).
- Chaque compétence prête : de même, avec ses effets de nuit dans un donjon ou un tombeau (Règles de Nuit).

**Ennemis** : des jetons connus, ou chaque tirage possible des jetons encore inconnus d'une couleur (D7), pondéré par
ses exemplaires restants ; l'issue est la **moyenne des issues des tirages**, pas l'issue d'un ennemi moyen (un plafond
comme `min(1, attaque / armure)` ne se moyenne pas). Sombre Terrier : les paires de tirages. Un ennemi qui invoque
attaque de l'attaque moyenne des jetons marron inconnus.

**Règles prises en compte** (MKUE p. 9, p. 10 et p. 24) :

- **Résistances** : une attaque de l'élément résisté est divisée par deux, cartes de côté comprises pour la Résistance
  physique ; le Froid-feu ne l'est que contre une Résistance au feu et à la glace.
- **Parade** : efficace selon l'élément de l'attaque (MKUE p. 9, *Block Phase* 5.a), sinon divisée par deux ; contre un
  ennemi **Vif**, il en faut le double.
- **Dégâts** : un ennemi non paré inflige son attaque, doublée s'il est **Brutal** ; le héros prend une Blessure par
  tranche de son armure, arrondi au-dessus (MKUE p. 9, *Assign Damage* 5.b). **Toxique** : chaque Blessure compte double
  (une de plus dans la défausse). **Paralysant** : une Blessure défausse la main, donc après ses dégâts seules comptent
  les attaques de la phase à distance. Les unités ne prennent pas de dégâts (approximation prudente).
- **Fortifié** (capacité de l'ennemi ou site fortifié) : en phase à distance, seules les attaques de siège ;
  doublement fortifié, aucune (MKUE p. 9, 3.a). En phase d'attaque, toutes les attaques comptent.

**Plans** : l'issue est celle du meilleur plan, en valeur.

1. **Vaincre à distance** : les attaques à distance et de siège utilisables atteignent l'armure de tous les ennemis
   (résistances comprises) ; ni parade ni Blessure.
2. **Parer puis attaquer**, pour chaque ensemble d'ennemis parés (au plus 2³ ensembles : au-delà de trois ennemis, parer
   tous ou aucun) : les sources de meilleure parade relative (parade moins attaque) parent chaque ennemi de l'ensemble
   jusqu'à son attaque, sinon le plan est rejeté ; les autres sources attaquent, victoire si leur attaque atteint
   l'armure de tous les ennemis ; Blessures des ennemis non parés.

Un plan perdu sans Blessure vaut 0. Autres approximations : aucun autre effet de carte (soins, modificateurs), une
seule attaque pour tous les ennemis, sans les séparer par résistance.

**Deux mains** :

- **La main type** (pour un but, combattu à un tour à venir) : `n = min(hand_limit, cartes de la main et de la pioche)`
  sources, chacune la moyenne des cartes de la main et de la pioche, Blessures comprises (0 partout). Pioche vide : toutes
  les cartes du joueur (la manche suivante). Effet renforcé : `M / n` du gain moyen par source.
- **La main réelle** (pour une entrée ou un seuil, dans ce tour) : les cartes en main du nœud, le mana du nœud.

Les unités et les compétences prêtes s'ajoutent aux deux.

### Buts de combat

Chaque but de combat de l'avenant 1 (ennemis errants, défenseurs d'un site fortifié, site d'aventure non conquis) vaut
désormais `combat × max(0, issue avec la main type) × proximité`, au lieu de `valeur × faisabilité`. Case du but et
proximité inchangées. `deck_share` ne sert plus qu'au recrutement.

**`site_rewards`**, jusque-là vide pour Normal, reçoit des valeurs de départ tirées de `card_values` et `crystals` :
donjon 3 (un sort ou un artefact), tombeau 6 (un sort et un artefact), antre 1 (deux cristaux), Sombre Terrier 4,5 (un
artefact et trois cristaux) ; les ruines restent à 0 (récompense propre à chaque jeton, hors périmètre). Réglées dans
l'arène.

### Entrer dans un site d'aventure

Le coup `EnterAdventureSite` atteint une frontière (ennemis révélés). Il vaut désormais la **note du nœud de départ sans
le but de ce site**, plus l'**issue avec la main réelle** contre ses tirages possibles (ou les jetons restés sur le
site), au lieu de `frontier.enemies`. Sans le but de ce site : sinon l'entrée compterait deux fois la même Gloire. Les
autres révélations d'ennemis gardent `frontier.enemies`, comme une ruine face cachée, qui ne dit pas ses ennemis.

Le camp disparaît de deux façons : un site que la main type ne gagne pas n'attire plus ; un site que la main type gagne
attire, et le héros y entre dès qu'une main réelle le gagne. Il peut y attendre un tour ou deux une meilleure main ;
le critère A8 le mesure.

### Seuil d'un combat contre des ennemis connus

Un nœud est **au seuil d'un combat** si des ennemis sont à combattre (`enemies_to_fight`), ou si le combat en cours est
dans sa première phase sans rien de joué (historique vide, aucune carte ni unité engagée) : défi d'un ennemi errant,
provocation, assaut d'un site fortifié à défenseurs visibles. Chaque nœud au seuil, développé, écarté du faisceau ou
arrêté par le budget, offre à son premier coup, si l'issue est positive (fil 7), la valeur

```
note de fin du tour sans le but de ces ennemis + issue avec la main réelle
```

en plus des feuilles que la recherche atteint dans le combat ; le premier coup garde la meilleure. Une fois le combat
engagé, chaque décision du combat est planifiée avec tout le budget, comme avant (c'est le cas forcé du diagnostic,
63 % de victoires). Aucun coup simulé de plus (D12).

### Comportements attendus de l'avenant 2

Tests de `fight.rs` (arcanum-players, `tests/heuristique.rs`), les cartes et ennemis nommés dans le test :

- **C50** — Une carte joue en attaque ou en parade, pas les deux : contre un ennemi d'armure 4 et d'attaque 4, deux cartes
  d'attaque 2 ou de parade 2 gagnent sans parer, avec les Blessures de l'attaque non parée ; quatre cartes gagnent sans
  Blessure (`a_card_attacks_or_blocks`).
- **C51** — Résistance physique : quatre cartes de côté n'atteignent pas une armure de 3 (2 seulement) ; une attaque de
  feu de 3 l'atteint (`resistance_halves_attacks`).
- **C52** — Vif double la parade nécessaire ; Brutal double les Blessures non parées ; Toxique double leur coût ;
  Paralysant : sans parade, seules les attaques à distance comptent (`enemy_abilities_change_the_outcome`).
- **C53** — Fortifié : contre les défenseurs d'une forteresse, une attaque à distance ne vainc pas en phase à distance,
  une attaque de siège qui atteint leur armure vainc sans Blessure ; sans siège, parer puis attaquer en mêlée gagne
  aussi ; doublement fortifié, le siège ne dispense pas de parer (`fortified_limits_the_ranged_phase`).
- **C54** — Dans un donjon ou un tombeau, les unités ne comptent pas ; dans un antre, elles comptent
  (`dungeon_rules_leave_units_out`).
- **C55** — Deux jetons inconnus possibles, d'armure 2 et 8 : une main d'attaque 5 gagne une fois sur deux, pas à coup
  sûr comme contre l'ennemi moyen d'armure 5 (`outlook_averages_the_draws`).
- **C56** — L'effet renforcé ne compte que pour le mana du tour : sans cristal ni jeton, une seule carte renforcée
  (`strong_effects_need_mana`).

Buts, entrée et seuil (`tests/heuristique.rs`) :

- **C57** — La main type est de `hand_limit` cartes : une main de 2 cartes fortes et une pioche de 8 Blessures n'attirent
  pas vers un ennemi d'armure 6, qu'elles atteignaient avec `deck_share` (`goals_use_a_typical_hand`).
- **C58** — Sur un site d'aventure que la main type ne gagne pas, la note de fin du tour est plus haute sur une case vers
  un autre but que sur le site (`unwinnable_site_does_not_hold_the_hero`).
- **C59** — Sur un donjon, avec une main réelle dont l'issue est nettement positive (victoire, peu de Blessures), Normal
  entre ; avec une main qui ne vainc aucun des marron inconnus, il finit son tour sans entrer (`hero_enters_a_site_his_hand_wins`).
- **C60** — L'entrée ne compte pas deux fois le but du site : sa valeur est la note sans ce but plus l'issue
  (`entering_replaces_the_site_goal`).
- **C61** — Au pied d'un ennemi errant que la main réelle gagne, avec un budget trop petit pour finir le combat
  (`max_nodes` 60), Normal le défie ; avec une main qui ne le gagne pas, non (`threshold_values_a_known_fight`).

- **C62** (fil 6, D10 complété) — Entre jumelles, la règle permet de redresser celle qui est liée par Loyauté sans faille ou
  porte une bannière, pas l'inverse (`twins_that_differ_are_readied_one_way_only` ; C49 n'en garde que les cas identique
  et blessé).
- **C64** (D13) — Facile, bruit coupé, vainc comme Normal l'ennemi errant de C40 (`easy_wins_an_easy_fight`).
- **C63** (fil 7, validé par Mathieu le 2026-12-23) — Avec la main réelle, un effet renforcé demande un mana de sa couleur, ou de l'or le jour : un dé, un
  jeton ou un cristal d'une autre couleur n'en renforce aucun (`strong_effects_need_their_color`). Un combat d'issue
  nulle n'est pas une raison de défier (`harmless_draw_is_not_worth_a_challenge`).

**Tests existants touchés** : C39 à C42 (buts de combat : issue et main type ; les mains des tests peuvent changer), et
C41 réécrit (D11) : il devient C53 pour l'issue, et pour le but « sans siège, l'attraction suit l'issue de parer puis
attaquer ; un siège qui suffit l'augmente » (`fortified_site_needs_siege` renommé `fortified_site_without_siege`).

### Critères de l'avenant 2

Mesurés comme A1 à A6 (graines appariées, profil release), avec les oracles et les scripts de la maquette
`maquette/201-diagnostic-gloire` (`examples/diag_sites.rs`, `examples/diag_combats.rs`, `examples/diag/`), que le fil
d'implémentation reprend sans les fusionner :

- **A8** — Conquête en solitaire, Normal, graines 1 à 50 : les tours passés sur un site d'aventure sans y entrer sont au
  plus 10 % des tours (29 % au diagnostic).
- **A9** — Mêmes parties : les ennemis errants voisins refusés que l'oracle gagne avec au plus une Blessure sont au plus
  20 (41 au diagnostic) ; au moins 70 % des combats que Normal engage (sites d'aventure, défis) finissent par une
  victoire ; son score moyen n'est pas sous celui du diagnostic (+15), contre l'entrée à l'aveugle.
- **A3 et A6 inchangés** : le diagnostic estime le gain de 3 à 7 de Gloire (11 à 15, cible 20) ; un seuil manqué revient
  à Mathieu (D4). L'issue d'un but est mémorisée pendant un choix (groupe d'ennemis, main type), comme les trajets.

### Découpage de l'avenant 2

Deux fils successifs sur la branche, Opus effort medium (plan ajouté à `docs/specs/plans/issue-201-joueur-heuristique.md`
par le premier) :

- **Fil 6 — sites** : `fight.rs` (C50 à C56), main type et buts de combat (C57, C58, tests touchés, D11), entrée d'un
  site (C59, C60), `site_rewards`, mémoire et A6 ; mesure intermédiaire de A3 et A8, rapportée à Mathieu.
- **Fil 7 — ennemis errants** : seuil d'un combat (C61), réglage (`combat`, `site_rewards`), mesures A1 à A6, A8 et A9
  (si A9 est manqué, retour à Mathieu sur D12), docs (`architecture.md`, index par notion). Le dernier fil de la spec
  supprime les branches de maquette après la fusion de la PR #325.

Étape confiable à un modèle moins cher : les cas C50 à C56, une fois les signatures de `fight.rs` écrites.

### Notes d'implémentation (fil 6, sites, 2026-12-22)

Précisions de lecture (mana du tour, sorts, éléments) : plan, « Avenant 2 ». Mesures intermédiaires, `site_rewards` à
leurs valeurs de départ, sans réglage, 50 parties de Conquête en solitaire (graines 1 à 50), avant (29476eb) et après, sur
la même machine à 4 cœurs :

| Mesure | Avant | Après | Cible |
|---|---|---|---|
| A3, Gloire moyenne (écart type) | 8,1 (6,0) | **14,9** (9,4) | 20 |
| Score moyen | 14,9 | 27,2 | — |
| A8, tours sur un site d'aventure sans y entrer | 28,8 % | **3,1 %** | 10 % |
| Tours sur place, tous motifs | 52,2 % | 38,5 % | — |
| Entrées dans un site d'aventure, dont avec Gloire | 4, dont 3 | 51, dont 35 (69 %) | 70 % (A9, avec les défis) |
| Ennemis vaincus, unités recrutées par partie | 2,4 et 1,7 | 3,9 et 2,3 | — |
| A5, tous les scénarios, Facile et Normal, 5 parties chacun | — | aucune anomalie | aucune |
| A6, p99 et pire décision (4 parties en parallèle) | 340 ms et 1,17 s | 396 ms et 0,95 s | 250 ms et 1 s |

- **A3** gagne 6,8, le haut de l'estimation du diagnostic (3 à 7) ; la cible de 20 reste manquée, avant le fil 7.
- **A6** : cette machine est plus lente que celle du fil 5 (p99 340 ms pour le même code, contre 255 ms). L'estimation des
  combats prend 3 % du temps ; le reste vient de parties qui vont plus loin (plus d'unités, de cartes et de combats).
- **Tests** : la série courte heuristique (C27) dépassait ses 30 s sur cette machine (21 s avant, 38 s après) ;
  `arcanum-core` passe de `opt-level` 1 à 2 en debug et `arcanum-players` à 2 : 12 s (validé par Mathieu le 2026-12-22). La limite du test est inchangée.
- Non couvert : un site d'aventure dont tous les ennemis sont restés visibles ; y entrer ne révèle rien, c'est un combat
  contre des ennemis connus, donc le seuil du fil 7.

### Notes d'implémentation (fil 7, ennemis errants, 2026-12-23)

- **Seuil** (C61) : la valeur est offerte seulement par un choix pris hors combat, si l'issue est positive. Au premier essai, un
  combat d'issue nulle (tout parer sans vaincre) valait autant que finir le tour, ou plus quand le défi évitait une
  défausse : Normal défiait pour rien. Pour la même raison, un combat ouvert pendant le choix et arrêté par le budget ne vaut
  plus sa note de fin du tour, qui n'en voit pas les Blessures.
- **Couleurs du mana** (C63, ajouté par ce fil, validé par Mathieu le 2026-12-23) : la spec les ignorait. Les défis perdus venaient
  surtout de là (un cristal bleu renforçait une Rage) ; la main réelle compte le mana par couleur, unités comprises. Combats
  gagnés : 65 % sans, 79 % avec (Gloire gagnée dans le tour, avant réglage).
- **Hors du seuil** : une cité, dont l'issue estimée ignore les bonus (MKUE p. 10, *City Assaults* 1), et un défenseur face
  cachée, dont la révélation reste une frontière. Un site d'aventure dont tous les ennemis sont restés visibles y entre.
- **Réglage** de Normal : `combat` 0,5 → 0,8 ; `site_rewards` donjon 5, tombeau 10, antre 2, Sombre Terrier 7,5 (contre 3, 6,
  1 et 4,5). Essayés sur les graines 1 à 50, puis vérifiés sur 100 autres (51 à 150) :

| Poids | Gloire, graines 1 à 50 | Gloire, graines 51 à 150 |
|---|---|---|
| De départ | 17,8 | 16,4 |
| `combat` 0,8 | 19,1 | 18,6 |
| `site_rewards` relevé | 19,2 | 17,4 |
| Les deux (retenus) | 20,0 | **19,9** (écart type 9,2) |

  `combat` 0,3 (17,6) et `site_rewards` divisé par deux (16,2) ne font pas mieux que les poids de départ.
- **Mesures** (release, 4 cœurs, 4 parties en parallèle ; « fil 6 » mesuré de nouveau sur cette machine pour A3 et A6) :

| Critère | Cible | Fil 6 | Fil 7 | Statut |
|---|---|---|---|---|
| A1 Facile contre le hasard, 50 parties par siège | ≥ 90 % | — | 80 % (76 % et 84 %) | manqué (Facile non réglé) |
| A2 Normal contre Facile, 50 parties par siège | ≥ 65 % | — | 99 % (98 % et 100 %) | atteint |
| A3 Conquête en solitaire, Gloire moyenne, graines 1 à 50 | Facile ≥ 8, Normal ≥ 20 | Normal 14,9 | Facile 1,2, Normal **20,0** | atteint de justesse pour Normal ; Facile manqué |
| A4 Coopération éclair, deux Normal, 20 parties | ≥ 15 par siège | — | 15,2 et 13,1 ; réussite non relevée | manqué pour un siège |
| A5 tous les scénarios, 5 parties par configuration | aucune anomalie | aucune | aucune (Facile et Normal) | atteint |
| A6 p99 et pire décision | 250 ms et 1 s | 586 ms et 1,46 s | 518 ms et 1,32 s | manqué, sans surcoût de ce fil |
| A8 Tours sur un site d'aventure sans y entrer | ≤ 10 % | 3,5 % | 3,3 % | atteint |
| A9 Combats gagnés (tous les ennemis vaincus) | ≥ 70 % | 87 % | 70 % (192 sur 274 : défis 79 %, sites 53 %) | atteint de justesse |
| A9 Score moyen | ≥ 15 | 27,2 | 32,9 | atteint |
| A9 Refus que l'oracle gagne avec au plus une Blessure | ≤ 20 | non mesuré (41 au diagnostic) | **48** (sur 261 refus) | manqué |

- **Les 48 refus de A9** : dans 34, le seuil avait déjà donné au défi une valeur positive, et un autre premier coup valait
  plus (1,8 de note de plus en moyenne) : un choix, pas un combat manqué. Dans les 14 autres, l'estimation ne voyait pas de
  victoire ; la recherche a donné une valeur au défi dans 11, aucune dans 3. La part de budget réservée aux combats
  (alternative de D12) ne pourrait donc corriger que ces 14 au plus. Le nombre de refus dépend aussi des occasions, plus
  nombreuses quand le héros va plus loin (261 refus contre 104 au diagnostic) : l'oracle en gagne 18 %, contre 39 %.

### Notes d'implémentation (Facile, D13, 2026-12-23)

Essais en Conquête en solitaire, 50 parties (graines 1 à 50), tous aux poids de Normal :

| Essai | Faisceau, combat, coups | Bruit | Gloire |
|---|---|---|---|
| Une décision à la fois | 8, 64, 4 000 | 2 | 1,1 |
| Budget réduit | 2, 8, 300 | 0 / 1 / 2 | 11,5 / 9,9 / 9,1 |
| Budget moyen | 4, 16, 1 000 | 1 / **1,25 (retenu)** / 2 / 4 | 12,5 / **12,9** / 12,5 / 10,2 |

Le budget réduit atteignait toutes les cibles, mais Normal gagnait 85 % des duels : trop faible pour Mathieu, qui demande 65
à 70 % (D13). Au budget moyen, Normal gagne 62 % (bruit 1), 70 % (bruit 1,25) et 79 % (bruit 2) des duels.

| Critère | Cible | Avant | Après | Statut |
|---|---|---|---|---|
| A1 Facile contre le hasard, 50 parties par siège | ≥ 90 % | 80 % | 100 % | atteint |
| A2 Normal contre Facile, 100 parties par siège | ≥ 65 % ; visé : 65 à 70 % | 99 % | 70 % (67 % et 73 %) | atteint |
| A3 Gloire de Facile en solitaire | ≥ 8 | 1,2 | 12,9 (graines 1 à 50) et 11,4 (51 à 150) | atteint |
| A5 tous les scénarios, 5 parties par configuration | aucune anomalie | aucune | aucune | atteint |

Coopération éclair, deux Facile, 20 parties : 7,1 et 10,6 de Gloire. Temps de réflexion de Facile : p99 57 à 96 ms, pire
décision 0,32 s. À mesurer de nouveau après l'avenant 3, qui change l'exploration et les cités.

## Avenant 3 — Les ordinateurs assaillent les cités (validé, 2026-12-23)

Mathieu a choisi (2026-12-23) d'apprendre les cités aux ordinateurs avant la v0.6.0 : un siège ordinateur ne doit pas
être un poids mort pour l'objectif du scénario. Aujourd'hui, **aucune cité n'est prise, ni même assaillie**, dans les
séries mesurées. Le diagnostic et les essais ci-dessous viennent de la maquette `maquette/201-cites` (jamais fusionnée).

### Ce que corrige l'avenant

1. **L'exploration dit ce que cache la tuile.** La frontière d'`Explore` porte les couleurs des ennemis de la tuile
   révélée (C3 l'acceptait), et la note les compte en négatif. L'ordinateur lit donc un peu la tuile cachée, et refuse
   celles qui portent une cité : une partie sur trois ou quatre en révèle une (17 sur 50, 10 sur 40). C'est aussi contraire à « Information cachée ».
2. **Approcher une cité est noté comme un danger.** Le pas qui révèle ses défenseurs vaut `frontier.enemies`, négatif.
3. **Un assaut n'est jamais estimé.** L'avenant 2 laisse les cités hors du seuil d'un combat, et ne sait juger qu'un combat
   où tous les ennemis tombent. Or un défenseur vaincu le reste d'un assaut à l'autre (MKUE p. 10, *Combat Outcomes*
   1.a et 3.d).
4. **Un but vaut plus que sa réalisation.** `urgency` porte un but de combat ou de cité jusqu'au double de ce que le
   combat rapporte : en fin de manche, le héros garde le but et refuse le coup qui le réalise.
5. **Tout part en parades.** Dans un combat engagé, rien ne dit au faisceau de garder de quoi attaquer.
6. **L'assaut coopératif n'est jamais proposé** : la règle se tait dès que le niveau du héros et de ses unités atteint le
   niveau de la cité ; surtout, deux ordinateurs ne se retrouvent jamais au pied de la même cité.
7. **Le héros est trop faible** : en fin de Conquête en solitaire, niveau 4 et moins de deux unités, contre une cité de
   niveau 5 à trois défenseurs. Même avec une main pleine, posé au pied d'une cité, il ne la prend presque jamais.

### Ce que donne la maquette

Conquête en solitaire, Normal, 40 parties jamais vues pendant les essais (graines 101 à 140) :

| | Code actuel | Maquette |
|---|---|---|
| Gloire moyenne (écart type) | 18,8 (9,0) | **28,6** (14,5) |
| Score moyen | 32,5 | **46,5** |
| Parties qui révèlent une cité | 10 sur 40 | **37 sur 40** |
| Tours finis ou passés à côté d'une cité | 0 | 44 |
| Cités prises | 0 | **0** |
| Temps de réflexion, p99 et pire décision | 443 ms et 1,8 s | **1 630 ms et 8,6 s** |

- **Coopération éclair**, deux Normal, 16 parties (graines 1 à 16) : Gloire 15,6 et 13,9 → 22,5 et 25,6 ; aucune cité
  prise. Une seule l'a été dans les 86 parties jouées avec tous les correctifs (solitaire et Coopération éclair), par un
  héros seul ; deux autres l'ont été pendant les essais de poids.
- **Oracle** (`examples/diag_cites.rs` : le héros est posé au pied d'une cité avec sa vraie main de début de manche) : contre
  **un seul défenseur**, la part habituelle d'un assaut à plusieurs, Normal gagne 14 fois sur 20 (6 sur 47 avant les points
  4 et 5, sur d'autres graines et d'autres poids) ; contre une **cité entière**, 1 fois sur 52 (niveau 3 ; 0 sur 26 au
  niveau 5).
- **Assaut coopératif entre ordinateurs** : la proposition n'a été légale dans aucune des 35 parties jouées en coopération
  avec les correctifs. L'attirance vers un équipier de la maquette ne suffit pas à les réunir.

L'avenant rend donc un ordinateur **utile dans un assaut à plusieurs**, et nettement plus fort ; il ne suffit pas à lui
faire prendre des cités seul (D14).

### Révéler sans crainte

- **Exploration** : une frontière qui contient `Tile` ne porte **que** `Tile` (`frontier_reasons`, arcanum-core) : ni
  ennemis, ni cartes offertes par un monastère, ni fin de partie. Le gain passe par `frontier.tile`, le même pour toutes
  les tuiles. Corrige la « Précision de lecture (fil 1) » du plan, aujourd'hui trop large.
- **Approche** : un déplacement (`MoveHero`, `FollowRoute`) dont la seule raison est `Enemies` vaut la note de la vue de
  départ, figurine sur la case d'arrivée ; `frontier.enemies` ne s'y applique plus. Révéler les défenseurs d'une
  forteresse ou d'une cité voisine ne les fait pas combattre.

### Issue d'un assaut de cité (`heuristic/fight.rs`)

`FightRules` reçoit la **couleur de la cité** ; chaque défenseur prend son bonus (MKUE p. 10, *City Assaults* 1). Pour une
cité, un plan donne un **sort à chaque défenseur** : vaincu au siège, paré et vaincu, paré, vaincu sans être paré, laissé.
Mêmes sources, résistances, parades et Blessures que l'avenant 2 ; une source ne sert qu'une fois. La valeur devient

```
issue = Σ des défenseurs vaincus (Gloire + city_reward / défenseurs restants) − Blessures × |expected_wound|
```

`victoire` ne vaut 1 que si tous tombent. `goals.city_reward` (0 par défaut) est la valeur de la conquête, partagée entre
les défenseurs qui restent : en vaincre un sur trois fait avancer d'un tiers. Au plus quatre défenseurs : tous les plans ;
au-delà, ceux où un défenseur paré est aussi vaincu. La réputation perdue par l'assaut est déjà dans la note du nœud.

**Seuil** : une cité entre dans le « Seuil d'un combat contre des ennemis connus » de l'avenant 2, avec cette issue.

### Buts de cité, et urgence

- Un but de cité vaut `cities × max(0, issue de l'assaut avec la main type) × proximité` de la case voisine la plus proche ;
  il remplace `prêt × proximité`. Défenseurs face cachée : moyenne des tirages (D7).
- `urgency` ne multiplie plus que l'exploration et le recrutement. Un but de combat ou de cité, dont le poids reste ≤ 1,
  ne vaut plus jamais plus que sa réalisation.

### Suite d'un combat engagé

Dans un combat, chaque nœud du faisceau ajoute à sa note l'**issue de la suite** : la même estimation, avec les cartes, les
unités et le mana qui restent, les défenseurs encore debout et la phase en cours (un ennemi paré n'attaque plus ; après
les dégâts, plus aucun ; les points déjà joués comptent). Parer avec toute sa main n'a alors plus la même valeur que
garder de quoi attaquer. Vaut pour tous les combats contre des ennemis, pas pour un combat entre joueurs.

**Coût** : c'est la cause probable du p99 triplé (non profilée). L'issue de la suite est mémorisée pendant un choix
(sources restantes, défenseurs, phase, points), et les plans dominés sont coupés avant d'être calculés.

### Assaut coopératif

Scénarios où il est permis (MKUE p. 13, *Cooperative City Assault* ; specs #197 et #274).

- **Part** : `défenseurs / joueurs`, arrondie au-dessus. Le but de cité vaut la meilleure issue entre l'assaut seul et cette
  part (moyenne des groupes de défenseurs possibles).
- **Rejoindre un équipier** : l'issue de la part est multipliée par un facteur qui croît quand un équipier s'approche de la
  cité, le plus haut quand il est à son pied (`goals.rally`, réglé dans l'arène). Un ordinateur rejoint ainsi un humain
  posté au pied d'une cité, et y reste.
- **Proposer** : si l'issue de sa part avec la **main réelle** est positive ; parmi ces propositions, les parts les plus
  égales, puis la meilleure issue. Remplace la comparaison des niveaux ; `rules.assault_readiness` disparaît.
- **Accepter et renoncer** : inchangés (`assault_min_hand`), pour qu'un humain puisse compter sur l'ordinateur.

### Réglage

Le point de départ est le `normal.ron` de la maquette : `units` 3, `recruitment` 1, `advanced_action` 4, `spell` et `artifact` 5,
`expected_wound` −2, `wound_in_hand` −1, `cities` 0,8, `city_reward` 10. Les poids se règlent dans l'arène (D6), Normal
d'abord ; puis `facile.ron` est mis à jour et son bruit réglé de nouveau pour la cible de D13.

### Comportements attendus de l'avenant 3

Simulateur (`tests/simulateur.rs`, arcanum-core) :

- **C3 réécrit** — `Explore` rend exactement `Frontier([Tile])`, que la tuile du dessus porte des ennemis, un monastère ou
  une cité (`simulator_stops_at_point_of_no_return`).

Joueur heuristique (`tests/heuristique.rs`) :

- **C65** — Deux états identiques, sauf la tuile du dessus (une cité dans l'un, une campagne dans l'autre) : même choix, même
  valeur pour `Explore` (`exploration_ignores_the_hidden_tile`).
- **C66** — À deux cases d'une cité dont la main type vainc un défenseur, Normal fait le pas qui révèle les défenseurs ; ce
  pas vaut la note de la case d'arrivée (`approaching_a_city_is_not_a_threat`).
- **C67** — Bonus de cité : le même défenseur, la même main, l'issue change comme le veut chaque couleur, blanche, bleue,
  rouge et verte (`city_color_changes_the_outcome`) — MKUE p. 10, *City Assaults* 1.
- **C68** — Une main qui vainc un défenseur sur deux a une issue positive (sa Gloire et la moitié de `city_reward`) et une
  victoire de 0 ; hors d'une cité, la même main contre les deux mêmes ennemis a une issue nulle
  (`city_defenders_fall_one_by_one`) — MKUE p. 10, *Combat Outcomes* 1.a et 3.d.
- **C69** — Au pied d'une cité, avec un budget trop petit pour finir le combat (`max_nodes` 60), Normal l'assaille si sa main
  réelle vainc un défenseur, pas si elle n'en vainc aucun (`threshold_values_a_city_assault`).
- **C70** — Une cité qu'aucune main type n'entame n'attire pas (`unwinnable_city_does_not_attract`).
- **C71** — À la dernière manche, au pied d'un ennemi que sa main vainc sans Blessure, Normal finit le combat au lieu de
  garder le but (`hero_takes_what_he_covets`).
- **C72** — En phase de parade, avec une main qui peut parer un des deux défenseurs et le vaincre, ou parer les deux sans rien
  vaincre, Normal garde l'attaque (`blocks_leave_cards_to_attack`).
- **C73** — L'issue de la suite compte les points déjà joués et ignore l'attaque d'un ennemi paré
  (`prospect_reads_the_fight_so_far`).
- **C74** — Proposer un assaut coopératif : oui avec une main qui gagne sa part, même quand le niveau du héros dépasse celui de
  la cité ; non avec une main de Blessures ; parts égales préférées (`cooperative_assault_rules`, C25 réécrit).
- **C75** — Coopération éclair, un équipier au pied d'une cité, le héros à portée et sa part gagnable : Normal finit son tour
  au pied de la même cité, et y reste au tour suivant (`hero_joins_a_teammate_at_a_city`).

**Tests existants touchés** (cinq adaptés dans la maquette, à reprendre) : `note_terms_have_their_sign` (C14 : une cité vaut
par ses défenseurs ; la manche ne change plus sa valeur), `note_reads_opponents_and_team` (C16), `goals_keep_the_best_one`
(C38) et `unwinnable_site_does_not_hold_the_hero` (C58) (les cités de ces tests reçoivent un défenseur),
`cooperative_assault_rules` (C25, voir C74). S'y ajoutent C3, et C11 et C12 (`city_reward`, `rally`, `assault_readiness`).

Ajoutés au fil 9, pour deux défauts vus dans l'arène (validés par Mathieu le 2026-12-23, D15) :

- **C76** — Une proposition refusée n'est pas refaite pendant le tour (`refused_assault_is_not_proposed_again`) — MKUE
  p. 13, 3.c.
- **C77** — L'assaut accepté est mené, même avec une main trop faible pour y gagner : Normal entre dans la cité au lieu de
  jouer toutes ses cartes de côté pour avoir le droit de renoncer (`accepted_assault_is_carried_out`) — D14.
- **C78** — L'issue de sa part se juge une fois payés les 2 points de déplacement de l'entrée
  (`proposal_counts_the_way_in`) — MKUE p. 7, 3.a.
- **C47, complété** — La limite de 20 pas vaut aussi dans les suites que le planificateur essaie
  (`planned_walks_are_capped`) — D9.

### Critères de l'avenant 3

Profil release, scripts et oracle de la maquette (`examples/diag/`, `diag_cites.rs`), repris sans les fusionner.

- **A10** — Conquête en solitaire, Normal, graines 1 à 50 : au moins 70 % des parties révèlent une cité.
- **A11** — Oracle, un seul défenseur d'une cité de niveau 5, 50 assauts : Normal en gagne au moins 60 %.
- **A12** — Mesurés et rapportés, sans seuil (D14) : cités prises, assauts, assauts coopératifs proposés et menés, en
  Conquête en solitaire et en Coopération éclair à deux Normal (50 parties chacune).
- **A3 et A4** — Normal : Gloire d'au moins 20 en solitaire, 15 par siège en Coopération éclair, confirmée sur des graines
  qui n'ont pas servi au réglage.
- **A1, A2 et A5** — mesurés de nouveau ; Normal gagne 65 à 70 % des duels contre Facile (D13).
- **A6** — la cible reste p99 ≤ 250 ms et pire décision ≤ 1 s, déjà manquée (518 ms et 1,32 s au fil 7). L'avenant ne doit
  pas l'aggraver : p99 et pire décision au plus au niveau du commit de départ, sur la même machine. Sinon, retour à Mathieu avec
  les mesures avant de réduire le budget.

### Hors périmètre de l'avenant 3

Garder des cartes d'un tour à l'autre pour un assaut ; se donner rendez-vous entre deux ordinateurs autrement que par
l'attirance ci-dessus ; attaquer une cité tenue par un adversaire ; la déterminisation (v0.7.0).

### Découpage de l'avenant 3

Deux fils successifs sur la branche, Opus effort medium (plan ajouté à `docs/specs/plans/issue-201-joueur-heuristique.md`
par le premier) :

- **Fil 8 — cités** : exploration et approche (C3, C65, C66), issue d'un assaut, buts et seuil (C67 à C70), urgence (C71),
  tests touchés ; mesure intermédiaire de A3, A6 et A10.
- **Fil 9 — combat et coopération** : issue de la suite et son coût (C72, C73, A6), assaut coopératif (C74, C75), réglage de
  Normal puis de Facile, mesures A1 à A6 et A10 à A12, docs. Puis le bilan de fin de spec.

### Notes d'implémentation (fil 8, cités, 2026-12-23)

C3 réécrit et C65 à C71 codés ; tests touchés adaptés comme prévu. `normal.ron` est celui de la maquette, sans réglage ;
Facile ne change que pour `cities` 0,8 et `city_reward` 10 (à régler au fil 9). Précisions de lecture : plan, « fil 8 ».

Mesures (release, 4 cœurs, 4 parties en parallèle, avant et après l'un après l'autre sur la même machine), Conquête en
solitaire, Normal :

| Mesure | Cible | Avant, graines 1 à 50 | Après | Avant, graines 101 à 140 | Après |
|---|---|---|---|---|---|
| A3, Gloire moyenne (écart type) | ≥ 20 | 20,0 (10,0) | **23,4** (10,5) | 18,8 (9,0) | **21,9** (9,2) |
| Score moyen | — | 32,9 | 37,8 | 32,5 | 37,5 |
| A6, p99 | niveau de départ | 371 ms | **324 ms** | 396 ms | **327 ms** |
| A6, pire décision | niveau de départ | 0,94 s | 1,37 s | 1,88 s | 0,80 s |
| A10, parties qui révèlent une cité | ≥ 70 % | 34 % | **78 %** (39 sur 50) | non mesuré | **85 %** (34 sur 40) |
| A12, tours voisins d'une cité ; assauts ; prises | — | 0 ; 0 ; 0 | 50 ; 0 ; 0 | non mesuré | 32 ; 1 ; 0 |

- **A3 et A10** atteints, sur les deux séries. **A6** : p99 sous le niveau de départ, mais au-dessus de la cible de 250 ms ; la
  pire décision passe de 1,88 à 1,37 s sur les 90 parties, mais monte sur les graines 1 à 50 (une décision au-dessus de 1,2 s).
- **Temps** : la première version avait un p99 de 1,4 s et une pire décision de 12,7 s, sans l'issue de la suite, que la spec
  soupçonnait. Deux causes, corrigées à parties identiques : les plans d'assaut recalculés pour chaque main, et l'empreinte
  d'un état qui ignorait les cibles d'une attaque. Le reste du p99 de la maquette est à chercher au fil 9.
- **Presque aucun assaut** : contre une garnison entière, l'issue estimée est négative pour un héros de niveau 4 (cinq cartes,
  armure 3), donc la cité n'attire pas et n'est pas assaillie. C'est ce que mesurait l'oracle de la maquette (1 sur 52) ;
  la part d'un assaut coopératif et l'issue de la suite viennent au fil 9.

### Notes d'implémentation (fil 9, assaut à plusieurs et réglage, 2026-12-23)

C72 à C75 codés, puis C76 à C78 et C47 complété, ajoutés pour des défauts vus dans l'arène. Précisions de lecture : plan,
« fil 9 ».

Mesures (release, 4 cœurs, 4 parties en parallèle, sauf mention contraire ; « avant » : 098b8e8, même machine) :

| Critère | Cible | Avant | Après | Verdict |
|---|---|---|---|---|
| A1 Facile contre le hasard, 50 parties par siège | ≥ 90 % | — | 100 % | atteint |
| A2 Normal contre Facile, 100 parties par siège, graines neuves | 65 à 70 % | — | 66,5 % (68 % et 65 %) | atteint |
| A3 Gloire en solitaire, Normal, graines 1 à 50 ; 601 à 650 (neuves) | ≥ 20 | 23,4 ; — | **41,5** (écart type 10,6) ; 39,8 (13,9) | atteint |
| A3 Gloire en solitaire, Facile, graines 1 à 100 | ≥ 8 | — | 29,4 | atteint |
| A4 Coopération éclair, deux Normal, 50 parties | ≥ 15 par siège | 21,1 et 18,9 | 27,6 et 27,4 | atteint |
| A5 tous les scénarios, 5 parties par configuration | aucune anomalie | — | aucune, Facile et Normal | atteint |
| A6 Conquête en solitaire | 250 ms et 1 s ; au plus le niveau de départ | 355 ms et 1,64 s | **234 ms et 0,58 s** | atteint |
| A6 Coopération éclair | idem | non mesuré seul | 284 et 309 ms, 0,80 s | p99 manqué |
| A10 parties qui révèlent une cité, graines 1 à 50 | ≥ 70 % | 78 % | 68 % (34 sur 50) | manqué d'une partie ; 78 % sur 160 autres parties (125) |
| A11 oracle, un défenseur d'une cité de niveau 5 | ≥ 60 % | — | 84 % (42 sur 50) ; 78 % sur 113 (88) | atteint |

A12, sans seuil (50 parties chacune) :

| Mesure | Solitaire, avant | Solitaire, après | Coopération éclair, avant | Coopération éclair, après |
|---|---|---|---|---|
| Cités révélées (parties) | 39 | 34 | 49 | 50 |
| Assauts seul ; à plusieurs (entrées) | 0 ; — | 7 ; — | 3 ; 0 | 11 ; 9 |
| Défenseurs vaincus | 0 | 7 | non relevé | 15 |
| Cités prises | 0 | **1** | 0 | **2** |
| Assauts proposés ; acceptés | — | — | 0 | 7 ; 5 |

**Réglage de Normal** (Conquête en solitaire ; 50 parties par jeu de poids, puis 100 sur d'autres graines pour les
meilleurs) :

| Poids changés | Gloire (100 parties, graines 251 à 350) |
|---|---|
| Ceux de la maquette | 27,9 |
| `expected_wound` −1,5 | 31,9 |
| `expected_wound` −1 | 34,5 |
| **`expected_wound` −1,5, `exploration` 2,5, `combat` et `cities` 1 (retenu)** | **40,6** |
| les mêmes, `expected_wound` −1 | 40,4 |

Sans effet au-delà du bruit : `frontier.combat` 0 ou −2, `city_reward` 15 ou 20, `units` 4, `level_progress` 5,
`runner_up` 0,5. `exploration` 1,5 donne un peu plus de Gloire (42,9 contre 38,3 sur 60 parties), mais une cité révélée dans
53 % des parties au lieu de 78 % : écarté, l'objectif du scénario passe avant (A10).

**Réglage de Facile** : les poids de Normal, budget inchangé (4, 16, 1 000), seul le bruit change. Normal gagne 80 % des
duels à 3 de bruit, 78 % à 1,25, 64 % à 0,5 (40 parties par siège) ; 0,8 retenu.

- **Temps** : l'issue de la suite est calculée à chaque coup simulé. Ce qui la rend abordable : trajets arrêtés au budget de déplacement, plans gardés d'un coup à l'autre, 40 tirages au plus par garnison,
  empreinte d'un état plus complète. Deux pics restaient : six secondes avec Transe (deux cartes de la défausse, au choix,
  sous le deck : des états comparés un à un) et 4,7 s avec Chant du vent (400 pas gratuits essayés dans une suite).
- **Pic qui reste** : avec Effet maximum en main, une décision peut prendre de 1 à 2,5 s (moteur : chaque coup simulé rejoue les
  répétitions de chaque cible pour savoir si elles sont possibles). Vu sur d'autres graines que celles des critères.
- **Prises de cité encore rares** : un assaut vainc le plus souvent un ou deux défenseurs, qui ne reviennent pas ; la suite
  dépend du tour d'après, que Normal ne prévoit pas (déterminisation, v0.7.0).

## Questions ouvertes

Aucune.

## Décisions (Mathieu, revue de la PR #325)

- **D1 — Simulateur scellé** (Q1, 2026-12-19, après un comparatif avec la déterminisation avancée) : le joueur
  heuristique simule par le simulateur scellé de l'ADR 0011, pas par une déterminisation (#302 reste en v0.7.0). Le
  simulateur se veut une première étape réutilisable par la déterminisation, qui pourra le prolonger au-delà des
  frontières ; c'est une piste, pas une contrainte : la v0.7.0 y repensera librement (Mathieu). Noté dans l'ADR 0011 et
  l'issue #302. Aucun cas modifié (la spec proposait déjà le simulateur).
- **D2 — Deux champs de vue** (Q2, 2026-12-19) : `PlayerView::deck_cards` (pioche triée) et
  `PlayerView::provisional_score` (décompte si la partie finissait maintenant) sont ajoutés. Cas : C9, C10 (inchangés).
- **D3 — Niveaux du menu** (Q3, 2026-12-19) : Facile, Normal, Hasard, dans cet ordre, et Normal par défaut pour un siège
  passé à l'ordinateur ; remplace l'ordre de la spec #200 (D3, Hasard en premier quand il était seul). Cas : C31,
  Interface, Modèle (`AiLevel::ALL`), tests existants touchés (`sieges_ia.rs`).
- **D4 — Seuils d'acceptation** (Q4, 2026-12-19) : A1 à A4 gardés comme cibles ; un seuil manqué après réglage revient
  à Mathieu avec les mesures. Aucun cas modifié.
- **D5 — Coopération dans cette spec** (Q5, 2026-12-19) : pas de spec à part ; ses règles et termes de note sont codés
  au fil 2. Aucun cas modifié.
- **D6 — Retour au cycle spec et TDD** (2026-12-19) : après une phase exploratoire sur Normal, Mathieu reprend le cycle
  habituel par l'avenant 1 ; les poids restent réglés dans l'arène, sans nouvelle validation. Facile est réglé après
  Normal.
- **D7 — Sites cachés dans l'avenant** (Q6, 2026-12-19) : un site d'aventure ou des défenseurs face cachée valent
  d'après les jetons encore inconnus de leurs couleurs, en dernière étape des combats du fil 5. Cas : C42.
- **D8 — Le meilleur but plus une part du deuxième** (Q7, 2026-12-19) : le terme « buts » vaut le meilleur but plus
  `runner_up` × le deuxième, `runner_up` réglé dans l'arène ; la somme de `cities` et `exploration` disparaît. Cas : C38.
- **Avenant 1 validé** par Mathieu le 2026-12-19 (D6 à D8).
- **D9 — Pas du tour** (2026-12-19, issue #327) : contre les allers-retours sans fin des déplacements gratuits, un champ
  de vue `turn_steps` et un plafond de 20 pas par tour pour le planificateur, plutôt qu'un compteur gardé par le joueur
  (une sauvegarde rechargée rejoue la même suite) ou un report au fil 5. Cas : C46, C47.
- **D10 — Redressement entre jumelles** (2026-12-22, issue #328, validé par Mathieu le 2026-12-22) : une règle écarte le redressement
  d'une unité par une unité identique, qui ne change rien, plutôt qu'un plafond par tour comme D9, qui laisserait des
  coups inutiles avant de s'arrêter. Cas : C48, C49. **Complété** au fil 6 (validé par Mathieu le 2026-12-22) : entre
  jumelles qu'une bannière ou Loyauté sans faille distingue, un seul sens de redressement est permis. Cas : C62.
- **D11 — Site fortifié selon le livret** (Q8, 2026-12-22) : une attaque de siège n'est exigée qu'en phase d'attaque à
  distance (MKUE p. 9, 3.a ; p. 10, *Attack Phase* 1.a) ; elle dispense de parer, elle n'est plus une condition de
  l'attraction d'une forteresse ou d'une tour de mage. Remplace la lecture de l'avenant 1. Cas : C41 réécrit, C53.
- **D12 — Ennemis errants : valeur estimée au seuil** (Q9, 2026-12-22) : le premier coup qui ouvre un combat contre des
  ennemis connus vaut au moins l'issue estimée, sans coup simulé de plus, plutôt qu'une part de `max_nodes` réservée aux
  combats, qui pèserait sur A6, déjà à sa limite (p99 255 ms). **Décision révisable** (Mathieu, 2026-12-22) :
  si le résultat ne donne pas satisfaction (A9 manqué au fil 7, ou jugement de Mathieu), on envisage la part de budget
  réservée aux combats, quitte à relever le seuil de A6. Le fil 7 rapporte A9 à Mathieu avec cette alternative. Cas : C61.
  **Confirmée** (Mathieu, 2026-12-23) au vu de A9 : pas de budget réservé.
- **Avenant 2 validé** par Mathieu le 2026-12-22 (D11, D12).
- **D13 — Facile, version réduite de Normal** (2026-12-23) : Facile garde les poids de Normal, avec un faisceau de 4 (16 en
  combat), 1 000 coups simulés et un bruit de 1,25, au lieu d'une seule décision à la fois : à horizon 1, il ne voit jamais
  qu'un combat se gagne en plusieurs coups, et les poids de Normal n'y changent rien (1,1 de Gloire). Mathieu craint un
  Facile poids mort pour les joueurs humains : Normal doit gagner 65 à 70 % des duels, pas 85 %. Cas : C11 réécrit, C64.
- **D14 — Un bon partenaire pour les cités** (Q10, 2026-12-23) : en v0.6.0, Normal révèle les cités, rejoint un humain au
  pied d'une cité et tient sa part d'un assaut coopératif. La prise d'une cité par un ordinateur seul, ou par deux
  ordinateurs, est mesurée et rapportée sans seuil, plutôt qu'exigée : aucun essai ne montre encore qu'un chantier de plus
  (rendez-vous à deux, cartes gardées pour l'assaut, héros plus fort) aboutit. Cas : C74, C75 ; critères A11, A12.
- **Avenant 3 validé** par Mathieu le 2026-12-23 (D14).
- **D15 — Règles ajoutées au fil 9** (2026-12-23) : une proposition d'assaut refusée n'est pas refaite du tour, l'assaut accepté est
  mené, la proposition compte le coût d'entrée dans la cité, et la limite de 20 pas (D9) vaut aussi dans les suites essayées.
  Cas : C76, C77, C78, C47 complété.
- **D16 — Deux cibles manquées de peu, acceptées** (2026-12-23, D4) : A6 en Coopération éclair (p99 de 284 et 309 ms pour 250) et
  A10 (68 % sur les graines 1 à 50 pour 70 %, 78 % sur 160 autres). Aucun cas modifié.
