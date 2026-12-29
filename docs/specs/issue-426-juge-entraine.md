# #426 — Difficile et Expert : juger une position avec un modèle entraîné

- Statut : validée le 2026-12-28 (Mathieu), implémentée le 2026-12-29 (PR #428) ; A1 et l'attente d'Expert seul (A5) manqués, écarts acceptés (D4)
- Issue : #426 (Epic #301, milestone v0.7.0)
- Dépend de : #424 (assauts de nuit) et spec #304 (poids de duel, réglage, garde-fou), fusionnées le 2026-12-28 ; #303 (recherche), #358 (campagne)
- Livret : MKUE p. 15 (*Achievements Scoring*) et p. 19 et 20 (scénarios), seulement pour le score que le modèle prédit
- Crates touchées : arcanum-players ; hors crates : `.github/workflows/mesures.yml`, `scripts/`, docs
- Maquette : branche `maquette/426-juge-entraine`, mode d'emploi dans `essais-426/LISEZMOI.md`
- Sans objet : Règles, Actions et événements, Libellés, Interface, Raccourcis clavier

## Objectif

Difficile et Expert préparent mieux la suite de la partie, au lieu de courir après les points du tour. Quand ils comparent plusieurs façons de jouer leur tour, ils
notent la position obtenue avec un **juge entraîné** : une formule apprise sur des parties jouées par l'ordinateur, qui prédit le score final. Expert s'en sert aussi
contre un adversaire, où elle prédit l'écart de score.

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

Du 27 au 28 décembre 2026, sur `main` avec la spec #304 et une correction d'essai des assauts de nuit (#424). ± : erreur de la moyenne. Toutes les comparaisons
jouent les mêmes graines avec et sans le juge ; seule la note finale des simulations change.

### Où le juge gagne

| Partie | Joueur | Parties | Sans le juge | Avec | Écart |
|---|---|---|---|---|---|
| Conquête en solitaire, premières graines (96000) | Difficile, score | 96 | 79,9 | 86,1 | +6,2 ± 2,7 |
| **Conquête en solitaire, graines neuves (97000)** | **Difficile, score** | **96** | **78,5** | **82,4** | **+3,9 ± 2,2** |
| Les deux réunies | Difficile, score | 192 | 79,2 | 84,3 | +5,1 ± 1,7 |
| | Difficile, Gloire | 192 | 48,6 | 52,1 | +3,5 ± 1,2 |
| Conquête en solitaire, graines 98000 | Expert, score | 64 | 82,2 | 89,1 | +6,9 ± 2,9 |
| **Conquête éclair, avec contre sans, places alternées** | **Expert, victoires** | **600** | **45,5 %** | **54,5 % ± 2,0** | **+4,5 au-dessus de l'égalité** |
| | Expert, score | 600 | 55,4 | 57,8 | +2,4 ± 1,1 |
| | Difficile, victoires | 96 | 49 % | 51 % ± 5 | non départagé |
| Coopération éclair à deux | Expert, score | 150 | 48,0 | 51,4 | +3,4 ± 1,0 |
| | Expert, cités prises par partie | 150 | 0,29 | 0,19 | -0,09 ± 0,05 |
| | Difficile, score | 48 | 47,9 | 49,4 | +1,5 ± 2,6 |
| | Difficile, cités prises par partie | 48 | 0,35 | 0,25 | non départagé |
| Coopération éclair, juge qui vise aussi les cités | Expert, score | 150 | 48,3 | 49,1 | +0,8 ± 1,2 |
| | Expert, cités prises par partie | 150 | 0,23 | 0,22 | -0,01 ± 0,04 |

- **L'écart à retenir est celui des graines neuves** : les premières ont servi à choisir entre trois modèles, ce qui flatte le gagnant. L'essai d'avant #412 et #424
  donnait +6,3 ± 2,2 (96 parties).
- **Aucune victoire**, et autant de cités prises : 6 parties sur 192 avec une cité, contre 5. Le héros engage plus de combats (11,8 par partie au lieu de 11,0) et en
  gagne plus (10,6 au lieu de 10,0), sans recruter ni explorer davantage.
- **En duel, Expert gagne un peu** (demande de Mathieu, 2026-12-28) : 55 % puis 54 % dans deux séries de 300 parties, graines différentes, contre lui-même sans le
  juge, soit une trentaine de points au classement de la spec #304. Il prend un peu moins de cités (0,04 par partie au lieu de 0,06). Le modèle est entraîné sur des
  duels et prédit l'écart de score.
- **En coopération, un gain de score payé en cités.** Le juge entraîné sur le score en gagne 3,4, mais l'équipe attaque moins les cités (46 assauts d'équipe au lieu
  de 78) et en prend moins, alors qu'elles sont le but. Le même, entraîné avec 30 points de plus par cité, garde les cités et perd le gain. Aucune victoire dans les
  quatre cas.
- **Le calcul coûte 8 % de plus** par partie en solitaire pour Difficile, 10 % pour Expert, en partie parce que la partie compte plus de tours.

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
- **En duel**, il prédit l'écart de score avec le meilleur adversaire : gagner compte, pas marquer.
- **Formule** : `score provisoire + constante + somme des (a + b × temps restant) × grandeur`. Le temps restant se compte en manches, la manche en cours pour la part
  du deck et de la main (ou du deck du fantôme) qui reste. C'est `b` qui dit qu'une unité vaut plus tôt que tard.
- **Grandeurs** : une quarantaine de **faits** (une douzaine de plus en duel) lus dans la vue, jamais une estimation de l'ordinateur (forces, buts, note) :
  - **temps** : temps restant, manche, cartes du deck et de la main, Jour ou Nuit, fin de la manche annoncée ou dernier tour ;
  - **héros** : score provisoire, Gloire, Gloire jusqu'au niveau suivant, niveau, Armure, limite de main, jetons de commandement, Réputation, compétences ;
  - **cartes et unités** : Blessures (toutes, en main), actions avancées, sorts, artefacts, nombre de cartes, cristaux ; unités, somme de leurs niveaux, celle des
    unités prêtes, unités blessées ;
  - **plateau** : jetons Bouclier, tuiles restantes (campagne, royaume), ennemis errants et défenseurs face cachée (à trois cases, à six, en tout), cités révélées et
    prises, défenseurs de cité vaincus, distance à la cité la plus proche, niveaux des cités à prendre (révélées, à révéler) ;
  - **adversaires** (juge de duel) : Gloire, niveau, unités, compétences, cristaux, cartes restantes et Blessures visibles des plus avancés, leur distance au héros
    et aux cités, leurs jetons Bouclier ; défenseurs vaincus et cités prises par le joueur lui-même.
- **Partie finie dans la simulation** : pas de prédiction, le score final réel (en duel, l'écart réel).
- **Fin de la simulation** : elle va jusqu'au début de la décision suivante, récompenses de fin de tour choisies comprises, au lieu de s'arrêter à la fin du tour :
  une carte gagnée se voit dans la note.
- **Fichiers** : `juge-solitaire.ron` et `juge-duel.ron` dans `crates/arcanum-players/content/ai/`, embarqués. `difficile.ron` et `expert.ron` disent lesquels le
  niveau utilise (`judges: (solo: true, duel: true)`). Chacun nomme ses grandeurs avec leurs deux coefficients, et garde en tête la date, le nombre de parties et le commit de l'entraînement.

### Où il sert

| Partie | Difficile | Expert |
|---|---|---|
| Conquête en solitaire | Juge de solitaire | Juge de solitaire |
| Conquête éclair et totale, avec adversaires | Note d'aujourd'hui | Juge de duel |
| Coopération éclair et totale | Note d'aujourd'hui, poids de campagne (spec #358) | Pareil (D1) |
| Première reconnaissance | Note d'aujourd'hui | Note d'aujourd'hui |

- **Il ne remplace que la note finale d'une simulation.** Les suites proposées, les quatre stratégies et les joueurs simulés gardent leurs poids : ceux de Normal, de
  la campagne (spec #358) ou de duel (spec #304). Les deux travaux se complètent : les poids disent quoi essayer, le juge dit ce qui a le mieux tourné.
- **Facile et Normal** ne cherchent pas et ne changent pas. Leur donner le juge le ferait calculer à chaque coup essayé, ce qui n'a pas été mesuré.

### L'entraînement

Un exécutable `train` d'arcanum-players, sur le modèle de `tune` (spec #304), sans Python ni dépendance nouvelle :

```
cargo run --release -p arcanum-players --bin train -- --plan scripts/entrainement/solitaire.ron --seed 1 --out sommes-1.ron
cargo run --release -p arcanum-players --bin train -- --merge sommes-1.ron --merge sommes-2.ron
```

- **Plan** (RON), un par juge (`solitaire.ron`, `duel.ron`) : ce qu'il prédit (score, ou écart de score), scénario, joueurs (niveau, paramètres, juge éventuel),
  nombre de parties et poids de ces parties dans l'apprentissage.
- **Une partie** donne une ligne par tour joué : les grandeurs au début du tour, et le score final de la partie. Le choix de la
  tactique, où finit aussi une simulation, en donne une à chaque manche.
- **Régression linéaire régularisée** (ridge) : elle n'a besoin que de sommes, qui s'additionnent d'une machine à l'autre. Un lot n'écrit donc que ses sommes, et
  `--merge` résout le système une fois. La force de la régularisation est choisie par validation croisée, cinq groupes de **parties** entières, jamais de tours d'une
  même partie des deux côtés.
- **Deux générations** : d'abord des parties de l'ordinateur sans juge, puis des parties du joueur qui a ce premier juge, dix fois plus lourdes par tour. Dans
  l'essai : 480 parties de Normal (planificateur réduit), puis 160 de Difficile allégé ; en duel, 400 puis 80. Entraînement
  définitif : 1 200 puis 400, pour chaque juge. Le premier juge est gardé à côté du plan (`solitaire-1.ron`, `duel-1.ron`).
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
la correction de nuit, faite par #424. Les juges `s2f` (solitaire) et `d2f` (duel) ont servi aux essais ; l'entraînement définitif les remplace.

## Comportements attendus

**Le juge**

- **C1** — Les deux juges se lisent et nomment chaque grandeur une fois ; une grandeur inconnue, absente ou en double, ou un coefficient non fini, est refusé avec
  son nom (`embedded_judges_are_valid`, `invalid_judges_are_refused`).
- **C2** — Avec un modèle écrit à la main (constante 2, une unité : 1 + 3 × temps restant, le reste à 0), deux vues identiques sauf une unité de plus diffèrent de 1
  + 3 × temps restant : plus au début de la partie qu'à la fin (`a_unit_is_worth_more_early`).
- **C3** — Partie finie dans la simulation : la valeur est le score final, sans prédiction ni constante ; avec le juge de duel, l'écart avec le meilleur adversaire
  (`finished_game_is_scored_not_predicted`).
- **C4** — Un tour simulé qui laisse une récompense à choisir (action avancée d'un niveau gagné) : la carte choisie est dans la position jugée
  (`judged_position_includes_turn_rewards`). Avec la note d'aujourd'hui, la simulation s'arrête où elle s'arrête aujourd'hui (`announcing_the_round_end_is_a_turn`,
  inchangé).
- **C5** — Conquête en solitaire : Difficile et Expert notent leurs simulations avec le juge de solitaire. Conquête éclair ou totale avec adversaires : Expert avec
  le juge de duel, Difficile avec la note d'aujourd'hui. Coopérations et Première reconnaissance, seul ou à plusieurs : la note d'aujourd'hui pour les deux
  (`each_level_uses_its_judges`).
- **C6** — En Conquête en solitaire et en duel, les suites comparées et les joueurs simulés sont les mêmes avec et sans le juge
  (`judge_does_not_change_the_contenders`).
- **C7** — Facile et Normal jouent les mêmes coups qu'avant la spec (`normal_ignores_campaign_weights`, étendu à la version d'avant par A4).
- **C8** — Deux états identiques sauf le caché (pioches, tuiles, jetons face cachée) donnent les mêmes grandeurs (`features_ignore_hidden_information`) et la même
  suite de coups en Conquête en solitaire et, pour Expert, en Conquête éclair (`search_ignores_hidden_information`, étendu à ces scénarios).

**L'entraînement**

- **C9** — Un plan sans partie, d'un poids nul ou négatif, ou dont un fichier de paramètres ou de juge manque, est refusé avec le champ en cause ; les plans du dépôt
  sont valides (`invalid_training_plans_are_refused`, `repository_training_plans_are_valid`).
- **C10** — Même plan, même graine : mêmes sommes avec un fil de calcul ou quatre (`training_does_not_depend_on_threads`).
- **C11** — Deux lots réunis donnent le même modèle que les mêmes parties en un seul lot, aux arrondis près ; des lots qui n'ont pas les mêmes grandeurs sont refusés
  (`merged_batches_match_one_run`).
- **C12** — Le plan de duel apprend l'écart avec le meilleur adversaire, celui de solitaire le score (`duel_plan_learns_the_margin`). Des positions fabriquées par
  une formule connue, avec un peu de bruit : l'entraînement retrouve ses coefficients (`training_recovers_a_known_formula`).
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
- **A4** — Rien d'autre ne bouge : en coopération, en duel pour Difficile, et pour Facile et Normal, vingt parties par scénario, mêmes graines, donnent exactement
  les mêmes résultats qu'avant.
- **A5** — Attente d'un tour en Conquête en solitaire (Difficile et Expert) et en duel (Expert), 99e centile, deux fils de calcul, même machine : au plus 20 % de
  plus qu'avant.
- **A6** — Ce que le juge a changé : combats engagés et gagnés, unités, cartes gagnées, tuiles, Blessures, tours, avant et après sur les mêmes graines, et trois
  parties tracées relues, dont une perdue de beaucoup. Un modèle peut exploiter un défaut du moteur, comme un réglage (spec #304).
- **A7** — Une fois A1 atteint, l'assaut de cité cherché à part (issue #387, « examen ») est remesuré avec Difficile sur 200 parties, sans l'ajouter au jeu : le
  résultat va dans #387.
- **A8** — Expert avec le juge de duel contre Expert sans, Conquête éclair à deux, places alternées, 800 parties : plus de 50 % de victoires, d'au moins deux erreurs
  (54,5 % ± 2,0 dans l'essai ; l'erreur attendue est de 1,8). À trois, un Expert avec le juge contre deux Expert sans (90 parties) : un tiers des victoires au moins,
  à l'erreur près, car le juge n'a été essayé qu'à deux. Mesurés sans seuil : cités prises, et Conquête totale à deux (100 parties).
- **A9** — Classement refait (`classement.txt`) et recopié dans `docs/reference/niveaux-ordinateur.md` : Expert ne baisse pas.

Si A1 est manqué, le juge de solitaire n'est pas branché ; si A8 l'est, celui de duel. La PR livre alors l'outil et le résultat, et la spec revient devant Mathieu.

### Résultats

Mesurés le 2026-12-29, sur le code relu, contre le `main` de départ. Exécutions « Mesures » : A1 à A4 52493218189, A8 52507975382, A9 52536620553.

| Critère | Mesure | Verdict |
|---|---|---|
| A1, Difficile en solitaire, 400 parties | Score 83,9, puis 85,9 : +2,0 ± 1,2 | **Manqué** (il fallait +3 et deux erreurs), accepté (D4) |
| A2, Expert en solitaire, 200 parties | Score 87,8, puis 95,0 : +7,2 ± 1,6 | Atteint |
| A3, parties avec une cité prise | Difficile 4 %, puis 4 % (+1 ± 1 point) ; Expert 4 %, puis 8 % (+4 ± 2) ; aucune victoire | Atteint |
| A4, 22 séries de vingt parties | Écart nul partout | Atteint |
| A5, 99e centile de l'attente d'un tour | Difficile 4,68 s, puis 4,47 s (40 parties) ; Expert en duel, moyenne des deux places, 9,6 s, puis 10,4 s (8 parties) ; Expert seul 9,67 s, puis 12,17 s (64 parties) : +26 % | Tenu, sauf **Expert seul, manqué**, accepté (D4) |
| A6, Expert seul, 64 mêmes parties | +1,7 ± 0,3 combat engagé, +1,4 ± 0,3 gagné, +2,8 ± 0,4 tours, +0,3 ± 0,1 cité découverte, +0,5 ± 0,2 tuile posée, +0,7 ± 0,2 Bouclier, +0,3 ± 0,1 artefact ; autant d'unités, d'actions avancées, de sorts et de Blessures. Trois parties relues (dont une 26 points sous l'ancienne) : pas de défaut du moteur exploité | Fait |
| A7, Difficile en solitaire, 200 parties (graines 140000 à 140199) | Avec l'assaut de cité cherché à part : score -1,4 ± 1,4, une cité prise dans 9 parties au lieu de 11 | Mesuré : aucun gain, noté dans #387 |
| A8, Expert avec le juge de duel contre Expert sans | Éclair à deux, 800 parties : 56 % ± 2 de victoires contre 46 % ± 2. À trois, 90 parties : 37 % ± 5. Totale à deux, 100 parties, sans seuil : 53 % ± 5. Cité prise, avec contre sans : 5 % contre 4 % (éclair), 10 % contre 3 % (à trois), 14 % contre 21 % (totale) | Atteint |
| A9, classement | Expert 1331 ± 34 (1230 ± 29 le 2026-12-28), Difficile 1126 ± 28 (1085 ± 26) : `docs/reference/niveaux-ordinateur.md` | Atteint |

- **Un essai plus favorable n'est pas compté** : sur d'autres graines (110000 à 110399), avant la correction du tour supplémentaire, Difficile gagnait +3,6 ± 1,2.
- **A5 d'Expert seul** a été refait : 16 parties donnaient +20,2 %, trop peu pour un 99e centile. Une décision de 328 s y est apparue, d'un défaut de `main`
  étranger au juge (deux Herboristes qui se redressent sans fin dans une simulation, graine 120052), corrigé à part. Les 64 parties ont ce correctif des deux côtés.

### Tests existants modifiés

| Test (`crates/arcanum-players`) | Changement |
|---|---|
| `search_ignores_hidden_information` (`tests/recherche.rs`) | Joue aussi une Conquête en solitaire, et une Conquête éclair pour Expert (C8) |
| `whole_search_uses_campaign_weights` (`src/search/mod.rs`) | Aucun changement de sens : son scénario est une Coopération éclair, sans juge (C5) |
| `hard_plays_every_scenario` (`tests/recherche.rs`) | Aucun changement : il couvre le juge de solitaire, sans anomalie |

Une suite de coups figée de Difficile en Conquête en solitaire, ou d'Expert en Conquête, changerait : le signaler dans la PR.

## Cas limites et refus

- **L1** — Partie en cours sauvegardée avec la version d'avant : elle continue avec le juge. Rien n'est sauvegardé de lui.
- **L2** — Recherche interrompue : comme aujourd'hui, sa valeur ne sert pas (spec #303, C8).
- **L3** — Bac à sable : pas une Conquête, la note d'aujourd'hui reste.
- **L4** — Position très différente de celles de l'entraînement (deux cités prises, niveau 10) : la formule reste définie mais peut se tromper. Elle ne sert qu'à
  comparer des suites d'un même tour, et la marge d'une erreur type (spec #303, C13) reste.
- **L5** — Lot d'entraînement interrompu par la limite de temps de GitHub : ses sommes sont écrites à chaque dixième, comme le réglage (spec #304, L1).

## Interactions avec l'existant

| Point | Question | Cas |
|---|---|---|
| Nombre de joueurs | Seul en Conquête : juge de solitaire ; avec des adversaires : juge de duel, Expert seul ; entraîné à deux, mesuré aussi à trois | C5, A4, A8 |
| Poids de campagne et de duel (#358, #304) | Ils proposent et simulent toujours les suites ; seule la note finale change | C6 |
| Garde-fou du lundi (#304) | Ses lignes `seul-difficile` et `seul-expert` surveillent le juge ; la hausse de cette spec ne déclenche rien | — |
| Classement (#304) | Joué en duel : à refaire, Expert monte un peu | A9 |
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
  (réentraînement), `docs/reference/niveaux-ordinateur.md` (A9), le commentaire d'en-tête de `difficile.ron` et `expert.ron`.

## Hors périmètre

- **Gagner les scénarios à cités** : issue #387.
- **Coopération** : le juge y gagne du score ou garde les cités, pas les deux (essai). À reprendre quand l'ordinateur prendra plus de cités (#387) : le juge aura
  alors des exemples pour apprendre ce qu'elles valent. L'outil le permet, avec un autre plan.
- **Difficile en duel** : rien de mesurable (51 % ± 5), et Expert doit rester au-dessus de lui.
- **Donner le juge à Normal**, ou s'en servir pour proposer des suites.
- **Réseau de neurones**, arbres de décision : pas mieux aux essais (issue #387).
- **Apprendre des parties de Claude ou de Mathieu** : quatre parties, trop peu.
- **La correction des assauts de nuit** : #424, déjà faite.

## Questions ouvertes

Aucune.

## Décisions

- **D1** (Mathieu, 2026-12-28) — **Pas de juge en coopération** : Expert y marque 3,4 points de plus par joueur, mais l'équipe prend environ un tiers de cités en
  moins, alors qu'elles sont le but du scénario. Cas : C5, A4.
- **D2** (Mathieu, 2026-12-28) — Le juge sert à **Difficile et Expert en solitaire, à Expert seul en duel**, là où un gain est mesuré. L'essai d'Expert en duel et en
  coopération a été fait à sa demande. Cas : C5, A1, A2, A8.
- **D3** (Mathieu, 2026-12-28) — **Modèle linéaire**, pas de réseau de neurones : il prédit aussi bien, s'entraîne en quelques secondes sur des parties déjà jouées,
  se relit (chaque coefficient a un sens) et n'ajoute aucune dépendance. Cas : C2, C12.
- **D4** (Mathieu, 2026-12-29) — **Le juge de solitaire reste branché pour Difficile et Expert**, malgré A1 manqué (+2,0 ± 1,2 au lieu de +3) : un petit gain reste un
  gain, et Difficile n'attend pas plus. L'attente plus longue d'Expert seul (+26 % au 99e centile) est acceptée avec. Cas : A1, A5.
