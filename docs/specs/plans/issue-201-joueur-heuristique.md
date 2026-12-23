# Plan de développement — spec #201 Joueur IA heuristique

- Statut : brouillon (fil moteur et cadre, 2026-12-19), découpage de la spec (trois fils) repris, coupure précisée ci-dessous.
- Spec : [`issue-201-joueur-heuristique.md`](../issue-201-joueur-heuristique.md). Branche : `feature/201-joueur-heuristique`.
- Maquette : `maquette/201-essai-faisceau` (`crates/arcanum-players/tests/essai_201.rs`), reprise pour C5 (positions du
  générateur jetable) et pour la forme du faisceau au fil 2.
- Méthode : celle de `CLAUDE.md` (tests rouges, code minimal, refactor ; `scripts/verifier.sh` vert avant chaque push).

## Découpage en fils

1. **Moteur et cadre** (étapes 1 à 8) : ce fil. Il ajoute aussi un **squelette** de `HeuristicPlayer` (paramètres, graine,
   `simulates()` vrai, premier choix regroupé joué), sans quoi `ai_player`, C13 et C29 n'auraient rien à construire, et
   les libellés et le menu des niveaux (C31), parce qu'`AiLevel::ALL` change l'ordre du menu et casse son test : les deux
   vont ensemble.
2. **Joueur heuristique** (étapes 9 à 13) : note, planificateur, valeurs espérées, règles de décision, séries de parties
   (C14 à C28, L1 à L4, L6). Le squelette de l'étape 6 est remplacé, C13 et C29 restent verts.
3. **Écran, réglage et docs** (étapes 14 à 16) : encart (C32), partie préparée `ordinateur-normal` et vérification à
   l'œil, réglage des poids dans l'arène et mesures A1 à A6 dans la spec, `docs/architecture.md`, glossaire, index par
   notion.

Contrôle des champs de vue (issue privée 130) : l'écran ne lit que `PlayerView::seats` (déjà là, spec #200) ; les deux
champs nouveaux (`deck_cards`, `provisional_score`) servent au joueur heuristique et sont produits par l'étape 3.

## Étapes

| # | Étape | Cas | Rouge attendu | Fichiers | Modèle |
|---|---|---|---|---|---|
| 1 | `Simulator`, `SimNode`, `SimStep`, `FrontierReason`, `Event::frontier_reason` | C2, C3, C4, C6 | squelettes : `play` rend toujours `Frontier(vec![])`, `frontier_reason` rend `None` | `arcanum-core/src/simulator.rs`, `event/*.rs`, `tests/simulateur.rs` | fil principal (correspondance par thème : mécanique) |
| 2 | Trait `Player` (`simulates`, `request_with_simulator`), runner ; enveloppes `Threaded`, `Timed`, `GatedAi` | C1, C7, C8 | le runner n'appelle que `request` ; les enveloppes ne transmettent pas | `player.rs`, `runner.rs`, `threaded.rs`, `arena/play.rs`, `session/ai.rs`, tests | fil principal |
| 3 | Vue : `deck_cards`, `provisional_score` | C9, C10 | champs vides ou par défaut | `view.rs`, `tests/simulateur.rs` | fil principal |
| 4 | `AiLevel::Easy`, `Normal`, ordre du menu, Normal par défaut ; libellés ; empreinte du format | C30, C31 | `AiLevel::ALL` sans les niveaux ; défaut Hasard | `config.rs`, `new_game.rs`, `i18n/*.json`, `format/sauvegarde.yaml`, tests | fil principal |
| 5 | `AiParams`, `facile.ron`, `normal.ron`, validation | C11, C12 | `validate` rend toujours `Ok` | `arcanum-players/src/heuristic/params.rs`, `content/ai/*.ron`, `tests/heuristique.rs` | fil principal |
| 6 | Squelette `HeuristicPlayer`, `ai_player` pour Facile et Normal | C13 | `simulates()` faux | `heuristic/mod.rs`, `lib.rs` | fil principal |
| 7 | Arène : niveaux `easy`, `normal`, `--params`, rapport et rejeu | C29, L5 | `--params` refusé comme argument inconnu ; `config.params` absent | `arena/*.rs`, `tests/arene.rs` | fil principal |
| 8 | Aucun tirage sans frontière, sur la série courte | C5 | — (propriété du moteur, vraie dès l'étape 1 : signalé dans la PR) | `tests/arene.rs` | fil principal |
| 9-13 | Fil 2 : note, note de fin du tour, planificateur, valeur espérée, règles, séries | C14 à C28, L1 à L4, L6 | voir la spec | `heuristic/*.rs`, `tests/heuristique.rs`, `tests/arene.rs` | fil principal |
| 14-16 | Fil 3 : encart, partie préparée, réglage et mesures, docs | C32, A1 à A6 | C32 : libellé de l'encart | `arcanum-ui`, spec, docs | fil principal ; docs par un modèle moins cher |

## Avenant 1 (fils 4 et 5)

Neuf étapes de plus, Opus effort medium, sur la même branche (spec, section Historique : avenant 1).

| # | Étape | Cas | Rouge attendu | Fichiers | Modèle |
|---|---|---|---|---|---|
| 17 | Fil 4 : `SimNode::fingerprint`, `SimNode::same_state` | C35 | squelettes : empreinte constante, `same_state` toujours faux | `arcanum-core/src/simulator.rs`, `tests/simulateur.rs` | fil principal |
| 18 | Fil 4 : doublons écartés par le planificateur avant leur vue, `Plan::duplicates` | C36 | `duplicates` toujours 0 | `heuristic/plan.rs`, `tests/heuristique.rs` | fil principal |
| 19 | Fil 4 : indicateurs de l'arène `enemies_defeated`, `units_recruited`, moyennes, `thinking_p99_us` ; résumé texte | C37 | champs à 0 ou absents | `arena/report.rs`, `arena/play.rs`, `tests/arene.rs` | mécanique, confiable à un modèle moins cher |
| 20 | Fil 4 : coût du coup simulé (refactor sous C5, C6, C14 à C28, guidé par le profil), puis mesure A6 dans la spec | A6 | — (refactor, aucun test nouveau) | `simulator.rs`, `heuristic/*.rs`, spec | fil principal |
| 20b | Fil 4 : pas du tour (`PlayerView::turn_steps`), règle des 20 pas (D9, issue #327) | C46, C47 | champ à 0, règle absente | `view.rs`, `heuristic/rules.rs`, tests | fil principal |
| 21 | Fil 5 : terme « buts », section `goals` d'`AiParams`, fichiers RON | C38, C11, C12 | voir la spec | `heuristic/note.rs`, `params.rs`, `content/ai/*.ron` | fil principal |
| 22 | Fil 5 : estimations de la manche, combats visibles | C39 à C41 | voir la spec | `heuristic/*.rs` | fil principal |
| 23 | Fil 5 : sites cachés (jetons encore inconnus) | C42 | voir la spec | `heuristic/*.rs` | fil principal |
| 24 | Fil 5 : recrutement | C43 à C45 | voir la spec | `heuristic/*.rs` | fil principal |
| 25 | Fil 5 : réglage et mesures A1 à A6, docs (`architecture.md`, index par notion) | A1 à A6 | — | spec, docs | fil principal ; docs par un modèle moins cher |
| 26 | Correctif : redressement entre jumelles (D10, issue #328) | C48, C49 | règle absente | `heuristic/rules.rs`, tests | fil principal |

## Avenant 2 (fils 6 et 7)

Opus effort medium, sur la même branche (spec, section Historique : avenant 2).

| # | Étape | Cas | Rouge attendu | Fichiers | Modèle |
|---|---|---|---|---|---|
| 27 | Fil 6 : issue d'un combat (`Outlook`, `Resources`, `Foe`, `FightRules`) | C50 à C56 | `outlook` rend toujours une issue nulle | `heuristic/fight.rs`, `tests/heuristique.rs` | fil principal (cas confiables à un modèle moins cher) |
| 28 | Fil 6 : buts de combat à la main type, mémorisés pendant un choix ; `estimate.rs` réduit à l'Influence | C57, C58, C41 réécrit, C39 et C42 (mains) | l'estimation de la manche attire encore | `heuristic/goals.rs`, `estimate.rs`, `note.rs` | fil principal |
| 29 | Fil 6 : entrée d'un site d'aventure à la main réelle, `site_rewards` de Normal | C59, C60 | l'entrée vaut `frontier.enemies` | `heuristic/plan.rs`, `goals.rs`, `content/ai/normal.ron` | fil principal |
| 30 | Fil 6 : mesure intermédiaire de A3, A6 et A8, rapportée à Mathieu | A3, A6, A8 | — | spec | fil principal |
| 31 | Fil 7 : seuil d'un combat contre des ennemis connus | C61 | voir la spec | `heuristic/plan.rs` | fil principal |
| 32 | Fil 7 : réglage, mesures A1 à A6, A8, A9 (retour à Mathieu sur D12), docs | A1 à A9 | — | spec, docs | fil principal ; docs par un modèle moins cher |

### Précisions de lecture (fil 6)

- **Mana du tour** : main réelle, les dés encore permis ce tour, les cristaux et les jetons ; main type, combattue à un
  tour à venir, un dé et les cristaux (les jetons disparaissent à la fin du tour).
- **Sorts** : leur effet de base demande aussi un mana ; sans mana, un sort ne compte que de côté. Son effet renforcé, qui
  en demande deux, ne compte pas.
- **Élément d'une source** : la meilleure valeur après résistances et efficacité, élément par élément, contre les
  ennemis du plan ; la main type fait la moyenne de ces valeurs, pas des valeurs imprimées.

## Avenant 3 (fils 8 et 9)

Opus effort medium, sur la même branche (spec, section Historique : avenant 3). Maquette : `maquette/201-cites`.

| # | Étape | Cas | Rouge attendu | Fichiers | Modèle |
|---|---|---|---|---|---|
| 33 | Fil 8 : une frontière `Tile` ne porte que `Tile` ; un pas qui révèle des voisins vaut sa case d'arrivée | C3 réécrit, C65, C66 | la frontière porte les ennemis ; le pas vaut `frontier.enemies` | `arcanum-core/src/simulator.rs`, `heuristic/plan.rs`, tests | fil principal |
| 34 | Fil 8 : issue d'un assaut, bonus de la cité, défenseurs un à un ; `city_reward` | C67, C68, C11, C12 | `FightRules::city` ignoré : victoire ou rien | `heuristic/fight.rs`, `params.rs`, `content/ai/*.ron` | fil principal |
| 35 | Fil 8 : buts de cité à la main type, cités au seuil, urgence réservée à l'exploration et au recrutement | C69 à C71, C14, C16, C38, C58 adaptés | la cité vaut `prêt × proximité`, l'assaut n'a pas de valeur au seuil | `heuristic/goals.rs`, `note.rs` | fil principal |
| 36 | Fil 8 : poids de départ de la maquette, mesure intermédiaire de A3, A6 et A10 | A3, A6, A10 | — | `content/ai/*.ron`, spec | fil principal |
| 37 | Fil 9 : issue de la suite d'un combat, et son coût | C72, C73, A6 | voir la spec | `heuristic/fight.rs`, `plan.rs` | fil principal |
| 38 | Fil 9 : assaut coopératif | C74, C75 | voir la spec | `heuristic/goals.rs`, `rules.rs` | fil principal |
| 39 | Fil 9 : réglage de Normal puis de Facile, mesures A1 à A6 et A10 à A12, docs | A1 à A12 | — | spec, docs | fil principal ; docs par un modèle moins cher |

### Précisions de lecture (fil 8)

- **Résistances d'un assaut** : seules comptent celles des défenseurs à vaincre du plan (avenant 2 : « contre les ennemis
  du plan »), pas celles d'un défenseur laissé ou seulement paré. La maquette comptait celles de toute la garnison.
- **Défenseurs cachés** : `max(0, moyenne des tirages)`, comme la spec l'écrit ; la maquette bornait chaque tirage à 0. Les
  deux lectures donnent les mêmes 50 parties (mêmes nombres de coups, Gloire et score).
- **Ennemi errant provoqué par l'assaut** : estimé comme un défenseur (bonus et part de `city_reward` compris), comme
  l'avenant 2 lui applique les règles du site. Approximation gardée.
- **Temps de réflexion** : les plans d'un tirage ne dépendent pas de la main ; ils sont calculés une fois par choix, triés par
  valeur, et `Limits` écarte sans essai ceux que la main ne peut pas mener (test `limits_never_reject_a_feasible_plan`).
  L'empreinte d'un état (C35) lit aussi les cases du tour, les unités et l'attaque en cours : dix secondes passaient à comparer
  un à un les groupes de cibles d'un même combat.

### Précisions de lecture (fil 9)

- **Suite d'un combat** (`prospect.rs`) : elle prend la place des Blessures attendues de la note, qui venaient des aperçus de
  dégâts ; les deux ensemble les comptaient deux fois. Chaque ennemi vaincu rapporte sa Gloire, comme dans la partie ; hors
  d'une cité, la récompense du site demande de les vaincre tous.
- **Attaque ou parade en cours** : deux lectures comparées, elle réussit (points déduits, sort imposé) ou elle échoue. Une
  parade incomplète ne réduit donc pas les dégâts (MKUE p. 9, *Block Phase*), ce que la maquette supposait.
- **Part acquise** : un défenseur vaincu garde sa part de `city_reward` dans la note jusqu'à la fin du tour ; sans cela, une
  suite la perdait au moment de la gagner.
- **Seuil d'un assaut coopératif** : la part combattue vaut sa fraction de `city_reward`, contre ses seuls jetons.
- **`goals.rally`** : trois valeurs, équipier au pied de la cité (`beside`), par case de plus (`per_hex`), au loin (`far`).
- **Garnison cachée** : au-delà de 40 tirages, 40 pris à intervalles réguliers des plus faibles aux plus forts (A6 ; jusqu'à
  300 tirages de quatre jetons, essayés avec chaque main).
- **Moteur** : les trajets légaux s'arrêtent au budget de déplacement (`routes_within`), et l'empreinte d'un état lit aussi les
  ennemis et le déroulé du combat, les faits du tour, les cristaux et les dés.

## Précisions de lecture (fil 1)

- **Raisons d'une frontière** : une raison par **sorte** d'événement bloquant, dans l'ordre de leur première apparition,
  les événements d'une même sorte réunis (`Enemies` porte toutes les couleurs, `Cards` le total). C'est ce que disent les
  champs `colors` et `count`. **Corrigé par l'avenant 3** (étape 33) : une frontière qui contient `Tile` ne porte que
  `Tile`, sinon elle dit ce que cache la tuile.
- **Sortes** : fermeture du tour, de la manche ou de la partie, annonce de fin de manche, tour passé → `TurnEnd` ; tuile
  posée ou révélée, cité placée → `Tile` ; jetons d'ennemis posés, révélés, invoqués ou piles mélangées → `Enemies` ;
  cartes piochées, tirées, offertes, compétences révélées → `Cards` ; dés, mélanges, jetons de ruines, joueur fantôme →
  `Random` ; combat entre joueurs, assaut coopératif → `OtherPlayer`.
- **C4** : l'assaut d'une forteresse de nuit engage le combat dans la même décision (issue #117) sauf si l'engagement
  révèle le défenseur ; le test joue donc l'assaut (`Continue`) puis « Engager le combat », qui rend la frontière.
- **C5** : vérifié sur la série courte par le générateur jetable `GameRngs::new(0)` autour de `decide`, comme la maquette.

## Précisions de lecture (fil 2)

- **Règles** : `rule(vue, légales, paramètres)` rend `Ruling::Play(indice)` ou `Ruling::Plan { forbidden }` ; les
  actions écartées par une règle (proposer un assaut quand la force seule suffit, renoncer avec des cartes, relances
  d'Appel du mana autres que la sienne) ne sont pas jouées en premier coup par le planificateur.
- **Planificateur** : `plan(racine, paramètres, générateur, écartées) -> Plan { choice, nodes }` ; `nodes` est le
  compteur de C21 et L1.
- **Valeur espérée**, lectures ajoutées après essai : les cartes piochées à la fin du tour ne comptent pas (la main se
  remplit à chaque tour) ; le gain connu d'un coup compte aussi son coût sûr (piller un village : Réputation −1, sinon
  le pillage, frontière, ne coûtait rien).
- **Exploration** : seuls les emplacements libres du plateau de jeu du scénario (`MapShape::allows`).
- **Coût** : la vue calcule une seule fois la décision et les actions légales, le nœud du simulateur garde `deciding`
  (refactor sans changement de comportement), et arcanum-core est compilé en `opt-level = 1` en debug (C27 : 30 s → 5 s
  ; proposé à Mathieu).
- **Qualité de jeu à la fin du fil 2** (à régler au fil 3) : Normal finit la Première reconnaissance (graine 9) avec 1 à
  3 de Gloire seulement. Défauts vus à l'essai : beaucoup de tours finis sans rien faire, le faisceau gardant des suites
  de même note (interagir, jouer des cartes) au lieu des déplacements ; `EndTurn` évalué à la note du nœud de départ
  ignore la carte défaussée.

## Risques repérés

- `GameState` doit être `Send` pour que le simulateur parte dans le fil de `Threaded` : à vérifier à la compilation.
- La vue grossit de deux champs : `vue_json.rs` et les vues construites à la main dans les tests d'écran
  (`..view(…)`, spec : rien à changer).
- `ArenaConfig` gagne un champ : les littéraux des tests de l'arène complètent par `..ArenaConfig::new(…)`.
