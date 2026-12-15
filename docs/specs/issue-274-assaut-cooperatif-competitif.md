# #274 — Assaut coopératif de cité dans les scénarios compétitifs

- Statut : à valider
- Issue : #274 (Epic #196, milestone v0.5.0)
- Dépend de : spec #197 (assaut coopératif de cité, fusionnée : tout le déroulé), #193 (Conquête éclair et totale :
  Boucliers, Seigneur, points de cités, Gloire de ligne, derniers tours), #194 (combat entre joueurs : jeton d'ordre
  du tour retourné), 061 et #192 (étape Options de la nouvelle partie, récapitulatif)
- Livret : MKUE p. 13, *Cooperative City Assault*, 1 ; p. 12, 1.d ; p. 16, *Variants* (accord avant la partie) ;
  p. 19, *Full Conquest*, *Blitz Conquest*
- Compendium : *Cities* S17
- Crates touchées : arcanum-core, arcanum-persistance (empreinte du format, partie préparée), arcanum-i18n
  (libellés), arcanum-ui (étape Options)
- Implémentation en **un fil** (Effort Medium) : le déroulé de l'assaut existe (spec #197) ; la spec ajoute une
  option de partie et vérifie ce qui en découle en compétitif.

## Objectif

En Conquête éclair ou totale, les joueurs peuvent, s'ils cochent l'option « Assaut coopératif de cité » à la
nouvelle partie, s'associer pour attaquer une cité comme en coopération : proposition, parts tirées au hasard,
assauts à tour de rôle, tours passés des invités. Chacun garde ses Boucliers, sa Gloire et ses points de cités :
l'alliance dure le temps de l'assaut.

## Règles

- **Accord des joueurs** (MKUE p. 13, 1 : *if players agree* ; p. 16, *Variants* : une variante se décide par
  tous, avant la partie). Proposition (Q1) : une **option de la nouvelle partie**, décochée par défaut, à l'étape
  Options ; puis, en cours de partie, chaque invité accepte ou refuse chaque proposition, comme en coopération
  (spec #197, p. 13, 3.c). Sans l'option, rien ne change par rapport à la spec #197 (L1 de la spec #197).
- **Scénarios concernés** : Conquête éclair et Conquête totale, de 2 à 4 joueurs. En coopération (Coopération
  totale et éclair) l'assaut coopératif reste toujours permis, sans option (spec #197). Pas d'option en
  **Première reconnaissance** à plusieurs : la partie entre dans ses derniers tours dès qu'une cité est révélée
  (MKUE p. 18 ; spec #191), et l'on ne peut plus proposer pendant les derniers tours (p. 13, 2.a ; spec #197 L2) :
  l'option ne servirait jamais. Ni en solo (pas d'invité).
- **Déroulé** : celui de la spec #197, sans changement (conditions de l'initiateur et héros invitables p. 13, 2 ;
  proposition et réponses, 3 ; jetons retournés, 4 ; parts tirées, 5 ; assauts à tour de rôle, ennemis errants,
  effets limités à sa part, 6 ; conquête ou échec, 7 ; fins de tour et tours passés, 8 ; Au bon moment et
  Distorsion temporelle, D3 de la spec #197 ; renoncer, D2). Pas de joueur fantôme en compétitif : l'ordre des
  assauts et des fins de tour ne saute personne.
- **Ce qui reste à chacun** (MKUE p. 10, *City Assaults* ; p. 19, *Scoring* ; spec #193) : chaque participant pose
  ses Boucliers (un par défenseur de sa part vaincu), gagne la Gloire de ses propres combats et, en Conquête
  éclair, la Gloire de ligne qu'il franchit (spec #193). Le Seigneur est celui qui a le plus de Boucliers, à
  égalité celui du premier posé ; au décompte, 7 Gloire au Seigneur et 4 à chaque autre joueur qui a un Bouclier
  sur la cité conquise (spec #193, inchangé). Rien n'est partagé : pas de score d'équipe, pas de règles d'équipe
  (MKUE p. 15, *Team Rules*, hors périmètre).
- **Combat entre joueurs** (MKUE p. 12, 1.b et 1.d ; spec #194) : un invité dont le jeton est retourné par
  l'assaut ne peut pas être attaqué jusqu'à son tour passé (*either from another Player vs. Player combat or from
  a cooperative assault*) : un joueur qui finit son déplacement sur sa case subit la retraite forcée, comme
  aujourd'hui (spec #194 C32, test `flipped_defender_cannot_be_attacked`). Pendant l'assaut, tous les
  participants sont dans la cité, où l'on ne se bat pas entre joueurs (1.b), et seul le participant en cours agit
  (spec #197 L8). Un héros au jeton retourné par une défense complète n'est pas invitable (p. 13, 2.d ; spec #197
  C5, inchangé).
- **Dernière cité** (MKUE p. 19, *Scenario End* ; Compendium, *Cities* S17, qui cite *Full Conquest*) : si
  l'assaut conquiert la dernière cité, l'initiateur est le conquérant (`LastTurnAnnounced`) ; les derniers tours
  partent du suivant de l'initiateur ; les invités ont joué leur dernier tour d'avance : leur tour des derniers
  tours est passé (jeton retourné). Même mécanisme qu'en coopération (spec #197 C27), sans le fantôme.
- **Compétences et sorts interactifs** : retirés en compétitif (spec #191, D2 ; suite dans l'issue #206) : aucun
  effet d'un joueur sur un autre pendant l'assaut. Les compétences coopératives (spec #267) ne sont pas en jeu en
  compétitif (Compendium, *Skill Tokens* S4).

## Modèle

Termes du glossaire, tous existants (Assaut coopératif, Initiateur, Inviter, Part, Bouclier, Seigneur de la cité,
Jeton d'ordre du tour retourné). Aucun terme nouveau.

Données nouvelles dans l'état, en mots :

- **Option du scénario** : `Scenario` porte un booléen « assaut coopératif permis » (`cooperative_assault`), en
  `#[serde(default)]` (faux : une sauvegarde d'avant se recharge sans migration ; empreinte du format régénérée,
  spec #52, C12). `Scenario::with_cooperative_assault()` le pose, comme `without_dummy()` pour le fantôme (spec 061).
  `Scenario::cooperative_assault_allowed()` = équipe (`team()`) ou option ; la condition de `proposable`
  (`engine/legal/cooperative.rs`, aujourd'hui `Scenario::team`) et la validation de `ProposeCooperativeAssault`
  lisent ce prédicat. L'option se sauvegarde avec le scénario, dans `GameConfig` (« la valeur entière du
  scénario »).
- **Formulaire de nouvelle partie** : `NewGameForm::cooperative_assault` (faux par défaut), une commande
  `Command::ToggleCooperativeAssault`, et `OptionsSheet::cooperative_assault` (la case, son aide) ;
  `form_config` applique `with_cooperative_assault()` quand la case est cochée et que le scénario est une
  Conquête à plusieurs ; `form_of` reprend l'option d'une partie (Q2).

## Actions et événements

Aucune action ni aucun événement nouveaux : ceux de la spec #197 (`ProposeCooperativeAssault`,
`AnswerCooperativeAssault`, `GiveUpCooperativeAssault`, `CooperativeAssault*`), désormais légaux aussi dans une
Conquête avec l'option.

| Action | Validation (refusée si…) | Événements produits |
|---|---|---|
| `ProposeCooperativeAssault` (existe) | comme la spec #197, sauf L1 : refusée si le scénario n'est ni en équipe ni avec l'option | comme la spec #197 |

## Comportements attendus

Tests moteur dans `crates/arcanum-core/tests/assaut_cooperatif_competitif.rs` (nouveau), à **état posé** avec les
aides de `tests/cooperatif/mod.rs` (spec #197) : `start(Scenario::blitz_conquest().with_cooperative_assault(), n)`,
tactiques choisies, puis `with_city` et `placed`. Pas de parcours de bout en bout nouveau (ADR 0006), donc pas
d'essai de faisabilité sur des graines.

**Départ et préconditions** (état posé). Conquête éclair avec l'option, à 2 : Léa (Arythea) et Sam (Tovak), Léa
la première dans l'ordre du tour ; une **cité verte de niveau 3** (`content/cities.ron`, verte niveau 3 : Grey,
Grey, Brown, le niveau des cités de Conquête éclair, MKUE p. 19), ses trois défenseurs face visible ; Léa et Sam
sur deux cases voisines de la cité, distinctes. À 3 (C7), Max (Goldyx) en plus, ordre du tour Léa, Max, Sam.
« Vaincre sa part » s'écrit comme `fight_all` (spec #197).

**L'option** (MKUE p. 13, 1)

- **C1** — Conquête éclair avec l'option, Léa et Sam voisins de la cité : les actions légales de Léa comprennent
  `ProposeCooperativeAssault` avec (Léa 1, Sam 2) et (Léa 2, Sam 1), et `PlayerView::cooperative_assault_offer`
  est là (`competitive_option_allows_cooperative_assault`) — p. 13, 1.
- **C2** — Même chose en Conquête totale avec l'option (cité de niveau 4)
  (`full_conquest_option_allows_cooperative_assault`) — p. 13, 1 ; p. 19.
- **C3** — Sans l'option, comme aujourd'hui (spec #197 L1, test `no_cooperative_assault_outside_cooperation`, en
  Conquête totale) : aucune proposition, et la proposition est refusée par `decide`, en Conquête éclair aussi
  (`no_cooperative_assault_without_the_option`) — p. 13, 1.
- **C4** — `Scenario::cooperative_assault_allowed()` : vrai en Coopération totale et éclair sans rien poser, faux
  dans les deux Conquêtes, vrai avec `with_cooperative_assault()` ; un `Scenario` sauvegardé sans le champ se relit
  avec l'option fausse (`cooperative_assault_option_defaults`) — spec #52.

**L'assaut en compétitif** (MKUE p. 13, 3 à 8 ; spec #197)

- **C5** — Léa propose (Léa 2, Sam 1), Sam accepte : `RoundOrderTokenFlipped` de Sam, `CooperativeAssaultStarted`
  (2 jetons pour Léa, 1 pour Sam) ; Léa entre et vainc sa part, puis Sam : 2 `CityShieldPlaced` de Léa, 1 de Sam,
  `CityConquered { leader: Léa }`, chacun a la Gloire de ses propres ennemis seulement
  (`competitive_assault_conquers_with_each_ones_shields`) — p. 13, 6, 7 ; MKUE p. 10.
- **C6** — Sam refuse : la décision revient à Léa, aucun jeton retourné (comme la spec #197 C8), Léa peut attaquer
  la cité seule (`competitive_refusal_leaves_the_initiator_free`) — p. 13, 3.c.
- **C7** — À 3 (Léa, Max, Sam dans l'ordre du tour), Léa propose avec Sam seul, Sam accepte ; Sam laisse un
  défenseur invaincu : échec, Léa et Sam reviennent sur leur case. Au tour de Max, Max se déplace sur la case de
  Sam : pas d'action d'attaque contre Sam (jeton retourné par l'assaut), retraite forcée de Max en fin de tour ;
  au tour de Sam, son jeton se remet face visible et son tour est passé
  (`assault_flipped_hero_cannot_be_attacked`) — p. 12, 1.d ; spec #194 C32.
- **C8** — Décompte de fin de partie après C5 : ligne des cités, 7 Gloire pour Léa (Seigneur) et 4 pour Sam (un
  Bouclier) (`cooperative_city_scores_leader_and_partner`) — p. 19, *Scoring* ; spec #193 (test
  `city_points_leader_and_contributors`).
- **C9** — Conquête éclair, Sam à 7 Gloire (ligne 8, `levels.ron`) : sa part vaincue lui fait franchir la ligne :
  1 Gloire de ligne pour Sam, aucune pour Léa (`blitz_line_fame_goes_to_the_participant`) — p. 19, *Special Rules* ;
  spec #193.
- **C10** — Les autres cités du scénario conquises (état posé, comme le test `last_city_by_cooperative_assault`),
  la dernière conquise par l'assaut de C5 : `LastTurnAnnounced { player: Léa }` ; puis le
  tour de Sam est passé (`RoundOrderTokenFlippedBack`), Léa joue son dernier tour, la partie finit
  (`TurnEnded` : Léa, Sam, Léa) (`last_city_by_competitive_cooperative_assault`) — p. 19, *Scenario End* ;
  Compendium, *Cities* S17.

**Vue, sauvegarde**

- **C11** — Une Conquête avec l'option, sauvegardée pendant l'assaut (après le combat de Léa), se recharge à
  l'identique, option comprise (`competitive_cooperative_assault_save`, dans
  `crates/arcanum-persistance/tests/assaut_cooperatif.rs`) — spec #52.

**Écran** (`crates/arcanum-ui/tests/ecran_partage.rs`, étape Options, et `assaut_cooperatif.rs`)

- **C12** — Nouvelle partie, Conquête éclair ou totale à 2, 3 ou 4 joueurs, étape Options : la case « Assaut
  coopératif de cité » (`new_game.options.cooperative_assault`), décochée, avec son aide
  (`new_game.options.cooperative_assault_help`) ; la ligne `new_game.options.no_dummy_several` reste
  (`competitive_options_offer_cooperative_assault`).
- **C13** — La case cochée : récapitulatif `new_game.recap_players_cooperative` (« Conquête éclair · 2 joueurs ·
  assaut coopératif ») et `form_config` donne un scénario avec l'option ; décochée, le récapitulatif reste
  `new_game.recap_players` et le scénario sans l'option (`cooperative_assault_option_reaches_the_config`).
- **C14** — Pas de case pour la Première reconnaissance à plusieurs, les deux Coopérations, ni en solo : l'étape
  Options reste celle d'aujourd'hui (test `options_without_dummy_when_several`, `ecran_partage.rs`)
  (`no_cooperative_assault_option_elsewhere`).
- **C15** — « Nouvelle partie… » depuis une Conquête avec l'option : la case est cochée (`form_of`, Q2) ;
  changer de scénario pour une Coopération ou la Première reconnaissance l'ignore (`form_config` ne la pose pas)
  (`new_game_keeps_the_cooperative_assault_option`).
- **C16** — Dans une Conquête éclair avec l'option, le bouton `cooperative.propose` est dans le bandeau d'action
  de Léa (comme la spec #197 C31) ; sans l'option, rien (`propose_button_in_competitive_game`).

### Tests existants touchés

Trouvés par `grep -rn` à la rédaction ; liste à refaire au fil de code :

- `Scenario::team` lu par `proposable` (`engine/legal/cooperative.rs` l. 22) : remplacé par
  `cooperative_assault_allowed` ; les tests de `assaut_cooperatif.rs` restent verts, dont L1
  `no_cooperative_assault_outside_cooperation` (Conquête totale sans l'option). Les autres lecteurs de `team()` /
  `is_team()` (`state.rs` : forteresses, score) ne changent pas.
- `OptionsSheet` gagne un champ : lecteurs `options_of` (`joueur_fantome.rs`), `options_without_dummy_when_several`
  (`ecran_partage.rs`), le dessin de l'étape (`app/new_game.rs`) ; aucun test ne construit `OptionsSheet` en
  littéral.
- `Command` gagne une variante : `client.rs` (l. 732, application au formulaire) et `session.rs` (l. 1143, liste des
  commandes du formulaire).
- `recap` (`new_game.rs`) : branche à plusieurs ; test `options_without_dummy_when_several` inchangé (Première
  reconnaissance).
- Empreinte du format (`arcanum-persistance`, témoins) : régénérée.

## Cas limites et refus

- **L1** — Option cochée puis scénario changé pour la Première reconnaissance, une Coopération ou le solo : la
  configuration ne porte pas l'option (C15) ; en Coopération l'assaut reste permis par l'équipe.
- **L2** — Tous les refus de la spec #197 (L2 à L12) valent tels quels en compétitif : fin de la manche annoncée
  par n'importe quel joueur, derniers tours lancés, action du tour faite, autre joueur sur la case, héros
  non invitable, répartition mal formée, déplacement autre que l'entrée, retour en arrière borné ; pas de nouveau
  test, ils ne dépendent pas du scénario.
- **L3** — À 4 joueurs, trois invités : il faut au moins quatre défenseurs restants (une part non nulle chacun,
  spec #197 L6) ; une cité de Conquête à 3 défenseurs en accepte au plus deux.

## Information cachée

Rien de nouveau : tout l'assaut est public (spec #197) ; la main de chacun reste cachée (bandeau de passage, spec
#192). L'option est publique (elle fait partie du scénario).

Champs de la vue ajoutés : aucun. L'écran de jeu lit l'offre existante (`PlayerView::cooperative_assault_offer`) ;
l'étape Options lit le formulaire.

## Libellés (i18n)

Clés nouvelles (fr / en). `new_game.options` est un groupe (`dummy`, `dummy_help`, `none`…) : les deux premières
clés sont ses sœurs ; `new_game.recap_players` est un libellé (« {scenario} · {count} joueurs ») : la variante
s'écrit à côté, `new_game.recap_players_cooperative`. Aucun symbole hors des polices : le « · » est déjà celui du
récapitulatif.

| Clé | fr | en |
|---|---|---|
| `new_game.options.cooperative_assault` | Assaut coopératif de cité | Cooperative city assault |
| `new_game.options.cooperative_assault_help` | Les joueurs voisins d'une cité peuvent l'attaquer ensemble : chacun combat sa part des défenseurs, garde ses Boucliers et sa Gloire. Les invités qui acceptent jouent leur prochain tour d'avance. | Players next to a city may attack it together: each one fights a share of the defenders and keeps their own Shields and Fame. Invitees who accept play their next turn in advance. |
| `new_game.recap_players_cooperative` | {scenario} · {count} joueurs · assaut coopératif | {scenario} · {count} players · cooperative assault |

Exemple (C13) : `{scenario}` = « Conquête éclair » (`scenario.blitz_conquest.name`, relu dans `fr.json`), `{count}` = 2 : « Conquête éclair · 2 joueurs · assaut coopératif » ; en : « Blitz Conquest · 2 players ·
cooperative assault ». `{count}` vaut toujours 2 à 4 : pas de singulier.

Clés réutilisées, relues dans `assets/i18n/fr.json` de `main` : `new_game.options.no_dummy_several` (« Pas de
joueur fantôme à plusieurs. ») ; `new_game.recap_players` (« {scenario} · {count} joueurs ») ; toutes les clés
`cooperative.*`, `hand_over.cooperative_*` et `turn_order.flipped_assault` de la spec #197, inchangées : aucune ne
parle de coopération d'équipe (`cooperative.rules_hint` : « Les invités qui acceptent jouent leur prochain tour
maintenant, et le passeront… »), elles conviennent en compétitif.

## Interface

- **Étape Options** de la nouvelle partie, Conquête à plusieurs : la case « Assaut coopératif de cité » sous la
  ligne « Pas de joueur fantôme à plusieurs. », son aide à droite comme celle du fantôme (C12 ; formulaire, pas
  de vue) ; mise en page : vérification à l'œil.
- **Récapitulatif** en bas de la nouvelle partie : « · assaut coopératif » quand la case est cochée (C13).
- **En partie** : rien de nouveau ; le bouton « Proposer un assaut coopératif » et tout l'écran de l'assaut de la
  spec #197 apparaissent en Conquête avec l'option (C16, `PlayerView::cooperative_assault_offer`).

**Partie préparée** pour la vérification à l'œil (`docs/verification-manuelle.md`) :

| Nom | Départ | À vérifier |
|---|---|---|
| `assaut-cooperatif-conquete-eclair` | **Conquête éclair à 2 avec l'option** (Léa Arythea, Sam Tovak), manche 1 (Jour), tactiques prises, Léa la première ; cité verte niveau 3 en A + B (4, −5), ses trois défenseurs face visible ; Léa (3, −4) et Sam (4, −6) voisins, mains de `assaut-cooperatif-combats` (Marche ×2, Rage, Détermination, Endurance) : **bandeau de Léa**. | Bouton « Proposer un assaut coopératif » ; proposer (Léa 2, Sam 1) ; bandeau de Sam, accepter ; encart de l'ordre du tour de Sam « Assaut coopératif : passe son prochain tour » ; assaut de Léa puis de Sam ; Boucliers de chacun sur la cité (C5, C16). La case de l'étape Options se voit dans « Nouvelle partie… » (C12). |

Une seule partie suffit : tout ce qu'elle montre s'atteint en avançant depuis son départ.

### Raccourcis clavier

Aucun : une case de la nouvelle partie, à la souris comme celle du fantôme.

## Hors périmètre

- Attaque souterraine pour proposer de loin : issue #273 (spec #197, D4).
- Règles d'équipe et partie en équipes (MKUE p. 15, *Team Rules*) : hors Epic #196.
- Compétences et sorts interactifs compétitifs : issue #206.
- Assaut coopératif contre Volkare ou un chef de faction (extensions).

## Questions ouvertes

- **Q1 — Accord des joueurs.** Le livret le permet en compétitif *if players agree*, et réserve les variantes à un
  accord avant la partie (p. 16). Proposition : **(a)** une option de la nouvelle partie, décochée par défaut, et
  l'acceptation de chaque invitation en plus. Autres choix : (b) pas d'option, l'acceptation de chaque invitation
  suffit (toujours permis en Conquête) ; (c) une option cochée par défaut.
- **Q2 — « Nouvelle partie… » depuis une partie avec l'option.** Proposition : la case reprend la valeur de la
  partie (`form_of`), comme le scénario, les joueurs et leurs héros ; les options du fantôme, elles, repartent de
  leur défaut (spec 061, C41). Autre choix : toujours décochée.
- **Q3 — Une seule partie préparée** (`assaut-cooperatif-conquete-eclair`) : le déroulé de l'assaut est déjà
  vérifié à l'œil par les quatre parties de la spec #197. Proposition : oui, une seule.
