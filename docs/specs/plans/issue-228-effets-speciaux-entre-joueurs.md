# Plan de développement — spec #228 Effets spéciaux en combat entre joueurs

- Statut : accepté avec la spec (Effort High, découpage en deux fils fixé par la spec).
- Spec : [`issue-228-effets-speciaux-entre-joueurs.md`](../issue-228-effets-speciaux-entre-joueurs.md). Branche :
  `feature/228-effets-speciaux-pvp`.
- Méthode : celle de `CLAUDE.md` (tests rouges, code minimal, refactor ; `scripts/verifier.sh` vert avant chaque push).

## Découpage en PR et en fils

Une seule PR (#238). Deux fils : **fil 1**, étapes 1 à 6 (moteur, persistance) ; **fil 2**, étapes 7 à 9 (libellés,
écran, parties préparées, vérification à l'œil, docs d'écran).

Contrôle : C28 (cibles proposées) se lit dans les actions légales `Action::OnDuelUnits` ; C29 et C30 dans
`DuelView::units` et `DuelView::contributions` (étape 6) ; C31 dans `DuelRecord::UnitAffected` et
`DuelRecord::ContributionCancelled` (étapes 1 et 2).

## Forme retenue pour la cible

Une action enveloppe, `Action::OnDuelUnits { action, units }` : l'action de toujours (carte, capacité d'unité,
compétence, bannière), sans ennemi visé, jouée contre ces unités de l'autre joueur. Les actions et événements existants
ne changent pas ; `decide` ajoute aux événements de l'action enveloppée ceux de l'effet sur les unités
(`DuelUnitAffected`, `DuelContributionCancelled`, `UnitWounded`, `DuelUnitMarked`, `DuelFortificationsLifted`). Les
nouveaux événements sont de nouvelles variantes : format compatible, empreinte régénérée, pas de migration.

## Étapes

| # | Étape | Cas | Rouge attendu | Fichiers | Isolée ? | Modèle |
|---|---|---|---|---|---|---|
| 1 | Viser une unité : action enveloppe, changements des unités, coût des dégâts, durée | C1 à C3, C5 à C11 | C1 : aucune action `OnDuelUnits` proposée | `duel.rs`, `duel_effect.rs`, `engine/{legal,decide,apply}/duel*.rs`, `combat.rs` | non | fil principal |
| 2 | Empêcher d'attaquer : contributions, annulation (C4 en dépend : Frisson ne se joue qu'en parant) | C4, C21 à C26 | C21 : aucune cible proposée | idem, `apply/units.rs` | non | fil principal |
| 3 | Unité fortifiée (C13 en dépend de l'étape 2) | C12, C13 | C13 : les Illusionnistes visent une unité fortifiée | idem | non | fil principal |
| 4 | Parade : l'ennemi paré, parade réussie | C14 à C17 | C14 : armure 4 | idem, `apply/cards.rs` | non | fil principal |
| 5 | Nombre d'ennemis, mana de l'attaque | C18 à C20 | C18 : 5 au lieu de 11 | idem, `engine/events/cards.rs` | non | fil principal |
| 6 | Vue, empreinte du format, glossaire, architecture, index | C27 | C27 : `DuelView::units` vide | `view.rs`, `arcanum-persistance`, docs | non | fil principal |
| 7 | Libellés `fr.json` et `en.json` (tableau de la spec) | — | — | `assets/i18n/*.json` | oui | Haiku |
| 8 | Écran : cibles, changements, part annulée, historique | C28 à C31 | sur les écrans calculés | `arcanum-ui` | non | fil principal |
| 9 | Parties préparées, vérification à l'œil, docs | C32 | — (vérification à l'œil) | `arcanum-ui`, `docs/` | non | fil principal |

## Risques repérés

- Nombre d'actions légales : un sort « une unité » se multiplie par les cibles et les paiements ; « jusqu'à 3 » par les
  combinaisons (comme contre des ennemis, `combinations`).
- Les tests de la spec #194 qui jouent Démolition sans unité restent valables (aucune unité à toucher).
