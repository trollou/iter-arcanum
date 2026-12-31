# #156 — Tutoriel guidé

- Statut : validée (Mathieu, 2026-12-03)
- Remplacée en partie par la spec [#472](issue-472-refonte-du-tutoriel.md) : script, textes, cibles, joueur fantôme, étape sauvegardée
- Issue : #156 (Epic #97 Tutoriel et aide aux règles en jeu, milestone v0.3.0)
- Dépend de : spec 063 (Première reconnaissance), spec 078 et 061 (nouvelle partie en étapes, étapes Scénario et Options), spec #159
  (avancement du tour, que le tutoriel montre sans le redéfinir), spec 024 (retour en arrière), spec 028 et #74 (sauvegarde)
- Livret : MKUE p. 18 (*First Reconnaissance*) ; déroulé inspiré du *Game Walkthrough*, chapitres IV à VI (Walkthrough
  p. 7 à 13), textes réécrits
- Crates touchées : arcanum-ui, arcanum-persistance (un champ de la sauvegarde), assets/i18n. **Pas arcanum-core.**

## Objectif

Un joueur qui ne connaît pas le jeu lance « Première reconnaissance » avec l'option « Tutoriel », cochée par défaut. Pendant le
choix de la tactique et les trois premiers tours, une bulle explique une notion à la fois (tour, cartes, mana, déplacement,
ennemis errants, interaction, unités, combat, niveau, exploration, mine) et désigne l'élément de l'écran à utiliser, surligné.
Seule l'action attendue est possible : le joueur ne peut pas casser la séquence. Après le troisième tour, la partie continue
librement ; « Quitter le tutoriel » y mène à tout moment.

Héros et graine sont imposés (Tovak, graine 4, sans joueur fantôme) : la partie est toujours la même, la bulle peut dire
« jouez Endurance avec le dé bleu ». Le moteur n'est pas touché : l'écran filtre lui-même les actions légales et lit la vue.

Maquette des bulles et du surlignage : branche `maquette/156-tutoriel-guide`, captures `captures/m156-*.png` (section Interface).

## Règles

Le tutoriel n'ajoute ni ne change aucune règle. Il explique, dans l'ordre du walkthrough, des règles que le moteur applique déjà ;
chaque bulle renvoie (dans cette spec, pas à l'écran) à la règle du livret, qui fait foi en cas d'écart avec le walkthrough
(1re édition) :

- **Scénario, but, gloire par tuile** (MKUE p. 18, *First Reconnaissance* ; Walkthrough p. 1 et p. 9, *Special Rule for the
  First Scenario*) : bulles B1 et 3.2.
- **Tactiques** (MKUE p. 4, 3 ; Walkthrough p. 13, *Tactics*) : bulle T1. Lève-tôt (« Aucun effet. ») est imposée, pour ne rien
  expliquer d'autre que l'ordre du tour.
- **Tour normal : déplacement puis une seule action** (MKUE p. 6, 6 ; Walkthrough p. 7, *Regular Turn*) : bulles 1.2 et 1.6,
  avec l'avancement du tour de la spec #159.
- **Effet de base, effet renforcé, de côté** (MKUE p. 4, *Deed Cards*, 3.a à 3.e ; Walkthrough p. 7-8) : 1.1, 1.3, 1.8.
- **Un dé de la Source par tour, relancé en fin de tour** (MKUE p. 5, *Using Mana*, 3.a et 3.b) : 1.3, 1.10, 2.12.
- **Coûts de déplacement** (MKUE p. 7, 3 ; Walkthrough p. 8, *Move Costs*) : 1.5.
- **Ennemis errants : case interdite, provocation, défi** (MKUE p. 7, 4.c ; p. 8, *Combat*, 1 ; Walkthrough p. 8, *Rampaging
  Enemies*, p. 10, *Challenging*) : 1.4, 2.2.
- **Interaction, Influence, réputation, recrutement** (MKUE p. 8, *Interacting with Locals* ; Walkthrough p. 9) : 1.6 à 1.9.
- **Fin du tour : défausse facultative, pioche jusqu'à la limite de main** (MKUE p. 11, *End of the Turn*, 3 et 7) : 1.10, 2.15.
- **Unités prêtes et engagées** (MKUE p. 5, *Using Units* ; Walkthrough p. 10, *Spent and Ready Units*) : 2.1, 2.8.
- **Phases du combat, Vif, parade de glace contre une attaque physique** (MKUE p. 9-10 ; p. 24, *Swift* ; Walkthrough p. 10-12,
  *Combat Example* avec ces mêmes Chevaucheurs de loups) : 2.3 à 2.14. Ces bulles remplacent la phrase « que faire » des phases
  de combat, écartée de l'écran permanent (Epic #97, Écarté).
- **Gloire, réputation après un ennemi errant vaincu, niveau pair** (MKUE p. 10, *Combat Outcomes*, 2.a ; p. 11, *End of the
  Turn*, 6.a et 6.b ; Walkthrough p. 17) : 2.13, 2.15 et 2.16.
- **Explorer, continuer à se déplacer après** (MKUE p. 7, 5 et 6 ; Walkthrough p. 8-9) : 3.1 à 3.4.
- **Cristal d'une mine en fin de tour** (MKUE p. 11, *End of the Turn*, 4.b ; Walkthrough p. 13, *Crystal Mines*) : 3.3, 3.5.

## Modèle

Termes du glossaire utilisés : Tactique, Source, Effet de base, Effet renforcé, De côté, Ennemi errant, Provoquer, Défier,
Interaction, Influence, Réputation, Unité prête / engagée, Phase (de combat), Vif, Niveau, Explorer, Mine.
**Termes nouveaux, ajoutés au glossaire** (section Nouvelle partie) :

| Français | Code | Sens |
|---|---|---|
| Tutoriel | `Tutorial` (UI) | Partie guidée de Première reconnaissance : héros, graine et options imposés, une bulle par étape, seule l'action attendue possible (spec #156). |
| Étape du tutoriel | `TutorialStep` (UI) | Une bulle : explication seule (« Suivant ») ou action attendue, avec l'élément de l'écran surligné. |

**Rien de nouveau dans l'état du jeu.** Trois données côté client :

- **Le script** (`TUTORIAL_SCRIPT`, arcanum-ui) : la liste ordonnée des étapes ci-dessous. Chaque étape a une clé de texte, une
  **cible** (l'élément surligné, ou aucune) et soit « Suivant », soit une **action attendue** : un filtre sur les actions légales
  (« jouer Endurance, renforcée, payée par un dé ») et une **condition de fin** lue dans la vue (« la figurine est sur (2, −3) »).
  Une étape d'action peut accepter plusieurs actions (le trajet case par case ou en un clic ; n'importe laquelle des
  compétences offertes) et ne finit que quand sa condition est vraie.
- **L'étape en cours** (`GameSession::tutorial`, `Option<usize>`) : `None` hors tutoriel ou après « Quitter le tutoriel » ou la
  dernière étape. Après chaque décision du joueur, la session avance tant que la condition de fin de l'étape en cours est vraie.
- **Dans la sauvegarde** : `SaveGame::tutorial`, l'étape en cours, absente hors tutoriel (`serde(default)`, non écrite si
  absente, comme `game_id` de la spec #74 : hors du journal, le format des événements ne change pas).

**Filtre des actions** : pendant une étape d'action, `GameSession::legal_actions()` ne rend que les actions légales qu'accepte
l'étape ; pendant une bulle « Suivant », aucune. Tout l'écran se construit sur `legal_actions()` (cartes, plateau, fenêtres,
combat, `Command::Play(index)`) : le reste se grise sans code de plus. Le retour en arrière est désactivé pendant le tutoriel
(seule l'action attendue est possible : il n'y a rien à réparer, et l'étape n'aurait pas à reculer). Ce qui ne change pas la
partie reste libre : infobulles, zoom, fenêtre des offres en consultation, défausse, Menu, sauvegarde, préférences.

**Configuration imposée** (`GameConfig`) : Première reconnaissance **sans joueur fantôme**, Tovak, graine 4. Sans fantôme
parce que l'étape Options le conseille déjà pour une toute première partie (`new_game.options.dummy_help`) et que ses tours
seraient une notion de plus ; le tour du fantôme reste à expliquer par #157.

### Départ et préconditions (essai de faisabilité)

Essai jetable (`#[ignore]`, non commité) dans `arcanum-core/tests/`, avec le support des parcours (`Parcours`, `walk_to`) :

1. **Mise en place des graines 0 à 11** pour les quatre héros. Tout ce qui compte ne dépend que de la graine (ordre du deck,
   Source, ennemis errants, offre d'unités), le héros ne change que ses deux cartes propres. **Graine 4 retenue** : Paysans
   dans l'offre (recrutables avec 4 Influence), Chevaucheurs de loups (vifs : l'exemple du walkthrough) en (3, −3) à côté du
   village (2, −3), Rôdeurs en (1, −4) loin du trajet, Source bleu, or, rouge. Avec Tovak, la main de départ n'a que des cartes
   communes et ses deux cartes propres (Instinct, Endurance givrée) arrivent au tour 2.
2. **Le script joué de bout en bout** avec Tovak, graine 4, sans fantôme ; ce qu'il a vu :

| Moment | Main | Source | Ce qui se passe |
|---|---|---|---|
| Départ | Endurance ×2, Menace, Source de mana, Tranquillité | bleu, or, rouge | Lève-tôt prise ; figurine sur le portail (0, 0) |
| Tour 1 | — | | Endurance renforcée (dé bleu, Mouvement 4) + Endurance (2) = 6 ; trajet (0, −1), (1, −2), (2, −3) : 3 plaines à 2, sans provoquer ; Interagir ; Menace (Influence 2) + Tranquillité et Source de mana de côté = 4 ; Paysans recrutés ; fin du tour |
| Tour 2 | Rage ×2, Célérité, Instinct, Endurance givrée | blanc, or, rouge | Défi des Chevaucheurs (3, −3) ; phase à distance passée ; parade déclarée : Endurance givrée (parade de glace 3) + Rage (parade 2) + Paysans (parade 2) = 7, il faut 6 (Vif) ; phase des dégâts sautée ; attaque : Rage renforcée (dé rouge, Attaque 4) = armure 4 ; vaincus : gloire 3, réputation +1 ; fin du tour sans défausser : niveau 2, compétence (Bretteur de glace ou Motivation) puis action avancée (Boule écrasante, Récit héroïque ou Régénération) |
| Tour 3 | Célérité, Instinct, l'action avancée prise, Marche ×2 | blanc, noir, rouge | Marche (2) ; exploration de l'emplacement A + B (centre (4, −5)) : tuile de campagne 3, gloire 4 ; Marche, Célérité, Instinct (Mouvement) = 6 ; village (3, −4) (plaine, 2) puis mine blanche (4, −4) (colline, 3) ; fin du tour : cristal blanc |
| Tour 4 | Boule écrasante, Cristallisation, Concentration, Célérité, Promesse | | Deck vide : fin du tutoriel, la partie continue librement |

Le choix de la compétence et de l'action avancée ne change pas le tour 3 (l'action avancée gagnée va dessus du deck et revient en
main, mais le tour 3 ne joue que Marche, Célérité et Instinct). Le hasard tiré pendant les trois tours (relance des dés, tuile
révélée) ne dépend que de la graine, puisque les actions sont imposées : une seule graine suffit, pas de seuil de robustesse.
Le parcours du tutoriel (C1) garde ces mesures : un changement de contenu qui les casserait (offre d'unités, pile d'ennemis)
le fait échouer.

## Le script

Une ligne par étape. « Suivant » : bulle d'explication, avancée par le bouton. Sinon, l'action attendue, seule permise. Les
textes sont dans Libellés. Coordonnées : `docs/reference/bac-a-sable.md`.

| Étape | Cible surlignée | Action attendue (filtre) | Fin de l'étape (vue) |
|---|---|---|---|
| **B1** Bienvenue | — (bulle au centre) | Suivant | — |
| **T1** Tactique | la carte Lève-tôt de la fenêtre des tactiques | `ChooseTactic(EarlyBird)` | `tactic_choice` vide |
| **1.1** La main | la main | Suivant | — |
| **1.2** Le tour | l'avancement du tour (spec #159) | Suivant | — |
| **1.3** Renforcer | Endurance (la première), puis le dé bleu dans la fenêtre du mana | Endurance renforcée, payée par le dé bleu (position 0) | 4 points de mouvement |
| **1.4** Ennemis errants | les Chevaucheurs de loups (3, −3) et les Rôdeurs (1, −4) | Suivant | — |
| **1.5** Se déplacer | l'autre Endurance, puis le village (2, −3) | Endurance de base ; puis `FollowRoute(2, −3)` ou `MoveHero` sur (0, −1), (1, −2), (2, −3) dans cet ordre | figurine sur (2, −3) |
| **1.6** Une action | le bouton « Interagir » du village | `Interact` | `interaction` ouverte |
| **1.7** Influence | Menace | Menace de base (Influence 2) | Influence 2 |
| **1.8** De côté | Tranquillité, puis Source de mana | chacune de côté, pour Influence | Influence 4 |
| **1.9** Recruter | « Recruter : Paysans (4) » | `RecruitUnit(Paysans)` | Paysans dans les unités |
| **1.10** Fin du tour | « Finir le tour… », puis « Finir le tour » | `EndTurn` sans défausse | tour 2 |
| **2.1** Unités | les Paysans dans la zone des unités | Suivant | — |
| **2.2** Défier | les Chevaucheurs de loups | `Challenge(3, −3)` | combat ouvert |
| **2.3** Phases | la barre des phases du combat | Suivant | — |
| **2.4** À distance | « Phase suivante » | `NextCombatPhase` | phase de parade |
| **2.5** Parer | « Parer » | `DeclareBlock(Chevaucheurs)` | parade en cours |
| **2.6** Parade de glace | Endurance givrée | Endurance givrée de base, option parade de glace 3 | — |
| **2.7** Parade | une Rage | Rage de base, option parade 2 | — |
| **2.8** Unité | la capacité « Attaque ou Parade 2 » des Paysans | `ActivateUnit(Paysans, parade 2)` | parade 7 |
| **2.9** Valider | « Valider la parade » | `ResolveBlock` | ennemi paré |
| **2.10** Dégâts | « Phase suivante » | `NextCombatPhase` | phase d'attaque |
| **2.11** Attaquer | « Attaquer » | `DeclareAttack(Chevaucheurs)` | attaque en cours |
| **2.12** Renforcer | l'autre Rage, puis le dé rouge | Rage renforcée, payée par le dé rouge | attaque 4 |
| **2.13** Vaincre | « Valider l'attaque » | `ResolveAttack` | Chevaucheurs vaincus |
| **2.14** Fin du combat | « Terminer le combat » | `EndCombat` | combat fermé |
| **2.15** Garder ses cartes | « Finir le tour… », puis « Finir le tour » | `EndTurn` sans défausse (Célérité et Instinct gardées) | choix du niveau ouvert |
| **2.16** Niveau 2 | les compétences de la fenêtre du niveau pair, puis son offre | n'importe quel `ChooseSkill` offert, puis n'importe quel `GainAdvancedAction` offert (« Prendre » les envoie d'un clic ; 2.17 fondue dans 2.16, issue #248) | tour 3 |
| **3.1** Explorer | l'emplacement à explorer, au nord-est du village | Marche de base | 2 points de mouvement |
| **3.2** Révéler | le même emplacement | `Explore(A + B)` | tuile révélée |
| **3.3** Nouvelle tuile | la forteresse (5, −6) et la mine (4, −4) | Suivant | — |
| **3.4** Continuer | Marche, Célérité, Instinct, puis la mine (4, −4) | les trois cartes pour Mouvement (Instinct : option Mouvement 2), dans n'importe quel ordre ; puis `MoveHero` (3, −4) puis (4, −4), ou `FollowRoute(4, −4)` | figurine sur (4, −4) |
| **3.5** Cristal | « Finir le tour… », puis « Finir le tour » | `EndTurn` sans défausse | tour 4 |
| **E1** Fin du tutoriel | — (bulle au centre) | « Terminer le tutoriel » | — |

Trois tours guidés et le choix de la tactique : c'est tout le chapitre V du walkthrough (tour, cartes, déplacement, village,
unités, combat) plus l'exploration du chapitre VII, sur une partie qui dure une vingtaine de minutes. Le reste (repos, soin,
clairière, forteresse, tour de mage, fin de manche, nuit) s'explique à sa première occurrence (#157).

## Actions et événements

Aucune action ni aucun événement nouveaux.

## Comportements attendus

Tests de l'UI sur `GameSession` (pas d'egui), sauf mention.

**Nouvelle partie**

- **C1** — Parcours du tutoriel (`tutorial_walkthrough_reaches_the_end`, `arcanum-ui/tests/tutoriel.rs`) : depuis une session
  créée par l'écran de nouvelle partie avec « Tutoriel » coché, en ne jouant que l'action acceptée par chaque étape (et
  « Suivant »), on atteint E1 avec la figurine sur (4, −4), un cristal blanc, gloire 4, niveau 2, Paysans recrutés, tour 4.
  Il vérifie au passage les mesures de « Départ et préconditions » (main, Source, ennemis errants, offre d'unités).
- **C2** — L'étape Scénario a une case « Tutoriel », sous la fiche de Première reconnaissance, cochée par défaut
  (`tutorial_checked_by_default`).
- **C3** — Case cochée : « Commencer » crée la partie Première reconnaissance, Tovak, graine 4, sans joueur fantôme, quel que soit
  le héros choisi, la graine saisie ou la case du fantôme (`tutorial_imposes_hero_seed_and_no_dummy`).
- **C4** — Case cochée : l'étape Héros montre Tovak choisi, les autres héros grisés, et la ligne `new_game.tutorial_hero` ; la
  graine (étape Options) et la case du joueur fantôme (étape Options) sont grisées avec `new_game.tutorial_locked`
  (`tutorial_locks_other_choices`).
- **C5** — Case décochée : tout redevient comme avant cette spec (héros, graine, fantôme du formulaire), sans tutoriel
  (`unchecked_tutorial_is_a_normal_game`).
- **C6** — Le récapitulatif dit `new_game.recap_tutorial` (« Tovak · tutoriel ») à la place du héros et du fantôme
  (`recap_names_the_tutorial`).
- **C7** — La case n'existe que pour Première reconnaissance : choisir un autre scénario la cache, revenir à Première
  reconnaissance la remontre cochée (`only_first_reconnaissance_has_a_tutorial`).

**Déroulé**

- **C8** — Au lancement, l'étape en cours est B1 ; « Suivant » passe à T1 (`tutorial_starts_on_welcome`).
- **C9** — Pendant une bulle « Suivant », `legal_actions()` est vide (`next_bubble_blocks_every_action`).
- **C10** — Pendant une étape d'action, `legal_actions()` ne contient que les actions acceptées : en 1.3, une seule (Endurance
  renforcée par le dé bleu) ; la carte Menace, le dé rouge, les cases du plateau, « Finir le tour… » sont grisés
  (`action_step_keeps_only_the_expected_action`).
- **C11** — En 1.5, `FollowRoute(2, −3)` et le premier pas `MoveHero(0, −1)` sont acceptés ; `MoveHero(1, −1)` (forêt) ne l'est
  pas ; après le premier pas, seul `MoveHero(1, −2)` (`move_step_accepts_route_or_the_steps`).
- **C12** — L'étape avance seule quand sa condition de fin devient vraie après une décision : 1.3 → 1.4 après Endurance renforcée
  (`step_advances_when_its_condition_holds`).
- **C13** — En 3.4, Marche, Célérité et Instinct se jouent dans n'importe quel ordre ; le déplacement n'est permis qu'une fois
  les trois jouées (`continue_step_accepts_any_order`).
- **C14** — En 2.16, toute compétence et toute action avancée offertes sont acceptées ; le tour 3 se joue pareil
  (`level_choice_is_free`, joué avec chacune des deux compétences).
- **C15** — En 1.10 et 2.15, la seule fin de tour légale est sans défausse (`end_turn_step_discards_nothing`).
- **C16** — Le retour en arrière est grisé et `Command::Undo` sans effet pendant le tutoriel (`tutorial_disables_undo`).
- **C17** — Les commandes qui ne changent pas la partie restent actives : ouvrir les offres, la défausse, le Menu, sauvegarder
  (`tutorial_keeps_read_only_commands`).

**Fin et sortie**

- **C18** — « Terminer le tutoriel » sur E1 : plus de bulle, `legal_actions()` redevient celui du moteur, le retour en arrière
  revient (`finishing_the_tutorial_frees_the_game`).
- **C19** — « Quitter le tutoriel », à n'importe quelle étape (bouton de la bulle, ou Menu) : même effet que C18, la partie
  continue où elle en est (`quitting_the_tutorial_keeps_the_game`).

**Sauvegarde**

- **C20** — Une sauvegarde (automatique ou Ctrl+S) pendant le tutoriel écrit l'étape en cours ; la recharger reprend le tutoriel
  à cette étape, filtre et bulle compris (`tutorial_step_survives_save_and_load`).
- **C21** — Une sauvegarde hors tutoriel, ou d'avant cette spec, n'a pas le champ et se charge sans tutoriel ; la sauvegarde
  d'une partie normale ne l'écrit pas (`save_without_tutorial_has_no_field`, persistance ; témoins du format inchangés).

## Cas limites et refus

- **L1** — Fenêtre de nouvelle partie ouverte par-dessus une partie de tutoriel, puis annulée : le tutoriel reprend à la même
  étape (la session n'a pas changé).
- **L2** — Charger une autre partie pendant le tutoriel : le tutoriel suit sa partie (C20), rien ne passe à l'autre.
- **L3** — Si l'action attendue n'est pas légale (contenu du jeu changé), l'étape garderait le joueur bloqué : C1 l'interdit à la
  CI. En jeu, la bulle garde « Quitter le tutoriel », toujours actif.
- **L4** — Fin de partie impossible pendant les trois tours (la cité n'est pas révélée) ; rien à prévoir.
- **L5** — Une préférence « Animations » coupée (spec #5) ne change rien au tutoriel.

## Information cachée

Aucun champ de vue nouveau. Les conditions de fin lisent la vue existante : `tactic_choice`, `move_points`, `figure`,
`interaction`, `influence_points`, `units`, `turn`, `combat` (phase, parade et attaque en cours, ennemis vaincus, `ended`),
`pending_level` (fenêtre du niveau pair, spec 050), `map` (tuile révélée), `inventory`. Le script ne connaît
rien de caché : il a été écrit en connaissant la graine, mais l'écran ne montre que ce que la vue montre.

## Libellés (i18n)

Clés nouvelles (fr / en), sans symbole hors des polices (ponctuation courante seulement). Les noms de cartes, d'ennemis et
d'unités sont écrits en toutes lettres dans le texte (comme les fiches de héros) : ils sont relus dans `fr.json`
(`card.stamina.name` Endurance, `card.threaten.name` Menace, `card.mana_draw.name` Source de mana, `card.tranquility.name`
Tranquillité, `card.rage.name` Rage, `card.swiftness.name` Célérité, `card.instinct.name` Instinct,
`card.cold_toughness.name` Endurance givrée, `card.march.name` Marche, `unit.peasants.name` Paysans,
`enemy.wolf_riders.name` Chevaucheurs de loups, `enemy.prowlers.name` Rôdeurs, `tactic.early_bird.name` Lève-tôt), et les
boutons cités entre guillemets aussi (`board.action.interact` Interagir, `units.recruit` « Recruter : Paysans (4) »,
`end_turn.button` Finir le tour…, `combat.next_phase` Phase suivante, `combat.block` Parer, `combat.resolve_block` Valider la
parade, `combat.attack` Attaquer, `combat.resolve_attack` Valider l'attaque, `combat.end` Terminer le combat).

Écran de nouvelle partie :

| Clé | fr | en |
|---|---|---|
| `new_game.tutorial` | Tutoriel | Tutorial |
| `new_game.tutorial_help` | Une partie guidée pour apprendre le jeu, pendant les trois premiers tours. | A guided game to learn how to play, over the first three turns. |
| `new_game.tutorial_hero` | Le tutoriel se joue avec Tovak. | The tutorial is played with Tovak. |
| `new_game.tutorial_locked` | Imposé par le tutoriel. | Set by the tutorial. |
| `new_game.recap_tutorial` | {hero} · tutoriel | {hero} · tutorial |

Bulle :

| Clé | fr | en |
|---|---|---|
| `tutorial.next` | Suivant | Next |
| `tutorial.quit` | Quitter le tutoriel | Leave the tutorial |
| `tutorial.finish` | Terminer le tutoriel | End the tutorial |
| `tutorial.progress` | Tutoriel : {step}/{count} | Tutorial: {step}/{count} |

Textes des étapes (`tutorial.step.<étape>`, l'étape 1.1 sous la clé `s1_1` : un segment de clé commence par une lettre), sans paramètre : tout est écrit pour la graine 4. Textes de B1 à 3.5 relus et réécrits par Mathieu (revue de la PR #165, 2026-12-03) ; « \n » marque
un saut de ligne dans le texte (`s2_3`) :

| Clé | fr | en |
|---|---|---|
| `b1` | Vous êtes un Mage Knight envoyé en reconnaissance. Explorez la région jusqu'à trouver une cité, et gagnez de la gloire en chemin. Vous n'aurez pas à la conquérir cette fois-ci : cela viendra dans d'autres scénarios. La partie se joue en plusieurs manches, où le Jour et la Nuit alternent. Une manche est faite de plusieurs tours. | You are a Mage Knight sent on a reconnaissance mission. Explore the land until you find a city, and gain Fame along the way. You will not have to conquer it this time: that will come in other scenarios. The game is played over several rounds, alternating Day and Night. A round is made of several turns. |
| `t1` | Au début de chaque manche, vous prenez une tactique : son numéro indique l'ordre de jeu des différents héros. Plus vous jouez tard, plus l'avantage accordé est important. Commençons avec la tactique la plus simple : Lève-tôt, sans effet. | At the start of each round you take a Tactic: its number sets the order in which the heroes play. The later you play, the greater the advantage it gives. Let's start with the simplest Tactic: Early Bird, which has no effect. |
| `s1_1` | Voici votre main : vous débutez au niveau 1 avec cinq cartes de votre deck. Chaque carte a un effet de base, et un effet renforcé si vous payez un mana de sa couleur. Toute carte peut aussi se jouer de côté, pour 1 Mouvement, Influence, Attaque ou Parade. | This is your hand: you start at level 1 with five cards from your deck. Each card has a basic effect, and a stronger effect if you pay one mana of its color. Any card can also be played sideways for 1 Move, Influence, Attack or Block. |
| `s1_2` | Un tour se joue dans cet ordre : d'abord le déplacement, puis une seule action (interagir ou combattre), enfin la fin du tour. Ce fil vous indique à quelle étape en est votre héros. | A turn goes in this order: first movement, then a single action (interact or fight), and finally the end of the turn. This line shows which step your hero has reached. |
| `s1_3` | La gestion du mana est cruciale : elle vous permettra d'obtenir des effets plus puissants. Il existe quatre couleurs fondamentales (bleu, rouge, vert, blanc) ; les manas or et noir produisent des effets particuliers selon que vous êtes de Jour ou de Nuit. La Source est l'une des manières d'en obtenir : chaque tour, vous pouvez y prendre un dé pour obtenir un mana de sa couleur. Jouez Endurance renforcée avec le dé bleu pour obtenir Mouvement 4. | Managing mana is crucial: it lets you get more powerful effects. There are four basic colors (blue, red, green, white); gold and black mana have special effects depending on whether it is Day or Night. The Source is one way to get mana: each turn, you may take one die from it to get one mana of its color. Play Stamina's stronger effect with the blue die to get Move 4. |
| `s1_4` | Ces créatures avec un halo vert à leurs pieds sont des ennemis errants. Ils vous attaquent si vous les provoquez : être sur une case voisine de l'un d'eux et vous déplacer sur une autre case voisine du même. Vous pouvez aussi les défier depuis une case voisine. | These creatures with a green halo at their feet are rampaging enemies. They attack you if you provoke them: moving from a space next to one of them to another space next to the same one. You can also challenge them from an adjacent space. |
| `s1_5` | Jouez l'autre Endurance (Mouvement 2), puis allez au village. Chaque case coûte le prix de son terrain : 2 pour une plaine. Ce chemin évite les Chevaucheurs de loups. | Play the other Stamina (Move 2), then go to the village. Each space costs its terrain's price: 2 for plains. This path avoids the Wolf Riders. |
| `s1_6` | Au village, votre action peut être d'interagir avec les habitants. Commencer l'action termine le déplacement : les points de mouvement restants sont perdus. | In the village your action can be to interact with the locals. Starting the action ends your movement: leftover Move points are lost. |
| `s1_7` | Jouez Menace : Influence 2. L'Influence achète ce que propose le site. La réputation acquise au fil de la partie vous donne un bonus ou un malus : débarrassez la région de ses monstres errants et les habitants vous en seront reconnaissants ; en revanche, si vous attaquez leurs lieux de vie, les forteresses ou les tours de mage, ils ne vous verront plus d'un si bon œil. | Play Threaten: Influence 2. Influence buys what the site offers. The Reputation you earn during the game gives you a bonus or a penalty: rid the land of its rampaging monsters and the locals will be grateful; but if you attack their homes, keeps or mage towers, they will no longer look on you so kindly. |
| `s1_8` | Jouez Tranquillité, puis Source de mana, de côté : Influence 1 chacune. Vous avez 4 Influence. | Play Tranquility, then Mana Draw, sideways: Influence 1 each. You have 4 Influence. |
| `s1_9` | Recrutez les Paysans pour 4 Influence. Une unité se bat et agit à vos côtés, sous vos ordres. Mais elle n'a pas votre puissance légendaire et s'épuise plus vite que vous : vous ne pouvez vous servir de ses capacités qu'une fois par manche. | Recruit the Peasants for 4 Influence. A unit fights and acts at your side, under your orders. But it lacks your legendary power and tires faster than you: you can use its abilities only once per round. |
| `s1_10` | Finissez le tour. Les cartes jouées vont à la défausse, vous repiochez jusqu'à 5 cartes, et le dé pris retourne relancé dans la Source. | End your turn. Played cards go to the discard pile, you draw back up to 5 cards, and the die you took is rerolled into the Source. |
| `s2_1` | Vos Paysans sont prêts. Utiliser une capacité les engage jusqu'à la manche suivante. | Your Peasants are ready. Using an ability spends them until the next round. |
| `s2_2` | Depuis une case voisine, vous pouvez défier un ennemi errant : c'est votre action du tour. Défiez les Chevaucheurs de loups. | From an adjacent space you can challenge a rampaging enemy: that is your action for the turn. Challenge the Wolf Riders. |
| `s2_3` | Un combat se déroule en quatre phases.\n- Attaques à distance : éliminez l'ennemi pendant celle-ci pour ne lui laisser aucune chance de répliquer.\n- Parade : si vous ne parez pas son attaque, vous prendrez des dégâts.\n- Dégâts : si vous n'avez pas paré, répartissez les dégâts entre vous et vos unités ; votre armure détermine le nombre de Blessures que vous recevez.\n- Attaque : utilisez votre attaque pour venir à bout de l'ennemi.\nCertains ennemis ont des capacités spéciales et des résistances. Ces Chevaucheurs de loups sont vifs : nous verrons ce que cela change en phase de parade. | A combat has four phases.\n- Ranged attacks: defeat the enemy during this phase to leave it no chance to strike back.\n- Block: if you do not block its attack, you will take damage.\n- Damage: if you did not block, split the damage between you and your units; your armor sets how many Wounds you receive.\n- Attack: use your attack to defeat the enemy.\nSome enemies have special abilities and resistances. These Wolf Riders are swift: we will see what that changes in the block phase. |
| `s2_4` | D'abord les attaques à distance. Célérité renforcée en donnerait 3, moins que leur armure 4 : passez à la phase de parade. | First come ranged attacks. Swiftness's stronger effect would give 3, less than their armor 4: go on to the block phase. |
| `s2_5` | Parez leur attaque, sinon vous prendrez des Blessures. Ils sont vifs : il vous faut doubler la parade, 6 au lieu de 3. | Block their attack, or you will take Wounds. They are swift: you need to double your block, 6 instead of 3. |
| `s2_6` | Jouez Endurance givrée, l'une des deux cartes propres de Tovak : parade de glace 3. Elle est particulièrement utile contre une attaque de feu, mais elle pare aussi très bien une attaque physique. | Play Cold Toughness, one of Tovak's two own cards: Ice Block 3. It is especially useful against a fire attack, but it also blocks a physical attack very well. |
| `s2_7` | Ajoutez une Rage en parade : 2 de plus. | Add a Rage as a block: 2 more. |
| `s2_8` | Faites parer vos Paysans : 2 de plus, soit 7. | Have your Peasants block: 2 more, 7 in all. |
| `s2_9` | 7 suffit : validez la parade. | 7 is enough: resolve the block. |
| `s2_10` | L'attaque est parée, il n'y a pas de dégâts à prendre : passez à la phase d'attaque. | The attack is blocked, there is no damage to take: go on to the attack phase. |
| `s2_11` | Attaquez les Chevaucheurs de loups. | Attack the Wolf Riders. |
| `s2_12` | Jouez l'autre Rage renforcée avec le dé rouge : Attaque 4, autant que leur armure. | Play the other Rage's stronger effect with the red die: Attack 4, as much as their armor. |
| `s2_13` | Validez l'attaque. Un ennemi vaincu donne de la gloire ; un ennemi errant vaincu, aussi de la réputation. | Resolve the attack. A defeated enemy gives Fame; a defeated rampaging enemy also gives Reputation. |
| `s2_14` | Le combat est gagné : terminez-le. | The combat is won: end it. |
| `s2_15` | Finissez le tour en gardant Célérité et Instinct : vous pourriez les défausser, mais elles serviront au prochain tour. Félicitations ! Avec 3 de gloire, vous passez au niveau 2 en fin de tour. | End the turn keeping Swiftness and Instinct: you could discard them, but they will be useful next turn. Congratulations! With 3 Fame you reach level 2 at the end of the turn. |
| `s2_16` | Au niveau 2, choisissez une compétence, un pouvoir propre à Tovak, puis une action avancée de l'offre : elle rejoint le dessus de votre deck. | At level 2, choose a skill, a power of Tovak's own, then an advanced action from the offer: it goes on top of your deck. |
| `s3_1` | La carte s'agrandit en explorant : depuis une case au bord, une nouvelle tuile coûte 2 points de mouvement. Jouez Marche. | The map grows as you explore: from a space at its edge, a new tile costs 2 Move points. Play March. |
| `s3_2` | Révélez la tuile. Dans ce scénario uniquement, chaque tuile révélée donne 1 gloire. | Reveal the tile. In this scenario only, each revealed tile gives 1 Fame. |
| `s3_3` | Une forteresse, gardée par un ennemi caché, et une mine de cristal blanc. Les forteresses et les autres sites s'expliqueront quand vous les rencontrerez. | A keep, guarded by a hidden enemy, and a white crystal mine. Keeps and other sites will be explained when you meet them. |
| `s3_4` | Vous pouvez continuer à vous déplacer après avoir exploré. Jouez Marche, Célérité et Instinct, puis allez à la mine : 2 pour la plaine du village, 3 pour la colline. | You can keep moving after exploring. Play March, Swiftness and Instinct, then go to the mine: 2 for the village's plains, 3 for the hills. |
| `s3_5` | Le mana est une énergie volatile : inutilisé, il disparaît à la fin du tour. Sous certaines conditions, on peut cependant en récolter ou en stocker sous forme de cristaux. Finir le tour sur une mine donne un cristal de sa couleur, que vous gardez dans votre inventaire pour vous en servir au moment voulu. Attention : pas plus de 3 cristaux d'une même couleur fondamentale, et les manas or et noir ne se cristallisent jamais. | Mana is a volatile energy: unused, it vanishes at the end of the turn. Under some conditions, though, you can gather it or store it as crystals. Ending your turn on a mine gives a crystal of its color, which you keep in your inventory to use whenever you want. Beware: no more than 3 crystals of the same basic color, and gold and black mana can never be crystallized. |
| `e1` | Vous connaissez l'essentiel. Votre deck est presque vide : quand il le sera, vous pourrez annoncer la fin de la manche. Les autres règles s'expliqueront quand elles se présenteront. Bonne reconnaissance ! | You know the essentials. Your deck is almost empty: once it is, you may announce the end of the round. Other rules will be explained as they come up. Good scouting! |

Les noms anglais des cartes dans la colonne en sont relus dans `en.json` à l'implémentation (le jeu affiche les noms de
`en.json`, pas ceux du livret).

## Interface

- **Case « Tutoriel »** dans l'étape Scénario, sous la fiche de Première reconnaissance, cochée par défaut, avec son aide
  (C2, C7) : le joueur la voit avant de choisir le héros, que le tutoriel impose (décision Q1). Cochée : Héros, graine et fantôme figés (C3, C4), récapitulatif (C6).
- **Bulle** : un cadre clair à bord doré, d'environ 360 points de large, posé à côté de la cible avec une pointe vers elle, ou
  au centre de l'écran sans cible (B1, E1), sur un voile qui assombrit tout l'écran, fenêtres comprises ; en haut `tutorial.progress` (« Tutoriel : 7/34 »), le texte, puis à droite
  « Suivant » ou « Terminer le tutoriel » s'il y en a un, à gauche « Quitter le tutoriel » en lien discret (C8, C18, C19 ;
  placement et aspect : vérification à l'œil).
- **Bulle longue** (1.3, 2.3, 3.5 : jusqu'à six lignes en liste) : la bulle grandit en hauteur et défile au-delà de la moitié
  de l'écran, sans réduire la police (vérification à l'œil).
- **Surlignage** : un contour doré de 3 points, qui pulse doucement (sans animation si « Animations » est coupée), autour de la
  cible : carte de la main, dé de la Source, case ou ennemi du plateau, bouton, unité, capacité d'unité, carte de tactique,
  zone de la fenêtre du niveau pair. Quand l'étape passe par une fenêtre de choix (mana, fin du tour), la cible suit : la
  carte, puis le dé dans la fenêtre (vérification à l'œil). Tout le reste est grisé par le filtre (C10).
- **Le retour en arrière** grisé (C16).
- **Menu** : une ligne « Quitter le tutoriel » pendant le tutoriel (C19).
- La bulle ne cache jamais sa cible ni le bouton à cliquer : elle se place du côté où il y a la place (vérification à l'œil sur
  chaque étape, captures).

**Maquette** (branche `maquette/156-tutoriel-guide`, jamais fusionnée, `ARCANUM_MAQUETTE_156=<étape>` : bulle et surlignage
dessinés en dur sur l'écran du jeu) : captures `captures/m156-1_3.png` (bulle à côté d'une carte de la main),
`captures/m156-1_5.png` (case du plateau), `captures/m156-b1.png` (bulle centrée). Vu sur la maquette : la bulle de 1.5
  cache les Chevaucheurs de loups qu'elle cite ; la bulle choisit son côté en évitant aussi les autres éléments que nomme
  l'étape (vérification à l'œil). En 1.2, « Ce fil » suppose la mise en forme A de la spec #159 ; une autre forme changerait
  ce mot.

**Parties préparées** : `tutoriel-tour-2` (tutoriel à l'étape 2.1, sauvegardé au début du tour 2) et `tutoriel-tour-3` (à
l'étape 3.1), pour vérifier à l'œil les bulles du combat et de l'exploration sans rejouer le tour 1. Chaque étape est vérifiée
une fois, à l'œil, avec une capture, dans le fil d'écran.

### Raccourcis clavier

- **Entrée** : « Suivant » (ou « Terminer le tutoriel ») quand la bulle en a un. Aucun conflit : pendant une bulle « Suivant »,
  aucune action n'est légale, donc ni fin du tour ni validation de combat. Reporté dans `docs/raccourcis.md`.
- Les touches existantes suivent le filtre : une touche dont l'action n'est pas acceptée ne fait rien (ex. I pour Interagir
  hors de 1.6).

## Hors périmètre

- Explication à la première occurrence d'une situation après le tutoriel (repos, Blessures, soin, clairière, sites, fin de
  manche, nuit, joueur fantôme) : #157.
- Tutoriel d'un autre scénario, d'un autre héros, ou avec le joueur fantôme.
- Rejouer une étape, revenir en arrière dans le tutoriel, reprendre un tutoriel quitté.
- Voix, animation de la figurine ou flèches sur le plateau autres que le surlignage.

## Tests existants modifiés

Cherchés là où c'est utilisé : `grep -rn 'fn legal_actions\|\.legal_actions()' crates/arcanum-ui` (le filtre passe par
`GameSession::legal_actions`), `grep -rn 'NewGameForm {' crates` (un champ `tutorial` de plus au formulaire),
`grep -rn 'SaveGame {' crates` (un champ de plus à la sauvegarde). À relever dans le plan d'implémentation, avant les tests
rouges : chaque construction littérale de `NewGameForm` et de `SaveGame`, et les tests des étapes Scénario et Options qui les
décrivent case par case (spec 078, spec 061 C41). Le formulaire par défaut (`NewGameForm::default`, spec 078 C1) a le tutoriel coché : un test qui
lance une partie depuis le formulaire par défaut en attend une partie libre, qu'il faudra décocher explicitement.

## Décisions

Mathieu, 2026-12-03 :

- **Q1** — La case « Tutoriel » est sur l'étape Scénario, sous la fiche de Première reconnaissance, et non à l'étape Options :
  le tutoriel imposant le héros, le joueur doit la voir avant de le choisir (C2, Interface).
- **Q2** — Tovak, graine 4, sans joueur fantôme.
- **Q3** — « Suivant » sur les bulles d'explication ; pas de bouton qui joue l'action à la place du joueur.
- **Q4** — Trois tours guidés ; l'annonce de la fin de manche (deck vide) est laissée à #157.

## Questions ouvertes

Aucune.
