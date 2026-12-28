# #201 — Joueur IA heuristique (niveaux Facile et Normal)

- Statut : implémentée (validée par Mathieu le 2026-12-19, puis à chaque ajout : D6 à D16)
- Issue : #201 (Epic #199, milestone v0.6.0)
- Dépend de : spec #200 (trait `Player`, sièges, `ai_player`, `Threaded`), #299 (arène), #300 (choix regroupés),
  #313 (tour de l'ordinateur lisible), 024 (retour en arrière, `Event::blocks_undo`), 060 (tactiques), 063 et 064
  (décomptes), #191, #193, #194, #197, #198 (scénarios à plusieurs, combat entre joueurs, assaut coopératif)
- Livret : MKUE p. 4 (3, tactiques), p. 5 (*Reverting* 1 et 2), p. 8 (*Interacting with Locals* 4), p. 9, 10 et 24
  (combat, *City Assaults*), p. 12 et 13 (combat entre joueurs, *Cooperative City Assault*), p. 18 à 20 (scénarios)
- Crates touchées : arcanum-core (simulateur, trait `Player`, vue, `AiLevel`), arcanum-players (module `heuristic`,
  paramètres RON, arène), arcanum-persistance (empreinte du format), arcanum-ui (niveaux du menu, libellés)
- ADR : [0011 — Simulation par les joueurs automatiques](../decisions/0011-simulation-par-les-joueurs.md)
- Plan : [plans/issue-201-joueur-heuristique.md](plans/issue-201-joueur-heuristique.md)

Texte unique : la spec d'origine et ses trois avenants, fondus à la relecture de la PR #325 (2026-12-23). Il décrit ce que
le code fait ; les numéros des cas (C), des critères (A) et des décisions (D) n'ont pas changé. Le code et le plan citent
encore les avenants : la section Historique dit ce que chacun a apporté.

## Objectif

L'ordinateur gagne deux niveaux, **Facile** et **Normal**, joués par un joueur heuristique qui joue tous les scénarios
existants à n'importe quel siège : Première reconnaissance et Conquête en solitaire, Conquêtes éclair et totale (combat
entre joueurs compris), Coopérations éclair et totale (assaut coopératif compris : proposer, accepter, renoncer). Il juge
une situation par une **note** lue dans sa vue, et choisit son coup en **essayant ses suites de coups** jusqu'à la fin du
tour ou jusqu'au premier point de non-retour, comme un joueur qui joue son tour puis revient en arrière (MKUE p. 5,
*Reverting* 1). Ses réglages sont des données (`facile.ron`, `normal.ron`), remplaçables dans l'arène. Normal bat Facile,
qui bat le hasard, mesuré dans l'arène ; un ordinateur n'est pas un poids mort dans un assaut coopératif (D14).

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
  règle de décision, parce que la plupart révèlent ou tirent au hasard.
- **Combat contre des ennemis** (MKUE p. 9, 10 et 24) : estimé sans être joué (Issue d'un combat). Un site fortifié ne
  limite que la phase d'attaque à distance (MKUE p. 9, 3.a ; p. 10, *Attack Phase* 1.a ; D11).
- **Cités** (MKUE p. 10, *City Assaults* et *Combat Outcomes* 1.a et 3.d) : un défenseur vaincu le reste d'un assaut à
  l'autre ; chacun compte donc pour lui-même.
- **Assaut coopératif** (MKUE p. 13 ; specs #197 et #274) : l'ordinateur propose, accepte et mène sa part.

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
  Les événements d'une même sorte sont réunis (toutes les couleurs, le total des cartes). **Quand un coup révèle
  une tuile, `Tile` est la seule raison rendue** : ses ennemis, son monastère ou sa cité diraient ce qu'elle cache (C3, C65).
- **Trait `Player`** : deux méthodes à défaut, sans effet sur les joueurs existants :
  - `fn simulates(&self) -> bool { false }` ;
  - `fn request_with_simulator(&mut self, view, legal_actions, simulator: Simulator)`, qui appelle `request` par défaut.
  `GameRunner::advance` ne clone l'état que pour un joueur qui `simulates()` ; sinon il appelle `request` comme
  aujourd'hui. Les enveloppes transmettent les deux : `Threaded` (le simulateur part avec la demande dans le fil, il est
  `Send`), `Timed` de l'arène, `GatedAi` de l'écran (`crates/arcanum-ui/src/session/ai.rs`).
- La fonction `simulate` existante (pour le MCTS, ADR 0002) ne change pas.
- **Doublons** : `SimNode::fingerprint() -> u64` et `SimNode::same_state(&self, other: &SimNode) -> bool`. Deux nœuds du
  même joueur dont les états sont égaux, à l'ordre près de la zone de jeu et des jetons de mana (aucune règle ne le lit),
  ont la même empreinte et sont le même état. Ni l'empreinte ni la comparaison ne livrent l'état (ADR 0011).

### Vue (arcanum-core)

Trois champs ajoutés à `PlayerView`, publics pour le joueur lui-même (déductibles de ce qu'il a vu) :

- `deck_cards: Vec<CardId>` : les cartes de sa pioche, **triées** (jamais leur ordre). Le joueur connaît sa pioche par
  différence (cartes possédées moins main, défausse et zone de jeu ; celles sous Provisions y sont depuis la spec #302, C8) ;
  sans ce champ, la note ignorerait les Blessures et
  les bonnes cartes de la pioche.
- `provisional_score: FinalScore` : son décompte si la partie finissait maintenant (`final_score(state, player)`, sans
  les titres qui comparent les joueurs) : Gloire, Hauts Faits, points de conquête ou de cités selon le scénario.
- `turn_steps: usize` : les cases entrées pendant le tour, sans la case de départ ; la retraite le raccourcit comme le
  trajet du tour (spec 052 ; D9).

### Joueur heuristique (arcanum-players, module `heuristic`)

**Fonctionnement simplifié** (pseudo-algorithme ; le détail suit) :

```
à chaque décision (vue, actions légales, simulateur) :
    si une règle couvre cette décision (tactique, assaut, défense…) :
        jouer l'action de la règle                                     # table « Décisions réglées par une règle »
    choix ← choix regroupés des actions légales, sans ceux qu'une règle écarte   # spec #300
    si un seul choix : le jouer
    faisceau ← [racine du simulateur]
    meilleure[c] ← −∞ pour chaque choix c de la racine
    tant que le faisceau n'est pas vide, l'horizon pas atteint, le budget de coups pas épuisé :
        candidats ← []
        pour chaque nœud du faisceau, pour chaque choix regroupé du nœud :
            résultat ← nœud.jouer(choix)                               # sur une copie, rien n'est journalisé
            c ← premier coup de la suite qui mène là
            si résultat = frontière(raisons) :                         # le coup révélerait ou tirerait au hasard
                meilleure[c] ← max(meilleure[c], valeur espérée)       # feuille
            sinon si cet état est déjà atteint à ce niveau : l'écarter
            sinon si la décision suivante n'est plus la mienne :
                meilleure[c] ← max(meilleure[c], note(vue suivante))   # feuille
            sinon :
                si le coup ouvre un combat d'issue estimée positive :
                    meilleure[c] ← max(meilleure[c], valeur au seuil)
                ajouter (nœud suivant, note(vue suivante), c) à candidats
        faisceau ← les beam_width meilleurs candidats hors combat, et les combat_beam_width meilleurs en combat
        les candidats écartés hors combat deviennent des feuilles, à leur note de fin du tour
    si le budget est épuisé : les nœuds restants deviennent des feuilles
    jouer le choix c qui maximise meilleure[c] + bruit uniforme [0, noise)   # à égalité, la suite la plus courte
```

- **`HeuristicPlayer::new(seed, params: AiParams)`** ; `ai_player` le construit pour `AiLevel::Easy` et
  `AiLevel::Normal`, avec les paramètres embarqués du niveau et la graine mêlée au point de reprise (spec #200, C5, C6).
  `simulates()` est vrai. Il ne garde rien d'une décision à l'autre, sauf son générateur : une sauvegarde rechargée
  rejoue la même suite (même version du jeu). Le budget est donc en coups simulés, jamais en temps de réflexion.
- Il ne lit que sa vue et les `SimNode` (le module ne nomme jamais `GameState`, C26). Appelé sans simulateur
  (`request` seul), il joue le premier choix regroupé.

#### Note de situation (`note.rs`)

`note(view, &AiParams) -> f64`, somme pondérée de termes lus dans la vue. Une unité vaut à peu près 1 de Gloire.

| Terme | Lecture dans la vue | Sens |
|---|---|---|
| `score` | `provisional_score.total()` | acquis : Gloire, Hauts Faits (cristaux, Blessures, cartes, unités, Boucliers), conquête, cités |
| `level_progress` | `fame / next_level_fame` (0 au niveau 10) ; dépasse 1 quand le niveau suivant est atteint, jusqu'à la fin du tour | approche du niveau suivant |
| `skill` | `skills` (valeur par compétence, défaut commun) | compétences gagnées |
| `cards` | main, `deck_cards`, défausse, zone de jeu : valeur de chaque carte non-Blessure (par catégorie : action de base, action avancée, sort, artefact ; surcharges par carte) | qualité du deck |
| `wound_in_hand` | Blessures de `hand` | main encombrée (en plus du Haut Fait) |
| `units` | `units` : somme des niveaux, une unité blessée comptée avec un facteur | armée |
| `crystals` | `inventory.total()` | mana en réserve |
| `reputation` | `reputation` | interactions |
| `round_reserve` | cartes non-Blessure de la main et de `deck_cards` | cartes encore jouables cette manche (jouer une carte pour rien la gaspille) |
| buts | section `goals` | ce que le héros cherche à atteindre (ci-dessous) |
| part acquise | ennemis vaincus du combat du tour | leur part de `city_reward`, ou la récompense du site s'ils le sont tous, jusqu'à la fin du tour : sinon une suite la perdrait au moment de la gagner |
| `opponents` | `opponents` (scénarios compétitifs) : la plus haute Gloire adverse, en négatif | rester devant |
| `team` | `opponents` (coopérations) : Gloire des coéquipiers | note de l'équipe |
| `duel_opportunity` | `opponents` à au plus 2 cases, scénario avec combat entre joueurs : Gloire de l'issue (MKUE p. 13, 1.a à 1.c) × `max(0, 1 − taille de main / main de référence)` / `(1 + distance)` | attaquer un héros proche qui a peu de cartes |
| `turn` | `move_points`, `influence_points`, `mana_tokens`, `healing_points`, attaque et parade en cours | ressources du tour, **comptées 0 à la fin du tour** |
| issue de la suite | combat engagé contre des ennemis | ce que le reste du combat peut donner, Blessures à venir comprises (ci-dessous), **comptée 0 à la fin du tour** |

**Note de fin du tour** : la note sans `turn` ni l'issue de la suite (MKUE p. 11, *End of the Turn*).

#### Buts (`goals.rs`)

Le terme vaut **le meilleur but plus `runner_up` × le deuxième** : le deuxième départage deux directions sans faire hésiter
(D8). Un but nul ou négatif ne compte pas. Chaque but vaut `poids de sa sorte × valeur × proximité` :

| Sorte | Case du but | Valeur |
|---|---|---|
| `cities` | voisine d'une cité sans Seigneur, si le scénario permet la conquête | `max(0, issue de l'assaut)` avec la main type, seul ou pour une part (Assaut coopératif) |
| `combat` : ennemis errants visibles (MKUE p. 7, 4.c) | voisine de leur case | `max(0, issue du combat)` avec la main type |
| `combat` : défenseurs visibles ou cachés d'une forteresse ou d'une tour de mage (MKUE p. 8, 1) | voisine du site | idem, avec la récompense du site (`site_rewards`) |
| `combat` : site d'aventure non conquis | le site | idem ; des ruines face cachée ne disent pas leurs ennemis et ne comptent pas |
| `exploration` | d'où explorer un emplacement où la prochaine tuile peut être posée (MKUE p. 7, 5.a et 5.e, et p. 14 ; issue #412), s'il reste des tuiles dans la pioche | 1 |
| `recruitment` (MKUE p. 8, 4.a) | le site où l'unité se recrute | valeur de l'unité moins celle de l'unité renvoyée faute de jeton de commandement libre, × faisabilité (ci-dessous) |

- **Proximité** : `max(0, 1 − coût / reach)`, coût = points de déplacement du trajet le moins cher (`routes_ending_in` : ni
  ennemi errant, ni site fortifié traversé sauf conquis, cité comprise, issue #388 ; jamais la forteresse d'un adversaire,
  où entrer est un assaut). Une pente constante fait valoir chaque pas pareil, même loin.
- **Urgence** : `1 + urgency × manche / manches` multiplie l'exploration et le recrutement, **pas** les combats ni les cités.
  Aucun but ne doit valoir plus que sa réalisation : les poids `combat` et `cities` restent au plus à 1, sinon le héros garde
  le but et refuse le coup qui le réalise (C40, C44, C71).
- **Recrutement** : la meilleure unité des offres qui se recrute à ce site, sur un site où le héros peut interagir (village,
  monastère non incendié, forteresse conquise par lui ou, en coopération, par un allié qui ne s'y trouve pas, tour de mage ou cité conquise par
  n'importe qui, comme le moteur, issue #363 ; rien sur la Réputation X). Valeur d'une unité :
  niveau × `units` × part des manches restantes (`1 − (manche − 1) / manches`). Coût : son Influence moins le bonus de
  Réputation, au moins 0. Influence estimée
  (`estimate.rs`) : celle **d'une main**, car une unité se paie en un tour (issue #435). Pendant le tour, la main et les points
  déjà joués, ou la main suivante si elle promet plus ; en fin de tour, la main suivante seule : les cartes gardées et, pour
  chaque carte à piocher, la moyenne de la pioche (pioche vide, de toutes les cartes : la manche suivante). Plus les unités et
  les compétences prêtes (au tour suivant, celles utilisées ce tour le sont de nouveau) ; la plus grande valeur de chaque carte, au moins 1 de côté. Faisabilité :
  `2 × influence / coût − 1`, entre 0 et 1 : une main qui n'en réunit que la moitié ne vaut rien.
- **Entrée d'un site fortifié** (issue #435) : l'assaut d'une forteresse ou d'une tour de mage commence par une entrée (MKUE
  p. 7, 4.a). Son issue est celle de la main type **moins les cartes qui la paient** (coût de la case / déplacement moyen d'une
  carte, arrondi). Une cité garde la main type entière (non mesuré).

#### Issue d'un combat (`fight.rs`)

Une fonction pure, `outlook(ressources, tirages, règles, enjeux) -> Outlook`, estime un combat **sur un tour, sans le jouer** :
probabilité de victoire, Blessures attendues, et valeur

```
issue = victoire × (Gloire des ennemis + récompense du site) − Blessures × |expected_wound|
```

**Ressources** : des sources jouées chacune une fois, en attaque ou en parade.

- Chaque carte non-Blessure : sa meilleure attaque et sa meilleure parade, effets de base ; de côté, au moins 1 d'attaque et 1
  de parade physiques, jamais en phase à distance (MKUE p. 9, 3.b). Un effet renforcé demande un mana ; le mana va où il gagne
  le plus. Un sort demande un mana dès son effet de base ; son effet renforcé ne compte pas.
- Chaque unité prête et sans Blessure : sa meilleure capacité. **Aucune** dans un donjon ou un tombeau (cartes de site).
- Chaque compétence prête : de même, de nuit dans un donjon ou un tombeau (Règles de Nuit).

**Deux mains** :

- **La main type**, pour un but, combattu à un tour à venir : `n = min(hand_limit, cartes de la main et de la pioche)` sources,
  chacune la moyenne de ces cartes, Blessures comprises (0 partout) ; pioche vide, la moyenne de toutes les cartes du joueur
  (la manche suivante). Mana : un dé et les cristaux, couleurs ignorées.
- **La main réelle**, pour un combat de ce tour : les cartes en main ; les dés encore permis, les cristaux et les jetons,
  chacun ne renforçant qu'une carte ou une unité **de sa couleur**, l'or toutes, le jour seulement (C63).

**Ennemis** : des jetons connus, ou chaque tirage possible des jetons **encore inconnus** d'une couleur (définitions moins
défausses et jetons visibles, D7), pondéré par ses exemplaires. L'issue est la **moyenne des issues des tirages**, pas l'issue
d'un ennemi moyen. Au-delà de 40 tirages, 40 pris à intervalles réguliers des plus faibles aux plus forts. Un ennemi qui
invoque attaque de l'attaque moyenne des jetons marron inconnus.

**Règles prises en compte** (MKUE p. 9, 10 et 24) :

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

1. **Vaincre à distance** : les attaques à distance et de siège utilisables atteignent l'armure de tous les ennemis ; ni parade
   ni Blessure.
2. **Parer puis attaquer**, pour chaque ensemble d'ennemis parés (au-delà de trois ennemis : tous ou aucun) : les sources de
   meilleure parade relative parent chaque ennemi de l'ensemble, sinon le plan est rejeté ; les autres attaquent, victoire si
   elles atteignent l'armure de tous.

Approximations voulues : aucun autre effet de carte (soins, modificateurs), une seule attaque pour tous les ennemis, dégâts au
héros seul.

#### Assaut d'une cité (`assault.rs`)

Chaque défenseur prend le bonus de la couleur de la cité (MKUE p. 10, *City Assaults* 1), et un plan donne un **sort à chacun** :
vaincu au siège, paré et vaincu, paré, vaincu sans être paré, laissé. Jusqu'à quatre défenseurs, tous les plans ; au-delà, ceux où
un défenseur paré est aussi vaincu. Seules comptent les résistances des défenseurs à vaincre.

```
issue = Σ des défenseurs vaincus (Gloire + city_reward / défenseurs restants) − Blessures × |expected_wound|
```

La victoire ne vaut 1 que si tous tombent. Un ennemi errant provoqué par l'assaut est estimé comme un défenseur. Les plans d'un
tirage ne dépendent pas de la main : calculés une fois par choix, puis essayés avec chaque main.

#### Suite d'un combat engagé (`prospect.rs`)

Dans un combat contre des ennemis (pas entre joueurs), chaque nœud ajoute à sa note l'**issue de la suite** : la même estimation,
un sort à chaque ennemi encore debout, avec les cartes, les unités et le mana qui restent, et la phase en cours. Un ennemi paré, ou
dont les dégâts sont assignés, n'attaque plus. L'attaque ou la parade en cours est lue des deux façons, réussie (points déduits)
ou manquée ; une parade incomplète ne réduit pas les dégâts. Hors d'une cité, la récompense du site demande de vaincre tous les
ennemis. Parer avec toute sa main n'a donc pas la même valeur que garder de quoi attaquer (C72).

#### Planificateur (`plan.rs`)

`plan(root: &SimNode, params, rng, forbidden) -> Plan` : l'indice légal joué, les coups simulés (`nodes`), les états écartés
(`duplicates`).

1. Les choix regroupés de la racine (`group_actions`), sans jouer d'abord ceux que les règles écartent. Un seul choix : joué
   sans recherche.
2. **Faisceau** : chaque niveau développe ses nœuds, chaque choix regroupé de chacun par `play` :
   - `Continue(n)` avec `n.deciding()` : candidat pour le niveau suivant, de valeur `note(n.view())` ;
   - `Continue(n)` sans la décision (autre joueur, partie finie) : **feuille**, `note(n.view())` ;
   - `Continue(n)` d'un état déjà atteint **à ce niveau** : écarté avant le calcul de sa vue ; la suite qui l'a atteint la
     première garde sa valeur. Pas d'un niveau à l'autre : retrouvé plus profond par un autre choix de la racine, un état y
     perdrait sa suite ;
   - `Frontier(raisons)` : **feuille**, valeur espérée (ci-dessous).
3. **Niveau suivant** : les `beam_width` meilleurs candidats, et `combat_beam_width` places à part pour les suites en combat,
   dont la Gloire n'entre dans la note qu'à la résolution (C40). À égalité, l'ordre de développement. Les candidats écartés
   deviennent des feuilles, à leur note de fin du tour, sauf en combat ou juste avant.
4. **Arrêt** : à l'horizon (`None` : tout le tour), les candidats deviennent des feuilles à leur note ; quand `max_nodes` coups
   ont été joués, les nœuds restants le deviennent à leur note de fin du tour (en combat, à leur note), sauf ceux d'un combat
   ouvert pendant ce choix, qui ont offert leur valeur au seuil.
5. La valeur d'un choix de la racine est celle de sa meilleure feuille, plus un **bruit** uniforme dans `[0, noise)`. Le plus
   grand l'emporte ; à égalité, la feuille la moins profonde, puis le premier choix regroupé.
6. **Écartés à toute profondeur** : un déplacement au-delà de 20 pas du tour (D9), et renoncer à une part gagnable d'un assaut accepté
   ([#402](issue-402-assauts-perdus.md), C8). Une suite arrêtée avant d'entrer dans la cité d'un assaut accepté ne vaut rien.

**Seuil d'un combat contre des ennemis connus** (D12) : un nœud est au seuil si des ennemis sont à combattre
(`enemies_to_fight`), ou si le combat en cours est dans sa première phase sans rien de joué ; pas si un défenseur est encore face
cachée. Pris hors combat, il offre à son premier coup, si l'issue est positive, la valeur

```
note de fin du tour sans le but de ces ennemis + issue avec la main réelle
```

Vaut pour un défi, une provocation, un site fortifié à défenseurs visibles et une cité. Aucun coup simulé de plus.

**Valeur espérée d'une frontière** : la note du nœud d'où part le coup (note de fin du tour si une raison est `TurnEnd`), plus
la valeur de chaque raison (`frontier` des paramètres ; les cartes piochées à la fin du tour ne comptent pas), plus
`frontier.combat` en plein combat (convocation, dé), plus le **gain connu** du coup : la carte, l'unité, la compétence ou
l'artefact qu'il nomme, ou ce qu'il coûte à coup sûr (piller un village : Réputation ; finir le tour en défaussant :
`round_reserve` par carte non-Blessure, moins ce que coûtait en main chaque Blessure jetée, `wound_in_hand` : le repos,
MKUE p. 6, 7.a, issue #435 ; rien au dernier tour de la manche, où la main retourne dans le paquet ; sur la clairière, la
Blessure retirée du jeu rend aussi ses points au score). Trois exceptions :

- **Entrer dans un site d'aventure** dont les ennemis sont à tirer vaut la note du nœud **sans le but de ce site**, plus l'issue
  avec la main réelle, au lieu de `frontier.enemies` : sinon la même Gloire compterait deux fois. Des ruines face cachée gardent
  `frontier.enemies`.
- **Engager un assaut de nuit** contre un défenseur face cachée se vaut de même, par son issue estimée (spec #358, C9, issue #424).
- **Un déplacement dont la seule raison est `Enemies`** vaut la note de la vue de départ, figurine sur la case d'arrivée : révéler
  les défenseurs voisins ne les fait pas combattre.

#### Assaut coopératif

Dans les scénarios où il est permis (MKUE p. 13, *Cooperative City Assault* ; specs #197 et #274) :

- **Part** : `défenseurs / joueurs`, arrondie au-dessus. Le but de cité vaut la meilleure issue entre l'assaut seul et cette part
  (moyenne des groupes de défenseurs possibles, chacun pour sa fraction de `city_reward`).
- **Rejoindre un équipier** : l'issue de la part est multipliée par `goals.rally` : `beside` quand un équipier est au pied de la
  cité, moins `per_hex` par case de plus, jamais sous `far`. Un ordinateur rejoint ainsi un humain posté au pied d'une cité.

#### Décisions réglées par une règle (`rules.rs`)

Celles où la frontière tombe dès le premier coup et où la valeur espérée ne départage rien. Les autres décisions hors tour
(récompenses de niveau, coups du duel, annonce de fin de manche, bannières) passent par le planificateur, avec le gain connu.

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
| Proposer un assaut coopératif | `ProposeCooperativeAssault` | si sa part se gagne avec la main réelle, une fois payés les 2 points de déplacement de l'entrée (MKUE p. 7, 3.a) ; parts au plus près de l'égalité, puis la meilleure issue ; plus aucune proposition du tour après un refus |
| Répondre à une invitation | `AnswerCooperativeAssault` | accepter si sa part se gagne avec la main réelle ([#402](issue-402-assauts-perdus.md), « Une seule estimation de sa part ») ; sinon refuser |
| Renoncer à l'assaut | `GiveUpCooperativeAssault` | avant d'entrer, si sa part, tirée, ne se gagne pas ou si la main ne permet pas d'entrer ; écarté sinon ([#402](issue-402-assauts-perdus.md), D2) |
| Défense d'un combat entre joueurs | `AttendDuel` | défense complète si la main a au plus `full_defense_hand` cartes non-Blessure, sinon partielle |

Une règle choisit parmi les actions légales ; si aucune ne correspond, le planificateur décide. Deux règles **écartent** des
premiers coups sans choisir, contre des boucles sans fin d'actions gratuites :

- **Pas du tour** (D9, issue #327) : tout déplacement (`MoveHero`, `FollowRoute`) quand `turn_steps` atteint 20.
- **Redressement entre jumelles** (D10, issue #328 ; Compendium, *Silver Units*, Herbalist S1 et S10) : entre deux unités du même
  type, un seul sens est permis, vers la plus utile (liée par Loyauté sans faille, puis porteuse d'une bannière) ; à égalité,
  aucun. Une cible blessée reste permise : elle ne peut pas rendre la pareille.

#### Paramètres et niveaux

`AiParams` (`Deserialize`, `Serialize`, `Clone`), un fichier RON par niveau, **`crates/arcanum-players/content/ai/facile.ron` et
`normal.ron`**, embarqués à la compilation (esprit de l'ADR 0005) et validés par un test. Aucun poids en constante dans le code
(Mathieu, 2026-12-17). Structure :

- `planner` : `horizon` (`Some(n)` ou `None`), `beam_width`, `combat_beam_width`, `max_nodes`, `noise` ;
- `note` : un poids par terme du tableau (`expected_wound` : le coût d'une Blessure estimée), les valeurs des cartes par catégorie
  et leurs surcharges, la valeur d'une compétence et ses surcharges, le facteur d'une unité blessée, la main de référence du duel ;
- `goals` : `cities`, `exploration`, `combat`, `recruitment`, `runner_up`, `reach`, `urgency`, `site_rewards`
  (`Site` → valeur, défaut 0), `city_reward` (la conquête d'une cité, défaut 0), `rally` (`beside`, `per_hex`, `far`) ;
- `frontier` : `tile`, `enemies` (`EnemyColor` → valeur de base et pente par niveau), `cards`, `random`, `other_player`, `combat` ;
- `rules` : `tactics` (`Tactic` → valeur), `full_defense_hand`.

Validation (`AiParamsError`, `thiserror`) : `beam_width` ≥ 1, `max_nodes` ≥ 1, `horizon` ≥ 1 s'il est donné, `noise` ≥ 0 et
fini, `runner_up` dans `[0, 1]`, tout poids fini.

**Niveaux** : les poids se règlent dans l'arène sans nouvelle validation (D6). Facile a les poids de Normal et prévoit moins loin
(D13).

| Paramètre | Facile | Normal |
|---|---|---|
| `horizon` | `None` | `None` (tout le tour) |
| `beam_width`, `combat_beam_width` | 4 et 16 | 8 et 64 |
| `max_nodes` | 1 000 | 4 000 |
| `noise` | 0,8 (en points de note) | 0 |

**`AiLevel`** gagne `Easy` et `Normal` ; `AiLevel::ALL` suit l'ordre du menu : `[Easy, Normal, Random]` (D3). L'empreinte du
format des sauvegardes gagne les deux variantes ; une sauvegarde d'avant (niveau Hasard) se recharge sans changement (C30).

### Arène

- `--seats` et `--level` acceptent `easy` et `normal` ; `--params <siège>=<fichier.ron>` (siège compté de 1, répétable, un siège
  au plus une fois) remplace les paramètres d'un siège Facile ou Normal (D6 de la spec #299). Le rapport le garde
  (`config.params` : une entrée par siège, chemin ou `null`) et la commande qui rejoue une anomalie le reprend.
- **Indicateurs** : `SeatResult` gagne `enemies_defeated` et `units_recruited` (récompenses comprises) ; `SeatStats` gagne leurs
  moyennes et `thinking_p99_us` (99e centile du temps de réflexion par décision). L'issue #333 y ajoute les combats engagés et
  gagnés, les sites d'aventure délaissés, les cités et les décisions de plus d'1 s.

### Essai de faisabilité

Essai du 2026-12-19, sur la branche `maquette/201-essai-faisceau` (jamais fusionnée), profil release, 4 cœurs :

- **Le clone ne coûte presque rien** (1,5 à 4 µs, contre 50 à 240 µs pour la vue) : ni allègement de l'état ni vue plus légère.
- **Aucun tirage sans frontière** : sur environ 120 000 coups simulés avec le générateur jetable, aucun n'a avancé le générateur
  sans produire un événement bloquant ; aucun résultat ne dépend donc du générateur (C5).
- **Frontières au premier coup** : `EndTurn`, `Explore`, `AttackPlayer`, `AttendDuel`, `PrepareCard`, `ManaSearch`,
  `MidnightMeditation`, `RethinkDiscard`, `RemoveTactic`, `AnnounceEndOfRound`, `GainAdvancedAction` toujours ; un combat contre des
  ennemis face visible, jamais : il se simule en entier.

Les oracles qui ont servi au diagnostic (combats, sites, cités), écrits dans deux autres maquettes, sont depuis l'issue #333
dans `arcanum-players` : exécutable `oracle` (`docs/architecture.md`).

### Tests existants touchés

- `crates/arcanum-ui/tests/sieges_ia.rs` : liste des niveaux du menu et niveau par défaut d'un siège passé à l'ordinateur (D3).
- `crates/arcanum-persistance/tests/format/sauvegarde.yaml` : `AiLevel` gagne `Easy` et `Normal`.
- `json_report_has_stable_keys` (`crates/arcanum-players/tests/arene.rs`, spec #299 C13) : `config` gagne `params`.
- Les autres implémentations de `Player` ne changent pas (méthodes à défaut).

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
- **C3** — Frontières : depuis le village, Marche jouée, `Explore` rend exactement `Frontier([Tile])`, que la tuile du dessus
  porte des ennemis, un monastère ou une cité ; `EndTurn` rend une frontière qui contient `TurnEnd` ; aucun nœud n'est rendu
  au-delà (`simulator_stops_at_point_of_no_return`) — MKUE p. 5, *Reverting* 2.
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
- **C35** — Deux cartes jouées dans les deux ordres mènent à deux nœuds de même empreinte et de même état ; jouer une autre
  carte donne un état différent (`transposed_cards_share_state`). Les différences fréquentes (case atteinte par un autre chemin,
  cibles d'une attaque, ordre du deck) changent l'empreinte (`frequent_differences_change_the_fingerprint`).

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
- **C46** — `turn_steps` compte les cases entrées pendant le tour (2 après deux pas), revient à 0 au tour suivant
  (`view_counts_turn_steps`, arcanum-core, `tests/simulateur.rs`).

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
  solitaire, une figurine plus proche d'une cité non conquise et défendue la monte, autant à la manche 5 qu'à la manche 1
  (`note_terms_have_their_sign`).
- **C15** — Ressources du tour : 3 points de Mouvement montent la note, mais pas la note de fin du tour
  (`turn_resources_vanish_at_turn_end`) — MKUE p. 11, *End of the Turn*.
- **C16** — Autres joueurs : en Conquête éclair, la plus haute Gloire adverse baisse la note ; en Coopération totale, la
  Gloire d'un coéquipier la monte ; en Coopération, une cité conquise par un coéquipier ne compte plus dans `cities`
  (`note_reads_opponents_and_team`).
- **C17** — Occasion d'attaque : en Conquête éclair (combat entre joueurs permis), un adversaire de niveau supérieur sur la
  case voisine avec 1 carte en main monte la note plus que le même adversaire avec 5 cartes ; un adversaire de même
  niveau et de moindre Gloire ne la monte pas (aucune Gloire à gagner, MKUE p. 13, 1.c)
  (`duel_opportunity_follows_outcome_fame`).

**Buts**

- **C38** — Deux buts de valeurs a > b : le terme vaut `a + runner_up × b`, pas `a + b`
  (`goals_keep_the_best_one`).
- **C39** — À distance égale, un ennemi errant que la main peut vaincre rend la note plus haute d'une case plus proche ;
  un ennemi que la main ne peut pas vaincre (attaque estimée sous son armure, Blessures attendues lourdes) ne l'attire
  pas (`winnable_enemy_attracts`).
- **C40** — Au pied d'un ennemi errant que la main peut vaincre, Normal le combat plutôt que de finir le tour à côté
  (`adjacent_winnable_enemy_is_fought`).
- **C41** — Défenseurs visibles d'une forteresse : sans attaque de siège, l'attraction suit l'issue de parer puis attaquer ; un
  siège qui suffit l'augmente (`fortified_site_without_siege`) — D11.
- **C42** — Un site d'aventure non conquis vaut d'après les jetons encore inconnus de ses couleurs : retirer les plus
  faibles de la pile (dans la défausse) fait baisser sa valeur (`hidden_defenders_use_unknown_tokens`, D7).
- **C43** — Un village dont l'offre a une unité qui s'y recrute attire un héros qui a l'Influence (d'une main, issue #435) et un
  jeton libre ; pas sans l'Influence, ni si l'unité ne se recrute pas au village (`recruit_site_attracts`).
- **C44** — Sans jeton libre, la valeur est celle de la nouvelle unité moins celle de l'unité renvoyée : une unité moins
  bonne que la plus faible n'attire pas ; au village, avec l'Influence, Normal recrute plutôt que de finir le tour
  (`recruit_counts_disbanded_unit`).
- **C45** — La même unité attire moins à la dernière manche qu'à la première (`recruit_value_fades_with_rounds`).
- **C57** — La main type est de `hand_limit` cartes : une main de 2 cartes fortes et une pioche de 8 Blessures n'attirent
  pas vers un ennemi d'armure 6, qu'elles atteignaient avec la moitié de la pioche (`goals_use_a_typical_hand`).
- **C58** — Sur un site d'aventure que la main type ne gagne pas, la note de fin du tour est plus haute sur une case vers
  un autre but que sur le site (`unwinnable_site_does_not_hold_the_hero`).
- **C70** — Une cité qu'aucune main type n'entame n'attire pas (`unwinnable_city_does_not_attract`).
- **C79** — Issue #435 : une unité qu'une main ne paie pas n'attire pas, même si la manche entière y suffirait
  (`unit_is_paid_with_one_hand_not_with_the_round`) ; une main gardée sans Influence l'éloigne
  (`cards_kept_in_hand_are_not_drawn_again`) ; l'Influence jouée ne compte que pendant le tour
  (`unspent_influence_only_counts_during_the_turn`), la main suivante aussi pendant le tour
  (`next_hand_counts_during_the_turn`) ; on ne pioche que les cartes qui restent (`next_hand_draws_the_cards_left`) ; pioche
  vide, la manche suivante compte (`empty_deck_hopes_for_the_next_round`) ; unités et compétences s'ajoutent
  (`units_and_skills_add_their_influence`) ; une unité offerte attire sans Influence (`free_unit_attracts_without_influence`).
- **C80** — Issue #435 : cinq cartes qui gagneraient contre une forteresse mais dont trois paient l'entrée n'y attirent pas
  (`fortified_site_counts_its_entry`) ; une carte de déplacement en paie plus (`movement_cards_pay_the_entry`) ; chaque site
  garde l'issue de sa propre entrée (`each_site_counts_its_own_entry`).
- **C81** — Issue #435 : l'entrée et l'assaut de nuit retirent le but tel que la note du tour le compte
  (`entries_replace_the_goal_of_the_turn`).
- **C71** — À la dernière manche, au pied d'un ennemi que sa main vainc sans Blessure, Normal finit le combat au lieu de
  garder le but (`hero_takes_what_he_covets`).

**Issue d'un combat** (les cartes et ennemis nommés dans le test)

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
- **C63** — Avec la main réelle, un effet renforcé demande un mana de sa couleur, ou de l'or le jour : un dé, un jeton ou un
  cristal d'une autre couleur n'en renforce aucun (`strong_effects_need_their_color`).
- **C67** — Bonus de cité : le même défenseur, la même main, l'issue change comme le veut chaque couleur, blanche, bleue,
  rouge et verte (`city_color_changes_the_outcome`) — MKUE p. 10, *City Assaults* 1.
- **C68** — Une main qui vainc un défenseur sur deux a une issue positive (sa Gloire et la moitié de `city_reward`) et une
  victoire de 0 ; hors d'une cité, la même main contre les deux mêmes ennemis a une issue nulle
  (`city_defenders_fall_one_by_one`) — MKUE p. 10, *Combat Outcomes* 1.a et 3.d.

**Entrée d'un site, seuil et suite d'un combat**

- **C59** — Sur un donjon, avec une main réelle dont l'issue est nettement positive (victoire, peu de Blessures), Normal
  entre ; avec une main qui ne vainc aucun des marron inconnus, il finit son tour sans entrer (`hero_enters_a_site_his_hand_wins`).
- **C60** — L'entrée ne compte pas deux fois le but du site : sa valeur est la note sans ce but plus l'issue
  (`entering_replaces_the_site_goal`).
- **C61** — Au pied d'un ennemi errant que la main réelle gagne, avec un budget trop petit pour finir le combat
  (`max_nodes` 60), Normal le défie ; avec une main qui ne le gagne pas, non (`threshold_values_a_known_fight`). Un combat
  d'issue nulle n'est pas une raison de défier (`harmless_draw_is_not_worth_a_challenge`).
- **C64** (D13) — Facile, bruit coupé, vainc comme Normal l'ennemi errant de C40 (`easy_wins_an_easy_fight`).
- **C69** — Au pied d'une cité, avec un budget trop petit pour finir le combat (`max_nodes` 60), Normal l'assaille si sa main
  réelle vainc un défenseur, pas si elle n'en vainc aucun (`threshold_values_a_city_assault`).
- **C72** — En phase de parade, avec une main qui peut parer un des deux défenseurs et le vaincre, ou parer les deux sans rien
  vaincre, Normal garde l'attaque (`blocks_leave_cards_to_attack`).
- **C73** — L'issue de la suite compte les points déjà joués et ignore l'attaque d'un ennemi paré
  (`prospect_reads_the_fight_so_far`).
  Les plans gardés d'un nœud à l'autre dépendent aussi de la récompense (`kept_plans_depend_on_the_spoils`, `prospect.rs`).

**Planificateur**

- **C18** — Horizon : combat engagé contre les Rôdeurs, passé en phase d'attaque par l'événement (`skip_to_attack_phase`),
  main `[Détermination n° 1, Marche n° 1, Marche n° 2]`, paramètres de test : poids `score` 1 et `round_reserve` 0,05,
  tous les autres à 0, aucun bruit. Normal (tout le tour, largeur 4) joue Détermination (Attaque 2) en première
  carte, puis une seule Marche de côté (Attaque 1), attaque résolue : Rôdeurs vaincus, +2 Gloire (le moteur déclare
  l'attaque avant ses cartes, spec 031 ; le test vérifie donc la suite jouée, pas le premier coup). Un joueur d'horizon 1
  et de faisceau 1, qui ne voit que la réserve baisser, ne joue ni Détermination ni une Marche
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
- **C33** — Finir le tour en défaussant une carte non-Blessure vaut moins que sans défausse : `round_reserve` par carte
  (`turn_end_discard_costs_round_reserve`).
- **C82** — Issue #435 : une Blessure jetée en se reposant vaut ce qu'elle coûtait en main
  (`wounds_discarded_by_a_rest_leave_the_hand`) ; une carte et quatre Blessures en main, Normal les jette toutes
  (`hero_rests_with_a_hand_of_wounds`).
- **C83** — Issue #435 : au dernier tour de la manche (annoncé par un joueur ou le fantôme) ou de la partie, jeter ses
  Blessures ne vaut rien (`a_rest_is_worth_nothing_on_the_last_turn`) — MKUE p. 11, *Wounds and Healing* 1.c.
- **C84** — Issue #435 : la Blessure jetée sur la clairière rend ses points au score et, prise en main, ce qu'elle y coûtait
  (`a_wound_thrown_on_the_glade_leaves_the_deck`) ; Normal la préfère au repos (`hero_throws_his_wound_on_the_glade`) —
  MKUE p. 11, 4.a.
- **C34** — Une frontière atteinte en plein combat vaut en plus `frontier.combat` (`frontier_in_combat_costs_more`).
- **C36** — Sur une main de deux cartes jouables sans frontière, le planificateur écarte au moins un doublon
  (`Plan::duplicates` ≥ 1), et choisit la même action qu'avec un faisceau assez large pour tout garder
  (`planner_drops_repeated_states`).
- **C65** — Deux états identiques, sauf la tuile du dessus (une cité dans l'un, une campagne dans l'autre) : même choix, même
  valeur pour `Explore` (`exploration_ignores_the_hidden_tile`).
- **C66** — À deux cases d'une cité dont la main type vainc un défenseur, Normal fait le pas qui révèle les défenseurs ; ce
  pas vaut la note de la case d'arrivée (`approaching_a_city_is_not_a_threat`).

**Décisions réglées par une règle** (`heuristique.rs`)

- **C24** — Tactiques : au choix de Jour, la tactique disponible de plus grande valeur dans `rules.tactics` est prise ;
  Faux départ défausse les deux Blessures de `[Blessure, Blessure, Marche n° 1, Détermination n° 1]` et rien d'autre ; Préparation
  prend la carte de plus grande valeur ; Appel du mana (tactique de Nuit) relance le dé or ; Longue Nuit est utilisée quand la
  défausse a une Marche, refusée quand elle n'a que des Blessures (`tactic_rules`) — spec 060, `cartes/tactiques.md`.
  Vol de mana, Méditation nocturne, Provisions et retrait d'une tactique suivent le tableau (`tactic_effect_rules`).
- **C25** — Assaut coopératif (spec #197) : invité, Normal accepte une part qu'il peut gagner et refuse une part perdue ; il ne renonce
  pas à une part gagnable (`cooperative_assault_rules`, réécrit par [#402](issue-402-assauts-perdus.md), C4, C5 et C8) — MKUE p. 13. Défense d'un combat entre joueurs : complète avec au
  plus `full_defense_hand` cartes non-Blessure, sinon partielle (`duel_defense_follows_the_hand`) — MKUE p. 12.
- **C26** — Le module `heuristic` ne lit jamais l'état : aucun de ses fichiers sources ne nomme `GameState`
  (`heuristic_never_names_game_state`, lecture des sources par le test).
- **C47** — À 20 pas du tour, la règle écarte tous les déplacements légaux ; à 19, aucun
  (`moves_capped_per_turn`, `tests/heuristique.rs`) ; la limite
  vaut aussi dans les suites que le planificateur essaie (`planned_walks_are_capped`) — D9.
- **C48** — Avec deux Herboristes, un prêt et un épuisé, Normal finit son tour sans redresser l'un par l'autre
  (`twin_units_do_not_ready_each_other_forever`, `tests/heuristique.rs`).
- **C49** — La règle écarte le redressement d'une unité par sa jumelle dans le même état ; pas si la cible est blessée
  (`readying_an_identical_unit_is_forbidden`).
- **C62** — Entre jumelles, la règle permet de redresser celle qui est liée par Loyauté sans faille ou porte une bannière, pas
  l'inverse (`twins_that_differ_are_readied_one_way_only`).
- **C74** — Proposer un assaut coopératif : oui avec une main qui gagne sa part, même quand le niveau du héros dépasse celui de
  la cité ; non avec une main de Blessures ; parts égales préférées (`cooperative_assault_rules`, C25 réécrit).
- **C75** — Coopération éclair, un équipier au pied d'une cité, le héros à portée et sa part gagnable : Normal finit son tour
  au pied de la même cité, et y reste au tour suivant (`hero_joins_a_teammate_at_a_city`).
- **C76** — Une proposition refusée n'est pas refaite pendant le tour (`refused_assault_is_not_proposed_again`) — MKUE
  p. 13, 3.c.
- **C77** — Remplacé par [#402](issue-402-assauts-perdus.md), C6 à C8 (D2) : un assaut accepté n'est mené que si la part tirée se gagne ; sinon Normal
  renonce sans jouer de carte (`lost_share_is_given_up`, `winnable_share_is_carried_out`).
- **C78** — L'issue de sa part se juge une fois payés les 2 points de déplacement de l'entrée
  (`proposal_counts_the_way_in`) — MKUE p. 7, 3.a.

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
- **C37** — Arène : `enemies_defeated` et `units_recruited` d'un siège égalent les ennemis vaincus et les unités
  recrutées du journal de la partie ; `thinking_p99_us` est présent et au plus `max_thinking_us`
  (`arena_reports_fights_recruits_and_p99`, `tests/arene.rs`).
- **C30** — Sauvegarde : une partie avec un siège Normal sauvegardée puis rechargée garde son niveau ; une sauvegarde
  d'avant la spec (siège Hasard, fichier de `crates/arcanum-persistance/tests`) se recharge
  (`normal_seat_survives_save`, arcanum-persistance).

**Écran** (`crates/arcanum-ui/tests/sieges_ia.rs`)

- **C31** — Menu de nouvelle partie : un siège passé à l'ordinateur propose les niveaux Facile, Normal, Hasard, dans cet
  ordre, avec leurs libellés, et Normal sélectionné (D3) ; choisir Facile met `AiLevel::Easy` dans la configuration
  (`ai_levels_in_new_game_menu`).
- **C32** — Encart : un siège Normal porte « Ordinateur, niveau Normal » (`player.ai` avec `{level}` =
  `ai.level.normal`) (`ai_seat_shows_its_level`).

### Critères d'acceptation

Mesurés par l'arène ou par les oracles, profil release (pas par un test : trop long), sur des graines appariées ; les
sièges des duels sont alternés. Un critère manqué après réglage revient à Mathieu avec les mesures (D4).

- **A1** — Facile contre le hasard, Conquête éclair à 2 : au moins 90 % de victoires.
- **A2** — Normal contre Facile, Conquête éclair à 2 : au moins 65 % ; visé, 65 à 70 % (D13).
- **A3** — Conquête en solitaire : Gloire moyenne d'au moins 8 pour Facile et 20 pour Normal, confirmée sur des graines qui n'ont
  pas servi au réglage ; score moyen de Normal au-dessus de celui de Facile.
- **A4** — Coopération éclair à deux Normal : Gloire moyenne d'au moins 15 par siège.
- **A5** — `arena --scenario all --games 5`, `--level easy` et `--level normal` : aucune anomalie.
- **A6** — Temps de réflexion de Normal : p99 ≤ 250 ms, pire décision ≤ 1 s (4 cœurs).
- **A7** — Hors de la PR : Mathieu joue une partie contre Normal avant de clore la v0.6.0 (issue #201).
- **A8** — Conquête en solitaire, Normal, graines 1 à 50 : au plus 10 % des tours sur un site d'aventure sans y entrer.
- **A9** — Mêmes parties : au plus 20 ennemis errants voisins refusés que l'oracle gagne avec au plus une Blessure ; au moins 70 %
  des combats engagés gagnés ; score moyen d'au moins 15.
- **A10** — Mêmes parties : au moins 70 % révèlent une cité.
- **A11** — Oracle, un seul défenseur d'une cité de niveau 5, 50 assauts : Normal en gagne au moins 60 %.
- **A12** — Mesurés sans seuil (D14) : cités prises, assauts, assauts coopératifs proposés et menés.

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
- Champs de la vue ajoutés : `deck_cards` (triées, jamais l'ordre), `provisional_score` (le décompte du joueur seul) et
  `turn_steps`, tous trois déductibles par le joueur de ce qu'il a vu (D2, D9). Les adversaires n'en voient rien
  (`OpponentView` inchangée).
- Un coup qui révèle une tuile ne dit rien d'elle : sa valeur est la même quelle que soit la tuile (C3, C65).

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

- **Niveaux du menu de nouvelle partie** : Facile, Normal et Hasard dans cet ordre, Normal sélectionné quand un siège passe
  à l'ordinateur (C31 ; `AiLevel::ALL`).
- **Encart du joueur** : « Ordinateur, niveau Facile » ou « Normal » (C32 ; `PlayerView::seats`, `SeatKind::Ai`).
- Rien d'autre ne change : « … réfléchit », « Accélérer », la pause de fin de tour et le tour précédent (specs #200,
  #313) valent pour tous les niveaux.
- **Partie préparée** pour la vérification à l'œil : `ordinateur-normal` (Première reconnaissance, Léa humaine contre un siège
  Normal, début de partie) : choisir une tactique, finir son tour, regarder le tour de l'ordinateur (bandeau, pause,
  tour précédent) ; on y vérifie à l'œil que ses coups ont l'air sensés (déplacement vers un site, combat gagné) et que la
  réflexion ne fige pas l'écran.

### Raccourcis clavier

Aucun.

## Hors périmètre

- Simuler les coups des autres joueurs (modèle d'adversaire) ; transpositions d'un niveau à l'autre du faisceau.
- Budget de réflexion en temps (le budget en coups garde le joueur déterministe).
- Garder des cartes d'un tour à l'autre pour un assaut ; se donner rendez-vous entre deux ordinateurs autrement que par `rally` ;
  attaquer une cité tenue par un adversaire.
- Paramètres sauvegardés avec la partie : une partie rechargée après une mise à jour des fichiers RON joue avec les
  nouveaux paramètres.

## Mesures et réglage

Mesures finales (2026-12-23, release, 4 cœurs, 4 parties en parallèle). Les mesures de chaque étape et les notes de chaque fil
sont dans l'historique de ce fichier (commit e8f69d1).

| Critère | Cible | Mesure | Verdict |
|---|---|---|---|
| A1 Facile contre le hasard, 50 parties par siège | ≥ 90 % | 100 % | atteint |
| A2 Normal contre Facile, 100 parties par siège, graines neuves | 65 à 70 % | 66,5 % (68 % et 65 %) | atteint |
| A3 Gloire en solitaire, Normal, graines 1 à 50 ; 601 à 650 (neuves) | ≥ 20 | 41,5 (écart type 10,6) ; 39,8 (13,9) | atteint |
| A3 Gloire en solitaire, Facile, graines 1 à 100 | ≥ 8 | 29,4 | atteint |
| A4 Coopération éclair, deux Normal, 50 parties | ≥ 15 par siège | 27,6 et 27,4 | atteint |
| A5 tous les scénarios, 5 parties par configuration | aucune anomalie | aucune, Facile et Normal | atteint |
| A6 Conquête en solitaire | 250 ms et 1 s | 234 ms et 0,58 s | atteint |
| A6 Coopération éclair | 250 ms et 1 s | p99 de 284 et 309 ms, pire 0,80 s | p99 manqué, accepté (D16) |
| A8 tours sur un site sans y entrer (avant les cités, non remesuré) | ≤ 10 % | 3,3 % | atteint |
| A9 combats gagnés ; score ; refus gagnables (idem) | ≥ 70 % ; ≥ 15 ; ≤ 20 | 70 % ; 32,9 ; 48 | refus manqués, acceptés (D12) |
| A10 parties qui révèlent une cité, graines 1 à 50 | ≥ 70 % | 68 % (34 sur 50) ; 78 % sur 160 autres parties | manqué d'une partie, accepté (D16) |
| A11 oracle, un défenseur d'une cité de niveau 5 | ≥ 60 % | 84 % (42 sur 50) ; 78 % sur 113 | atteint |

A12 (50 parties chacune) :

| Mesure | Conquête en solitaire | Coopération éclair |
|---|---|---|
| Parties qui révèlent une cité | 34 | 50 |
| Assauts seul ; à plusieurs (entrées) | 7 ; — | 11 ; 9 |
| Défenseurs vaincus | 7 | 15 |
| Cités prises | 1 | 2 |
| Assauts proposés ; acceptés | — | 7 ; 5 |

**Réglage de Normal** (Conquête en solitaire, 100 parties, graines 251 à 350, après un premier tri sur 50) :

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

**À savoir avant de régler de nouveau** :

- Une série de 20 parties est trop bruitée (écart type d'environ 10 de Gloire) ; confirmer sur 100 graines neuves.
- Lire A10 avec A3 : la Gloire seule fait préférer des poids qui n'explorent plus.
- À horizon 1, aucun poids ne sait gagner un combat (1,1 de Gloire avec les poids de Normal) : Facile est réduit par son budget
  et son bruit (D13).

**Limites connues** :

- Effet maximum en main ralentit une décision (moteur : chaque coup simulé rejoue les répétitions de chaque cible pour savoir si
  elles sont possibles). Allégé par l'issue #335 : mêmes coups, pire décision de 1,46 à 0,97 s sur les 16 parties comparées.
- Les prises de cité restent rares : un assaut vainc le plus souvent un ou deux défenseurs, qui ne reviennent pas ; la suite
  dépend du tour d'après, que Normal ne prévoit pas (déterminisation, v0.7.0).
- arcanum-core et arcanum-players sont compilés en `opt-level = 2` en debug, pour que C27 tienne dans ses 30 s.

## Historique

| Étape | Fils | Ce qu'elle a apporté |
|---|---|---|
| Spec d'origine (2026-12-19) | 1 à 3 | simulateur, vue, niveaux, note, planificateur, règles, arène (C1 à C34, A1 à A7, D1 à D5) |
| Avenant 1, « Normal cherche ses buts » (2026-12-19) | 4 et 5 | doublons, indicateurs, terme « buts », pas du tour, jumelles (C35 à C49, D6 à D10) |
| Avenant 2, « Normal estime ses combats » (2026-12-22) | 6 et 7 | issue d'un combat, entrée d'un site, seuil, Facile réduit de Normal (C50 à C64, A8, A9, D11 à D13) |
| Avenant 3, « Les ordinateurs assaillent les cités » (2026-12-23) | 8 et 9 | exploration sans fuite, assaut d'une cité, suite d'un combat, assaut coopératif (C65 à C78, A10 à A12, D14 à D16) |

Écartés en route : la faisabilité d'un combat par `min(1, attaque / armure)` et la force d'une manche entière (avenant 1), qui
faisaient camper le héros sur des sites que le planificateur refusait ; l'approche d'une cité par `prêt × proximité` ; une part de
budget réservée aux combats (D12) ; Facile à une seule décision (D13).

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
  Depuis [#402](issue-402-assauts-perdus.md) (D2), il ne tient sa part que si elle se gagne.
- **Avenant 3 validé** par Mathieu le 2026-12-23 (D14).
- **D15 — Règles ajoutées au fil 9** (2026-12-23) : une proposition d'assaut refusée n'est pas refaite du tour, l'assaut accepté est
  mené, la proposition compte le coût d'entrée dans la cité, et la limite de 20 pas (D9) vaut aussi dans les suites essayées.
  Cas : C76, C77, C78, C47 complété. « L'assaut accepté est mené » est remplacé par [#402](issue-402-assauts-perdus.md), D2.
- **D16 — Deux cibles manquées de peu, acceptées** (2026-12-23, D4) : A6 en Coopération éclair (p99 de 284 et 309 ms pour 250) et
  A10 (68 % sur les graines 1 à 50 pour 70 %, 78 % sur 160 autres). Aucun cas modifié.
