# Plan de développement — spec #194 Combat entre joueurs

- Statut : fil 1 terminé (étapes 1 à 8, 2026-12-10) ; fil 2 terminé (étapes 9 à 13, 2026-12-10).
- Spec : [`issue-194-combat-entre-joueurs.md`](../issue-194-combat-entre-joueurs.md). Branche : `feature/194-combat-entre-joueurs`.
- Méthode : celle de `CLAUDE.md` (tests rouges, code minimal, refactor ; `scripts/verifier.sh` vert avant chaque push).

## Découpage en PR

Une seule PR, #227 (rédaction puis implémentation).

## Découpage en fils

Deux fils successifs sur la même branche (Effort High, moteur et écran à la fois) :

1. **fil 1 : étapes 1 à 8** (moteur, persistance) ;
2. **fil 2 : étapes 9 à 13** (libellés, écran, parties préparées, vérification à l'œil, docs, bilan).

**Contrôle** : l'écran (C35 à C44) lit `PlayerView::duel` (`DuelView` : phase, étape, attaquant, attaque par élément,
siège seul, parade et réduction, dégâts restants, cibles et coûts, historique, issue), `PlayerView::round_order_flipped`
et `OpponentView::round_order_flipped`, tous produits par l'étape 7 ; le bouton « Attaquer Léa » lit l'action légale
`AttackPlayer` (étape 1). Rien d'autre à ajouter à la vue.

## Modèle retenu

- `Scenario::player_combat` (`serde(default)`), vrai en Conquête éclair et totale.
- `GameState::duel: Option<Duel>` (module `duel.rs`) : agresseur, défenseur, case, case de départ, défense choisie,
  phase (`DuelPhase::Ranged`, `Melee`), attaquant, étape (`DuelStep::Attack`, `Block`, `Damage`), attaque validée,
  parade, dégâts restants, passes de suite, historique `DuelRecord`, issue `DuelOutcome`. Gardé jusqu'à la fin du
  tour de l'agresseur, pour la vue.
- Chaque participant a un `Combat` sans ennemi (`Combat::duel`, la part du combat entre joueurs) dans son
  `PlayerState::combat` : les cartes, unités, compétences et le mana passent par le code du combat existant
  (`add_points`, `is_playable_in_combat`, `PlayMoment`). L'attaquant est en `CombatPhase::RangedAndSiege` ou `Attack`
  avec `InProgress::Attack` sans cible ; le pareur en `CombatPhase::Block` avec `InProgress::DuelBlock`.
- `pending_decision` : pendant le combat, le joueur qui doit agir (`Duel::actor`) ; après, le défenseur complet
  jusqu'à sa fin de tour, puis l'agresseur.
- `PlayerState::round_order_flipped` ; `next_turn` remplace le tour du joueur au jeton retourné par
  `RoundOrderTokenFlippedBack`.

## Étapes

| # | Étape | Cas | Rouge attendu | Fichiers | Isolée ? | Modèle |
|---|---|---|---|---|---|---|
| 1 | Quand attaquer : `Scenario::player_combat`, `AttackPlayer`, `DuelStarted`, fin du tour refusée, forteresse de l'autre | C1 à C5, L1 à L5 | `AttackPlayer` absente des actions légales ; `EndTurn` encore légale | `scenario.rs`, `duel.rs`, `action.rs`, `event/`, `engine/{legal,decide,apply}/duel.rs`, `tests/combat_entre_joueurs.rs` | non | fil principal |
| 2 | Défense : `AttendDuel`, décision au défenseur, pillage avant, jeton retourné, dé et compétences, clairière | C6 à C10, L6 à L8 | décision à l'agresseur ; `AttendDuel` absente | idem, `engine/events/order.rs` | non | fil principal |
| 3 | Échange à distance : attaque, passe, parade, réduction de moitié, siège seul, Vif | C11, C13 à C16, L11, L12 | `DeclareDuelAttack` sans effet ; réduction 0 | `combat.rs`, `duel.rs`, `engine/*/duel.rs` | non | fil principal |
| 4 | Dégâts au héros et aux unités, assommé, dégâts laissés | C12, C20 à C22, C25, L14 | aucune cible ; pas de Blessure | idem | non | fil principal |
| 5 | Mêlée : carte de côté, parade entière, efficacité, vol d'artefact, repousser | C17 à C19, C23, C24, L13 | parade comptée à moitié ; pas de cible de vol | idem | non | fil principal |
| 6 | Issue et après : Gloire, nul, forteresse prise, fin du tour du défenseur complet, défense partielle, tour passé, jeton retourné inattaquable, test existant de `conquetes.rs` | C26 à C32, L10 | pas de Gloire ; le tour suivant est celui du défenseur | idem, `engine/events/order.rs`, `tests/conquetes.rs` | non | fil principal |
| 7 | Points de non-retour et vue (`DuelView`, `round_order_flipped`) | C33, C34 | retour en arrière permis ; `duel` vide dans la vue | `event/duel.rs`, `view.rs` | non | fil principal |
| 8 | Persistance : empreinte du format régénérée (événements et champs nouveaux, compatibles), sauvegarde rechargée en plein combat | — | — (régénération) ; test de rechargement | `arcanum-persistance/tests/format/sauvegarde.yaml`, `tests/conquetes.rs` | non | fil principal |
| 9 | Libellés `duel.*` de la spec dans `fr.json` et `en.json` | — | — | `assets/i18n/*.json` | oui | Haiku |
| 10 | Écran : bouton d'attaque, choix de défense, fenêtre du combat entre joueurs, encart d'ordre du tour, bandeau de passage, fiches des scénarios | C35 à C44 | écrans calculés vides | `arcanum-ui/src/screen/`, `tests/` | non | fil principal |
| 11 | Dessin egui de la fenêtre | — (vérification à l'œil) | — | `arcanum-ui/src/app/` | non | fil principal |
| 12 | Parties préparées (combat entre joueurs à distance, en mêlée, jeton retourné), captures | — | — | `scripts/`, `crates/arcanum-ui/` | captures : oui | Sonnet |
| 13 | Docs (glossaire, architecture, index par notion, raccourcis), bilan | — | — | `docs/` | oui | Sonnet |

## Où le fil 1 s'arrête

Ce que le fil 2 trouve en place (2026-12-10) :

- **Moteur complet** pour C1 à C34 et L1 à L14 : actions `AttackPlayer`, `AttendDuel`, `DeclareDuelAttack`,
  `PassDuelAttack`, `DeclareDuelBlock`, `AssignDuelDamage`, `EndDuelDamage` ; événements du thème `Duel`
  (`event/duel.rs`) ; `GameState::duel()`, `round_order_flipped()`. Tests : `arcanum-core/tests/combat_entre_joueurs.rs`.
- **Vue** : `PlayerView::duel` (`DuelView` : étape, phase, attaquant, attaque et blocage en cours avec leur détail
  moitié / plein, cibles des dégâts avec coût et `affordable`, passes, historique, issue), `round_order_flipped`
  dans `PlayerView` et `OpponentView`. L'écran n'a qu'à les lire.
- **Écran** : rien encore. Seuls des bras vides `InProgress::DuelBlock` dans `arcanum-ui/src/screen/combat.rs`
  (à remplir à l'étape 10). Aucun libellé `duel.*` dans `assets/i18n/`, aucune doc mise à jour (glossaire,
  architecture, index par notion).
- **Persistance** : format compatible (`EVENT_FORMAT_VERSION` inchangé, champ `Scenario::player_combat` avec
  `serde(default)`), empreinte et parties préparées régénérées, test `arcanum-persistance/tests/combat_entre_joueurs.rs`
  (sauvegarde rechargée en plein combat).
- **Limites connues** (à confirmer au bilan, issue si réel) : le siège seul (`siege_only`) n'est calculé qu'au début
  de chaque échange (une Démolition jouée en cours d'échange n'est pas reprise) ; le coût de repousser de nuit
  n'a pas de test ; les modificateurs « pendant ce combat » d'un défenseur partiel ne sont pas retirés à la fin du
  combat ; les dés de la Source pris par un autre joueur ne sont pas vérifiés (antérieur à la spec).

## Risques repérés

- Les cartes jouées par un joueur hors de son tour : `PlayMoment` et les actions légales supposent le joueur actif ;
  `pending_decision` et `legal_actions` doivent suivre `Duel::actor`.
- `Event::TurnStarted` après la fin du tour du défenseur complet : à retirer avant les passes finales de `decide`
  (`with_dummy_turns`, `with_turn_order`, `with_glade_token`).
- Le test `ending_on_another_player_outside_a_city_withdraws` change de cas (C32).
