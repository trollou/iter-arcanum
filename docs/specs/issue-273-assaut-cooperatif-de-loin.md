# #273 — Proposer un assaut coopératif de loin

- Statut : validée (Mathieu, 2026-12-27), implémentée le 2026-12-29 (PR #405) ; C23 ajouté en codant, à accepter par Mathieu à la fusion
- Issue : #273 (milestone v0.7.0)
- Dépend de : spec #197 (assaut coopératif : tout le déroulé), 057 (Voyage souterrain, Distorsion spatiale), 062 (assaut d'une cité par Attaque souterraine), 058 (Vol)
- Livret : MKUE p. 13, *Cooperative City Assault*, 2.c et 6.c
- Compendium : *Cities* S10 ; *Underground Attack* S1, S2, S4 ; *Underground Travel* S4 ; *Invocation* S2
- Crates touchées : arcanum-core, arcanum-players, arcanum-i18n (libellés), arcanum-persistance (partie préparée), arcanum-ui
- Maquette : branche `maquette/273-assaut-de-loin` (Essai de faisabilité)
- Implémentation en **un fil** (Effort Medium)
- Sans objet : Critères mesurés, Raccourcis clavier

## Objectif

Un joueur qui n'est pas à côté d'une cité peut proposer de l'attaquer ensemble, s'il peut y entrer tout de suite avec **Attaque souterraine** (effet renforcé du
sort Voyage souterrain : jusqu'à 3 cases révélées, finir sur un site fortifié, assaut en ignorant les fortifications du site). Le reste de l'assaut ne change pas.

## Règles

- **Proposer de loin** (MKUE p. 13, 2.c, note ; Compendium, *Cities* S10) : réservé à l'initiateur. Ses autres conditions restent celles de la spec #197 (p. 13, 2.a, 2.b ;
  personne d'autre sur sa case). Les invités, eux, sont toujours **à côté** de la cité (p. 13, 2.d).
- **« Peut atteindre la cité »** : le livret ne dit pas comment le vérifier. Ici, le sort doit être **lançable vers cette cité au moment de proposer** (D1) : en main, ou
  dans l'offre avec Don pour la magie (action avancée : défausser une carte pour lancer un sort de l'offre comme s'il était en main), mana vert et mana noir payables, donc de nuit
  (MKUE p. 5, *Using Mana*, 2.a), et chemin permis par la carte. Il n'est ni lancé ni payé en proposant : un refus ne coûte rien.
- **Distorsion spatiale** (sort : ce tour, les cases à 2 cases de distance comptent comme voisines) : le livret ne cite qu'Attaque souterraine, le compendium (*Cities* S10) admet les deux
  pour l'initiateur. Une fois ce sort lancé, une cité à 2 cases compte comme voisine (D2) ; l'entrée coûte ses 2 points de déplacement.
- **Entrer** (p. 13, 6.c) : *directly to the city*, sans autre déplacement. De loin, le seul moyen est donc le sort. Il remplace les 2 points de déplacement et ne provoque aucun
  ennemi errant (*Underground Attack* S2) ; ceux qui sont voisins de la cité peuvent encore être défiés.
- **Fortifications** (*Underground Attack* S1) : ignorées pour le lanceur seul. Celles des invités comptent (un effet ne passe pas aux suivants, spec #197).
- **Échec** (p. 13, 7.a ; carte) : l'initiateur revient sur la case d'où il a lancé le sort.

### Défaut de la spec 057 corrigé ici

Trouvé à l'implémentation (C7) : le moteur refusait d'aller sous la **cité verte** ou de l'attaquer par le sort, parce que sa case est dessinée sur un marais. Une cité n'est jamais un marais
(*Underground Attack* S4, *Underground Travel* S4). Cas : C23.

### Défaut de la spec #197 corrigé ici

Avant d'entrer, un participant peut aujourd'hui lancer Voyage souterrain, Attaque souterraine ou Ailes du vent, ou utiliser Vol (compétence de Goldyx), vers **une autre case** que la
cité, et y aller. C'est contraire à p. 13, 6.c et à L7 de la spec #197. Constaté dans l'essai : avec Voyage souterrain,
un invité a six arrivées possibles, dont une seule est la cité ; avec Vol, il peut aussi changer de case.

## Modèle

Aucun terme nouveau. **Rien ne s'ajoute à la partie sauvegardée** : « de loin » se déduit de la case de l'initiateur.

- **À un pas de la cité** : la cité est voisine de la figurine, ou à 2 cases avec Distorsion spatiale active (`steps`, spec 057).
- **De loin** : la cité n'est pas à un pas, et une action légale lance Attaque souterraine vers elle.
- **Offres** : `PlayerView::cooperative_assault_offer` (une seule cité) devient `cooperative_assault_offers`, une liste : les cités à un pas d'abord, puis les autres, chaque groupe par
  coordonnées. Aujourd'hui, un héros n'est voisin que d'une cité (deux cités sont à 3 cases au moins). De loin, il peut en atteindre deux, à trois joueurs (C7).
- **Coût** : chercher si le sort est lançable ne se fait que si un héros invitable est à côté d'une cité qui n'est pas à un pas, et si le joueur a le sort en main ou Don pour la magie actif.

## Essai de faisabilité

Fait dans le moteur sur la branche de maquette (`cargo test -p arcanum-core --test assaut_cooperatif essai_273 -- --nocapture`) : Coopération totale à deux, cité bleue de niveau 5, Sam à
côté, Léa avec le sort, un cristal vert et un jeton noir.

- **De nuit** : proposition possible de toutes les cases essayées à 2 cases (4 sur 4), de 5 sur 6 à 3 cases (la sixième n'a de chemin que par un lac), d'aucune à 4 cases. **De jour** : d'aucune, faute de mana noir.
- **Déroulé complet** depuis le village `(2, -3)` : proposer, accepter, lancer le sort, combattre, échouer, revenir au village. Aucune autre règle du moteur n'a dû changer.
- **À corriger en plus** : avec 5 points de déplacement, un trajet de deux cases menait Léa dans la cité ; il traverse une autre case, donc interdit (C9).

La maquette apporte : la condition dans `candidates`, le filtre de `before_entering` (`engine/legal/cooperative.rs`) et la situation de nuit `two_by_night`. Elle ne traite pas Vol.

## Actions et événements

Aucun nouveau. `ProposeCooperativeAssault` devient légale de loin. Avant d'entrer, le participant n'a plus que les déplacements qui mènent dans la cité.

| Action | Changement de validation |
|---|---|
| `ProposeCooperativeAssault { city, shares }` | la cité à un pas **ou** Attaque souterraine lançable vers elle |
| `PlayCard` avec Voyage souterrain, Attaque souterraine ou Ailes du vent, avant d'entrer | refusée si l'arrivée n'est pas la cité |
| Compétence Vol, avant d'entrer | refusée : elle finit sur une case sûre, jamais dans une cité non conquise |
| `FollowRoute`, avant d'entrer | refusée : un trajet a au moins deux pas |

Conséquence : `CooperativeAssaultProposed` faite de loin **révèle** que l'initiateur a le sort, sauf s'il vient de l'offre (Information cachée).

## Comportements attendus

Tests moteur dans `crates/arcanum-core/tests/assaut_cooperatif.rs`. Départ, sauf mention : `two_by_night` (Coopération totale à deux, nuit, tour de Léa, cité bleue de niveau 5 et ses
trois défenseurs face visible, Sam à côté), **Léa au village `(2, -3)`, à 2 cases de la cité**, avec le sort, un cristal vert et un jeton de mana noir.

**Proposer**

- **C1** — Léa peut proposer les deux mêmes partages que voisine de la cité ; son offre dit qu'elle entrera par le sort (`by_spell`). Voisine, l'offre ne le dit pas, même avec le sort
  (`initiator_may_propose_from_afar_with_underground_attack`) — p. 13, 2.c, note.
- **C2** — Aucune proposition s'il manque une condition : de jour ; sans mana noir ; sans mana vert ; sans le sort. Le mana qui manque obtenu, elle apparaît
  (`remote_proposal_needs_a_castable_spell`) — MKUE p. 5, 2.a.
- **C3** — À 3 cases, proposition ; à 4 cases, aucune ; aucune non plus si le seul chemin de 3 cases passe par un marais ou un lac (`remote_proposal_stays_within_the_spell_range`) — carte.
- **C4** — Sort dans l'offre, Don pour la magie joué en défaussant une carte verte : proposition possible (`remote_proposal_with_a_spell_from_the_offer`) — spec 054.
- **C5** — Sam à 2 cases de la cité, avec le sort et le mana : pas invitable (`invitee_must_stand_next_to_the_city`) — p. 13, 2.d ; *Cities* S10.
- **C6** — De jour, Léa à 2 cases, Distorsion spatiale en main : aucune proposition ; lancée : les deux partages, sans `by_spell`. Acceptée, elle entre d'un pas pour 2 points
  (`space_bending_makes_the_city_adjacent`) — *Cities* S10 ; D2.
- **C7** — À trois, deux cités de tuiles voisines : Léa à côté de la première avec Sam, la seconde à portée du sort avec Max à côté. Deux offres, la cité voisine d'abord, et des
  propositions pour chacune (`two_cities_give_two_offers`).

**Entrer et combattre**

- **C8** — Proposition refusée : Léa garde sort, mana et tour (`refused_remote_proposal_costs_nothing`) — p. 13, 3.c.
- **C9** — Acceptée : aucun pas ni trajet légal, même avec 5 points de déplacement ; le sort ne vise que la cité ; renoncer reste possible (`remote_initiator_enters_only_by_the_spell`) — p. 13, 6.c.
- **C10** — Le sort lancé : Léa dans la cité sans payer de déplacement, assaut depuis le village, Réputation −1, aucun ennemi provoqué ; un ennemi errant voisin de la cité peut être défié
  (`underground_attack_starts_the_share_without_provoking`) — *Underground Attack* S2.
- **C11** — Léa combat sa part sans la fortification du site ; Sam, entré à pied ensuite, combat la sienne avec (`only_the_caster_ignores_site_fortifications`) — *Underground Attack* S1.
- **C12** — Assaut manqué : Léa revient au village, Sam sur sa case (`failed_remote_assault_returns_to_the_casting_space`) — p. 13, 7.a.
- **C13** — Avant d'entrer, un participant voisin de la cité, avec Voyage souterrain, Ailes du vent et la compétence Vol : aucune de ces actions ne mène ailleurs que dans la cité ; Attaque
  souterraine vers la cité reste permise (`no_effect_moves_a_participant_elsewhere`) — p. 13, 6.c ; spec #197, L7 et D4.

- **C23** — De nuit, au village, la cité **verte** à deux cases : Attaque souterraine peut la viser, et Voyage souterrain passe dessous jusqu'à la forêt derrière elle
  (`green_city_is_not_a_swamp`, `sorts_deplacement.rs`) — *Underground Attack* S4 ; *Underground Travel* S4.

**Vue, information, sauvegarde**

- **C14** — De la proposition à l'entrée de Léa, la vue de tous dit que l'initiateur entre par le sort (`PlayerView::cooperative_by_spell`) ; plus après son entrée, ni si elle a renoncé
  (`everyone_sees_the_entry_by_spell`).
- **C15** — Après une proposition de loin, même refusée, tout tirage de la main de Léa pour un autre joueur (déterminisation, spec #302) garde le sort dans sa main. Pas si le sort est dans
  l'offre : elle n'a rien montré (`remote_proposal_makes_the_spell_known`, `determinisation.rs`).
- **C16** — Partie sauvegardée entre l'accord et le sort, puis rechargée : même état, le sort toujours lançable (`remote_assault_save`, `arcanum-persistance`). Format inchangé.

**Ordinateur** (`crates/arcanum-players/tests/heuristique.rs`)

- **C17** — Léa, ordinateur qui gagnerait sa part, ne propose pas de loin : la proposition est écartée. Avec Distorsion spatiale lancée, il la juge comme voisin de la cité
  (`computer_does_not_propose_from_afar`) — D3.
- **C18** — Sam, ordinateur invité de loin, répond comme à la même proposition faite par une voisine (`computer_answers_a_remote_invitation`).

**Écran** (`crates/arcanum-ui/tests/assaut_cooperatif.rs`)

- **C19** — De loin, le bouton « Proposer un assaut coopératif » est là ; la fenêtre ajoute `cooperative.by_spell`, absente quand Léa est à côté (`proposal_window_names_the_spell`).
- **C20** — Deux offres (C7) : deux boutons, chacun avec le nom de sa cité, et chacun ouvre la fenêtre de la sienne (`one_proposal_button_per_city`).
- **C21** — L'invité lit `cooperative.invitation_by_spell` sous l'invitation (`invitation_names_the_spell`).
- **C22** — Avant l'entrée de l'initiateur venu de loin, son bandeau dit `cooperative.enter_by_spell` au lieu de `cooperative.enter` ; celui de Sam ensuite, `cooperative.enter`
  (`remote_initiator_is_told_to_cast`).

### Tests existants modifiés

| Test | Changement |
|---|---|
| `assaut_cooperatif.rs` (C2, C4, L6), `assaut_cooperatif_competitif.rs` (C1 à C3), `parties_preparees.rs` (deux parties), `arcanum-ui/tests/assaut_cooperatif.rs` (C31, C32) | lisent l'offre dans une liste ; sens inchangé |
| `arcanum-ui/tests/assaut_cooperatif.rs` (C16 de la spec #274, C31, C32) | `Command::OpenCooperativeProposal` et `ScreenMode::ProposingCooperativeAssault` portent la cité |

`no_proposal_from_a_shared_or_far_space` (spec #197, L4) reste vrai : Léa n'y a pas le sort. Dans la spec #197, le fil d'implémentation renvoie ici depuis la condition de l'initiateur, L4, L7, D4 et
Hors périmètre.

## Cas limites et refus

- **L1** — Après l'accord, Léa dépense son mana autrement : elle ne peut plus que renoncer (spec #197, L11), ou revenir en arrière jusqu'à l'accord. Rien ne l'en empêche.
- **L2** — Un autre joueur sur sa case : pas de proposition de loin non plus (spec #197, L4) — p. 13, 2.c.
- **L3** — Conquête avec l'option « Assaut coopératif » (spec #274) : mêmes règles.
- **L4** — À côté de la cité, avec le sort en main : Léa propose comme aujourd'hui, et choisit d'entrer à pied ou par le sort. Rien n'est annoncé aux autres.

## Interactions avec l'existant

| Point | Question | Cas |
|---|---|---|
| Spec #402 (ordinateur) | Elle change l'estimation d'une part, pas les cités proposées ni la réponse des invités | C17, C18 |
| Ordinateur, boucle sans fin | Une proposition écartée n'est jamais jouée | C17 |
| Joueur aléatoire | Il peut proposer de loin puis renoncer : légal | C9 |
| Retour en arrière | La proposition reste un point de non-retour ; le sort lancé pour entrer se reprend comme l'entrée à pied | C8 |
| Sauvegarde | Format inchangé | C16 |
| Invocation (compétence d'Arythea : défausser une carte pour un mana) | Le sort ne se défausse pas pour payer son propre mana (`spell_does_not_pay_for_itself`) | C2 |
| Temps de calcul | Recherche du sort limitée (Modèle, Coût) | — |

Non concernés : tutoriel et explications (aucun texte sur l'assaut coopératif), joueur fantôme.

## Information cachée

- **Le sort de l'initiateur** : proposer de loin l'annonce, comme à une table. Le jeu l'écrit donc aux autres joueurs (C14, C21), et l'ordinateur le retient (C15). Tant que rien n'est proposé, personne
  d'autre ne voit l'offre.
- **La main d'un invité** : l'offre dit déjà qu'il a une carte autre qu'une Blessure (spec #302, C9) ; de loin, elle le dit de la même façon, et le tirage le respecte par la même fonction.

Champs de `PlayerView` : `cooperative_assault_offers` (liste, chaque offre avec `by_spell`) remplace `cooperative_assault_offer` ; `cooperative_by_spell` s'ajoute.

## Libellés (i18n)

| Clé | fr | en | Paramètres |
|---|---|---|---|
| `cooperative.propose_city` | Proposer un assaut coopératif : {city} | Propose a cooperative assault: {city} | `site.city.*` |
| `cooperative.by_spell` | Vous n'êtes pas à côté de la cité : vous y entrerez avec {spell}. | You are not next to the city: you will enter it with {spell}. | nom renforcé du sort |
| `cooperative.invitation_by_spell` | {name} n'est pas à côté de la cité et y entrera avec {spell}. | {name} is not next to the city and will enter it with {spell}. | joueur, sort |
| `cooperative.enter_by_spell` | Assaut coopératif : entrez dans la cité avec {spell}, aucun autre déplacement ni action. | Cooperative assault: enter the city with {spell}; no other move or action. | sort |

`{spell}` : `strong_name` de `underground_travel`, « Attaque souterraine » / « Underground Attack ». Exemples : « Léa n'est pas à côté de la cité et y entrera avec Attaque souterraine. » ; « Proposer un
assaut coopératif : Cité bleue ». Clés réutilisées : `cooperative.propose` (un seul bouton), `cooperative.enter`. Aucun symbole nouveau.

## Interface

- **Bandeau d'action** : un bouton par offre, `cooperative.propose` s'il n'y en a qu'une, `cooperative.propose_city` sinon (C19, C20, `cooperative_assault_offers`).
- **Fenêtre de proposition** : la ligne `cooperative.by_spell` au-dessus de l'aide (C19, `by_spell` de l'offre) ; place : vérification à l'œil.
- **Invitation** : la ligne `cooperative.invitation_by_spell` (C21, `cooperative_by_spell`).
- **Entrée** : `cooperative.enter_by_spell`, puis le sort se lance de la main comme à tout autre moment, la cité pour seule arrivée (C22, C9).

**Partie préparée** `assaut-cooperatif-de-loin` : la situation des cas, bandeau de Léa. On y vérifie le bouton, la ligne de la fenêtre, l'invitation chez Sam, le bandeau d'entrée, le sort lancé vers la
cité, puis le retour au village après un combat fini sans vaincre.

## Hors périmètre

- Un ordinateur qui propose de loin (D3).
- Lancer le sort automatiquement après l'accord : le joueur peut vouloir se soigner ou préparer son mana avant.
- Attaque souterraine contre un joueur (spec #194) ou Volkare.

## Questions ouvertes

Aucune.

## Décisions (Mathieu, 2026-12-27 ; spec validée telle que proposée)

- **D1** — On propose de loin seulement si le sort peut être lancé tout de suite, carte et mana prêts : le joueur prépare son mana avant. Se contenter de la carte en main laisserait des
  assauts acceptés que l'initiateur ne peut pas mener, et les invités perdraient leur prochain tour pour une cité qui ne peut plus tomber. Cas : C1 à C4.
- **D2** — Distorsion spatiale, une fois lancée, permet aussi de proposer à 2 cases, comme l'admet le compendium. Cas : C6.
- **D3** — L'ordinateur ne propose pas de loin : il faut un sort précis sur vingt, la nuit, du mana noir et un équipier déjà à côté de la cité, et son estimation devrait compter à part le sort et
  le mana dépensés. Il répond normalement aux invitations. Cas : C17, C18.
