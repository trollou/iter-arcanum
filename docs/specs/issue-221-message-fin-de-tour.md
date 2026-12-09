# #221 — Message de fin de tour : retraite forcée en évidence, Repos expliqué

- Statut : à valider
- Issue : #221 (milestone v0.4.0)
- Dépend de : spec 052 (retraite forcée annoncée), spec 034 (Repos), spec #157 (explications à la première occurrence)
- Livret : MKUE p. 6, 5 et 7 (*Resting*), p. 11 (*End of the Turn*, retraite forcée : voir spec 052)
- Crates touchées : arcanum-ui, assets/i18n. **Pas arcanum-core** (la vue porte déjà tout ce qu'il faut).

## Objectif

À la fin du tour, la retraite forcée, qui coûte des Blessures, saute aux yeux au lieu d'être une ligne de texte parmi
d'autres. Le message « Pas de repos » disparaît (inutile à ce moment). Le Repos, jusqu'ici à peine mentionné, est présenté
au joueur par une explication « première fois ».

## Règles

- **Repos** (MKUE p. 6, 7 et 5.a) : ni déplacement, ni combat, ni interaction ; Repos standard ou prolongé selon la main.
  La spec n'y change rien : elle l'explique.
- **Retraite forcée** (spec 052, C26) : inchangée, seule sa présentation change.

## Modèle

Aucun terme nouveau (Repos, Retraite forcée, Blessure : `docs/glossaire.md`). Rien dans l'état ni la sauvegarde ;
une explication de plus dans `EXPLANATIONS` (spec #157), donc un identifiant de plus dans `SaveGame::explained`.

### Constat de départ (relu dans le code)

- `end_turn.forced_withdrawal` (« Retraite forcée : {count} case(s), {count} Blessure(s) en main ») est une ligne
  `egui::Label` ordinaire du bandeau de fin du tour (`bottom_panel.rs`, `end_turn.rs`), nourrie par
  `PlayerView::forced_withdrawal`.
- `end_turn.no_rest` (« Pas de repos : vous vous êtes déplacé ou avez combattu ce tour, les Blessures restent en main. »)
  s'affiche quand la main a des Blessures et `PlayerView::can_rest` est faux.
- **Le Repos dans le tutoriel** : hors périmètre de la spec #156 (« le reste (repos, soin…) », renvoi à #157). Dans la spec
  #157, aucune explication dédiée : seule `wound` le cite, en une phrase à la fin. D'où `rest` ci-dessous.

## Actions et événements

Aucune action ni aucun événement nouveaux.

## Comportements attendus

Tests de l'UI (`arcanum-ui/tests/`).

- **C1** — La retraite forcée annoncée reste une ligne du bandeau, avec le texte actuel (« Retraite forcée : 1 case(s),
  1 Blessure(s) en main ») **mais marquée comme alerte** : le bandeau expose un champ `forced_withdrawal` distinct de
  `lines` ordinaires (`end_turn_announces_forced_withdrawal`, existant, `moteur_d_effets.rs`, à conserver ; nouveau
  `forced_withdrawal_is_flagged_as_alert`).
- **C2** — Sans retraite forcée annoncée, aucune alerte (`end_turn_without_withdrawal_has_no_alert`, assertion déjà dans
  le test existant, ligne `assert_eq!(…forced_withdrawal, None)`).
- **C3** — Avec des Blessures en main et après un déplacement, le bandeau n'a plus de message « Pas de repos » : le champ
  `EndTurnPrompt::no_rest` disparaît (`no_rest_message_is_gone`, remplace la seconde moitié de
  `end_turn_mode_offers_wounds_when_resting`, `blessures_et_soins.rs`, MKUE p. 6, 7).
- **C4** — Explication `rest` : vraie quand la main contient une Blessure et `can_rest` (début de tour, rien fait) ; elle
  vient après `wound` si les deux sont vraies ensemble (`rest_explained_once_when_wound_and_can_rest`).
- **C5** — `rest` n'est pas affichée quand `can_rest` est faux (Blessure reçue en combat, tour déjà entamé) ; elle vient
  au premier début de tour suivant avec une Blessure (`rest_waits_for_a_turn_start`).
- **C6** — Une fois « Compris », `rest` ne revient pas, ni après sauvegarde et chargement (`rest_not_repeated`) ; hors
  tutoriel ou partie d'avant la spec #157, elle n'apparaît pas (comme C3 de la spec #157).
- **C7** — Le texte de `wound` ne parle plus du Repos (il le renvoie à `rest`) (`wound_explanation_no_longer_covers_rest`).

## Cas limites et refus

- **L1** — Retraite forcée **et** Blessures sans repos possible : seule la retraite est mise en évidence ; les autres lignes
  (`must_discard`, `healing_lost`) restent ordinaires (C1).
- **L2** — `end_turn.no_rest` retirée : la raison pour laquelle les cases de Blessures ne sont pas cochables reste visible
  par leur absence ; l'explication `rest` donne la règle (C4).

## Information cachée

Aucun champ de vue ajouté : `PlayerView::forced_withdrawal`, `can_rest` et `hand` existent.

## Libellés (i18n)

Clés relues dans `assets/i18n/fr.json` (section `end_turn`, l. 1109 et 1119) :

| Clé | Existante | Action |
|---|---|---|
| `end_turn.forced_withdrawal` | « Retraite forcée : {count} case(s), {count} Blessure(s) en main » (en : « Forced withdrawal: {count} space(s), {count} Wound(s) in hand ») | **conservée**, sans changement de texte |
| `end_turn.no_rest` | « Pas de repos : … » | **supprimée** (fr, en) |
| `tutorial.explain.wound` | phrase finale sur le tour de repos | **retirée** de la phrase |
| `tutorial.explain.rest` | — | **nouvelle** |

`tutorial.explain.rest` (sans paramètre, ponctuation courante, pas de symbole) :

- fr : « Vous avez des Blessures en main. Si vous ne vous déplacez pas, ne combattez pas et n'agissez pas, vous pouvez finir le tour par un Repos : cochez une carte qui n'est pas une Blessure et autant de Blessures que vous voulez, elles vont à la défausse. Si votre main n'a que des Blessures, c'est un Repos prolongé : une seule Blessure est défaussée. Une fois que vous avez bougé ou combattu, ce n'est plus possible. »
- en : « You have Wounds in your hand. If you do not move, fight or take an action, you can end the turn by Resting: check one card that is not a Wound and as many Wounds as you like, they go to the discard pile. If your hand holds only Wounds, it is a Slow Recovery: only one Wound is discarded. Once you have moved or fought, this is no longer possible. »

## Interface

- **Retraite forcée en évidence** (C1, `PlayerView::forced_withdrawal`) : sa ligne sort de la liste du bandeau et devient un
  encadré rouge sombre à bord rouge, texte clair en gras, placé **en tête** du bandeau de fin du tour, avant le texte du
  mode. Pas de symbole (polices du jeu). Aspect : vérification à l'œil, avec maquette en capture dans la PR avant de figer.
- **Fin de « Pas de repos »** (C3).
- **Explication `rest`** : cible surlignée = le bouton « Fin du tour » (C4, C5, `PlayerView::hand`, `can_rest`).
- **Partie préparée** `repos-blessures` : héros au départ de tour avec 2 Blessures en main et 3 cartes (état à créer avec les
  parties préparées existantes, `docs/verification-manuelle.md`) ; on y voit l'explication `rest`, puis, après un
  déplacement, l'absence de « Pas de repos ». Une seconde partie, `retraite-forcee` (lac atteint, pont de glace de la spec
  052), montre l'encadré.

### Raccourcis clavier

Aucun.

## Hors périmètre

- Changer le texte ou la règle de la retraite forcée (spec 052).
- Une explication du Repos pendant les tours guidés du tutoriel (#156) : le tutoriel reste inchangé ; `rest` vient après.

## Questions ouvertes

1. Style de l'alerte : l'encadré rouge proposé te convient-il, ou préfères-tu un simple texte rouge en gras plus grand ?
   (maquette en capture dans la PR dans les deux cas)
2. `rest` s'affiche-t-elle dès le **début d'un tour** avec Blessures (proposé), ou seulement à l'ouverture de « Fin du
   tour » (plus tard, mais plus près de la décision) ? Cette seconde option demande un déclencheur lié au mode fin du tour
   et non à la vue seule.
