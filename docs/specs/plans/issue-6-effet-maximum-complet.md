# Plan de développement — spec #6 Effet maximum complet

- Statut : brouillon, suivi par le fil moteur (2026-12-03), la spec étant validée.
- Spec : [`issue-6-effet-maximum-complet.md`](../issue-6-effet-maximum-complet.md). Branche : `feature/6-effet-maximum-complet`.
- Méthode : celle de `CLAUDE.md` (tests rouges, code minimal, refactor ; `scripts/verifier.sh` vert avant chaque push).

## Découpage en PR

Une seule PR, #161 (rédaction puis implémentation).

## Découpage en fils

Deux fils sur la même branche (moteur et écran) : fil 1, étapes 1 et 2 ; fil 2, étapes 3 à 6.

Contrôle des champs de vue : la fenêtre de répétition lit `PlayerView::maximal_effect` (étape 1) ; la ligne de la zone de jeu lit
`PlayerView::maximal_effects` (étape 1, les Effets maximum du tour, finis compris, pour C29 après la dernière répétition) ; les
boutons lisent les `Action::PlayRepetition` légales.

## Modèle retenu par le fil moteur

- Jouer Effet maximum : `PlayCard` avec `with: Some(BoostTarget { card: cible, option: 0, .. })`, l'option n'étant plus lue ;
  une action par cible. Événements `CardPlayed` (Effet maximum) puis `MaximalEffectStarted` : la cible quitte la main.
- `Action::PlayRepetition { play, unit }` : `play` est la façon de jouer la cible, `CardPlay::Basic` (effet de base, compléments
  et mana d'option compris) ou `CardPlay::Boosted` (effet renforcé sans payer), qui gagne trois champs `#[serde(default)]` :
  `with` (Concentration), `extra_mana` (Magie pure, Mélodie du vent, Don pour la magie renforcés), `gain` (Entraînement).
  Les répétitions légales sont les jeux légaux de la cible remise un instant en main, filtrés sur ceux qui laissent un
  enchaînement complet (Q1 : une pioche compte comme suite possible, une offre renouvelée ou un dé relancé non).
- Événement `RepetitionPlayed { player, card, play, effect }` : les effets du jeu de la carte, sans la déplacer ; puis, à la
  dernière, `CardDestroyed` de la cible. `RepetitionsLost { player, count }` quand plus aucune répétition n'est possible.
- Sauvegardes : variantes et champs ajoutés avec `#[serde(default)]`, le sens d'`apply` des événements existants inchangé :
  changement compatible, empreinte régénérée, pas de migration. Une partie de v0.2.0 rejoue ses anciens événements.

## Étapes

| # | Étape | Cas | Rouge attendu | Fichiers | Isolée ? | Modèle |
|---|---|---|---|---|---|---|
| 1 | Moteur : état, action, événements, vue, répétitions | C1 à C31, L1 à L4 ; tests de la spec 056 changés de forme | squelette `todo!()` et répétitions vides : les assertions échouent | `arcanum-core` (`action.rs`, `card.rs`, `state.rs`, `view.rs`, `event/`, `engine/`), `tests/effet_maximum.rs`, `tests/actions_avancees_mana.rs` | non | fil principal |
| 2 | Persistance : empreinte régénérée, témoins relus | — | — (changement compatible) | `arcanum-persistance/tests/format/sauvegarde.yaml` | oui | fil principal |
| 3 | Libellés `maximal.title`, `maximal.lost` | — | — | `assets/i18n/*.json` | oui | Haiku |
| 4 | Écran : choix de la cible sans option, fenêtre de répétition, ligne de la zone de jeu | C27, C29 côté écran | écrans calculés | `arcanum-ui` | non | fil 2 |
| 5 | Parties préparées `effet-maximum`, `effet-maximum-instinct` ; vérification à l'œil | — | — | `arcanum-persistance`, `scripts` | non | fil 2 |
| 6 | Docs (glossaire « répétition », index par notion, architecture) et bilan | — | — | `docs/` | oui | fil 2 |
