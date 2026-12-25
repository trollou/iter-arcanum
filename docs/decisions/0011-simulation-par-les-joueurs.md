# 0011 — Simulation par les joueurs automatiques

- Statut : acceptée (2026-12-19), avec la spec #201 Joueur IA heuristique, qui la traduit en comportements.
- Complète l'ADR 0002 (interface des joueurs) : un joueur ne reçoit toujours que sa vue et ses actions légales, plus,
  s'il le demande, un simulateur qui ne rend rien d'autre.

## Contexte

Le joueur heuristique de la v0.6.0 (Epic #199, issue #201) choisit ses coups en essayant des suites de coups du tour sur
une copie de la partie. Mathieu a décidé (2026-12-17) qu'il simule sur le vrai état mais s'arrête au premier événement
qui révèle de l'information cachée ou tire au hasard (`Event::blocks_undo`, spec 024), pour ne jamais tricher ; la
déterminisation (tirer le caché depuis la vue) vient en v0.7.0 avec l'ISMCTS (#302, #303).

Or l'ADR 0002 ne donne à un joueur que sa vue, jamais l'état complet, et le trait `Player` (`request`, `poll`) n'offre
aucun moyen de simuler. Trois voies :

1. donner l'état complet au joueur : simple, mais plus rien n'empêche un joueur de lire la pioche ou les jetons cachés,
   et l'ADR 0002 tombe ;
2. reconstruire un état depuis la vue : c'est la déterminisation de #302, plus coûteuse, prévue pour la v0.7.0 ;
3. un **simulateur scellé** : le moteur garde la copie de l'état et ne rend au joueur que ce qu'il verrait en jouant puis
   en revenant en arrière (MKUE p. 5, *Reverting*).

## Décision

- **Simulateur scellé** dans arcanum-core : `Simulator` et `SimNode` portent une copie de l'état dans un champ privé.
  Un nœud ne rend que la vue et les actions légales du joueur de la décision, et `play(action)`, qui rend un nouveau nœud
  ou une **frontière** : le coup produirait un événement qui bloque le retour en arrière, et la frontière n'en donne que
  la sorte (fin du tour, tuile, ennemis par couleur de pile, cartes, hasard, autre joueur), jamais le contenu. Le hasard
  de la simulation vient d'un générateur jetable, jamais de celui de la partie.
- **Trait `Player`** : deux méthodes à défaut, `simulates()` (faux) et `request_with_simulator(view, legal, simulator)`
  (qui appelle `request`). `GameRunner` ne copie l'état que pour un joueur qui simule. Les joueurs existants ne changent
  pas ; les enveloppes (`Threaded`, `Timed`, `GatedAi`) transmettent.
- Le simulateur ne voit que le joueur de la décision : il ne joue jamais les coups d'un autre joueur ; une décision d'un
  autre joueur termine la suite simulée.
- La fonction `simulate` (copie d'état, pour le MCTS) reste pour les joueurs de la v0.7.0, qui travailleront sur des
  états déterminisés et non sur l'état de la partie.

## Conséquences

- Aucun joueur automatique ne peut lire le caché, quel que soit son réglage : la garantie est dans les types, et un test
  du joueur heuristique vérifie que son module ne nomme jamais `GameState` (spec #201, C26).
- Ce que le simulateur montre est ce qu'un humain peut voir en jouant puis en revenant en arrière : la frontière tombe
  où tombe l'impossibilité de revenir (MKUE p. 5, *Reverting* 2 ; spec 024).
- Coût : une copie de l'état par décision d'un joueur qui simule (1,5 à 4 µs, essai de la spec #201), puis une copie par
  coup simulé ; la vue de chaque nœud domine (50 à 240 µs).
- **Vers la déterminisation** (Mathieu, 2026-12-19) : le simulateur se veut une première étape réutilisable ; en v0.7.0,
  la déterminisation (#302) pourra prolonger la simulation au-delà des frontières, sur des états tirés depuis la vue, le
  simulateur restant la partie exacte en deçà. C'est une piste, pas une contrainte : la v0.7.0 y repensera librement.
- Chaque événement qui bloque le retour en arrière doit avoir une sorte de frontière (`Event::frontier_reason`) : un
  `match` exhaustif l'impose à chaque événement nouveau.

## Complément : la déterminisation (spec #302, validée le 2026-12-24)

- `SimNode::determinize(graine)` rend un `GameState` où tout ce que le joueur ne voit pas est tiré au hasard. C'est le seul état complet qu'un
  joueur peut recevoir : il ne contient plus de secret, et la vraie partie reste scellée.
- Le tirage part de la copie scellée, pas de la vue. La garantie est une propriété testée : deux états qui ne diffèrent que par le caché donnent
  le même état à graine égale.
- Un champ ajouté à l'état doit être classé visible ou caché : le tirage le décompose sans `..`, sinon le code ne compile pas.

## Complément : simuler au-delà des frontières (spec #303, validée le 2026-12-25)

- Les niveaux Difficile et Expert jouent avec `simulate` des états rendus par `determinize`, tous joueurs compris, chacun d'après sa vue de l'état
  tiré. `simulate` engage les combats forcés, comme la boucle de partie.
- Une réflexion peut durer des secondes : le `Simulator` porte un signal d'arrêt (`Interrupt`), et le trait `Player` gagne `cancel()`, sans effet
  par défaut, que la boucle appelle à un retour en arrière. Les enveloppes (`Threaded`, `GatedAi`) le transmettent.
