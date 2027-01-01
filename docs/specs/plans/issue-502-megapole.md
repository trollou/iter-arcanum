# Plan de développement — spec #502 Mégapole

- Statut : découpage de la spec validée (Mathieu, 2027-01-01).
- Spec : [`issue-502-megapole.md`](../issue-502-megapole.md). Branche : `feature/502-megapole`.
- Méthode : celle de `CLAUDE.md` (tests rouges, code minimal, refactor ; `scripts/verifier.sh` vert avant chaque push).

## Découpage en PR et en fils

Une seule PR (503), deux fils successifs sur la même branche : étapes 1 à 7 (moteur, ordinateurs, persistance), puis 8 à 10.

## Étapes

| # | Étape | Cas | Fichiers |
|---|---|---|---|
| 1 | Scénario et révélation | C1 à C7, L1, L2 | `scenario.rs`, `config.rs`, `board/map.rs`, `engine/mod.rs`, `engine/decide/map.rs`, `engine/apply/map.rs` |
| 2 | Assaut | C8 à C15 | `engine/legal/`, `engine/decide/`, `combat.rs`, `state.rs` |
| 3 | Assaut coopératif | C16, C17 | `engine/legal/cooperative.rs`, `engine/decide/cooperative.rs` |
| 4 | Mégapole conquise | C18 à C24 | `engine/legal/sites.rs`, `engine/legal/cards.rs`, `state.rs` |
| 5 | Persistance | C35 (le champ), C36 | `arcanum-persistance`, `session.rs` |
| 6 | Ordinateurs et arène | C37 à C39 | `arcanum-players` |
| 7 | Mesures | A1 à A3 | arène, spec |
| 8 | Libellés et nouvelle partie | C25 à C30 | `arcanum-i18n`, `arcanum-ui` |
| 9 | Plateau, combat, interaction, scores, ligne de commande | C31 à C35, C40 | `arcanum-ui`, `arcanum-cli` |
| 10 | Parties préparées, vérification à l'œil | — | `arcanum-persistance/tests/parties_preparees.rs` |

## Notes de fils et mesures intermédiaires

### Fil 1 : moteur, ordinateurs, persistance (étapes 1 à 7)

Fait : C1 à C24, C36 à C39, A1 à A3, L1, L2, et de C35 le seul champ `ScoreRecord::megapolis`, rempli par la session. Les huit images et
`scripts/figurines/sites.py` sont repris de la maquette ; aucun code de l'écran ne les charge encore.

**Ce que le fil 2 doit savoir**

- Une Mégapole est **une** entrée de `view.cities`, à la case de sa moitié gauche. Partout où l'écran part d'une case, remplacer
  `cities.get(&hex)` par `view.city_of(hex)`, qui marche des deux côtés. Endroits repérés : `board/screen.rs` (Seigneur et drapeau vers 668,
  cité révélée 1512, niveau et Boucliers 1520 à 1547, infobulle 1744 ; son entrée `cities` est la table nue, sans `city_of`),
  `screen/cooperative.rs` (132 : nom de la cité d'une proposition), `screen/panels.rs` (site de la case). Les repères de ligne sont ceux de ce fil.
- `board/screen.rs` affiche le niveau par `city.level`, qui n'est que celui de la moitié gauche : prendre `total_level()`. Pour les couleurs,
  `colors().iter()`, la gauche d'abord. `CooperativeAssaultOffer::level` est déjà le total.
- `view.map.space(hex)` rend `Site::City(couleur)` sur les **deux** cases, chacune avec sa couleur. L'image d'une moitié dépend donc de sa place
  dans `city.hexes(home)`, pas de la case seule.
- `Scenario::city_levels()` ne contient plus la dernière cité quand il y a une Mégapole, et `CityLevelRecord::levels` non plus : la ligne
  « Niveau des cités » du détail du score ne montre que les autres, `ScoreRecord::megapolis` donne l'élément à ajouter. Au bac à sable, la
  liste est vide.
- Pour la case de la nouvelle partie : `Scenario::allows_megapolis()` sur le scénario **à la taille de la partie** (`for_players`), bornes
  `MIN_MEGAPOLIS_LEVEL` et `MAX_MEGAPOLIS_LEVEL`.
- Un pas d'assaut : `AssaultStarted::site` est la moitié où le héros entre ; `CooperativeAssault::city` est toujours la moitié gauche.
- `arcanum-cli` compile et nomme les deux bonus d'un ennemi ; le reste de son affichage (C40 mis à part) est à relire.
- Décors de test : `City { right: Some(RightHalf { … }), east: Some(tuile) }` dans `arcanum-core/tests/arene/mod.rs`. La tuile à l'est donne
  une case voisine de la seule moitié droite.

**Mesures**, 4 cœurs, recherches sur un fil : voir la spec, Critères mesurés. Deux lenteurs trouvées par A3 et corrigées, sans effet sur
les choix : l'ouverture implicite (spec #277) énumérait les 1 023 groupes de cibles à chaque coup simulé, et les plans gardés pendant un
choix se cherchaient un à un parmi des milliers.

### Fil 2 : écran, ligne de commande, parties préparées (étapes 8 à 10)

Fait : C25 à C35, C40, les trois parties préparées, la vérification à l'œil en 1366 × 768.

- `board/screen.rs` passe par deux petites fonctions : `city_at` (la cité d'une case, à droite comme à gauche) et `garrison` (les jetons des deux
  moitiés, pour l'infobulle et le coût d'entrée). Le nom affiché d'un site passe par `screen/sites.rs`, `feature_name`.
- `megapole-assaut` est rouge et blanche, pas bleue et verte comme le décor d'A3 : le bonus rouge (Brutal) et le blanc (armure) se lisent
  ensemble sur un même ennemi.
- `megapole` part de la clairière (4, −3) et non du village : de là, le marais (4, −4) touche la Mégapole sans passer à côté d'un orque.
