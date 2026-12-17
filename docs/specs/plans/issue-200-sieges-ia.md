# Plan de développement — spec #200 Sièges IA et joueur aléatoire

- Statut : brouillon (fil moteur, 2026-12-17), découpage de la spec (trois fils) repris tel quel.
- Spec : [`issue-200-sieges-ia.md`](../issue-200-sieges-ia.md). Branche : `feature/200-sieges-ia`.
- Méthode : celle de `CLAUDE.md` (tests rouges, code minimal, refactor ; `scripts/verifier.sh` vert avant chaque push).

## Découpage en fils

1. **Moteur, joueurs, persistance, session** (étapes 1 à 5) : ce fil.
2. **Écran** : C12, C13, C22, C25 à C29, L1 à L3, libellés.
3. **Animations** : C15 à C19, parties préparées, vérification à l'œil, docs.

Contrôle des champs de vue (issue privée 130) : `PlayerView::seats` et les champs ajoutés à `OpponentView` (`play_area`,
`turn_facts`, `move_points`, `influence_points`, `mana_tokens`) sont produits par l'étape 1, avec leur test arcanum-core.

## Étapes

| # | Étape | Cas | Rouge attendu | Fichiers | Modèle |
|---|---|---|---|---|---|
| 1 | Sièges dans la configuration et la vue ; côté public d'un autre joueur | C1 à C3, vue d'`OpponentView` | `view.seats` vide, `SeatCount` non rendu, champs d'`OpponentView` vides | `config.rs`, `view.rs`, `tests/sieges.rs` ; les 77 `GameConfig` littéraux (mécanique) | fil principal ; littéraux par script |
| 2 | Crate arcanum-players : `RandomPlayer`, `ai_player`, `Threaded` | C4, C5, C7, C8, C10 | squelettes `todo!()` remplacés par des valeurs fausses (toujours l'action 0, `poll` qui rend `None`) | `crates/arcanum-players/` | fil principal |
| 3 | Persistance : sièges dans la sauvegarde, reprise reproductible, préférence `ai_speed` | C6, C9, C28 (enregistrement) | `ai_speed` absent du fichier, sièges perdus | `preferences.rs`, `tests/sieges_ia.rs`, empreinte | fil principal |
| 4 | Session : sièges de la partie, joueur de l'écran, cadence, Accélérer, rien n'attend l'ordinateur | C11, C14, C20, C21, C24, L4 à L7 | l'ordinateur ne joue pas (sièges tous humains) | `session.rs`, `session/ai.rs`, `tests/sieges_ia.rs` | fil principal |
| 5 | Retour en arrière par-dessus les réponses de l'ordinateur | C23 | Ctrl+Z ne reprend que la réponse de l'ordinateur | `runner.rs`, `session.rs` | fil principal |
