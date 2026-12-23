# #307 — Tableau des scores : une ligne par partie

- Statut : implémentée (validée par Mathieu le 2026-12-23 : Q1 à Q3 comme proposé, D1 à D4 ; aspect du détail validé sur la maquette)
- Issue : #307 (Epic #199, milestone v0.6.0, Effort Medium : codée en un fil)
- Dépend de : spec #74 (tableau des scores), spec #192 (décompte à plusieurs), spec #193 (conquêtes à plusieurs), spec #198 (score
  d'équipe), spec #200 (sièges d'ordinateur) ; toutes implémentées
- Livret : aucune règle nouvelle. Le détail reprend le décompte de la fenêtre de fin (MKUE p. 15, p. 19, p. 20)
- Crates touchées : arcanum-core (sérialisation seulement), arcanum-persistance, arcanum-ui, `assets/i18n/`
- Maquette : branche `maquette/307-tableau-par-partie` (ligne dépliable, détail habillé, filtres, champs du fichier, fichier de
  démonstration)
- Sans objet : Critères mesurés, Raccourcis clavier

## Objectif

Une ligne du tableau des scores est une **partie**, et non plus un joueur d'une partie. Un clic la **déplie** : le décompte de chaque
joueur, humain ou ordinateur, comme dans la fenêtre de fin. Le tri et les filtres portent sur des parties.

## Règles

- **Décompte** (MKUE p. 15 ; p. 19 et p. 20, *Scoring*) : rien n'est recalculé ; le détail montre ce que la fenêtre de fin a montré.
- **Vainqueur** (MKUE p. 18 et p. 19) : la place 1 du décompte ; plusieurs noms à égalité. En coopération, l'équipe ou personne
  (MKUE p. 20). En solo, personne.

## Modèle

Termes ajoutés au glossaire : **détail d'une partie** (`ScoreDetail`), **vainqueur** (colonne du tableau).

### Ce que le fichier garde en plus

Le fichier garde déjà une entrée par partie : seules des données manquent pour redonner la fenêtre de fin. Champs nouveaux, tous
facultatifs (`#[serde(default)]`, omis s'ils sont vides) :

| Où | Champ | Contenu |
|---|---|---|
| `ScoreRecord` | `team` | En coopération, le score d'équipe (`TeamScore`) : valeurs retenues, leur joueur, lignes de conquête. |
| `ScoreRecordPlayer` | `player` | Le numéro du joueur dans la partie (`PlayerId`), auquel `team` renvoie, et le « n » de « Joueur n ». |
| `ScoreRecordPlayer` | `ai` | Le niveau de l'ordinateur (`AiLevel`) ; absent pour un humain. |
| `ScoreRecordPlayer` | `titles`, `city_title` | Les titres du joueur et leur bonus. |

`outcome` s'inscrit aussi pour une conquête compétitive (`Standings::all_cities_conquered`), que la fenêtre de fin montre déjà
(spec #193, C28) et que le fichier ne gardait pas.

`SCORES_VERSION` reste 1 : aucune migration. Une version plus ancienne du jeu ignore ces champs (spec #74, lecture tolérante).
arcanum-core : `Achievement`, `TeamScore` et `TeamAchievement` dérivent aussi `Deserialize`, rien d'autre.

### Les colonnes

`ScoreColumn` : `Date`, `Scenario`, `Players`, `Result`, `Winner`, `Score`, `Duration`. `Hero` et `Dummy` disparaissent : le héros est
dans Joueurs, le joueur fantôme dans le détail (D2).

- **Joueurs** : dans l'ordre des places (à égalité, l'ordre du fichier), « Léa (Arythea), Ordinateur 2 (Tovak, niveau Facile) ». En
  solo, le héros seul. Sans nom saisi, « Joueur n » ou « Ordinateur n » ; sans numéro non plus (partie d'avant), le héros seul.
- **Vainqueur** : les noms des joueurs de place 1 d'une partie compétitive ; « Équipe » pour une coopération accomplie ; « — » sinon.
- **Score** (D1) : le meilleur total d'un **humain** ; en coopération, le score d'équipe ; en solo, le score du joueur.

Une partie est une **coopération** si elle a `team` ou, inscrite avant cette spec, si le décompte de son scénario est
`FinalScoring::Cooperative`.

### Commandes

`Command::ToggleScoreDetail(usize)` : déplie la partie n° i **du fichier lu**, ou la replie. Le numéro ne dépend ni du tri, ni des filtres,
ni de la langue (la maquette prend celui de la ligne affichée, à ne pas reprendre). Une seule partie dépliée à la fois (D3).

## Comportements attendus

Parties de test, ajoutées à celles de `tableau_des_scores.rs` :

- **R** : Première reconnaissance, 19 décembre, Léa (Arythea, 68, place 1), Ordinateur 2 (Tovak, Facile, 49, place 2).
- **E** : Conquête éclair accomplie, 20 décembre, Ordinateur 3 (Tovak, Normal, 95), Léa (Arythea, 91), Max (Goldyx, 88), Ordinateur 4
  (Norowas, Facile, 51).
- **T** : Coopération totale accomplie, 21 décembre, Léa (Arythea) et Ordinateur 2 (Goldyx, Normal), équipe 156, fantôme Norowas.

Ces trois parties sont celles du fichier de démonstration de la maquette, avec leur décompte complet.

**L'inscription**

- **C1** — Une partie Léa et Ordinateur 2 menée à sa fin : `player` et `ai` de chacun, `None` pour Léa, son niveau pour l'ordinateur ;
  `titles` et `city_title` égaux à ceux de `Standings` (`record_keeps_seats_and_titles`).
- **C2** — Une coopération finie : `team` égal à `Standings::team` ; places et totaux comme aujourd'hui (spec #198, C32,
  `cooperation_score_record`) (`record_keeps_team_score`).
- **C3** — Une conquête compétitive finie : `outcome` accomplie si toutes les cités sont conquises, échouée sinon ; Première
  reconnaissance à plusieurs : absent (`competitive_conquest_has_outcome`).
- **C4** — Écrite puis relue, une partie avec tous les champs nouveaux est la même ; une partie sans eux se lit, champs absents
  (`new_fields_round_trip_and_default`).

**La ligne**

- **C5** — R, E, T et les trois parties solo de la spec #74 : six lignes, une par partie, par date décroissante ; colonnes Date, Scénario,
  Joueurs, Résultat, Vainqueur, Score, Durée (`one_row_per_game`).
- **C6** — Joueurs : R « Léa (Arythea), Ordinateur 2 (Tovak, niveau Facile) » ; E commence par « Ordinateur 3 (Tovak, niveau Normal) » ;
  un solo « Tovak » (`players_cell_names_heroes_and_computers`).
- **C7** — Vainqueur : R « Léa » ; E « Ordinateur 3 » ; deux premiers à égalité « Léa, Sam » ; T « Équipe » ; coopération échouée et solo
  « — » (`winner_cell`) — MKUE p. 18 à 20.
- **C8** — Score : R 68 ; E 91, le meilleur humain, et non 95 ; T 156 ; solo, le total du joueur (`score_cell_is_best_human`).

**Le détail**

- **C9** — Déplier R puis E : seule E est dépliée ; la même commande la replie. Trier, filtrer ou changer de langue garde E dépliée tant
  que sa ligne passe les filtres ; fermer puis rouvrir la fenêtre repart tout replié (`one_game_unfolded_at_a_time`).
- **C10** — Détail d'une partie compétitive : une colonne par joueur dans l'ordre des places, avec son nom, son héros, son niveau si c'est un
  ordinateur, et sa place ; les joueurs de place 1 sont marqués vainqueurs. Points de la Gloire, des six Hauts Faits et des cités, titres et
  totaux égaux à ceux de la fenêtre de fin de la même partie. E : Ordinateur 3 a « 10 » et « titre +3 » au Commandant, « 7 », « titre +5 » et
  « Seigneur 1 · contributeur 0 » aux Cités, 95 au total (`competitive_detail_matches_end_window`) — MKUE p. 15, p. 19.
- **C11** — Détail d'une coopération : une colonne par joueur, sans place ni total, puis la colonne Équipe, qui porte pour chaque ligne la
  valeur retenue et son joueur, et le total 156 ; elle est marquée vainqueur si la mission est accomplie. Le bloc « Conquête » a les lignes
  de l'équipe, « Joueur fantôme : Norowas » est au-dessus. Mêmes valeurs que la fenêtre de fin (`cooperative_detail_matches_end_window`)
  — MKUE p. 20.
- **C12** — Détail d'un solo : une colonne au nom du héros, sans place ni vainqueur ; les points et les comptes de `score_lines`
  (« 0 artefact(s), 4 cristaux »), le bloc « Conquête » de Conquête en solitaire (absent de Première reconnaissance), le total, le joueur
  fantôme s'il y en a un (`solo_detail_matches_final_score`).

**Tri et filtres**

- **C13** — Score, Durée et Date se trient par valeur, les autres colonnes par texte affiché ; à égalité, la plus récente d'abord
  (`sorting_by_each_column`, adapté).
- **C14** — Filtre Joueurs : « Tous », puis parmi « Un joueur », « Plusieurs joueurs », « Avec ordinateur » et les quatre héros ceux qui
  gardent au moins une partie. Un héros garde les parties où un **humain** le joue : Tovak garde un solo de Tovak, ni R ni E
  (`players_filter`).
- **C15** — Filtre Vainqueur : « Tous », puis parmi « Humain », « Ordinateur », « Équipe » et « — » ceux qui gardent au moins une partie.
  Une victoire partagée entre un humain et un ordinateur passe les deux premiers (`winner_filter`).
- **C16** — Le filtre Score porte sur le score affiché : « 100 et plus » écarte E (91). Les autres filtres sont inchangés et se cumulent
  (spec #74, C23) (`filters_combine`, adapté).

### Tests existants modifiés

- `crates/arcanum-ui/tests/tableau_des_scores.rs` : `scores_window_lists_games_newest_first`, `score_cells_text`,
  `sorting_by_each_column` et `filters_combine` (colonnes Héros et Joueur fantôme remplacées) ; `score_tooltip_repeats_final_score`
  devient C12 (l'infobulle disparaît).
- `sieges_ia.rs`, `score_records_ai_like_a_player` : complété par C1. `ecran_partage.rs`, `multiplayer_game_recorded_with_ranks` et
  `cooperation.rs`, `cooperation_score_record` : inchangés, ils lisent des champs qui restent.
- Constructions de `ScoreRecord` et `ScoreRecordPlayer` (`crates/arcanum-persistance/tests/scores.rs`, `parties_preparees.rs`,
  `tableau_des_scores.rs`) : champs nouveaux.
- `demo_scores_file_matches_its_construction` : 15 parties au lieu de 12, avec R, E et T.

## Cas limites et refus

- **L1** — **Parties inscrites avant cette spec** : gardées et affichées. Sans `titles`, le détail montre les points sans les titres, et le
  total, lui, les compte ; sans `team`, une coopération montre les colonnes des joueurs, chacune avec le total de
  l'équipe, sans colonne Équipe ni bloc « Conquête » ; une conquête
  compétitive reste « Terminée ». Rien n'est deviné (`older_records_show_what_they_hold`).
- **L2** — Sans `ai`, un joueur compte comme humain. Seules les parties contre l'ordinateur finies avec une version de développement de la
  v0.6.0 sont concernées : la v0.5.0 n'a pas d'ordinateur.
- **L3** — Partie sans joueur dans le fichier (`players` vide ou absent) : ni ligne ni filtre, comme aujourd'hui
  (`game_without_players_has_no_row`).
- **L4** — Partie sans humain (l'écran l'interdit, spec #200 L2) : Score prend le meilleur total.
- **L5** — La partie en cours s'inscrit, fenêtre ouverte (spec #74, L1) : le tableau se relit et la partie dépliée le reste.
- **L6** — `ToggleScoreDetail` d'un numéro hors du fichier : sans effet.

## Interactions avec l'existant

| Point | Question | Cas |
|---|---|---|
| Nombre de joueurs | Solo, compétitif et coopération ont chacun leur ligne et leur détail. | C5 à C12 |
| Ordinateur | Inscrit avec son niveau, marqué dans la ligne et le détail. | C1, C6, C14, C15 |
| Fichier des scores | Champs facultatifs, sans migration, lisible par la v0.5.0. | C4, L1, L2 |
| Commandes pendant le tour de l'ordinateur, un passage ou un résultat de combat | `ToggleScoreDetail` suit `SortScores` et `FilterScores`, traitées par `ClientSession` avant la partie (`scores_command`). | C9 |

Non concernés : retour en arrière, sauvegarde des parties, tutoriel et explications, temps de calcul.

## Information cachée

Rien de caché : les parties sont finies. Champs lus en plus à l'inscription : `PlayerView::seats` et, dans `final_scores`, `titles`,
`city_title`, `team` et `all_cities_conquered`. Aucun champ de vue ajouté.

## Libellés (i18n)

| Clé | fr | en | Paramètres |
|---|---|---|---|
| `scores.column.players` | Joueurs | Players | |
| `scores.column.winner` | Vainqueur | Winner | |
| `scores.ai_player` | {name} ({hero}, niveau {level}) | {name} ({hero}, {level} level) | `level` : `ai.level.*` |
| `scores.no_winner` | — | — | |
| `scores.dummy` | Joueur fantôme : {hero} | Dummy player: {hero} | |
| `scores.hero_level` | {hero} · niveau {level} | {hero} · {level} level | `level` : `ai.level.*` |
| `scores.title_bonus` | titre {bonus} | title {bonus} | `bonus` : « +3 », « −3 » |
| `scores.cities` | Cités | Cities | |
| `scores.cities_note` | Seigneur {leader} · contributeur {contributor} | Leader {leader} · contributor {contributor} | |
| `scores.conquest` | Conquête | Conquest | |
| `scores.total` | Score final | Final score | |
| `scores.filter.one_player` | Un joueur | One player | |
| `scores.filter.several_players` | Plusieurs joueurs | Several players | |
| `scores.filter.with_ai` | Avec ordinateur | With computer | |
| `scores.filter.human` | Humain | Human | |
| `scores.filter.computer` | Ordinateur | Computer | |

Retirées, sans autre usage : `scores.column.hero`, `scores.column.dummy`, `scores.no_dummy`.

Réutilisées : `player.name_with_hero` (« {name} ({hero}) »), `player.default_name` (« Joueur {n} »), `player.default_ai_name`
(« Ordinateur {n} »), `score.team` (« Équipe » / « Team »), `scores.result.*` (sous « Équipe ») et les lignes de `score_lines`
et de `conquest_lines`, coupées en libellé, compte et points.

## Interface

- **Ligne** : un triangle à gauche, puis les sept cellules (C5 à C8, `ScoreRow::cells`). Un clic n'importe où sur la ligne la déplie ou la
  replie (C9, `ScoreRow::toggle`). Triangle dessiné par egui (`paint_default_icon`), sans glyphe à vérifier.
- **Joueurs trop longs** : coupés par « … », texte entier au survol. Vérification à l'œil.
- **Détail** (C10 à C12, `ScoreRow::detail`), habillé comme sur la maquette (D4) : un cadre sombre sous la ligne, sur toute la largeur, qui
  défile avec le tableau. Vérification à l'œil contre la maquette :
  - en tête de colonne, le médaillon du héros (`hero_image`), la place en pastille, le nom, et dessous le héros et le niveau ; l'équipe a son
    initiale cerclée d'or ;
  - la colonne du vainqueur sur un fond doré léger, bordé d'or ;
  - les points alignés à droite, les zéros atténués, le titre en pastille dorée, les comptes et le joueur retenu en petit et gris ;
  - un filet entre les lignes, un filet doré au-dessus du total, écrit plus gros ;
  - à droite, le bloc « Conquête » du solo et de la coopération.
- Le détail est dessiné après le tableau, car `egui_extras` coupe ce qui dépasse d'une cellule (vu sur la maquette).
- **Fenêtre** : 1 180 points de large par défaut au lieu de 900, dans la limite de l'écran ; si le détail à quatre joueurs n'y tient pas, il
  défile horizontalement. Vérification à l'œil en 1600 × 900 et 1280 × 800.
- La fenêtre de fin garde son aspect. Le détail lit les mêmes fonctions (`score_lines`, `conquest_lines`, `signed` de `screen/score.rs`), et
  C10 à C12 vérifient que les valeurs sont les mêmes.

**Partie préparée** : `scores-remplis` (existe), dont le fichier de démonstration gagne R, E et T. On y vérifie la ligne, les trois
détails, le tri et les filtres.

## Hors périmètre

- Raison de la fin de partie dans le détail.
- Habiller de même la fenêtre de fin.
- Statistiques par joueur, graphiques, effacement ou export du tableau.
- Recalcul des titres des parties d'avant.

## Questions ouvertes

Aucune.

## Décisions

- **D1** (Mathieu, 2026-12-23) — Score d'une partie à plusieurs : le meilleur score humain. Cas : C8, C16, L4.
- **D2** (Mathieu, 2026-12-23) — La colonne et le filtre Joueur fantôme disparaissent ; le fantôme est dans le détail. Cas : C5, C11, C12.
- **D3** (Mathieu, 2026-12-23) — Une seule partie dépliée à la fois. Cas : C9.
- **D4** (Mathieu, 2026-12-23) — Le premier détail de la maquette, un tableau de texte, était trop brut : il est habillé (Interface). Cas
  modifiés : C10 à C12.
