# #299 — Arène des joueurs IA

- Statut : à valider
- Issue : #299 (Epic #199, milestone v0.6.0)
- Dépend de : spec #200 (sièges, `RandomPlayer`, `ai_player`), #191 (décompte à plusieurs), #193 (conquêtes),
  #198 (score d'équipe), 063 et 064 (fin de partie, décompte en solo), 024 (journal, `Event::blocks_undo`)
- Livret : MKUE p. 18 à 20 (fins et décomptes des scénarios), seulement pour dire ce qu'est une victoire
- Crates touchées : arcanum-core (`Serialize` sur la vue et les actions), arcanum-players (module `arena`,
  exécutable `arena`), arcanum-ui (`ai_seed` déplacée)

## Objectif

Un outil en ligne de commande, sans écran, fait jouer des joueurs automatiques entre eux en boucle :

```
cargo run --release -p arcanum-players --bin arena -- --scenario blitz-conquest --seats random,random --games 1000 --seed 1
```

Il donne des statistiques par siège (victoires, Gloire, score, temps de réflexion), contrôle à chaque partie que le
moteur tient (partie finie, jamais sans action légale, pas de plantage, journal rejoué identique) et peut exporter
chaque décision en JSONL. C'est le banc d'essai des niveaux de #201 et le garde-fou contre les régressions de l'IA ;
il prépare le réglage automatique de #304 (sortie JSON, graines appariées, mesures continues, parties en parallèle).
Une série courte tourne comme test ordinaire et remplace le test de robustesse de la spec #200 (C8).

## Règles

L'arène ne change aucune règle : elle joue des parties complètes par `GameRunner`, comme l'écran. Le livret ne sert
qu'à dire ce qu'elle compte comme victoire, lu dans le décompte déjà calculé par le moteur (`final_standings`) :

- **Scénarios compétitifs** (MKUE p. 19, *Blitz / Full Conquest* ; spec #191, #193) et Première reconnaissance à
  plusieurs (MKUE p. 18) : gagne chaque joueur de `Standings::winners`, ex æquo compris.
- **Coopérations** (MKUE p. 20 ; spec #198) : tous gagnent si `TeamScore::success`, sinon aucun.
- **Conquête en solitaire** (MKUE p. 19 ; spec 064) : gagnée si `ConquestScore::all_conquered`.
- **Première reconnaissance en solo** (MKUE p. 18) et **bac à sable** : pas de victoire (« sans objet ») ; seules
  les mesures continues comptent.

## Modèle

Termes du glossaire utilisés : siège, joueur automatique, niveau de l'ordinateur, joueur aléatoire, Gloire, score,
manche, tour. **Nouveau terme** à ajouter au glossaire avant validation :

- *Arena* → « arène » (`arena`, exécutable `arena`) : l'outil qui fait jouer des sièges automatiques entre eux en
  série. À ne pas confondre avec le décor de tests `crates/arcanum-core/tests/arene/` (bac à sable construit par
  événements), qui garde son nom ; le glossaire le précise.

Données nouvelles, en mots :

- **Bibliothèque** `arcanum_players::arena` : `ArenaConfig` (scénario, sièges, héros, nombre de parties, graine de
  départ, plafond de décisions, nombre de fils, traces) → `run(&ArenaConfig) -> ArenaReport`. L'exécutable `arena`
  (`crates/arcanum-players/src/bin/arena.rs`) ne fait que lire ses arguments, appeler `run` et écrire le rapport :
  l'optimiseur de #304 pourra appeler `run` depuis Rust ou lancer `arena --json`.
- **Partie k** (k = 0 à `parties − 1`) : graine de partie `graine + k` ; graine du siège i : `ai_seed(graine + k, i)`,
  la formule de l'écran de nouvelle partie (spec #200 C27), **déplacée** d'arcanum-ui vers arcanum-players pour être
  partagée ; héros tirés par la graine de partie (Q1). Deux lancements de mêmes arguments jouent les mêmes parties,
  quel que soit le nombre de fils : ce sont les **graines appariées** de #304 (deux jeux de sièges comparés sur les
  mêmes parties k).
- **Joueurs** : `ai_player(siège, 0)` pour chaque siège (spec #200), enveloppé dans un chronomètre (`Timed`, un
  `Player` qui mesure le temps passé dans `request` et `poll` jusqu'à la réponse) : c'est le temps de réflexion.
- **Issue d'une partie** (`GameOutcome`) : `Finished` (fin normale), `DecisionCap` (plafond de décisions atteint :
  partie bloquée, comme la boucle du bug #305), `NoLegalAction` (une décision attend un joueur mais il n'a aucune
  action légale), `EngineError` (`RunnerError` rendue par `step`), `Panic` (plantage attrapé par
  `std::panic::catch_unwind`, message gardé), `ReplayMismatch` (partie finie, mais `EventLog::replay()` ne redonne
  pas `GameRunner::state()`). Toute issue autre que `Finished` est une **anomalie** : elle est listée avec sa graine
  et la ligne de commande qui la rejoue seule.
- **Mesures par partie** : issue, héros, nombre de décisions, de manches et de tours (`TurnEnded` du journal, par
  joueur) ; pour chaque siège : victoire (oui, non, sans objet), Gloire finale, score final (total du décompte :
  `FinalScore::total` en solo, `PlayerStanding::total` à plusieurs ; rien au bac à sable), temps de réflexion
  (total et pire décision), nombre de décisions prises.
- **Rapport** (`ArenaReport`, `Serialize`) : les arguments, les mesures de chaque partie (dans l'ordre des k), puis
  par siège le taux de victoire (sur les parties finies où la victoire a un sens), Gloire et score moyens (et leur
  écart type, pour juger le bruit), temps de réflexion moyen par décision et pire décision ; décisions, manches et
  tours moyens ; la liste des anomalies. Clés en anglais (identifiants du code, sérialisés par serde).
- **Traces** (`--traces <dossier>`, revue de Mathieu : un fichier unique serait énorme) : un fichier JSONL par
  partie, `game-<k>-seed-<graine>.jsonl`, dans le dossier donné (créé s'il n'existe pas ; un fichier de même nom
  est remplacé). Une ligne par décision, `{"type":"decision","game":k,"seed":…,
  "decision":n,"player":i,"view":{…},"legal_actions":[…],"chosen":c,"thinking_us":t}`, tirée du `DecisionLog`
  (spec #200 : vue, actions légales, choix), puis une dernière ligne `{"type":"result",…}` (les mesures de la partie). Chaque
  fil écrit le fichier de la partie qu'il vient de jouer : le contenu ne dépend pas du nombre de fils.
- **Sérialisation** : `PlayerView`, `Action` et les types qu'ils contiennent dérivent `serde::Serialize` (pas
  `Deserialize`). Beaucoup l'ont déjà (ceux du journal). Piège relevé à la rédaction : JSON n'accepte que des clés
  texte, or la vue a des tables indexées par case (`BTreeMap<Hex, …>` : `enemy_tokens`, `cities`…) ou par
  emplacement (`Map`) ; elles s'écrivent en **liste de paires** `[clé, valeur]` (`#[serde(with = …)]`, une aide
  commune dans arcanum-core). Le format des sauvegardes ne change pas : aucun de ces types n'y entre par un chemin
  nouveau, l'empreinte `tests/format/sauvegarde.yaml` reste identique (C14).
- **Parallélisme** : `std::thread::scope` et un compteur partagé, autant de fils que `--threads` (défaut :
  `std::thread::available_parallelism`). Aucune dépendance nouvelle : `serde_json` est déjà dans l'espace de travail
  (arcanum-players l'ajoute à ses dépendances), les arguments se lisent à la main (pas de `clap`, Q3).
- **Interface en anglais** (revue de Mathieu, D1) : nom de l'exécutable, arguments, valeurs (scénarios, niveaux,
  héros), résumé, messages d'erreur et usage sont en anglais, écrits dans le code, hors `assets/i18n` : c'est un outil
  de développement d'un dépôt public. Les noms de scénarios et de niveaux sont ceux du code en kebab-case
  (`ScenarioId::BlitzConquest` → `blitz-conquest`, `AiLevel::Random` → `random`).

### Départ et préconditions : essai de faisabilité

Essai jetable (non commité) du 2026-12-18, sièges tous `random`, héros `Hero::ALL` dans l'ordre, sur une machine
à 4 cœurs :

| Mesure | Profil de test (debug) | Profil release |
|---|---|---|
| Une partie (Première reconnaissance seule ; Conquête éclair à 2 ; Conquête totale à 4 ; Coopération totale à 3) | 0,3 s ; 0,6 à 1 s ; 1,8 à 3 s ; 1,4 à 2 s | 20 à 32 ms ; 53 à 85 ms ; 120 à 220 ms ; 100 à 133 ms |
| Rejeu du journal (`EventLog::replay`) et comparaison | 0,5 à 3 ms | 0,1 à 0,7 ms |
| Série courte : 16 configurations (chaque scénario à chaque nombre de joueurs permis) × 3 graines = 48 parties, 4 fils | **18 s** | 1,1 s |

- Rejeu identique sur les 60 parties essayées ; jamais de décision sans action légale.
- **Taille des traces** : vue ≈ 6 à 8 Ko et actions légales ≈ 0,7 à 2,7 Ko par décision (mesuré sur leur `Debug`,
  proche du JSON compact), soit **3 à 7 Mo par partie** de 450 à 700 décisions : 1 000 parties tracées pèseraient
  plusieurs Go. Les traces servent donc à quelques parties (`--games 5`), pas aux longues séries (Q2).
- Décisions par partie : Première reconnaissance seule 110 à 125 ; Conquête éclair à 2 : 456 à 716 ; Conquête totale
  à 4 : 672 à 695 ; Coopération totale à 3 : environ 500 (et jusqu'à 2 135 dans l'essai de la spec #200). Plafond
  par défaut : **10 000** décisions.

### Tests existants touchés

- `random_players_finish_every_scenario` et `balayer_les_graines` (`crates/arcanum-players/tests/joueur_aleatoire.rs`,
  spec #200 C8) : **remplacés** par la série courte de l'arène (C12) et par `arena --scenario all` ; leurs aides
  `player_counts` et `play_every_scenario` disparaissent si plus rien ne les lit.
- `ai_seed` (arcanum-ui, `new_game.rs:79`) : déplacée dans arcanum-players, même formule ; ses usages
  (`crates/arcanum-ui/src/new_game.rs:1149`, ré-export `crates/arcanum-ui/src/lib.rs:125`,
  `crates/arcanum-ui/tests/sieges_ia.rs:18, 895, 901-902`) changent d'import, pas de valeur.
- Empreinte des sauvegardes : inchangée (C14).

## Actions et événements

Aucune action ni aucun événement nouveaux.

| Argument de `arena` | Effet | Défaut | Refusé si… |
|---|---|---|---|
| `--scenario <name>` | `sandbox`, `first-reconnaissance`, `solo-conquest`, `blitz-conquest`, `full-conquest`, `blitz-cooperation`, `full-cooperation`, ou `all` (chaque scénario à chaque nombre de joueurs permis) | obligatoire | nom inconnu |
| `--seats <level>,…` | un niveau par siège (`random` seul pour l'instant) ; leur nombre fait le nombre de joueurs | obligatoire, sauf avec `all` | niveau inconnu ; nombre non permis par le scénario |
| `--level <level>` | avec `all` : le niveau de tous les sièges | `random` | sans `all` |
| `--heroes <hero>,…` | fixe les héros, un par siège (`arythea`, `goldyx`, `norowas`, `tovak`) | tirés par partie (Q1) | héros inconnu ou répété ; nombre ≠ sièges ; avec `all` |
| `--games <n>` | nombre de parties (par configuration avec `all`) | 1 | 0 |
| `--seed <g>` | graine de la partie 0 ; partie k : `g + k` | 1 | pas un entier |
| `--max-decisions <n>` | décisions au-delà desquelles une partie est déclarée bloquée | 10 000 | 0 |
| `--threads <n>` | parties jouées en parallèle | nombre de cœurs | 0 |
| `--json` | écrit le rapport en JSON (une ligne) au lieu du résumé | non | — |
| `--traces <dir>` | écrit les traces JSONL, un fichier par partie, dans ce dossier | aucune | chemin qui est un fichier ; dossier impossible à créer |

Code de sortie : 0 sans anomalie, 1 s'il y a au moins une anomalie, 2 pour des arguments refusés (message et usage
sur la sortie d'erreur). `arena --help` affiche l'usage.

## Comportements attendus

Tests dans `crates/arcanum-players/tests/arene.rs` (bibliothèque `arena`), sauf mention ; la lecture des arguments
a ses tests unitaires dans `src/bin/arena.rs` ou un module `arena::args`. Exemples : Conquête éclair
(`ScenarioId::BlitzConquest`), Coopération totale (`FullCooperation`), Conquête en solitaire (`SoloConquest`).

**Parties et statistiques**

- **C1** — `run` sur Conquête éclair, sièges `[Random, Random]`, 4 parties, graine 1 : le rapport a 4 parties, aux
  graines 1, 2, 3, 4, toutes `Finished` ; chaque siège a 4 Gloires finales, et le taux de victoire de chacun est le
  nombre de parties où il est dans `Standings::winners` divisé par 4 (`report_counts_wins_per_seat`).
- **C2** — Victoire selon le scénario : en Coopération totale à 2, les deux sièges ont la même victoire, celle de
  `TeamScore::success` ; en Première reconnaissance seule et au bac à sable, la victoire est « sans objet » et
  n'entre pas dans le taux (`victory_follows_scenario_scoring`) — MKUE p. 18 à 20.
- **C3** — Mesures continues : en Conquête en solitaire, le score d'une partie est `FinalScore::total` de la vue
  finale ; à plusieurs, `PlayerStanding::total` ; les moyennes et écarts types du rapport sont ceux des parties
  finies (`report_has_continuous_scores`).
- **C4** — Tours et manches : le nombre de tours d'un siège est le nombre de `TurnEnded` de ce joueur dans le journal ;
  celui des manches, le numéro de la dernière manche (`report_counts_turns_and_rounds`).
- **C5** — Temps de réflexion : un joueur de test qui attend 5 ms à chaque demande a un temps moyen par décision
  d'au moins 5 ms et un total égal à la somme de ses décisions ; le joueur aléatoire a un temps mesuré mais
  négligeable (`thinking_time_is_measured`).

**Reproductibilité et graines appariées**

- **C6** — Deux `run` de mêmes arguments donnent le même rapport, temps de réflexion exceptés ; avec 1 fil puis 4
  fils, de même (`arena_is_reproducible_whatever_threads`).
- **C7** — La partie k d'une série de graine 1 est la partie 0 d'une série de graine 1 + k : mêmes héros, même
  journal (`game_k_replays_alone`). C'est ce que donne la ligne de commande d'une anomalie (C10).
- **C8** — Héros (Q1) : sans `--heroes`, une partie à 2 joueurs a deux héros distincts de `Hero::ALL`, tirés par la
  graine de partie (les mêmes à chaque lancement), et pas toujours les mêmes d'une partie à l'autre sur 20 parties ;
  avec `--heroes tovak,goldyx`, toutes les parties ont Tovak puis Goldyx (`heroes_drawn_by_game_seed`,
  `heroes_can_be_fixed`). Le tirage des héros n'entre pas dans les générateurs de la partie (ADR 0007) : seule la
  graine de partie le fixe.

**Robustesse du moteur**

- **C9** — Chaque issue anormale est détectée et classée, avec un joueur de test qui la provoque : plafond (un
  plafond de 10 décisions sur une partie qui en demande plus : `DecisionCap`), action hors des légales
  (`EngineError`, `RunnerError::ChoiceOutOfRange`), plantage d'un joueur (`Panic`, son message gardé) ; les autres
  parties de la série continuent (`anomalies_are_classified`). `NoLegalAction` et `ReplayMismatch` ne se
  provoquent pas sans casser le moteur : leur contrôle est vérifié par un test unitaire de la fonction de
  contrôle, sur une liste d'actions vide et sur deux états différents (`detects_missing_legal_action`,
  `detects_replay_mismatch`).
- **C10** — Une anomalie est rapportée avec sa partie k, sa graine et la commande qui la rejoue seule
  (`arena --scenario full-conquest --seats random,random,random,random --seed 5 --games 1`, héros fixés s'ils
  l'étaient) ; avec au moins une anomalie, le code de sortie est 1 (`anomaly_gives_replay_command`).
- **C11** — Le rejeu est contrôlé à la fin de chaque partie finie : `EventLog::replay()` égale l'état du runner
  (`replay_is_checked_after_each_game`, vérifié par un compteur de contrôles du rapport).
- **C12** — **Série courte** (test ordinaire, remplace la C8 de la spec #200) : `--scenario all`, niveau `random`, 3
  parties par configuration (16 configurations, 48 parties), tous les cœurs : aucune anomalie, en moins de 30 s en
  profil de test sur la CI (18 s mesurées sur 4 cœurs) (`short_series_has_no_anomaly`). Le balayage de la spec #200
  (`balayer_les_graines`) devient `arena --scenario all --games 20`, documenté dans `docs/architecture.md`.

**Sorties**

- **C13** — `--json` : une seule ligne de JSON valide, relue par `serde_json::Value` : `config`, `games` (une entrée
  par partie : `game`, `seed`, `heroes`, `outcome`, `decisions`, `rounds`, `seats` avec `won`, `fame`, `score`,
  `turns`, `decisions`, `thinking_us`), `seats` (par siège : `level`, `win_rate`, `mean_fame`, `sd_fame`,
  `mean_score`, `sd_score`, `mean_thinking_us`, `max_thinking_us`), `anomalies` ; ces noms de clés sont fixés par le
  test (l'optimiseur de #304 les lit) (`json_report_has_stable_keys`).
- **C14** — `--traces` sur 2 parties de Conquête éclair : deux fichiers dans le dossier (créé par l'arène),
  `game-0-seed-1.jsonl` et `game-1-seed-2.jsonl` ; chacun a autant de lignes `decision` que de décisions de sa partie,
  puis une ligne `result` ; chaque ligne est du JSON valide ; la ligne
  d'une décision a la vue du joueur qui décide, ses actions légales et l'indice choisi, égaux à ceux du
  `DecisionLog` (`traces_follow_decision_log`). L'empreinte des sauvegardes est inchangée
  (`tests/format/sauvegarde.yaml`, test d'empreinte existant d'arcanum-persistance, inchangé).
- **C15** — Une vue contenant des ennemis sur le plateau (tables indexées par case) se sérialise en JSON sans erreur
  (`view_serializes_with_hex_keys`, arcanum-core).
- **C16** — Résumé lisible (sans `--json`) : une ligne par siège (« Seat 1 (random): 52% wins, fame 38.2 ± 9.1,
  score 12.0 ± 20.3, 0.02 ms per decision »), une ligne de moyennes (« 1000 games, 457 decisions, 4.0 rounds ») et une ligne par anomalie ; vérification par un test qui cherche ces nombres dans le texte, pas sa
  mise en page (`summary_lists_seats_and_anomalies`).

## Cas limites et refus

- **L1** — Arguments refusés (tableau ci-dessus) : code 2, message en anglais qui nomme l'argument fautif, rien
  n'est joué (`bad_arguments_are_refused`, un cas par refus). Exemple : `--seats random` en Conquête éclair donne
  « blitz-conquest takes 2 to 4 players: 1 seat given. ».
- **L2** — `--traces` vers un chemin qui est un fichier, ou un dossier impossible à créer : refusé avant de jouer
  (code 2) (`traces_path_checked_first`).
- **L3** — Toutes les parties en anomalie (taux de victoire sans aucune partie finie) : le rapport donne des taux et
  moyennes absents (`null` en JSON, « — » dans le résumé), sans division par zéro (`no_finished_game_gives_no_rate`).
- **L4** — `--games 1 --threads 8` : un seul fil travaille, les autres s'arrêtent aussitôt (couvert par C6).

## Information cachée

L'arène ne change rien au filtrage : chaque joueur reçoit sa vue et ses actions légales par `GameRunner` (ADR 0002,
spec #200). Les traces ne contiennent que ce que le `DecisionLog` a déjà : pour chaque décision, la vue du joueur qui
décide, jamais l'état ni l'ordre des pioches. Le rapport ne contient que des mesures de fin de partie.

## Libellés (i18n)

Aucun libellé du jeu : l'arène est un outil de développement, comme les scripts ; son texte est en anglais dans le
code (D1). Rien n'entre dans `assets/i18n/*.json`.

## Interface

Aucune dans le jeu. La ligne de commande est décrite dans « Actions et événements » ; chaque argument a son cas
(C1 à C16, L1, L2). Documentation : `docs/architecture.md` (crate arcanum-players : module `arena`, exécutable,
exemples de commandes, série longue de robustesse), `docs/glossaire.md` (« arène »), `docs/reference/index-par-notion.md`
(colonne Spec, ligne joueurs automatiques).

### Raccourcis clavier

Aucun.

## Hors périmètre

- **Paramètres des joueurs** : `--params <siège>=<fichier.ron>` vient avec #201, qui crée les paramètres du joueur
  heuristique ; le joueur aléatoire n'en a pas (Q4). L'arène de cette spec est faite pour l'accueillir : un siège est
  lu par une fonction qui pourra prendre un fichier.
- **Niveaux Facile et Normal** dans `--seats` : #201, qui les ajoute à `AiLevel` ; l'arène les accepte alors sans
  changement (elle passe par `ai_player`).
- **Optimiseur** (boucle de réglage, Elo, auto-jeu) : #304.
- **Délai de réflexion maximal** et abandon d'un joueur trop lent : rien à régler pour le joueur aléatoire ; le pire
  temps de réflexion est rapporté (C5), #201 décidera s'il faut une limite.
- **Lancer l'arène en CI** au-delà de la série courte (C12) : les longues séries se lancent à la demande.
- **Reprise depuis une sauvegarde** (contrôle de `SaveGame` aller-retour) : couvert par les tests d'arcanum-persistance
  (spec #200 C6, C9).

## Découpage proposé

Effort Medium : un fil de code (bibliothèque, exécutable, `Serialize`, docs). Étape mécanique confiable à un modèle
moins cher : les dérivations `Serialize` sur les types de la vue et des actions, guidées par les erreurs de
compilation.

## Questions ouvertes

- **Q1 — Héros par défaut.** (a) Tirés par partie par la graine de partie, distincts : les statistiques mesurent
  l'IA plutôt qu'un héros, et deux séries de même graine restent appariées ; (b) toujours `Hero::ALL` dans l'ordre
  (Arythea, Goldyx, Norowas, Tovak), comme les tests de la spec #200. `--heroes` les fixe dans les deux cas.
  **Proposition : (a).**
- **Q2 — Traces.** 3 à 7 Mo par partie avec la vue complète. (a) Vue complète à chaque décision, comme le demande
  l'issue, et l'on trace peu de parties ; (b) vue réduite (sans le plateau ni les offres) pour tracer de longues
  séries ; (c) pas de vue : graine et journal suffisent à la recalculer, mais il faut rejouer pour lire une
  décision. **Proposition : (a)**, le résumé et `--json` servant aux longues séries.
- **Q3 — Lecture des arguments.** (a) À la main, sans dépendance (une dizaine d'arguments) ; (b) `clap` (licences
  MIT/Apache, compatibles), aide et erreurs plus riches mais une dépendance de plus. **Proposition : (a).**
- **Q4 — `--params`.** (a) Reporté à #201, qui crée les paramètres (le joueur aléatoire n'en a aucun ; une option
  sans effet serait du code sans test qui l'exige) ; (b) l'option dès maintenant, refusée pour `random`.
  **Proposition : (a)**, avec une ligne ajoutée à #201 à la validation.
- **Q5 — Série courte dans les tests ordinaires.** (a) 48 parties (16 configurations × 3 graines), 18 s en profil de
  test sur 4 cœurs, à la place des 16 parties de la C8 de #200 ; (b) une graine par configuration (16 parties,
  ≈ 6 s), comme aujourd'hui. **Proposition : (a)**, « une cinquantaine » demandée par l'issue, contrôles en plus.

## Décisions (Mathieu, revue de la PR #312, 2026-12-18)

- **D1 — Interface en anglais** : exécutable `arena`, arguments, valeurs, résumé et messages en anglais (remplace
  l'ancienne Q4, qui proposait le français).
- **D2 — Traces par partie** : `--traces <dossier>`, un fichier JSONL par partie, au lieu d'un fichier unique qui
  serait énorme (C14, L2).
