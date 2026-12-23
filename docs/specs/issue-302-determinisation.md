# #302 — Déterminisation : un état plausible depuis la vue du joueur

- Statut : brouillon (rédaction en pause depuis le 2026-12-23 : les issues restantes de la v0.6.0 passent avant)
- Issue : #302 (Epic #301, milestone v0.7.0)
- Dépend de : spec #201 (simulateur scellé, ADR 0011), #299 (arène), #191 (vue à plusieurs), 060 (Provisions)
- Livret : MKUE p. 3 (piles, pioches, main), p. 4 (2.c à 2.g), p. 5 (*"Gain" Effects* 3, *Reverting*)
- Crates touchées : arcanum-core ; arcanum-players (tests)
- Maquette : branche `maquette/302-determinisation`
- Sans objet : Actions et événements, Libellés, Interface, Raccourcis clavier

## Objectif

Donner à un joueur automatique des états de partie complets et plausibles : ce qu'il voit y est exact, tout ce qu'il ne voit
pas y est tiré au hasard parmi ce qui reste possible. L'ISMCTS (#303) y simulera au-delà du premier point de non-retour,
sans triche. Le joueur humain ne voit aucun changement, au décompte de C9 près.

## Solution envisagée

Le moteur part de sa copie scellée de l'état (`SimNode`, ADR 0011) et **remélange entre elles les choses cachées**, au lieu de
reconstruire un `GameState` champ par champ depuis `PlayerView`. Chaque réserve est triée avant son tirage : le résultat ne
dépend que de l'ensemble des objets possibles et des places, jamais de l'ordre vrai. L'état rendu ne contient plus de secret,
donc un joueur peut le recevoir (`SimNode::determinize(graine)`). Cet écart à la lettre de l'issue est la question Q1.

| Caché | Tiré parmi |
|---|---|
| Deck du joueur, ses cartes sous Provisions | ses cartes non visibles |
| Main, deck et Provisions d'un autre joueur | ses cartes non visibles, main et deck confondus |
| Deck et compétences du fantôme, piles de compétences | leur contenu, ordre seul |
| Pioches communes | leur contenu, ordre seul |
| Pioche de tuiles | tuiles ni posées ni connues ; mêmes dos, même nombre de cités ; l'ordre par numéro de la Première reconnaissance est public et ne bouge pas |
| Piles d'ennemis et défenseurs face cachée | jetons de même couleur, pile et cases confondues ; les jetons déjà répartis d'un assaut coopératif sont publics |
| Pile de ruines et ruines face cachée | ces jetons, confondus |
| Graine des sièges automatiques | remise à 0 |

**Places connues.** Une carte posée devant tous dans un endroit caché garde sa place : carte gagnée sur le deck, Temporisation,
Méditation, carte ou Blessure prise en main devant tous, carte remise sous sa pioche commune. L'état suit ces cartes par
`apply` ; un mélange qui les contient les oublie. Le journal étant rejoué au chargement, le format de sauvegarde ne devrait
pas changer (à vérifier).

## Comportements envisagés

À détailler et à nommer à la reprise.

- **C1** — La vue et les actions légales du joueur sont les mêmes dans l'état tiré et dans le vrai.
- **C2** — Aucune fuite : retirer avec la graine g depuis un état déjà tiré, ou depuis le vrai, donne le même état.
- **C3** — Même graine, même état ; sur plusieurs graines, chaque possibilité sort.
- **C4** — Une ligne du tableau, un test : rien ne se perd ni ne se double.
- **C5** — Une carte à place connue ne bouge pas ; après un mélange, elle est tirée comme les autres.
- **C6** — Une partie se joue jusqu'à sa fin depuis un état tiré, dans tous les scénarios.
- **C7** — Tout champ nouveau de l'état doit être classé visible ou caché, sinon le code ne compile pas.
- **C8** — `PlayerView::deck_cards` contient aussi les cartes sous Provisions. Aujourd'hui, leur absence permet de les déduire,
  alors que personne ne les connaît (spec 060, Q4).
- **C9** — `final_score` compte les cartes sous Provisions. Aujourd'hui, elles manquent au décompte provisoire et à celui d'une
  partie finie en cours de manche. À vérifier aussi : la carte écartée par Distorsion temporelle.
- **C10** — Les places connues ne comptent pas dans `SimNode::same_state` : Facile et Normal gardent leurs doublons.

## Essai de faisabilité

`crates/arcanum-players/tests/essai_determinisation.rs` de la maquette (commande en tête), avec `determinize.rs` à reprendre.

- Joueur aléatoire, 16 configurations de l'arène, 5 parties chacune, un tirage par décision : 35 779 états, aucun écart pour C1
  (une fois C8 et C9 corrigés ; 123 écarts de décompte avant C9) ni pour C2.
- C6 : 404 suites jouées au hasard, sans erreur ; 403 finies, une arrêtée au plafond de 5 000 coups.
- Coût en release : 16 µs par tirage, dont 4 µs de copie de l'état.
- Niveau Normal, une partie par configuration : essai coupé à 5 minutes, 10 configurations sur 16 vues, 4 525 états sans écart.
- Tests existants : les 3 245 restent verts sur la maquette, C8 et C9 compris.
- L'essai a lancé `simulate`, qui n'engage pas les combats forcés comme le fait la boucle de partie : à voir avec #303.

## Hors périmètre

- Déduire la main d'un adversaire de ses choix : tirage uniforme. Recherche, budget de temps et niveaux : #303.

## Questions ouvertes

- **Q1** — Partir de la copie scellée du moteur plutôt que de `PlayerView` ? Recommandé : C2 prouve l'absence de fuite et la vue
  n'a pas à porter tout l'état.
- **Q2** — Suivre les places connues, ou les oublier ? Recommandé : les suivre ; sinon l'ordinateur oublierait le sort qu'il
  vient de poser sur son deck.

## Reste à faire pour la rédaction

- Compléter selon le gabarit : règles, critères mesurés, tests existants modifiés, interactions, information cachée.
- Glossaire, index par notion et complément à l'ADR 0011.
