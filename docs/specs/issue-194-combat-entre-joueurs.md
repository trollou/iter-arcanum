# #194 — Combat entre joueurs

- Statut : validée (Mathieu, 2026-12-09), implémentée (2026-12-10, deux fils)
- Issue : #194 (Epic #30, milestone v0.4.0)
- Dépend de : spec #191 (moteur à plusieurs), #192 (écran partagé, bandeau de passage), #193 (Conquête éclair et
  totale), 031 à 035 (combat, éléments, Blessures, assommé), 042 et 055 (unités, bannières), 043 (forteresses),
  052 (retraite forcée), 024 (retour en arrière)
- Livret : MKUE p. 5 (*Undo*), 6, 7, 8, 12, 13, 18 ; Compendium, *Player versus Player Combat* (`08-pvp.md`)
- Crates touchées : arcanum-core, arcanum-persistance (empreinte du format), arcanum-i18n (libellés), arcanum-ui
- Implémentation en deux fils (Effort High) : **fil 1** moteur et persistance (C1 à C34, L1 à L14) ; **fil 2**
  libellés, écran, parties préparées, vérification à l'œil et docs (C35 à C44).

## Objectif

En Conquête éclair et en Conquête totale, un héros qui finit son déplacement sur la case d'un autre peut
l'attaquer. Le défenseur choisit une défense complète (il joue son prochain tour tout de suite et le passera) ou
partielle, puis les deux joueurs s'attaquent tour à tour, à distance puis en mêlée, chacun parant en partie
l'attaque de l'autre et l'attaquant répartissant les dégâts. Le vainqueur gagne de la Gloire s'il était le plus
faible. La Première reconnaissance reste sans combat entre joueurs.

## Règles

**Quand** (MKUE p. 12, 1 ; p. 7, 8.a à 8.e ; p. 6, 6.b)

- **Scénarios** : permis en Conquête éclair et en Conquête totale (p. 19, rien ne l'interdit) ; interdit en
  Première reconnaissance (p. 18, *Special Rules*), au bac à sable et en solo : rien ne change pour eux (spec #191,
  règle *No Player versus Player Combat*, p. 16). La variante « on s'est mis d'accord » (p. 18, *unless you agree
  otherwise* ; p. 16) est hors périmètre.
- **Conditions** (p. 12, 1.a à 1.d) : la figurine finit son déplacement sur la case d'un autre (hors portail et
  cité conquise, déjà exclus par `other_player_on`, spec #191 et #193), la fin de manche n'est pas annoncée, les
  derniers tours de la partie ne sont pas lancés, et le jeton d'ordre du tour de l'autre n'est pas retourné.
  Sinon, comme aujourd'hui : aucune action, retraite forcée en fin de tour (p. 7, 8.e ; spec #191).
- **Action obligatoire** (p. 6, 6.b ; p. 7, 8.b et 8.c ; Compendium, *Combat* S32 (b)) : sur la case d'un autre,
  quand le combat est permis, la seule action est d'attaquer ce joueur. On peut encore repartir (8.a : on traverse
  librement) ; on ne peut pas finir son tour sans attaquer. Attaquer est l'action du tour et met fin au
  déplacement.
- **Forteresse de l'autre, présent** (p. 8, 1.a ; p. 7, 8.b) : y entrer est un assaut (Réputation −1), arrête le
  déplacement, et l'attaque contre lui devient obligatoire. Cela remplace, dans ces deux scénarios, le refus de la
  spec #191 (D3), qui reste en Première reconnaissance.
- **Pas d'ennemi et de joueur à la fois** (p. 8, 2.e) : déjà garanti, le pas provoquant vers la case d'un autre
  étant refusé (p. 12, 1, note ; spec #191, L6).

**Défense** (MKUE p. 12, 2 et 3 ; Compendium, *PvP* Q1 et S2)

- **Avant de choisir**, le défenseur peut jouer ses effets « avant votre tour » : aujourd'hui, piller le village
  où il est (spec 041, `can_plunder`). Pas d'annonce de fin de manche (p. 12, 3 ; FAQ p2, *Combat Joueur contre
  Joueur*).
- **Défense complète** (3.a) : refusée sans carte autre qu'une Blessure en main (note de 3.a). Son jeton d'ordre du
  tour se retourne : il ne peut plus être attaqué, et à son prochain tour il le remet face visible et passe ce
  tour entier (p. 6, 2 ; sans annonce de fin de manche, 2.d). Il a les effets du début du tour (jeton de la
  clairière, jetons de Puits de mana : `with_glade_token`), un dé de la Source, ses compétences ; après le combat,
  ses cartes spéciales et de soin ; puis toute la fin du tour (dés rendus, mine, clairière, récompenses, niveaux,
  pioche : p. 11). Ni déplacement, ni révélation, ni autre action.
- **Défense partielle** (3.b) : pas de dé de la Source, pas de compétence sauf Motivation (*on any player's turn*,
  seule de ce genre dans le contenu : `Skill::is_motivation`), cristaux utilisables (Compendium, *Mana* S9 ; *PvP*
  S3). Le combat fini, sa part s'arrête aussitôt : ni soin, ni effet spécial, ni fin de tour, ni pioche. Ses cartes
  jouées restent dans sa zone de jeu et ses effets « jusqu'à la fin du tour » durent jusqu'à la fin de son prochain
  tour (Compendium, *Basic Action Cards* S3 et *Time Bending* S8 : lecture retenue) ; ses jetons de mana aussi
  (*Mana* S9). Un niveau gagné attend la fin de son prochain tour (Compendium, *End of Turn* S3). Il joue son
  prochain tour normalement.
- **Le défenseur ne se déplace pas** et ne fait aucune action (p. 12, 2).

**Déroulé** (MKUE p. 12, *Ranged and Siege Attacks* ; p. 13, *Melee Attacks*)

- **Deux phases** : attaques à distance et de siège, puis attaques de mêlée. Dans chacune, les joueurs sont tour à
  tour attaquant et pareur ; la phase finit quand les deux passent de suite (p. 12, 6 ; p. 13, 3). La phase à
  distance commence par le défenseur, la mêlée par l'agresseur (p. 13, 1.a).
- **Échange** (Compendium, *PvP* Q1, 3.a à 3.c) : l'attaquant joue des attaques (cartes, unités, compétences
  permises, mana) puis les valide, ou passe ; le pareur joue des parades puis valide (zéro permis) ; l'attaquant
  répartit les dégâts restants. Le pareur ne joue rien pendant l'assignation (lecture de *PvP* O12 ; la variante
  de Q1, 3.d, est hors périmètre).
- **Phase à distance** : seules les attaques à distance et de siège comptent, pas de carte de côté (p. 12, 3.b).
  Si le pareur est le défenseur, sur une forteresse ou une tour de mage, l'agresseur n'a que le siège (3.a), sauf
  effet qui fait ignorer les fortifications (`ModifierKind::IgnoreSiteFortifications`, p. 13, *Special Combat
  Effects* 3).
- **Phase de mêlée** : toute attaque compte, distance et siège compris ; fortifications ignorées ; une carte de
  côté vaut Attaque physique 1 (p. 13, 1.b et 1.c).
- **Parade partielle** (p. 12, 4) : efficacité des parades comme contre un ennemi (`block_efficiency`), une parade
  étant efficace si elle l'est contre au moins un élément de l'attaque (4.a). Total des parades : les efficaces,
  plus la moitié des inefficaces arrondie en dessous, comme aujourd'hui (`Combat::in_progress_total`). L'attaque
  baisse de la moitié de ce total, arrondie en dessous, à distance (4.c) ; du total entier en mêlée (p. 13, 1.d).
  Une parade « qui compte double contre Vif » (`Effect::SwiftBlock`, Gardes d'Utem) compte en entier à distance
  (note de 4.c : *loses Swiftness*).
- **Dégâts** (p. 12, 5 ; p. 13, 2 ; Compendium, *PvP* S13) : l'attaquant les répartit, au plus ce qu'il reste,
  et peut en laisser (5.c) :
  - **héros du pareur** : autant que son armure (`GameState::armor`) par Blessure en main, autant de fois que
    voulu (5.b) ; assommé comme contre des ennemis (spec 034) avec les Blessures reçues dans tout ce combat ;
  - **unité non blessée du pareur** : son armure (bonus de bannière compris, `unit_armor_bonus`), doublée si elle
    résiste à un élément de l'attaque (5.a ; p. 24, *Units*) ; elle reçoit une Blessure ;
  - **en mêlée seulement, voler un artefact** : 5 dégâts, un artefact de la défausse, de la zone de jeu ou une
    bannière assignée à une unité blessée, même blessée par cette attaque ; il va dans la défausse de l'attaquant
    (p. 13, 2.a) ; on ne le récupère pas (Compendium, *Time Bending* S9) ;
  - **en mêlée seulement, repousser** : le coût de terrain sans modificateur, au moment de la journée, d'une case
    voisine sécurisée (`is_safe_space`), libre de tout autre joueur et accessible au pareur ; il y est déplacé sans
    provoquer d'ennemi et le combat finit (p. 13, 2.b). C'est la dernière assignation de l'attaque.
- **Issue** (p. 13, *Combat Outcome*) : le joueur repoussé perd. Le vainqueur gagne 1 Gloire plus 2 par niveau de
  moins que le perdant ; à niveau égal, 1 s'il a moins de Gloire ; sinon rien (1.a à 1.c ; le résumé p. 23, tourné
  autrement, donne les mêmes nombres tant que le niveau suit la Gloire ; la spec suit p. 13, seul écart possible
  quand un niveau gagné attend la fin du tour). Deux passes de suite en mêlée : nul, pas de Gloire ; l'agresseur revient sur la case d'où il a
  attaqué (la case d'avant dans son trajet, `turn_path`), sans retraite forcée, sauf si cette case n'est pas sécurisée,
  où la retraite forcée de fin de tour s'applique (2.a ; spec 052).
- **Forteresse prise** (Compendium, *PvP* S6) : le propriétaire repoussé de sa forteresse, l'agresseur vainqueur
  y pose son Bouclier à la place, comme pour une forteresse prise à un absent (`KeepTaken`, spec #191).
- **Effets spéciaux** (p. 13, *Special Combat Effects*) : les effets qui visent un ennemi, l'empêchent
  d'attaquer, sautent la parade et les dégâts ou dépendent du nombre d'ennemis ne sont pas jouables dans ce
  combat (D1, issue #228). Ceux qui changent ses propres valeurs ou règles valent pour tout le combat (3). Le bonus d'Endurance
  givrée renforcée (+1 par capacité ou couleur de l'ennemi paré) compte 0 : Parade de glace 5.
- **Après le combat** : le défenseur en défense complète joue ses effets spéciaux et de soin et finit son tour
  (D2) ; puis l'agresseur reprend son tour : effets spéciaux et de soin, fin du tour, sans autre action ni
  déplacement (p. 7, 8.c).
- **Retour en arrière** (MKUE p. 5, 2 : *another player reacting*) : l'attaque d'un joueur, et chaque fois que la
  décision passe à l'autre joueur, sont des points de non-retour. Chacun peut revenir en arrière dans sa propre
  étape (cartes jouées, mana) jusqu'à la validation.

## Modèle

Termes du glossaire (ajoutés par cette PR) : **combat entre joueurs** (`Duel`), **agresseur** (`aggressor`),
**défenseur** (`defender`, à ne pas confondre avec le défenseur d'un site), **défense complète / partielle**
(`Attendance::Full` / `Partial`), **attaquant / pareur** (`attacker` / `blocker`), **jeton d'ordre du tour
retourné**, **voler un artefact**, **repousser**, **nul**. Déjà là : ordre du tour, retraite forcée, case
sécurisée, assommé, bannière.

Données nouvelles dans l'état, en mots :

- **Scénario** : `Scenario::player_combat` (permis ou non ; `#[serde(default)]`, non) : oui en Conquête éclair et
  totale.
- **Combat entre joueurs** (`GameState::duel`, vide hors combat) : agresseur, défenseur, case, case d'où
  l'agresseur attaque, défense choisie (ou pas encore), phase (distance, mêlée), attaquant courant, étape (attaque,
  parade, dégâts), attaque validée (points par élément et par sorte), parade validée, dégâts restants, unités qui
  ont contribué, passes de suite, Blessures reçues par chacun dans ce combat, historique (`DuelRecord`), issue.
- **Jeton retourné** : `PlayerState::round_order_flipped`, posé par la défense complète, levé par son tour passé
  ou la fin de la manche.
- **Partie du tour du défenseur** : sa zone de jeu, ses points d'attaque et de parade sont les siens, comme
  aujourd'hui (`PlayerState` par joueur) ; `pending_decision` rend le joueur qui doit agir dans le combat.

## Actions et événements

| Action | Validation (refusée si…) | Événements produits |
|---|---|---|
| `AttackPlayer { defender }` | conditions de p. 12, 1 non remplies (L1 à L5) ; pas sur sa case | `DuelStarted { aggressor, defender, hex, from }` |
| `MoveHero` dans la forteresse de l'autre, présent | scénario sans combat entre joueurs (spec #191, L7) | `HeroMoved`, `ReputationChanged(−1)` ; l'attaque devient obligatoire |
| `PlunderVillage` (existe) | défenseur après le choix, ou pas sur un village (L6) | inchangés |
| `AttendDuel { full }` | pas le défenseur ; déjà choisi ; `full` sans carte autre qu'une Blessure en main (L7) | `DuelAttended { player, full }`, si complète `RoundOrderTokenFlipped { player }` puis les jetons du début du tour |
| `PlayCard`, `ActivateUnit`, `UseSkill`… (existent) | effet non jouable dans l'étape (L8 à L11) | inchangés, sur le joueur qui agit |
| `DeclareDuelAttack` | pas l'attaquant ; aucun point d'attaque (L12) | `DuelAttackDeclared { attacker, points }` |
| `PassDuelAttack` | pas l'attaquant ; des points d'attaque en cours (L12) | `DuelPassed { player }`, puis `DuelPhaseEnded` ou `DuelEnded` après deux passes |
| `DeclareDuelBlock` | pas le pareur | `DuelBlockDeclared { blocker, total, reduction, damage }` ; à 0 dégât, l'échange suivant |
| `AssignDuelDamage { target }` | coût plus grand que les dégâts restants ; cible absente ; vol ou repousser hors mêlée (L13, L14) | `DuelDamageAssigned { target, cost }`, puis `WoundsTaken`, `KnockedOut`, `UnitWounded`, `ArtifactStolen { from, to, card }` ou `PlayerPushedBack { player, to }` puis `DuelEnded` |
| `EndDuelDamage` | pas l'attaquant | `DuelDamageEnded { lost }` (dégâts restants perdus), l'échange suivant |
| `EndTurn` (existe) | sur la case d'un autre, combat permis, sans l'avoir attaqué (L1) ; défenseur partiel | défenseur complet : sa fin de tour, sans `TurnStarted` du suivant (la main revient à l'agresseur) |

| Événement | Effet de `apply` | Révèle une information ? | Point de non-retour ? |
|---|---|---|---|
| `DuelStarted` | ouvre le combat, fin du déplacement, action du tour | non (public) | oui (l'autre réagit) |
| `DuelAttended` | défense choisie | non | oui |
| `RoundOrderTokenFlipped { player }` | jeton retourné | non | non (suit `DuelAttended`) |
| `DuelAttackDeclared` | attaque figée, étape de parade | non (cartes jouées publiques) | oui |
| `DuelPassed` | passe, rôles échangés | non | oui |
| `DuelBlockDeclared` | dégâts restants, étape d'assignation | non | oui |
| `DuelDamageAssigned` | dégâts restants diminués | non | non |
| `ArtifactStolen` | l'artefact passe dans la défausse de l'attaquant | non | non |
| `PlayerPushedBack` | figurine déplacée, sans provoquer | non | non |
| `DuelDamageEnded` | rôles échangés | non | oui |
| `DuelPhaseEnded` | phase de mêlée, l'agresseur attaque | non | oui |
| `DuelEnded { winner }` | combat fini ; `FameGained`, `KeepTaken`, `HeroWithdrew` (nul) à la suite | non | oui |
| `RoundOrderTokenFlippedBack { player }` | à la place de son `TurnStarted` : jeton remis, tour passé | non | oui |

Noms indicatifs : l'implémentation réutilise un événement existant quand il convient (`WoundsTaken`,
`UnitWounded`, `KnockedOut`, `FameGained`, `KeepTaken`, `HeroWithdrew`) et le signale dans la PR. Les événements
nouveaux s'ajoutent à l'énumération : changement compatible, empreinte du format régénérée (spec #52, C12).

## Comportements attendus

**Départ et préconditions.** État posé (ADR 0006) : le hasard ne réunit pas deux héros sur une case à point
nommé. Conquête éclair à 2, Arythea (A) puis Norowas (B), tactiques choisies, ordre du tour A puis B ; les tests
posent les figurines, les mains et les unités par des événements (`HeroFigurePlaced`, `CardDrawn`,
`UnitRecruited`…), jamais ce qu'un cas vérifie. Pas d'essai sur graines : aucune précondition ne dépend du tirage.
Cartes de ces héros vérifiées (`content/heroes.ron`) : Arythea a une Rage, Détermination, deux Célérité, Polyvalence
(pas de seconde Rage) ; Norowas a Rage, Détermination, Célérité, Concentration, Rajeunissement (pas de Tranquillité).

**Parcours** (`parcours_combat_entre_joueurs.rs`, indicatif) : P1 A finit sur B (plaine) → P2 A attaque → P3 B
choisit sa défense → P4 phase à distance, B puis A, deux passes → P5 mêlée, A puis B → P6 issue → P7 fin du tour
de B (complet) puis de A → P8 tour de B passé.

### Quand on peut attaquer

- **C1** — En Conquête éclair, A finit son déplacement sur la plaine de B : « attaquer B » est légal, et « finir le
  tour » ne l'est plus (`must_attack_player_on_his_space`) — MKUE p. 6, 6.b.
- **C2** — A peut encore repartir de la case de B, puis finir son tour ailleurs (`can_move_on_from_player`) — p. 7,
  8.a.
- **C3** — Attaquer produit `DuelStarted` avec la case d'avant comme case de départ ; le déplacement est fini, plus
  d'autre action (`attack_starts_duel_and_ends_movement`) — p. 7, 8.c.
- **C4** — Première reconnaissance à 2 : comme aujourd'hui, pas d'attaque, retraite forcée (spec #191, test
  `stopping_on_other_player_forces_withdrawal`, inchangé) — p. 18.
- **C5** — B dans sa forteresse conquise (Conquête éclair) : A y entre, Réputation −1, déplacement fini, attaque
  obligatoire (`entering_present_owners_keep_attacks_him`) — p. 8, 1.a.

### Défense

- **C6** — Après `DuelStarted`, c'est à B de décider ; il peut piller le village où il est, puis choisir
  (`defender_may_plunder_before_choosing`) — p. 12, 3. Ce qu'il a fait à son tour précédent n'y change rien
  (issue #540, `defender_may_plunder_whatever_his_previous_turn`).
- **C7** — Défense complète : jeton retourné, un dé de la Source permis, ses compétences utilisables
  (`full_defense_flips_token_and_allows_die_and_skills`) — p. 12, 3.a.
- **C8** — Défense complète sur une clairière magique : jeton de mana du début du tour (or de jour)
  (`full_defense_gets_glade_token`) — p. 12, 3.a.
- **C9** — Défense partielle : aucun dé de la Source ni compétence sauf Motivation (Motivation de Norowas : piocher
  2 cartes, jeton blanc), cristaux utilisables (`partial_defense_forbids_die_and_skills_but_motivation`) — p. 12,
  3.b ; Compendium, *PvP* S3.
- **C10** — Pas d'annonce de fin de manche pour le défenseur pendant le combat, même deck vide
  (`defender_cannot_announce_end_of_round`) — p. 12, 3 ; FAQ p2.

### Phase à distance

- **C11** — B (défenseur) attaque le premier : Célérité renforcée (Attaque à distance 3, payée d'un mana blanc),
  validée ; A pare avec Détermination (Parade 2) : total 2, l'attaque baisse de 1 : 2 dégâts
  (`ranged_block_counts_half`) — p. 12, 4.c.
- **C12** — Les 2 dégâts sur Arythea (armure 2 au niveau 1) : une Blessure dans la main de A
  (`damage_equal_to_armor_wounds_hero`) — p. 12, 5.b.
- **C13** — Une carte de côté n'est pas jouable dans cette phase ; une Attaque de mêlée non plus
  (`no_sideways_nor_melee_in_ranged_phase`) — p. 12, 3.b.
- **C14** — Parade des Gardes d'Utem (`SwiftBlock(4)`) contre une Attaque à distance 3 : compte en entier, 0 dégât
  (`swift_block_counts_fully_at_range`) — p. 12, note de 4.c.
- **C15** — B dans sa forteresse : à distance, l'Attaque à distance de A n'est pas jouable, l'Attaque de siège
  oui (Polyvalence renforcée : Attaque de siège 2) ; B attaquant A n'a pas cette limite (`fortified_defender_only_siege_from_aggressor`) — p. 12, 3.a.
- **C16** — Deux passes de suite : phase de mêlée, A (agresseur) attaque le premier
  (`two_passes_end_ranged_phase`) — p. 12, 6 ; p. 13, 1.a.

### Phase de mêlée

- **C17** — Une carte de côté y vaut Attaque physique 1 et rend l'attaque physique
  (`sideways_adds_physical_one_in_melee`) — p. 13, 1.c.
- **C18** — Polyvalence renforcée d'Arythea (Attaque de feu 3) contre la Parade de glace 4 des Golems gardiens
  (mana bleu) : efficace, l'attaque tombe à 0 ; contre une Parade 4 physique (Rage et Détermination de base, 2 + 2) : inefficace,
  elle compte 2, l'attaque tombe à 1
  (`melee_block_counts_fully`) — p. 13, 1.d ; p. 12, 4.a.
- **C19** — Attaque de feu 3 plus Attaque 2 physique : une Parade de glace compte en plein, une Parade de feu aussi
  (efficace contre le physique) (`block_efficient_against_one_element`) — p. 12, 4.a ; Compendium, *PvP* S11.
- **C20** — Golems gardiens (armure 3, résistance physique) visés par une attaque physique : 6 dégâts pour les
  blesser ; une fois blessés, ils ne sont plus des cibles (`resistant_unit_needs_double_armor`) — p. 12, 5.a.
- **C21** — Plusieurs Blessures au héros dans une attaque : 6 dégâts, armure 2 : 3 Blessures
  (`hero_can_be_wounded_several_times`) — p. 12, 5.b.
- **C22** — Les Blessures reçues dans tout le combat atteignent la limite de main : assommé, cartes autres que
  Blessures défaussées (`knocked_out_in_duel`) — p. 12, 5.b ; spec 034.
- **C23** — Voler l'Anneau de rubis de la défausse de B : 5 dégâts, l'anneau va dans la défausse de A ; une
  bannière de protection sur une unité non blessée ne se vole pas, sur une unité blessée par cette attaque oui
  (`steal_artifact_for_five`) — p. 13, 2.a.
- **C24** — Repousser B sur une plaine voisine sécurisée : 2 dégâts de jour ; une forêt coûte 3 de jour, 5 de nuit ;
  ni lac, ni case d'un autre joueur, ni site fortifié non conquis ; le combat finit, sans provoquer d'ennemi
  (`push_back_costs_unmodified_move`) — p. 13, 2.b.
- **C25** — Dégâts laissés : l'attaquant finit l'assignation avec des points restants, perdus ; il doit les laisser
  si aucune cible n'est assez faible (`unassigned_damage_is_lost`) — p. 12, 5.c.

### Issue et après

- **C26** — A (niveau 1) repousse B (niveau 3) : A gagne 1 + 2 × 2 = 5 Gloire ; à niveau égal et moins de Gloire,
  1 ; sinon 0 (`winner_fame_by_level_and_fame`) — p. 13, 1.
- **C27** — Deux passes de suite en mêlée : nul, pas de Gloire, A revient sur sa case de départ, sans retraite
  forcée (`draw_sends_aggressor_back`) — p. 13, 2.a.
- **C28** — B repoussé de sa forteresse : le Bouclier de A remplace le sien, le bonus de limite de main change de
  mains (`aggressor_takes_keep_when_owner_pushed`) — Compendium, *PvP* S6.
- **C29** — Défense complète : après le combat, B joue Rajeunissement (Soin 1), puis sa fin de tour (dé rendu,
  pioche jusqu'à sa limite) ; la main revient à A, qui finit son tour ; le tour suivant n'est pas celui de B
  (`full_defender_ends_turn_then_aggressor`) — p. 12, 3.a.
- **C30** — Défense partielle : le combat fini, la main revient aussitôt à A ; B garde ses cartes jouées dans sa
  zone de jeu et ne pioche pas ; à son prochain tour, il les a encore, et la fin de ce tour les défausse
  (`partial_defender_keeps_play_area_until_next_turn`) — p. 12, 3.b. Ces cartes ne commencent pas ce tour : deck vide,
  B peut annoncer la fin de la manche, et le doit sans carte en main
  (`cards_played_in_partial_defense_still_allow_the_announcement`). Le tour échangé contre l'annonce (p. 6, 3 et 4), ou
  passé parce qu'un autre a annoncé (p. 6, 3.d), finit aussitôt : les cartes vont dans la défausse ; les points, les
  jetons de mana et les effets « jusqu'à la fin du tour » sont perdus (`announcement_clears_the_partial_defense`,
  `partial_defender_without_cards_forfeits_his_last_turn`). Sans les étapes de fin du tour (Compendium, *End of Round*
  S1) : un dé mis sur une couleur pendant la défense reste pris jusqu'à la nouvelle Source
  (`die_set_in_partial_defense_waits_for_the_new_source`) — issue #536. Aucune règle du tour suivant ne les compte
  (issue #540) : ni le tour minimum (p. 6, 5.a ; `cards_played_in_partial_defense_do_not_fill_the_minimum_turn`), ni les
  options d'avant le tour, pillage et Méditation nocturne, toujours permises même si la défense a dépensé du mana
  (Compendium, *Turn Start* S1 ; `partial_defender_may_plunder_before_his_next_turn`,
  `partial_defender_may_meditate_before_his_next_turn`), ni la main de Blessures, qui ne permet que le repos
  (Compendium, *Resting* S4 ; `partial_defender_with_only_wounds_can_only_rest`), ni une seconde attaque subie avant ce
  tour (`second_attack_ignores_cards_of_the_first_defense`). Seule Euphorie cristalline se reprend encore depuis la zone
  de jeu. À l'écran : `turn_after_partial_defense_starts_afresh_on_screen`.
- **C31** — Au tour de B, jeton retourné : `RoundOrderTokenFlippedBack`, aucune action, le tour passe au suivant ;
  pas d'annonce de fin de manche même deck vide (`flipped_token_skips_next_turn`) — p. 6, 2.
- **C32** — Jeton retourné : B ne peut pas être attaqué ; A qui finit sur lui fait une retraite forcée
  (`flipped_defender_cannot_be_attacked`) — p. 12, 1.d ; p. 7, 8.e.
- **C33** — Points de non-retour : après `DuelAttackDeclared` de B, A ne peut revenir en arrière que dans sa
  parade ; B ne peut pas revenir avant sa validation (`duel_steps_block_undo`) — MKUE p. 5, 2.
- **C34** — La vue montre le combat à chacun : phase, attaquant, points de l'attaque par élément, parade et
  réduction, dégâts restants, cibles avec leur coût (héros, unités, artefacts volables, cases où repousser), jeton
  retourné dans `OpponentView` (`view_shows_duel`) — section Information cachée.

### Écran (fil 2)

- **C35** — Sur la case d'un autre, le bouton « Attaquer Léa » remplace « Finir le tour » (`attack_button_on_player_space`).
- **C36** — Le défenseur voit le choix de défense, avec l'aide de chaque option ; la défense complète est grisée
  sans carte autre qu'une Blessure, avec la raison (`attendance_choice_shows_options`).
- **C37** — La fenêtre de combat entre joueurs a pour titre « Combat contre Léa » et montre la phase et l'étape
  (« Léa attaque », « Sam pare », « Léa assigne les dégâts ») (`duel_window_title_and_step`).
- **C38** — L'attaque en cours montre ses points par élément et sa sorte, la parade sa réduction (« Parade 5 ÷ 2 =
  2 » à distance, « Parade 5 = 5 » en mêlée) (`duel_window_shows_reduction`).
- **C39** — À l'assignation, un bouton par cible avec son coût, grisé s'il dépasse les dégâts restants ; « Terminer
  (2 perdus) » (`duel_damage_buttons_with_cost`).
- **C40** — Forteresse : la ligne « Fortifié : seulement des attaques de siège » (`duel_siege_only_line`).
- **C41** — L'historique du combat nomme chaque attaque, parade, dégât, vol, repousser et l'issue
  (`duel_history_lines`).
- **C42** — L'encart de l'ordre du tour d'un joueur au jeton retourné porte « Jeton retourné : passe son prochain
  tour » (`turn_order_card_shows_flipped_token`).
- **C43** — Le bandeau de passage s'affiche à chaque changement de joueur pendant le combat (spec #192, comme
  aujourd'hui puisque le joueur de l'écran est celui qui décide) (`hand_over_between_duel_steps`).
- **C44** — Fiches de Conquête éclair et totale : la ligne « Pas de combat entre joueurs pour l'instant… » devient
  la règle du combat entre joueurs (`scenario.blitz_conquest.special_rules`, `scenario.full_conquest.special_rules`).

### Tests existants touchés

Cherchés à la rédaction (`grep` sur `other_player_on`, `EndTurn` sur la case d'un autre, `special_rules`) :

- `crates/arcanum-core/tests/conquetes.rs`, `ending_on_another_player_outside_a_city_withdraws` (spec #193, L4) :
  en Conquête éclair, finir sur un autre n'oblige plus à se retirer mais à attaquer. Le test passe sur un cas où le
  combat est interdit (jeton de l'autre retourné, C32) et garde son nom de comportement.
- `crates/arcanum-core/tests/multijoueur.rs`, `entering_present_owners_keep_refused` (spec #191, L7) : inchangé,
  la partie est une Première reconnaissance.
- `crates/arcanum-ui/tests/conquetes.rs`, `full_conquest_sheet_lists_rules` (ligne 142) : compare au catalogue,
  inchangé.
- Tout test qui énumère les actions légales sur la case d'un autre en Conquête éclair ou totale : aucun trouvé
  hors du premier.

## Cas limites et refus

- **L1** — Finir le tour sur la case d'un autre, combat permis, sans l'attaquer : refusé.
- **L2** — Attaquer après l'annonce de fin de manche, ou pendant les derniers tours de la partie : pas d'action ;
  retraite forcée en fin de tour (p. 12, 1.c ; p. 7, 8.e).
- **L3** — Attaquer un joueur au jeton retourné : refusé (C32).
- **L4** — Attaquer sur le portail ou dans une cité conquise : pas d'action (plusieurs figurines, spec #191, #193).
- **L5** — Attaquer après une autre action (interaction, combat, défi) : impossible, déjà le cas (spec #191, pas
  d'action sur la case d'un autre ; une action finit le déplacement).
- **L6** — Piller après avoir choisi sa défense : refusé.
- **L7** — Défense complète avec une main de Blessures seulement : refusée.
- **L8** — Défenseur partiel : dé de la Source, compétence autre que Motivation : refusés.
- **L9** — Effet qui vise un ennemi, l'empêche d'attaquer, saute parade et dégâts ou compte les ennemis : pas
  jouable (D1, issue #228).
- **L10** — Effet de soin ou carte de soin pendant le combat, ou après pour un défenseur partiel : refusé (p. 12,
  3.b ; Compendium, *PvP* Q1).
- **L11** — Jouer une carte quand ce n'est pas son étape (pareur pendant l'attaque, attaquant pendant la parade) :
  refusé.
- **L12** — Valider une attaque à 0 point, ou passer avec des points d'attaque en cours : refusés.
- **L13** — Voler ou repousser en phase à distance : refusés (p. 12, 5 ; p. 13, 2).
- **L14** — Assigner plus que les dégâts restants ; blesser une unité déjà blessée : refusés (p. 12, 5.a et 5.c).
- **L15** (issues #504 et #533) — Sans carte en main ni dans le deck au début du tour, le joueur ne peut qu'annoncer la fin de la
  manche (p. 6, 3.b et 4 ; spec 023, *Tour commencé*) : ni attaque (`no_attack_when_end_of_round_must_be_announced`), ni
  entrée dans la forteresse de l'autre ou sur sa case
  (`no_entry_into_present_owners_keep_when_end_of_round_must_be_announced`). Si la dernière carte est partie pendant le tour
  (bannière assignée, Blessure soignée), l'attaque reste permise (`last_card_assigned_still_attacks`).
- **L16** (issue #504) — Plus de carte en cours de tour : le joueur peut finir son tour
  (`last_card_assigned_still_ends_turn`, `last_wound_healed_still_ends_turn`), et aussi chaque fois que l'annonce n'est
  plus permise : après un combat entre joueurs (`out_of_cards_after_duel_still_ends_turn`), après une interaction
  (`out_of_cards_during_interaction_still_ends_turn`), à la fin d'un assaut coopératif
  (`participant_out_of_cards_still_ends_turn`) et dans le dernier tour d'une manche déjà annoncée
  (`out_of_cards_in_last_turn_of_round_still_ends_turn`).
- **L17** (issue #533) — Arrivé sur la case d'un autre héros par une unité ou une compétence, sans carte jouée : son tour est
  commencé, il ne peut plus annoncer la fin de la manche (spec 023) ; il l'attaque ou finit son tour (p. 6, 6.b ;
  `no_announcement_from_another_heros_space`).

## Information cachée

La main de l'autre reste cachée (spec #191). Les cartes jouées, les unités, les points de l'attaque et de la
parade, les dégâts et les cibles sont publics. Champs ajoutés à la vue :

- `PlayerView::duel: Option<DuelView>` : agresseur, défenseur, case, défense choisie, phase, étape, attaquant,
  points de l'attaque validée par élément et sorte, siège seul ou non, parade (efficace, inefficace, total,
  réduction), dégâts restants, cibles (`DuelTargetView` : héros, unité, artefact volable, case où repousser, avec
  leur coût et si elles sont abordables), passes de suite, historique (`DuelRecord`), issue (C34).
- `PlayerView::round_order_flipped` et `OpponentView::round_order_flipped` (C34, C42).

## Libellés (i18n)

Nouvelles clés (groupe `duel`, sauf mention) ; les paramètres `{name}` sont des noms de joueur (spec #192,
« Joueur n » sans nom) :

| Clé | fr | en |
|---|---|---|
| `duel.attack_player` | Attaquer {name} | Attack {name} |
| `duel.title` | Combat contre {name} | Fight against {name} |
| `duel.attacked` | {name} vous attaque | {name} attacks you |
| `duel.full` | Défense complète | Full defense |
| `duel.full_hint` | Vous jouez votre prochain tour maintenant : un dé de la Source, vos compétences, puis soins et fin du tour. Ce tour-là sera passé. | You play your next turn now: one Source die, your skills, then healing and end of turn. That turn will be skipped. |
| `duel.full_refused` | Il faut une carte autre qu'une Blessure en main. | You need a non-Wound card in hand. |
| `duel.partial` | Défense partielle | Partial defense |
| `duel.partial_hint` | Sans dé de la Source ni compétence, sauf Motivation ; ni soin ni pioche après. Vous jouerez votre prochain tour. | No Source die nor skill, except Motivation; no healing nor drawing afterwards. You will play your next turn. |
| `duel.phase.ranged` | Attaques à distance et de siège | Ranged and siege attacks |
| `duel.phase.melee` | Attaques de mêlée | Melee attacks |
| `duel.step.attack` | {name} attaque | {name} attacks |
| `duel.step.block` | {name} pare | {name} blocks |
| `duel.step.damage` | {name} assigne les dégâts | {name} assigns damage |
| `duel.pass` | Passer | Pass |
| `duel.no_block` | Ne pas parer | Do not block |
| `duel.siege_only` | Fortifié : seulement des attaques de siège | Fortified: siege attacks only |
| `duel.reduction_ranged` | Parade {block} ÷ 2 = {reduction} | Block {block} ÷ 2 = {reduction} |
| `duel.reduction_melee` | Parade {block} = {reduction} | Block {block} = {reduction} |
| `duel.damage_left` | Dégâts à assigner : {damage} | Damage to assign: {damage} |
| `duel.target_hero` | Blesser {name} ({cost}) | Wound {name} ({cost}) |
| `duel.target_unit` | Blesser {unit} ({cost}) | Wound {unit} ({cost}) |
| `duel.steal` | Voler {artifact} (5) | Steal {artifact} (5) |
| `duel.push` | Repousser : {terrain} ({cost}) | Push back: {terrain} ({cost}) |
| `duel.end_damage` | Terminer ({left} perdu(s)) | Finish ({left} lost) |
| `duel.history.attack` | {name} : {cards}, {total} | {name}: {cards}, {total} |
| `duel.history.block` | {name} pare : {total}, reste {damage} | {name} blocks: {total}, {damage} left |
| `duel.history.pass` | {name} passe | {name} passes |
| `duel.history.wound` | {target} : 1 Blessure | {target}: 1 Wound |
| `duel.history.steal` | {name} vole {artifact} | {name} steals {artifact} |
| `duel.history.push` | Repoussé : {name} | Pushed back: {name} |
| `duel.outcome.win` | {name} l'emporte, +{fame} gloire | {name} wins, +{fame} fame |
| `duel.outcome.draw` | Nul : {name} revient sur sa case de départ | Draw: {name} goes back to their starting space |
| `turn_order.flipped` | Jeton retourné : passe son prochain tour | Token flipped: skips their next turn |
| `turn.skipped` | {name} passe son tour (défense complète) | {name} skips this turn (full defense) |

Textes remplacés : la dernière ligne de `scenario.blitz_conquest.special_rules` et de
`scenario.full_conquest.special_rules` (« Pas de combat entre joueurs pour l'instant : finir sur la case d'un
autre oblige à se retirer. ») devient « Finir sur la case d'un autre, hors cité et portail, oblige à l'attaquer. »
/ « Ending on another player's space, outside cities and the portal, means attacking them. »

Réutilisés, relus dans `assets/i18n/fr.json` de `main` : `combat.resolve_attack` (« Valider l'attaque »),
`combat.resolve_block` (« Valider la parade »), `combat.knocked_out` (« Assommé : {limit} Blessures reçues dans
ce combat. », avec `{limit}` = 5 : « Assommé : 5 Blessures reçues dans ce combat. »), `combat.show_board`,
`combat.back`, `hand_over.*` (spec #192).

Polices : aucun caractère nouveau ; « ÷ » est déjà dessiné (`combat.calculation`, spec 032).

## Interface

- **Bouton « Attaquer Léa »** dans la barre d'actions du plateau sur la case d'un autre, à la place de « Finir le
  tour » (C35, actions légales). Placement : vérification à l'œil.
- **Choix de défense** (C36, `PlayerView::duel`, actions légales) : une fenêtre « Léa vous attaque », deux boutons
  avec leur aide, le bouton de pillage au-dessus s'il est légal.
- **Fenêtre de combat entre joueurs** (C37 à C41, `PlayerView::duel`) : la fenêtre de combat existante, en deux
  colonnes (agresseur, défenseur) avec portrait, armure, unités (armure, résistances, blessées) ; au centre la
  phase, l'étape, l'attaque et la parade en cours, la ligne de réduction, les dégâts restants et les boutons de
  cibles ; les cartes se jouent depuis la main comme en combat. Mise en page : vérification à l'œil.
- **Encart de l'ordre du tour** (C42, `OpponentView::round_order_flipped`).
- **Bandeau de passage** à chaque changement de joueur (C43, spec #192).

**Parties préparées** (`docs/verification-manuelle.md`), chacune en Conquête éclair à 2 :

- `duel-attaque` : A à côté de B, Mouvement en main ; on vérifie le bouton « Attaquer Sam », le bandeau puis le
  choix de défense de B.
- `duel-distance` : combat engagé, défense complète choisie, B à l'attaque avec Célérité ; on vérifie la parade à
  moitié et l'assignation sur le héros.
- `duel-melee` : en mêlée, A à l'assignation avec 8 dégâts, B avec Golems gardiens, Anneau de rubis en défausse,
  une plaine et une forêt voisines ; on vérifie les coûts, le vol, le repousser et l'issue.
- `duel-forteresse` : B dans sa forteresse, phase à distance, A attaquant ; on vérifie la ligne du siège seul.

### Raccourcis clavier

Entrée valide l'attaque ou la parade en cours dans la fenêtre de combat entre joueurs, comme en combat (spec 031,
`docs/raccourcis.md`) ; sinon aucun.

## Hors périmètre

- Effets spéciaux qui visent un ennemi, l'annulent ou comptent les ennemis (p. 13, *Special Combat Effects* 2, 4,
  5) : issue #228 (D1).
- Combat entre joueurs en Première reconnaissance « si on s'est mis d'accord » (p. 18), variante p. 16.
- Combat interactif (MKUE p. 17), compétences interactives et sorts compétitifs (issue #206), assaut coopératif
  de cité (p. 13 ; Epic #196), équipes (p. 15).
- Effets du pareur pendant l'assignation (Compendium, *PvP* Q1, 3.d : Endurci au combat…).
- IA qui attaque un héros proche (v0.6.0, Epic #199).

## Questions ouvertes

Aucune.

## Décisions (Mathieu, 2026-12-09)

- **D1 — Effets spéciaux contre un joueur** (ancienne Q1) : non jouables dans ce combat ; traités dans un fil à
  part, issue #228.
- **D2 — Ordre de fin après le combat** (ancienne Q2) : le défenseur en défense complète finit son tour d'abord,
  puis l'agresseur, dont la fin de tour passe la main au suivant. Raison : la fin de tour de l'agresseur garde son
  enchaînement actuel ; pour les règles, chacun rend son dé avant le tour suivant (ordre du Compendium, *PvP* Q1,
  4 et 5 : usage de joueurs, non officiel).

## Vérification manuelle (fil 2, 2026-12-10)

Parties préparées `duel-attaque`, `duel-distance`, `duel-melee`, `duel-forteresse` (`docs/verification-manuelle.md`), captures
`i194-*` dans les fichiers du projet : bouton « Attaquer Sam » (C35), fenêtre « Léa vous attaque » (C36), fenêtre du combat
avec phase, étape, « Parade 2 ÷ 2 = 1 », cibles et « Terminer (2 perdu(s)) » (C37 à C39), ligne du siège seul (C40), historique
et « Léa l'emporte, +0 gloire » (C41), « Jeton retourné » dans l'encart (C42), bandeau de passage à chaque changement (C43).

Écarts de l'implémentation, sans changement de comportement : `DuelRecord::Ended` porte la Gloire du vainqueur, pour la ligne
de l'issue (la vue n'en avait pas) ; l'attaque de l'historique se nomme par ses éléments (« Sam : Attaque à distance 3, 3 ») :
`DuelRecord::Attack` ne garde pas les cartes jouées ; une fois le combat fini, l'étape laisse place à l'issue.

