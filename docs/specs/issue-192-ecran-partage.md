# #192 — Écran partagé : noms, passage de la main, joueurs dans l'ordre du tour

- Statut : validée (Mathieu, 2026-12-08)
- Issue : #192 (Epic #30, milestone v0.4.0)
- Dépend de : spec #191 (moteur 2-4 joueurs), 078 (nouvelle partie en étapes), 073 (panneaux), 061 (joueur fantôme),
  063 (fenêtre de fin), #74 (tableau des scores), #52 (migration des sauvegardes)
- Livret : MKUE p. 3, 4, 6, 15, 18
- Crates touchées : arcanum-core (noms des joueurs, vue), arcanum-persistance (résumé, scores), arcanum-i18n (libellés),
  arcanum-ui (écran)

## Objectif

Deux à quatre personnes jouent une Première reconnaissance sur le même PC, chacune à son tour sur le même
écran. À la création, on saisit le nombre de joueurs, leurs noms et leurs héros. À chaque changement de
joueur, un bandeau « Léa, à vous de jouer » cache la main jusqu'à ce que Léa clique. Le panneau de droite
montre tous les joueurs dans l'ordre du tour, celui qui joue entouré d'un liseré ; le plateau montre toutes
les figurines ; la fenêtre de fin donne le décompte de chacun et le vainqueur.

## Règles

- **Choix des héros et ordre** (MKUE p. 3, *Round Order tokens*) : l'ordre des lignes de l'étape Joueurs est
  l'ordre du choix des héros, donc le premier ordre du tour (`GameConfig::heroes`, spec #191 D1). Le dernier
  de la liste choisit sa tactique le premier (MKUE p. 4, 3.a ; spec #191 C5) : l'écran n'en dit rien de plus.
- **Main cachée** (MKUE p. 3, *Player's hand* ; p. 6, *Slow Recovery*, qui oblige à « révéler » sa main, donc
  cachée d'ordinaire) : sur un écran partagé, la main du joueur qui arrive reste cachée tant qu'il ne l'a pas
  demandée. La défausse est face visible (MKUE p. 3, légende *Discard pile (face up)* ; spec 013) : elle ne
  se cache pas.
- **Ordre du tour** (MKUE p. 4, 4.a ; spec #191 C9) : les encarts suivent `PlayerView::turn_order` ; en solo,
  joueur et fantôme suivent `PlayerView::round_order` (spec 061), ce que demandait l'issue #25.
- **Fin de manche annoncée** (MKUE p. 6, 3) : chaque autre joueur sait qu'il joue son dernier tour ;
  l'écran nomme celui qui l'a annoncée (C12).
- **Dernier tour de la partie** (MKUE p. 18, *Scenario End* ; spec #191 C13) : les lignes du dernier tour de la
  spec 063 valent pour le joueur de l'écran (C13).
- **Décompte** (MKUE p. 15, *Standard Achievements Scoring* ; p. 18, *Scoring*) : la fenêtre de fin montre les
  titres et les vainqueurs calculés par le moteur (`Standings`, spec #191 C25, C26) ; rien n'est recalculé.

## Modèle

Termes du glossaire : ordre du tour, Titre, Vainqueur, joueur fantôme. **Nouveaux termes** à ajouter au
glossaire avant validation :

- *Hot seat* → « écran partagé » : plusieurs humains jouent à tour de rôle sur le même poste.
- *Player name* → « nom du joueur » (`GameConfig::player_names`).
- « Joueur de l'écran » (`GameSession::screen_player`) : le joueur dont l'écran montre la vue, celui dont c'est
  le tour ou le choix (`PlayerView::current_player`) ; en solo, `PlayerId::SOLO`.
- « Bandeau de passage » (`HandOver`) : le bandeau « X, à vous de jouer » qui cache la main au changement de joueur.

Données nouvelles, en mots :

- **Noms** : `GameConfig::player_names`, une liste de textes à la place des joueurs (même ordre que `heroes`),
  `#[serde(default)]`. Un nom vide ou absent s'affiche « Joueur 2 » (sa place, libellé traduit) : la
  sauvegarde ne fige pas une langue. Les noms n'entrent dans aucun tirage : même graine, mêmes héros, même
  partie, quels que soient les noms. Raison de les mettre dans la configuration (D2) : ils voyagent
  avec `GameStarted`, donc avec la sauvegarde et le retour en arrière, sans champ à part ; le format 2 n'est
  pas encore publié (spec #52 : rien pour les versions de dev), aucune migration nouvelle.
- **Vue** : `PlayerView::player_names` (public, tous les joueurs, indice = `PlayerId`) et
  `PlayerView::round_announced_by` (public, `Option<PlayerId>` : qui a annoncé la fin de la manche ; lu dans
  `GameState`, qui le tient déjà depuis la spec #191).
- **Résumé de sauvegarde** : `SaveSummary::hero` devient `heroes` (tous les héros, dans l'ordre du choix) ; la
  migration 1 → 2 (spec #191) le transforme aussi (`hero` → `heroes: [hero]`).
- **Tableau des scores** : `ScoreRecordPlayer::name` (`#[serde(default)]`, vide en solo) ; une partie à
  plusieurs inscrit une ligne par joueur, sa place (`rank` : 1 + le nombre de joueurs au total strictement plus
  grand) et son total (spec #74, Q5 : tous sont des joueurs humains de ce poste).
- **Formulaire** (`NewGameForm`) : `hero` devient `players`, une liste de 1 à 4 `PlayerEntry { name, hero }`,
  et `selected_player` (le joueur dont l'étape Héros choisit le héros). Nouvelle étape `NewGameStep::Players`
  entre Scénario et Héros.
- **Session** : `GameSession` tient une poignée humaine par joueur (`humans`), le joueur de l'écran, et
  `revealed` : le dernier joueur qui a demandé sa main. Le bandeau de passage s'affiche quand la partie a
  plusieurs joueurs, n'est pas finie, et que le joueur de l'écran n'est pas `revealed`. `revealed` n'est pas
  sauvegardé : une partie chargée s'ouvre sur le bandeau (C20).

## Actions et événements

Aucune action ni aucun événement nouveaux : la configuration porte les noms (`GameStarted`), le reste est
dans l'écran.

| Commande d'écran | Effet | Refusée si… |
|---|---|---|
| `Command::SetPlayerCount(n)` | 1 à 4 lignes ; une ligne ajoutée prend le premier héros libre de `Hero::ALL` | le scénario ou le tutoriel impose un joueur (L1) |
| `Command::SelectPlayer(i)` | étape Héros : le joueur dont on choisit le héros | `i` hors des joueurs |
| `Command::ChooseHero(h)` (existe) | donne `h` au joueur sélectionné ; si un autre joueur l'a, les deux échangent (L2) | jamais |
| `Command::RevealHand` | lève le bandeau de passage : `revealed` = joueur de l'écran | pas de bandeau |

La saisie d'un nom passe par le champ lui-même (comme la graine, spec 065), pas par une commande.

## Comportements attendus

Tests dans `crates/arcanum-ui/tests/ecran_partage.rs`, sauf mention. Exemples : Arythea, Tovak, Goldyx,
Norowas (`Hero::ALL`), noms « Léa », « Sam », « Max ».

**Moteur et persistance**

- **C1** — `GameConfig` avec `player_names: ["Léa", "Sam"]` : la vue de chaque joueur porte les deux noms,
  dans l'ordre des héros (`view_carries_player_names`, `arcanum-core/tests/multijoueur.rs`).
- **C2** — Deux configurations qui ne diffèrent que par les noms donnent la même mise en place (mêmes tuiles,
  mêmes mains, même Source) (`names_do_not_change_setup`, `arcanum-core/tests/multijoueur.rs`).
- **C3** — A annonce la fin de la manche : la vue de B porte `round_announced_by == Some(A)` ; à la manche
  suivante, `None` (`view_names_round_announcer`, `arcanum-core/tests/multijoueur.rs`) — MKUE p. 6, 3.
- **C4** — Une partie à 3 sauvegardée : le résumé porte les trois héros ; rechargée, les noms sont les mêmes
  (`summary_lists_all_heroes`, `arcanum-persistance/tests/multijoueur.rs`). Une sauvegarde v0.3.0 (témoin,
  format 1) se recharge avec `heroes: [son héros]` et aucun nom (`arcanum-persistance/tests/temoins.rs`,
  témoins existants, assertion ajoutée).
- **C5** — Fin d'une partie à 3 : le tableau des scores reçoit une partie avec trois joueurs, chacun son nom,
  son héros, son total et sa place ; deux ex æquo en tête ont tous deux la place 1, le suivant la place 3
  (`multiplayer_game_recorded_with_ranks`).

**Nouvelle partie**

- **C6** — Les étapes sont Scénario, Joueurs, Héros, Options ; « Suivant : les joueurs » à l'étape Scénario,
  « Suivant : choisir le héros » à l'étape Joueurs, aucun aux deux dernières (`steps_include_players`).
- **C7** — Étape Joueurs par défaut : 1 joueur, nom vide (affiché en indication « Joueur 1 »), Arythea
  (`players_step_defaults_to_one`).
- **C8** — Passer à 3 joueurs : trois lignes, héros Arythea, puis les deux premiers libres de `Hero::ALL` ;
  revenir à 2 retire la dernière ligne (`player_count_adds_free_heroes`).
- **C9** — Étape Héros à 2 : une pastille par joueur (« 1 Léa : Arythea », « 2 Sam : Tovak »), la première
  sélectionnée ; cliquer Goldyx le donne au joueur sélectionné ; le héros d'un autre joueur a son
  accroche remplacée par « Échanger avec Sam » (amendé, issue #364) (`hero_step_assigns_selected_player`).
- **C10** — Commencer à 3 (Première reconnaissance, tutoriel décoché) : la configuration a les trois héros dans
  l'ordre des lignes, les trois noms tels que saisis (espaces de bord retirés), pas de joueur fantôme
  (`form_config_multiplayer`). Un nom de plus de 20 caractères est coupé à 20 par le champ (vérification à
  l'œil ; `form_config` le coupe aussi, même test).
- **C11** — Étape Options à plusieurs : « Pas de joueur fantôme à plusieurs. » à la place de la case et de la
  liste du héros du fantôme ; récapitulatif « Première reconnaissance · 3 joueurs »
  (`options_without_dummy_when_several`).

**Écran de partie**

- **C12** — En tête du panneau de droite, le **ruban** « Ordre du tour » (issue #468) : une case par joueur dans
  l'ordre de `PlayerView::turn_order`, le numéro de sa tactique et son nom court (« Vous », « Ordi. 2 », « Fantôme » ou
  le nom saisi ; nom complet et tactique en infobulle). Dessous, un encart par joueur, **toujours à la même place** d'une
  manche à l'autre : le joueur de l'écran, le fantôme, puis les autres dans l'ordre des sièges
  (`ribbon_names_and_fixed_places`). L'encart court d'un autre joueur a deux lignes : nom et héros, niveau, Gloire,
  Réputation ; cartes en main, deck, défausse. « Dernier tour joué » pour un joueur qui l'a joué
  (`OpponentView::last_turn_played`) ; liseré doré sur la case et l'encart du joueur actif
  (`turn_order_cards_follow_round_order`). Fin de manche annoncée par Sam : sous le
  ruban, « Sam a annoncé la fin de la manche : c'est votre dernier tour. » pour les autres
  (`announcer_named_to_others`, `PlayerView::round_announced_by`).
- **C13** — À plusieurs, le bandeau du dernier tour de la partie (spec 063, issue #470 ;
  `score::last_turn_next`, `score::game_last_turn`) apparaît
  pour le joueur de l'écran quand la vue le dit ; jamais « joueur fantôme » dans un texte à plusieurs
  (`multiplayer_texts_never_mention_dummy`) — MKUE p. 18.
- **C14** — Solo avec fantôme : deux cases dans le ruban, joueur puis fantôme si le joueur joue en premier, l'inverse
  sinon (`PlayerView::round_order`, `solo_turn_order_cards`) ; dessous, l'encart du joueur puis celui du fantôme, dans
  cet ordre dans les deux cas (issue #468). Solo sans fantôme : pas de ruban (`solo_without_dummy_no_cards`).
- **C15** — En-tête de la section détaillée à plusieurs (`HeroPortrait::name`) : « Léa · Arythea » ; en solo, le
  héros seul comme aujourd'hui (spec 073 C23, test `player_header` de `panneaux.rs`, et `panel_shows_hero_portrait`
  de `nouvelle_partie.rs`, inchangés) (`header_names_screen_player`).
- **C16** — Le joueur de l'écran suit `current_player` : après « Finir le tour » de Léa, l'écran montre la vue
  de Sam (sa main, ses points) ; les actions jouées passent par la poignée de Sam (`screen_follows_current_player`).
- **C17** — Au passage de Léa à Sam : bandeau « Sam, à vous de jouer », main cachée (aucune carte dans la section
  Main, `GameScreen::hand` vide et `GameScreen::hand_over` présent), aucune commande de jeu ni touche de jeu
  n'agit, sauf la caméra du plateau, le Menu (sauvegarder, charger, quitter, préférences), le bouton
  « Voir ma main » (`hand_hidden_until_revealed`) et les consultations publiques : fenêtre Offres (O) et défausse
  du joueur qui arrive (D), sans montrer sa main (issue #386), unités recrutables (spec #355), défausses et tour précédent des autres joueurs (issue #322), défausse du
  joueur fantôme (issue #386).
- **C18** — « Voir ma main » (ou Entrée, ou Espace) : la main de Sam s'affiche, les actions reprennent ; Sam
  rejoue après Au bon moment (spec #191 C10) : pas de nouveau bandeau (`reveal_shows_hand_once_per_player`).
- **C19** — Choix des tactiques : le bandeau précède le choix de chaque joueur (la fenêtre du choix ne s'ouvre
  qu'après « Voir ma main ») ; une tactique prise par un autre joueur porte « Prise par Léa »
  (`tactic_choice_behind_hand_over`, `tactic_taken_names_player`) — MKUE p. 4, 3.
- **C20** — Partie à plusieurs chargée (ou Continuer au lancement) : elle s'ouvre sur le bandeau du joueur de
  l'écran (`loaded_multiplayer_game_opens_on_hand_over`). Le solo n'a jamais de bandeau (`solo_never_hands_over`).
- **C21** — Plateau à plusieurs : une figurine par joueur sur sa case (`OpponentView::figure`, `hero`), deux
  sur le portail côte à côte ; le drapeau d'un site conquis est celui du héros de son propriétaire (aujourd'hui
  toujours celui du joueur) ; l'infobulle d'une case qui porte un autre joueur le nomme, « Sam (Tovak) »
  (`board_shows_every_figure`, `flag_follows_owner`, `hover_names_other_player`).
- **C22** — Les sons, le trajet animé de la figurine (spec 075) et le départ des ennemis vaincus (spec #5)
  suivent le joueur de l'écran au lieu de `PlayerId::SOLO` (`cues_follow_screen_player`,
  `walk_follows_screen_player`).

**Fin de partie**

- **C23** — Fenêtre de fin à 3 : raison de la fin, puis « Victoire de Léa (Arythea) » ou, à égalité,
  « Victoire partagée : Léa (Arythea), Sam (Tovak) » ; un tableau, une colonne par joueur dans l'ordre des
  places : Gloire, les six Hauts Faits (points, avec le titre noté « +3 » ou « +1 »), total
  (`final_window_lists_every_player`, `PlayerView::final_scores`) — MKUE p. 15, p. 18. Le solo garde sa
  fenêtre (spec 063, tests existants inchangés).

**Parcours**

- **C24** — `ecran_partage.rs`, parcours écran : nouvelle partie à 2 (Léa, Sam) par les commandes de l'écran,
  choix des tactiques derrière les bandeaux, un tour de chacun, sauvegarde, chargement sur le bandeau, puis
  « Voir ma main » (`two_players_hand_over_round_trip`).

### Départ et préconditions

C1 à C5 partent d'une **mise en place arrangée** (héros, noms, graine) ; C3 et C5 d'un **état posé** (deck vidé,
fin de partie) comme les tests de la spec #191. C12 à C23 partent d'une `GameSession` à 2 ou 3 joueurs
construite comme `GameSession::new` (graine fixe), C13, C21 et C23 d'un état posé (cité révélée, site conquis
par l'autre joueur, partie finie). C24 n'a que des actions légales depuis le formulaire. Pas d'essai sur
graines : aucune précondition ne dépend du hasard.

### Tests existants touchés

- `NewGameForm { hero: … }` et `form.hero` : 19 écritures dans `nouvelle_partie.rs`, `conquete_en_solitaire.rs`,
  `client.rs`, `new_game.rs` ; `form_at(step, hero, scenario)` de `nouvelle_partie.rs` les regroupe.
- `NewGameStep::ALL` (3 étapes → 4) : `nouvelle_partie.rs`, `conquete_en_solitaire.rs` ; `NewGameStep::Hero` et
  `::Options` (51 usages, dont `tutoriel.rs`, `joueur_fantome.rs`) : les noms restent, l'ordre change.
- `next_only_on_scenario_step` (spec 078, C6) devient C6 : « Suivant » aussi à l'étape Joueurs, et `active`
  compte 4 étapes.
- `SaveSummary { hero: … }` et `summary.hero` : `format.rs`, `sauvegarde.rs` (arcanum-persistance),
  `nouvelle_partie.rs`, `controls.rs` ; `tests/format/sauvegarde.yaml` régénéré.
- `ScoreRecordPlayer { … }` : `scores.rs`, `parties_preparees.rs`, `tableau_des_scores.rs`, `session.rs`
  (`name` a un défaut).
- `PlayerId::SOLO` dans `session.rs`, `departure.rs`, `client.rs` (filtre des événements) et
  `arcanum-audio/src/cues.rs` : remplacés par le joueur de l'écran ; le solo rend `PlayerId(0)`, ses tests ne
  changent pas.
- `GameSession::with_runner(runner, human)` (une poignée) : appelée par `support/mod.rs`, `nouvelle_partie.rs`,
  `boucle_et_fenetre.rs`, `sauvegarde_ui.rs`, `offres.rs`, `interaction.rs` ; elle garde sa forme pour le solo, et `with_runner_players(runner, humans)` s'ajoute.

## Cas limites et refus

- **L1** — Bac à sable, Conquête en solitaire ou tutoriel coché : nombre de joueurs grisé à 1, avec
  « Ce scénario se joue seul. » ou « Imposé par le tutoriel. » ; les lignes déjà saisies restent dans le
  formulaire et reviennent si l'on repasse à Première reconnaissance sans tutoriel (`solo_scenarios_lock_one_player`).
- **L2** — Choisir le héros d'un autre joueur (clic, ↑ ou ↓) échange les deux héros (`taken_hero_is_swapped`) : à 4,
  où tous les héros sont pris, chacun peut encore changer (`four_players_can_still_change_heroes`). Amendé le
  2026-12-25 (issue #364) : le refus d'origine figeait l'écran à 4 joueurs. Une ligne mise de côté par un scénario solo
  (L1) échange aussi, pour ne pas revenir avec un héros en double (`solo_choice_never_duplicates_a_kept_row`).
- **L3** — Deux joueurs du même nom : permis ; l'écran les distingue par le héros (« Léa · Arythea »)
  (`same_names_allowed`).
- **L4** — Nom fait d'espaces seulement : vide, donc « Joueur 2 » à l'affichage (`blank_name_uses_default`).
- **L5** — Partie finie : pas de bandeau, même au chargement ; l'écran reste sur la vue du dernier joueur
  (`finished_game_has_no_hand_over`).
- **L6** — Ctrl+Z pendant le bandeau : sans effet (le retour en arrière ne remonte jamais avant `TurnStarted`,
  spec 024) (C17).

## Information cachée

Tout ce que l'écran affiche se lit dans la vue du joueur de l'écran. Champs ajoutés :

- `PlayerView::player_names` : les noms de tous les joueurs (C1, C12, C15, C19, C21, C23).
- `PlayerView::round_announced_by` : qui a annoncé la fin de la manche (C3, C12).

Déjà là (spec #191) et lus par l'écran : `turn_order`, `current_player`, `opponents` (`OpponentView`), `final_scores`.
La main d'un autre joueur n'est jamais dans la vue ; le bandeau cache en plus la main du joueur de l'écran
jusqu'à sa demande (écran seulement, rien dans le moteur).

## Libellés (i18n)

Nouvelles clés (fr ; en) :

| Clé | fr | en |
|---|---|---|
| `new_game.step_players` | Joueurs | Players |
| `new_game.next_players` | Suivant : les joueurs | Next: the players |
| `new_game.player_count` | Nombre de joueurs | Number of players |
| `new_game.player_name` | Nom du joueur {n} | Player {n}'s name |
| `new_game.solo_only` | Ce scénario se joue seul. | This scenario is played alone. |
| `new_game.recap_players` | {scenario} · {count} joueurs | {scenario} · {count} players |
| `new_game.hero_swap` | Échanger avec {name} | Swap with {name} |
| `new_game.player_chip` | {n} {name} : {hero} | {n} {name}: {hero} |
| `new_game.options.no_dummy_several` | Pas de joueur fantôme à plusieurs. | No dummy player with several players. |
| `player.default_name` | Joueur {n} | Player {n} |
| `player.name_hero` | {name} · {hero} | {name} · {hero} |
| `player.name_with_hero` | {name} ({hero}) | {name} ({hero}) |
| `hand_over.title` | {name}, à vous de jouer | {name}, your turn |
| `hand_over.reveal` | Voir ma main | Show my hand |
| `hand_over.hint` | Votre main reste cachée jusque-là. | Your hand stays hidden until then. |
| `turn_order.title` | Ordre du tour | Turn order |
| `turn_order.cards` | Main {hand} · Deck {deck} | Hand {hand} · Deck {deck} |
| `turn_order.level` | Niv. {level} | Lv. {level} |
| `turn_order.reputation` | Rép. {amount} | Rep. {amount} |
| `turn_order.you` | Vous | You |
| `turn_order.dummy` | Fantôme | Dummy |
| `turn_order.ai_short` | Ordi. {n} | AI {n} |
| `turn_order.last_turn_played` | Dernier tour joué | Last turn played |
| `turn_order.announced` | {name} a annoncé la fin de la manche : c'est votre dernier tour. | {name} announced the end of the round: this is your last turn. |
| `tactic.taken_by` | Prise par {name} | Taken by {name} |
| `score.winner` | Victoire de {player} | {player} wins |
| `score.shared_victory` | Victoire partagée : {players} | Shared victory: {players} |
| `score.title_bonus` | {points} (titre {bonus}) | {points} (title {bonus}) |

Textes obtenus : `hand_over.title` avec `{name}` = « Joueur 2 » donne « Joueur 2, à vous de jouer ». La
tournure évite « Au tour de » + nom, qui demande l'élision (« Au tour d'Anne ») qu'un libellé ne sait pas faire
(D3). `turn_order.announced` avec « Sam » : « Sam a annoncé la fin de la manche : c'est votre dernier
tour. » `score.winner` avec `{player}` = `player.name_with_hero` (« Léa (Arythea) ») : « Victoire de Léa
(Arythea) » ; en : « Léa (Arythea) wins ».

Clés réutilisées, relues dans `assets/i18n/fr.json` de `main` :

- `new_game.next` : « Suivant : choisir le héros » (étape Joueurs, C6).
- `new_game.tutorial_locked` : « Imposé par le tutoriel. » (L1).
- `scenario.first_reconnaissance.players` : « Solo » → **valeur changée** en « 1 à 4 » / « 1 to 4 ».
  Bac à sable et Conquête en solitaire gardent « Solo ».
- `panel.level` : « Niveau {level} », `panel.fame` : « {fame} / {next} » (encarts, C12).
- `dummy.title` : « Joueur fantôme : {hero} » (encart du fantôme, C14).
- `dummy.tactic` : « Tactique : {number} {name} » (infobulle du ruban, C12 ; « Tactique : 3 Planification »).
- `score.title`, `score.reason.*`, `score.knowledge`… et `score.total` « Score final : {score} » (fenêtre de fin
  à plusieurs, C23 : lignes des Hauts Faits reprises sans leurs parenthèses de compte, en tête de ligne du tableau).
- `load.entry` : « {date} · {scenario} · {hero} · {line} », `{hero}` = les héros joints par « , »
  (« Arythea, Tovak »).

Aucun symbole nouveau : seulement lettres, chiffres, « · », « : », « + », déjà dessinés.

## Interface

- **Étape Joueurs** (C6, C7, C8, L1, L4) : colonne de gauche « Nombre de joueurs », quatre boutons 1 à 4 ;
  dessous une ligne par joueur, « Nom du joueur n » et son champ (20 caractères au plus, indication
  « Joueur n ») ; à droite, la fiche du scénario comme à l'étape Scénario. Mise en page : vérification à l'œil.
- **Étape Héros à plusieurs** (C9, L2) : au-dessus de la liste des héros, une pastille par joueur
  (`new_game.player_chip`), celle sélectionnée en couleur d'accent ; héros d'un autre joueur avec « Échanger avec … ».
  En solo, rien ne change (spec 078).
- **Étape Options à plusieurs** (C11) et récapitulatif.
- **Bandeau de passage** (C17, C18, C19, C20, `GameScreen::hand_over`) : à la place de la section Main du panneau
  du bas (les unités et les compétences, publiques, restent), sur toute sa hauteur : portrait du héros, titre en
  grand, indication, bouton « Voir ma main » (Entrée, Espace). Le plateau reste visible. Couleurs et
  taille : vérification à l'œil.
- **Ruban et encarts** (C12, C14, issue #468, `turn_order`, `opponents`, `player_names`, `dummy`) : le ruban, sous les
  bandeaux, sur une ligne ; puis l'encart complet du joueur de l'écran (figurine, nom, niveau, Gloire et sa barre,
  tactique, armure, points, réputation, cristaux, deck et défausse), celui du fantôme (spec 061), et un encart court par
  autre joueur. Liseré doré de 2 points autour de la case et de l'encart du joueur actif, liseré gris autour des autres
  (vérification à l'œil). Unités et compétences des autres :
  hors de cette spec (encart court), au survol de l'encart plus tard si besoin.
- **En-tête de la section détaillée** (C15).
- **Plateau** (C21) : figurines, drapeaux, infobulle.
- **Fenêtre de fin à plusieurs** (C23, `final_scores`) : un `egui::Grid`, défilement si besoin.

**Parties préparées** (`docs/verification-manuelle.md`) :

- `ecran-partage-debut` : Première reconnaissance à 3 (Léa Arythea, Sam Tovak, Max Goldyx), graine fixe, juste
  après la mise en place : bandeau de Max (dernier choisi, il prend sa tactique le premier). On y voit le
  bandeau, « Voir ma main », la fenêtre des tactiques, puis le bandeau de Sam et « Prise par Max ».
- `ecran-partage-tour` : la même, tactiques prises, premier tour de Léa fini, figurines de Léa et de Sam sur
  des cases voisines, un village conquis par Léa : bandeau de Sam, puis les encarts dans l'ordre et le liseré,
  les figurines, le drapeau de Léa et l'infobulle « Léa (Arythea) ».
- `ecran-partage-fin` : 2 joueurs, dernière manche, fin de manche annoncée par Léa, dernier tour de Sam : la
  ligne « Léa a annoncé… », puis « Finir le tour » donne la fenêtre de fin à deux colonnes.

### Raccourcis clavier

| Touche | Effet | Contexte |
|---|---|---|
| Entrée, Espace | « Voir ma main » | Partie à plusieurs, bandeau de passage affiché |
| 1 à 4 | Sélectionner le joueur dont on choisit le héros | Écran de nouvelle partie, étape Héros, à plusieurs, hors champ de saisie |
| ← / → | Passer à l'étape d'avant ou d'après : Scénario, Joueurs, Héros, Options (ligne existante, étape ajoutée) | Écran de nouvelle partie, hors champ de saisie |

Pendant le bandeau, les autres touches de jeu n'agissent pas (C17, sauf O et D, issue #386) ; Ctrl+S, Ctrl+O, Ctrl+Q, F11, Ctrl+, et les
touches du plateau (flèches, + / -, Début) agissent. Reportées dans `docs/raccourcis.md`.

## Hors périmètre

- Animation du tour du joueur fantôme : #195.
- Scénarios compétitifs : #193 ; combat entre joueurs : #194.
- Colonne « Place » et regroupement par partie dans le tableau des scores : les lignes à plusieurs s'y
  inscrivent (C5) et s'affichent une par joueur comme aujourd'hui (spec #74).
- Détail des unités et compétences d'un autre joueur (survol de son encart).
- Recentrer le plateau sur la figurine du joueur qui arrive (Début le fait déjà).
- Couleur propre à chaque joueur hors héros : la couleur du héros suffit (héros tous différents).

## Découpage proposé (deux fils de code)

Plan de plus de 8 étapes, moteur et écran : deux fils successifs sur la branche (CLAUDE.md).

1. Moteur, persistance, session : C1 à C5, C16 à C18, C20, C22, L5, L6 (noms, vue, résumé, scores, poignées
   par joueur, joueur de l'écran, état du bandeau sans dessin).
2. Écran : C6 à C15, C19, C21, C23, C24, L1 à L4, libellés, parties préparées, vérification à l'œil, docs
   (`architecture.md`, `raccourcis.md`, `verification-manuelle.md`, index par notion).

## Questions ouvertes

Aucune.

## Décisions (Mathieu, 2026-12-08 : propositions acceptées)

- **D1 — Disposition du panneau de droite** (Q1) : encarts courts de tous les joueurs en tête, dans l'ordre du tour,
  liseré sur le joueur de l'écran ; section détaillée du joueur de l'écran dessous, toujours au même endroit. Remplacée
  par l'issue #468 (Mathieu, 2026-12-30) : un ruban donne l'ordre, chaque joueur n'a plus qu'un encart, à place fixe, et
  un liseré doré entoure celui du joueur actif.
- **D2 — Noms dans la configuration** (Q2) : `GameConfig::player_names`, portés par `GameStarted` ; pas de migration
  nouvelle (format 2 pas encore publié).
- **D3 — Libellé du bandeau** (Q3) : « Léa, à vous de jouer » (« {name}, your turn »), pour éviter l'élision.
- **D4 — Étape Joueurs à part** (Q4) : quatre étapes, Scénario, Joueurs, Héros, Options.
- **D5 — Pendant le bandeau** (Q5) : aucune action de jeu ; seuls la caméra du plateau, le Menu et « Voir ma main » agissent.
