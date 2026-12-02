# #74 — Tableau des scores

- Statut : validée (Mathieu, 2026-12-02 : Q1 à Q4 comme proposé, Q5 précisée)
- Issue : #74 (milestone v0.2.0, Effort High : spec codée en deux fils, persistance et session puis écran)
- Dépend de : spec 063 et 064 (fin de partie, décompte final, `FinalScore`), spec 024 (sauvegardes, `SaveGame`), spec #52
  (migration des sauvegardes), spec 080 (fichier tolérant, écriture sûre, dossiers), spec 074 (Menu), spec 078 (écran de
  lancement), spec #55 (horloge `jiff`) ; toutes implémentées
- Livret : aucune règle de jeu. Le décompte affiché est celui de la fenêtre de fin (MKUE p. 15 et p. 19, déjà dans les
  specs 063 et 064)
- Crates touchées : arcanum-core (sérialisation de `FinalScore`, rien d'autre), arcanum-persistance (fichier des scores,
  identifiant et durée de la partie dans la sauvegarde), arcanum-ui (session, fenêtre, Menu, lancement, fenêtre de fin),
  `assets/i18n/` (fr.json, en.json). Aussi : glossaire, `docs/architecture.md`, `docs/verification-manuelle.md`,
  `.gitignore`, `scripts/verif-manuelle.sh`
- Base : issue #74 (besoin), réponses de Mathieu du 2026-12-01 dans l'issue (lecture tolérante, identifiant de partie dans
  la sauvegarde, filtre et tri sur toutes les colonnes, tri par date, compétitif prévu dès maintenant, pas d'effacement,
  colonne du temps passé)

## Objectif

Chaque partie terminée avec un décompte final ajoute une ligne à un **tableau des scores** gardé d'une session à l'autre.
Le joueur l'ouvre depuis le Menu, l'écran de lancement ou la fenêtre de fin, et peut le **trier** et le **filtrer** sur
chaque colonne. Une partie ne s'inscrit qu'une fois, même chargée puis finie à nouveau. Le format prévoit déjà les parties
à plusieurs joueurs (Epic #30).

## Règles

Aucune règle du livret. Décisions que la spec applique :

- **Ce qui s'inscrit** : une partie dont la fin est atteinte (`GameEnded`, spec 063) **et** dont le scénario a un décompte
  (`FinalScoring` autre que `None`) : Première reconnaissance et Conquête en solitaire. Le bac à sable, sans décompte, ne
  s'inscrit pas (Q1).
- **Une seule fois par partie** : chaque partie a un **identifiant de partie**, tiré à la nouvelle partie et écrit dans ses
  sauvegardes (idée de Mathieu). Une ligne de cet identifiant déjà présente : rien n'est ajouté. Ainsi une partie finie,
  chargée depuis une sauvegarde d'avant sa fin et finie de nouveau, ne compte qu'une fois (sa première fin). La graine ne
  suffit pas : le joueur peut la saisir (spec 078) et rejouer la même.
- **Retour en arrière** : `GameEnded` est un point de non-retour (`event/map.rs`, `blocks_undo`) ; une ligne inscrite ne
  peut donc pas être « défaite ».
- **Temps de jeu** : le temps réel passé dans la partie, **fenêtre active** seulement (une fenêtre réduite ou en arrière-plan
  ne compte pas, Q2), arrêté à la fin de la partie. Il est écrit dans chaque sauvegarde (automatique comprise) et repris au
  chargement : charger une sauvegarde plus ancienne reprend son temps à elle. Le retour en arrière ne le diminue pas.
- **Pas d'effacement** (Mathieu) : ni d'une ligne, ni du tableau, depuis le jeu.
- **Lecture tolérante** (Mathieu, comme les préférences de la spec 080) : champ absent = valeur par défaut, champ inconnu
  ignoré, **ligne illisible** (un scénario ou un héros d'une version plus récente, par exemple) ni affichée ni perdue : elle
  est réécrite telle quelle quand une ligne s'ajoute.
- **Rien dans la partie** : le tableau n'est ni dans l'état, ni dans le journal ; il n'est lu et écrit que par l'UI.

## Modèle

Termes ajoutés au glossaire (nouvelle section « Tableau des scores (spec #74) ») :

| Français | Code | Sens |
|---|---|---|
| Tableau des scores | `ScoreTable` (persistance), `ScoresWindow` (UI) | Les parties terminées, une ligne par joueur humain de ce poste dans chaque partie. |
| Fichier des scores | `scores.json` | Fichier JSON du tableau, dans le dossier des scores. |
| Partie inscrite | `ScoreRecord` | Ce que le fichier garde d'une partie terminée. |
| Identifiant de partie | `GameId` | Texte tiré à la nouvelle partie, écrit dans ses sauvegardes ; une partie ne s'inscrit qu'une fois. |
| Temps de jeu | `played_seconds` | Secondes passées dans la partie, fenêtre active, jusqu'à sa fin. |

### Le fichier des scores

```json
{
  "version": 1,
  "games": [
    {
      "game_id": "0f3a9c…",
      "ended_at": "2026-12-01T21:14:05+01:00",
      "scenario": "SoloConquest",
      "played_seconds": 9420,
      "dummy_hero": "Goldyx",
      "outcome": "Accomplished",
      "players": [
        { "hero": "Tovak", "rank": 1, "total": 187, "score": { "fame": 120, "crystals": 4, "…": "…" } }
      ]
    }
  ]
}
```

- **Une partie** (`ScoreRecord`) : `game_id`, `ended_at` (RFC 3339 local, même format que `SaveSummary::saved_at`),
  `scenario` (`ScenarioId`), `played_seconds`, `dummy_hero` (`Option<Hero>` : le héros du fantôme, `PlayerView::dummy`),
  `outcome` (`Accomplished` ou `Failed` pour un scénario de conquête, d'après `ConquestScore::all_conquered` comme la fenêtre
  de fin ; absent sinon), `players`.
- **Un joueur** (`ScoreRecordPlayer`), **seulement les joueurs humains de ce poste** (Q5) : un joueur automatique ou un
  futur joueur en réseau n'a pas de ligne, mais compte pour la place des autres. Champs : `hero`,
  `rank` (place à la fin, 1 en solo ; Epic #30 dira comment départager), `total` (le score final tel qu'affiché à la fin,
  gardé même si le calcul change plus tard) et `score` (le `FinalScore` complet, `conquest` compris, pour le détail).
  **Compétitif prévu dès maintenant** (Mathieu) : plusieurs joueurs par partie, chacun sa place et son score ; la spec ne
  remplit que le solo.
- **arcanum-core** : `FinalScore` et `ConquestScore` dérivent `Serialize` et `Deserialize` (seul changement du moteur).
- **arcanum-persistance**, nouveau module `scores` : `ScoreTable` (les parties lues, plus les lignes illisibles gardées en
  JSON brut), `load(path)`, `append(path, record)` (lit, n'ajoute rien si l'identifiant y est, écrit). Écriture sûre
  (fichier temporaire puis renommage) et dossier créé s'il manque, comme `preferences::save`. `version` autre que 1 : `warn`,
  la lecture continue. Erreurs typées (`thiserror`). Aucune dépendance nouvelle.

### Le dossier des scores

Fonction pure `choose_scores_dir`, même ordre que `choose_saves_dir` (spec 024) :

1. `ARCANUM_SCORES_DIR` si posée et non vide ;
2. lancé par cargo : `scores/` à la racine du dépôt (ajouté au `.gitignore`, comme `saves/`) ;
3. sinon `scores/` dans le dossier de données de l'utilisateur, à côté de `saves/` (`~/.local/share/iter-arcanum/scores/`
   sous Linux).

Le fichier n'est pas dans `saves/` : la liste des sauvegardes y lit tous les `.json`.

### L'identifiant et le temps de jeu dans la sauvegarde

`SaveGame` gagne deux champs, **sans changer `EVENT_FORMAT_VERSION`** : ils sont hors du journal, lus avec
`#[serde(default)]`, et une version plus ancienne du jeu ignore les champs inconnus. Aucune migration (spec #52) n'est donc
nécessaire.

- `game_id` : 32 chiffres hexadécimaux tirés de l'horloge en nanosecondes et de la graine (comme `clock_seed`, spec 002).
  **Sauvegarde sans identifiant** (écrite par v0.1.0 ou une version de dev antérieure) : l'identifiant est dérivé du journal
  qu'elle contient (empreinte FNV-1a de son JSON, préfixée `legacy-`). Deux chargements du même fichier donnent le même
  identifiant ; deux parties distinctes, même de même graine, en ont deux.
- `played_seconds` : absent = 0.

La session (`GameSession`) tient l'identifiant et le temps de jeu de la partie en cours. Nouvelle partie : identifiant neuf,
temps 0. Chargement : ceux du fichier. L'application lui donne à chaque image le temps écoulé et si la fenêtre est active
(`GameSession::advance_play_time(elapsed, focused)`), testable sans fenêtre comme `with_clock`.

### Quand la ligne s'inscrit

```
run_frame ─► partie finie (view.game_end) et décompte (view.final_score) ?
               └─ oui, pas encore inscrite dans cette session ─► append(scores.json, ligne)
                                                                  ├─ identifiant déjà là : rien (info dans les logs)
                                                                  ├─ ajoutée : info dans les logs
                                                                  └─ échec d'écriture : error dans les logs + Notice
```

Une partie chargée **déjà finie** passe par le même chemin : inscrite si elle ne l'était pas (sauvegarde venue d'un autre
poste), sinon rien.

## Actions et événements

Aucune action ni événement de jeu. Commandes d'écran nouvelles (`Command`) :

| Commande | Effet |
|---|---|
| `Command::OpenScores` | Lit le fichier des scores et ouvre la fenêtre (la ferme si elle est ouverte). |
| `Command::CloseScores` | Ferme la fenêtre. |
| `Command::SortScores(ScoreColumn)` | Trie sur la colonne ; sur la colonne déjà triée, inverse le sens. |
| `Command::FilterScores(ScoreColumn, Option<usize>)` | Filtre la colonne sur la valeur n° i de sa liste (`None` = toutes). |

`ScoreColumn` : `Date`, `Scenario`, `Hero`, `Dummy`, `Result`, `Score`, `Duration`. Filtres et tri vivent dans la session,
pas dans le fichier : ils repartent des valeurs par défaut à chaque lancement.

## Comportements attendus

Chaque cas devient au moins un test (nom indicatif entre parenthèses). Dossiers temporaires (`tempfile`), horloge et temps
injectés. Parties de test : celles déjà utilisées par les tests de fin de partie de l'UI (Première reconnaissance et
Conquête en solitaire menées à leur fin, specs 063 et 064), le bac à sable de `barre_de_menu.rs`.

**Le fichier (arcanum-persistance)**

- **C1** — Ajouter une partie à un fichier absent le crée (dossier compris) ; relu, il rend la même partie, `FinalScore`
  compris ; aucun fichier temporaire ne reste (`appending_to_missing_file_creates_it`).
- **C2** — Ajouter une partie dont l'identifiant est déjà dans le fichier ne change pas le fichier
  (`same_game_is_recorded_once`).
- **C3** — Un fichier avec un champ inconnu, un champ absent (`dummy_hero`) et `"version": 2` se lit, avec un `warn` pour la
  version (`scores_file_is_read_tolerantly`).
- **C4** — Une partie illisible (`"scenario": "GrandConquest"`) n'est pas dans les parties lues, mais reste dans le fichier,
  inchangée, après l'ajout d'une autre (`unreadable_record_is_kept_on_append`).
- **C5** — Fichier qui n'est pas du JSON : `load` rend une erreur ; `append` ne l'écrase pas et rend une erreur
  (`invalid_scores_file_is_not_overwritten`).
- **C6** — `choose_scores_dir` : `ARCANUM_SCORES_DIR` l'emporte, vide il est sauté ; lancé par cargo, `scores/` du dépôt ;
  sinon `scores/` du dossier de données (`scores_dir_choice`), même forme que `saves_dir_choice`.

**La sauvegarde**

- **C7** — Une sauvegarde écrite puis rechargée garde son identifiant et son temps de jeu
  (`save_keeps_game_id_and_play_time`).
- **C8** — Une sauvegarde sans `game_id` ni `played_seconds` (témoin du format de v0.1.0, spec #52) se charge : temps 0,
  identifiant `legacy-…` ; la recharger donne le même identifiant ; une autre sauvegarde sans identifiant en donne un autre
  (`legacy_save_gets_stable_game_id`).
- **C9** — Deux nouvelles parties de même graine ont deux identifiants différents (`new_games_get_distinct_ids`).

**Le temps de jeu (session)**

- **C10** — 90 s fenêtre active puis 60 s fenêtre inactive : 90 s de jeu (`play_time_counts_focused_window_only`).
- **C11** — Après la fin de la partie, le temps n'avance plus (`play_time_stops_at_game_end`).
- **C12** — Un retour en arrière ne diminue pas le temps (`undo_keeps_play_time`).

**L'inscription (session)**

- **C13** — Conquête en solitaire menée à sa fin : une partie s'ajoute au fichier, avec scénario, héros, héros du fantôme,
  `outcome`, un joueur humain de place 1, son total égal à celui de la fenêtre de fin et son `FinalScore` ; `ended_at` vient
  de l'horloge injectée ; `played_seconds` du temps donné (`finished_game_is_recorded`).
- **C14** — Première reconnaissance menée à sa fin : inscrite sans `outcome` (`first_reconnaissance_has_no_outcome`).
- **C15** — Partie finie, sauvegardée, rechargée : rien ne s'ajoute ; sauvegarde d'avant la fin, rechargée et finie de
  nouveau : rien ne s'ajoute (`reloaded_game_is_not_recorded_twice`).
- **C16** — Bac à sable mené à sa fin (dernière manche) : rien n'est inscrit (`sandbox_is_not_recorded`).
- **C17** — Dossier des scores impossible à écrire (un fichier à sa place) : la partie continue, `error` dans les logs, et la
  barre de menu montre « Score non enregistré » (`score_write_failure_shows_notice`).

**La fenêtre (session, sans egui)**

- **C18** — Le Menu a un élément « Tableau des scores… » entre « À propos… » et le séparateur de Quitter, toujours actif,
  sans touche ; l'écran de lancement a un bouton du même libellé à côté de « Préférences… » ; la fenêtre de fin a un bouton
  « Tableau des scores… » à côté de « Nouvelle partie… » (`scores_window_is_reachable`).
- **C19** — Trois parties inscrites (dates, scénarios et héros différents) : la fenêtre a une ligne par joueur humain de chaque
  partie, colonnes dans l'ordre Date, Scénario, Héros, Joueur fantôme, Résultat, Score, Durée, triées par date décroissante
  (`scores_window_lists_games_newest_first`).
- **C20** — Texte des cellules : date « 2026-12-01 21:14 » (`display_date`, spec 024), scénario et héros par leurs clés
  (`label_key`), fantôme « — » s'il n'y en a pas, résultat « Mission accomplie » / « Mission échouée » / « Terminée »,
  durée « 2 h 37 » (ou « 12 min » sous une heure) (`score_cells_text`).
- **C21** — L'infobulle du score redonne le détail de la fenêtre de fin (gloire, Hauts Faits, lignes de conquête), mêmes
  textes que `ScoreWindow::lines` (`score_tooltip_repeats_final_score`).
- **C22** — Trier sur Score : croissant, puis décroissant au second clic ; sur Durée et Date : par valeur, pas par texte ;
  sur les autres colonnes : par texte affiché ; l'en-tête trié porte « ⏶ » ou « ⏷ » (`sorting_by_each_column`).
- **C23** — Filtres : Scénario, Héros, Joueur fantôme et Résultat proposent « Tous » puis les valeurs présentes ; Date
  propose « Toutes », « 7 derniers jours », « 30 derniers jours », « Cette année » ; Score et Durée proposent « Tous » puis
  des seuils (« 100 et plus », « 150 et plus », « 200 et plus » ; « 1 h et plus », « 2 h et plus », « 3 h et plus »). Les
  filtres se cumulent (Q3) (`filters_combine`).
- **C24** — Aucune partie inscrite, ou aucune ligne qui passe les filtres : un message à la place du tableau
  (`empty_scores_window_shows_message`).
- **C25** — Échap ferme la fenêtre (`escape_closes_scores_window`).

**Tests existants touchés** (recherchés là où le Menu et les boutons sont utilisés) : `menu_lists_commands_with_keys`
(`barre_de_menu.rs`, liste des éléments), `bar_stays_during_combat` (`icones.rs`, 13 éléments deviennent 14), les listes du
Menu de `a_propos.rs` et `preferences.rs`, les tests du pied de l'écran de lancement (spec 080, C23) et ceux des boutons de
la fenêtre de fin (spec 064). `score_window` est découpé : ses lignes deviennent `score_lines(&FinalScore, catalog)`,
réutilisée par l'infobulle (C21), sans changer ce qu'elle affiche.

## Cas limites et refus

- **L1** — Fenêtre ouverte quand la partie en cours finit : elle se relit et montre la nouvelle ligne.
- **L2** — Fichier des scores illisible au moment d'ouvrir la fenêtre : la fenêtre s'ouvre avec le message « Tableau des
  scores illisible », `error` dans les logs ; le fichier n'est pas réécrit (C5).
- **L3** — Partie finie pendant une session lancée avec `--lang` : la ligne ne garde que des identifiants
  (`ScenarioId`, `Hero`), jamais de texte traduit ; changer de langue retraduit tout le tableau.

## Information cachée

Rien de caché : le tableau ne montre que des parties finies, dont le décompte est déjà public (`PlayerView::final_score`,
spec 063). Champs lus à l'inscription : `PlayerView::game_end`, `final_score`, `scenario`, `dummy` (héros), `hero`. Aucun
champ de vue ajouté.

## Libellés (i18n)

Nouvelles clés (groupe `scores`, absent de `fr.json` à la rédaction) :

| Clé | fr | en |
|---|---|---|
| `scores.button` | Tableau des scores… | Scoreboard… |
| `scores.title` | Tableau des scores | Scoreboard |
| `scores.column.date` | Date | Date |
| `scores.column.scenario` | Scénario | Scenario |
| `scores.column.hero` | Héros | Hero |
| `scores.column.dummy` | Joueur fantôme | Dummy player |
| `scores.column.result` | Résultat | Result |
| `scores.column.score` | Score | Score |
| `scores.column.duration` | Durée | Time played |
| `scores.result.accomplished` | Mission accomplie | Mission accomplished |
| `scores.result.failed` | Mission échouée | Mission failed |
| `scores.result.finished` | Terminée | Finished |
| `scores.no_dummy` | — | — |
| `scores.duration.hours` | {hours} h {minutes} | {hours} h {minutes} |
| `scores.duration.minutes` | {minutes} min | {minutes} min |
| `scores.filter.all` | Tous | All |
| `scores.filter.all_dates` | Toutes | All |
| `scores.filter.last_7_days` | 7 derniers jours | Last 7 days |
| `scores.filter.last_30_days` | 30 derniers jours | Last 30 days |
| `scores.filter.this_year` | Cette année | This year |
| `scores.filter.score_at_least` | {score} et plus | {score} or more |
| `scores.filter.hours_at_least` | {hours} h et plus | {hours} h or more |
| `scores.empty` | Aucune partie terminée pour l'instant. | No finished game yet. |
| `scores.no_match` | Aucune partie ne correspond aux filtres. | No game matches the filters. |
| `scores.unreadable` | Tableau des scores illisible. | The scoreboard file cannot be read. |
| `scores.not_recorded` | Score non enregistré (voir les logs). | Score not recorded (see the logs). |

`{minutes}` est écrit sur deux chiffres (« 2 h 07 »). « ▲ » et « ▼ » manquent aux polices d'egui (vu à
l'implémentation) : l'en-tête trié porte « ⏶ » ou « ⏷ », qu'egui emploie pour ses propres tableaux, gardés par le test
`default_fonts_draw_sort_arrows`. « Fermer » du tableau : clé `scores.close` (« Fermer » / « Close »), ajoutée à
l'implémentation.

Clés réutilisées : `about.button` (« À propos… ») et `preferences.button` (« Préférences… ») pour placer l'élément ;
`new_game.button` (« Nouvelle partie… ») dans la fenêtre de fin ; les libellés `score.*` du détail (C21) ; les noms des
héros (`hero.<nom>.name`) et des scénarios (`ScenarioId::label_key`). Le message de la barre de menu (`Notice::ScoreNotRecorded`, nouveau) suit `save.auto_failed` (« Sauvegarde automatique impossible
(voir les logs). »), rangé dans `controls.rs`.

## Interface

- **Élément du Menu** « Tableau des scores… » et **bouton** sur l'écran de lancement et dans la fenêtre de fin (C18).
- **Fenêtre** « Tableau des scores » redimensionnable, par-dessus la partie, avec une ligne de filtres (une liste déroulante
  par colonne) au-dessus d'un tableau à en-têtes cliquables (`egui_extras::TableBuilder`, déjà dépendance) qui défile
  verticalement (C19, C22, C23). Mise en page : vérification à l'œil.
- **Infobulle du score** : le détail (C21).
- **Message** à la place du tableau vide (C24, L2).
- **Barre de menu** : « Score non enregistré » (C17).

Parties préparées (`docs/verification-manuelle.md`), avec `ARCANUM_SCORES_DIR` posé par `scripts/verif-manuelle.sh` sur un
dossier temporaire garni d'un fichier de démonstration :

- `scores-remplis` : bac à sable en cours, fichier des scores de 12 parties (deux scénarios, quatre héros, avec et sans
  fantôme, accomplies et échouées). On y vérifie le tableau, le tri, les filtres et l'infobulle.
- `conquete-echouee` (déjà là, spec 064 ; tient lieu de `conquete-fin`, prévue à la rédaction et identique) : Conquête en
  solitaire au dernier tour, fichier des scores vide ; finir le tour montre la fenêtre de fin, dont le bouton ouvre le
  tableau avec la nouvelle ligne.

### Raccourcis clavier

Aucun (Q4). Échap ferme la fenêtre, comme les autres (C25).

## Hors périmètre

- Colonnes et classement des parties à plusieurs joueurs : le format les prévoit (`players`, `rank`), l'écran les
  montrera avec l'Epic #30.
- Effacer, exporter ou partager le tableau.
- Mettre en valeur la ligne de la partie qui vient de finir.

## Questions ouvertes

Aucune. Décisions de Mathieu (2026-12-02) :

- **Q1** — Le bac à sable, sans décompte, ne s'inscrit pas (C16).
- **Q2** — Le temps de jeu ne compte que la fenêtre active (C10).
- **Q3** — Filtres de Date, Score et Durée par listes fixes de périodes et de seuils (C23).
- **Q4** — Pas de touche pour ouvrir le tableau.
- **Q5** — Seuls les joueurs humains jouant sur ce poste sont inscrits, une ligne chacun : cela exclut à terme les joueurs
  automatiques et les joueurs en réseau, et inclut les joueurs d'une partie compétitive ou coopérative sur le même poste.
