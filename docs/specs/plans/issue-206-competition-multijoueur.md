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

### Fil 1 (moteur et persistance, 2026-12-23)

- **Fait** : étapes 1 à 6, C1 à C48, L1 à L13. Rouge `583504c` : 65 tests en échec dans `arcanum-core`, dont 9 tests d'avant cette spec que
  la mise en place (pile sans compétitive) remet au vert. Les deux tests de `arcanum-persistance` (`tests/interactions.rs`) n'ont pas été
  comptés rouges : disque plein pendant cette mesure.
- **Préparations corrigées avec le code**, assertions inchangées : C18 (cases de la Conquête éclair), C26 (pile de ruines), L13 (offre de
  sorts), C47 (carte payée pendant l'assaut), reprise d'une sauvegarde (numéro de décision). **L11** est réécrit : après l'annonce une
  compétitive ne va plus au centre, et un dernier tour la rend à son début ; il ne reste que la manche finie sans autre tour du propriétaire.
- **Parties au hasard** : `parcours_interactions.rs` joue 36 parties de 2 à 4 joueurs armés des quatre sorts et des quatre compétences.
  Lancé une fois sur 1 200 parties : aucune décision sans action, aucune partie sans fin. Ajouté après le code, il n'a pas eu de rouge.
- **Première reconnaissance à plusieurs « sans »** : la pioche de sorts perd les quatre sorts compétitifs, donc les parties préparées de
  l'écran partagé et des ordinateurs changent d'offre (régénérées ; les autres n'ont que le champ `interactions` en plus).

À savoir pour les fils 2 et 3 :

- Rien ne change encore dans le jeu : aucun appelant hors tests n'utilise `Scenario::with_interactions` (case de l'écran, C57 ; arène, A1).
- `payment_wounds` donne, par couleur, les Blessures d'un paiement **maintenant** : une couleur déjà punie ce tour y vaut 0.
- `TakeFrozenCrystal` est obligatoire avant la fin du tour quand une couleur de base se voit dans la Source : l'écran doit le dire (C60), et
  l'ordinateur ne peut pas finir son tour sans.
- Une couleur visible sur plusieurs dés n'est proposée qu'une fois.
- Le contenu n'a pas de carte bicolore : la partie de C40 sur elles attendra leur arrivée.
- Tirage nouveau : `RngUsage::LostCrystal` (Fuite de mana) ; le simulateur scellé des ordinateurs n'a pas encore été essayé avec les
  interactions (C56).

### Fil 2 (ordinateurs, 2026-12-23)

- **Fait** : étapes 7 à 9, C49 à C56, A1 à A5 (résultats dans la spec, « Critères mesurés »). `main` fusionnée deux fois (PR #349 comprise).
- **Réserve du fil 1 levée** : les deux tests de `persistance/tests/interactions.rs`, lancés sur `583504c`. `pending_mind_read_survives_a_save`
  échoue. `old_save_loads_without_interactions` y passait déjà, le champ `interactions` étant posé avec les types ; il échoue bien (« missing
  field `interactions` ») dès qu'on retire la valeur par défaut du champ.
- **Rouge** : 7 tests sur 10. C54, C55 et le tirage de C56 passaient déjà : le simulateur scellé joue la Blessure du paiement, le cristal de
  Source gelée est une action comme une autre, et une main adverse ou un tirage est une frontière sans contenu.
- **Ajout** : première série d'A5, Source gelée jamais posée (0 sur 2, jouable à 14 et 69 décisions). Test rouge, puis cristal à venir compté
  dans la note ; toutes les mesures de la spec sont d'après cet ajout.
- **Arène** : `--interactions` (scénarios compétitifs ; sans effet ailleurs), repris par la commande de rejeu et le rapport JSON.
- **Mesures** : A2, graines 6001 à 6100, et A4 à 4, graines 7001 à 7048, branche et `main` en alternance par lots, sans autre calcul ; A3, graines
  9001 à 9005. La p99 à 4 dépend surtout des parties tirées : +30 % sur les 16 premières, +9 % sur 48. Le code lui-même ne coûte rien : sans
  interactions, 8 parties identiques à celles de `main` (mêmes scores, mêmes nombres de décisions), p99 de 867 ms contre 941.
- **Poids** `setbacks` à 0,5 pour Facile et Normal, non réglé (A1 et A2 atteints du premier coup).

À savoir pour le fil 3 :

- Un ordinateur victime ou lanceur répond par `rules.rs`, une décision par réponse : l'écran en verra passer plusieurs pendant un même tour.
- Les faits du tour d'un ordinateur (`WoundGiven`, `CrystalLost`, `UnitSpent`…) sont ceux que lit `setbacks` : même source que l'encart (C66).

### Fil 3 (écran, 2026-12-23)

- **Fait** : étapes 10 à 14, C57 à C66, sans sous-agent (les libellés sont un tableau déjà écrit : les confier à un autre modèle coûtait plus
  que les copier).
- **Tests corrigés avec le code**, assertions inchangées : la Malédiction de mana du test de C58 vise une couleur présente dans la Source, et
  le sort du test de C59 n'est plus un sort de combat (Tempête de neige), impossible à jouer dans la situation du test.
- **Vu à l'œil seulement** : « Effets contre vous » était sous les compétences, hors de l'écran ; « Aucun » était sous la main montrée, hors de la
  fenêtre ; le bouton de Source gelée portait la phrase destinée aux autres joueurs. Les tests passaient.
- **Interface précisée dans la spec** : Rituel de souffrance en boutons directs, quatre libellés de plus.
- **Parties préparées** : chaque main a cinq cartes distinctes, sans quoi la pioche de la mise en place peut y ajouter un double.

### Correction d'A5 (2026-12-24)

- Demandée par Mathieu avant la fusion (D6) : C67 à C69, trois tests rouges, puis `coming_turns` et `probable_discard`.
- **Mesures** : A1, graines 8001 à 8100 ; A2 et A5, 6001 à 6200 ; A3, 9001 à 9005 ; A4, 6101 à 6200 à 2 et 7001 à 7048 à 4, branche et `main` en
  alternance par lots, sans autre calcul. Le dépouillement d'A5 (possédé, jouable, utilisé), refait à partir des traces, retrouve les nombres
  du fil 2 sur les mêmes graines.
- Une unité disponible a désormais un prix : la note peut retenir Normal de l'épuiser. Effet sur son usage des unités non mesuré ; la Gloire ne
  baisse pas.
