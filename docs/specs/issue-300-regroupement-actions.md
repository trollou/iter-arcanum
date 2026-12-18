# #300 — Regroupement des actions équivalentes

- Statut : validée (Mathieu, 2026-12-18)
- Issue : #300 (Epic #199, milestone v0.6.0)
- Dépend de : spec #200 (trait `Player`, `RandomPlayer`, `DecisionLog`), #299 (arène et son rapport), 013 (exemplaires
  `CardId`), 016 et 034 (fin du tour, repos), 022 et 025 (paiements, dés mis sur une couleur), 044 (clairière), 052
  (Temporisation), 060 (tactiques)
- Livret : MKUE p. 5 (*Using mana*, 3 : les dés de la Source), p. 6 (5.a tour minimum, 7.a repos), p. 11
  (*End of the Turn*, 4.a clairière, 7.a défausse avant la pioche) ; Mana Draw et Mana Pull (`cartes/actions-de-base.md`)
- Crates touchées : arcanum-players (module `grouping`, mesures de l'arène)

## Objectif

Les joueurs automatiques de #201 (heuristique) et de #303 (ISMCTS) choisiront parmi des **choix regroupés** plutôt que
parmi toutes les actions légales : deux actions qui mènent au même état, aux numéros d'exemplaire et aux positions de dés
près, ne font qu'un choix, et la défausse de fin de tour est fixée par une règle simple au lieu d'être cherchée. Les
décisions les plus larges passent de 769 actions légales à 77 choix au plus dans l'essai ci-dessous. Le moteur ne change
pas : ses actions légales restent toutes offertes à l'humain, et le joueur automatique rend toujours l'indice d'une action
légale. L'arène mesure le gain.

## Règles

Le regroupement ne change aucune règle : il ne fait que réunir des actions légales que le moteur a déjà validées.

- **Exemplaires d'une carte** (spec 013) : deux `CardId` de même carte (Marche n° 1, Marche n° 2) sont
  interchangeables dans la main ; les jouer, les défausser ou payer avec mène au même état aux numéros près.
- **Dés de la Source** (MKUE p. 5, *Using mana* 3) : deux dés de même face sont interchangeables ; prendre l'un ou
  l'autre laisse la même Source, aux positions près (le dé rendu est relancé au hasard dans les deux cas).
- **Repos** (MKUE p. 6, 7.a) : repos standard, une carte non-Blessure et autant de Blessures qu'on veut ; repos
  prolongé, une Blessure. **Tour minimum** (MKUE p. 6, 5.a) : une carte jouée ou défaussée. **Défausse avant la
  pioche** (MKUE p. 11, 7.a) : autant de cartes non-Blessure qu'on veut. Le moteur réunit les trois dans `EndTurn`
  (`end_turn_allowed`, spec 034) et propose une action par combinaison de défausse : jusqu'à 127 pour une main de 7
  cartes. La règle de défausse (D3) en garde quelques-unes ; les autres restent légales pour l'humain.
- **Clairière magique** (MKUE p. 11, 4.a) : jeter une Blessure de la main ou de la défausse est permis, jamais
  obligatoire (spec 044) ; la règle la jette toujours (D3).
- **Points de soin** (MKUE p. 11, *Wounds and Healing* 1.c) : un point jette une Blessure de la main, le niveau d'une
  unité la soigne ; les points non dépensés disparaissent en entrant en combat et à la fin du tour. Les dépenser avant
  est donc toujours au moins aussi bon : la règle du soin (revue de Mathieu) écarte les actions qui les perdraient.
- **Mana Draw** et **Mana Pull** renforcées (`cartes/actions-de-base.md`) : un ou deux dés pris et mis sur une couleur
  de base, un jeton de chaque couleur. Ce qui compte pour le joueur, ce sont les couleurs ; quels dés sont pris change la
  Source qui reste. La règle des dés posés (D5) choisit les dés.

## Modèle

Termes du glossaire utilisés : action, action légale, vue joueur, siège, joueur automatique, arène, exemplaire, Source,
dé, repos standard, repos prolongé, clairière magique, Temporisation, Euphorie cristalline, Source de mana, Attraction de
mana. **Nouveaux termes** à ajouter au glossaire (ajoutés par cette PR, section joueurs automatiques) :

- *Choix regroupé* (`ActionGroup`) : un ensemble d'actions légales équivalentes pour un joueur automatique, joué par
  son représentant.
- *Regroupement des actions* (`group_actions`) : le calcul des choix regroupés d'une décision.
- *Règle de défausse* : la façon dont le regroupement fixe la défausse de fin de tour au lieu de la laisser chercher.

Données nouvelles, en mots :

- **Module** `arcanum_players::grouping`, fonction pure `group_actions(view: &PlayerView, legal: &[Action]) ->
  Vec<ActionGroup>`. Elle ne lit que la vue du joueur (sa main, les faces de la Source) et les actions légales : pas
  d'état caché, utilisable par tout joueur automatique. `ActionGroup` porte `representative` (l'indice, dans `legal`, de
  l'action jouée pour ce choix) et `members` (les indices de toutes les actions réunies, représentant compris, en ordre
  croissant). Les choix sont rangés dans l'ordre de leur représentant.
- **Clé canonique** (D1) : une action est réécrite en sa forme canonique, une `Action` : chaque `CardId` prend le numéro
  d'exemplaire 0 ; chaque dé de la Source, désigné par sa position (`ManaPayment::Die`, `PolarSource::Die`,
  `DieSetting::die`, le `die` de `CardPlay::Basic`, `SkillTarget::Die`, `StealDie`, `ManaSearch`), prend la plus petite
  position d'un dé de même face dans `view.source` ; les listes de cartes ou de dés dont l'ordre ne compte pas
  (`EndTurn::discard`, `RethinkDiscard`, `MidnightMeditation`, `ManaSearch::dice`, `set_dice`) sont triées. Deux actions
  de même forme canonique sont équivalentes (unités de l'offre : voir plus bas) ; le représentant est la première dans l'ordre des actions légales. La
  réécriture est écrite en Rust sur les types (D6), y compris dans les actions imbriquées (`OnDuelUnits`, la carte et
  son jeu de `BoostTarget` d'Effet maximum et de Concentration). Une variante d'action qu'elle ne connaît pas reste
  telle quelle : elle perd le regroupement, jamais l'exactitude.
- **Unités de l'offre** (revue de Mathieu) : deux exemplaires d'une même unité **dans l'offre d'unités** sont
  identiques (ni blessés ni épuisés, sans bannière) ; l'unité prise (`RecruitUnit::unit`, `TakeUnitReward::unit`) prend
  donc le numéro d'exemplaire 0 dans la forme canonique. Gain faible (l'essai n'a vu aucune décision réduite par là :
  offre de quelques unités, doublons rares), mais sûr et sans coût.
- **Ce qui n'est pas regroupé** : les exemplaires des unités du joueur (`UnitCard` activée, renvoyée, ciblée, soignée)
  et d'ennemis (`EnemyToken`), parce que deux unités possédées de même sorte peuvent différer (blessée, épuisée,
  bannière) et deux ennemis de même sorte aussi (case, site) ; l'essai ne mesure d'ailleurs aucun gain à les réunir. Les cases, options, sortes de paiement (dé, cristal, jeton) restent
  distinctes : un dé or et un dé bleu, ou un dé bleu et un cristal bleu, ne laissent pas les mêmes ressources.
- **Règle des dés posés** (D5) : les actions qui mettent des dés sur une couleur (`set_dice` de Source de mana et
  d'Attraction de mana renforcées, seules ou jouées par Concentration ou Pouvoir de concentration) sont réunies par
  **couleurs choisies** (multiensemble), quels que soient les dés pris. Le représentant est celle dont les dés sont, dans
  l'ordre : déjà de la couleur visée, puis inutilisables autrement ce tour (noir de jour, or de nuit, d'après
  `view.time_of_day` et le moment du combat), puis de la face la plus nombreuse dans la Source ; à égalité, la première
  légale.
- **Règle de défausse** (D3, D4) : parmi les `EndTurn`, le regroupement ne garde, pour chaque combinaison de
  Temporisation (gardée ou non) et de reprise d'Euphorie cristalline (sans, ou avec la carte que la règle choisit), que :
  1. la **fin ordinaire** : aucune défausse, ou, si le tour minimum l'exige, la carte non-Blessure la moins utile ;
  2. le **repos** : la carte non-Blessure la moins utile et toutes les Blessures de la main (repos standard), ou une
     Blessure (repos prolongé) ;
  
  chacune avec la Blessure de la clairière jetée si c'est permis, de la main d'abord, sinon de la défausse. Une
  candidate qui n'est pas légale est écartée ; deux candidates identiques n'en font qu'une. **Carte non-Blessure la
  moins utile** (D4) : une action de base, puis une action avancée, un sort, un artefact ; à égalité, la première dans
  l'ordre de la main. **Carte reprise** pour Euphorie cristalline : une Blessure de la main si la reprise le permet
  (renforcée), sinon la carte non-Blessure la moins utile. Les `EndTurn` écartées n'appartiennent à aucun choix.
- **Règle du soin** (revue de Mathieu, comme la Blessure de la clairière toujours jetée) : tant qu'une `SpendHealing`
  est légale, le regroupement écarte les actions qui feraient perdre les points de soin : les `EndTurn` et les actions
  qui lancent un combat (`Challenge`, `StartCombat`, `EnterAdventureSite`, `BurnMonastery`, `AttackPlayer`,
  `ProposeCooperativeAssault`). Le choix entre jeter une Blessure de la main et soigner une unité reste au joueur. Un
  déplacement qui provoque un combat (assaut d'un site fortifié) n'est pas écarté : le regroupement ne le distingue pas
  d'un autre déplacement. Les points qui ne peuvent plus rien soigner (aucune `SpendHealing` légale) n'écartent rien.
- **Autres actions dominées** (passe de contrôle demandée par Mathieu, D8) : le regroupement écarte aussi
  1. un jeu **de côté** d'une carte (`Sideways`, `SidewaysSkill`) quand une option de base légale de la même carte, sans
     mana ni carte défaussée, donne la même sorte d'effet, de même élément, d'une valeur au moins égale (Marche de côté,
     Mouvement 1, sous Marche de base, Mouvement 2 ; Rage de côté, Attaque 1 ou Parade 1, sous Rage de base) : même carte
     posée, plus d'effet, rien d'autre de changé (une carte de base reste reprenable, spec 025, L9) ;
  2. `DeclineUnitReward` quand une `TakeUnitReward` sans renvoi est légale : l'unité est gratuite et prend un jeton de
     commandement libre (MKUE p. 11, 5.d) ;
  3. `EndDuelDamage` quand une `AssignDuelDamage` est légale : les dégâts restants sont perdus (MKUE p. 12, 5.c), et
     les assigner ne coûte rien à l'attaquant.

  Passées en revue et **gardées** parce qu'aucune option ne domine toujours : paiement par jeton plutôt que par cristal
  (Cristallisation change un jeton en cristal), dé or plutôt que dé de couleur, conversions de Mouvement en Attaque et
  d'Influence en Parade (la phase compte), choix des tactiques, des récompenses, des cartes et compétences, ordre de
  Méditation sur le deck, Longue Nuit, Charisme et Loyauté sans faille. Déjà réglées par le moteur : la couleur d'un
  cristal de dé or exclut une couleur pleine (`ChooseCrystalColor`, spec 044), le renvoi d'une unité n'est proposé que
  sans jeton libre (spec 042).
- **Repli** : si aucune `EndTurn` légale ne correspond à la règle alors qu'il y en a, la première `EndTurn` légale est
  gardée, seule de son choix. Toute décision dont la liste légale n'est pas vide a donc au moins un choix, et une fin de
  tour reste toujours possible quand le moteur en offre une.
- **Joueur aléatoire** (D2) : il tire parmi les **représentants des choix regroupés** (règles comprises), et non plus
  parmi toutes les actions légales, en gardant son écart de la spec #200 (C4) : pas de fin de tour ni d'annonce de fin
  de manche tant qu'un autre choix existe. Il devient moins absurde, et les joueurs automatiques sont comparés sur les
  mêmes choix. Toutes les parties aléatoires changent, graines comprises.
- **Règles débrayables** (D9) : `group_actions(view, legal)` applique tout ; `group_actions_with(view, legal, &rules)`
  prend un `GroupingRules { end_turn_discard: bool, set_dice: bool }` (les deux vrais par défaut, `GroupingRules::ALL` ;
  `GroupingRules::EXACT` les coupe). Sans la règle de défausse, les `EndTurn` ne sont réunies que par leur forme
  canonique (défausses comme multiensembles) et aucune n'est écartée ; sans la règle des dés posés, les `set_dice` sont
  réunis par paires (face du dé, couleur) et non par couleurs seules. Les équivalences exactes (exemplaires, faces,
  listes triées) et les dominances sûres (soin, D8) ne se coupent pas : elles ne perdent rien. L'ISMCTS de #303 pourra
  ainsi juger lui-même la défausse et les dés, surtout en compétitif.
- **Arène** (D7) : le chronomètre `Timed` calcule aussi, hors du temps de réflexion, le nombre d'actions légales et de
  choix regroupés de chaque décision. Chaque siège d'une partie (`SeatResult`) gagne `legal_total`, `legal_max`,
  `choices_total`, `choices_max` ; les statistiques d'un siège (`SeatStats`) gagnent `mean_legal`, `max_legal`,
  `mean_choices`, `max_choices` ; le résumé affiche une ligne « choices per decision: legal 9.4 (max 769), grouped 5.6
  (max 77) » par siège.

### Départ et préconditions : essai de faisabilité

Essai jetable (non commité) du 2026-12-18, profil release : l'arène, sièges `random`, 5 parties par configuration
(Première reconnaissance seule, Conquête en solitaire, Conquête éclair à 2, Conquête totale à 4, Coopération totale à 3),
graines 1 à 5, soit **12 657 décisions**. Pour chacune : actions légales, puis choix après chaque étape du regroupement
(clé calculée sur la forme JSON de l'action, d'où des temps sans valeur pour la version typée ; la règle de défausse y est
approchée).

| Étape | Moyenne | p50 | p95 | p99 | Max | Décisions > 50 |
|---|---|---|---|---|---|---|
| Actions légales | 9,4 | 2 | 44 | 83 | 769 | 483 |
| A : exemplaires, dés par leur face, listes triées | 8,6 | 2 | 38 | 71 | 671 | 373 |
| A + règle des dés posés | 8,2 | 2 | 37 | 65 | 196 | 341 |
| A + dés posés + règle de défausse | **5,6** | 2 | **21** | **33** | **77** | **21** |

- Les pointes viennent de Concentration renforcée jouée avec Attraction de mana renforcée (Arythea : 650 façons de
  choisir les deux dés, leurs couleurs et le paiement), puis des `EndTurn` (jusqu'à 127). Exemplaires d'unités et
  d'ennemis : aucun gain mesuré.
- Les plus grandes décisions restantes (64 à 77 choix) mêlent des `PlayCard` (jusqu'à 75 : cartes × modes × paiements
  par sorte), Méditation nocturne (31 sous-ensembles de la main) et Appel du mana (15). Elles sont laissées telles
  quelles (Hors périmètre).
- Temps : la clé par JSON coûte environ 7 µs par action, 5 ms pour la décision de 769 actions ; c'est la raison de la
  réécriture typée (D6), qui vise moins de 1 ms pour cette décision en release (mesurée par l'arène dans la PR
  d'implémentation, pas par un test).

### Tests existants touchés

- `json_report_has_stable_keys` et `summary_lists_seats_and_anomalies` (`crates/arcanum-players/tests/arene.rs`) :
  complétés des nouvelles clés et de la nouvelle ligne du résumé, sans retirer d'assertion.
- `arena_is_reproducible_whatever_threads` : inchangé ; les nouvelles mesures sont déterministes et restent dans la
  comparaison (`without_timings` n'efface que les temps).
- Joueur aléatoire, sièges IA (`joueur_aleatoire.rs`, `crates/arcanum-ui/tests/sieges_ia.rs`, `arene.rs`) : leurs
  assertions portent sur des propriétés (partie finie, mêmes coups pour une graine, rejeu identique) et restent ; les
  parties jouées changent (D2). La série courte de l'arène (spec #299, C12) est revérifiée : aucune anomalie, moins de
  10 s sur la CI ; un bug du moteur révélé par les nouvelles parties devient une issue `Bug` (comme #315).
  Les joueurs aléatoires propres aux tests de `arcanum-persistance` ne sont pas touchés.

## Actions et événements

Aucune action ni aucun événement nouveaux ; le moteur et `legal_actions` ne changent pas.

## Comportements attendus

Tests dans `crates/arcanum-players/tests/regroupement.rs`, sauf mention. La vue de départ est celle d'une partie réelle
(Première reconnaissance, héros cité), dont le test remplace la main (`PlayerView::hand`) et la Source
(`PlayerView::source`) ; les actions légales sont écrites par le test (le regroupement ne vérifie pas la légalité) ou,
pour la fin du tour, prises de `legal_actions` sur un état arrangé. Cartes du deck de Tovak (`heroes.ron` : deck standard
avec Endurance givrée et Instinct) ou d'Arythea (Polyvalence, Attraction de mana).

**Clé canonique**

- **C1** — Exemplaires : main de Tovak avec Marche n° 1 et Marche n° 2 ; `PlayCard` Marche n° 1 de base, Marche n° 2 de
  base, Marche n° 1 de côté Mouvement, Marche n° 2 de côté Mouvement → 2 choix, de représentants 0 et 2, de membres
  `[0, 1]` et `[2, 3]` (`card_copies_are_grouped`).
- **C2** — Dés de même face : Source `[Bleu, Or, Bleu, Rouge]`, de jour ; Endurance (Stamina, bleue) renforcée payée par
  `Die(0)`, `Die(2)`, `Die(1)` (or), `Crystal`, `Token` → 4 choix : `Die(0)` et `Die(2)` ensemble, le dé or, le cristal,
  le jeton chacun seul (`same_face_dice_are_grouped`) — MKUE p. 5, *Using mana* 3.
- **C3** — Listes sans ordre : `EndTurn` avec `discard` `[Marche n° 1, Rage]` et `[Rage, Marche n° 2]` ont la même
  forme canonique ; `ManaSearch { dice: [0] }` et `{ dice: [2] }` sur la Source de C2 aussi ; `StealDie { die: 0 }` et
  `{ die: 2 }` aussi (`unordered_lists_and_dice_are_canonical`, test de la forme canonique, sans la règle de défausse).
- **C4** — Imbrication : Concentration renforcée avec Marche n° 1 et avec Marche n° 2 comme carte jouée (`BoostTarget`),
  même paiement → un choix (`nested_cards_are_grouped`).
- **C5b** — Unités de l'offre : offre avec deux exemplaires de Paysans (`UnitCard` 0 et 1) ; `RecruitUnit` de l'un et
  de l'autre, sans renvoi → un choix ; avec renvoi de deux unités possédées différentes → deux choix
  (`offer_unit_copies_are_grouped`).
- **C5** — Ce qui reste distinct : deux `ActivateUnit` de deux exemplaires de Paysans (`UnitCard` 0 et 1), deux
  `DeclareBlock` de deux jetons d'Orques maraudeurs (`EnemyToken` 0 et 1), deux `MoveHero` vers deux cases, deux options
  d'une même carte → autant de choix que d'actions (`distinct_actions_stay_apart`).
- **C6** — Invariants, sur toutes les décisions de la série courte de l'arène (C12 de la spec #299) : chaque indice est
  dans `legal` ; les choix sont disjoints, rangés par représentant, le représentant est le plus petit de ses membres
  (sauf la règle des dés posés) ; chaque action légale autre qu'une `EndTurn` est dans exactement un choix ; une liste
  légale non vide donne au moins un choix ; s'il y a une `EndTurn` légale et aucune `SpendHealing` légale, au moins un
  choix est une `EndTurn`
  (`grouping_invariants_hold_over_short_series`, dans `arene.rs`).
- **C7** — Déterminisme : le même appel deux fois donne les mêmes choix ; renuméroter les exemplaires de la main
  (Marche n° 2 à la place de n° 1) ne change pas le nombre de choix (`grouping_is_deterministic`).

**Règle des dés posés**

- **C8** — Source de mana renforcée (Tovak) : Source `[Rouge, Noir, Bleu, Bleu]`, de jour ; les `set_dice` sur chaque dé
  et chaque couleur, même paiement → 4 choix, un par couleur ; pour Bleu, le représentant prend un dé bleu ; pour Vert,
  le dé noir (inutilisable de jour) (`set_dice_grouped_by_color`) — carte Mana Draw.
- **C9** — Attraction de mana renforcée (Arythea), deux dés : choix réunis par paire de couleurs sans ordre, 10 paires
  au plus (4 couleurs, répétition permise) pour un même paiement ; la paire (Bleu, Bleu) prend les deux dés bleus de la
  Source de C8 (`two_dice_grouped_by_color_pair`) — carte Mana Pull.

**Règle de défausse** (actions prises de `legal_actions`)

- **C10** — Fin ordinaire : une carte jouée, main `[Marche, Rage, Endurance]`, ni Blessure ni clairière → une seule fin
  de tour gardée, sans défausse, au lieu des 8 légales (`ordinary_end_keeps_hand`) — MKUE p. 11, 7.a.
- **C11** — Repos standard : rien joué ni déplacement, main `[Marche, Rage, Blessure, Blessure]` → deux fins gardées :
  la fin du tour minimum `[Marche]` et le repos `[Marche, Blessure, Blessure]` (Marche, action de base, la première de la
  main) (`rest_discards_least_useful_and_all_wounds`) — MKUE p. 6, 5.a et 7.a.
- **C12** — Carte la moins utile : main `[Sort, Action avancée, Marche, Blessure]` (cartes réelles choisies au codage
  dans `spells.ron` et `advanced_actions.ron`), repos → la non-Blessure défaussée est Marche (`least_useful_order`).
- **C13** — Repos prolongé : rien joué, main de deux Blessures → une fin gardée, `[Blessure]` (`slow_recovery_kept`) —
  MKUE p. 6, 7.a.
- **C14** — Clairière (case de clairière magique du bac à sable, `docs/reference/bac-a-sable.md`) : avec une Blessure en
  main après la défausse, la fin gardée jette celle de la main ; sans Blessure en main mais une dans la défausse, celle de
  la défausse (`glade_always_throws_wound`) — MKUE p. 11, 4.a.
- **C15** — Temporisation jouée : chaque fin gardée l'est deux fois, Temporisation gardée ou non
  (`steady_tempo_both_kept`) — spec 052.
- **C16** — Euphorie cristalline jouée renforcée (Goldyx) : fins sans reprise, et fins avec reprise par une Blessure de
  la main ; jouée de base, reprise par la carte non-Blessure la moins utile (`crystal_joy_reclaims_least_useful`) —
  spec 025.

**Règle du soin**

- **C16b** — Hors combat, 1 point de soin (Tranquillité de base, Soin 1, carte `Tranquility`) et une Blessure en main :
  les `EndTurn` et un `Challenge` légaux sont écartés, la `SpendHealing { on: Wound }` est un choix ; une fois la
  Blessure jetée (plus de `SpendHealing` légale), les fins de tour reviennent (`unspent_healing_prunes_turn_end`) —
  MKUE p. 11, *Wounds and Healing* 1.c.
- **C16c** — Point de soin restant avec une unité blessée de niveau 2 et sans Blessure en main : aucune `SpendHealing`
  légale, rien n'est écarté (`useless_healing_prunes_nothing`).

**Autres actions dominées**

- **C16d** — Main de Tovak avec Marche et Rage, hors combat : les `PlayCard` de côté Mouvement de Marche sont écartées
  (Marche de base, Mouvement 2), celle de côté Influence de Marche reste ; en combat, phase de parade, Rage de côté
  Parade 1 est écartée (Rage de base, Parade 2) (`sideways_dominated_by_basic`) — `basic_actions.ron`.
- **C16e** — Récompense unité avec un jeton de commandement libre : `DeclineUnitReward` est écartée ; sans jeton libre
  (toute `TakeUnitReward` renvoie une unité), elle reste (`decline_unit_reward_dominated`) — MKUE p. 11, 5.d.
- **C16f** — Assignation des dégâts d'un combat entre joueurs, dégâts restants suffisants pour une cible :
  `EndDuelDamage` est écartée ; quand plus aucune cible n'est payable, elle reste seule (`end_duel_damage_dominated`) —
  MKUE p. 12, 5.c.

**Règles débrayables et joueur aléatoire**

- **C16g** — `GroupingRules::EXACT` : sur la main de C10, les 8 fins de tour légales restent, une par défausse ; sur la
  Source de C8, la Source de mana renforcée donne un choix par paire (face, couleur) et non 4 ; les exemplaires et les
  dés de même face restent réunis (C1, C2) (`rules_can_be_disabled`).
- **C16h** — Le joueur aléatoire ne rend que des représentants : sur la décision de C1, il ne rend jamais l'indice 1 ni
  3 ; sur la main de C10, il ne finit pas le tour tant qu'une `PlayCard` est proposée, et sa fin de tour est celle de
  la règle (`random_player_draws_among_groups`).

**Arène**

- **C17** — Mesures : sur une série de Conquête éclair à 2, chaque siège a `legal_total` ≥ `choices_total`,
  `legal_max` ≥ `choices_max`, et `mean_legal` = `legal_total` / `decisions` ; le résumé a la ligne « choices per
  decision » de chaque siège (`report_measures_choice_sizes`).
- **C18** — Le calcul se fait hors du temps de réflexion : un joueur de test qui ne prend aucun temps garde un temps de
  réflexion négligeable même sur la plus grande décision de la série (`grouping_is_not_thinking_time`).

## Cas limites et refus

- **L1** — Liste légale vide : aucun choix (le contrôle `NoLegalAction` de l'arène reste celui de la spec #299).
- **L2** — Une seule action légale : un choix, d'un membre.
- **L3** — Face de dé absente de la vue (position hors de `view.source`) : la position est gardée telle quelle, sans
  regroupement (pas de plantage).
- **L4b** — `SpendHealing` légale et rien d'autre que des actions écartées : il reste au moins la `SpendHealing`, donc
  au moins un choix.
- **L4** — Repli de la règle de défausse (`EndTurn` légales mais aucune candidate légale) : la première `EndTurn`
  légale est gardée (`end_turn_fallback`).
- **L5** — Fin de tour d'un défenseur de combat entre joueurs ou après retraite forcée : la règle lit la main de la vue
  (`PlayerView::after_withdrawal` quand elle existe, Blessures de la retraite comprises).

## Information cachée

Le regroupement ne lit que `PlayerView` (main, Source, moment de la journée, `after_withdrawal`) et les actions légales.
Aucun champ ajouté à la vue.

## Libellés (i18n)

Aucun. La ligne du résumé de l'arène est en anglais, écrite dans le code, comme le reste de l'outil (spec #299, D1).

## Interface

Aucune : rien ne change à l'écran ; l'humain garde toutes les actions légales.

### Raccourcis clavier

Aucun.

## Hors périmètre

- Le joueur heuristique qui choisit parmi les choix regroupés : #201.
- Un regroupement plus fort par l'état atteint (jouer l'action et comparer les états) : coûteux, à voir avec l'ISMCTS
  de #303 si les décisions restantes (64 à 77 choix) le justifient.
- Une règle pour Méditation nocturne, Faux départ et Appel du mana (jusqu'à 31 sous-ensembles, une fois par manche) :
  laissés à la recherche, ou à #201 s'il le faut.
- Les exemplaires des unités du joueur et des ennemis (voir Modèle).

## Découpage proposé

Effort Medium : un fil de code (module `grouping`, joueur aléatoire, mesures de l'arène, glossaire déjà fait, docs
`architecture.md`). Étape mécanique confiable à un modèle moins cher : la réécriture canonique variante par variante,
guidée par les tests C1 à C5b.

## Questions ouvertes

Aucune.

## Décisions (Mathieu, revue de la PR #317, 2026-12-18)

- **D1 — Forme de la couche** (Q1) : fonction pure `group_actions(view, legal) -> Vec<ActionGroup>` dans
  `arcanum_players::grouping`, appelée par chaque joueur automatique ; pas de `Player` enveloppe.
- **D2 — Joueur aléatoire** (Q2, Mathieu : « moins débile », IA comparées sur les choix qui leur sont proposés) : il
  tire parmi les choix regroupés (C16h) ; toutes les parties aléatoires changent.
- **D3 — Règle de défausse** (Q3) : comme proposée (Modèle), débrayable (D9).
- **D4 — Carte la moins utile** (Q4) : action de base, action avancée, sort, artefact ; Blessure d'abord pour la reprise
  d'Euphorie cristalline renforcée.
- **D5 — Dés posés** (Q5) : comme proposée, débrayable (D9) : en compétitif, elle peut mener à des choix moins bons ;
  l'ISMCTS de #303 pourra la remplacer par son propre jugement.
- **D6 — Réécriture typée** (Q6) : en Rust sur les types, pas sur la forme sérialisée.
- **D7 — Mesures dans l'arène** (Q7) : toujours calculées, hors du temps de réflexion.
- **D8 — Actions dominées** (Q8, revue) : unités de l'offre réunies, règle du soin, jeu de côté sous l'option de base,
  refus d'une unité gratuite, fin de l'assignation d'un duel avec des dégâts assignables ; l'ordre des coups est laissé à
  #303.
- **D9 — Débrayage** (revue) : `GroupingRules` coupe la règle de défausse et celle des dés posés (C16g).

## Notes d'implémentation (fil de code, 2026-12-18)

- `Action` dérive `Hash` (seul changement d'`arcanum-core`, sans effet sur le moteur) : la forme canonique sert de
  clé d'une table, au lieu de comparaisons deux à deux.
- C1 et C16h jouent Marche de côté pour l'**Influence** : de côté Mouvement, la règle D8 l'écarte sous Marche de base
  (C16d), ce qui contredisait C1 telle qu'écrite avant D8.
- C6 : « chaque action légale autre qu'une `EndTurn` est dans exactement un choix » devient « … autre qu'une action
  que la règle du soin ou D8 peut écarter », pour la même raison.
- C14 : « la fin gardée jette la Blessure » se lit « si une fin légale de même défausse le permet » (le repos qui
  défausse la seule Blessure de la main ne peut plus rien jeter).
- Mesures (profil release, arène `--scenario all --level random --games 5 --seed 1`, 35 779 décisions) : la plus grande
  décision (1 045 actions légales) est regroupée en 253 µs ; aucune anomalie ; choix regroupés au plus 94. En debug, la
  série courte passe de 2,5 s à 4-5 s : le regroupement n'y coûte que 60 ms, le reste vient des parties jouées, plus
  longues (la règle de défausse garde la main, le deck s'épuise moins vite : Conquête éclair à 3, 1 771 décisions).
