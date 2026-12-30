# #313 — Tour de l'ordinateur lisible : pause, défausse et tour précédent des autres joueurs

- Statut : validée (Mathieu, 2026-12-18)
- Issue : #313 (Epic #199, milestone v0.6.0)
- Dépend de : spec #200 (sièges IA, côté de l'ordinateur), #192 (écran partagé, bandeau de passage, encarts « Ordre du
  tour »), 073 (zone de jeu et faits du tour), 080 (préférences) ; à coder après #300 (même zone du moteur)
- Livret : MKUE p. 3 (zone du joueur, défausse face visible), p. 11 (fin du tour)
- Crates touchées : arcanum-core (état, vue), arcanum-persistance (préférence), arcanum-i18n (libellés), arcanum-ui
  (session, écran)

## Objectif

Quand l'ordinateur finit son tour, l'écran s'arrête sur son côté de la table tel qu'il était à la fin de ce tour
(cartes jouées et faits du tour) jusqu'à ce que le joueur clique « Suivant » ; la pause se coupe dans les préférences.
À tout moment, l'encart « Ordre du tour » de chaque autre joueur, humain ou ordinateur, ouvre sa défausse et son tour
précédent (cartes jouées et faits marquants), pour y revenir après avoir cliqué trop vite.

## Règles

- **Défausse face visible** (MKUE p. 3, illustration de la zone du joueur, *Discard pile (face up)*) : information
  publique que tout joueur peut consulter, la sienne comme celle des autres (Compendium, Miscellaneous S2). La spec la
  met dans la vue de chaque autre joueur, dans l'ordre (dernière carte posée en premier à l'écran, comme sa propre
  défausse, spec 073).
- **Fin du tour** (MKUE p. 11, 3) : les cartes de la zone de jeu partent dans la défausse, les points et les jetons de
  mana sont perdus. Le moteur n'en change rien : le tour précédent en garde une copie, pour l'écran seulement.
- **Cartes jouées et faits** : posés face visible et sur la table pendant le tour (MKUE p. 3, *Play Area* ; spec #200),
  donc publics ; s'en souvenir après le tour ne révèle rien.
- Aucune règle du jeu ne change : ni action, ni événement nouveaux ; la pause est un état de l'écran.

## Modèle

Termes du glossaire utilisés : ordinateur, joueur de l'écran, bandeau de passage, zone de jeu, faits du tour,
défausse, Accélérer ; et, de la spec #200, « côté de l'ordinateur » et « joueur montré ». **Nouveaux termes** (ajoutés au glossaire par cette PR) :

- « Pause de fin de tour » (`AiTurnPause`, session) : après le tour d'un ordinateur, l'écran reste sur son côté
  jusqu'à « Suivant ».
- « Tour précédent » (`TurnRecord`, vue) : le dernier tour terminé d'un joueur, ses cartes jouées et ses faits. Le mot
  « Dernier tour » est déjà pris (fin de la manche annoncée, `LastTurnAnnounced`, « Dernier tour joué » de l'encart) :
  on ne l'emploie pas ici.

Données nouvelles, en mots :

- **Tour précédent dans l'état** : `PlayerState::previous_turn` (`TurnRecord { cards: Vec<PlayedCard>, facts:
  Vec<TurnFact> }`), vide au départ.
  - `cards` : la zone de jeu telle qu'elle était quand le joueur a fini son tour, avant que la fin du tour n'en retire
    des cartes (Euphorie cristalline revenue en main, spec 025 ; Temporisation, spec 052 ; Distorsion temporelle,
    spec 057) ni ne la défausse. Le moyen (copie relevée à chaque carte posée, ou au premier événement de la fin du
    tour) est laissé à l'implémentation ; le résultat est vérifié par C2.
  - `facts` : les faits du tour (`turn_facts`, spec 073) de son `TurnStarted` (ou `ExtraTurnStarted`) jusqu'au
    `TurnStarted` suivant de n'importe quel joueur, `RoundEnded` ou `GameEnded` : les récompenses et le cristal de la
    mine de la fin du tour (après `TurnEnded`, MKUE p. 11, 4 et 5) en font partie (C3).
  - Le tour précédent est remplacé à la fin du tour suivant du même joueur ; pendant ce tour, il reste celui d'avant
    (C4). Il traverse les fins de manche.
  - L'état se reconstruit par le journal (sauvegarde = journal, spec 038) : **aucun changement du format des
    sauvegardes**, aucune migration ; une partie chargée retrouve le tour précédent de chacun (C6). L'issue
    prévoyait un changement de format : il n'y en a pas.
- **Vue** : `OpponentView::discard` (`Vec<CardId>`, dans l'ordre de la pile, dernière carte posée en dernier, comme
  `PlayerView::discard`) remplace `discard_size` ; `OpponentView::previous_turn` (`TurnRecord`). Le joueur de l'écran
  n'en a pas besoin pour lui-même (hors périmètre).
- **Préférence** : `Preferences::ai_turn_pause: bool`, `#[serde(default = …)]` vrai : un fichier plus ancien donne la
  pause active (C17). Elle voyage jusqu'à la session dans `AiPace`, qui gagne `pause: bool` (vrai par défaut), comme
  les animations et la vitesse (spec #200 C19) : changée en cours de partie, elle vaut dès le tour suivant de
  l'ordinateur.
- **Session** (arcanum-ui) : `GameSession::ai_pause: Option<PlayerId>`, l'ordinateur dont la pause est en cours.
  - Elle commence, pause active, quand un ordinateur a fini toute sa fin de tour : au premier `TurnStarted`,
    `ExtraTurnStarted`, `RoundEnded` ou `GameEnded` qui suit son `TurnEnded`, une fois finies les animations de son
    dernier coup (C14 de la spec #200).
  - Pendant la pause, le joueur montré (`shown_player`) reste l'ordinateur ; la barrière des coups de l'ordinateur
    reste fermée (aucun ordinateur ne joue, pas même lui pour un tour de plus) ; les commandes de jeu de l'humain
    n'agissent pas (C10).
  - « Suivant » (`Command::EndAiPause`) la termine : la partie reprend là où elle en est.
- **Écran** : `GameScreen::ai_pause` (bandeau de la barre d'action) ; `TurnOrderCard` gagne deux boutons, la défausse
  et le tour précédent ; deux fenêtres, la défausse d'un autre joueur (même fenêtre que sa propre défausse,
  `pile_window`) et son tour précédent.

### Tests existants touchés

Recherche faite dans `crates/*/tests` et `crates/*/src` :

- **`OpponentView::discard_size` retiré** (`grep -rn '\.discard_size\b'`) : `crates/arcanum-core/tests/multijoueur.rs:847`
  (`b.discard_size` → `b.discard.len()`), `crates/arcanum-ui/src/screen/turn_order.rs:72` et
  `crates/arcanum-ui/src/screen/ai_side.rs:131` (code d'écran, lu par C11 et C12).
- **Pause active par défaut** dans `AiPace::default()` : les tests de la spec #200 qui font jouer l'ordinateur
  (`crates/arcanum-ui/tests/sieges_ia.rs` : `play_until`, `settle`, `catch_up`, `ai_just_asked`,
  `two_humans_and_ai_hand_over` ; `crates/arcanum-ui/tests/animations_ia/mod.rs`) attendraient « Suivant » sans fin.
  Leur partie commune (`started()`, et la session de `two_humans_and_ai_hand_over`) coupe la pause par
  `set_ai_pace(AiPace { pause: false, .. })` : ils gardent leur sens, la seconde moitié de
  `panels_show_ai_side_during_its_turn` (retour au côté de Léa dès `TurnEnded`) devient le cas « pause coupée » (C16).
  Modification de test signalée et justifiée ici, comme le demande `CLAUDE.md`.
- **`Preferences { … }`** écrit en entier : `crates/arcanum-persistance/tests/preferences.rs` (6 écritures) et
  `crates/arcanum-ui/tests/preferences.rs` (2) prennent `ai_turn_pause` ; `crates/arcanum-ui/src/client.rs`
  (`ai_pace`) le transmet.
- **`TurnOrderCard { … }`** : deux écritures dans `crates/arcanum-ui/src/screen/turn_order.rs` (joueur, fantôme).
- **Lignes des préférences** : `crates/arcanum-ui/tests/preferences.rs` lit les cases de la section Affichage ; la
  ligne ajoutée (C17) n'en retire aucune.
- Les traces JSONL de l'arène (spec #299) sérialisent la vue : elles grossissent de la défausse et du tour précédent
  de chacun ; `tests/arene.rs` ne compare pas leur taille (aucun changement attendu).

## Actions et événements

Aucune action ni aucun événement nouveaux. Commandes d'écran :

| Commande d'écran | Effet | Sans effet si… |
|---|---|---|
| `Command::EndAiPause` | « Suivant » : termine la pause de fin de tour | aucune pause en cours |
| `Command::OpenPlayerDiscard(PlayerId)` | ouvre la défausse de cet autre joueur (ferme les autres fenêtres de pile) | joueur inconnu, défausse vide |
| `Command::OpenPreviousTurn(PlayerId)` | ouvre la fenêtre du tour précédent de cet autre joueur | joueur inconnu, aucun tour terminé |
| `Command::ClosePreviousTurn` | ferme cette fenêtre (Fermer, Échap) | fenêtre fermée |

La défausse d'un autre joueur se ferme par la commande existante `Command::CloseDiscard` (Fermer, Échap).

## Comportements attendus

Tests moteur dans `crates/arcanum-core/tests/tour_precedent.rs`, tests d'écran dans
`crates/arcanum-ui/tests/tour_ia_lisible.rs`, sauf mention. Parties : celles de la spec #200 (`config()` de
`sieges_ia.rs` : Première reconnaissance, graine 7, Léa (Arythea, humain) + Ordinateur 2 (Tovak, Hasard)), et pour le
moteur un état posé par événements, comme `faits_du_tour.rs` (spec 073).

**Moteur : la défausse et le tour précédent dans la vue**

- **C1** — **Défausse des autres** : à deux joueurs, Léa finit un tour où elle a joué Marche (March : Mouvement 2)
  puis Célérité (Swiftness : Mouvement 2) ; la vue de Sam porte `opponents[Léa].discard == [Marche, Célérité]`, dans
  l'ordre de la pile (`opponent_discard_in_view`) — MKUE p. 3 ; Compendium, Miscellaneous S2.
- **C2** — **Cartes du tour précédent** : même tour ; `opponents[Léa].previous_turn.cards` donne Marche puis Célérité
  avec leur effet joué (`PlayedCard`), alors que sa zone de jeu (`play_area`) est vide. Avec Euphorie cristalline
  (Crystal Joy, carte propre de Goldyx) reprise en main à la fin du tour (spec 025), elle figure quand même dans les
  cartes du tour précédent (`previous_turn_keeps_cards_leaving_play_area`) — MKUE p. 11, 3.b.
- **C3** — **Faits du tour précédent** : Léa finit un tour où sa réputation a baissé de 1, puis, après `TurnEnded`,
  gagne un cristal vert et prend la Bannière de gloire (Banner of Glory) en récompense (événements de
  `turn_facts_cleared_at_turn_start`, spec 073) ; avant le `TurnStarted` suivant, `previous_turn.facts` porte les
  trois faits dans l'ordre ; après le `TurnStarted` de Sam, il les porte toujours, alors que `turn_facts` de Léa reste
  inchangé jusqu'à son propre tour (`previous_turn_includes_end_of_turn_rewards`) — MKUE p. 11, 4 et 5.
- **C4** — **Remplacement** : pendant le tour suivant de Léa, son tour précédent reste celui d'avant ; à la fin de ce
  tour, il est remplacé par le nouveau (`previous_turn_replaced_at_next_turn_end`).
- **C5** — **Avant tout tour** : au premier tour de la partie, le tour précédent de chacun est vide (aucune carte,
  aucun fait) (`previous_turn_empty_at_start`). Il traverse la fin de la manche : le tour de Léa joué en dernier de la
  manche 1 reste son tour précédent au début de la manche 2 (`previous_turn_survives_round_end`).
- **C6** — **Sauvegarde** : une partie Léa + Ordinateur 2 sauvegardée après le premier tour de l'ordinateur et
  rechargée donne la même défausse et le même tour précédent dans la vue de Léa ; le format des sauvegardes est
  inchangé (empreinte `tests/format/sauvegarde.yaml` identique) (`previous_turn_rebuilt_on_load`,
  arcanum-persistance).

**Écran : la pause de fin de tour**

- **C7** — **Pause** : partie Léa + Ordinateur 2, pause active. L'ordinateur finit son tour : une fois ses animations
  finies, l'écran reste sur son côté (`GameScreen::shown_player` = Ordinateur 2) ; la zone de jeu titrée « Zone de jeu
  de Ordinateur 2 » (`play_area.title_of`) montre ses cartes du tour (`OpponentView::previous_turn.cards`), et la
  section des faits ses faits du tour (`previous_turn.facts`, ou « Rien de marquant », `panel.nothing_this_turn`) ;
  ses points et jetons sont ceux de la vue, remis à zéro par la fin du tour (MKUE p. 11, 3). La barre d'action affiche
  « Ordinateur 2 a fini son tour. » (`ai.turn_over`) et le bouton « Suivant » (`ai.next`, Entrée)
  (`pause_keeps_ai_side_after_its_turn`).
- **C8** — **Suivant** : « Suivant » (bouton ou Entrée) termine la pause ; les panneaux passent au côté de Léa, qui
  joue son tour (`next_ends_pause`).
- **C9** — **Après chaque tour d'ordinateur** (décision de Mathieu, Q1) : Léa + Ordinateur 2 + Ordinateur 3
  (Première reconnaissance, 3 joueurs) ; après le tour d'Ordinateur 2, la pause ; tant qu'elle dure, Ordinateur 3 ne
  joue pas (aucun coup ajouté au journal) ; « Suivant », Ordinateur 3 joue son tour, puis sa propre pause
  (`pause_after_each_ai_turn`). Un tour de plus de l'ordinateur (Au bon moment, The Right Moment, spec 060) est suivi
  d'une pause comme un autre.
- **C10** — **Ce qui agit pendant la pause** : comme pendant une décision de l'ordinateur (spec #200 C21) : la caméra,
  le Menu, la fenêtre Offres, les boutons des encarts (défausse, joueur fantôme compris, tour précédent, C11, C12)
  et sa propre défausse (touche D ; O ouvre aussi les Offres, issue #386) ; aucune commande de jeu
  de Léa, aucune fenêtre de choix (tactiques, récompenses) ne s'ouvre ; « Accélérer » n'est pas proposé ; Ctrl+Z ne
  reprend rien (spec #200 C23) (`pause_blocks_game_commands`).
- **C11** — **Fin de manche et fin de partie** : quand le tour de l'ordinateur est le dernier de la manche, la pause
  précède le choix des tactiques de la manche suivante ; quand il finit la partie, elle précède la fenêtre de fin
  (spec #192 C23), qui s'ouvre après « Suivant » (QS2) (`pause_before_new_round`, `pause_before_end_window`).
- **C12** — **Deux humains et un ordinateur** (QS1, un seul bandeau) : Léa, Sam et Ordinateur 3 (spec #200 C13) ;
  après le tour de l'ordinateur, quand l'humain qui suit n'avait pas l'écran, la pause et le bandeau de passage ne
  font qu'un : le bandeau dit « Ordinateur 3 a fini son tour. » (`ai.turn_over`) puis « Sam, à vous de jouer »
  (`hand_over.title`), avec « Voir ma main » (Entrée ou Espace, spec #192) et sans « Suivant » ; le côté de
  l'ordinateur (C7) reste à l'écran jusqu'à « Voir ma main », qui termine la pause et montre la main de Sam. Si
  l'humain qui suit avait déjà l'écran, la pause seule (C7) (`pause_merges_with_hand_over`).
- **C13** — **Sauvegarder pendant la pause** : permis ; la pause n'est pas sauvegardée : la partie chargée reprend
  sans pause, au tour du joueur qui suit (`load_resumes_without_pause`).

**Écran : la pause coupée et la préférence**

- **C14** — **Pause coupée** (préférence décochée) : comme aujourd'hui (spec #200 C12, test
  `panels_show_ai_side_during_its_turn`), les panneaux reviennent au côté de Léa dès la fin du tour de l'ordinateur,
  sans bandeau ni « Suivant » (`no_pause_when_preference_off`).
- **C15** — **Préférence changée en cours de partie** : décochée pendant une pause, la pause en cours se termine comme
  par « Suivant » ; cochée pendant le tour de l'ordinateur, la pause vient à la fin de ce tour
  (`pause_preference_applies_at_once`).
- **C16** — **Accélérer et animations** : « Accélérer » (spec #200 C20) ou « Animations » décochée ne suppriment pas
  la pause : elle vient dès la fin du tour (`pause_kept_when_hurried`).
- **C17** — **Préférences** : section Affichage, sous « Vitesse de l'ordinateur », une case « Pause après chaque tour
  de l'ordinateur » (`preferences.ai_turn_pause`), cochée par défaut ; enregistrée, et un fichier de préférences sans
  ce champ (spec #200) la donne cochée (`ai_turn_pause_preference`, arcanum-ui ; `missing_ai_turn_pause_is_on`,
  arcanum-persistance).

**Écran : l'encart de chaque autre joueur**

- **C18** — **Boutons de l'encart** : à plusieurs, l'encart « Ordre du tour » (spec #192 C12) de chaque autre joueur,
  humain ou ordinateur, porte deux boutons après « Main · Deck » : « Défausse 3 » (`discard.count`)
  et « Tour préc. » (`turn_order.previous_turn_short`, « Tour précédent » en infobulle ; issue #468). « Défausse » est grisé si sa défausse est vide
  (`OpponentView::discard`), « Tour précédent » s'il n'a fini aucun tour (`OpponentView::previous_turn` à `None`, C5) ; un tour fini sans carte ni fait
  (annonce de la fin de la manche, défausse seule) l'active, la fenêtre dit « Aucune carte jouée » et « Rien de marquant »
  (issue #321). Pendant le bandeau de passage (spec #192), ces boutons et Échap agissent (issue #322).
  L'encart du joueur de l'écran n'en a pas ; celui du joueur fantôme garde sa défausse (spec 061), sans tour précédent
  nouveau (`turn_order_cards_have_discard_and_previous_turn`).
- **C19** — **Défausse d'un autre joueur** : « Défausse » sur l'encart d'Ordinateur 2 ouvre la fenêtre « Défausse de
  Ordinateur 2 » (`discard.title_of`), ses cartes de la dernière posée à la première, comme la fenêtre de sa propre
  défausse (`pile_window`, spec 073) ; Fermer ou Échap la ferment (`opponent_discard_window`).
- **C20** — **Défausse depuis le côté de l'ordinateur** : pendant son tour ou sa pause, le bouton « Défausse n »
  (`discard.count`) de son côté, grisé depuis la spec #200 faute de contenu dans la vue, ouvre la même
  fenêtre (`ai_side_discard_opens`).
- **C21** — **Tour précédent** : « Tour précédent » sur l'encart d'Ordinateur 2 ouvre la fenêtre « Tour précédent de
  Ordinateur 2 » (`turn_order.previous_turn_title`) : ses cartes jouées en miniatures, comme dans la zone de jeu
  (spec #98), puis ses faits, avec les libellés de la zone de jeu et des faits (`play_area.line*`, `turn_fact.*`,
  spec 073), ou « Rien de marquant » ; c'est le même contenu que la pause (C7), dessiné par le même composant ; Fermer
  ou Échap la ferment (`previous_turn_window`). Elle s'ouvre aussi pendant le tour de Léa, pendant celui de
  l'ordinateur (elle montre alors son tour d'avant, C4), et pendant le tour d'un autre humain à l'écran partagé.
- **C22** — **Partie finie** : les deux boutons des encarts restent actifs, pour revoir le dernier tour de chacun
  (`buttons_after_game_end`).

## Cas limites et refus

- **L1** — **Solo** (Première reconnaissance à 1 joueur, Bac à sable, Conquête en solitaire) : aucun autre joueur,
  donc aucun bouton nouveau ; le fantôme garde ses encarts de la spec 061 ; jamais de pause (aucun ordinateur)
  (`solo_has_no_previous_turn_button`).
- **L2** — **Tous humains** : jamais de pause ; les boutons des encarts sont là (C18), utiles à l'écran partagé
  (`humans_only_never_pause`).
- **L3** — **Tour passé** (jeton retourné, défense complète ou assaut coopératif, specs #194 et #197) : l'ordinateur
  qui passe son tour ne joue pas de tour : pas de pause ; son tour précédent reste le dernier qu'il a joué
  (`skipped_ai_turn_has_no_pause`).
- **L4** — **Annonce de la fin de la manche** : un ordinateur qui annonce la fin de la manche au lieu de jouer
  (MKUE p. 6, 3) finit un tour sans carte jouée : la pause vient, sa zone de jeu est vide et les faits disent « Rien de
  marquant » ; l'encart dit déjà « Dernier tour joué » (`turn_order.last_turn_played`) le moment venu
  (`pause_after_announcement`).
- **L5** — **Distorsion temporelle** (Time Bending, sort Distorsion spatiale renforcé, spec 057) : les cartes jouées
  reviennent en main ; le tour précédent les montre quand même, et la défausse ne les contient pas (cas moteur
  `previous_turn_keeps_cards_leaving_play_area`, avec Euphorie cristalline C2 ; ici, état posé avec
  `CardsReturnedToHand`).
- **L6** — **Pendant une décision de l'humain dans le tour de l'ordinateur** (sa défense quand l'ordinateur l'attaque,
  spec #194 ; une invitation à un assaut coopératif, spec #197) : rien ne change ; la pause vient à la fin du tour de
  l'ordinateur, après ces décisions (`pause_after_duel_turn`).
- **L7** — **Fenêtres ouvertes** : la défausse et le tour précédent d'un joueur sont des fenêtres de consultation ;
  une seule à la fois (ouvrir l'une ferme l'autre et la défausse propre de Léa), comme les piles de la spec 061
  (`one_pile_window_at_a_time`).

## Information cachée

Tout ce que l'écran affiche se lit dans la vue du joueur de l'écran. Champs ajoutés :

- `OpponentView::discard` : la défausse d'un autre joueur, publique (MKUE p. 3 ; Compendium, Miscellaneous S2)
  (C1, C18 à C20). Remplace `discard_size`.
- `OpponentView::previous_turn` : `Option` (`None` avant son premier tour fini, issue #321) ; son tour précédent, cartes jouées et faits, publics pendant son tour (C2 à C5, C7,
  C18, C21).

Un joueur automatique reçoit aussi ces champs dans sa vue : rien de caché. La main, le deck et l'ordre des pioches
des autres restent hors de la vue.

## Libellés (i18n)

Nouvelles clés (fr ; en) :

| Clé | fr | en |
|---|---|---|
| `ai.turn_over` | {name} a fini son tour. | {name} has finished their turn. |
| `ai.next` | Suivant | Next |
| `turn_order.previous_turn` | Tour précédent | Previous turn |
| `turn_order.previous_turn_short` | Tour préc. | Prev. turn |
| `turn_order.previous_turn_title` | Tour précédent de {name} | {name}'s previous turn |
| `discard.title_of` | Défausse de {name} | {name}'s discard pile |
| `preferences.ai_turn_pause` | Pause après chaque tour de l'ordinateur | Pause after each computer turn |

Textes obtenus : `ai.turn_over` avec `{name}` = « Ordinateur 2 » (`player.default_ai_name`) : « Ordinateur 2 a fini
son tour. » ; en : « Computer 2 has finished their turn. ». `turn_order.previous_turn_title` : « Tour précédent de
Ordinateur 2 » ; avec « Sam » : « Tour précédent de Sam ». `discard.title_of` : « Défausse de Ordinateur 2 » : sans
élision, comme « Zone de jeu de Ordinateur 2 » (spec #192 D3, spec #200). Aucun symbole nouveau (point final et
apostrophe déjà dessinés).

Clés réutilisées, relues dans `assets/i18n/fr.json` de `main` :

- `discard.count` : « Défausse {count} » : bouton de chaque encart (C18, C20 ; libellé raccourci par l'issue #468).
- `play_area.title_of` : « Zone de jeu de {name} » : zone de l'ordinateur pendant la pause (C7).
- `panel.nothing_this_turn` : « Rien de marquant » : pause et fenêtre sans fait (C7, C21, L4).
- `turn_fact.*` (`explored` « Tuile révélée », `defeated`, `fame`, `line_fame`, `reputation`, `wounds`, `healed`,
  `crystal`, `card`, `unit_gained`, `unit_lost`, `unit_wounded`, `unit_healed`, `plundered`, `burned`,
  `card_destroyed`, `crystals_returned`, `enemy_destroyed`) et `play_area.line*` : faits et cartes, comme la zone de
  jeu (spec 073) ; aucune variante de `TurnFact` nouvelle, donc aucune clé de fait nouvelle.
- `hand_over.title` : « {name}, à vous de jouer » ; `hand_over.reveal` : « Voir ma main » (C12).
- `offers.close` : « Fermer » (fenêtres C19, C21).
- `preferences.display` : « Affichage » ; `preferences.ai_speed` : « Vitesse de l'ordinateur » (C17, place de la
  case).

| Élément affiché | Variante | Clé |
|---|---|---|
| Bandeau de pause | seul | `ai.turn_over` + bouton `ai.next` |
| Bandeau de pause | fondu avec le bandeau de passage (C12) | `ai.turn_over` + `hand_over.title` + bouton `hand_over.reveal` |
| Bouton de l'encart | Défausse (active ou grisée) | `discard.count` |
| Bouton de l'encart | Tour précédent (actif ou grisé) | `turn_order.previous_turn_short`, infobulle `turn_order.previous_turn` |
| Titre de fenêtre | Défausse d'un autre joueur | `discard.title_of` |
| Titre de fenêtre | Tour précédent | `turn_order.previous_turn_title` |
| Contenu du tour précédent | cartes / faits / aucun fait | `play_area.line*` / `turn_fact.*` / `panel.nothing_this_turn` |

## Interface

- **Bandeau de pause** dans la barre d'action (C7, C8, `GameScreen::ai_pause`) : « Ordinateur 2 a fini son tour. »
  et « Suivant » (Entrée). Mise en page : celle du bandeau « réfléchit… » de la spec #200, vérification à l'œil.
- **Côté de l'ordinateur pendant la pause** (C7, `OpponentView::previous_turn`) : sa zone de jeu et ses faits tirés
  du tour précédent ; le reste comme pendant son tour (spec #200 C12 : main masquée, unités, compétences, en-tête).
- **Encarts « Ordre du tour »** (C18, `OpponentView::discard`, `OpponentView::previous_turn`) : deux petits boutons
  sous la ligne des cartes, pour chaque autre joueur. Taille et place : vérification à l'œil.
- **Fenêtre « Défausse de … »** (C19, C20, `OpponentView::discard`) : celle de la défausse du joueur (`pile_window`).
- **Fenêtre « Tour précédent de … »** (C21, `OpponentView::previous_turn`) : miniatures des cartes jouées puis faits,
  composant commun avec la pause (C7). Mise en page : vérification à l'œil.
- **Préférences** (C17) : la case sous les trois boutons de la vitesse.

**Parties préparées** (`docs/verification-manuelle.md`) : celles de la spec #200 suffisent, aucune nouvelle.

- `ordinateur-solo` : « Finir le tour » de Léa, le tour de l'ordinateur, puis la pause sur son côté (cartes et faits),
  « Suivant » ; ensuite « Tour précédent » et « Défausse » sur son encart ; refaire avec la préférence décochée (C7,
  C8, C14, C18 à C21).
- `ordinateur-deux-humains` : « Finir le tour » de Sam, le tour de l'ordinateur, puis le bandeau unique de Léa sur
  le côté de l'ordinateur (C12) ; « Défausse » et « Tour précédent » de Sam depuis l'écran de Léa (C18, L2).

### Raccourcis clavier

- **Entrée** : « Suivant » du bandeau de pause, pendant la pause seulement (C8). Espace reste « Accélérer » pendant le
  tour de l'ordinateur et n'agit pas sur la pause : une pression de trop pour accélérer ne la saute pas.
- **Échap** : ferme la fenêtre de la défausse ou du tour précédent d'un autre joueur (comme les autres fenêtres de
  pile, spec 061).

Reportés dans `docs/raccourcis.md` par le fil d'écran.

## Hors périmètre

- Journal complet de la partie (tous les tours, tous les joueurs).
- Tour précédent du joueur de l'écran lui-même (sa défausse est déjà dans son panneau).
- Trajet de l'ordinateur redessiné sur le plateau pendant la pause : sa figurine est déjà sur sa case d'arrivée.
- Écran de combat en spectateur (écarté par la spec #200), sons de la pause.
- Pause après le tour d'un humain : le bandeau de passage (spec #192) suffit.

## Découpage proposé (deux fils de code)

Plan de plus de 8 étapes, moteur et écran à la fois : deux fils successifs sur la branche (CLAUDE.md, décision Q4 de
Mathieu dans l'issue).

1. Moteur, persistance et session : C1 à C6, C8 à C11, C13 à C16, L3, L5, L6 (tour précédent dans l'état et la vue,
   défausse dans la vue, préférence, `AiPace::pause`, pause de la session et ses commandes, tests de la spec #200
   adaptés).
2. Écran : C7, C12, C17 à C22, L1, L2, L4, L7 (bandeau, côté de l'ordinateur pendant la pause, encarts, fenêtres,
   préférences, libellés), vérification à l'œil, docs (`architecture.md`, `raccourcis.md`,
   `verification-manuelle.md`, index par notion).

## Questions ouvertes

Aucune.

## Décisions (Mathieu, 2026-12-18, commentaire de l'issue et carte de décision)

- **QS1 — Pause et bandeau de passage fondus** (carte de décision, 2026-12-18) : un seul bandeau quand un autre
  humain suit l'ordinateur (C12).
- **QS2 — Fin de partie** (2026-12-18) : la pause vient aussi avant la fenêtre de fin (C11).
- **Pause** (issue, Q1) : après **chaque** tour d'ordinateur, avant d'effacer les cartes jouées et les faits du tour
  (C7, C9).
- **Désactivable** (issue, Q2) : préférence, active par défaut (C14, C17).
- **Tour précédent** (issue, Q3) : par un bouton de l'encart, qui ouvre une fenêtre (C18, C21).
- **Une seule spec** (issue, Q4) : la défausse des autres joueurs en fait partie ; code en deux fils si trop gros
  (Découpage).
