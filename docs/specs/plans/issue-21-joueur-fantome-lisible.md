# Plan de développement — spec #21 Joueur fantôme lisible

- Statut : suivi par le fil d'implémentation (2026-12-02), spec validée le même jour.
- Spec : [`issue-21-joueur-fantome-lisible.md`](../issue-21-joueur-fantome-lisible.md). Branche :
  `feature/21-joueur-fantome-lisible`.
- Méthode : celle de `CLAUDE.md` (tests rouges, code minimal, refactor ; `scripts/verifier.sh` vert avant chaque push).

## Découpage en PR

Une seule PR (#136).

## Découpage en fils

Un seul fil : client seulement (arcanum-ui, arcanum-audio, partie préparée), aucun changement du moteur, 8 étapes.

Contrôle des champs de la vue : `DummyView::deck_size`, `discard` et `last_turn` existent (spec 061) ; le relevé du tour vient
du journal, que la session lit déjà.

## Étapes

| # | Étape | Cas | Rouge attendu | Fichiers | Isolée ? | Modèle |
|---|---|---|---|---|---|---|
| 1 | Son : `Cue::CardSlide`, un effet par carte retournée, espacés de 250 ms | C13, C15 | C13 : aucun `CardSlide` rendu | `arcanum-audio` (`lib.rs`, `cues.rs`, `director.rs`), `tests/effets.rs` | non | fil principal |
| 2 | Fichiers `effects/card_slide_1..4.ogg` (Kenney, CC0), niveau −16 LUFS, lignes de `LICENSES.md` | C14 | — (test des licences existant) | `assets/sounds/` | oui | fil principal |
| 3 | Session : relevé du dernier tour du fantôme, oublié au retour en arrière et au chargement | C8, C9, C12 | C8 : aucun relevé | `session.rs`, `dummy_turn.rs` (nouveau), `tests/joueur_fantome.rs` | non | fil principal |
| 4 | Section : barres du deck et de la défausse, cases colorées, dernier tour marqué, libellés | C1 à C6 | C1 : barres vides | `screen/dummy.rs`, `screen/types.rs`, `assets/i18n/*.json`, `tests/joueur_fantome.rs` | non | fil principal |
| 5 | Pas des cases (débordement) | L1 | pas fixe de 14 points | `screen/dummy.rs` | non | fil principal |
| 6 | Retournement : cartes passées selon le temps, animations décochées, image suivante | C7, C10, C11 | C7 : état final dès 0 ms | `screen/dummy.rs`, `tests/joueur_fantome.rs` | non | fil principal |
| 7 | Dessin du panneau et câblage de l'application | — | — (vérification à l'œil) | `app/side_panel.rs`, `app/mod.rs` | non | fil principal |
| 8 | Partie préparée `fantome-tempo`, vérification à l'œil, docs | — | — | `arcanum-persistance`, `docs/` | non | fil principal |
