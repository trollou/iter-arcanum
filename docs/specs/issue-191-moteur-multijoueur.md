# #191 — Moteur : partie de 2 à 4 joueurs humains

- Statut : à valider
- Issue : #191 (Epic #30, milestone v0.4.0)
- Dépend de : spec 060 (tactiques), 061 (joueur fantôme, ordre du tour), 063 (Première reconnaissance), 051 (compétences), 052 (retraite forcée), 043 (forteresses)
- Livret : MKUE p. 3, 4, 6, 7, 8, 11, 15, 16, 18
- Crates touchées : arcanum-core, arcanum-persistance (sauvegarde), arcanum-ui (compilation seulement : l'écran reste à un joueur)

## Objectif

Le moteur sait jouer une Première reconnaissance à 2, 3 ou 4 héros, tous humains, chacun avec ses cartes,
son deck, ses unités et ses compétences, sur un plateau, une Source et des offres partagés. Les tours
s'enchaînent dans l'ordre du tour, la manche et la partie finissent comme le dit le livret, et le score
final désigne le ou les vainqueurs. L'écran partagé (#192), les autres scénarios (#193) et le combat entre
joueurs (#194) s'appuient sur ce moteur.

## Règles

- **Scénario** (MKUE p. 18, *First Reconnaissance*) : seul scénario multijoueur de cette spec (Blitz et Full
  Conquest : #193). À 2, 3 ou 4 joueurs : 8, 9 ou 11 tuiles de campagne, 3 manches (Jour, Nuit, Jour),
  1 tuile royaume de cité et 2 sans cité comme aujourd'hui ; pas de joueur fantôme. Le solo garde ses
  4 manches et ses 8 tuiles (spec 063). Conquête en solitaire reste à un joueur (refus, L1).
- **Combat entre joueurs interdit** (MKUE p. 18, *Special Rules* : *No Player vs. Player combat is allowed*) :
  c'est la règle *No Player versus Player Combat* (MKUE p. 16) ; il viendra avec #194.
- **Mise en place** (MKUE p. 3) : un héros différent par joueur, dans l'ordre où ils ont été choisis
  (l'ordre de la configuration) ; cet ordre donne le premier ordre du tour (*Round Order tokens*). Chaque
  joueur a son deck mélangé, ses 5 cartes, sa pile de compétences, ses jetons Bouclier. Source : joueurs
  plus 2 dés (`mana::source_size`, déjà écrit pour N) ; offre d'unités : joueurs plus 2 cartes, à la mise en
  place et à chaque nouvelle manche (MKUE p. 4, 2.c). Le joueur fantôme ne compte pas (Compendium, *Setup* S1).
- **Compétences** (MKUE p. 3, *Pile of Skill tokens*) : en partie compétitive, la compétence interactive
  coopérative est retirée ; la compétitive (Source Freeze…) n'est pas dans le contenu. Proposé : piles de
  10 compétences, sans les interactives, comme la variante *No Interactive Skills* (MKUE p. 16 ; Q2).
  Au niveau pair, la compétence révélée non prise va dans l'offre commune (MKUE p. 11), qu'un autre joueur
  peut prendre ; pas de révélation du fantôme à plusieurs.
- **Sorts compétitifs** : la Première reconnaissance les exclut déjà (`SpellSet`, spec 064) ; on garde
  (MKUE p. 16, *No Interactive Spells* ; Q2).
- **Tactiques** (MKUE p. 4, 3) : chaque manche, le joueur à la plus faible Gloire choisit le premier, puis
  le suivant ; à égalité, celui qui est plus bas dans l'ordre du tour choisit d'abord (première manche : le
  dernier à avoir choisi son héros). Le nouvel ordre du tour suit les numéros des tactiques. Les tactiques
  non prises sont mises de côté pour la manche seulement ; toutes reviennent à la manche suivante du même
  moment (MKUE p. 4, 2.f et 3.d), contrairement au solo (spec 060, `TacticRemoval::AllTaken`).
- **Effets « avant votre tour » / « pendant le tour d'un autre joueur »** (MKUE p. 6, 1.a : *For game
  purposes both of these are the same*) : jouables seulement au début de son propre tour, comme aujourd'hui.
  Aucun effet ne se joue pendant le tour d'un autre.
- **Ordre des tours** (MKUE p. 4, 4.a) : chacun son tour, de haut en bas, puis on recommence. *Le bon moment*
  (tactique de Jour 6, `cartes/tactiques.md`) donne un second tour juste après, comme aujourd'hui (spec 060).
- **Fin de manche** (MKUE p. 4, 4.b ; p. 6, 3) : le joueur dont le deck est vide au début de son tour peut
  l'annoncer (doit, si sa main est vide aussi) ; chaque autre joueur joue alors un dernier tour, puis la
  manche finit. Celui qui n'a plus ni main ni deck après l'annonce d'un autre passe son tour (p. 6, 3.d).
  Aucun effet après son dernier tour de la manche (p. 4, 4.e).
- **Fin de partie** (MKUE p. 18, *Scenario End*) : quand un joueur révèle une cité, tous, lui compris, jouent
  un dernier tour, qui commence au joueur suivant dans l'ordre du tour ; si la manche finit pendant ces
  derniers tours, la partie finit aussitôt. Annonce de fin de manche et fin de partie en même temps : les
  derniers tours suivent celle qui est arrivée d'abord (p. 4, 4.d). Limite de manches atteinte : fin (p. 4, 5.a).
- **Cases occupées** (MKUE p. 7, 8.a à 8.e) : on traverse librement la case d'un autre joueur, on peut y
  entrer pour révéler une tuile puis repartir. Le portail accueille plusieurs figurines (8.d). Finir son
  déplacement sur la case d'un autre (hors portail) : aucune action ce tour, et retraite forcée en fin de
  tour (8.e, combat entre joueurs interdit ; Compendium, *Combat* S32 (c)). La case d'un autre joueur n'est
  donc pas une case sûre pour la retraite forcée (p. 11, 2 ; p. 7, 7.d). Entrer sur la case d'un autre
  par un pas qui provoque un ennemi errant est refusé (MKUE p. 12, 1, note ; Compendium S32 (a)).
- **Forteresse d'un autre joueur** (MKUE p. 8, 1.a ; carte de site *Keep*, *Other Player's Keeps*) : y entrer
  est un assaut, Réputation −1. Propriétaire absent : un jeton gris tiré au hasard la défend, fortifié ;
  victoire : moitié de la Gloire (arrondi au-dessus), et le Bouclier du vainqueur remplace celui du
  propriétaire (le bonus de limite de main change de mains). Propriétaire présent : y entrer arrête le
  déplacement et serait une attaque contre lui (p. 7, 8.a et 8.b), interdite ici ; proposé : entrée
  refusée tant que le propriétaire y est (Q3).
- **Partagé** (MKUE p. 3) : plateau, piles de tuiles, d'ennemis et de ruines, offres, pioches communes,
  Source et dés pris (rendus en fin de tour, comme aujourd'hui), plateau Jour/Nuit, compteurs de manche.
- **Score final** (MKUE p. 18, *Scoring* ; p. 15, *Standard Achievements Scoring*) : Hauts Faits **avec
  titres** à plusieurs (+3 au meilleur, +1 à chacun en cas d'égalité, sauf égalité à 0 ; La Victime :
  −3, −1 à égalité, sauf égalité à 0 Blessure). Le solo garde ses Hauts Faits sans titres (Compendium,
  *Final Scoring* S4). Vainqueur : la plus grande Gloire ; égalité : victoire partagée.

## Modèle

Termes du glossaire : ordre du tour, retraite forcée, forteresse possédée, offre de compétences communes,
Haut Fait. **Nouveau terme** à ajouter au glossaire avant validation : *Title* (Greatest Knowledge…) →
« Titre » (`AchievementTitle`), et *Winner* → « Vainqueur ».

Données nouvelles ou changées dans l'état, en mots :

- **Configuration** : les héros de tous les joueurs, dans l'ordre du choix (1 à 4, tous différents),
  dans une liste `GameConfig::heroes` qui remplace `hero` (Q1) ; le héros du joueur fantôme reste à part
  (`dummy_hero`) : ce n'est pas un joueur (Compendium, *Setup* S1). Joueur fantôme seulement à un joueur.
  Première migration de sauvegarde (spec #52) : `hero` devient `heroes: [hero]` dans `GameStarted`.
- **Ordre du tour** : la liste des joueurs dans l'ordre de la manche (remplace, à plusieurs, le
  `RoundOrder` joueur/fantôme de la spec 061, qui reste pour le solo) et l'indice du joueur dont c'est le
  tour. `pending_decision` rend ce joueur, et non plus toujours `PlayerId::SOLO`.
- **Annonce de fin de manche** : qui l'a faite ; chaque autre joueur garde « dernier tour joué ou non ».
- **Dernier tour de la partie** : `LastTurn` devient l'ensemble des joueurs qui n'ont pas encore joué leur
  dernier tour (vide = pas annoncé), au lieu de deux états pour un seul joueur.
- **Joueur sur la case d'un autre** : rien de nouveau dans l'état, cela se lit sur les figurines. Tant
  qu'elle y est, aucune action hors déplacement ; si elle y est encore en fin de tour, retraite forcée.
- **Score final** : par joueur, ses points par Haut Fait, son titre éventuel, sa Gloire finale ; et la
  liste des vainqueurs.

## Actions et événements

| Action | Validation (refusée si…) | Événements produits |
|---|---|---|
| (toute action) | le joueur n'est pas celui dont c'est le tour ou le choix de tactique (L3) | — |
| `ChooseTactic` | pas son tour de choisir dans l'ordre de la Gloire (L4) | `TacticChosen`, puis à la dernière : `RoundOrderSet { order }` |
| `Move` vers la case d'un autre joueur | pas provoqué, sinon refus (L6) ; forteresse du propriétaire présent (L7) | `HeroMoved` ; tant que la figurine y reste, les actions (interaction, aventure, défi) ne sont plus légales |
| `Move` dans la forteresse d'un autre, absent | — | `HeroMoved`, `ReputationChanged(−1)`, `KeepGarrisonDrawn` (jeton gris, fortifié), combat |
| `AnnounceEndOfRound` | inchangé (deck vide) | `EndOfRoundAnnounced { player }` |
| `EndTurn` | inchangé | `ForcedWithdrawal` si la figurine est sur la case d'un autre (spec 052), `TurnEnded`, puis `TurnStarted { player }` du suivant, ou `TurnForfeited`, `RoundEnded`, `GameEnded` |

| Événement | Effet de `apply` | Révèle une information ? | Point de non-retour ? |
|---|---|---|---|
| `RoundOrderSet { order }` | nouvel ordre du tour | non (public) | non (suit `TacticChosen`, déjà un point de non-retour) |
| `TurnStarted { player }` | change le joueur courant (existe ; reçoit le joueur) | non | oui (comme aujourd'hui) |
| `EndOfRoundAnnounced { player }` | note l'annonce et les derniers tours dus | non | oui |
| `TurnForfeited { player }` | tour passé (p. 6, 3.d) | non | oui |
| `KeepGarrisonDrawn { hex, token }` | jeton gris défenseur de la forteresse d'un autre | oui (jeton tiré) | oui |
| `KeepTaken { hex, from, to }` | Bouclier remplacé, bonus de limite de main transféré | non | non |
| `GameEnded` | porte, à plusieurs, le score de chaque joueur et les vainqueurs | non | oui |

Noms indicatifs : l'implémentation réutilise un événement existant quand il convient (par exemple
l'annonce de fin de manche du joueur, spec 061) et le signale dans la PR.

## Comportements attendus

Tests dans `crates/arcanum-core/tests/multijoueur.rs`, sauf mention. Exemples : Arythea, Tovak, Goldyx,
Norowas (`Hero::ALL`).

**Mise en place**
- **C1** — Configuration Arythea puis Tovak, Première reconnaissance : deux joueurs, chacun son deck de
  départ (16 cartes, ses deux cartes propres), 5 cartes en main, figurine sur le portail, ordre du tour
  Arythea puis Tovak, pas de joueur fantôme (`two_players_each_get_own_deck_and_hand`) — MKUE p. 3.
- **C2** — À 2, 3, 4 joueurs : 4, 5, 6 dés dans la Source, et 4, 5, 6 unités dans l'offre
  (`source_and_unit_offer_grow_with_players`) — MKUE p. 3 ; p. 4, 2.c.
- **C3** — À 2, 3, 4 joueurs : pioche de 8, 9, 11 tuiles de campagne (plus les 3 royaume), 3 manches
  (`first_reconnaissance_size_follows_player_count`) — MKUE p. 18. Le solo garde 8 tuiles et 4 manches
  (spec 063, test `premiere_reconnaissance` existant, inchangé).
- **C4** — Chaque joueur a une pile de 10 compétences de son héros, sans compétence interactive
  (`each_player_has_ten_skills_without_interactive`) — MKUE p. 3 ; p. 16 (Q2).

**Tactiques et ordre du tour**
- **C5** — Première manche, 3 joueurs (Gloire 0) : le dernier à avoir choisi son héros choisit sa tactique
  le premier, puis le deuxième, puis le premier (`first_round_last_hero_picks_tactic_first`) — MKUE p. 4, 3.a.
- **C6** — Manche suivante : la plus faible Gloire choisit d'abord ; égalité départagée par l'ordre du tour
  (le plus bas d'abord) (`lowest_fame_picks_tactic_first`) — MKUE p. 4, 3.a.
- **C7** — L'ordre du tour suit les numéros des tactiques prises (`round_order_follows_tactic_numbers`) — MKUE p. 4, 3.c.
- **C8** — Une tactique non prise à la manche 1 (Jour) est de nouveau proposée à la manche 3 (Jour)
  (`untaken_tactic_returns_next_day`) — MKUE p. 4, 2.f et 3.d.
- **C9** — Après le tour du premier, c'est au second ; après le dernier, au premier
  (`turns_follow_round_order_and_wrap`) — MKUE p. 4, 4.a.
- **C10** — *Le bon moment* (Jour 6) utilisée : le même joueur rejoue aussitôt, puis l'ordre reprend
  (`right_moment_gives_extra_turn_then_order_resumes`) — tactiques, Jour 6.

**Fin de manche et de partie**
- **C11** — A annonce la fin de manche (deck vide) : B et C jouent chacun un dernier tour, puis la manche
  finit sans que A rejoue (`end_of_round_gives_each_other_player_one_last_turn`) — MKUE p. 6, 3.
- **C12** — Après l'annonce de A, B sans main ni deck passe son tour (`player_without_cards_forfeits_after_announcement`) — MKUE p. 6, 3.d.
- **C13** — B révèle une cité : C, A puis B jouent un dernier tour, puis la partie finit
  (`city_reveal_gives_everyone_one_last_turn`) — MKUE p. 18, *Scenario End*.
- **C14** — B révèle une cité pendant les derniers tours d'une manche annoncée par A : la manche finit
  après le dernier de ces tours et la partie avec elle (`round_end_during_last_turns_ends_game`) — MKUE p. 18 ; p. 4, 4.d.
- **C15** — Fin de la 3e manche sans cité révélée : la partie finit (`three_rounds_end_multiplayer_game`) — MKUE p. 18 ; p. 4, 5.a.

**Plateau partagé**
- **C16** — A traverse la case de B et continue (`move_through_other_player`) — MKUE p. 7, 8.a.
- **C17** — A finit son déplacement sur la case de B : aucune action légale (interaction, aventure, défi),
  et la fin du tour le ramène par la retraite forcée sur la dernière case sûre de son trajet
  (`stopping_on_other_player_forces_withdrawal`) — MKUE p. 7, 8.e ; p. 11, 2 ; Compendium, *Combat* S32 (c).
- **C18** — Plusieurs figurines sur le portail, sans retraite forcée (`portal_holds_several_figures`) — MKUE p. 7, 8.d.
- **C19** — A entre dans la forteresse de B, absent : Réputation −1, un jeton gris tiré, fortifié ; victoire :
  moitié de la Gloire arrondie au-dessus, Bouclier de A à la place de celui de B, bonus de limite de main
  transféré (`assault_other_players_keep`) — MKUE p. 8, 1.a ; carte *Keep*.
- **C20** — Un dé pris par A revient dans la Source à la fin de son tour et B peut le prendre au sien
  (`source_die_returns_for_next_player`) — MKUE p. 4 ; comme aujourd'hui (spec 020).
- **C21** — A achète une action avancée de l'offre : B voit l'offre rechargée
  (`offers_are_shared`) — MKUE p. 3.
- **C22** — A gagne un niveau pair et laisse une compétence : elle est dans l'offre commune, et B peut la
  prendre à son niveau pair (avec l'action avancée la plus basse) (`common_skill_offer_shared`) — MKUE p. 11.

**Information cachée**
- **C23** — La vue de B ne contient ni la main ni l'ordre du deck de A ; elle contient, pour A : héros,
  figurine, Gloire, niveau, Réputation, unités, cristaux, compétences, tactique, nombre de cartes en main,
  dans le deck et dans la défausse (`view_hides_other_hands`, `view_shows_opponents`).
- **C24** — Les événements filtrés pour B masquent les cartes piochées par A (`filtered_events_hide_other_draws`).

**Score**
- **C25** — Fin de partie à 3 : Hauts Faits avec titres, +3 au seul meilleur, +1 à chacun des ex æquo, rien
  si l'égalité est à 0 ; La Victime −3 / −1 (`achievements_with_titles`) — MKUE p. 15.
- **C26** — Vainqueur : la plus grande Gloire après le décompte ; égalité : tous les ex æquo vainqueurs
  (`highest_fame_wins_ties_shared`) — MKUE p. 18, *Scoring*.
- **C27** — Le solo garde ses Hauts Faits sans titres (test existant de la spec 063, inchangé).

**Parcours**
- **C28** — `parcours_multijoueur.rs` : Première reconnaissance à 2 joueurs, graine fixe, jouée par
  l'explorateur des tests d'arène jusqu'à `GameEnded` : chaque joueur joue au moins un tour par manche,
  aucun tour hors de l'ordre du tour, un score et au moins un vainqueur à la fin.

**Persistance**
- **C29** — Une partie à 3 se sauvegarde et se recharge à l'identique (`arcanum-persistance/tests`).
- **C30** — Une sauvegarde solo d'avant cette spec (format 1) se recharge par la migration : un seul
  joueur, son héros, partie identique (témoins de format, spec #52).

### Départ et préconditions

Les cas C5 à C27 partent d'une **mise en place arrangée** (héros, graine) et, pour C11 à C14, C17, C19, C22,
d'un **état posé** (deck vidé, figurine déplacée, forteresse possédée, Gloire d'un niveau pair) : atteindre
ces moments par le hasard prendrait des dizaines de tours. Rien de ce qu'un cas vérifie n'est posé.
L'essai de faisabilité sur graines n'est pas possible avant le moteur à plusieurs : le parcours C28 n'a
qu'une précondition (la partie va au bout), vérifiée sur 20 graines au premier fil de code, qui fixe
la graine et le note dans la PR.

### Tests existants touchés

- `GameConfig { … }` : 142 écritures dans 69 fichiers, dont 129 `hero: Hero::X` à remplacer (Q1).
- `RoundOrder::` (`joueur_fantome.rs`, `parcours_j6.rs`, `screen/dummy.rs`…), `TacticOrder::` et
  `TacticRemoval::` (`scenario.rs`, `conquete_en_solitaire.rs`, `premiere_reconnaissance.rs`) : le solo reste
  identique, les tests aussi.
- `pending_decision` et `PlayerId::SOLO` (15 appels dans arcanum-core) : le solo rend toujours
  `PlayerId(0)`.
- `LastTurn` (spec 063) : ses tests vérifient le solo, qui doit rester vert.

## Cas limites et refus

- **L1** — Configuration refusée (`ConfigError`) : 0 ou plus de 4 héros, un héros pris deux fois, un joueur
  fantôme à plusieurs, Conquête en solitaire à plusieurs (`invalid_multiplayer_configs_refused`).
- **L2** — Bac à sable : à un joueur seulement, comme aujourd'hui (proposé ; Q4).
- **L3** — Une action d'un joueur hors de son tour est refusée (`action_out_of_turn_refused`).
- **L4** — Un choix de tactique hors de son rang est refusé (`tactic_out_of_order_refused`).
- **L5** — Après son dernier tour de la manche, un joueur n'a plus d'action (MKUE p. 4, 4.e).
- **L6** — Un pas vers la case d'un autre joueur qui provoque un ennemi errant est refusé
  (`provoking_move_onto_player_refused`) — MKUE p. 12, 1, note.
- **L7** — Entrer dans la forteresse d'un autre joueur présent est refusé (Q3).
- **L8** — Deux joueurs finissent sur le portail : pas de retraite forcée (C18).

## Information cachée

Champs de la vue (`PlayerView`) ajoutés :

- `PlayerView::opponents` : un résumé public par autre joueur, dans l'ordre du tour (C23) : héros, case,
  Gloire, niveau, Réputation, unités (et blessures), cristaux, compétences gagnées et leur état, tactique,
  nombres de cartes en main, dans le deck, dans la défausse, « dernier tour joué ».
- `PlayerView::round_order` : à plusieurs, la liste des joueurs (aujourd'hui joueur ou fantôme d'abord).
- `PlayerView::current_player` : le joueur dont c'est le tour ou le choix.
- `PlayerView::final_scores` : à la fin, le score de chaque joueur et les vainqueurs (C25, C26).

Les cartes de la main, l'ordre des decks et les cartes piochées des autres restent cachés (C24).

## Libellés (i18n)

Aucun : la spec est purement moteur. L'écran (#192) ajoutera les siens.

## Interface

Aucune. L'écran reste à un joueur : il ne lance que des parties solo (le formulaire ne propose pas
d'autres héros), et compile avec le nouveau moteur. Pas de partie préparée.

### Raccourcis clavier

Aucun.

## Hors périmètre

- Écran partagé, noms des joueurs, passage de la main : #192.
- Blitz et Full Conquest (cités, portail, figurine sur la carte de cité) : #193.
- Combat entre joueurs, jeton d'ordre du tour retourné (MKUE p. 6, 2 ; p. 12-13) : #194.
- Compétences interactives compétitives et effets des sorts compétitifs sur les autres joueurs : issue à
  ouvrir à la validation si Q2 est retenue.
- Jeu en équipe (MKUE p. 15, *Team Rules*), coopération (v0.5.0), IA (v0.6.0).

## Questions ouvertes

- **Q1 — Configuration.** Remplacer `hero` par une liste `heroes` (proposé), ou garder `hero` et ajouter
  `other_heroes` ? Lecteurs de `config.hero` hors tests : 6 (`engine/mod.rs` ×4, `apply/map.rs`,
  `new_game.rs`). Avec `heroes`, le compilateur les signale tous et chacun est revu pour N joueurs ; avec
  `other_heroes`, ils compilent encore et restent « joueur 0 seulement » sans alerte (deck, compétences,
  exclusion du héros du fantôme), et chaque boucle sur les joueurs doit recoller les deux champs. Coût de
  `heroes` : 129 écritures `hero: Hero::X` des tests, remplacées mécaniquement, et la première migration
  (la chaîne `MIGRATIONS` existe, vide : la spec #52 l'a préparée et testée sur faux format). Le solo
  reste lisible par une aide `GameConfig::solo(seed, scenario, hero)`. **Proposé : `heroes`.**
- **Q2 — Interactions entre joueurs.** Jouer la v0.4.0 sans compétences interactives ni sorts compétitifs
  (variantes *No Interactive Skills/Spells*, MKUE p. 16) et ouvrir une issue pour les ajouter plus tard ?
  Les ajouter demande de transcrire et coder 4 compétences et les effets « autres joueurs » de 4 sorts.
  **Proposé : sans, avec une issue réservée.**
- **Q3 — Forteresse d'un autre joueur présent.** Sans combat entre joueurs, le livret n'a pas de règle
  (8.e parle de finir son déplacement sur la case ; or entrer dans une forteresse l'arrête). Refuser
  l'entrée (proposé), ou l'autoriser avec retraite forcée et sans assaut ? Le compendium (*Combat* S32)
  ne tranche pas pour une forteresse.
- **Q4 — Bac à sable.** Le laisser à un joueur (proposé), ou l'ouvrir à 2-4 pour les essais ?
