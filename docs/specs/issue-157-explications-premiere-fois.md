# #157 — Explication à la première occurrence

- Statut : validée (Mathieu, 2026-12-04)
- Modifiée par la spec [#472](issue-472-refonte-du-tutoriel.md) : `dummy_round_end` et `night_source`, textes et cibles revus
- Issue : #157 (Epic #97 Tutoriel et aide aux règles en jeu, milestone v0.3.0)
- Dépend de : spec #156 (tutoriel guidé : bulle, voile, surlignage, filtre des actions, sauvegarde de l'étape)
- Livret : MKUE p. 4 à 11 (règles expliquées, voir Règles), p. 18 (*First Reconnaissance*, fin du scénario) ; cartes de site
  (`../mage-knight/docs/regles/cartes/sites-et-cites.md`)
- Crates touchées : arcanum-ui, arcanum-persistance (un champ de la sauvegarde), assets/i18n. **Pas arcanum-core.**

## Objectif

Après les tours guidés du tutoriel, la partie est libre, mais la première fois qu'une situation nouvelle se présente
(fin de manche possible, nouvelle manche, Nuit, première Blessure, phases du premier combat libre, site jamais vu, cité
révélée…), la bulle du tutoriel l'explique en quelques lignes, avec « Compris ». Chaque explication ne vient qu'une fois
par partie. Rien de cela hors tutoriel : un joueur qui décoche « Tutoriel », ou qui le quitte, n'en voit aucune.

Le moteur n'est pas touché : l'écran reconnaît chaque situation dans la vue (et, pour la fin de manche, dans les actions
légales), comme les conditions de fin des étapes de la spec #156.

## Règles

La spec n'ajoute ni ne change aucune règle : elle explique celles que le moteur applique déjà. Chaque explication renvoie
ici, pas à l'écran, à la règle qui fait foi :

- **Annoncer la fin de la manche** (MKUE p. 6, 3.a à 3.c ; p. 4, 4.b) : `round_end`.
- **Préparer une nouvelle manche** : Source relancée, nouvelle offre d'unités, offres rafraîchies, tactiques reprises,
  deck remélangé, unités prêtes (MKUE p. 4, 2.b à 2.g et 3) : `new_round`.
- **Nuit** : coût de la forêt et du désert (MKUE p. 7, 3, note), mana noir utilisable et or inutilisable (MKUE p. 5,
  *Using Mana*, 3.b et 3.c), effet renforcé des sorts (MKUE p. 4, *Deed Cards*, 3) : `night`.
- **Blessures, soin, repos** (MKUE p. 11, *Wounds and Healing* ; p. 6, *Resting*) : `wound`.
- **Phases du combat, ce qu'on y fait** (MKUE p. 9, *Ranged and Siege Attack Phase*, *Block Phase*, *Assign Damage
  Phase* ; p. 10, *Attack Phase*) : `combat_ranged`, `combat_block`, `combat_damage`, `combat_attack`. C'est la phrase
  « que faire » sous les phases, écartée d'un affichage permanent (Mathieu, 2026-12-02, Epic #97).
- **Niveau impair** (MKUE p. 11, *End of the Turn*, 6.a) : `odd_level`. Le niveau pair est expliqué par le tutoriel (2.16).
- **Sorts** (MKUE p. 4, *Deed Cards*, 3) : `spell`. **Artefacts** (MKUE p. 4, *Deed Cards*, 4) : `artifact`.
- **Sites** (cartes de site *Monastery*, *Mage Tower*, *Keep*, *Magical Glade*, *Dungeon*, *Tomb*, *Monster Den*,
  *Spawning Grounds*, *Ancient Ruins*) : `site_monastery`, `site_mage_tower`, `site_keep`, `site_glade`,
  `site_dungeon` (donjon et tombeau), `site_den` (antre et Sombre Terrier), `site_ruins`.
- **Cité révélée, fin du scénario** (MKUE p. 18, *First Reconnaissance*, *Scenario End* ; p. 7, cités révélées) :
  `city_revealed`.

Hors des tours guidés, rien de ce qui est déjà expliqué par le tutoriel n'est répété : village, recrutement, mine,
ennemis errants, défi, exploration, niveau pair.

## Modèle

Termes du glossaire utilisés : Tutoriel, Étape du tutoriel (spec #156), Manche, Nuit, Blessure, Repos, Soin, Phase (de
combat), Niveau, Sort, Artefact, Monastère, Tour de mage, Forteresse, Clairière magique, Donjon, Tombeau, Antre, Ruines,
Cité. **Terme nouveau, ajouté au glossaire** (section Nouvelle partie) :

| Français | Code | Sens |
|---|---|---|
| Explication (du tutoriel) | `Explanation` (UI) | Bulle « Compris » qui explique une situation la première fois qu'elle se présente, après les tours guidés du tutoriel (spec #157). |

**Rien de nouveau dans l'état du jeu.** Côté client :

- **La liste des explications** (`EXPLANATIONS`, arcanum-ui) : dans l'ordre du tableau ci-dessous, chacune avec son
  identifiant, sa clé de texte, sa **cible** (comme une étape, spec #156) et sa **situation** : une condition lue dans la
  vue et les actions légales.
- **Les explications en cours** (`GameSession::explanations`) : absentes hors tutoriel ; présentes, l'ensemble des
  explications déjà vues dans cette partie. Elles commencent vides quand le joueur clique « Terminer le tutoriel » sur E1
  (spec #156, C18) et disparaissent avec « Quitter le tutoriel » (pendant les tours guidés ou sur une explication).
- **L'explication affichée** : après chaque décision du joueur (et au chargement), la session cherche, dans l'ordre de la
  liste, la première explication pas encore vue dont la situation est vraie, et l'affiche. « Compris » la marque vue et
  cherche la suivante (deux situations ensemble : deux bulles successives, ex. `new_round` puis `night`).
- **Dans la sauvegarde** : `SaveGame::explained`, la liste des identifiants vus, absente hors explications (`serde(default)`,
  non écrite si absente, comme `SaveGame::tutorial`). Une explication affichée et pas encore « comprise » n'est pas
  sauvegardée comme vue : elle revient au chargement. Un identifiant inconnu au chargement est ignoré.

**Filtre des actions** : pendant une explication, `legal_actions()` est vide et le retour en arrière sans effet, comme
pendant une bulle « Suivant » (spec #156, C9, C16) : la situation ne peut pas disparaître sous la bulle. Hors bulle, le
moteur décide seul (plus de filtre ni de retour en arrière bloqué, spec #156, C18).

### Départ et préconditions (essai de faisabilité)

Pas de parcours : chaque situation se teste sur un **état posé** (`session_of`, événements écrits par le test, comme
`fin_de_manche.rs` ou `deroule_combat.rs`), avec les explications activées par la session (`with_explanations`, à côté de
`with_tutorial`). Le hasard ne sert à rien ici : la situation est ce qu'on vérifie, pas ce qu'on attend.

Un seul enchaînement vient du tutoriel, vérifié par un essai jetable (`#[ignore]`, non commité) qui prolonge le parcours
C1 de la spec #156 (Tovak, graine 4) : **après « Terminer le tutoriel »**, au début du tour 4, le deck est vide
(main de 5 cartes, manche 1, Jour) et `AnnounceEndOfRound` est parmi les actions légales du moteur : `round_end` est la
première explication que voit le joueur (C2). L'essai a ensuite annoncé la fin de la manche : manche 2, Nuit, choix de la
tactique ouvert, soit `new_round` puis `night` (C8). Une seule graine, imposée : pas de seuil de robustesse.

## Les explications

Situation : condition lue dans la vue (`PlayerView`) et les actions légales du moteur (avant le filtre). Une explication de
site est vraie quand la figurine est **sur ou à côté** d'un site de ce type, encore à visiter ou à conquérir (pas un
monastère incendié, une forteresse possédée, des ruines vidées) : l'explication vient avant que le joueur ne décide d'y
entrer.

| Identifiant | Situation (vue) | Cible surlignée |
|---|---|---|
| `round_end` | `AnnounceEndOfRound` parmi les actions légales | le bouton « Annoncer la fin de la manche » |
| `new_round` | `round` ≥ 2 et `tactic_choice` non vide | la fenêtre des tactiques (les cartes et « Valider ») ; la bulle est dessous (issue #493) |
| `night` | `time_of_day` = Nuit | la Source |
| `wound` | une Blessure dans `hand` | la première Blessure de la main |
| `rest` | une Blessure dans `hand` et `can_rest` (spec #221) | le bouton « Fin du tour » |
| `combat_ranged` | `combat`, phase à distance et de siège | la barre des phases du combat |
| `combat_block` | `combat`, phase de parade | la barre des phases du combat |
| `combat_damage` | `combat`, phase des dégâts, avec une attaque non parée | la barre des phases du combat |
| `combat_attack` | `combat`, phase d'attaque | la barre des phases du combat |
| `odd_level` | `level` ≥ 3 | aucune (bulle au centre) |
| `spell` | un sort dans `hand` | le premier sort de la main |
| `artifact` | un artefact dans `hand` | le premier artefact de la main |
| `site_monastery` | monastère sur ou à côté de `figure` | la case du site |
| `site_mage_tower` | tour de mage, idem | la case du site |
| `site_keep` | forteresse, idem | la case du site |
| `site_glade` | clairière magique, idem | la case du site |
| `site_dungeon` | donjon ou tombeau, idem | la case du site |
| `site_den` | antre ou Sombre Terrier, idem | la case du site |
| `site_ruins` | ruines, idem | la case du site |
| `city_revealed` | une cité dans `cities` | la case de la cité |

Les quatre explications de combat ne viennent qu'au **premier combat libre** : le combat du tour 2 du tutoriel est
expliqué par ses étapes, et n'en marque aucune vue (les explications commencent après E1). `combat_damage` ne vient que si
une attaque reste à répartir : un combat sans dégâts la garde pour plus tard.

## Actions et événements

Aucune action ni aucun événement nouveaux.

## Comportements attendus

Tests de l'UI sur `GameSession` (pas d'egui), dans `arcanum-ui/tests/explications.rs`, sauf mention.

**Début et fin**

- **C1** — « Terminer le tutoriel » sur E1 active les explications, vides ; « Quitter le tutoriel » pendant les tours
  guidés ne les active pas (`finishing_the_tutorial_starts_explanations`, `quitting_the_tutorial_skips_explanations`).
- **C2** — Prolongement du parcours de la spec #156 (C1, Tovak, graine 4) : après « Terminer le tutoriel », la bulle
  affichée est `round_end`, sa cible le bouton d'annonce ; « Compris », puis `site_glade` (la mine (4, −4) est voisine de
  la clairière magique (4, −3), relevé à l'implémentation) ; « Compris », puis annoncer la fin de la manche : `new_round`,
  puis `night` (`round_end_follows_the_tutorial`, `tutoriel.rs`).
- **C3** — Une partie sans tutoriel (case décochée, ou sauvegarde d'avant cette spec) n'affiche aucune explication, même dans
  chaque situation du tableau (`no_explanation_outside_the_tutorial`).
- **C4** — « Quitter le tutoriel » sur une explication : plus aucune explication dans la partie, et la sauvegarde n'a plus
  le champ (`quitting_stops_explanations`).

**Déroulé**

- **C5** — Chaque situation du tableau, posée, affiche son explication avec sa clé de texte et sa cible
  (`each_situation_shows_its_explanation`, un cas par ligne ; MKUE renvoyé par ligne dans Règles).
- **C6** — Pendant une explication, `legal_actions()` est vide et `Command::Undo` sans effet ; « Compris » rend les actions
  du moteur (`explanation_blocks_actions_until_understood`).
- **C7** — Une explication comprise ne revient plus dans la partie, même quand sa situation se représente (deuxième Blessure,
  deuxième monastère, manche 3) (`explanation_comes_once`).
- **C8** — Deux situations ensemble s'expliquent l'une après l'autre, dans l'ordre du tableau : début de la manche 2 de Nuit,
  `new_round` puis `night` (`simultaneous_situations_follow_the_list`).
- **C9** — Les explications de combat suivent la phase : `combat_ranged` à l'ouverture du combat, `combat_block` au passage à
  la parade, `combat_attack` à la phase d'attaque ; `combat_damage` n'apparaît pas si toutes les attaques sont parées, et
  apparaît au combat suivant qui a des dégâts (`combat_explanations_follow_the_phase`).
- **C10** — Une explication de site vient à côté du site comme dessus (case voisine d'un monastère : `site_monastery`) ; pas
  pour un monastère incendié (`site_explanation_when_next_to_it`).
- **C11** — Donjon puis tombeau : une seule explication `site_dungeon` (`dungeon_and_tomb_share_an_explanation`).

**Sauvegarde**

- **C12** — Une sauvegarde pendant les explications écrit les identifiants vus ; la recharger garde ces explications vues et
  réaffiche celle qui n'était pas encore comprise (`explained_survive_save_and_load`).
- **C13** — Hors explications (partie normale, tutoriel quitté, tours guidés en cours), la sauvegarde n'écrit pas le champ ;
  une sauvegarde sans le champ se charge sans explications ; un identifiant inconnu est ignoré
  (`save_without_explanations_has_no_field`, persistance ; témoins du format inchangés).

## Cas limites et refus

- **L1** — Situation déjà vraie au chargement d'une sauvegarde (Nuit, Blessure en main) : l'explication s'affiche au
  chargement si elle n'est pas vue (C12).
- **L2** — Retour en arrière (hors bulle) qui défait une situation expliquée : l'explication reste vue (rien ne se
  « dé-explique »).
- **L3** — Fin de partie : aucune explication sur l'écran de fin (les situations ne se cherchent que si la partie continue).
- **L4** — Assaut d'une forteresse depuis une case voisine sans s'y être arrêté : la case voisine a déjà déclenché
  `site_keep` (C10), avant la décision d'assaut.
- **L5** — Une préférence « Animations » coupée ne change rien (surlignage sans pulsation, spec #156).

## Information cachée

Aucun champ de vue nouveau. Les situations lisent : `round`, `tactic_choice`, `time_of_day`, `hand`, `combat` (phase,
attaques non parées), `level`, `figure`, `map` (sites), `burned_monasteries`, `shields`, `ruins`, `cities`, `game_end`.
Rien de caché : une forteresse non révélée l'est par sa case, pas par ses défenseurs.

## Libellés (i18n)

Clés réutilisées (relues dans `fr.json` de `main`) : `tutorial.quit` (« Quitter le tutoriel »), `round.announce.button`
(« Annoncer la fin de la manche », cité dans `round_end`).

Clés nouvelles (fr / en), ponctuation courante seulement :

| Clé | fr | en |
|---|---|---|
| `tutorial.got_it` | Compris | Got it |
| `tutorial.explanation_title` | Tutoriel : première fois | Tutorial: first time |

Textes (`tutorial.explain.<identifiant>`), sans paramètre :

| Clé | fr | en |
|---|---|---|
| `round_end` | Votre deck est vide. Au début d'un tel tour, vous pouvez annoncer la fin de la manche au lieu de jouer : vos cartes en main sont remélangées sans être jouées. Vous pouvez aussi jouer ce tour avec les cartes qui vous restent, et annoncer au tour suivant. | Your deck is empty. At the start of such a turn you may announce the end of the round instead of playing: the cards in your hand are shuffled back without being played. You may also play this turn with the cards you have left, and announce next turn. |
| `new_round` | Nouvelle manche : votre deck est remélangé avec votre défausse, vos unités sont prêtes à nouveau, la Source est relancée et les offres renouvelées. Choisissez une nouvelle tactique pour cette manche. | A new round: your deck is shuffled with your discard pile, your units are ready again, the Source is rerolled and the offers are refreshed. Choose a new Tactic for this round. |
| `night` | C'est la Nuit. La forêt coûte 5 au lieu de 3, le désert 3 au lieu de 5. Le mana or ne sert plus ; le mana noir, oui : il paie l'effet renforcé des sorts, avec la couleur du sort. Les dés noirs de la Source deviennent utilisables, les dés or non. | It is Night. Forest costs 5 instead of 3, desert 3 instead of 5. Gold mana can no longer be used; black mana can: it pays for the stronger effect of spells, along with the spell's color. Black dice in the Source become usable, gold dice do not. |
| `wound` | Vous êtes blessé : une Blessure est arrivée dans votre main. Elle ne se joue pas et occupe une place : ne les laissez pas s'accumuler. Vous pouvez vous en débarrasser grâce à un effet de Soin que vous produirez ou achèterez dans un village ou un monastère. Les clairières magiques permettent également de se débarrasser d'une Blessure. | You are wounded: a Wound has come into your hand. It cannot be played and takes up room: do not let them pile up. You can get rid of them with a Heal effect that you produce or buy in a village or a monastery. Magical glades also let you get rid of a Wound. |
| `combat_ranged` | Phase des attaques à distance : seules les attaques à distance et de siège comptent. Un ennemi vaincu maintenant ne vous attaque pas. Vous rencontrerez parfois des ennemis fortifiés : seules les attaques de siège seront alors possibles. Si l'ennemi est doublement fortifié, il ne peut pas être ciblé pendant cette phase.\nRien à faire ? Passez à la phase suivante. | Ranged attack phase: only ranged and siege attacks count. An enemy defeated now does not attack you. You will sometimes meet fortified enemies: only siege attacks are then possible. A doubly fortified enemy cannot be targeted during this phase.\nNothing to do? Go on to the next phase. |
| `combat_block` | Phase de parade : choisissez un ennemi, jouez des parades au moins égales à son attaque, puis validez. Un ennemi non paré vous infligera l'intégralité de ses dégâts : parer partiellement une attaque ne sert donc à rien, c'est tout ou rien. | Block phase: choose an enemy, play blocks at least equal to its attack, then resolve. An unblocked enemy deals you all of its damage: blocking part of an attack is useless, it is all or nothing. |
| `combat_damage` | Phase des dégâts : répartissez l'attaque non parée entre vos unités et votre héros. Chaque tranche égale à votre armure vous donne une Blessure ; une unité blessée ne sert plus avant d'être soignée. | Damage phase: split the unblocked attack between your units and your hero. Each chunk equal to your armor gives you a Wound; a wounded unit cannot be used until healed. |
| `combat_attack` | Phase d'attaque : atteignez au moins la valeur d'armure d'un ennemi pour le vaincre et gagner sa gloire. Vous pouvez aussi utiliser vos attaques à distance ou de siège pendant cette phase. | Attack phase: reach at least an enemy's armor value to defeat it and gain its Fame. You can also use your ranged or siege attacks during this phase. |
| `odd_level` | Niveau impair : votre armure ou votre limite de main augmente, et vous gagnez un jeton de commandement pour diriger une unité de plus. | Odd level: your armor or your hand limit goes up, and you gain a command token to lead one more unit. |
| `spell` | Un sort : son effet de base se paie avec un mana de sa couleur. Son effet renforcé ne se lance que la Nuit, en ajoutant un mana noir. | A spell: its basic effect is paid with one mana of its color. Its stronger effect can only be cast at Night, adding one black mana. |
| `artifact` | Un artefact : son effet de base se joue comme une carte. Son effet renforcé est puissant, mais l'artefact est alors détruit. | An artifact: its basic effect is played like a card. Its stronger effect is powerful, but the artifact is then destroyed. |
| `site_monastery` | Un monastère : on y interagit pour acheter du Soin (2 Influence le point), recruter, ou acheter l'action avancée qu'il propose (6 Influence). Vous pouvez aussi tenter de l'incendier pour voler l'artefact qu'il cache : il vous en coûtera 3 points de réputation et vous devrez remporter un combat contre le gardien du monastère. | A monastery: interact there to buy Healing (2 Influence a point), to recruit, or to buy the advanced action it offers (6 Influence). You can also try to burn it down to steal the artifact it hides: it costs you 3 Reputation and you must win a combat against the monastery's guardian. |
| `site_mage_tower` | Une tour de mage, défendue par un ennemi caché et fortifié. L'assaillir coûte 1 de réputation ; conquise, elle donne un sort, puis on peut y en acheter. | A mage tower, defended by a hidden fortified enemy. Assaulting it costs 1 Reputation; once conquered it gives a spell, and you can then buy more there. |
| `site_keep` | Une forteresse, gardée par un ennemi caché et fortifié. L'assaillir coûte 1 de réputation ; conquise, elle augmente votre limite de main de 1 par forteresse possédée quand vous finissez votre tour dessus ou à côté. | A keep, guarded by a hidden fortified enemy. Assaulting it costs 1 Reputation; once conquered, it raises your hand limit by 1 for each keep you own when you end your turn on or next to it. |
| `site_glade` | Une clairière magique : au début de votre tour, elle donne un mana (or le jour, noir la nuit) ; finir le tour dessus permet de jeter une Blessure de la main ou de la défausse. | A magical glade: at the start of your turn it gives one mana (gold by day, black at night); ending your turn on it lets you throw away a Wound from your hand or discard pile. |
| `site_dungeon` | Un donjon ou un tombeau : on y entre comme action du tour, sans ses unités, et le combat s'y joue avec les règles de la Nuit. Vaincre l'ennemi rapporte un sort ou un artefact (donjon), voire les deux (tombeau). | A dungeon or a tomb: you go in as your action for the turn, without your units, and the fight follows Night rules. Defeating the enemy earns a spell or an artifact (dungeon), or even both (tomb). |
| `site_den` | Un antre ou un Sombre Terrier : y entrer, comme action du tour, déclenche un combat contre un ennemi (antre) ou deux (Sombre Terrier) tirés au hasard. Vaincus, ils rapportent des cristaux, et un artefact au Sombre Terrier. | A monster den or spawning grounds: entering, as your action for the turn, starts a combat against one random enemy (den) or two (spawning grounds). Once defeated, they give crystals, and an artifact at the spawning grounds. |
| `site_ruins` | Des ruines : on y entre comme action du tour. Selon leur jeton, on y trouve un autel (3 mana de sa couleur pour 7 gloire) ou des ennemis à vaincre pour la récompense indiquée. | Ruins: you enter them as your action for the turn. Depending on their token, you find an altar (3 mana of its color for 7 Fame) or enemies to defeat for the reward shown. |
| `city_revealed` | Vous avez révélé la cité : c'est le but de la reconnaissance. Vous jouez encore un dernier tour, puis la partie se termine et votre gloire est comptée. Dans d'autres scénarios, il faudra généralement conquérir les cités. | You have revealed the city: that is the goal of the reconnaissance. You play one last turn, then the game ends and your Fame is scored. In other scenarios, you will usually have to conquer the cities. |

Textes de `wound`, des phases de combat, `site_monastery`, `site_keep`, `site_dungeon` et `city_revealed` réécrits
par Mathieu (revue de la PR #184, 2026-12-04) ; « \n » marque un saut de ligne (`combat_ranged`). Textes des sites relus contre les cartes de site (`../mage-knight/docs/regles/cartes/sites-et-cites.md`) : chiffres et
récompenses simplifiés, jamais contredits. Noms anglais des sites relus dans `en.json` à l'implémentation.

**Texte de E1 modifié** (`tutorial.step.e1`), puisque `round_end` prend le relais : « Vous connaissez l'essentiel. La suite
est libre ; chaque situation nouvelle vous sera expliquée la première fois. Bonne reconnaissance ! » / « You know the
essentials. From now on you play freely; each new situation will be explained the first time it comes up. Good scouting! »

## Interface

- **Bulle** : celle de la spec #156 (cadre, voile, pointe, surlignage pulsé, placement du côté libre), avec en haut
  `tutorial.explanation_title` au lieu de `tutorial.progress`, à droite « Compris » (Entrée), à gauche « Quitter le
  tutoriel » (C5, C6, C4 ; aspect : vérification à l'œil).
- **Cible** : celle du tableau ; aucune pour `odd_level` (bulle au centre). La fenêtre des tactiques, le bouton d'annonce et
  la Source se relèvent déjà comme cibles (spec #156) ; la Source et la Blessure de la main sont des cibles nouvelles (C5 ;
  surlignage : vérification à l'œil).
- **Menu** : « Quitter le tutoriel » reste dans le Menu tant que les explications sont actives (C4).

**Parties préparées** : `explications-fin-de-manche` (tutoriel fini, début du tour 4 : `round_end`), `explications-nuit`
(manche 2 de Nuit, choix de la tactique : `new_round` puis `night`), `explications-combat` (combat libre contre un
ennemi qu'on ne peut pas parer entièrement : les quatre phases). Chaque explication des sites est vérifiée à l'œil sur une
capture prise depuis une partie de sandbox où la figurine est voisine du site.

### Raccourcis clavier

- **Entrée** : « Compris », comme « Suivant » (spec #156). Aucun conflit : pendant une explication, aucune action n'est
  légale. Reporté dans `docs/raccourcis.md`.

## Hors périmètre

- Explications hors tutoriel, réglage permanent « aides » dans les préférences, ou réactivation d'explications vues.
- Joueur fantôme (le tutoriel se joue sans), combat contre plusieurs ennemis, capacités d'ennemis (déjà dans les
  infobulles), retrait forcé, héros assommé, cristaux au-delà de la mine, tactiques une par une.
- Explications d'autres scénarios que Première reconnaissance (la cité « à conquérir »).

## Tests existants modifiés

Cherchés là où c'est utilisé : `grep -rn 'SaveGame {' crates` (un champ de plus à la sauvegarde),
`grep -rn 'QuitTutorial\|TutorialNext\|tutorial_bubble' crates` (« Terminer le tutoriel » active les explications ; la
bulle sert aussi aux explications), `grep -rn '"e1"' crates` (texte de E1 changé). À relever dans le plan
d'implémentation, avant les tests rouges : `tutoriel.rs` (C18 de la spec #156, `finishing_the_tutorial_frees_the_game`,
qui attend une partie libre sans bulle après E1 : elle en aura une, `round_end`), chaque construction littérale de
`SaveGame`.

## Décisions

Mathieu, 2026-12-04 :

- **Q1** — Les quatre explications de combat au premier combat libre (à distance, parade, dégâts s'il y en a, attaque).
- **Q2** — « Quitter le tutoriel » pendant les tours guidés coupe aussi les explications : le joueur a choisi de partir (C1).
- **Q3** — Les 19 explications du tableau, sans ajout ni retrait.
- Textes de `wound`, des phases de combat, `site_monastery`, `site_keep`, `site_dungeon` et `city_revealed` réécrits
  (revue de la PR #184), traduits en anglais. Monastère incendié : 3 points de réputation, pas d'Influence (carte de site
  *Monastery*, *Burning a Monastery*).

## Questions ouvertes

Aucune.
