# #200 — Sièges IA et joueur aléatoire

- Statut : validée (Mathieu, 2026-12-17)
- Issue : #200 (Epic #199, milestone v0.6.0)
- Dépend de : spec #191 (moteur 2-4 joueurs), #192 (écran partagé), #193 (conquêtes), #194 et #252 (combat entre
  joueurs), #197 et #198 (coopération), 024 (retour en arrière), 075 (trajet animé), #5 (départ des ennemis, préférence Animations), #98 (vol
  de carte), #277 (vol des Blessures), 080 (préférences), #74 (tableau
  des scores), #52 (format des sauvegardes) ; bug #305 (Longue Nuit à 4 joueurs) corrigé avant le code
- Livret : MKUE p. 3, p. 5 (*Reverting*)
- Crates touchées : arcanum-core (sièges, vue), arcanum-players (créée : joueur aléatoire, fil de réflexion),
  arcanum-persistance (préférences), arcanum-i18n (libellés), arcanum-ui (écran)

> **Modifiée par l'issue #421** (2026-12-28). `hand.title_of` devient « Main de {name} : {count}/{limit} », le calcul de la limite en infobulle.

## Objectif

À la création d'une partie, chaque siège est tenu par un humain ou par l'ordinateur. Le premier joueur automatique
choisit au hasard parmi les actions légales : il sert de base de comparaison et éprouve le moteur sur tous les
scénarios. On joue avec ou contre lui sur l'écran de la partie, et son jeu se lit comme celui d'un humain (revue de
Mathieu sur la PR #306) : pendant son tour, l'écran montre son côté de la table, sa main masquée, ses unités, ses
compétences et sa zone de jeu ; ses cartes volent de sa main vers la zone de jeu avant qu'il se déplace, ses unités et
compétences s'animent quand il les utilise, ses achats volent vers leur place, les monstres qu'il bat disparaissent.
La vitesse de ces animations se règle ; aucune fenêtre n'attend l'ordinateur.

## Règles

- **Joueurs et héros** (MKUE p. 3) : un siège est un joueur de la partie, quel qu'il soit ; l'ordinateur prend un héros
  comme un humain (étape Héros, spec #192) et suit les mêmes règles. Rien du moteur ne change selon le siège.
- **Information cachée** (MKUE p. 3, *Player's hand* ; ADR 0002) : un joueur automatique ne reçoit que sa vue
  (`PlayerView`) et ses actions légales ; il ne voit ni la main des autres ni l'ordre des pioches. Sa graine lui est
  propre : il ne reçoit pas celle de la partie.
- **Retour en arrière** (MKUE p. 5, *Reverting* ; spec 024) : seul un humain revient en arrière, sur ses propres
  décisions, jamais sur une décision de l'ordinateur (C23).

## Modèle

Termes du glossaire utilisés : joueur, héros, écran partagé, joueur de l'écran, bandeau de passage, zone de jeu, faits
du tour. **Nouveaux termes** à ajouter au glossaire avant validation :

- *Seat* → « siège » (`Seat`) : la place d'un joueur dans la partie, tenue par un humain ou par l'ordinateur.
- *AI player* → « ordinateur » à l'écran, « joueur automatique » dans les docs (`AiSeat`) : un siège que le
  programme joue.
- *AI level* → « niveau de l'ordinateur » (`AiLevel`) : `Random` (« Hasard ») dans cette spec ; Facile et Normal
  viendront avec #201.
- *Random player* → « joueur aléatoire » (`RandomPlayer`, arcanum-players).
- « Côté de l'ordinateur » : pendant le tour d'un ordinateur, les panneaux du bas et de droite montrent sa partie
  publique (main masquée, unités, compétences, zone de jeu, points), lue dans la vue de l'humain.
- « Vitesse de l'ordinateur » (`AiSpeed`) : la vitesse des animations de ses coups, réglée dans les préférences.

Données nouvelles, en mots :

- **Sièges** : `GameConfig::seats`, une liste à la place des joueurs (même ordre que `heroes`), `#[serde(default)]` ;
  vide = tous humains (parties et sauvegardes d'avant). Un siège est `Seat::Human` ou `Seat::Ai(AiSeat { level,
  seed })`. Raison de les mettre dans la configuration (comme les noms, spec #192 D2) : ils voyagent avec
  `GameStarted`, donc avec la sauvegarde et le retour en arrière. Champ ajouté avec un défaut qui redonne l'ancien
  sens : changement **compatible** du format (`docs/architecture.md`, Sauvegardes) : empreinte régénérée, pas de
  migration, `EVENT_FORMAT_VERSION` inchangé. `GameConfig` n'a pas de `Default` : les 80 écritures littérales des
  tests (71 fichiers, `grep -rn "player_names:" crates`) prennent `seats: Vec::new()`, étape mécanique.
- **Graine de l'ordinateur** : `AiSeat::seed`, tirée par l'écran de nouvelle partie à partir de la graine de la
  partie et de la place du siège (formule fixe, documentée dans le code) : même graine de partie, mêmes sièges, même
  partie jouée par l'ordinateur. Elle est sauvegardée avec le siège.
- **Refus** : `ConfigError::SeatCount` si `seats` n'est ni vide ni de la longueur de `heroes`. Le moteur accepte une
  partie sans humain (l'arène #299 en aura besoin) ; « au moins un humain » est une règle de l'écran (L2).
- **Vue** : `PlayerView::seats` (public, un `SeatKind` par joueur : `Human` ou `Ai(AiLevel)`, sans la graine).
  `OpponentView` gagne ce que les panneaux montrent du joueur et qui est public, lu dans l'état comme pour le joueur
  (spec 073) : `play_area` et `turn_facts` (cartes jouées et faits du tour en cours, vides hors de son tour),
  `move_points`, `influence_points`, `mana_tokens`. Elle a déjà `units` (prête, Blessures), `skills` (état),
  `inventory`, `hand_size`, `deck_size`, `discard_size`, `fame`, `level`, `reputation`.
- **arcanum-players** (crate créée, prévue par `CLAUDE.md`) : dépend d'arcanum-core seul, et de `rand` et
  `rand_chacha`, déjà dans l'espace de travail (aucune dépendance nouvelle).
  - `RandomPlayer` : implémente `Player`. À chaque demande, il écarte de son tirage les fins de tour (`EndTurn`, toutes
    variantes) et l'annonce de fin de manche (`AnnounceEndOfRound`) s'il reste une autre action légale, puis tire
    uniformément parmi les actions restantes (C4). Sans cet écart, ses parties durent deux à quatre fois moins de
    décisions et il finit ses tours sans rien faire (mesure ci-dessous).
  - `ai_player(seat: &AiSeat, resume_point: u64) -> Box<dyn Player>` : le joueur d'un siège, son générateur graine
    par `seed` et `resume_point` (0 pour une partie neuve, la taille du journal à la reprise) : même partie neuve,
    mêmes coups ; même sauvegarde rechargée, même suite (C5, C6).
  - `Threaded` : un adaptateur `Player` qui fait réfléchir le joueur enveloppé dans un fil d'exécution à lui
    (`std::thread` et canaux) : `request` lui envoie vue et actions légales, `poll` relève sa réponse sans attendre.
    L'écran enveloppe ainsi tout joueur automatique, pour que la réflexion ne tourne jamais dans le fil d'egui (C7) ;
    le joueur aléatoire n'en a pas besoin, l'heuristique de #201 oui. Le fil s'arrête quand l'adaptateur est détruit.
- **Session** (arcanum-ui) : `GameSession` tient pour chaque joueur une poignée humaine ou un siège automatique.
  Le **joueur de l'écran** (celui dont la vue est lue) est le joueur qui décide s'il est humain, sinon le dernier
  humain montré (au départ, le premier siège humain). Le **joueur montré** (nouveau, `GameSession::shown_player`) est
  celui dont les panneaux montrent le côté : l'ordinateur dont c'est le tour, sinon le joueur de l'écran.
- **Cadence** (session) : un coup de l'ordinateur n'est appliqué qu'une fois finies les animations du coup d'avant
  (file des animations en cours, C14) ; pas de pause de réflexion imposée (revue de Mathieu). Le temps passe par la
  session, comme le temps de jeu (spec #74) : les tests le fixent. Mode « Accélérer » (C20).
- **Préférences** : `Preferences::ai_speed` (`AiSpeed` : `Slow`, `Normal`, `Fast` ; `#[serde(default)]` = `Normal`),
  un facteur sur la durée des animations des coups de l'ordinateur : × 2, × 1, × 0,5.
- **Tableau des scores** : rien de nouveau (D6, « au plus simple ») : l'ordinateur est inscrit comme tout joueur
  d'une partie à plusieurs (spec #192), sous son nom. La refonte du tableau (une ligne par partie, dépliable) est
  l'issue #307.
- **Formulaire** (`NewGameForm`) : `PlayerEntry` gagne `seat` (`SeatChoice::Human` ou `SeatChoice::Ai(AiLevel)`),
  humain par défaut.

### Départ et préconditions : essai de faisabilité

Essai jetable (non commité) du 2026-12-17 : `RandomPlayer` tel que décrit (ChaCha8, graine du joueur i :
`10 × graine + i`), parties neuves par `GameRunner::new`, 20 graines par scénario et par nombre de joueurs permis,
profil release, plafond de 20 000 décisions.

| Scénario | Joueurs | Finies | Décisions (moy. / max) | Manches (moy.) | Actions légales (max) | ms / partie |
|---|---|---|---|---|---|---|
| Première reconnaissance | 1 / 2 / 3 / 4 | 20 / 20 partout | 122 / 153 ; 276 / 773 ; 288 / 507 ; 384 / 503 | 4,0 ; 3,0 ; 3,0 ; 3,0 | 223 à 940 | 23 à 81 |
| Conquête en solitaire | 1 | 20 / 20 | 173 / 212 | 6,0 | 196 | 24 |
| Conquête éclair | 2 / 3 / 4 | 20 / 20 partout | 400 / 1 028 ; 423 / 781 ; 564 / 717 | 4,0 | 658 à 1 649 | 61 à 120 |
| Conquête totale | 2 / 3 / 4 | 20, 20, **19** / 20 | 759 / 2 135 ; 728 / 1 651 ; 1 862 / plafond | 6,0 ; 6,0 ; 5,8 | 303 à 953 | 108 à 199 |
| Coopération éclair | 2 / 3 | 20 / 20 | 241 / 281 ; 364 / 407 | 4,0 | 542 à 1 007 | 50 à 83 |
| Coopération totale | 2 / 3 | 20 / 20 | 331 / 398 ; 497 / 541 | 6,0 | 495 à 582 | 70 à 117 |
| Bac à sable | 1 | 20 / 20 | 248 / 563 | 4,0 | 145 | 41 |

- Aucune erreur du moteur, aucune action refusée. Le seul blocage (Conquête totale à 4, graine 5) est une boucle de
  Longue Nuit, vue aussi sans l'écart des fins de tour (Conquête éclair et totale à 4, 5 graines) : **bug #305**, à
  corriger avant le code de cette spec (Rank 15).
- Sans l'écart, les parties durent deux à quatre fois moins de décisions (Première reconnaissance seule : 52 en
  moyenne), le joueur finissant son tour dès que c'est permis.
- Rythme : 3 à 6 décisions par tour, dont 25 à 46 % forcées (une seule action légale). À vitesse Normale, un vol de
  carte dure 0,35 s (spec #98) et une case de la figurine 0,15 s (spec 075 ; 0,55 s depuis la spec #523) : un tour de l'ordinateur dure de l'ordre de
  1 à 4 s, selon ses cartes et son trajet.

### Tests existants touchés

- `GameConfig { … }` : 80 écritures (71 fichiers de `crates/*/tests` et `crates/*/src`) prennent `seats: Vec::new()`.
- `tests/format/sauvegarde.yaml` (empreinte) régénéré ; les témoins `tests/temoins/v0.4.0` et `v0.5.0` se chargent
  sans changement (C9).
- `PlayerEntry { … }` (7 écritures : `nouvelle_partie.rs`, `ecran_partage.rs`, `new_game.rs`…) prend le
  nouveau champ ; `Preferences { … }` (33 occurrences) prend `ai_speed` ou passe par `..Default::default()`.
- `screen_player()` (4 usages dans `session/`) : même résultat quand tous les sièges sont humains ; les tests de la
  spec #192 (`ecran_partage.rs`) restent inchangés (C13).
- `human_seats(n)` et `GameSession::new(config)` : construisent les sièges d'après `config.seats` ; sans sièges,
  comme aujourd'hui.

## Actions et événements

Aucune action ni aucun événement nouveaux : la configuration porte les sièges (`GameStarted`), le joueur aléatoire
choisit parmi les actions légales, le reste est dans l'écran.

| Commande d'écran | Effet | Refusée si… |
|---|---|---|
| `Command::SetSeat(i, SeatChoice)` | étape Joueurs : le siège `i` devient humain ou ordinateur (niveau Hasard par défaut) | `i` hors des joueurs ; le dernier humain passerait à l'ordinateur (L2) |
| `Command::SetAiLevel(i, AiLevel)` | le niveau du siège automatique `i` | `i` n'est pas un siège automatique |
| `Command::HurryAi` | « Accélérer » : le reste du tour de l'ordinateur en cours se joue sans animation | aucun ordinateur ne joue son tour |

## Comportements attendus

Tests moteur dans `crates/arcanum-players/tests/joueur_aleatoire.rs`, tests d'écran dans
`crates/arcanum-ui/tests/sieges_ia.rs`, sauf mention. Exemples : Arythea, Tovak, Goldyx, Norowas (`Hero::ALL`),
noms « Léa », « Sam ».

**Sièges et joueur aléatoire (moteur)**

- **C1** — `GameConfig` à 2 joueurs avec `seats: [Human, Ai { level: Random, seed: 7 }]` : la vue de chaque joueur
  porte `seats == [Human, Ai(Random)]`, sans la graine (`view_shows_seat_kinds`, arcanum-core).
- **C2** — Sièges vides : tous humains, comme une partie d'avant (`empty_seats_mean_humans`, arcanum-core) ; une
  liste de sièges d'une autre longueur que les héros est refusée, `ConfigError::SeatCount` (`seat_count_must_match`).
- **C3** — Deux configurations qui ne diffèrent que par les sièges donnent la même mise en place (mêmes tuiles, même
  Source, mêmes mains de départ) : le siège n'entre dans aucun tirage du jeu (`seats_do_not_change_setup`).
- **C4** — Le joueur aléatoire, à qui l'on propose `EndTurn`, `AnnounceEndOfRound` et deux autres actions, ne choisit
  jamais les deux premières sur 1 000 demandes ; avec seulement des variantes d'`EndTurn`, il en choisit une
  (`random_avoids_ending_turn_when_possible`, `random_ends_turn_when_forced`).
- **C5** — Deux parties neuves de même configuration (graine 3, Conquête éclair, deux sièges aléatoires) donnent le
  même journal (`random_games_are_reproducible`).
- **C6** — Une partie à deux sièges aléatoires sauvegardée après 40 décisions puis rechargée deux fois donne deux fois
  la même suite (`resumed_random_game_is_reproducible`, arcanum-persistance).
- **C7** — `Threaded` : `poll` rend `None` tant que le joueur enveloppé réfléchit, sans bloquer (un joueur de test qui
  attend un signal), puis son choix ; détruit, il arrête son fil (`threaded_player_never_blocks`).
- **C8** — **Robustesse** : des sièges tous aléatoires finissent une partie de chaque scénario de `ScenarioId::ALL`, à
  chaque nombre de joueurs permis (1 à 4, coopérations 2 ou 3), sur 3 graines, sans erreur du moteur, en moins de
  5 000 décisions (`random_players_finish_every_scenario`). Un balayage `#[ignore]` refait l'essai sur 20 graines
  (`balayer_les_graines`). Si le test dépasse 30 s en profil de test, il garde une graine et le balayage les autres.
- **C9** — Les sièges voyagent avec la sauvegarde : une partie Humain + Hasard rechargée a les mêmes sièges et la
  même graine d'ordinateur ; une sauvegarde de la v0.5.0 (témoin) se charge avec des sièges tous humains
  (`seats_survive_save`, `old_saves_load_with_human_seats`, arcanum-persistance).
- **C10** — **Décisions hors de son tour** : dans une partie Humain + Hasard, l'ordinateur répond seul, sans rien
  attendre de l'humain, au choix de sa tactique, à une invitation à un assaut coopératif (Coopération totale, spec
  #197), à sa défense quand l'humain l'attaque (Conquête éclair, spec #194) et au choix d'une récompense de niveau
  (`ai_answers_off_turn_decisions` : parties préparées par l'état posé de ces specs, un cas chacune).

**Écran de la partie : le côté de l'ordinateur**

- **C11** — Partie Léa (humain) + Ordinateur 1 (Hasard) : la vue lue est toujours celle de Léa ; jamais de bandeau de
  passage (`screen_reads_single_human_view`, `single_human_never_hands_over`).
- **C12** — Au début du tour de l'ordinateur, les panneaux passent de son côté (`GameScreen::shown_player`) : en bas,
  sa main masquée (autant de dos de carte que `OpponentView::hand_size`), ses unités (`units`) et ses compétences
  (`skills`) ; à droite, l'en-tête « Ordinateur 1 · Tovak », ses points (`move_points`, `influence_points`), ses jetons
  (`mana_tokens`), sa zone de jeu titrée « Zone de jeu de Ordinateur 1 » (`play_area.title_of`, `play_area`) et les
  faits de son tour (`turn_facts`). Aucun bouton de jeu n'y est actif. À la fin de son tour (`TurnEnded`), les panneaux
  reviennent au côté de Léa (`panels_show_ai_side_during_its_turn`). Quand Léa doit décider pendant le tour de
  l'ordinateur (il l'attaque, spec #194, ou l'entraîne dans un assaut coopératif, spec #197), l'écran montre le côté de
  Léa, pour chacune de ses décisions, fin de son tour de défenseur comprise (issue #344)
  (`attacked_human_sees_own_side`, `full_defender_ends_turn_then_ai_resumes`).
- **C13** — Deux humains et un ordinateur (Léa, Sam, Ordinateur 3) : pendant le tour de l'ordinateur, aucune main
  humaine n'est à l'écran (C12) ; le bandeau de passage s'affiche ensuite pour l'humain qui suit, comme entre deux
  humains. Tous humains, rien ne change (tests de `ecran_partage.rs` inchangés) (`two_humans_and_ai_hand_over`).

**Écran de la partie : les coups animés**

Les animations ci-dessous suivent la préférence « Animations » (spec #5) et la vitesse de l'ordinateur ; leurs durées
reprennent celles des animations du joueur (vol de carte 0,35 s, spec #98 ; case de la figurine 0,55 s, spec #523 ; départ
des ennemis 0,8 s, spec #5).

- **C14** — **Cadence** : un coup de l'ordinateur n'est appliqué qu'une fois finies les animations du coup d'avant ;
  un coup sans animation (choisir un dé, une décision forcée) suit aussitôt. Aucune pause de réflexion n'est ajoutée
  (`ai_move_waits_for_animations`, `ai_move_without_animation_is_immediate`).
- **C15** — **Cartes jouées** : chaque carte jouée par l'ordinateur vole, face visible, d'un dos de sa main masquée
  vers sa zone de jeu, où elle reste en miniature comme une carte de Léa (spec #98) ; la main masquée perd un dos. En
  phase de mouvement, les cartes jouées volent avant que la figurine se déplace, puis elle suit son trajet case par
  case (spec 075, `OpponentView::figure`) (`ai_card_flies_to_play_area`, `ai_walk_follows_its_cards`).
- **C16** — **Unités, compétences, Blessures** : une unité de l'ordinateur activée s'anime brièvement (0,4 s, liseré
  qui pulse), une unité blessée de même en rouge ; une compétence utilisée s'anime comme une unité activée ; les
  Blessures qu'il reçoit en main volent vers sa main masquée (comme pour le joueur, spec #277 C31)
  (`ai_unit_activation_pulses`, `ai_unit_wound_pulses`, `ai_skill_use_pulses`, `ai_wounds_fly_to_hidden_hand`).
- **C17** — **Combat** (sans écran de spectateur, revue de Mathieu) : pendant le combat de l'ordinateur contre des monstres, ses
  cartes volent vers sa zone de jeu, ses unités et compétences s'animent (C15, C16) ; puis les ennemis vaincus partent
  du plateau (spec #5) et les faits du tour disent l'issue (« Ennemis vaincus », Blessures)
  (`ai_combat_reads_like_a_turn`).
- **C18** — **Gains et achats** (interaction, récompenses) : une carte gagnée vole depuis la case de la figurine de
  l'ordinateur sur le plateau vers sa place de destination : une unité vers la rangée de ses unités, une compétence
  vers ses compétences, une action avancée, un sort ou un artefact (dessus du deck) vers le compte du deck de son
  en-tête, un cristal vers son inventaire (`ai_gains_fly_to_destination`).
- **C19** — **Vitesse** : Lente, Normale, Rapide multiplient les durées des animations de l'ordinateur par 2, 1 et 0,5 ;
  les animations de Léa ne changent pas (`ai_speed_scales_ai_animations`). Préférence « Animations » décochée : aucun
  vol ni aucune animation ; ses coups s'enchaînent sans attendre, la figurine est posée directement sur sa case
  d'arrivée comme celle de Léa (spec 075) et les ennemis vaincus disparaissent sans animation (spec #5)
  (`ai_without_animations_plays_at_once`).
- **C20** — **Accélérer** (bouton de la barre d'action, ou Espace) pendant le tour de l'ordinateur : le reste de son
  tour se joue sans animation, puis les animations reviennent pour son tour suivant (`hurry_skips_rest_of_ai_turn`).
  Absent pendant une décision d'un humain, où Espace garde son rôle habituel (issue #344)
  (`space_never_hurries_during_human_decision`).

**Écran de la partie : ce qui n'attend pas l'ordinateur**

- **C21** — Pendant une décision de l'ordinateur, aucune fenêtre de choix ne s'ouvre sur l'écran (tactiques,
  défausse, récompenses, combat) et aucune commande de jeu n'agit ; restent la caméra, le Menu (sauvegarder,
  charger, nouvelle partie, préférences, quitter), la fenêtre Offres et « Accélérer » (`no_window_waits_for_ai`).
- **C22** — La barre d'action affiche « Ordinateur 1 réfléchit… » (`ai.thinking`) tant que l'ordinateur n'a pas
  répondu, dans son tour ou hors de son tour (le joueur aléatoire répond aussitôt : le texte ne se voit qu'avec une
  réflexion longue, #201) (`action_bar_names_thinking_ai`).
- **C23** — **Retour en arrière** (amendé, D8) : pendant une décision de l'ordinateur, Ctrl+Z est grisé ; il ne reprend
  jamais une réponse de l'ordinateur. Léa attaque l'ordinateur (Conquête éclair), l'ordinateur répond : sa réponse
  reste (chaque étape du combat entre joueurs est un point de non-retour, spec #194 C33) et Ctrl+Z est grisé au retour
  du choix de Léa (`undo_never_takes_back_ai_reply`, `undo_disabled_while_ai_decides`) — MKUE p. 5.
- **C24** — Un panneau ou un résultat que l'écran garde pour qu'un joueur le voie (résultat d'un combat entre joueurs,
  spec #252 C26) n'est jamais adressé à un siège automatique : il est vu d'office (`ai_skips_duel_result_panel`).
- **C25** — Les encarts de l'ordre du tour portent le nom et le héros comme aujourd'hui, et pour un ordinateur
  « Ordinateur, niveau Hasard » (`turn_order.ai`) en infobulle de son nom (issue #468) ; le liseré entoure le joueur qui décide, humain ou ordinateur
  (`turn_order_marks_ai`, `PlayerView::seats`). Un ordinateur sans nom s'appelle « Ordinateur 2 »
  (`player.default_ai_name`, sa place).

**Écran de nouvelle partie**

- **C26** — Étape Joueurs : chaque ligne a, sous son nom, deux boutons « Humain » et « Ordinateur » ; « Ordinateur »
  affiche la liste des niveaux (« Hasard » seul) et change l'indication du nom en « Ordinateur n » (`seat_choice_per_line`).
- **C27** — Commencer à 3 (Léa, Ordinateur 2 en Hasard, Sam ; Conquête éclair, graine 12) : la configuration a les
  sièges `[Human, Ai { Random, seed }, Human]`, la graine de l'ordinateur tirée de 12 et de sa place
  (`start_passes_seats`) ; récapitulatif « Conquête éclair · 3 joueurs, dont 1 ordinateur(s) »
  (`new_game.recap_players_ai`).
- **C28** — Préférences, section Affichage : « Vitesse de l'ordinateur », trois choix Lente, Normale, Rapide ; le
  réglage est enregistré et vaut tout de suite, partie en cours comprise (`ai_speed_preference`, arcanum-persistance
  pour l'enregistrement).

**Fin de partie**

- **C29** — Fin d'une partie Léa + Ordinateur 2 : la fenêtre de fin les classe comme deux joueurs (spec #192 C23) ; le
  tableau des scores reçoit deux lignes comme une partie à deux humains, celle de l'ordinateur sous le nom
  « Ordinateur 2 » (`score_records_ai_like_a_player`).

## Cas limites et refus

- **L1** — Bac à sable, Conquête en solitaire, tutoriel coché : un seul joueur, humain ; les boutons de siège sont
  absents (le nombre de joueurs est déjà grisé à 1, spec #192 L1) (`solo_scenarios_have_no_ai_seat`).
- **L2** — Le dernier siège humain : son bouton « Ordinateur » est grisé avec l'infobulle « Il faut au moins un
  joueur humain. » (`new_game.one_human`) ; passer de 3 à 2 joueurs quand le seul humain est le troisième fait du
  premier siège un humain (`at_least_one_human`).
- **L3** — Repasser une ligne à « Humain » garde son nom saisi ; changer le nombre de joueurs garde les sièges des
  lignes qui restent (`seat_kept_with_name`).
- **L4** — Partie chargée dont c'est le tour de l'ordinateur : elle reprend sur la vue du premier humain, l'ordinateur
  reprend son tour, son côté à l'écran (`loaded_game_resumes_ai_turn`).
- **L5** — Sauvegarder pendant une décision de l'ordinateur : permis ; la décision en cours n'est pas dans le journal
  et sera redemandée au chargement (L4) (`save_during_ai_decision`).
- **L6** — Partie finie : plus d'animation de l'ordinateur ni de « réfléchit » ; l'écran reste sur la vue du dernier humain montré
  (`finished_game_stops_ai`).
- **L7** — Erreur du moteur sur un coup de l'ordinateur (choix hors des actions légales, impossible pour le joueur
  aléatoire) : comme pour l'humain, la partie s'arrête et l'erreur va aux logs (`GameSession::phase` `Stopped`) ; aucun
  cas nouveau.

## Information cachée

Tout ce que l'écran affiche se lit dans la vue du joueur de l'écran (toujours un humain). Champs ajoutés :

- `PlayerView::seats` : humain ou ordinateur, et son niveau, pour chaque joueur (C1, C11, C22, C25, C29).
- `OpponentView::play_area`, `turn_facts`, `move_points`, `influence_points`, `mana_tokens` : le tour en cours d'un
  autre joueur, public (cartes posées face visible, MKUE p. 3 ; points et jetons sur la table) (C12, C15 à C18).

Déjà dans `OpponentView` et lus par le côté de l'ordinateur : `hand_size` (main masquée), `units`, `skills`,
`inventory`, `deck_size`, `figure`. Les animations comparent deux vues successives de l'humain (une carte de plus dans
`play_area`, une unité qui passe de prête à épuisée…), comme le vol de carte du joueur (spec #98) : l'écran ne lit pas le
journal.

Un joueur automatique reçoit sa propre vue, comme un humain, et sa graine, jamais celle de la partie ni l'état. La main
d'un autre joueur n'est jamais dans la vue : sa main masquée n'en montre que le nombre de cartes.

## Libellés (i18n)

Nouvelles clés (fr ; en) :

| Clé | fr | en |
|---|---|---|
| `new_game.seat_human` | Humain | Human |
| `new_game.seat_ai` | Ordinateur | Computer |
| `new_game.ai_level` | Niveau | Level |
| `new_game.one_human` | Il faut au moins un joueur humain. | At least one human player is needed. |
| `new_game.recap_players_ai` | {scenario} · {count} joueurs, dont {ai} ordinateur(s) | {scenario} · {count} players, {ai} computer(s) |
| `player.default_ai_name` | Ordinateur {n} | Computer {n} |
| `ai.level.random` | Hasard | Random |
| `ai.thinking` | {name} réfléchit… | {name} is thinking… |
| `ai.hurry` | Accélérer | Hurry |
| `turn_order.ai` | Ordinateur, niveau {level} | Computer, {level} level |
| `play_area.title_of` | Zone de jeu de {name} | {name}'s play area |
| `hand.title_of` | Main de {name} : {count} carte(s) | {name}'s hand: {count} card(s) |
| `preferences.ai_speed` | Vitesse de l'ordinateur | Computer speed |
| `preferences.ai_speed_slow` | Lente | Slow |
| `preferences.ai_speed_normal` | Normale | Normal |
| `preferences.ai_speed_fast` | Rapide | Fast |

Textes obtenus : `play_area.title_of` avec `{name}` = « Ordinateur 1 » donne « Zone de jeu de Ordinateur 1 » : sans
élision, comme le bandeau (spec #192 D3). `hand.title_of` avec « Ordinateur 1 » et 4 : « Main de Ordinateur 1 : 4 carte(s) ».
`ai.thinking` avec « Ordinateur 1 » : « Ordinateur 1 réfléchit… » ; avec « Sam » : « Sam réfléchit… ».
`turn_order.ai` avec `{level}` = `ai.level.random` : « Ordinateur, niveau Hasard » ; en : « Computer, Random level ».
`new_game.recap_players_ai` avec 3 et 1 : « Conquête
éclair · 3 joueurs, dont 1 ordinateur(s) » (règle du pluriel en « (s) »). Les points de suspension « … » sont déjà
dessinés (`preferences.button` « Préférences… ») ; aucun autre symbole nouveau.

Clés réutilisées, relues dans `assets/i18n/fr.json` de `main` :

- `new_game.player_name` : « Nom du joueur {n} » (étape Joueurs, inchangée).
- `player.default_name` : « Joueur {n} » (humain sans nom, inchangé) ; `player.name_hero` : « {name} · {hero} »
  (encarts, C25).
- `hand_over.title` : « {name}, à vous de jouer » (C13, entre deux humains seulement).
- `play_area.title` : « Zone de jeu » (zone de Léa, C12) ; les lignes `play_area.line*` et les faits du tour
  (spec 073) pour la zone de l'ordinateur.
- `preferences.display` : « Affichage » (section de la vitesse, C28) ; `preferences.animations` : « Animations » (C19).
- `deck.count` : « Deck {count} » (en-tête du côté de l'ordinateur, cible des cartes gagnées, C18).

| Élément affiché | Variante | Clé |
|---|---|---|
| `SeatKind` (encart, récapitulatif) | `Human` | aucune ligne |
| `SeatKind` | `Ai(Random)` | `turn_order.ai` + `ai.level.random` |
| `AiSpeed` | `Slow` / `Normal` / `Fast` | `preferences.ai_speed_slow` / `_normal` / `_fast` |
| `SeatChoice` (étape Joueurs) | `Human` / `Ai` | `new_game.seat_human` / `new_game.seat_ai` |
| Nom par défaut | humain / ordinateur | `player.default_name` / `player.default_ai_name` |

## Interface

- **Étape Joueurs** (C26, L1 à L3, `NewGameForm`) : sous chaque champ de nom, deux boutons bascule « Humain »,
  « Ordinateur » ; pour un ordinateur, une liste déroulante « Niveau » (Hasard seul). Mise en page : vérification à
  l'œil.
- **Récapitulatif** (C27).
- **Encarts de l'ordre du tour** (C25, `PlayerView::seats`) : « Ordinateur, niveau Hasard » en infobulle du nom (issue #468) ;
  liseré sur le joueur qui décide.
- **Côté de l'ordinateur** (C12, C13, `GameScreen::shown_player`, `OpponentView`) : panneau du bas avec sa main
  masquée titrée « Main de Ordinateur 1 : 4 carte(s) » (`hand.title_of`, `hand_size`), dos de carte en éventail à la
  place des cartes, ses unités et compétences ; panneau de droite avec sa zone de
  jeu et ses faits du tour, son encart déplié à sa place avec ses points ; celui du joueur de l'écran reste en tête avec
  ses propres valeurs (issue #468, `own_side_stays_during_ai_turn`). Mise en page : celle du joueur, vérification à l'œil.
- **Animations de l'ordinateur** (C14 à C20) : vols de cartes (jouées, Blessures, gains), pulsation des unités et
  compétences, trajet de la figurine, départ des ennemis. Couleurs et dessin de la pulsation : vérification à l'œil.
- **Barre d'action pendant une décision de l'ordinateur** (C20, C22) : « Ordinateur 1 réfléchit… » et, dans son tour,
  le bouton « Accélérer » (Espace).
- **Préférences** (C28) : « Vitesse de l'ordinateur », trois boutons radio sous « Animations ».
- **Fenêtre de fin et tableau des scores** (C29).

**Parties préparées** (`docs/verification-manuelle.md`) :

- `ordinateur-solo` : Première reconnaissance, Léa (Arythea) + Ordinateur 2 (Tovak, Hasard), graine fixe, tactiques
  prises, au tour de Léa ; « Finir le tour » donne le tour de l'ordinateur : son côté de la table, ses cartes qui
  volent, son trajet, « Accélérer », puis le retour au côté de Léa.
- `ordinateur-unites` : Conquête éclair, Ordinateur 2 avec deux unités et une compétence, au tour de Léa près de sa
  fin, graine choisie pour que l'ordinateur active une unité et combatte à son tour suivant : pulsations, combat lu
  comme un tour, départ des ennemis (C16, C17). La graine est cherchée par le fil d'écran ; à défaut, la vérification
  se fait sur plusieurs tours de `ordinateur-solo`.
- `ordinateur-deux-humains` : Conquête éclair, Léa, Sam, Ordinateur 3, juste avant le tour de l'ordinateur : son côté,
  puis le bandeau de l'humain suivant (C13).
- `ordinateur-duel` : Conquête éclair, Léa à côté de l'ordinateur, au tour de Léa : attaquer l'ordinateur, voir ses
  réponses dans l'écran du combat entre joueurs, Ctrl+Z grisé (C23).

### Raccourcis clavier

| Touche | Effet | Contexte |
|---|---|---|
| Espace | « Accélérer » : le reste du tour de l'ordinateur se joue sans animation | Partie, tour d'un ordinateur, hors bandeau de passage |

Reportée dans `docs/raccourcis.md`. Espace garde « Voir ma main » sous le bandeau de passage (spec #192) : les deux ne
s'affichent jamais ensemble.

## Hors périmètre

- Joueur heuristique, niveaux Facile et Normal, simulation sans triche : #201. Ses paramètres en données (fichier
  chargé, réglable par l'arène) : #201, #299, #304 ; le siège automatique gagnera alors un champ, avec un défaut
  (changement compatible).
- Arène en ligne de commande, parties sans humain, export JSONL : #299. Regroupement des actions équivalentes : #300.
- Déterminisation et ISMCTS : v0.7.0 (#302, #303).
- Écran de combat en spectateur pour le combat de l'ordinateur contre des monstres (revue de Mathieu : mis de côté) ;
  C17 le rend lisible sans lui.
- Les mêmes vols de gains (C18) et pulsations d'unités (C16) pour les coups d'un humain : à proposer en issue si
  Mathieu le souhaite après la vérification à l'œil.
- Sons des coups de l'ordinateur : les sons suivent le joueur de l'écran (spec #192 C22), inchangés.
- Délai maximal de réflexion et abandon d'un joueur trop lent : rien à régler pour le joueur aléatoire, #201 au besoin.

## Découpage proposé (trois fils de code)

Effort High, moteur, écran et animations : trois fils successifs sur la branche (CLAUDE.md).

1. Moteur, joueurs, persistance, session : C1 à C11, C14 (cadence, sans dessin), C20, C21, C23, C24, L4 à L7 (sièges,
   vue, crate arcanum-players, `RandomPlayer`, `Threaded`, `ai_player`, sauvegarde, préférence côté
   persistance, joueur de l'écran et joueur montré, Accélérer, retour en arrière). Étape mécanique (les 80
   `GameConfig`) confiable à un modèle moins cher.
2. Écran : C12, C13, C22, C25 à C29, L1 à L3 (nouvelle partie, encarts, côté de l'ordinateur, barre d'action,
   préférences, fin de partie, libellés).
3. Animations : C15 à C19 (vols, pulsations, trajet, vitesse), parties préparées, vérification à l'œil, docs
   (`architecture.md`, `raccourcis.md`, `verification-manuelle.md`, `glossaire.md`, index par notion).

## Questions ouvertes

Aucune.

## Décisions (Mathieu, 2026-12-17)

Revue de la PR #306, puis propositions acceptées sauf Q4.

- **D1 — Jeu lisible comme celui d'un humain** (revue) : pendant son tour, l'écran montre le côté de l'ordinateur ; ses
  cartes, unités, compétences, Blessures et gains s'animent ; pas d'écran de combat en spectateur (C12 à C18).
- **D2 — Pas de pause de réflexion** (revue) : un coup attend la fin des animations du précédent ; la préférence règle
  la vitesse des animations de l'ordinateur (C14, C19).
- **D3 — « Hasard » au menu** (Q1) : gardé après #201, en premier niveau.
- **D4 — Au moins un humain** (Q2) : à l'écran (L2) ; une partie sans humain passe par l'arène #299.
- **D5 — Vitesses** (Q3) : Lente × 2, Normale × 1 (défaut), Rapide × 0,5 ; « Accélérer » pour le reste d'un tour.
- **D6 — Tableau des scores** (Q4) : Mathieu n'est pas satisfait du tableau actuel ; sa refonte (une ligne par partie,
  dépliable pour le détail des joueurs) est l'issue #307. Ici « au plus simple » : l'ordinateur est inscrit comme un
  joueur, sous son nom, sans champ ni libellé nouveau (C29).
- **D7 — Revoir le tour de l'ordinateur** (Q5) : rien de plus dans cette spec.
- **D8 — C23 amendé** (Mathieu, 2026-12-18, fil moteur) : la reprise des réponses de l'ordinateur prévue d'abord ne se
  présente jamais (toute décision qui passe à un autre joueur est un point de non-retour, spec #194 C33) ; Ctrl+Z reste
  grisé pendant sa décision et ne reprend jamais la sienne.
