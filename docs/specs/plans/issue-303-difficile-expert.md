# Plan de développement — spec #303 Niveaux Difficile et Expert

- Statut : appliqué par le fil d'implémentation (2026-12-25).
- Spec : [`issue-303-difficile-expert.md`](../issue-303-difficile-expert.md). Branche : `feature/303-difficile-expert`, PR vers `v0.7`.
- Méthode : celle de `CLAUDE.md` (tests rouges, code minimal, refactor ; `scripts/verifier.sh` vert avant chaque push).
- Une PR, un fil : l'écran ne gagne que deux niveaux et leurs libellés.

## Étapes

| # | Étape | Cas | Rouge attendu | Fichiers |
|---|---|---|---|---|
| 1 | `simulate` engage les combats forcés | C3 | combat pas engagé | arcanum-core `engine/mod.rs` |
| 2 | Interruption d'une réflexion : `Interrupt` porté par le `Simulator`, `Player::cancel` appelé par le retour en arrière | C8 | la réflexion va au bout | arcanum-core `simulator.rs`, `player.rs`, `runner.rs` ; arcanum-players `threaded.rs` ; arcanum-ui `session/ai.rs` |
| 3 | Paramètres, suites vers chaque destination, recherche et budget (`search/`) | C4 à C7, C12 à C17 | le joueur suit Normal | arcanum-players `search/`, `heuristic/plan.rs` |
| 4 | Niveaux dans le menu, l'encart, l'arène et la sauvegarde | C1, C2, C9 à C11 | trois niveaux au lieu de cinq | arcanum-core `config.rs`, arcanum-players, arcanum-persistance, arcanum-ui, `assets/i18n` |
| 5 | Réglage et critères | A1 à A5 | — (mesures) | `content/ai/*.ron` |
| 6 | Partie préparée, vérification à l'œil, docs | — | — | `parties_preparees.rs`, `docs/` |

## Notes de fils et mesures intermédiaires

### Réglages essayés

Duels en Conquête éclair contre Normal, 50 à 60 parties par réglage (graines 5000 et suivantes), donc ± 6 à 7 points : ces séries départagent mal
des réglages voisins. Référence `d` : 24 simulations par décision, 72 par tour, horizon 3, politique à 1 suite, 4 en combat, 20 nœuds.

| Réglage | Ce qui change | Victoires |
|---|---|---|
| `d` (retenu pour Difficile) | | 68 % |
| `f` | 48 et 144 simulations, horizon 2, politique à 2 suites, 8 en combat, 40 nœuds | 65 % |
| `g` | 48 et 144 simulations | 67 % |
| `x` | 160 simulations par décision | 62 % |
| `h5` | `g` avec horizon 5 | 70 % |
| `m` | `g` avec une politique de 2 suites, 8 en combat, 150 nœuds, sans marge | 75 % |
| `m1` (retenu pour Expert) | `m` avec une marge d'une erreur type (C13) | 72 % |
| `m1r128` | `m1` avec 128 simulations | 64 % |
| `m1wide` | `m1` avec deux fois plus de destinations et de simulations | 71 % |
| `m1h5` | `m1` avec horizon 5 | 66 % |
| `n400` | `m1` avec une politique de 4 suites, 16 en combat, 400 nœuds | 70 % |

Lecture : tous les réglages battent Normal à peu près autant. Multiplier les simulations ou allonger l'horizon n'ajoute rien de mesurable ; une politique
simulée plus soigneuse est la seule piste qui paraisse aider. En solitaire, un horizon d'un tour fait moins bien que Normal (35,1 contre 39,4 de Gloire).

### Attente par tour (A5)

Deux fils, comme sur une machine à 4 cœurs. Au-delà des recherches, les plans revus à chaque coup pèsent jusqu'à la moitié des pires tours. Ne plus
chercher de nouveau quand une seule suite existe a été essayé : aucun gain sur les pires tours, non gardé.
