# #228 — Combat entre joueurs : effets spéciaux visant un ennemi

- Statut : validée (Mathieu, 2026-12-10)
- Issue : #228 (Epic #30, milestone v0.4.0)
- Dépend de : spec #194 (combat entre joueurs, D1 et L9), 053 (unités qui visent un ennemi), 054 (sorts qui visent
  un ennemi, parade réussie), 055 (bannières), 057 (Ailes de la nuit), 058 (Botte secrète)
- Livret : MKUE p. 13, *Special Combat Effects* 1 à 5 ; Compendium, *Player versus Player Combat* O8, S9 (`08-pvp.md`),
  *Counterattack* S3, *Call to Arms* S12, *Combat* S10
- Crates touchées : arcanum-core, arcanum-persistance (empreinte du format), arcanum-i18n (libellés), arcanum-ui
- Implémentation en deux fils (moteur et écran à la fois : Effort relevé de Medium à High) : **fil 1** moteur et
  persistance (C1 à C27, L1 à L10) ; **fil 2** libellés, écran, parties préparées, vérification à l'œil et docs
  (C28 à C32).

## Objectif

Dans un combat entre joueurs, les cartes, unités et compétences qui visent un ennemi deviennent jouables : elles
visent une unité non blessée de l'autre joueur, jamais son héros. On peut ainsi baisser l'armure d'une unité, lui
ôter ses résistances, la blesser d'un « détruire », ou annuler sa part d'une attaque en parant. La spec #194 les
refusait toutes (L9).

## Règles

**Viser une unité** (MKUE p. 13, *Special Combat Effects* 2)

- **Cible** (2) : une unité non blessée de l'autre joueur, jamais son héros, jamais une unité de son propre camp.
  Un effet « tous les ennemis » touche toutes les unités non blessées de l'autre. Sans unité à viser, l'effet qui
  vise un ennemi n'est pas jouable ; un effet « tous les ennemis » reste jouable s'il apporte autre chose (points,
  fortifications ignorées : Démolition, déjà jouable, spec #194, test `demolish_played_mid_exchange_lifts_siege_only`).
- **Couleur** (2.a, 2.b) : l'effet d'une carte rouge, ou d'une capacité d'unité payée en mana rouge, ne touche pas
  une unité qui résiste au Feu ; de même bleu et Glace. Les résistances comptent celles de la bannière
  (`banner_resistances` : Bannière de protection). Comme contre un ennemi (spec 054, Frisson et Démolition).
- **Détruire** (2.c) : l'unité visée reçoit une Blessure, sans dépenser de dégâts.
- **Armure** (2.d) : jamais sous 1. L'armure qui compte est celle du coût des dégâts de la spec #194 (bannière
  comprise), réduite, puis doublée si l'unité résiste à un élément de l'attaque.
- **Durée** (3) : ce qui change une unité (armure, résistances, fortification) vaut jusqu'à la fin du combat entre
  joueurs, même pour un effet écrit « jusqu'à la fin du tour ».

**Unité fortifiée** (Compendium, *Combat* S10, « by extension » ; D1)

- Une unité du défenseur est **fortifiée** quand le défenseur est sur un site fortifié et que les fortifications
  ne sont pas ignorées : exactement quand l'agresseur n'a que le siège à distance (`DuelPart::siege_only`, spec
  #194, MKUE p. 12, 3.a). Cela sert à Tremblement de terre (−6 au lieu de −3), aux Illusionnistes (seulement une
  unité non fortifiée) et à l'Exposition (perdre ses fortifications). Une unité de l'agresseur n'est jamais
  fortifiée.

**Parade : l'ennemi paré** (2.e ; Compendium, *Counterattack* S3)

- Un effet de parade qui touche « l'ennemi paré » vise une unité qui a contribué à l'attaque parée. Sans telle
  unité, la parade se joue pour ses points et cette partie de l'effet ne fait rien.
- Un effet déclenché par une **parade réussie** ne vaut que si la parade ramène l'attaque à 0 (dégâts restants
  nuls après `DeclareDuelBlock`).

**Nombre d'ennemis** (2.f ; Compendium, *Call to Arms* S12)

- Il vaut : les unités de l'autre disponibles et non blessées, plus celles qui contribuent à l'attaque ou à la
  parade en cours, plus 1 pour son héros. En attaquant, aucune parade n'est encore en cours : seules ses unités
  disponibles et non blessées, plus 1. Une unité de l'offre activée par Appel aux armes compte comme les autres.

**Empêcher d'attaquer** (4 ; D2)

- Ne se joue que dans sa propre étape de parade. On choisit une unité qui a contribué à l'attaque en cours ; sa
  contribution est retirée de l'attaque, par élément et par sorte ; elle reste épuisée. La part du héros (cartes,
  compétences) ne s'annule jamais ainsi. Une unité ne s'annule qu'une fois par attaque.
- **Contribution d'une unité** : ce que son activation a ajouté à l'attaque, bonus compris (Bannière de gloire,
  effets en cours), tel que l'attaque l'a compté.
- Un effet qui ajoute autre chose (Frisson : perte de la résistance au Feu ; Frisson fatal, Glaceurs d'Amotep :
  Armure −) l'applique à la même unité.

**Sauter parade et dégâts** (5) : aucune carte du contenu ne le fait (la Bannière de peur et les Ailes de la nuit
sont codées dans leur version *Lost Legion*, « n'attaquent pas »). Hors périmètre.

**Les effets du contenu**, un par ligne, avec ce que la spec en fait (texte : `../mage-knight/docs/regles/cartes/`) :

| Effet | Code | Contre un joueur |
|---|---|---|
| Exposition (Attaque à distance 2 ; l'ennemi visé perd fortifications et résistances) | `OnTargetEnemy(LosesFortifications)`, `OnTargetEnemy(LosesResistances)` | une unité : plus fortifiée, plus de résistances |
| Exposition de masse (Attaque à distance 3 ; les ennemis perdent leurs fortifications, ou leurs résistances) | `OnAllEnemies(…)` | toutes les unités ; l'option fortifications lève aussi le siège seul (D3) |
| Secousse (un ennemi Armure −3, ou tous −2, min. 1) | `OnTargetEnemy` / `OnAllEnemies(ArmorReduction)` | une unité −3, ou toutes −2 |
| Tremblement de terre (−3, ou −6 s'il est fortifié ; tous −2, ou −4 les fortifiés) | `…ByFortification` | « fortifié » selon la règle ci-dessus |
| Démolition (fortifications des sites ignorées ; les ennemis Armure −1) | `IgnoreSiteFortifications`, `OnAllEnemies` | toutes les unités −1, sauf résistantes au Feu (rouge) |
| Désintégration (en phase d'attaque : détruire un ennemi ; les autres Armure −1) | `DestroyEnemy`, `OnAllEnemies` | en mêlée : une Blessure à une unité, les autres −1 ; jamais une résistante au Feu |
| Tourbillon (l'ennemi visé n'attaque pas) | `OnTargetEnemy(DoesNotAttack)` | en parant : annule la contribution d'une unité |
| Tornade (en phase d'attaque : détruire l'ennemi visé) | `DestroyEnemy` | en mêlée seulement (Compendium, *PvP* S9) : une Blessure à une unité |
| Frisson (n'attaque pas ; perd la résistance au Feu) | `OnTargetEnemy(DoesNotAttack)`, `…LosesResistance(Fire)` | en parant : annule et ôte la résistance au Feu ; jamais une résistante à la Glace |
| Frisson fatal (n'attaque pas ; Armure −4, min. 1) | `OnTargetEnemy(DoesNotAttack)`, `…ArmorReduction` | en parant : annule et −4 ; jamais une résistante à la Glace |
| Ailes de la nuit (l'ennemi visé n'attaque pas ; d'autres pour 1, 2… Mouvement) | `DoesNotAttackPerMove` | en parant : annule une unité, d'autres pour du Mouvement, comme contre des ennemis |
| Bouclier de glace renforcé (Parade de glace 3 ; l'ennemi paré Armure −3, min. 1) | `OnEnemy(ArmorReduction)` | −3 à une unité qui a contribué (2.e) ; jamais une résistante à la Glace |
| Bouclier ardent (Parade de feu 4 ; parade réussie : Attaque de feu 4 en phase d'attaque) | `DeferredAttack` | parade réussie (attaque à 0) : Attaque de feu 4 à ajouter à une de ses attaques de mêlée de ce combat (`UseDeferredAttack`) |
| Bouclier explosif (Parade de feu 4 ; parade réussie : détruire l'ennemi paré) | `DestroyBlockedEnemy` | parade réussie : une Blessure à une unité qui a contribué, choisie en jouant le sort ; jamais une résistante au Feu |
| Déluge de flammes (Attaque de feu 5 ou Parade de feu 7, +2 par ennemi affronté) | `AttackPerEnemy`, `BlockPerEnemy` | +2 par « ennemi » selon 2.f |
| Endurance givrée renforcée (Parade de glace 5, +1 par capacité ou couleur de l'ennemi paré, **ou par mana dépensé par un adversaire pendant l'attaque**, version *Lost Legion*) | `IceBlockPerAbility` | +1 par mana payé par l'attaquant pour l'attaque parée (D4) ; remplace le 0 de la spec #194 |
| Épée de justice renforcée (physique doublé en phase d'attaque ; les ennemis perdent la résistance physique ; Gloire +1 par ennemi vaincu) | `OnAllEnemies(LosesResistance(Physical))`, `FamePerEnemyDefeated` | toutes les unités perdent la résistance physique ; aucune Gloire (une unité blessée n'est pas vaincue) |
| Bannière de peur, de base (épuiser l'unité qui la porte : annuler une attaque ennemie, Gloire +1) | `AssignBanner`, Bannière de peur | en parant : annule la contribution d'une unité, Gloire +1 |
| Bannière de peur renforcée (jusqu'à 3 ennemis n'attaquent pas) | `CancelAttacks(3)` | en parant : annule jusqu'à 3 unités |
| Illusionnistes (mana blanc : un ennemi non fortifié n'attaque pas) | `OnUnfortifiedEnemy(DoesNotAttack)` | en parant : annule une unité non fortifiée |
| Glaceurs d'Amotep (mana bleu : l'ennemi visé n'attaque pas, Armure −3, min. 1) | `OnEnemy(DoesNotAttack)`, `OnEnemy(ArmorReduction)` | en parant : annule et −3 ; jamais une résistante à la Glace |
| Botte secrète (Tovak, compétence : l'ennemi visé Armure −1 par résistance, min. 1) | `ResistanceBreak` | une unité ; pas en défense partielle (compétence, spec #194) |

Aucune autre compétence, tactique ni carte du contenu ne vise un ennemi (recherche dans `content/*.ron`).

## Modèle

Termes du glossaire (ajoutés par cette PR) : **contribution d'une unité**, **unité fortifiée** (combat entre
joueurs). Déjà là : combat entre joueurs, attaquant, pareur, agresseur, défenseur.

Données nouvelles dans l'état, en mots (dans `GameState::duel`) :

- **Changements des unités** : pour chaque unité visée, sa réduction d'armure (cumulée), ses résistances perdues
  (toutes, ou une), sa fortification perdue. Effacés à la fin du combat.
- **Contributions de l'attaque en cours** : pour chaque unité activée dans l'attaque validée, ses points par
  élément et par sorte, et si elle a été annulée.
- **Mana de l'attaque en cours** : le nombre de mana payés par l'attaquant pour ses cartes, unités et compétences
  depuis le début de l'attaque (jetons, dés, cristaux, mana des anneaux).
- **Cible d'un effet** : une unité de l'autre joueur, à côté de la cible ennemie d'aujourd'hui (`enemy:
  Option<EnemyToken>` des sorts et des capacités d'unité). Forme laissée à l'implémentation ; changement de format
  compatible, empreinte régénérée.

## Actions et événements

| Action | Validation (refusée si…) | Événements produits |
|---|---|---|
| `PlayCard`, `ActivateUnit`, `UseSkill`, `AssignBanner`/Bannière de peur (existent), avec une unité de l'autre pour cible | cible blessée, de son camp, le héros (L1) ; couleur contre résistance (L2) ; « empêcher d'attaquer » hors de sa parade ou sur une unité qui n'a pas contribué (L4, L5) ; détruire hors mêlée (L6) ; Illusionnistes sur une unité fortifiée (L7) | inchangés, puis `DuelUnitAffected { player, unit, change }` ou `DuelContributionCancelled { player, unit, points }` ou `UnitWounded` |
| `DeclareDuelBlock` (existe) | inchangé | inchangés ; si la parade réussit, `UnitWounded` (Bouclier explosif) ou l'attaque différée (Bouclier ardent) |
| `UseDeferredAttack` (existe) | pas en mêlée, pas son étape d'attaque | `DeferredAttackUsed` |

| Événement | Effet de `apply` | Révèle une information ? | Point de non-retour ? |
|---|---|---|---|
| `DuelUnitAffected { player, unit, change }` | armure réduite, résistances ou fortification perdues | non (public) | non |
| `DuelContributionCancelled { player, unit, points }` | l'attaque en cours baisse de ces points | non | non |
| `UnitWounded` (existe) | Blessure sur l'unité de l'autre | non | non |

Noms indicatifs. Chacun peut revenir en arrière dans sa propre étape jusqu'à la validation, comme pour ses autres
cartes (spec #194, C33).

## Comportements attendus

**Départ et préconditions.** État posé, comme la spec #194 (`crates/arcanum-core/tests/duel/mod.rs` : Conquête
éclair à 2, Arythea (A) puis Norowas (B)) : les tests donnent les cartes (`CardDrawn`), les unités
(`UnitRecruited`, aide `recruited`), le mana (`token`) et les bannières par des événements, jamais ce qu'un cas
vérifie. Pas d'essai sur graines : aucune précondition ne dépend du tirage. Les sorts et artefacts sont donnés par
`CardDrawn`, comme `demolish_played_mid_exchange_lifts_siege_only` ; C17 donne Endurance givrée (carte de Tovak) par
`CardDrawn` (les tests ne passent pas par le deck de départ). Unités de `content/units.ron` : Arbalétriers d'Utem
(armure 4, Attaque à distance 2), Paysans (armure 3), Golems gardiens (armure 3, résistance physique), Golem de feu
(armure 4, Feu et physique, mana rouge : Attaque à distance de feu 4), Golem de glace (armure 4, Glace et
physique), Illusionnistes, Glaceurs d'Amotep.

Fichier indicatif : `crates/arcanum-core/tests/effets_speciaux_entre_joueurs.rs`, avec les aides de `duel/mod.rs`.

### Viser une unité (2)

- **C1** — A, dans son étape d'attaque en mêlée, lance Secousse sur les Arbalétriers d'Utem de B : leur coût de
  dégâts passe de 4 à 1 ; le héros de B et les unités de A ne sont pas des cibles proposées
  (`tremor_lowers_unit_cost`) — MKUE p. 13, 2 et 2.d.
- **C2** — Secousse, option « tous » : Paysans 3 → 1, Arbalétriers 4 → 2 ; une unité blessée n'est pas touchée
  (`tremor_all_units`) — p. 13, 2.
- **C3** — Démolition contre Paysans et Golem de feu : Paysans 3 → 2 ; le Golem de feu (résistant au Feu) reste à
  4 (8 contre une attaque physique) (`red_effect_spares_fire_resistant_unit`) — p. 13, 2.a.
- **C4** — Frisson n'a pas pour cible le Golem de glace, ni une unité qui porte la Bannière de protection
  (résistance au Feu et à la Glace) (`blue_effect_spares_ice_resistant_unit`) — p. 13, 2.b.
- **C5** — Exposition sur les Golems gardiens (armure 3, résistance physique) : contre une attaque physique, leur
  coût passe de 6 à 3 ; l'Attaque à distance 2 compte dans l'attaque en cours (`expose_removes_unit_resistances`) —
  p. 13, 2.
- **C6** — Exposition de masse, option résistances : toutes les unités de B perdent leurs résistances ; option
  fortifications, B dans sa forteresse : le siège seul est levé (`mass_expose_on_all_units`) — p. 13, 2 et 3 ; D3.
- **C7** — Tornade en mêlée, dans l'étape d'attaque de A : les Arbalétriers reçoivent une Blessure, sans dégâts
  dépensés ; ils ne sont plus une cible de dégâts (`tornado_wounds_unit`) — p. 13, 2.c ; Compendium, *PvP* S9.
- **C8** — Désintégration : une Blessure aux Paysans, les Arbalétriers 4 → 3, le Golem de feu ni visable ni réduit
  (`disintegrate_wounds_one_lowers_others`) — p. 13, 2.a et 2.c.
- **C9** — Épée de justice renforcée : les Golems gardiens perdent la résistance physique (coût 3 contre une
  attaque physique) ; A ne gagne aucune Gloire pour une unité blessée (`sword_of_justice_removes_physical_resistance`)
  — p. 13, 2.
- **C10** — Botte secrète (partie à Tovak pour A) sur le Golem de feu (deux résistances) : 4 → 2
  (`resistance_break_on_unit`) — p. 13, 2 et 2.d.
- **C11** — Les changements durent tout le combat : Secousse jouée à distance compte encore en mêlée, et
  s'effacent à la fin du combat (`unit_changes_last_the_duel`) — p. 13, 3.

### Unité fortifiée

- **C12** — B dans sa forteresse : Tremblement de terre sur ses Glaceurs d'Amotep (armure 6) : 6 → 1 (−6, min. 1) ;
  sur une plaine : 6 → 3 (−3) ; les unités de A, agresseur, ne sont jamais fortifiées (`earthquake_double_on_fortified_unit`) —
  Compendium, *Combat* S10 ; D1.
- **C13** — B dans sa forteresse : les Illusionnistes de A ne visent pas ses unités ; après une Démolition, si
  (`illusionists_spare_fortified_units`) — Compendium, *Combat* S10 ; D1.

### Parade : l'ennemi paré (2.e)

- **C14** — B attaque à distance avec Célérité renforcée (Attaque à distance 3) et ses Arbalétriers (Attaque à
  distance 2) ; A pare avec Bouclier de glace renforcé visant les Arbalétriers : leur armure 4 → 1 pour tout le
  combat (`ice_shield_lowers_contributing_unit`) — p. 13, 2.e.
- **C15** — Même attaque sans unité : Bouclier de glace renforcé se joue pour sa Parade de glace 3, sans réduction
  (`ice_shield_without_unit_only_blocks`) — p. 13, 2.e.
- **C16** — Bouclier explosif contre les Arbalétriers seuls (Attaque à distance 2) : Parade de feu 4, la moitié à
  distance, 2 : l'attaque tombe à 0, les Arbalétriers reçoivent une Blessure ; contre 5 points, elle reste à 3 et
  rien n'est blessé (`exploding_shield_needs_attack_to_zero`) — p. 13, 2.e.
- **C17** — Bouclier ardent, parade réussie à distance : en mêlée, A ajoute l'Attaque de feu 4 à une de ses
  attaques ; si le combat finit avant, elle est perdue (`burning_shield_deferred_attack_in_melee`) — p. 13, 2.e ;
  Compendium, *PvP* S9.

### Nombre d'ennemis (2.f)

- **C18** — B a Paysans et Arbalétriers disponibles ; A attaque avec Déluge de flammes : Attaque de feu 5 + 2 × (2
  + 1) = 11 (`flame_wave_counts_units_and_hero_when_attacking`) — p. 13, 2.f.
- **C19** — B attaque avec ses Arbalétriers, Paysans disponibles ; A pare avec Déluge de flammes : Parade de feu 7 +
  2 × (1 + 1 + 1) = 13 ; une unité blessée ne compte pas (`flame_wave_counts_contributing_units_when_blocking`) —
  p. 13, 2.f.
- **C20** — Endurance givrée renforcée de B (carte de Tovak donnée par `CardDrawn`) contre une attaque de A payée
  de deux mana (Polyvalence renforcée par un jeton rouge, Golem de feu activé au mana rouge) : Parade de glace 5 + 2
  = 7 (`cold_toughness_counts_attacker_mana`) — carte *Lost Legion* ; D4.

### Empêcher d'attaquer (4)

- **C21** — B attaque à distance : Célérité renforcée (3) et Arbalétriers (2), 5 en tout ; A pare et lance
  Tourbillon sur les Arbalétriers : l'attaque tombe à 3, les Arbalétriers restent épuisés, la parade de A porte sur
  3 (`whirlwind_cancels_unit_contribution`) — p. 13, 4.
- **C22** — Tourbillon dans l'étape d'attaque de A, ou contre une attaque de cartes seules : non jouable ; une
  unité déjà annulée ne se vise plus (`prevent_attack_only_while_blocking_a_unit`) — p. 13, 4.
- **C23** — Frisson contre le Golem de feu de B (Attaque à distance de feu 4) : sa contribution est annulée et il
  perd sa résistance au Feu (coût 8 → 4 contre une attaque de feu de A) ; Frisson fatal : annulé et armure 4 → 1
  (`chill_cancels_and_changes_unit`) — p. 13, 4 et 2.
- **C24** — Glaceurs d'Amotep de A (mana bleu) en parant : la contribution des Arbalétriers est annulée, armure 4 →
  1 ; pas sur un Golem de glace (`amotep_freezers_cancel_and_lower`) — p. 13, 4 et 2.b.
- **C25** — Bannière de peur sur une unité de A, disponible : en parant, A l'épuise, annule les Arbalétriers et
  gagne 1 Gloire ; renforcée, elle annule jusqu'à 3 unités (`banner_of_fear_cancels_units`) — p. 13, 4.
- **C26** — Ailes de la nuit : une unité annulée sans coût, une seconde pour 1 point de Mouvement, comme contre des
  ennemis (spec 057) (`wings_of_night_cancel_units_for_move`) — p. 13, 4.

### Vue

- **C27** — La vue montre à chacun, pour chaque unité de l'autre, son armure réduite, ses résistances ou sa
  fortification perdues, et pour l'attaque en cours la contribution de chaque unité et si elle est annulée ; le coût
  des cibles de dégâts (`DuelTargetView`) en tient compte (`view_shows_unit_changes`) — section Information cachée.

### Écran (fil 2)

- **C28** — Un effet qui vise une unité propose, dans la fenêtre du combat entre joueurs, un choix par unité de
  l'autre qu'il peut viser, avec son armure (`duel_effect_offers_unit_targets`).
- **C29** — Les unités de l'autre portent leurs changements : « Armure 1 (au lieu de 4) », « plus de résistances »,
  « fortifié perdu » (`duel_units_show_changes`).
- **C30** — L'attaque en cours affiche la part annulée (« Arbalétriers d'Utem : attaque annulée (−2) »)
  (`duel_attack_shows_cancelled_part`).
- **C31** — L'historique nomme chaque effet sur une unité : « Secousse : Arbalétriers d'Utem, Armure 1 »,
  « Tourbillon : Arbalétriers d'Utem, attaque annulée (−2) », « Tornade : Arbalétriers d'Utem, 1 Blessure »
  (`duel_history_names_unit_effects`).
- **C32** — Le texte des cartes n'est pas changé : l'infobulle d'un effet jouable contre un joueur reste celle de la
  carte (vérification à l'œil).

### Tests existants touchés

Cherchés à la rédaction (`grep` sur les effets de la liste, `duel` et `Duel` dans `crates/*/tests`) :

- `crates/arcanum-core/tests/combat_entre_joueurs.rs`, `demolish_played_mid_exchange_lifts_siege_only` : inchangé ;
  B n'a pas d'unité, la baisse d'armure ne touche rien.
- Aucun test ne vérifie le refus de L9 de la spec #194 ni le 0 d'Endurance givrée ; `crates/arcanum-core/tests/sorts.rs`
  ne fait que lire `InProgress::DuelBlock`.
- Le refus du code (`is_playable_in_combat`, `combat.rs`, bloc « Spec #194 (D1, issue #228) ») disparaît.

## Cas limites et refus

- **L1** — Viser le héros de l'autre, une de ses unités blessées, ou une unité de son camp : pas d'action.
- **L2** — Effet rouge sur une unité résistante au Feu, bleu sur une résistante à la Glace : pas d'action ;
  « tous » l'ignore.
- **L3** — Armure réduite sous 1 : 1.
- **L4** — Empêcher d'attaquer dans son étape d'attaque, pendant l'assignation des dégâts, ou hors combat : refusé.
- **L5** — Empêcher d'attaquer une unité qui n'a pas contribué à l'attaque en cours, ou déjà annulée : refusé.
- **L6** — Détruire (Tornade, Désintégration) dans la phase à distance : refusé.
- **L7** — Illusionnistes sur une unité fortifiée : refusé.
- **L8** — Défenseur partiel : Botte secrète, comme toute compétence, refusée (spec #194, L8).
- **L9** — Bouclier explosif dont la parade ne ramène pas l'attaque à 0 : aucune Blessure ; Bouclier ardent, pas
  d'attaque différée.
- **L10** — Annuler toute l'attaque : la parade peut valoir 0, aucun dégât ; cela ne compte pas comme une parade
  réussie (Compendium, *Banner of Fear* Q1).

## Information cachée

Tout est public : cartes jouées, unités, cibles et changements. Champs ajoutés à la vue (C27) :

- `DuelView` : pour chaque unité de chaque joueur, ses changements (armure réduite, résistances perdues,
  fortification perdue) ; pour l'attaque en cours, la contribution de chaque unité et si elle est annulée ;
  `DuelRecord` gagne les lignes d'effet sur une unité.
- `DuelTargetView` : coût calculé avec ces changements.

## Libellés (i18n)

Clés réutilisées, relues dans `assets/i18n/fr.json` de `main` :

| Clé | fr | en |
|---|---|---|
| `combat.enemy.armor_reduced` (`{armor}` = 1, `{printed}` = 4) | [[armor]]Armure 1 (au lieu de 4) | [[armor]]Armor 1 (instead of 4) |
| `combat.enemy.no_resistances` | plus de résistances | no resistances |
| `combat.enemy.no_fire_resistance` | plus de résistance au Feu | no Fire resistance |
| `combat.enemy.no_fortification` | [[fortified]] perdu | [[fortified]] lost |

Nouvelles clés (groupe `duel`) :

| Clé | fr | en |
|---|---|---|
| `duel.effect_target` | {unit} de {name} ([[armor]]{armor}) | {name}'s {unit} ([[armor]]{armor}) |
| `duel.unit.no_physical_resistance` | plus de résistance physique | no physical resistance |
| `duel.cancelled` | {unit} : attaque annulée (−{points}) | {unit}: attack cancelled (−{points}) |
| `duel.history.unit_armor` | {card} : {unit}, Armure {armor} | {card}: {unit}, Armor {armor} |
| `duel.history.unit_resistances` | {card} : {unit}, plus de résistances | {card}: {unit}, no resistances |
| `duel.history.unit_change` (`{change}` : `combat.enemy.no_fire_resistance`, `duel.unit.no_physical_resistance`, `combat.enemy.no_fortification` ; ajout du fil 2) | {card} : {unit}, {change} | {card}: {unit}, {change} |
| `duel.history.unit_cancelled` | {card} : {unit}, attaque annulée (−{points}) | {card}: {unit}, attack cancelled (−{points}) |
| `duel.history.unit_wounded` | {card} : {unit}, 1 Blessure | {card}: {unit}, 1 Wound |

Pas de nouveau symbole : « − » et les icônes `[[armor]]`, `[[fortified]]` sont déjà affichés (`combat.enemy.*`,
`modifier.armor_reduction`). « attaque annulée » évite l'accord du verbe avec un nom d'unité au pluriel
(« Arbalétriers d'Utem »).

## Interface

- **Choix de la cible** : dans la fenêtre du combat entre joueurs, un bouton par unité visable de l'autre
  (`duel.effect_target`), à la place du choix d'ennemi du combat ordinaire (C28, `DuelView`, actions légales).
- **Unités de l'autre** : leurs changements sous leur nom (C29, `DuelView`).
- **Attaque en cours** : les parts annulées (C30, `DuelView`).
- **Historique** : une ligne par effet sur une unité (C31, `DuelRecord`).
- **Placement** des lignes : vérification à l'œil.

**Parties préparées** (`docs/verification-manuelle.md`) :

- `duel-effets-unites` : Conquête éclair, combat lancé, B (défense partielle) a Paysans et Arbalétriers ; A, en
  mêlée, a Secousse et Tornade et du mana blanc et vert. On y voit le choix de la cible (C28), « Armure 1 (au lieu
  de 4) » (C29) et les lignes d'historique (C31).
- `duel-annuler-unite` : phase à distance, B a attaqué avec Célérité et ses Arbalétriers ; A pare, avec Tourbillon
  et Bouclier de glace en main et du mana blanc et bleu. On y voit la part annulée (C30) et l'armure réduite (C29).

### Raccourcis clavier

Aucun : le choix de la cible suit les boutons de la fenêtre, comme les cibles de dégâts.

## Hors périmètre

- Effets qui font sauter la parade et les dégâts (p. 13, 5) : aucune carte du contenu ; à reprendre avec la carte
  qui en apporterait une.
- Compétences interactives et sorts compétitifs (issue #206), effets du pareur pendant l'assignation (Compendium,
  *PvP* Q1, 3.d).
- Cartes et unités des extensions (Troupes de choc, Sorciers, Connais ta proie…).

## Questions ouvertes

Aucune.

## Décisions (Mathieu, 2026-12-10)

Toutes les propositions retenues. Le compendium confirme D1 (*Combat* S10) ; il ne dit rien de D2 à D4, lectures du
livret (p. 13, 3 et 4) et de la carte *Lost Legion*.

- **D1 (ancienne Q1) — Unité fortifiée** : le livret ne dit pas quand une unité est fortifiée contre un joueur. Proposition : les
  unités du défenseur sur un site fortifié, tant que les fortifications ne sont pas ignorées (même condition que le
  siège seul ; Compendium, *Combat* S10, qui protège ainsi les unités du défenseur des Illusionnistes). Autre option
  : aucune unité n'est jamais fortifiée (Tremblement de terre fait −3, Illusionnistes sans limite).
- **D2 (ancienne Q2) — « Empêcher d'attaquer » seulement en parant** : le livret dit *may be played when you are blocking*.
  Proposition : seulement dans sa propre étape de parade (sinon il n'y a pas d'attaque dont retirer une
  contribution). Frisson n'est donc jamais jouable en attaquant, même pour ôter la résistance au Feu.
- **D3 (ancienne Q3) — Exposition de masse, option fortifications** : proposition : elle lève le siège seul comme la Démolition
  (règle 3 : *ignoring fortifications*) et rend les unités du défenseur non fortifiées. Autre option : elle ne touche
  que les unités.
- **D4 (ancienne Q4) — Mana de l'attaque pour Endurance givrée** : proposition : chaque mana payé par l'attaquant pour les cartes,
  unités et compétences de l'attaque parée (jetons, dés, cristaux, mana des anneaux) ; le mana gagné sans être
  dépensé ne compte pas, ni celui de ses attaques précédentes.
