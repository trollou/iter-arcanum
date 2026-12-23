# Plan de développement — spec #206 Compétences et sorts contre les autres joueurs

- Statut : accepté avec la spec (découpage en trois fils fixé par la spec).
- Spec : [`issue-206-competition-multijoueur.md`](../issue-206-competition-multijoueur.md). Branche :
  `feature/206-competition-multijoueur`.
- Méthode : celle de `CLAUDE.md` (tests rouges, code minimal, refactor ; `scripts/verifier.sh` vert avant chaque push).

## Découpage en PR et en fils

Une seule PR (#343), en brouillon jusqu'à la fin du fil 3. **Fil 1**, étapes 1 à 6 (moteur, persistance, C1 à C48, L1 à L13) ;
**fil 2**, étapes 7 à 9 (ordinateurs, C49 à C56, A1 à A5) ; **fil 3**, étapes 10 à 14 (libellés, écran, parties préparées, docs,
C57 à C66).

Contrôle des champs de la vue lus par le fil 3 : C57, `Scenario::with_interactions` ; C58, `PlayerView::center_skills` et
`curses` ; C59, `PlayerView::payment_wounds` ; C60 et C64, actions légales (`UseSkill`, `TakeFrozenCrystal`) ; C61 et C62,
`rival_effect` et `shown_hands` ; C63, `suffered` ; C66, `TurnFact` (cinq faits de plus).

## Formes retenues

- **Option** : `Scenario::with_interactions()`, comme `with_cooperative_assault()`. Un scénario construit sans elle joue « sans » ;
  c'est la case de l'écran, cochée, qui fait le défaut « avec » (fil 3). Le jeu ne change donc pas pour les joueurs avant le fil 3.
- **Effet en attente** : `GameState::rival_effect`, un seul enregistrement `RivalEffect` (lanceur, sort, étape).
- **Paiement puni** : les fonctions de paiement connaissent la couleur finale ; elles ajoutent la Blessure après le paiement. Une passe
  finale de `decide` retire les Blessures en double et ajoute l'assommé.
- **Format** : variantes et champs ajoutés seulement ; empreinte régénérée, pas de migration.

## Étapes

| # | Étape | Cas | Rouge attendu | Fichiers | Isolée ? | Modèle |
|---|---|---|---|---|---|---|
| 1 | Contenu, option, mise en place | C1 à C4 | C1 : 9 compétences | `skill.rs`, `skills.ron`, `scenario.rs`, `engine/mod.rs` | non | fil principal |
| 2 | Compétences : Rituel de souffrance, Source gelée, Danse de la pluie, retour du centre | C5 à C19, C45, L4 à L6, L8, L11 | C5 : aucune action proposée | `engine/*/skills.rs`, `progression.rs`, `mana.rs`, `movement.rs`, `order.rs` | non | fil principal |
| 3 | Mana puni : Mana imposé, Malédiction de mana | C20 à C27, C32 à C35, C46, C47, L2, L7 | C21 : aucune Blessure | `events/payments.rs`, `decide/mod.rs`, `apply/rivals.rs` | non | fil principal |
| 4 | Fuite et Brûlure de mana, décision en attente | C28 à C31, L1 | C28 : sort non jouable | `rivals.rs`, `event/rivals.rs`, `engine/*/rivals.rs` | non | fil principal |
| 5 | Lecture et Vol d'esprit, Flux et Vol d'énergie | C36 à C44, L3, L9, L10, L12, L13 | C36 : main intacte | idem | non | fil principal |
| 6 | Effets subis, vue, sauvegarde, docs du moteur | C48 | C48 : liste vide | `view.rs`, `turn_fact.rs`, `arcanum-persistance` | non | fil principal |
| 7 | Réponses de l'ordinateur aux décisions | C49 à C52, C55 | C49 : première carte défaussée | `arcanum-players` | non | fil principal |
| 8 | Terme `setbacks`, paiements punis, information cachée | C53, C54, C56 | C53 : même note | `arcanum-players`, `simulator.rs` | non | fil principal |
| 9 | Mesures A1 à A5 (option « avec » dans l'arène) | A1 à A5 | — (mesures) | arène, spec | non | fil principal |
| 10 | Libellés (tableau de la spec) | C66 | clés manquantes | `assets/i18n/*.json` | oui | Haiku |
| 11 | Option de la nouvelle partie | C57 | case absente | `new_game.rs`, `client.rs` | non | fil principal |
| 12 | Effets contre soi, paiements, Rituel, Source gelée | C58 à C60, C64, C65 | sur les écrans calculés | `arcanum-ui/src/screen` | non | fil principal |
| 13 | Fenêtres de la victime et du lanceur, effets subis | C61 à C63 | idem | `session`, `screen`, `app` | non | fil principal |
| 14 | Parties préparées, vérification à l'œil, docs | — | — | `parties_preparees.rs`, `docs/` | non | fil principal |

## Risques repérés

- Le Rituel ne doit pas dépendre d'une case déjà quittée : distance lue au moment de l'utilisation.
- Une carte volée peut porter le numéro d'exemplaire d'une carte du voleur : il est changé au vol.
- Le dé, l'unité et la carte d'un joueur changent pendant le tour d'un autre : les caches des ordinateurs (fil 2) doivent le voir.

## Notes de fils et mesures intermédiaires
