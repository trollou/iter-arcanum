# #426 — Difficile et Expert : juger une position avec un modèle entraîné

- Statut : à valider
- Issue : #426 (Epic #301, milestone v0.7.0)
- Dépend de : #424 (assauts de nuit, à fusionner avant tout entraînement définitif), spec #304 (poids de duel, réglage, garde-fou), #303 (recherche), #358 (campagne)
- Livret : MKUE p. 15 (*Achievements Scoring*) et p. 19 et 20 (scénarios), seulement pour le score que le modèle prédit
- Crates touchées : arcanum-players ; hors crates : `.github/workflows/mesures.yml`, `scripts/`, docs
- Maquette : branche `maquette/426-juge-entraine`, mode d'emploi dans `essais-426/LISEZMOI.md`
- Sans objet : Règles, Actions et événements, Libellés, Interface, Raccourcis clavier

## Objectif

Difficile et Expert préparent mieux la suite de la partie, au lieu de courir après les points du tour. Quand ils comparent plusieurs façons de jouer leur tour, ils
notent la position obtenue avec un **juge entraîné** : une formule apprise sur des parties jouées par l'ordinateur, qui prédit le score final.

Ce n'est pas la solution pour gagner les scénarios à cités : aucun essai n'a donné de victoire. Cet objectif reste celui de l'issue #387.

## Le problème

- Depuis la spec #303, Difficile et Expert jouent quelques tours « dans leur tête » pour chaque suite de coups, puis donnent une note à la position. Cette note est
  une somme de poids réglés à la main, puis par essais (specs #358 et #304). Elle dit ce que vaut une unité ou un sort, mais pas **quand** : une unité recrutée à la
  première manche sert toute la partie, la même à la dernière ne vaut plus que ses points.
- Trois parties gagnées par Claude en ligne de commande (issue #387) montrent que l'écart vient surtout de la **préparation** : replacé au même tour, l'ordinateur
  marque presque autant de Gloire immédiate, mais son héros arrive trop faible à la manche 5.
- Pousser davantage les assauts de cité aide un héros bien préparé (+11,2 ± 2,6 de score en reprenant les parties de Claude à la manche 5) et nuit à celui que Normal
  amène lui-même (-2,9 ± 1,0 en partie complète, 96 parties). La préparation d'abord.

## Essai de faisabilité

Nuit du 27 au 28 décembre 2026, sur `main` avec la spec #304 et une correction d'essai des assauts de nuit (#424). ± : erreur de la moyenne. Toutes les comparaisons
jouent les mêmes graines avec et sans le juge ; seule la note finale des simulations change.

### Où le juge gagne

| Partie | Joueur | Parties | Sans le juge | Avec | Écart |
|---|---|---|---|---|---|
| Conquête en solitaire, premières graines (96000) | Difficile, score | 96 | 79,9 | 86,1 | +6,2 ± 2,7 |
| **Conquête en solitaire, graines neuves (97000)** | **Difficile, score** | **96** | **78,5** | **82,4** | **+3,9 ± 2,2** |
| Les deux réunies | Difficile, score | 192 | 79,2 | 84,3 | +5,1 ± 1,7 |
| | Difficile, Gloire | 192 | 48,6 | 52,1 | +3,5 ± 1,2 |
| Conquête en solitaire, graines 98000 | Expert, score | 64 | 82,2 | 89,1 | +6,9 ± 2,9 |
| Coopération éclair à deux | Difficile, score | 48 | 47,9 | 49,4 | +1,5 ± 2,6 |
| | Difficile, cités prises en tout | 48 | 17 | 12 | non départagé |
| Conquête éclair, avec contre sans, places alternées | Difficile, victoires | 96 | 49 % | 51 % ± 5 | aucun |

- **L'écart à retenir est celui des graines neuves** : les premières ont servi à choisir entre trois modèles, ce qui flatte le gagnant. L'essai d'avant #412 et #424
  donnait +6,3 ± 2,2 (96 parties).
- **Aucune victoire**, et autant de cités prises : 6 parties sur 192 avec une cité, contre 5. Le héros engage plus de combats (11,8 par partie au lieu de 11,0) et en
  gagne plus (10,6 au lieu de 10,0), sans recruter ni explorer davantage.
- **En coopération et en duel, rien de prouvé**, avec un modèle entraîné pour chacun. En coopération, la Gloire monte (+4,4 ± 1,3) mais pas le score, et les cités
  prises semblent baisser, alors qu'elles sont le but.
- **Le calcul coûte 8 % de plus** par partie pour Difficile, 10 % pour Expert, en partie parce que la partie compte plus de tours.

### Quel modèle

Prédiction du score final sur des parties jamais vues, part des écarts expliqués, dernière manche à droite :

| Conquête en solitaire, 480 parties de Normal | Manche 1 | 2 | 3 | 4 | 5 | 6 |
|---|---|---|---|---|---|---|
| Score et temps restant seuls | 5 % | 17 % | 34 % | 52 % | 65 % | 84 % |
| Les mêmes, et la note d'aujourd'hui | 6 % | 18 % | 35 % | 52 % | 66 % | 84 % |
| Toutes les grandeurs | 7 % | 22 % | 36 % | 52 % | 67 % | 86 % |
| Les mêmes, sans celles que calcule l'ordinateur | 6 % | 21 % | 36 % | 52 % | 66 % | 86 % |

Trois modèles, joués en Conquête en solitaire par Difficile sur les graines 96000 (96 parties chacun) :

| Modèle | Score, écart avec la note d'aujourd'hui |
|---|---|
| Premier essai (1 191 parties d'avant #412) | +3,8 ± 2,2 |
| Neuf, toutes les grandeurs (640 parties) | +1,7 ± 2,5 |
| **Neuf, faits de la vue seulement (640 parties)** | **+6,2 ± 2,7** |

- **Les faits suffisent.** Retirer ce que l'ordinateur estime lui-même (force au combat, buts à portée, note d'aujourd'hui) ne coûte rien, ni à la prédiction ni au
  jeu. Le juge ne dépend donc d'aucun poids réglé : changer un poids ne le fausse pas.
- **Bien prédire ne suffit pas pour bien jouer** : le score et le temps restant prédisent presque aussi bien que tout le reste, mais ne disent pas quoi préparer.
  Seules des parties complètes départagent deux juges.
- **Un réseau de neurones ne prédit pas mieux** (issue #387 : 53 % contre 59 % des écarts expliqués, 1 200 parties, avec le détail des cartes), et demanderait bien
  plus de parties.
- Exemple de ce que le modèle a appris : un jeton de commandement vaut 3,2 points avec cinq manches devant soi, 0,1 à la fin ; un point d'Armure, 1,9 puis rien.

## Modèle

### Le juge

- **Ce qu'il prédit** : le score final du joueur (MKUE p. 15), à partir de sa vue à la fin d'une simulation.
- **Formule** : `score provisoire + constante + somme des (a + b × temps restant) × grandeur`. Le temps restant se compte en manches, la manche en cours pour la part
  du deck et de la main (ou du deck du fantôme) qui reste. C'est `b` qui dit qu'une unité vaut plus tôt que tard.
- **Grandeurs** : une quarantaine de **faits** lus dans la vue, jamais une estimation de l'ordinateur (forces, buts, note) :
  - **temps** : manche, cartes du deck et de la main, Jour ou Nuit, dernier tour annoncé ;
  - **héros** : score provisoire, Gloire, Gloire jusqu'au niveau suivant, niveau, Armure, limite de main, jetons de commandement, Réputation, compétences ;
  - **cartes et unités** : Blessures (toutes, en main), actions avancées, sorts, artefacts, nombre de cartes, cristaux ; unités, somme de leurs niveaux, celle des
    unités prêtes, unités blessées ;
  - **plateau** : jetons Bouclier, tuiles restantes (campagne, royaume), ennemis errants et défenseurs face cachée (à trois cases, à six, en tout), cités révélées et
    prises, défenseurs de cité vaincus, distance à la cité la plus proche, niveaux des cités à prendre.
- **Partie finie dans la simulation** : pas de prédiction, le score final réel.
- **Fin de la simulation** : elle va jusqu'au début de la décision suivante, récompenses de fin de tour choisies comprises, au lieu de s'arrêter à la fin du tour :
  une carte gagnée se voit dans la note.
- **Fichier** : `crates/arcanum-players/content/ai/juge.ron`, embarqué. Il nomme chaque grandeur avec ses deux coefficients, et garde en tête la date, le nombre de
  parties et le commit de l'entraînement.

### Où il sert

| Partie | Juge de Difficile et d'Expert |
|---|---|
| Conquête en solitaire | Le juge entraîné (Q1) |
| Coopération éclair et totale | La note d'aujourd'hui, avec les poids de campagne (spec #358) |
| Conquête éclair et totale, avec adversaires | La note d'aujourd'hui ; pour Expert, avec ses poids de duel (spec #304) |
| Première reconnaissance | La note d'aujourd'hui |

- **Il ne remplace que la note finale d'une simulation.** Les suites proposées, les quatre stratégies et les joueurs simulés gardent leurs poids : ceux de Normal, de
  la campagne (spec #358) ou de duel (spec #304). Les deux travaux se complètent : les poids disent quoi essayer, le juge dit ce qui a le mieux tourné.
- **Facile et Normal** ne cherchent pas et ne changent pas. Leur donner le juge le ferait calculer à chaque coup essayé, ce qui n'a pas été mesuré.

### L'entraînement

Un exécutable `train` d'arcanum-players, sur le modèle de `tune` (spec #304), sans Python ni dépendance nouvelle :

```
cargo run --release -p arcanum-players --bin train -- --plan scripts/entrainement/solitaire.ron --seed 1 --out sommes-1.ron
cargo run --release -p arcanum-players --bin train -- --merge sommes-1.ron --merge sommes-2.ron
```

- **Plan** (RON) : scénario, joueurs (niveau, paramètres, juge éventuel), nombre de parties et poids de ces parties dans l'apprentissage.
- **Une partie** donne une ligne par tour joué : les grandeurs au début du tour, et le score final de la partie.
- **Régression linéaire régularisée** (ridge) : elle n'a besoin que de sommes, qui s'additionnent d'une machine à l'autre. Un lot n'écrit donc que ses sommes, et
  `--merge` résout le système une fois. La force de la régularisation est choisie par validation croisée, cinq groupes de **parties** entières, jamais de tours d'une
  même partie des deux côtés.
- **Deux générations** : d'abord des parties de l'ordinateur sans juge, puis des parties du joueur qui a ce premier juge, dix fois plus lourdes par tour. Dans
  l'essai : 480 parties de Normal (planificateur réduit), puis 160 de Difficile allégé.
- **Graines** : à partir d'un milliard, comme le réglage de la spec #304, dans une plage à part. Une série de mesure n'y touche pas.
- **Où** : « Mesures » gagne une entrée `train` (le plan ; vide, rien ne change), jouée par les huit machines comme `tune`. Le job « Bilan » écrit le modèle dans son
  journal, avec la part des écarts expliqués à chaque manche.

### Quand réentraîner

Le juge apprend de parties jouées avec les règles et l'ordinateur du moment. Ses grandeurs ne dépendent d'aucun poids, mais ses coefficients reflètent la façon de
jouer de l'ordinateur. Il se périme donc lentement, sans erreur visible. Le garde-fou du lundi (spec #304) signale une baisse ; le réentraînement se fait alors, ou à
chaque version `X.Y.0` qui change une règle ou l'ordinateur, avec les mêmes plans. L'ancien fichier reste si le nouveau ne marque pas mieux sur des graines neuves.

### Banc d'essai rapide

Faire finir à l'ordinateur les trois parties gagnées par Claude (`docs/reference/parties/`) depuis le début d'une manche donne un premier signal, un peu plus précis
que des parties entières (36 fins de partie : erreur de 2,7 au lieu de 4 environ). Essai avec Difficile, 12 fins de partie par ligne :

| Reprise à la manche | Sans le juge | Avec | Écart |
|---|---|---|---|
| 3 | 103,8 | 111,9 | +8,2 ± 4,8 |
| 4 | 116,4 | 117,2 | +0,8 ± 4,0 |
| 5 | 121,9 | 124,2 | +2,2 ± 5,4 |

Claude finit ces mêmes parties à 183 en moyenne. Le banc ne porte que sur trois parties et un héros déjà bien préparé : il sert à écarter vite une mauvaise idée,
jamais à prouver un gain (issue #387 : un réglage y gagnait 11 points et en perdait 3 en partie entière). Il reste donc un outil d'essai de la maquette (`suite.rs`),
sans entrer dans le dépôt.

### Ce que la maquette apporte

Le calcul des grandeurs, le branchement dans `rollout.rs` et la fin de simulation (`judge.rs`), les plans des parties, et la formule de la régression
(`essais-426/fit.py`, à réécrire en Rust). **Ne pas reprendre** : le modèle lu dans un fichier JSON à l'exécution, l'enregistrement par variable d'environnement, ni
la correction de nuit, qui vient de #424.

## Comportements attendus

**Le juge**

- **C1** — `juge.ron` se lit et nomme chaque grandeur une fois ; une grandeur inconnue, absente ou en double, ou un coefficient non fini, est refusé avec son nom
  (`embedded_judge_is_valid`, `invalid_judges_are_refused`).
- **C2** — Avec un modèle écrit à la main (constante 2, une unité : 1 + 3 × temps restant, le reste à 0), deux vues identiques sauf une unité de plus diffèrent de 1
  + 3 × temps restant : plus au début de la partie qu'à la fin (`a_unit_is_worth_more_early`).
- **C3** — Partie finie dans la simulation : la valeur est le score final, sans prédiction, constante comprise (`finished_game_is_scored_not_predicted`).
- **C4** — Un tour simulé qui laisse une récompense à choisir (action avancée d'un niveau gagné) : la carte choisie est dans la position jugée
  (`judged_position_includes_turn_rewards`). Avec la note d'aujourd'hui, la simulation s'arrête où elle s'arrête aujourd'hui (`announcing_the_round_end_is_a_turn`,
  inchangé).
- **C5** — Conquête en solitaire : Difficile et Expert notent leurs simulations avec le juge. Coopérations, conquêtes avec adversaires et Première reconnaissance,
  seul ou à plusieurs : avec la note d'aujourd'hui (`judge_only_scores_solo_conquest`).
- **C6** — En Conquête en solitaire, les suites comparées et les joueurs simulés sont les mêmes avec et sans le juge (`judge_does_not_change_the_contenders`).
- **C7** — Facile et Normal jouent les mêmes coups qu'avant la spec (`normal_ignores_campaign_weights`, étendu à la version d'avant par A4).
- **C8** — Deux états identiques sauf le caché (pioches, tuiles, jetons face cachée) donnent les mêmes grandeurs (`features_ignore_hidden_information`) et la même
  suite de coups en Conquête en solitaire (`search_ignores_hidden_information`, étendu à ce scénario).

**L'entraînement**

- **C9** — Un plan sans partie, d'un poids nul ou négatif, ou dont un fichier de paramètres ou de juge manque, est refusé avec le champ en cause ; les plans du dépôt
  sont valides (`invalid_training_plans_are_refused`, `repository_training_plans_are_valid`).
- **C10** — Même plan, même graine : mêmes sommes avec un fil de calcul ou quatre (`training_does_not_depend_on_threads`).
- **C11** — Deux lots réunis donnent le même modèle que les mêmes parties en un seul lot, aux arrondis près ; des lots qui n'ont pas les mêmes grandeurs sont refusés
  (`merged_batches_match_one_run`).
- **C12** — Des positions fabriquées par une formule connue, avec un peu de bruit : l'entraînement retrouve ses coefficients (`training_recovers_a_known_formula`).
- **C13** — Une grandeur qui ne varie jamais dans les parties reçoit un coefficient nul, sans erreur (`constant_features_get_no_weight`).
- **C14** — Tous les tours d'une partie sont dans le même groupe de la validation croisée (`cross_validation_splits_whole_games`).
- **C15** — Une partie finie par une anomalie n'entre pas dans les sommes ; elle est comptée, avec sa graine (`anomalous_games_are_not_learned`).
- **C16** — Les graines d'entraînement n'en partagent aucune avec celles du réglage (`tune`), ni entre deux machines, ni entre deux générations ; une série de mesure
  les refuse déjà (spec #304, C8) (`training_seeds_are_reserved`).

### Critères mesurés

Sur la version finale, après la relecture, contre le `main` de départ (« Mesures », entrée `reference`), graines 100000 et suivantes, jamais vues par l'essai ni par
l'entraînement.

- **A1** — Difficile, Conquête en solitaire, 400 parties : score supérieur d'au moins deux erreurs, et d'au moins 3 points. L'erreur attendue est de 1,2 (écart type
  des différences dans l'essai : 24).
- **A2** — Expert, Conquête en solitaire, 200 parties : score au moins égal à celui d'avant, à l'erreur près (+6,9 ± 2,9 dans l'essai).
- **A3** — But du scénario, sur ces parties : part des parties avec une cité prise pas plus basse qu'avant, à l'erreur près ; cités découvertes et victoires
  mesurées, sans seuil (#387).
- **A4** — Rien d'autre ne bouge : en coopération, en duel et pour Facile et Normal, vingt parties par scénario, mêmes graines, donnent exactement les mêmes
  résultats qu'avant.
- **A5** — Attente d'un tour en Conquête en solitaire, 99e centile, deux fils de calcul, même machine : au plus 20 % de plus qu'avant, pour Difficile et Expert.
- **A6** — Ce que le juge a changé : combats engagés et gagnés, unités, cartes gagnées, tuiles, Blessures, tours, avant et après sur les mêmes graines, et trois
  parties tracées relues, dont une perdue de beaucoup. Un modèle peut exploiter un défaut du moteur, comme un réglage (spec #304).
- **A7** — Une fois A1 atteint, l'assaut de cité cherché à part (issue #387, « examen ») est remesuré avec Difficile sur 200 parties, sans l'ajouter au jeu : le
  résultat va dans #387.

Si A1 est manqué, le juge n'est pas branché : la PR livre l'outil et le résultat, et la spec revient devant Mathieu.

### Tests existants modifiés

| Test (`crates/arcanum-players`) | Changement |
|---|---|
| `search_ignores_hidden_information` (`tests/recherche.rs`) | Joue aussi une Conquête en solitaire (C8) |
| `whole_search_uses_campaign_weights` (`src/search/mod.rs`) | Aucun changement de sens : son scénario est une Coopération éclair, sans juge (C5) |
| `hard_plays_every_scenario` (`tests/recherche.rs`) | Aucun changement : il couvre le juge en Conquête en solitaire, sans anomalie |

Une suite de coups figée de Difficile ou d'Expert en Conquête en solitaire changerait : le signaler dans la PR.

## Cas limites et refus

- **L1** — Partie sauvegardée en Conquête en solitaire avec la version d'avant : elle continue avec le juge. Rien n'est sauvegardé de lui.
- **L2** — Recherche interrompue : comme aujourd'hui, sa valeur ne sert pas (spec #303, C8).
- **L3** — Bac à sable : pas une Conquête en solitaire, la note d'aujourd'hui reste.
- **L4** — Position très différente de celles de l'entraînement (deux cités prises, niveau 10) : la formule reste définie mais peut se tromper. Elle ne sert qu'à
  comparer des suites d'un même tour, et la marge d'une erreur type (spec #303, C13) reste.
- **L5** — Lot d'entraînement interrompu par la limite de temps de GitHub : ses sommes sont écrites à chaque dixième, comme le réglage (spec #304, L1).

## Interactions avec l'existant

| Point | Question | Cas |
|---|---|---|
| Nombre de joueurs | Seul en Conquête : le juge ; ailleurs : rien ne change | C5, A4 |
| Poids de campagne et de duel (#358, #304) | Ils proposent et simulent toujours les suites ; seule la note finale change, en solitaire | C6 |
| Garde-fou du lundi (#304) | Ses lignes `seul-difficile` et `seul-expert` surveillent le juge ; la hausse de cette spec ne déclenche rien | — |
| Classement (#304) | Joué en duel : inchangé | A4 |
| Sauvegarde | Aucun champ ajouté | L1 |
| Temps de calcul | Une évaluation par simulation, moins chère que la note ; des parties un peu plus longues | A5 |
| CI | Aucun test ne joue de longue série ni n'entraîne sur de vraies parties | C10 à C15 |

Non concernés : retour en arrière, tutoriel et explications.

## Information cachée

La vue ne gagne aucun champ, et le juge ne lit qu'elle : C8.

## Glossaire et documents

- **Glossaire** : « Juge entraîné » (formule apprise qui prédit le score final d'une position, `arcanum_players::search::Judge`), « Grandeur » (fait de la vue que
  lit le juge) et « Entraînement » (`train`, `scripts/entrainement/`), ajoutés dans cette PR.
- **À mettre à jour par le fil d'implémentation** : `docs/architecture.md` (module du juge, `train`), `docs/ci.md` (entrée `train`), `docs/release.md`
  (réentraînement), le commentaire d'en-tête de `difficile.ron` et `expert.ron`.

## Hors périmètre

- **Gagner les scénarios à cités** : issue #387.
- **Coopération et duels** : le même juge, entraîné pour eux, n'y gagne rien aujourd'hui (essai). À reprendre avec une idée nouvelle ; l'outil le permet, avec un
  autre plan.
- **Donner le juge à Normal**, ou s'en servir pour proposer des suites.
- **Réseau de neurones**, arbres de décision : pas mieux aux essais (issue #387).
- **Apprendre des parties de Claude ou de Mathieu** : quatre parties, trop peu.
- **La correction des assauts de nuit** : #424, faite avant.

## Questions ouvertes

- **Q1 — Où brancher le juge ?** Recommandé : **en Conquête en solitaire seulement**, le seul scénario où le gain est prouvé. L'autre choix, le brancher aussi en
  coopération et en duel, ne gagne rien de mesurable, pourrait coûter des cités en coopération et obligerait à refaire le classement des niveaux de la spec #304.
- **Q2 — Pour quels niveaux ?** Recommandé : **Difficile et Expert**, qui gagnent autant l'un que l'autre à l'essai. Le réserver à Expert, comme les poids de duel
  (spec #304, D1), creuserait leur écart en solitaire (environ 5 à 7 points de score) mais laisserait Difficile tel quel.
- **Q3 — Modèle linéaire plutôt que réseau de neurones ?** Recommandé : **linéaire**. Il prédit aussi bien, s'entraîne en quelques secondes sur des parties déjà
  jouées, se relit (chaque coefficient a un sens) et n'ajoute aucune dépendance.

## Décisions

Aucune encore. La spec suit les recommandations de Q1 à Q3, à confirmer par Mathieu.
