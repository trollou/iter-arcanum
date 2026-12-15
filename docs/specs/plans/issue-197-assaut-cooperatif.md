# Plan de développement — spec #197 Assaut coopératif de cité

- Statut : fil 1 (moteur, étapes 1 à 6) fini le 2026-12-12 ; fil 2 (Distorsion temporelle, écran, parties
  préparées, docs) fini le 2026-12-15.
- Spec : [`issue-197-assaut-cooperatif.md`](../issue-197-assaut-cooperatif.md). Branche :
  `feature/197-assaut-cooperatif`.
- Méthode : celle de `CLAUDE.md` (tests rouges, code minimal, refactor ; `scripts/verifier.sh` vert avant chaque push).

## Découpage en fils

Moteur et écran à la fois, Effort High (D5) : deux fils successifs sur la même branche. **Fil 1 : étapes 1 à 6**
(moteur, persistance) ; **fil 2 : étapes 7 à 10** (libellés, écran, parties préparées, docs).

Contrôle des champs de la vue (gabarit) : `cooperative_assault_offer` (C31, C32), `cooperative_assault` (C33, C36 à
C38), `cooperative_refusal` (C34), `round_order_flip` (C35) sont tous produits par les étapes 1, 2 et 6.

| # | Étape | Cas | Rouge attendu (vu) | Fichiers |
|---|---|---|---|---|
| 1 | Proposer : conditions, héros invitables, répartitions, offre dans la vue | C1 à C6, L1 à L6 | C1 : aucune `ProposeCooperativeAssault` légale | `cooperative.rs` (nouveau), `action.rs`, `event/`, `engine/legal/`, `engine/decide/`, `view.rs` |
| 2 | Répondre, refus, accord, tirage des parts | C7 à C10 | C7 : la décision reste à Max | `engine/events/order.rs`, `engine/apply/`, `rng.rs` (`RngUsage::CooperativeAssault`) |
| 3 | Assauts l'un après l'autre : entrer seulement, sa part, ennemis errants, renoncer | C11 à C18, L7, L8, L10, L11 | C11 : exploration et fin du tour légales | `engine/legal/`, `engine/decide/combat.rs`, `engine/decide/map.rs` |
| 4 | Issue et fins de tour, tours passés, dernière cité | C19 à C27, L12 | C19 : pas de `CityConquered` | `engine/decide/combat.rs`, `engine/events/order.rs`, `engine/apply/duel.rs` |
| 5 | Au bon moment de l'initiateur et de l'invité (D3) | C28, C29 | C29 : le jeton reste retourné | `engine/decide/turn.rs`, `engine/events/order.rs` |
| 6 | Vue, cause du jeton retourné, sauvegarde, retour en arrière, empreinte du format | C30, L9 | C30 : `cooperative_assault` vide dans la vue | `view.rs`, `event/`, `arcanum-persistance` |
| 7 | Libellés fr et en (tableau de la spec) | — | — | `assets/i18n/*.json` |
| 8 | Bouton, fenêtre de proposition, invitation, refus | C31 à C34 | C31 : pas de bouton | `arcanum-ui` |
| 9 | Encart de l'ordre du tour, bandeaux de passage, historique, panneau | C35 à C38 | C35 : `turn_order.flipped` | `arcanum-ui` |
| 10 | Parties préparées, vérification à l'œil, docs (glossaire, architecture, index par notion) | — | — | `scripts/parties/`, `docs/` |

## Rouge vu (fil 1)

| # | Commit rouge | Échecs | Passaient déjà |
|---|---|---|---|
| 1 | `a676fbc` | 5 failed | L1 à L6 (le squelette refusait toute proposition) |
| 2 | `fabc088` | 4 failed | — |
| 3 | `158ccfd` | 11 failed | — |
| 4 | `e2af9b9` | 8 failed | C26 (fin de manche de la spec #194) |
| 5 | `1a2b147` | 1 failed | C28 (le tour suivant celui de l'initiateur, étape 4) |
| 6 | `57ba0ab` | 2 failed (dont l'empreinte) | L9 (points de non-retour de l'étape 1), sauvegarde de C30 |

## Rouge vu (fil 2)

| # | Commit rouge | Échecs | Passaient déjà |
|---|---|---|---|
| 5 bis (Distorsion temporelle, D3) | `a0bd9f3` | 2 failed | — |
| 8 et 9 (écran, C31 à C38) | `1386312` | 8 failed | — |

Écarts au plan : l'état posé des tests moteur est rangé dans `crates/arcanum-core/tests/cooperatif/mod.rs`, partagé
avec `crates/arcanum-ui/tests/assaut_cooperatif.rs` ; la part en tête du combat est une ligne de l'écran de combat
(`CombatScreen::cooperative_share`), l'historique de cet écran étant par ennemi ; deux libellés de plus
(`cooperative.fewer`, `cooperative.more`) pour les boutons du compteur ; une quatrième partie préparée
(`assaut-cooperatif-conquete`).

## Notes pour le fil 2

- **Distorsion temporelle pendant l'assaut (D3) n'est pas faite** : jouée par l'initiateur, son tour en plus doit
  venir après la dernière fin de tour (aujourd'hui `ExtraTurnStarted` part dès sa propre fin de tour) ; jouée par un
  invité, son jeton doit se remettre face visible après sa fin de tour, sans tour en plus maintenant
  (`extra_turn_pending` à lever). À traiter en tête du fil 2 (tests rouges d'abord), dans
  `engine/events/order.rs` (`handed_over`, `after_turn_of`) et `engine/events/turn_end.rs` (`turn_end_draw`).
- Ce que la vue donne : `PlayerView::cooperative_assault_offer` (cité, couleur, niveau, défenseurs, partenaires dans
  l'ordre du tour, seulement pour le décideur), `cooperative_refusal` (pour l'initiateur, jusqu'à sa nouvelle
  proposition ou au tour suivant), `cooperative_assault` (`CooperativeAssault` tel quel, public : `stage`, `shares`
  avec `count` et `enemies`, `accepted`, `current`, `given_up`, `turn_ends`), `round_order_flip` (et
  `OpponentView::round_order_flip`, aide `opponent_flip`) : `RoundOrderFlip::FullDefense` ou `CooperativeAssault`.
- Actions : `ProposeCooperativeAssault { city, shares }` (l'initiateur en premier, puis les invités dans l'ordre du
  tour à partir de lui : la fenêtre doit construire exactement l'une des actions légales), `AnswerCooperativeAssault
  { accept }`, `GiveUpCooperativeAssault`. Événements : `CooperativeAssaultProposed`, `…Answered`, `…Started`,
  `…Turn`, `…GivenUp`, `…CombatsEnded` (thème `event/cooperative.rs`) ; l'historique et les libellés d'événements
  de l'écran n'en traitent encore aucun.
- Réutilisés : `RoundOrderTokenFlipped`, `RoundOrderTokenFlippedBack`, `CityShieldPlaced`, `CityConquered`,
  `HeroWithdrew`.
- `GameState::active_player()` ajouté (public) : pendant l'assaut, le joueur actif reste l'initiateur ; le décideur
  est `pending_decision`.
