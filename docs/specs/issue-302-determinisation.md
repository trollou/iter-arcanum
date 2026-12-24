# #302 — Déterminisation : un état plausible depuis la vue du joueur

- Statut : implémentée (validée par Mathieu, 2026-12-24)
- Issue : #302 (Epic #301, milestone v0.7.0)
- Dépend de : spec #201 (simulateur scellé, ADR 0011), #299 (arène), #191 (vue à plusieurs), #197 (assaut coopératif), #206 (main montrée), 060 (Provisions)
- Livret : MKUE p. 3 (pioches, piles, main), p. 4 (2.c à 2.g), p. 5 (*"Gain" Effects* 3, *Reverting*), p. 13 (2.d), p. 15 (décompte)
- Crates touchées : arcanum-core ; arcanum-players (joueur heuristique, tests)
- Maquette : branche `maquette/302-determinisation`
- Sans objet : Actions et événements, Libellés, Interface, Raccourcis clavier

## Objectif

Donner à un joueur automatique des états de partie complets et plausibles : ce qu'il voit y est exact, tout ce qu'il ne voit
pas y est tiré au hasard parmi ce qui reste possible. L'ISMCTS (#303) y simulera au-delà du premier point de non-retour, sans
triche. Le joueur humain ne voit aucun changement, à une correction du décompte près (C10).

## Règles

- **Ce qui est caché** (MKUE p. 3 ; p. 4, 2.c à 2.g) : main des autres, ordre des decks, pioches, piles de jetons, tuiles non
  posées, jetons face cachée. Les défausses sont consultables (Compendium, *Miscellaneous* S2) : le contenu d'un deck, main
  comprise pour les autres, se déduit donc des cartes visibles.
- **Pioches communes** (Compendium, *Miscellaneous* S18) : jamais remélangées. Une carte remise dessous y garde sa place.
- **Carte gagnée** (MKUE p. 5, *"Gain" Effects* 3) : posée devant tous, sa place est connue de tous.
- **Provisions** (spec 060, Q4) : les cartes sous la tactique ne sont connues de personne, leur propriétaire compris.
- **Héros invitable** (MKUE p. 13, 2.d) : pouvoir l'inviter apprend au joueur actif qu'il a en main une carte autre qu'une Blessure ;
  ne pas le pouvoir, toutes les autres conditions remplies, lui apprend qu'il n'en a pas. Le tirage garde ce fait (C9).
- **Décompte** (MKUE p. 15) : il porte sur toutes les cartes du joueur, celles sous Provisions comprises.

## Modèle

Deux termes nouveaux au glossaire : **déterminisation** et **place connue**.

**Le tirage.** Le moteur part de sa copie scellée (`SimNode`, ADR 0011) et **remélange entre elles les choses cachées**, au lieu de
reconstruire un `GameState` depuis `PlayerView` (D1). Chaque réserve est triée avant son tirage : le résultat ne dépend que de
l'ensemble des objets et des places, jamais de l'ordre vrai. L'état rendu ne contient plus de secret, donc un joueur peut le recevoir :
`SimNode::determinize(graine) -> GameState`. La graine vient du joueur, jamais du générateur de la partie.

| Caché | Tiré parmi |
|---|---|
| Deck du joueur, ses cartes sous Provisions | ses cartes non visibles, deck et Provisions confondus |
| Main, deck et Provisions d'un autre joueur | ses cartes non visibles, les trois confondus |
| Deck et compétences du fantôme, piles de compétences | leur contenu, ordre seul |
| Pioches communes | leur contenu, ordre seul |
| Pioche de tuiles | tuiles ni posées ni connues, écartées comprises ; mêmes dos, même nombre de cités. L'ordre par numéro de la Première reconnaissance est public et ne bouge pas |
| Piles d'ennemis et défenseurs face cachée | jetons de même couleur, pile et cases confondues ; les jetons déjà répartis d'un assaut coopératif sont publics |
| Pile de ruines et ruines face cachée | ces jetons, confondus |
| Graine des sièges automatiques | remise à 0 |

**Places connues** (D2). Deux données nouvelles dans l'état, tenues par `apply` : les cartes de chaque joueur, et celles des pioches
communes, dont la place cachée est connue de tous.

- Retenues : carte gagnée sur le deck ou en main, Blessure prise en main ou donnée par un adversaire, carte reprise en main devant tous,
  Temporisation, Méditation, main montrée et carte volée par Lecture d'esprit, carte remise sous sa pioche commune.
- Oubliées : cartes d'un mélange du deck ou de la Longue Nuit ; toutes celles du joueur quand il cherche une carte dans son deck ou y mélange des cartes.
- Une carte qui passe du deck à la main reste connue : chacun sait que la carte du dessus vient d'être piochée.
- Une Blessure donnée peut ne pas être posée : la place est retenue là où `apply` pose la carte, jamais déduite après coup de sa place
  réelle, ce qui serait une fuite.

**Essai de faisabilité.** Sur la maquette : `crates/arcanum-players/tests/essai_determinisation.rs` (commande en tête), un tirage à chaque
décision, les 16 configurations de l'arène, C1, C2 et C7 vérifiés à chaque fois.

| Joueur | Parties | États tirés | Écarts | Suites jouées jusqu'à la fin |
|---|---|---|---|---|
| Aléatoire, sans interactions | 80 | 35 779 | 0 | 403 sur 404 |
| Aléatoire, avec interactions | 128 | 52 785 | 0 | 600 sur 601 |
| Normal, avec interactions | 16 | 7 838 | 0 | 90 sur 90 |
| Normal, coopérations seules | 20 | 11 134 | 0 | 124 sur 124 |

- Les deux suites non finies ont atteint le plafond de 5 000 coups au hasard, sans erreur.
- L'essai a d'abord trouvé des écarts, tous corrigés : décompte (C10) et héros invitable (C9, vu seulement avec Normal).
- Coût en release, un seul essai à la fois : 18 à 19 µs par tirage, dont 5 µs de copie de l'état.
- Aucune main montrée ne s'est présentée : C5 la couvre par un état posé.
- La maquette apporte `determinize.rs`, le suivi des places connues, C8 à C11 et l'essai lui-même, à reprendre après les tests rouges.

## Comportements attendus

Tests dans `crates/arcanum-core/tests/determinisation.rs`, sauf mention contraire.

- **C1** — Étant donné une partie en cours, quand le moteur tire un état pour le joueur qui décide, alors sa vue et ses actions légales y
  sont les mêmes que dans la vraie partie (`drawn_state_looks_the_same_to_the_player`).
- **C2** — Aucune fuite : deux états qui ne diffèrent que par le caché donnent le même état tiré à graine égale ; en particulier, tirer avec
  la graine b depuis un état déjà tiré avec a revient à tirer avec b depuis le vrai (`draw_does_not_depend_on_the_hidden_truth`).
- **C3** — Même graine, même état ; sur 200 graines, chaque carte du deck passe au moins une fois au-dessus
  (`same_seed_same_draw`, `every_card_can_come_on_top`).
- **C4** — Une ligne du tableau, un test : ce qui est caché change d'une graine à l'autre, rien ne se perd ni ne se double, et ce qui est
  public (tailles, dos, nombre de cités, couleurs, parts d'un assaut, ordre des tuiles de la Première reconnaissance) ne bouge pas
  (`redraws_own_deck`, `redraws_rival_hand_and_deck`, `redraws_dummy`, `redraws_common_decks`, `redraws_tiles`, `redraws_enemies`,
  `redraws_ruins`, `resets_ai_seeds`).
- **C5** — Une carte à place connue ne bouge pas : sort acheté sur le deck, Blessure prise en main par un adversaire, main montrée par Lecture
  d'esprit, carte remise sous sa pioche. Un cas par événement cité au Modèle (`known_cards_stay_in_place`) — MKUE p. 5, *"Gain" Effects* 3.
- **C6** — Après un mélange de son deck, une carte connue est tirée comme les autres (`shuffle_forgets_known_cards`).
- **C7** — Une partie se joue jusqu'à sa fin depuis un état tiré, par des joueurs aléatoires, sans erreur, dans chaque scénario
  (`drawn_game_can_be_finished`, arcanum-players, `tests/determinisation.rs`).
- **C8** — `PlayerView::deck_cards` contient aussi les cartes sous Provisions, triées avec les autres ; `deck_size` reste la taille du deck. Aujourd'hui,
  leur absence permet à l'ordinateur de les déduire (`deck_cards_hide_the_stored_ones`). Le joueur heuristique lit `deck_size` pour savoir si son deck
  est vide et compter ses tours : il reprend toujours ses cartes de Provisions quand le deck est vide (`tactic_effect_rules`) — spec 060, Q4.
- **C9** — Coopération, Léa peut proposer un assaut à Sam, dont la main et le deck contiennent des Blessures : dans chaque état tiré, Sam a en main une
  carte autre qu'une Blessure et reste invitable. S'il n'a que des Blessures en main, il n'est invitable dans aucun
  (`drawn_partner_stays_invitable`, `drawn_partner_stays_uninvitable`) — MKUE p. 13, 2.d.
- **C10** — `final_score` compte les cartes sous Provisions et la carte écartée par Distorsion temporelle. Aujourd'hui, elles manquent au décompte
  provisoire et à celui d'une partie finie en cours de manche (`score_counts_stored_and_set_aside_cards`) — MKUE p. 15.
- **C11** — Deux nœuds du simulateur qui ne diffèrent que par les places connues restent le même état (`SimNode::same_state`) : Facile et Normal gardent leurs
  doublons (`known_cards_do_not_split_duplicates`, `tests/simulateur.rs`).
- **C12** — Une Blessure donnée à un joueur que son paiement a déjà puni ne pose rien, et aucune place n'est retenue
  (`wound_not_given_is_not_known`) — spec #206.

Par construction, sans test : le tirage décompose `GameState` et `PlayerState` sans `..`, donc un champ ajouté plus tard ne compile qu'une fois
classé visible ou caché.

### Critères mesurés

- **A1** — L'essai repris en test `#[ignore]` : 16 configurations, interactions permises, 5 parties avec le joueur aléatoire et 1 avec Normal,
  graines à partir de 0 : aucun écart sur C1 et C2, aucune erreur dans une suite jouée.
- **A2** — Un tirage coûte moins de 50 µs en moyenne en release, sur ces mêmes parties.
- **A3** — Normal ne perd pas en force avec C8 : Conquête en solitaire, 100 parties, mêmes graines avant et après ; Gloire moyenne à 3 points près (deux
  fois l'erreur entre deux séries), et cités prises pas moins nombreuses à l'erreur près.

**Mesures** (2026-12-24, sur le code de la spec) :

| Critère | Résultat | |
|---|---|---|
| A1 | Hasard : 34 790 états tirés, 0 écart, 393 suites finies sur 394 (l'autre au plafond de 5 000 coups) ; Normal : 7 740 états, 0 écart, 86 sur 86 | atteint |
| A2 | 20 µs par tirage (Hasard) et 40 µs (Normal), d'autres calculs en parallèle ; 18 à 19 µs sur la maquette, seule | atteint |
| A3 | Gloire moyenne 39,4 avant et 40,4 après (écart type 11), cités prises 1 puis 2, graines 1 à 100 ; aucune anomalie | atteint |

Commande de A1 et A2 : `cargo test --release -p arcanum-players --test determinisation -- --ignored --nocapture` (10 minutes).

### Tests existants modifiés

- `tactic_effect_rules` (`crates/arcanum-players/tests/heuristique.rs`) : son « deck vide » vide `deck_cards` ; il met aussi `deck_size` à 0 (C8).

## Cas limites et refus

- **L1** — Réserve d'une seule carte ou vide : rendue telle quelle.
- **L2** — Aucune décision en attente (partie finie) : pas de simulateur, donc pas de tirage, comme aujourd'hui (`Simulator::new`).
- **L3** — Décision hors du tour du joueur (Blessures à répartir, réponse à un assaut) : le tirage se fait pour celui qui décide.
- **L4** — Le tirage ne déduit rien des choix passés ni des invitations possibles aux tours précédents : il est uniforme, sauf le fait gardé par C9.

## Interactions avec l'existant

| Point | Question | Cas |
|---|---|---|
| Nombre de joueurs | Solo, à plusieurs et coopération : main des autres, fantôme, assaut en cours | C4, C7, C9 |
| Ordinateur | Facile et Normal n'utilisent pas le tirage ; seule leur lecture du deck change | C8, C11, A3 |
| Retour en arrière | Les places connues se recalculent en rejouant le journal, comme le reste de l'état | — |
| Sauvegarde | Format inchangé : seul le journal est enregistré, l'état est rejoué au chargement | — |
| Temps de calcul | Copie de l'état un peu plus grosse ; tirage seulement à la demande | A2 |

Non concernés : tutoriel et explications.

## Information cachée

La vue ne gagne aucun champ ; `deck_cards` en dit moins qu'avant (C8). C2 est le cas « deux états identiques sauf l'information cachée » pour tout le
caché à la fois. L'ADR 0011 est complété : un joueur peut recevoir un `GameState`, mais seulement tiré.

## Hors périmètre

- Recherche, budget de temps, niveaux Difficile et Expert : #303. `simulate` n'engage pas les combats forcés comme la boucle de partie : à traiter
  avec #303, qui jouera sur ces états.
- Déduire la main d'un adversaire de ses choix.

## Questions ouvertes

Aucune.

## Décisions

Spec validée telle quelle ; aucun cas modifié.

- **D1** (Mathieu, 2026-12-24) — Le tirage part de la copie scellée du moteur, pas de `PlayerView` comme l'écrivait l'issue : C2 prouve l'absence
  de fuite, et la vue n'a pas à porter tout l'état.
- **D2** (Mathieu, 2026-12-24) — Les places connues sont suivies : sinon l'ordinateur oublierait le sort qu'il vient de poser sur son deck, et la main
  qu'on lui a montrée (C5, C6, C11, C12).
- **D3** (Mathieu, 2026-12-24) — Les deux défauts trouvés sur les cartes sous Provisions sont corrigés dans cette spec (C8, C10), car C1 en dépend.
