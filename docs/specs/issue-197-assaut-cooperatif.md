# #197 — Assaut coopératif de cité

- Statut : validée (Mathieu, 2026-12-12)
- Issue : #197 (Epic #196, milestone v0.5.0)
- Dépend de : spec #198 (Coopération totale et éclair : `Scenario::team`, fantôme à plusieurs, derniers tours sans
  le fantôme ; **branche partie de `feature/198-scenarios-cooperatifs`**, pas encore fusionnée), #194 (jeton d'ordre
  du tour retourné, tour joué d'avance par la défense complète), #193 (cités à plusieurs : Boucliers, Seigneur,
  cité conquise partagée), 062 (cités), 043 (assaut d'un site fortifié), 031 et 033 (combat, ennemis errants
  provoqués et défiés), #192 (écran partagé, bandeau de passage)
- Livret : MKUE p. 13, *Cooperative City Assault* (1 à 8) ; p. 10, *City Assaults* ; p. 6, 2 (jeton retourné)
- Compendium : *Cities* S1, S9 à S18 ; *Tactic Cards* S1, *The Right Moment* S2 ; *Time Bending* S11 ; *Combat*
  S14 ; *Skill Tokens* S4
- Crates touchées : arcanum-core, arcanum-persistance (empreinte du format), arcanum-i18n (libellés), arcanum-ui
- Implémentation en **deux fils** (Effort High, CLAUDE.md, grosse spec) : **fil 1** moteur et persistance (C1 à
  C30, L1 à L12) ; **fil 2** libellés, écran (C31 à C38), parties préparées, vérification à l'œil et docs.

## Objectif

En Coopération totale ou éclair, un joueur voisin d'une cité peut inviter les héros voisins à l'attaquer avec lui :
il propose combien d'ennemis chacun affrontera, chaque invité accepte ou refuse, puis chacun livre son propre combat
contre sa part des défenseurs, tirée au hasard. Les invités jouent ainsi leur prochain tour d'avance. La cité tombe si
tous ses défenseurs sont vaincus.

## Règles

**Quand** (MKUE p. 13, 1 et 2)

- **Scénarios** (p. 13, 1) : Coopération totale et éclair seulement (`Scenario::team`). La variante « en compétitif,
  si les joueurs sont d'accord » est hors périmètre (D1).
- **Conditions de l'initiateur** (p. 13, 2.a à 2.c ; Compendium, *Cities* S9) : la fin de la manche n'est pas
  annoncée (par un joueur ou le fantôme), les derniers tours de la partie ne sont pas lancés (`LastTurn`), il n'a pas
  encore fait l'action de son tour (`turn_action_taken` faux : il peut s'être déplacé), sa figurine est voisine d'une
  cité non conquise qui a encore des défenseurs, et aucun autre joueur n'est sur sa case. Il n'a pas besoin de carte
  autre qu'une Blessure en main (le livret ne le demande qu'aux invités).
  La note de 2.c (proposer de loin grâce à Attaque souterraine) : [spec #273](issue-273-assaut-cooperatif-de-loin.md).
- **Héros invitables** (p. 13, 2.d ; *Cities* S10) : voisin de la cité, jeton d'ordre du tour face visible, au moins
  une carte autre qu'une Blessure en main. Peu importe qu'il ait déjà joué ce tour-ci de l'ordre du tour (*Cities*
  S16 : A, qui a joué, accepte). Il faut au moins un héros invitable.

**Proposition** (p. 13, 3 et 4)

- **Invitation et répartition** (3.a, 3.b ; *Cities* S11) : l'initiateur choisit des invités parmi les héros
  invitables et le **nombre** d'ennemis de chaque participant (lui compris), au moins un chacun, pour un total égal au
  nombre de défenseurs restants de la cité. Il y a donc au plus autant de participants que de défenseurs.
- **Réponses** (3.c) : chaque invité accepte ou refuse, à son tour, dans l'ordre du tour à partir de l'initiateur
  (comme *Cities* S15) ; chacun voit sa main au moment de répondre (bandeau de passage, spec #192). Au premier refus,
  rien ne se passe : l'initiateur reprend son tour comme s'il n'avait rien proposé, et peut proposer de nouveau, autant
  de fois qu'il veut (3.c). La proposition est publique ; elle n'engage l'initiateur à rien tant que tous n'ont pas
  accepté.
- **Accord** (4 ; p. 6, 2) : chaque invité retourne son jeton d'ordre du tour (`RoundOrderTokenFlipped`, spec #194) :
  il passera son prochain tour. L'assaut coopératif est l'action du tour de chacun (2.b ; *Cities* S9).

**Répartition des ennemis** (p. 13, 5 ; *Cities* S11)

- Les défenseurs restants sont tirés au hasard selon les nombres convenus (générateur à graine), dès l'accord, avant
  tout déplacement. Les défenseurs d'une cité sont déjà face visible (retournés à côté même de nuit, spec 062) : le
  tirage est public.

**Assauts, l'un après l'autre** (p. 13, 6 ; *Cities* S12 à S18)

- **Ordre** (6 ; *Cities* S15, S16) : l'initiateur d'abord, puis les invités dans l'ordre du tour à partir de lui
  (le fantôme ne participe jamais). Chacun livre tout son combat avant le suivant (6.a).
- **Avant d'entrer** (6.b ; *Cities* S18) : un invité a les effets du début du tour (jeton de la clairière, jetons de
  Puits de mana : comme la défense complète, spec #194 C7) et peut jouer ses effets spéciaux et de soin ; chacun a un
  dé de la Source, que l'initiateur a peut-être déjà pris (*Cities* S13), et le garde jusqu'à sa fin de tour, donc
  jusqu'après l'assaut (6.b) ; ses compétences et tactiques comme à son tour (*Tactic Cards* S1, *Skill Tokens* S4).
- **Entrer dans la cité** (6.c ; *Cities* S9, S10) : la seule action est d'y entrer, en payant son coût (2 points de
  déplacement, MKUE p. 7, 3.a, note ; `move_cost`) avec les cartes de son choix ; aucun autre pas, aucune exploration,
  aucune autre action, ni avant ni après. Entrer est l'assaut habituel (`AssaultStarted`, Réputation −1, spec 043 ;
  p. 13, 6.d).
- **Ennemis errants** (6.c ; *Cities* S12 ; *Combat* S14) : ceux que son entrée provoque rejoignent **sa** part ; il
  peut défier ceux qui sont voisins de la cité (`Challenge`, comme aujourd'hui). Un ennemi errant déjà provoqué ou
  défié par un participant précédent de cet assaut n'est plus provoqué ni défiable par les suivants, même s'il a
  survécu (*Cities* S12 : *each … engages only one Mage Knight*).
- **Combat** (6.d) : l'assaut habituel (spec 062 : bonus des défenseurs, fortifications, Boucliers des défenseurs
  vaincus), contre **sa part seulement** ; les autres défenseurs n'existent pas pour lui. Les effets sur « tous les
  ennemis » ne touchent que sa part (6.d ; Compendium, *Spell Cards* S3 : on ne compte que ses ennemis) ; un effet qui
  dure le combat (Démolition) ne passe pas aux suivants (*Spell Cards* S5).
- **Fin de son combat** : ses Boucliers sont posés (`CityShieldPlaced`, un par défenseur vaincu, dans l'ordre des
  victoires, spec 062), sa Gloire comptée ; il reste dans la cité, sans soin ni effet spécial, jusqu'à la fin des
  assauts. Puis le participant suivant.

**Issue et fins de tour** (p. 13, 7 et 8 ; *Cities* S1, S3, S16)

- **Conquête** (7 ; *Cities* S3) : après le dernier combat, la cité est conquise si tous ses défenseurs sont vaincus,
  ennemis errants vaincus ou non. Le Seigneur est celui qui a le plus de Boucliers, le premier posé à égalité (spec
  #193, test `city_leader_tie_goes_to_first_shield`). Tous les participants restent dans la cité conquise, qui peut
  accueillir plusieurs héros (spec #193, test `conquered_city_hosts_several_heroes`).
- **Échec** (7.a ; *Cities* S1) : sinon, chaque participant revient sur la case d'où il est entré (`HeroWithdrew`,
  dans l'ordre des assauts) ; les défenseurs vaincus ne reviennent pas, leurs Boucliers restent.
- **Fins de tour** (8 ; *Cities* S16) : puis chaque participant, dans l'ordre des assauts, joue ses effets de soin et
  spéciaux et fait toute sa fin de tour (retraite forcée, dés rendus, mine, clairière, récompenses, niveaux, pioche :
  MKUE p. 11), comme la défense complète (spec #194). Après le dernier, le tour suivant est celui du joueur (ou du
  fantôme) qui suit **l'initiateur** dans l'ordre du tour.
- **Tours passés** (p. 6, 2 ; spec #194 C31) : au tour suivant de chaque invité, son jeton se remet face visible et
  ce tour est passé. La fin de la manche remet tous les jetons face visible (spec #194) : un invité dont le tour
  passé n'est pas venu avant la fin de la manche ne perd rien.
- **Dernière cité** (MKUE p. 20, *Scenario End* ; *Cities* S17) : si l'assaut conquiert la dernière cité,
  l'initiateur est le conquérant (`LastTurnAnnounced`, spec #198 C22) ; les invités ont joué leur dernier tour
  d'avance : leur tour des derniers tours est passé (jeton retourné).

**Tours en plus pendant l'assaut** (D3)

- **Au bon moment** (*The Right Moment*, tactique de Jour 6 : « Une fois ce Jour, pendant votre tour, vous pouvez
  annoncer que vous jouerez un autre tour juste après celui-ci ») et **Distorsion temporelle** (*Time Bending*, sort
  bleu renforcé : « à la fin de votre tour, reprenez en main les autres cartes jouées ce tour, sans piocher, et jouez
  aussitôt un autre tour ») : on suit le compendium (*The Right Moment* S2, *Time Bending* S11) :
  - jouées par l'initiateur : son tour en plus commence après la fin de tour du dernier participant ;
  - jouées par un invité : son jeton d'ordre du tour se remet aussitôt face visible (Au bon moment) ou après sa fin
    de tour (Distorsion temporelle, qui garde ses cartes reprises en main) ; il jouera donc normalement son prochain
    tour.

## Modèle

Termes du glossaire : Assaut, Cité, Défenseur (d'un site), Bouclier, Seigneur de la cité, Ennemi errant (provoqué,
défié), Jeton d'ordre du tour retourné, Équipe, allié. **Termes nouveaux**, ajoutés au glossaire par cette PR :

| Livret EN | Français | Code |
|---|---|---|
| Cooperative City Assault | Assaut coopératif (de cité) | `CooperativeAssault` |
| (the player who) initiates | Initiateur | `CooperativeAssault::initiator` |
| invite ; suitable Hero | Inviter ; héros invitable | `CooperativeAssaultOffer::partners` |
| proposal ; distribute the quantity of enemies | Proposition ; répartition (nombre d'ennemis de chacun) | `Action::ProposeCooperativeAssault { shares }` |
| (a player's) portion of enemies | Part (des ennemis) | `CooperativeAssault::shares` (`CooperativeShare`) |

Données nouvelles dans l'état, en mots :

- **Assaut coopératif** (`GameState::cooperative_assault`, vide hors assaut) : cité, initiateur, participants dans
  l'ordre des assauts avec leur nombre d'ennemis, réponses reçues, puis, après l'accord, la part de chacun (ses
  jetons), le participant en cours, les ennemis errants déjà engagés par un participant, l'étape (proposition, assauts,
  fins de tour) et les participants dont la fin de tour reste à faire. Vidé après la fin de tour du dernier.
- **Refus** : le dernier refus (qui a refusé), montré à l'initiateur jusqu'à sa prochaine action.
- **Cause du jeton retourné** : défense complète (spec #194) ou assaut coopératif, pour l'encart de l'ordre du tour
  (C35).
- Champs nouveaux en `#[serde(default)]` : une sauvegarde d'avant se recharge sans migration ; l'empreinte du format
  est régénérée (spec #52, C12).

## Actions et événements

| Action | Validation (refusée si…) | Événements produits |
|---|---|---|
| `ProposeCooperativeAssault { city, shares }` (nouvelle ; `shares` : (joueur, nombre), l'initiateur en premier) | pas en coopération ; conditions de l'initiateur (L1 à L4) ; invité non invitable (L5) ; nombre nul, total différent des défenseurs restants, joueur en double (L6) | `CooperativeAssaultProposed { initiator, city, shares }` |
| `AnswerCooperativeAssault { accept }` (nouvelle) | pas l'invité qui doit répondre | `CooperativeAssaultAnswered { player, accept }` ; refus : la proposition tombe ; dernier accord : `RoundOrderTokenFlipped` de chaque invité, `CooperativeAssaultStarted { shares }` (le tirage : jetons de chacun) |
| `MoveHero` / `FollowRoute` vers la cité (existent) | participant en cours : autre case que la cité (L7) | `HeroMoved`, `AssaultStarted`, `ReputationChanged(−1)`, ennemis errants provoqués, comme aujourd'hui |
| `StartCombat` (existe) | — | `CombatStarted` avec **sa part** et ses ennemis errants seulement |
| `EndCombat` (existe) | — | `CityShieldPlaced` de ses victoires ; participant suivant : `CooperativeAssaultTurn { player }` puis ses jetons du début du tour ; après le dernier : `CityConquered` ou un `HeroWithdrew` par participant, puis `CooperativeAssaultCombatsEnded` |
| `GiveUpCooperativeAssault` (nouvelle, D2) | pas le participant en cours ; déjà entré dans la cité | `CooperativeAssaultGivenUp { player }`, puis comme la fin de son combat (sans Bouclier) |
| `EndTurn` (existe) | assauts pas finis ; pas le participant dont c'est la fin de tour | sa fin de tour ; après le dernier participant, `TurnStarted` du suivant de l'initiateur (ou tour du fantôme) |

| Événement | Effet de `apply` | Révèle une information ? | Point de non-retour ? |
|---|---|---|---|
| `CooperativeAssaultProposed` | proposition en attente, la décision passe au premier invité | non (publique) | oui (un autre joueur réagit) |
| `CooperativeAssaultAnswered` | réponse notée ; refus : proposition effacée, refus noté pour l'initiateur | non | oui |
| `CooperativeAssaultStarted { shares }` | parts tirées, assaut ouvert, action du tour de chacun | non (défenseurs face visible) | oui (hasard) |
| `CooperativeAssaultTurn { player }` | participant suivant | non | oui (un autre joueur joue) |
| `CooperativeAssaultGivenUp { player }` | sa part reste invaincue | non | non |
| `CooperativeAssaultCombatsEnded` | étape des fins de tour | non | oui |

Noms indicatifs : l'implémentation réutilise un événement existant quand il convient (`RoundOrderTokenFlipped`,
`HeroWithdrew`, `CityConquered`, `CityShieldPlaced`) et le signale dans la PR. Les événements nouveaux s'ajoutent à
l'énumération : changement compatible, empreinte du format régénérée (spec #52, C12).

## Comportements attendus

Tests moteur dans `crates/arcanum-core/tests/assaut_cooperatif.rs` (nouveau), à **état posé** comme `cooperation.rs`
et `conquetes.rs` (spec #198, #193) : deux héros voisins d'une même cité ne se réunissent pas à point nommé sur une
graine. Pas de parcours de bout en bout nouveau (ADR 0006), donc pas d'essai de faisabilité sur des graines.

**Départ et préconditions** (état posé). Coopération totale, tactiques choisies, comme `cooperation.rs` : à 2, Léa
(Arythea) puis Sam (Tovak) ; à 3, l'ordre de C8 de la spec #198 : Léa (Lève-tôt, 1), Max (Goldyx, Faux départ, 2),
fantôme Norowas (Planification, 4), Sam (Départ flamboyant, 5). Une **cité bleue de niveau 5** posée par
`TileRevealed` et `CityPlaced` comme `city_game` (`conquetes.rs`), ses défenseurs du dessus des piles Violet,
Violet, White (`content/cities.ron`, bleue niveau 5), face visible ; les figurines posées par `HeroMoved` sur des
cases voisines de la cité, distinctes. « Vaincre sa part » s'écrit comme `assault_all` : `EnemiesDefeated` posé en
phase d'attaque, puis `EndCombat` joué.

**Proposer** (MKUE p. 13, 2 et 3)

- **C1** — À 2, Léa voisine de la cité, Sam aussi : les actions légales de Léa comprennent
  `ProposeCooperativeAssault` avec les parts (Léa 2, Sam 1) et (Léa 1, Sam 2), et aucune autre répartition
  (`initiator_may_propose_every_split`) — p. 13, 2 et 3.b.
- **C2** — À 3, Max voisin, Léa et Sam voisins : propositions avec Léa seule, Sam seul ou les deux (1, 1, 1) ; la vue
  de Max porte l'offre (`PlayerView::cooperative_assault_offer` : cité, 3 défenseurs, partenaires Léa et Sam)
  (`suitable_heroes_and_offer_in_view`) — p. 13, 2.d, 3.a.
- **C3** — Léa s'est déplacée ce tour (une carte de côté pour le déplacement) : elle peut encore proposer
  (`moving_first_still_allows_a_proposal`) — p. 13, 2.b.
- **C4** — Sam n'a que des Blessures en main : il n'est pas invitable ; à 2, Léa n'a aucune proposition
  (`hero_without_non_wound_card_is_not_suitable`) — p. 13, 2.d.
- **C5** — Sam a le jeton retourné (défense complète, spec #194, ou assaut précédent) : pas invitable
  (`flipped_hero_is_not_suitable`) — p. 13, 2.d.
- **C6** — Sam a déjà joué son tour de ce passage de l'ordre du tour : il reste invitable
  (`hero_who_already_played_is_suitable`) — *Cities* S16.

**Répondre**

- **C7** — Max propose (Max 1, Sam 1, Léa 1) : la décision passe à Sam (le suivant de Max dans l'ordre du tour,
  fantôme sauté), puis à Léa (`invitees_answer_in_turn_order_from_initiator`) — *Cities* S15.
- **C8** — Sam refuse : `CooperativeAssaultAnswered { accept: false }`, Léa n'est pas consultée, la décision revient à
  Max, qui peut se déplacer, combattre ou proposer de nouveau ; la vue de Max dit que Sam a refusé ; aucun jeton
  retourné (`refusal_gives_turn_back_to_initiator`) — p. 13, 3.c.
- **C9** — Tous acceptent : `RoundOrderTokenFlipped` de Sam et de Léa (pas de Max), puis
  `CooperativeAssaultStarted` : chacun a autant de jetons que convenu, tous différents, tous des défenseurs de la cité
  (`agreement_flips_invitees_and_draws_shares`) — p. 13, 4 et 5.
- **C10** — Même graine, même proposition : même tirage ; une autre graine peut en donner un autre
  (`shares_are_drawn_with_the_seeded_rng`) — p. 13, 5 ; CLAUDE.md (hasard à graine).

**Assauts** (p. 13, 6)

- **C11** — À 2, après l'accord : la décision est à Léa ; ses seuls déplacements légaux mènent dans la cité ; ni
  exploration, ni interaction, ni « Finir le tour » (`initiator_must_enter_the_city`) — p. 13, 6.c ; *Cities* S9.
- **C12** — Léa entre : `AssaultStarted`, Réputation −1 ; `StartCombat` : `CombatStarted` avec ses 2 jetons
  seulement (`each_participant_fights_only_her_share`) — p. 13, 6.d.
- **C13** — Léa vainc ses 2 défenseurs et finit le combat : 2 `CityShieldPlaced` de Léa, pas de `CityConquered`
  encore ; `CooperativeAssaultTurn { player: Sam }` ; la décision est à Sam, qui joue des cartes pour entrer
  (`next_participant_after_combat`) — p. 13, 6.a.
- **C14** — Sam, invité, a un dé de la Source et ses compétences ; Léa a pris un dé : il n'est pas rendu avant la fin
  de tour de Léa, Sam ne peut pas le prendre (`invitee_takes_a_die_initiators_die_stays_out`) — p. 13, 6.b ; *Cities*
  S13.
- **C15** — Sam, avant d'entrer, joue Tranquillité (*Tranquility*, `basic_actions.ron` : Soin 1 ou pioche 1 carte ;
  carte de soin de son deck de départ) pour soigner une Blessure : permis ; il ne peut ni explorer ni interagir
  (`invitee_may_heal_before_entering`) — *Cities* S18.
- **C16** — Un ennemi errant (Orques maraudeurs, `enemies.ron` Prowlers : armure 3, attaque 4) voisin de la case de
  Sam et de la cité : l'entrée de Sam le provoque, il rejoint le combat de Sam
  (`provoked_rampaging_enemy_joins_that_share`) — p. 13, 6.c.
- **C17** — Même ennemi errant, déjà provoqué par Léa (entrée plus tôt) et survivant : l'entrée de Sam ne le provoque
  pas et Sam ne peut pas le défier (`rampaging_enemy_engages_only_one_participant`) — *Cities* S12.
- **C18** — Sam (état posé : le sort Secousse en main, un cristal vert) lance dans son combat Secousse (*Tremor*,
  `spells.ron`, option « Armure −2 de tous les ennemis, minimum 1 ») : l'Armure de son seul défenseur baisse ; celles
  des défenseurs de Léa, vaincus ou non, ne changent pas (`all_enemies_effects_touch_only_own_share`) — p. 13, 6.d.

**Issue et fins de tour** (p. 13, 7 et 8)

- **C19** — Les deux parts vaincues : après le combat de Sam, `CityConquered` (Seigneur Léa : 2 Boucliers contre 1),
  Léa et Sam restent dans la cité, `CooperativeAssaultCombatsEnded` ; la décision est à Léa pour ses soins et sa fin
  de tour (`all_shares_defeated_conquers_the_city`) — p. 13, 7 ; spec #193.
- **C20** — Égalité de Boucliers (à 3 : 1, 1, 1) : Seigneur l'initiateur, premier Bouclier posé
  (`cooperative_leader_tie_goes_to_first_shield`) — spec #193.
- **C21** — Sam laisse un défenseur invaincu : pas de conquête ; Léa puis Sam reviennent sur leur case d'entrée
  (`HeroWithdrew`) ; les Boucliers de Léa restent, ses défenseurs vaincus ne reviennent pas
  (`failed_cooperative_assault_withdraws_everyone`) — p. 13, 7.a ; *Cities* S1.
- **C22** — Un ennemi errant provoqué survit, toute la cité vaincue : la cité est conquise, l'ennemi errant reste sur sa
  case (`city_falls_even_if_a_rampaging_enemy_survives`) — p. 13, 7 ; *Cities* S3.
- **C23** — Fins de tour à 3 (C7, tous d'accord) : Max, puis Sam, puis Léa font leur fin de tour (`TurnEnded` dans cet
  ordre) ; puis le fantôme joue (le suivant de Max), puis le tour de Sam : `RoundOrderTokenFlippedBack`, tour passé ;
  puis Léa : tour passé ; puis Max joue normalement (`turn_order_after_cooperative_assault`) — *Cities* S16.
- **C24** — À 2 : Léa, initiatrice, fait sa fin de tour, puis Sam ; le tour suivant est celui de Sam, passé
  (`RoundOrderTokenFlippedBack`), puis Léa (`two_player_assault_turn_order`) — p. 13, 8 ; p. 6, 2.
- **C25** — Un invité gagne un niveau dans son combat : il le prend à sa fin de tour, avec ses choix (compétence,
  action avancée) avant la fin de tour du participant suivant (`invitee_levels_up_at_own_turn_end`) — MKUE p. 11.
- **C26** — La manche finit avant le tour passé de Léa : à la manche suivante, son jeton est face visible et elle
  choisit sa tactique et joue normalement (`round_end_resets_assault_tokens`) — spec #194.

**Fin de partie** (MKUE p. 20 ; *Cities* S17)

- **C27** — Coopération totale à 3, dernière cité conquise par l'assaut de Max avec Sam et Léa : derniers tours sans
  le fantôme, à partir du suivant de Max ; ceux de Sam et Léa sont passés (jeton retourné) ; Max joue le dernier, la
  partie finit (`last_city_by_cooperative_assault`) — *Cities* S17 ; spec #198 C22.

**Tours en plus** (D3)

- **C28** — Léa (initiatrice) a annoncé Au bon moment pendant son tour d'assaut : après la fin de tour de Sam, Léa
  joue son tour en plus, puis le tour passé de Sam (`initiator_right_moment_after_all_turn_ends`) — *The Right
  Moment* S2. Même ordre si Léa a lancé Distorsion temporelle
  (`initiator_time_bending_after_all_turn_ends`) — *Time Bending* S11.
- **C29** — Sam (invité) a Au bon moment et l'annonce pendant son assaut : son jeton se remet face visible aussitôt ;
  à son prochain tour, il joue normalement (`invitee_right_moment_flips_token_back`) — *The Right Moment* S2. S'il a
  lancé Distorsion temporelle, son jeton se remet face visible après sa fin de tour, sans pioche ni tour en plus
  (`invitee_time_bending_flips_token_back`) — *Time Bending* S11.

**Vue, sauvegarde**

- **C30** — Pendant l'assaut, `PlayerView::cooperative_assault` (même vue pour tous : cité, initiateur, parts avec les
  jetons de chacun après le tirage, réponses reçues, participant en cours, étape) ; `OpponentView` dit la cause du
  jeton retourné ; une partie sauvegardée au milieu (proposition en attente, puis après le combat de Léa) se recharge
  à l'identique (`cooperative_assault_view_and_save`) — spec #52.

**Écran** (`crates/arcanum-ui/tests/assaut_cooperatif.rs`, nouveau)

- **C31** — Bouton « Proposer un assaut coopératif » dans le bandeau d'action quand `cooperative_assault_offer` est
  là ; rien sinon (`propose_button_when_offered`).
- **C32** — Fenêtre de proposition : une ligne par participant possible (l'initiateur, puis chaque partenaire avec une
  case « Inviter »), un compteur d'ennemis chacun ; « Proposer » grisé tant que le total ne fait pas les défenseurs
  restants ou qu'un invité a 0, avec `cooperative.total_hint` ; « Proposer » joue l'action
  `ProposeCooperativeAssault` qui correspond (`proposal_window_builds_the_action`).
- **C33** — Bandeau de passage de l'invité qui doit répondre : `hand_over.cooperative_invited` ; puis sa main, la
  proposition (`cooperative.invitation` et une ligne `cooperative.share_one` ou `share_many` par participant) et les
  boutons « Accepter » et « Refuser » dans le bandeau d'action (`invitee_answers_in_action_banner`).
- **C34** — Après un refus, le bandeau de l'initiateur dit `cooperative.refused` (`initiator_sees_refusal`).
- **C35** — Encart de l'ordre du tour d'un invité : `turn_order.flipped_assault` (pas `turn_order.flipped`, qui reste
  pour la défense complète) (`turn_order_card_shows_assault_token`).
- **C36** — Pendant l'assaut : bandeau de passage à chaque participant (`hand_over.cooperative_turn`), puis à chaque
  fin de tour (`hand_over.cooperative_end_turn`) ; le bandeau d'action du participant en cours dit
  `cooperative.enter` tant qu'il n'est pas entré (`assault_hand_overs_and_hint`).
- **C37** — Historique du combat de chaque participant : la ligne `cooperative.history.share` (sa part) en tête
  (`combat_history_starts_with_share`).
- **C38** — Panneau de droite pendant l'assaut : « Assaut coopératif : {city} », une ligne par participant avec sa
  part et « en cours », « fini » ou « à venir » (`cooperative_assault_panel`) ; mise en page : vérification à l'œil.

### Tests existants touchés

Trouvés par `grep -rn` à la rédaction (gabarit) ; liste à refaire au fil de code :

- Lecteurs de `round_order_flipped` (`state.rs`, `view.rs`, `engine/mod.rs` l. 590 et 607, `engine/events/order.rs`,
  `engine/apply/turn.rs`, `engine/apply/duel.rs`, `arcanum-ui/src/board/screen.rs`, `screen/turn_order.rs`, tests
  `combat_entre_joueurs.rs`, `arcanum-persistance/tests/parties_preparees.rs`) : la cause s'ajoute à côté du booléen,
  les tests du combat entre joueurs restent verts.
- `multiplayer_decider` (`engine/events/order.rs`) et `available_actions` (`engine/legal/mod.rs`) : une branche de
  plus, avant la branche du combat entre joueurs ; leurs tests (`multijoueur.rs`, `combat_entre_joueurs.rs`,
  `cooperation.rs`) restent verts.
- `StartCombat` (`engine/decide/combat.rs`, ennemis lus par `enemy_tokens_at`) et la fin d'un assaut de cité
  (`decide_end_combat`, `CityConquered` ou `HeroWithdrew`) : inchangés hors assaut coopératif ; tests `cites.rs`,
  `conquetes.rs`.
- Les `match` exhaustifs sur `Action` et `Event` (aiguillages `decide`, `apply`, `Event::theme`, `filter_event`,
  `blocks_undo` ; écran : libellés d'historique) : bras de plus.

## Cas limites et refus

- **L1** — Proposer hors coopération (Conquête totale, solo, Première reconnaissance) : pas d'action légale, refusée
  par `decide` (`no_cooperative_assault_outside_cooperation`) — D1.
- **L2** — Fin de la manche annoncée (par Sam ou par le fantôme), ou derniers tours lancés : pas de proposition
  (`no_proposal_after_round_or_game_end_announced`) — p. 13, 2.a.
- **L3** — Léa a déjà fait son action (combat, interaction) : pas de proposition
  (`no_proposal_after_the_turn_action`) — p. 13, 2.b.
- **L4** — Un autre joueur sur la case de Léa (Sam y est arrivé, retraite forcée en attente), ou Léa pas voisine de la
  cité, ou cité conquise : pas de proposition (`no_proposal_from_a_shared_or_far_space`) — p. 13, 2.c ; *Cities* S9.
  Depuis la spec #273, pas voisine, elle propose si Attaque souterraine peut l'y mener.
- **L5** — Inviter un héros non voisin ou au jeton retourné : refusé (`decide`) (`inviting_an_unsuitable_hero_refused`).
- **L6** — Une part nulle, un total autre que les défenseurs restants, un joueur deux fois, l'initiateur absent ou
  pas en premier : refusé (`malformed_shares_refused`) ; une cité à un seul défenseur restant : pas de proposition
  (`one_defender_left_allows_no_cooperative_assault`) — p. 13, 3.b.
- **L7** — Participant en cours : un pas vers une autre case que la cité est refusé, comme l'exploration et toute
  action autre que les cartes, les unités, les compétences, la Source et l'entrée (`only_entering_is_allowed`) —
  *Cities* S9 ; *Movement* S3. Les sorts et la compétence Vol qui mènent ailleurs aussi, depuis la spec #273.
- **L8** — Pendant l'assaut, seul le participant en cours (puis celui dont c'est la fin de tour) a une décision ; les
  autres, même l'initiateur après son combat, n'ont aucune action légale (`only_the_current_participant_acts`).
- **L9** — Retour en arrière : ne remonte pas avant la proposition, une réponse, le tirage ou le passage à un autre
  participant ; dans son propre assaut, chacun revient sur ses cartes jusqu'au début de son étape
  (`undo_stops_at_assault_milestones`) — MKUE p. 5, 2 ; spec 024.
- **L10** — Un participant assommé dans son combat : comme aujourd'hui (spec 034), l'assaut continue avec le suivant.
- **L11** — Participant qui ne peut pas payer l'entrée (D2) : « Renoncer à l'assaut »
  (`GiveUpCooperativeAssault`) : il reste sur sa case, sans Réputation perdue ni combat ; sa part reste invaincue,
  donc la cité ne peut pas tomber ; l'assaut reste son action du tour (invité : jeton retourné quand même)
  (`participant_may_give_up_before_entering`).
- **L12** — Deux invités qui reviennent (échec) sur la même case : impossible entre deux tours (retraite forcée,
  spec #191), sauf cité conquise ou portail voisins ; si cela arrive, la retraite forcée de fin de tour s'applique
  comme aujourd'hui (MKUE p. 13, *Combat Outcome* 2.a, même règle pour le nul d'un combat entre joueurs).

## Information cachée

Tout l'assaut est public : proposition, réponses, parts (défenseurs face visible), Boucliers. La main de chaque
participant reste cachée aux autres (bandeau de passage à chaque changement de décideur, spec #192).

Champs de la vue ajoutés :

- `PlayerView::cooperative_assault_offers` (une liste depuis la spec #273) : `CooperativeAssaultOffer` (cité, couleur et niveau, défenseurs
  restants, partenaires invitables dans l'ordre du tour), seulement pour le joueur qui peut proposer (C2, C31, C32).
- `PlayerView::cooperative_assault` : `Option<CooperativeAssaultView>` (cité, initiateur, parts dans l'ordre des
  assauts avec leurs jetons, réponses, participant en cours, étape, renonciations) (C30, C33, C36, C38).
- `PlayerView::cooperative_refusal` : qui a refusé la dernière proposition, pour l'initiateur (C34).
- `PlayerView::round_order_flip` et `OpponentView::round_order_flip` : la cause du jeton retourné (C35), à côté de
  `round_order_flipped`.

## Libellés (i18n)

Clés nouvelles (fr / en). Groupe `cooperative` nouveau (aucune clé `cooperative` en tête de `fr.json` ; la clé
`new_game.cooperative_only` est dans un autre groupe) ; `hand_over.*` et `turn_order.*` sont des groupes, leurs
nouvelles clés sont des sœurs de `hand_over.duel` et `turn_order.flipped`. Aucun symbole hors des polices : texte et
ponctuation courante.

| Clé | fr | en |
|---|---|---|
| `cooperative.propose` | Proposer un assaut coopératif | Propose a cooperative assault |
| `cooperative.title` | Assaut coopératif : {city}, niveau {level} | Cooperative assault: {city}, level {level} |
| `cooperative.defenders` | Défenseurs à répartir : {count} | Defenders to share: {count} |
| `cooperative.you` | Vous | You |
| `cooperative.invite` | Inviter | Invite |
| `cooperative.enemies` | Ennemis | Enemies |
| `cooperative.fewer` | − | − |
| `cooperative.more` | + | + |
| `cooperative.total_hint` | Donnez au moins un ennemi à chacun, {count} en tout. | Give everyone at least one enemy, {count} in total. |
| `cooperative.rules_hint` | Les invités qui acceptent jouent leur prochain tour maintenant, et le passeront. Les ennemis de chacun sont tirés au hasard. | Invitees who accept play their next turn now and will skip it. Each player's enemies are drawn at random. |
| `cooperative.send` | Proposer | Propose |
| `cooperative.cancel` | Annuler | Cancel |
| `cooperative.invitation` | {name} propose un assaut coopératif de : {city}, niveau {level}. | {name} proposes a cooperative assault on: {city}, level {level}. |
| `cooperative.share_one` | {name} : 1 ennemi | {name}: 1 enemy |
| `cooperative.share_many` | {name} : {count} ennemis | {name}: {count} enemies |
| `cooperative.accept` | Accepter | Accept |
| `cooperative.refuse` | Refuser | Refuse |
| `cooperative.accept_hint` | Vous jouez votre prochain tour maintenant : entrer dans la cité, combattre vos ennemis, puis soins et fin du tour. Ce tour-là sera passé. | You play your next turn now: enter the city, fight your enemies, then heal and end your turn. That turn will be skipped. |
| `cooperative.refused` | {name} refuse l'assaut coopératif. | {name} refuses the cooperative assault. |
| `cooperative.enter` | Assaut coopératif : entrez dans la cité, aucun autre déplacement ni action. | Cooperative assault: enter the city; no other move or action. |
| `cooperative.give_up` | Renoncer à l'assaut | Give up the assault |
| `cooperative.give_up_hint` | Vos ennemis restent invaincus : la cité ne pourra pas tomber cette fois. | Your enemies stay undefeated: the city cannot fall this time. |
| `cooperative.panel_title` | Assaut coopératif : {city} | Cooperative assault: {city} |
| `cooperative.panel_current` | {name} : {count}, en cours | {name}: {count}, fighting |
| `cooperative.panel_done` | {name} : {count}, fini | {name}: {count}, done |
| `cooperative.panel_next` | {name} : {count}, à venir | {name}: {count}, next |
| `cooperative.panel_given_up` | {name} : {count}, a renoncé | {name}: {count}, gave up |
| `cooperative.history.share` | Assaut coopératif : votre part, {enemies} | Cooperative assault: your share, {enemies} |
| `hand_over.cooperative_invited` | {name} vous invite à un assaut coopératif : acceptez ou refusez. | {name} invites you to a cooperative assault: accept or refuse. |
| `hand_over.cooperative_turn` | Assaut coopératif de {name} : à vous d'attaquer. | {name}'s cooperative assault: your turn to attack. |
| `hand_over.cooperative_end_turn` | Assaut coopératif fini : soins et fin de votre tour. | Cooperative assault over: heal and end your turn. |
| `turn_order.flipped_assault` | Assaut coopératif : passe son prochain tour | Cooperative assault: skips their next turn |

Exemples formés : `cooperative.invitation` avec `{name}` = Max, `{city}` = `site.city.blue` (« Cité bleue » / « Blue
City »), `{level}` = 5 : « Max propose un assaut coopératif de : Cité bleue, niveau 5. » ; `cooperative.share_many`
avec Léa, 2 : « Léa : 2 ennemis » ; `cooperative.panel_current` avec `{count}` = 2 donne « Léa : 2, en cours » (le
nombre seul : la ligne suit le titre). `{enemies}` de `cooperative.history.share` : les noms des ennemis séparés par
des virgules, comme `board.hover.city.defenders` (« Défenseurs : {enemies} »).

Clés réutilisées, relues dans `assets/i18n/fr.json` de la branche :

- `assault.withdrew` « Assaut repoussé : retour sur la case de départ » : ligne de l'échec (C21), pour chaque
  participant.
- `site.city.blue` « Cité bleue » (et ses sœurs) : `{city}` des clés ci-dessus.
- `hand_over.title` « {name}, à vous de jouer » et `hand_over.reveal` « Voir ma main » : titre et bouton des bandeaux
  de passage (C33, C36).

| Événement ou enregistrement | Variante | Clé |
|---|---|---|
| Décideur en attente | invité qui répond | `hand_over.cooperative_invited` |
| | participant suivant (assaut) | `hand_over.cooperative_turn` |
| | participant suivant (fin de tour) | `hand_over.cooperative_end_turn` |
| `CooperativeAssaultAnswered` | accepte | aucune ligne propre : la décision passe au suivant (bandeau) |
| | refuse | `cooperative.refused` (bandeau de l'initiateur) |
| `CooperativeAssaultStarted` | — | `cooperative.history.share` (historique de chaque combat) |
| État d'un participant (panneau) | en cours / fini / à venir / a renoncé | `cooperative.panel_current` / `panel_done` / `panel_next` / `panel_given_up` |
| Cause du jeton retourné (encart) | défense complète / assaut coopératif | `turn_order.flipped` (existante) / `turn_order.flipped_assault` |
| Issue | conquise / repoussé | message de conquête de cité existant (spec 062) / `assault.withdrew` |

## Interface

- **Bouton « Proposer un assaut coopératif »** dans le bandeau d'action, à côté des autres actions du tour (C31,
  `PlayerView::cooperative_assault_offer`).
- **Fenêtre de proposition** (C32, `cooperative_assault_offer`) : titre `cooperative.title`, `cooperative.defenders`,
  une ligne « Vous » puis une par partenaire (case `cooperative.invite`), compteur `cooperative.enemies` avec − et +,
  `cooperative.total_hint` si la répartition ne va pas, `cooperative.rules_hint`, boutons `cooperative.send` et
  `cooperative.cancel`. Mise en page : vérification à l'œil. Par défaut, tous les partenaires invités et les ennemis
  répartis le plus également possible, l'initiateur d'abord (proposition ; vérification à l'œil).
- **Invitation** (C33, `PlayerView::cooperative_assault`) : bandeau de passage, puis dans le bandeau d'action
  `cooperative.invitation`, les parts, `cooperative.accept_hint`, boutons `cooperative.accept` et `cooperative.refuse`
  (comme les boutons de la défense, spec #252 Q2).
- **Refus** (C34, `PlayerView::cooperative_refusal`) : ligne dans le bandeau de l'initiateur.
- **Assaut** (C36, `cooperative_assault`) : bandeaux de passage ; `cooperative.enter` et le bouton
  `cooperative.give_up` (infobulle `cooperative.give_up_hint`) tant que le participant n'est pas entré ; puis l'écran
  de combat habituel, avec sa part seulement (C12, `PlayerView::combat`).
- **Historique du combat** (C37) : la part en tête.
- **Panneau de droite** (C38, `cooperative_assault`) : titre et une ligne par participant ; vérification à l'œil.
- **Encart de l'ordre du tour** (C35, `OpponentView::round_order_flip`).

**Parties préparées** (`docs/verification-manuelle.md`) :

- `assaut-cooperatif-proposition` : Coopération totale à 3 (Léa Arythea, Sam Tovak, Max Goldyx, fantôme Norowas),
  ordre de C8 de la spec #198, Léa a joué ; cité bleue niveau 5 (trois défenseurs face visible), Max, Sam et Léa sur
  trois cases voisines distinctes ; **bandeau de Max**. On vérifie le bouton, la fenêtre (cases, compteurs, total,
  grisé), la proposition, le bandeau de Sam et son refus (C31 à C34), puis une nouvelle proposition acceptée par Sam
  puis Léa : encarts « Assaut coopératif : passe son prochain tour » (C35).
- `assaut-cooperatif-combats` : Coopération totale à 2 (Léa, Sam), assaut déjà accepté (parts Léa 2, Sam 1 tirées),
  Léa et Sam avec Marche ×2, Rage, Détermination, Endurance ; **bandeau de Léa**. On vérifie `cooperative.enter`, «
  Renoncer à l'assaut », le panneau, l'entrée et le combat de Léa contre ses deux ennemis seulement, la ligne de sa
  part, puis le passage à Sam (C36 à C38). Les défenseurs d'une cité de niveau 5 ne se battent pas avec un deck de
  départ : les victoires se posent (comme les tests), d'où les deux parties qui suivent.
- `assaut-cooperatif-echec` : la même, la part de Léa vaincue (posée), au tour de Sam d'attaquer, sa main trop faible :
  la retraite des deux et `assault.withdrew`, les fins de tour, le tour passé de Sam (C21, C24).
- `assaut-cooperatif-conquete` : la même, Sam entré, sa part vaincue en phase d'attaque : finir le combat conquiert
  la cité, puis les fins de tour (C19, C24). Ajoutée au fil d'implémentation.

### Raccourcis clavier

Aucun : la proposition est rare et se compose à la souris ; Accepter et Refuser suivent les boutons de la défense d'un
combat entre joueurs, qui n'ont pas de touche (`docs/raccourcis.md`).

## Hors périmètre

- Assaut coopératif en compétitif « si les joueurs sont d'accord » (p. 13, 1) : D1, issue #274.
- Proposer de loin grâce à Attaque souterraine (p. 13, 2.c, note) : D4, fait par la spec #273.
- Assauts coopératifs contre Volkare et les chefs de faction (extensions).
- Joueurs automatiques qui proposent ou répondent (v0.6.0).

## Questions ouvertes

Aucune.

## Décisions (Mathieu, 2026-12-12 ; spec validée le même jour, toutes les propositions retenues)

- **D1 — Scénarios** : Coopération totale et éclair seulement ; l'assaut coopératif en compétitif « si les
  joueurs sont d'accord » est reporté à l'issue #274.
- **D2 — Participant qui ne peut pas entrer** : bouton « Renoncer à l'assaut » avant l'entrée (L11) : sa part reste
  invaincue, la cité ne tombe pas, ni combat ni Réputation perdue, son tour reste perdu.
- **D3 — Au bon moment et Distorsion temporelle** : on suit le compendium (*The Right Moment* S2, *Time Bending*
  S11) : tour en plus de l'initiateur après toutes les fins de tour ; jeton de l'invité remis face visible (C28,
  C29).
- **D4 — Attaque souterraine** : proposer de loin est hors périmètre, reporté à l'issue #273 (`question ouverte`,
  `réservé`) ; le sort reste utilisable pour entrer depuis une case voisine. Fait par la spec #273.
- **D5 — Découpage** : Effort High, deux fils de code : moteur et persistance (C1 à C30, L1 à L12), puis écran (C31
  à C38), parties préparées, vérification à l'œil et docs.
