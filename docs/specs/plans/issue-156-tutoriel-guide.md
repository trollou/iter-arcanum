# Plan de développement — spec #156 Tutoriel guidé

- Statut : réalisé (fils 1 et 2, 2026-12-03).
- Spec : [`issue-156-tutoriel-guide.md`](../issue-156-tutoriel-guide.md). Branche : `feature/156-tutoriel-guide`.
- Méthode : celle de `CLAUDE.md` (tests rouges, code minimal, refactor ; `scripts/verifier.sh` vert avant chaque push).

## Découpage en PR

Une seule PR, #165 (spec puis implémentation).

## Découpage en fils

Deux fils sur la même branche (moteur et écran) :

1. **Fil 1, étapes 1 à 3** : formulaire et configuration imposée, script et session (filtre, avancée, « Suivant »,
   « Quitter », retour en arrière), sauvegarde de l'étape. Tout se teste sur `ClientSession` et `GameSession`, sans egui.
2. **Fil 2, étapes 4 à 8** : libellés, cibles du script (surlignage), bulle et voile, case « Tutoriel » de l'étape Scénario et
   champs grisés, récapitulatif, ligne du Menu, touche Entrée, parties préparées, vérification à l'œil, docs.

**Contrôle de la vue** : aucune donnée de jeu nouvelle (spec, Modèle). Ce que l'écran du fil 2 lit vient de la session :
`GameSession::tutorial_step()` (index et étape du script) et `legal_actions()` déjà filtré.

## Étapes

| # | Étape | Cas | Rouge attendu | Fichiers | Isolée ? | Modèle |
|---|---|---|---|---|---|---|
| 1 | `NewGameForm::tutorial` (coché par défaut), `Command::ToggleTutorial`, `form_config` impose Tovak, graine 4, sans fantôme pour Première reconnaissance ; `ClientSession::start` lance la session en tutoriel | C3, C5, C8 (départ en B1) | C3 : la partie a le héros du formulaire ; C8 : pas d'étape en cours | `new_game.rs`, `client.rs`, `session.rs`, `tests/tutoriel.rs`, `tests/nouvelle_partie.rs` (helper `start` décoche) | non | fil principal |
| 2 | `tutorial.rs` : `TUTORIAL_SCRIPT` (35 étapes : clé, « Suivant », action attendue, fin) ; `GameSession` filtre `legal_actions()`, traduit `Command::Play`, avance après chaque décision, `TutorialNext`, `QuitTutorial`, retour en arrière coupé | C1, C9 à C19 | C9 : actions non vides ; C10/C11/C13/C15 : actions non filtrées ; C12 : étape inchangée ; C16 : retour en arrière effectué ; C1 : s'arrête avant E1 | `tutorial.rs`, `session.rs`, `screen/types.rs`, `tests/tutoriel.rs` | non | fil principal |
| 3 | `SaveGame::tutorial` (absent hors tutoriel), écrit et relu par la session | C20, C21 | C20 : étape perdue au rechargement ; C21 : (vert du premier coup si le champ est omis : signalé) | `arcanum-persistance/src/lib.rs`, `session.rs`, `tests/tutoriel.rs`, `arcanum-persistance/tests/format.rs` | non | fil principal |
| 4 | Libellés `fr.json` et `en.json` (tableaux de la spec, noms anglais relus dans `en.json`) | — | — | `assets/i18n/*.json` | oui | Haiku |
| 5 | Écran de nouvelle partie : case, aide, champs grisés, récapitulatif | C2, C4, C6, C7 | champs calculés de `new_game_screen` | `new_game.rs`, `app/` | non | fil principal |
| 6 | Bulle, voile, surlignage (cibles ajoutées au script), Menu « Quitter le tutoriel », Entrée | Interface | cible calculée par étape ; dessin : vérification à l'œil | `tutorial.rs`, `app/`, `menu_bar.rs`, `keys.rs` | non | fil principal |
| 7 | Parties préparées `tutoriel-tour-2`, `tutoriel-tour-3` ; vérification à l'œil de chaque étape | — | — | `scripts/`, captures | oui | Sonnet |
| 8 | Docs : glossaire, `architecture.md`, `index-par-notion.md`, `raccourcis.md` | — | — | `docs/` | oui | Haiku |

## Choix techniques du fil 1

- **Filtre** : `GameSession::legal_actions()` rend les actions du moteur qu'accepte l'étape ; `Command::Play(i)` indexe
  cette liste filtrée et soumet au joueur humain l'index de la même action dans la liste du moteur.
- **Étape** : `accepts(&PlayerView, &Action)` et une fin facultative `done(&PlayerView)`. Sans fin (2.6, 2.7, 2.16), l'étape
  finit après une action acceptée. L'avancée se fait dans `run_frame`, avant la sauvegarde automatique, pour que celle du début
  du tour 2 porte l'étape 2.1.
- **Retour en arrière coupé** : `Command::Undo`, « Annuler » d'une parade ou d'une attaque en cours, et la reprise d'une
  interaction intacte en repliant le menu du site (qui défait `Interact`) sont sans effet ; les contrôles reçoivent le statut
  « rien depuis le début du tour », qui grise le bouton.
- **Tests existants modifiés** : le helper `start` de `tests/nouvelle_partie.rs` (et les autres lancements depuis le
  formulaire par défaut) décoche le tutoriel ; les constructions littérales de `NewGameForm` prennent `tutorial: false`.
