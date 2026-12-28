# #304 — Régler les ordinateurs par auto-jeu et classer les niveaux

- Statut : validée (Mathieu, 2026-12-27), implémentée le 2026-12-28 (PR #406) ; A2 au seuil et A3 manqué de peu, acceptés (D4), les autres critères atteints
- Issue : #304 (Epic #301, milestone v0.7.0)
- Dépend de : spec #402 (à fusionner avant tout réglage définitif), #303 (recherche, objectifs des niveaux), #358 (poids par phase), #371 et #398 (séries
  longues, deux versions comparées), #299 (arène)
- Livret : MKUE p. 19 (*Blitz Conquest*), seulement pour le scénario des duels
- Crates touchées : arcanum-players ; hors crates : `.github/workflows/mesures.yml`, `scripts/`, docs
- Maquette : branche `maquette/304-reglage` ; mode d'emploi en tête de `crates/arcanum-players/src/bin/reglage.rs`, séries dans `essais-304/`
- Sans objet : Règles, Actions et événements, Libellés, Interface, Raccourcis clavier

## Objectif

Les quatre niveaux de l'ordinateur sont bien espacés : chacun gagne environ deux duels sur trois contre le niveau juste en dessous. Aujourd'hui, Expert ne dépasse presque
pas Difficile.

Trois outils y servent et restent dans le dépôt : un **réglage automatique** des poids par des parties de l'ordinateur contre lui-même, un **classement** des niveaux, et un
**garde-fou** qui signale chaque semaine un niveau devenu plus faible.

## Où en sont les niveaux

Tournoi du 2026-12-26 (version de `main` après la PR #403) : Conquête éclair à deux, 100 parties par paire de niveaux, places alternées. Victoires de la ligne contre la colonne,
une victoire partagée comptant pour moitié ; ± 3 à 5 points.

| | Hasard | Facile | Normal | Difficile |
|---|---|---|---|---|
| **Facile** | 99 % | | | |
| **Normal** | 99,5 % | 74 % | | |
| **Difficile** | 100 % | 82 % | 69 % | |
| **Expert** | 100 % | 90 % | 72 % | 52 % |

Le même tournoi en points Elo, Normal placé à 1000. 100 points d'écart valent 64 % de victoires.

| Niveau | Elo | Écart avec le niveau en dessous |
|---|---|---|
| Hasard | 160 ± 95 | |
| Facile | 836 ± 29 | 676 |
| Normal | 1000 | 164 |
| Difficile | 1131 ± 27 | 131 |
| Expert | 1164 ± 28 | **33** |

Sur toutes les parties mesurées depuis la spec #358 (500), Difficile gagne 64 % ± 2 contre Normal : l'écart que Mathieu jugeait trop faible est proche de sa cible de 65 %. Celui qui
manque est entre Expert et Difficile : jusqu'ici, Expert ne diffère que par plus de calcul, qui n'aide presque plus (spec #303).

## Essai de faisabilité

### Régler les poids en duel

Un premier réglage de 80 minutes sur huit machines de GitHub (28 656 parties, 27 poids réglés, planificateur réduit de Facile sans bruit), sans anomalie. Les huit réglages, partis de
graines différentes, se rejoignent sur l'essentiel : dans un duel, l'ordinateur donne trop de valeur à l'exploration (2,5 → 1,1), aux cités (1 → 0,48), à l'urgence (1 → 0,47), aux
unités (3 → 1,7) et aux Blessures en main (-1 → -0,55), et pas assez à la progression de niveau (3 → 4).

Mesuré ensuite sur des graines jamais vues, Conquête éclair à deux, places alternées :

| Joueur | Contre | Parties | Victoires | Score |
|---|---|---|---|---|
| Difficile d'aujourd'hui | Normal | 200 | 64 % ± 3 | 52,3 contre 44,8 |
| **Expert, poids réglés** | **Difficile d'aujourd'hui** | 150 | **71 % ± 4** | 59,5 contre 47,2 |
| Difficile, poids réglés | Normal | 200 | 74 % ± 3 | 59,2 contre 40,5 |
| Expert, poids réglés | Difficile, poids réglés | 150 | 57 % ± 4 | 59,3 contre 54,4 |
| Normal, poids réglés | Normal | 400 | 65 % ± 2 | 51,8 contre 41,3 |

- **Donner les poids réglés à Expert seul espace les niveaux** : 64 % puis 71 %. Les donner aussi à Difficile rapproche de nouveau les deux (57 %).
- **Le gain vaut partout où des adversaires se disputent des cités.** Normal avec les poids réglés, contre Normal d'aujourd'hui, graines neuves :

  | Parties | Victoires, poids réglés | Score | Une cité prise |
  |---|---|---|---|
  | Conquête totale à deux (80) | 74 % ± 5 (50 % à forces égales) | 73,8 contre 53,6 | 16 % contre 4 % |
  | Conquête éclair à trois, un réglé contre deux (90) | 41 % ± 5 (33 % à forces égales) | 39,8 contre 35,3 | 2 % contre 9 % (l'un des deux) |
  | Première reconnaissance à deux (80) | — | 30,1 ± 1,5 contre 31,7 ± 1,3 | sans objet |

  En Première reconnaissance, où aucune cité n'est à prendre, il n'y a pas de gain : elle garde les poids de Normal.

**Un second réglage ajoute peu.** Reparti des poids du premier (33 660 parties), il gagne 52 % ± 3 contre lui (Normal, 400 parties) ; Expert avec ses poids gagne 75 % ± 4 contre
Difficile d'aujourd'hui, au lieu de 71 % sur les mêmes graines (150 parties). L'écart est dans l'erreur des séries. Une exécution d'environ 30 000 parties suffit donc ; une seconde ne se lance que si
A1 est manqué. Une de ses parties a fini par une anomalie, dont la maquette n'a pas noté la graine : l'outil la note (C6), et l'anomalie devient une issue `Bug` si elle revient.

### Adversaire du réglage

Deux façons d'essayer une variante ont été comparées : contre sa variante opposée (cinq machines), ou les deux contre un groupe d'adversaires, Normal et quatre caractères différents
(trois machines).

| Réglage | Parties par essai de direction | Victoires contre Normal (200 parties) |
|---|---|---|
| Variantes l'une contre l'autre | 2 | 68 % ± 3 |
| Contre un groupe d'adversaires | 4 | 56 % ± 4 |

La première demande deux fois moins de parties et marque mieux (elle a eu cinq machines contre trois, ce qui explique une partie de l'écart).

### Recherche en arbre

L'arbre de la spec #303 (`tree_search`, branche `maquette/303-recherche-plate`) contre la recherche entre stratégies, dans la même version du jeu, contre Normal, 80 parties
chacun, 24 simulations par recherche :

| Recherche | Victoires | Gloire | Calcul par partie |
|---|---|---|---|
| Entre stratégies (Difficile) | 70 % ± 5 | 27,1 | 40 s |
| En arbre | 48 % ± 6 | 18,4 | 47 s |

L'arbre ne bat même pas Normal : il disperse ses simulations entre des coups d'un même tour, sans proposer d'autre stratégie. **Il est abandonné.** Un seul réglage de
l'arbre a été essayé.

## Modèle

### L'outil de réglage

Un exécutable `tune` d'arcanum-players, qui lit un **plan de réglage** :

```
cargo run --release -p arcanum-players --bin tune -- --plan scripts/reglage/duel.ron --games 6000 --seed 1 --out reglage-1.ron
cargo run --release -p arcanum-players --bin tune -- --average reglage-1.ron --average reglage-2.ron
```

- **Plan** (RON) : scénario, poids à régler (noms de `AiParams`, comme dans `campagne.ron`), poids de départ, écart essayé, pas, planificateur réduit.
- **Un essai de direction** : chaque poids est multiplié ou divisé au hasard par le même facteur, ce qui donne deux variantes opposées. Elles jouent la même graine aux deux places, puis
  tous les poids avancent un peu vers la variante qui gagne (méthode SPSA). Le gain compte pour moitié la victoire, pour moitié l'écart de score adouci.
- **Unité** : `note.score` ne se règle pas, il fixe l'échelle des autres.
- **Résultat** : la moyenne des poids sur la seconde moitié du réglage. `--average` fait la moyenne (géométrique) de plusieurs réglages et dit, poids par poids, à quel point ils
  s'accordent.
- **Graines** : celles du réglage commencent à un milliard ; les séries de mesure n'ont pas le droit d'y toucher (C8). On ne peut donc pas confirmer un réglage sur ses propres parties.
- **Où** : le workflow « Mesures » gagne une entrée `tune` (le plan ; vide, rien ne change) et `tune_games` (parties par machine). Huit machines règlent chacune de leur côté, et le job « Bilan »
  écrit la moyenne dans son journal. Aucun Python, aucune dépendance nouvelle.

### Les poids de duel d'Expert

- `SearchParams` gagne un champ `duel` : des poids de Normal remplacés, nommés comme dans `campagne.ron`. Vide par défaut ; seul `expert.ron` le remplit (D1).
- **Quand** : une phase `Duel` s'ajoute à celles de la spec #358, quand des adversaires se disputent des cités (Conquête éclair ou totale), de deux à quatre joueurs.
  En Première reconnaissance, en solitaire et en coopération, rien ne change.
- **Où** : partout dans la recherche d'Expert, comme les poids de campagne (suites, stratégies, joueurs simulés, juge).
- Les poids de l'essai ne sont **pas** les poids définitifs : le fil d'implémentation refait le réglage sur la version qui contient la spec #402.

### Le classement

`arena --merge … --ranking` ajoute au bilan le classement des joueurs des duels lus : points Elo, erreur, et tableau des victoires par paire.

- **Calcul** : les points qui expliquent le mieux toutes les parties ensemble (modèle de Bradley-Terry), Normal à 1000. Une victoire partagée compte pour moitié. Une partie nulle
  fictive par paire évite un écart infini quand un niveau gagne toujours.
- **Série** : `scripts/series/classement.txt`, le tournoi ci-dessus (1 000 parties, 50 minutes sur huit machines).
- **Publication** : `docs/reference/niveaux-ordinateur.md`, avec le tableau, la date, la version, et comment le refaire. Refait à chaque version `X.Y.0` qui change l'ordinateur
  (étape ajoutée à `docs/release.md`).

### Le garde-fou

Chaque lundi, « Mesures » compare `main` à la dernière version publiée, sur les mêmes parties (`scripts/series/garde-fou.txt`, 100 parties par ligne) :

| Mesure | Niveaux | Ce qu'elle voit |
|---|---|---|
| Score en Conquête en solitaire | Facile, Normal, Difficile, Expert | la force de chacun, sans adversaire qui change en même temps |
| Victoires en Conquête éclair contre le niveau en dessous | Normal, Difficile, Expert | l'écart entre les niveaux |

- **Alerte** : une mesure baisse de plus de 2,5 fois son erreur, ou une partie finit par une anomalie qu'elle n'avait pas. L'exécution échoue, et GitHub prévient par courriel. Une
  baisse de 10 % du score se voit ; une baisse de 3 %, non.
- **Pas de calcul inutile** : si rien n'a changé dans arcanum-core ou arcanum-players depuis une semaine, rien n'est joué.
- **À la main** : le même contrôle se lance avant de fusionner une PR qui touche l'ordinateur, avec l'entrée `reference` (issue #398).
- **Première exécution utile** : après la publication de la v0.7.0. La v0.6.0 ne sait pas lire un fichier de séries (issue #371).

### Relire ce que le réglage a trouvé

Un réglage peut exploiter un défaut du moteur. Avant de garder des poids, le fil compare, sur les mêmes graines, ce que fait l'ordinateur avant et après (combats engagés et gagnés,
unités recrutées, tuiles révélées, cités, Blessures, nombre de tours) et relit trois parties tracées, dont une perdue. Le constat va dans la PR.

### Ce que la maquette apporte

La boucle de réglage (`reglage.rs`), la liste des 27 poids, l'écart (0,25 en logarithme), le pas et l'étape du workflow. **Ne pas reprendre** : les options `--mode groupe` et `--from`, le
remplacement des poids en solitaire (`search_player`), l'arrêt au temps (`--minutes`), qui rend le résultat impossible à refaire.

## Comportements attendus

**Réglage**

- **C1** — Un plan qui nomme un poids inconnu, un poids nul au départ (il ne bougerait pas), `note.score`, ou un écart nul ou négatif est refusé, avec le nom en cause
  (`invalid_tuning_plans_are_refused`) ; `scripts/reglage/duel.ron` est valide (`repository_tuning_plan_is_valid`).
- **C2** — Même plan, même graine, même nombre de parties : mêmes poids avec un fil de calcul ou quatre (`tuning_does_not_depend_on_threads`).
- **C3** — Étant donné des parties remplacées par une fonction connue (la meilleure variante gagne plus souvent), le réglage se rapproche de l'optimum pour les poids qui comptent
  (`tuning_moves_towards_a_known_optimum`).
- **C4** — Un poids réglé garde son signe, et `goals.runner_up` reste entre 0 et 1 (`goals.deck_share` aussi, jusqu'à l'issue #435 qui l'a retiré) : le résultat passe `AiParams::validate` (`tuned_weights_stay_valid`).
- **C5** — Les deux variantes d'un essai jouent la même graine aux deux places, donc avec les mêmes héros par place (`variants_swap_seats`).
- **C6** — Une partie qui finit par une anomalie ne fait bouger aucun poids ; elle est comptée, avec sa graine (`anomalous_games_do_not_move_weights`).
- **C7** — La moyenne de deux réglages à 2 et 8 donne 4 ; des fichiers qui ne règlent pas les mêmes poids sont refusés (`average_is_geometric`).
- **C8** — Un fichier de séries dont une graine atteint un milliard est refusé (`series_refuse_tuning_seeds`).

**Poids de duel**

- **C9** — Conquête éclair à 2 et Conquête totale à 3 : phase `Duel` à toutes les manches. Première reconnaissance, seul ou à 2 : phase `Normal`. Solitaire et
  coopération : phases inchangées (`duel_weights_need_an_opponent_and_cities`).
- **C10** — En Conquête éclair, Expert joue avec ses poids de duel ; en Conquête en solitaire, avec les seuls poids de campagne (`expert_uses_duel_weights_only_against_opponents`).
- **C11** — Difficile en Conquête éclair joue avec les poids de Normal ; Facile et Normal gardent les leurs partout (`other_levels_keep_their_weights`).
- **C12** — Un poids inconnu ou non fini dans `duel` est refusé ; `expert.ron` est valide (`invalid_duel_weights_are_refused`, `embedded_search_params_are_valid` complété).

**Classement**

- **C13** — Deux joueurs, 64 victoires sur 100 : 99 points d'écart, à un point près ; Normal est à 1000 (`ranking_follows_win_rates`).
- **C14** — Une victoire partagée ne change pas l'écart de deux joueurs à égalité (`shared_victory_counts_half`).
- **C15** — Un joueur qui gagne ses 100 parties a un nombre fini de points (`unbeaten_player_has_a_finite_rank`).
- **C16** — Une paire dont le résultat s'écarte de plus de deux erreurs de ce que prédisent les points est signalée : A bat B, B bat C, C bat A ne se résume pas en une ligne
  (`surprising_pairs_are_listed`).
- **C17** — Un joueur sans partie en commun avec Normal, même par intermédiaire, est cité « non classé » ; les parties à plus de deux joueurs ne comptent pas
  (`ranking_only_reads_connected_duels`).

**Garde-fou**

- **C18** — `arena --merge … --before … --check` finit avec le code 3 et nomme la série et le joueur quand une mesure baisse de plus de 2,5 erreurs ; avec 0 quand elle baisse moins, ou
  monte (`check_reports_a_drop`).
- **C19** — Une anomalie présente après et absente avant fait échouer le contrôle (`check_reports_a_new_anomaly`).
- **C20** — `garde-fou.txt` et `classement.txt` se lisent, et chaque série du garde-fou a au moins 100 parties (`repository_series_file_is_readable`, complété).

### Critères mesurés

Après la fusion du code de la spec #402. Graines 70000 et suivantes, jamais vues ; Conquête éclair à deux, places alternées, sauf mention contraire.

- **A1** — Expert contre Difficile, 300 parties : au moins 65 % (52 % aujourd'hui, 71 % dans l'essai). ± 3.
- **A2** — Difficile contre Normal, 300 parties : mesuré ; en dessous de 62 %, le choix de D1 revient devant Mathieu.
- **A3** — Classement (`classement.txt`) : au moins 90 points entre deux niveaux qui se suivent, de Facile à Expert.
- **A4** — Pas une spécialité contre un seul adversaire : Expert contre quatre variantes de Normal jamais vues par le réglage (cités, exploration, audace, recrutement), 50 parties chacune : au
  moins autant de victoires au total qu'Expert d'aujourd'hui sur les mêmes parties, à l'erreur près.
- **A5** — Autres parties avec adversaires : Expert à la place d'un joueur sur trois contre deux Difficile (Conquête éclair, 90 parties) et en Conquête totale à deux (100 parties) : au moins autant de
  victoires qu'avec ses poids d'aujourd'hui, à l'erreur près. Cités prises : mesurées, sans seuil (c'est le but du scénario, et le réglage les juge moins utiles).
- **A6** — Attente d'un tour d'Expert en duel, 99e centile, deux fils de calcul : au plus 15 s (spec #303, D2 ; 14,8 s alors), ou au plus 10 % au-dessus de `main` sur la même machine.
- **A7** — Une exécution du garde-fou comparant une version à elle-même ne signale rien ; une autre, avec Normal affaibli exprès (`max_nodes` à 200), signale Normal.

### Tests existants modifiés

| Test (`crates/arcanum-players/tests/`) | Changement |
|---|---|
| `campaign_weights_need_cities_and_no_opponent` (`campagne.rs`, C4 de la spec #358) | En Conquête avec un adversaire, la phase s'appelle `Duel` au lieu de `Normal` (C9) |
| `embedded_search_params_are_valid` (`recherche.rs`) | Vérifie aussi les poids `duel` (C12) |
| `repository_series_file_is_readable` (`arene.rs`) | Lit aussi les deux nouveaux fichiers (C20) |

Une suite de coups figée d'Expert en duel changerait : le signaler dans la PR.

### Résultats

Poids réglés le 2026-12-27 (30 000 parties, aucune anomalie), sur `main` avec la spec #402 et les issues #408 et #412, avant le correctif #424 des
assauts de nuit. Mesures du 2026-12-28, graines jamais vues ; « avant » : `main`, sur les mêmes parties.

| Critère | Résultat | Avant | |
|---|---|---|---|
| A1, Expert contre Difficile (300) | 69 % ± 3 ; score 60,1 | 60 % ; 54,4 | atteint |
| A2, Difficile contre Normal (300) | 62 % ± 3 | 62 % (rien n'a changé) | juste au seuil |
| A3, écarts du classement | Facile à Normal 102, Normal à Difficile **85**, Difficile à Expert 145 | 164, 131, 33 | manqué de 5 points, erreur ± 26 |
| A4, Expert contre quatre variantes de Normal (200) | 86 % ± 2 | 80 % | atteint |
| A5, un Expert contre deux Difficile (90) | 47 % ± 5 | 38 % | atteint |
| A5, Conquête totale à deux (100) | 73 % ± 4, une cité prise 15 % | 62 %, 10 % | atteint |
| A6, attente d'un tour, 99e centile (quatre parties, cent tours) | 13,9 s | 12,1 s | atteint (15 s) |
| A7, garde-fou (version affaiblie : Normal à 200 coups simulés) | baisse signalée : score de Normal seul 67,3 → 52,1 (− 15,2 ± 2,1) ; version contre elle-même : rien de signalé | — | atteint |

Les victoires sont celles du bilan de l'arène, où une victoire partagée compte pour chacun ; comptée pour moitié, A1 vaut 68,5 % et A2 61,5 %.

**Contrôle avec le correctif #424** (fusionné après le réglage ; mêmes graines que ci-dessus, exécution 52245066341). Le réglage n'est pas refait :

| Critère | Sans #424 | Avec #424 |
|---|---|---|
| A1 (300) | 69 % ± 3 ; score 60,1 | 70 % ± 3 ; score 61,5 |
| A2 (300) | 62 % ± 3 | 64 % ± 3 |
| A5, un Expert contre deux Difficile (90) | 47 % ± 5 | 46 % ± 5 |
| A5, Conquête totale à deux (100) | 73 % ± 4, une cité prise 15 % | 61 % ± 5, une cité prise 21 % |

En Conquête totale, Expert fait donc jeu égal avec ses anciens poids (62 %, mesurés sans #424), à l'erreur près : le gain de la première série n'est pas
confirmé. A3, A4 et A6 n'ont pas été remesurés avec #424.

**Ce que le réglage a trouvé** (douze parties contre Difficile, mêmes graines, en local) : Expert engage plus de combats (3,8 → 6,0 par partie, presque tous
gagnés), entre plus souvent dans les sites d'aventure (0,6 → 2,2), explore un peu moins (3,4 → 2,4 tuiles) et achète moins d'actions
avancées. Trois parties relues, dont deux perdues : aucun défaut du moteur exploité. Dans l'une (graine 73010), Expert finit la partie par six tours
presque sans rien faire, défaut déjà vu chez Difficile.

## Cas limites et refus

- **L1** — Réglage interrompu (limite de temps de GitHub) : les poids sont écrits à chaque dixième du réglage ; la moyenne se fait avec ce qui existe.
- **L2** — `--params` de l'arène accepte un fichier `SearchParams` avec ou sans `duel` : les fichiers d'avant restent lisibles.
- **L3** — Une baisse voulue (un niveau affaibli exprès) déclenche l'alerte jusqu'à la version suivante, les semaines où le code change. Accepté.
- **L4** — GitHub n'exécute qu'une mesure à la fois et ne garde qu'une exécution en attente : le garde-fou part la nuit du dimanche au lundi (3 h UTC), pour ne pas annuler celle d'un fil.
- **L5** — GitHub suspend un déclencheur hebdomadaire après 60 jours sans activité dans un dépôt public ; il se réactive d'un clic. Accepté.

## Interactions avec l'existant

| Point | Question | Cas |
|---|---|---|
| Nombre de joueurs | Poids réglés à deux, joués aussi à trois et quatre | C9, A5 |
| Sauvegarde | Aucun champ ajouté ; une partie en cours contre Expert continue avec les nouveaux poids | — |
| Temps de calcul | Même recherche, autres poids | A6 |
| Compétences et sorts entre joueurs (option, spec #206) | Réglage fait sans l'option ; ses poids (`note.setbacks`, `future_mana`, `ready_units`) ne bougent pas | — |
| CI | Aucun test ne joue de longue série ; le garde-fou n'est pas une condition de fusion | C20 |

Non concernés : retour en arrière, tutoriel et explications.

## Information cachée

La vue ne gagne aucun champ : seuls des poids changent.

## Hors périmètre

- Rendre Normal ou Facile plus forts : Normal réglé bat Normal 65 fois sur 100, mais l'écart avec Facile et Difficile serait à refaire. À reprendre si Mathieu trouve Normal trop faible.
- Régler le solitaire et la coopération : leurs poids viennent de la spec #358, et gagner ces scénarios est l'objet de l'issue #387. L'outil le permet, avec un autre plan.
- Régler les budgets de la recherche : quinze réglages essayés dans la spec #303, sans gain mesurable.
- Afficher le classement dans le jeu ou sur le site.
- Apprentissage par réseau de neurones : écarté le 2026-12-17.

## Questions ouvertes

Aucune.

## Décisions

- **D1** (Mathieu, 2026-12-27) — Les poids réglés vont à **Expert seul**. Difficile, Normal et Facile gardent les leurs. Donnés aussi à Difficile, ils le portaient à 74 % contre Normal, mais
  Expert ne gagnait plus que 57 % contre lui. Cas : C9 à C12, A1, A2.
- **D2** (Mathieu, 2026-12-27) — Le garde-fou tourne **chaque lundi**, sans être lancé à la main. Cas : C18 à C20, A7.
- **D3** (Mathieu, 2026-12-27) — Le réglage oppose **deux variantes l'une à l'autre**, et non un groupe d'adversaires comme le demandait l'issue ; le groupe sert à vérifier le résultat. Cas : C5, A4.
- **D4** (Mathieu, 2026-12-28) — L'écart entre Normal et Difficile reste tel quel : A2 juste au seuil (62 %) et A3 manqué de 5 points (85 au lieu de 90) sont acceptés, et Expert
  reste seul réglé. Cas : A2, A3.
