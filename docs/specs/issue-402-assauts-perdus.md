# #402 — L'ordinateur n'entre plus dans un assaut perdu d'avance

- Statut : validée (Mathieu, 2026-12-27), implémentée le 2026-12-27 (PR #404) ; A2 manqué de peu, accepté (D3), les autres critères atteints
- Issue : #402 (Epic #301, milestone v0.7.0)
- Dépend de : spec #358 (poids de campagne), #201 (note, frontières, assaut estimé, assaut coopératif), #197 et #274 (assaut coopératif)
- Livret : MKUE p. 9 (*Assign Damage Phase*, 5.c), p. 10 (*City Assaults*), p. 13 (*Cooperative City Assault*)
- Crates touchées : arcanum-players
- Maquette : branche `maquette/402-assauts`, partie de celle de la spec #358 ; règles essayées une à une par la variable `ESSAI` (Essai de faisabilité)
- Sans objet : Actions et événements, Libellés, Interface, Raccourcis clavier

## Objectif

Dans un assaut coopératif, un ordinateur ne se bat plus pour rien : il n'accepte et ne mène que la part qu'il peut gagner, et une fois dans
la cité il attaque au lieu de s'arrêter après avoir pris ses Blessures.

Dans l'essai (Difficile à deux, Coopération éclair), les combats coopératifs sans défenseur vaincu passent de 13 sur 21 (24 parties) à 16 sur 83 (300 parties), et le score
moyen sur 300 parties de 36 à 47. En Coopération totale, il passe de 48 à 62.

## Règles

Aucune règle du jeu ne change : l'ordinateur joue avec les actions existantes. Celles qu'il doit mieux compter :

- **Assommé** (MKUE p. 9, 5.c) : autant de Blessures que la limite de main de son niveau dans un combat, et il défausse sa main. Il ne peut
  plus attaquer avec ses cartes ensuite.
- **Ennemi errant provoqué** (MKUE p. 13, 6.c) : il se bat avec la part du participant dont l'entrée le provoque, et ne se provoque plus pour les suivants (Compendium,
  *Cities* S12).
- **Renoncer à sa part** avant d'entrer (variante de la spec #197, D2 et L11) : ni combat, ni Blessure, ni Réputation perdue ; la part reste debout.

## Pourquoi ces combats ne donnent rien

Causes trouvées en rejouant les 21 combats coopératifs de 24 parties de Coopération éclair (Difficile à deux, graines 20000 à 20023) :

1. **Il s'arrête sans attaquer** (cause principale). Dans un assaut à deux, finir son combat donne la main au participant suivant : c'est une frontière
   (spec #201). Sa valeur comptait encore l'issue du combat abandonné, comme s'il restait à gagner. Finir valait donc plus qu'attaquer. Exemple relevé, contre les
   Mages de glace (armure 6) avec Rage, Détermination et Improvisation : 83,5 pour finir, 74,6 pour les vaincre. Seul face à une
   cité, finir n'est pas une frontière, et le défaut n'existe pas.
2. **Il accepte sans estimer sa part.** Trois cartes qui ne sont pas des Blessures suffisent. Les 3 parts perdues d'avance qu'il a acceptées n'ont vaincu personne.
3. **Il ne renonce pas.** Une part acceptée est toujours menée (spec #201, C77), même quand les défenseurs tirés sont hors de portée.
4. **Son estimation oublie deux règles** : les ennemis errants que son entrée provoque, et la main perdue s'il est assommé.
5. **Difficile et Expert n'ont pas envie de gagner.** Leur juge donne 10 points par défenseur vaincu et environ 30 à l'envie de prendre la cité, qui baisse avec les
   cartes et les unités dépensées pour l'attaquer. Exemple relevé : 172,7 en s'arrêtant, 152,6 en gagnant.

## Modèle

### Finir un combat ne rapporte plus ce qu'on abandonne

La valeur de la frontière « finir le combat » est la note du nœud **moins l'issue de la suite** du combat (`prospect`). Rien d'autre ne change dans cette valeur,
ni pour les autres frontières. Un combat dont tous les ennemis sont vaincus a une suite de 0 : sa fin garde sa valeur d'aujourd'hui.

### Une seule estimation de sa part

Proposer, répondre et renoncer se jugent avec la même estimation, celle de la proposition d'aujourd'hui (spec #201, C74 et C78) : la main, les unités et le mana réels, une
fois payés les points de déplacement qui manquent pour entrer (MKUE p. 7, 3.a). Les payent : une carte (effet de base, ou jouée de côté, qu'une
compétence peut faire valoir 2), une unité prête de Mouvement, qui ne combat alors plus, ou une compétence prête qui donne du Mouvement (issue #408).
Les effets qui demandent un mana ne sont pas comptés, ni Improvisation seule, qui demande une autre carte (dans le combat : issue #411). Elle change sur trois points :

- **Défenseurs** : ceux de sa part s'ils sont déjà tirés ; sinon, comme aujourd'hui, la moyenne des parts possibles.
- **Ennemis errants** que l'entrée provoquerait, sauf ceux qu'un participant précédent a déjà engagés : ajoutés à la part, comptés comme un défenseur.
- **Assommé** : un plan qui prend au moins autant de Blessures que la limite de main du niveau, celles déjà prises dans ce combat comprises, n'attaque plus ensuite.
  Même traitement que la Blessure d'un Paralysant : seules les attaques avant l'assignation des dégâts restent. Vaut pour tout assaut de cité estimé et pour la suite de
  tout combat engagé.

| Décision | Aujourd'hui | Avec cette spec |
|---|---|---|
| Proposer | part estimée supérieure à 0 | inchangé, avec la nouvelle estimation |
| Répondre | accepter avec au moins 3 cartes non-Blessure (`assault_min_hand`) | accepter si sa part estimée est supérieure à 0 |
| Renoncer, avant d'entrer | seulement sans carte non-Blessure en main | si sa part estimée est de 0 ou moins, ou si la main ne permet pas d'entrer ; sinon écarté |

`assault_min_hand` ne sert plus : retiré de `AiParams`, de `facile.ron` et de `normal.ron`.

### Un défenseur vaincu vaut sa part de la cité

Poids de siège (`campagne.ron`) : `note.defenders` passe de 10 à **30**, la valeur de `goals.city_reward` au siège. Ce qui est vaincu garde ainsi dans la note autant que l'envie
de le vaincre.

### Durée du siège

Inchangée : les **trois dernières manches**, en Coopération éclair comme en Coopération totale (D1). L'idée de Mathieu était deux manches en éclair et trois en totale. Avant les
corrections, un siège plus court rendait des points ; après, il n'en rend plus et prend moins de cités (300 parties par ligne, Coopération éclair) :

| | Siège | Une cité prise | Score |
|---|---|---|---|
| Aujourd'hui | 3 manches | 14 % | 36,2 |
| Aujourd'hui | 2 manches | 10 % | 39,3 ± 0,7 |
| Avec cette spec | 3 manches | 17 % ± 2 | 46,6 ± 0,6 |
| Avec cette spec | 2 manches | 11 % ± 2 | 46,7 ± 0,6 |

Ce que le siège coûtait venait donc surtout des combats perdus d'avance, pas de sa durée.

### Ce que la maquette apporte

`own_share_outcome` et `provoked_by_entry` (`goals.rs`), `Stakes::knockout` (`fight.rs`, `assault.rs`, `prospect.rs`), le retrait de la suite dans `frontier_value_from` (`plan.rs`), les
situations des cas (`essai_402` et `essai_402_assomme`, à la fin de `tests/heuristique.rs`). **Ne pas reprendre** : la variable `ESSAI` et `trial`, `SUIVI`, `JUGE`, `ASSAUTS`, `assault_estimate`, la
règle `malus`.

**Précisé au codage**, d'après le livret et les règles ci-dessus :

- Seules les Blessures prises en main assomment (MKUE p. 9, 5.c) : celles qu'un Toxique met dans la défausse n'y comptent pas. La maquette comptait
  les deux.
- La part tirée rapporte sa fraction de la cité entière, comme pendant le combat, même après la part d'un autre. La maquette la rapportait aux seuls
  défenseurs encore debout, ce qui surestimait la part du deuxième participant.
- Une part gagnable le reste jusqu'à l'entrée (C8) : avant d'entrer, l'ordinateur écarte tout coup après lequel elle ne se gagnerait plus. Sans cela, il
  jouait des cartes utiles au combat, puis renonçait (`winnable_share_is_not_spent_before_entering`) : 36 fois sur 300 mains tirées au hasard, 0 avec.

## Essai de faisabilité

Coopération éclair, Difficile à deux, poids de campagne de la spec #358 (siège de trois manches). Un combat « pour rien » : aucun défenseur vaincu.

| Règles | Parties | Combats à deux | Pour rien | Blessures par combat |
|---|---|---|---|---|
| Aujourd'hui | 24 | 21 | 13 | 3,6 |
| Finir un combat | 23 | 18 | 9 | 3,5 |
| Finir, répondre, renoncer, ennemis errants | 13 | 12 | 5 | – |
| Toutes, et 30 par défenseur vaincu | 24 | 11 | 1 | 1,2 |

- Avec toutes les règles : 8 invitations acceptées, 0 refus, 5 renonciations, toutes au début de l'étape du participant. Seul face à une cité, aucun des 6 assauts n'est pour
  rien.
- Neuf parties de plus avec les règles d'aujourd'hui, sur d'autres graines (série interrompue) : 3 combats à deux pour rien sur 7.
- Le dernier combat pour rien vient d'une approximation de l'estimation, pas d'une règle oubliée.
- « Finir » seul ne suffit pas : l'initiateur attaque enfin, mais 7 invités sur 10 ne vainquent encore personne.

Sur 300 parties (graines 20000 à 20299, celles des mesures de la spec #358 ; ± : erreur de la moyenne) :

| Règles | Siège | Une cité prise | Score | Gloire | Victoires |
|---|---|---|---|---|---|
| Aujourd'hui | 3 manches | 14 % | 36,2 | 28,1 | 0 |
| Aujourd'hui | 2 manches | 10 % | 39,3 ± 0,7 | 28,6 | 0 |
| Aujourd'hui | aucun | 3 % | 48,8 | 30,5 | 0 |
| Finir, répondre, renoncer, ennemis errants | 3 manches | 19 % | 38,6 ± 0,7 | 28,8 ± 0,4 | 0 |
| Toutes, et 30 par défenseur vaincu | 3 manches | 17 % | 46,6 ± 0,6 | 31,2 ± 0,4 | 0 |
| Toutes, et 30 par défenseur vaincu | 2 manches | 11 % | 46,7 ± 0,6 | 31,2 ± 0,4 | 0 |

Coopération totale, 200 parties (graines 20000 à 20199) :

| Règles | Siège | Une cité prise | Score | Gloire | Victoires |
|---|---|---|---|---|---|
| Aujourd'hui | 3 manches | 45 % | 47,7 ± 1,4 | 37,1 | 0 |
| Aujourd'hui | aucun | 31 % | 64,2 ± 0,9 | 41,6 | 0 |
| Toutes, et 30 par défenseur vaincu | 3 manches | 50 % | 62,0 ± 0,9 | 42,8 ± 0,7 | 0 |

Les combats de cité des trois séries avec toutes les règles :

| Série | Combats à deux | Pour rien | Blessures par combat | Invitations acceptées / refusées | Renonciations | Assauts seul | Pour rien |
|---|---|---|---|---|---|---|---|
| Éclair, 3 manches | 83 | 16 (19 % ± 4) | 1,9 | 66 / 49 | 49 | 143 | 7 (5 %) |
| Éclair, 2 manches | 76 | 13 (17 % ± 4) | 2,4 | 62 / 46 | 48 | 128 | 10 (8 %) |
| Totale, 3 manches | 137 | 26 (19 % ± 3) | 1,8 | 93 / 75 | 49 | 296 | 5 (2 %) |

- Le score gagne 10 points en éclair et 14 en totale. Il retrouve presque celui d'une partie sans siège (48,8 et 64,2), en prenant bien plus de cités (17 % contre 3 %, 50 %
  contre 31 %). L'écart de cités avec aujourd'hui (14 % et 45 %), lui, reste dans l'erreur des séries.
- Les renonciations sont nombreuses : la part tirée au hasard est souvent plus dure que la moyenne sur laquelle l'ordinateur a accepté. Chacune coûte un tour, mais ni Blessure
  ni Réputation. Les défenseurs vaincus par l'autre participant le restent.

### Facile et Normal

Toutes les règles sauf le poids de siège, qui ne les concerne pas :

| Partie | Parties | Différentes | Score avant / après | Gloire avant / après |
|---|---|---|---|---|
| Normal, Conquête en solitaire | 40 | 6 | 64,3 / 64,4 | 40,4 / 40,6 |
| Normal contre Facile, Conquête éclair (les deux ensemble) | 16 | 6 | 39,7 / 39,6 | 20,8 / 20,5 |

Aucun effet mesurable sur leur force : ces parties ne changent que par le héros assommé. À deux Normal en Coopération éclair, 4 combats de cité en 40 parties :
trop peu pour mesurer, mais ce sont les mêmes règles.

## Comportements attendus

Situations posées par le module de test `cooperatif` (Coopération totale, cité bleue de niveau 5, Léa puis Sam). « Au niveau 7 » : armure 4.

**Finir un combat**

- **C1** — Étant donné Léa au niveau 7, sa part (les Mages de feu) en phase d'attaque et 3 Rages en main, quand elle choisit, alors elle attaque ; aujourd'hui, elle finit
  le combat (`cooperative_fight_is_fought_to_the_end`).
- **C2** — Même situation avec 2 Rages, insuffisantes : elle finit le combat, comme aujourd'hui (`hopeless_cooperative_fight_ends`).
- **C3** — La valeur de la frontière « finir le combat » baisse exactement de l'issue de la suite, et ne change pas quand tous les ennemis sont vaincus
  (`ending_a_fight_drops_its_prospect`).

**Répondre**

- **C4** — Sam, invité pour une part d'un défenseur sur trois, refuse avec 5 Marches en main : il accepte aujourd'hui (`invitee_refuses_a_lost_share`) — MKUE p. 13, 3.c.
- **C5** — Même invitation, Sam au niveau 7 avec 4 Rages et 1 Marche : il accepte (`invitee_accepts_a_winnable_share`).

**Renoncer**

- **C6** — Assaut accepté, Léa doit mener deux défenseurs avec 5 Marches : elle renonce sans jouer de carte, au lieu d'entrer (`lost_share_is_given_up`, C77 de la spec
  #201 réécrit).
- **C7** — La part tirée compte, pas la moyenne : Léa au niveau 7 avec 5 Rages et 1 Marche renonce devant les Glaceurs et les Mages de glace, alors
  que la même main aurait accepté une part inconnue d'un défenseur (C5) (`drawn_share_replaces_the_average`).
- **C8** — Sa part est gagnable (Léa au niveau 7, un défenseur, les Mages de feu, 3 Rages et 1 Marche) : renoncer est écarté, elle entre dans la cité et le vainc
  (`winnable_share_is_carried_out`).

**Estimer**

- **C9** — Un ennemi errant vert (les Creuseurs) à côté de Léa et de la cité : avec 4 Rages et 1 Marche au niveau 1, sa part estimée passe de 4 à -1,5 et elle
  renonce (`provoked_enemy_counts_in_the_share`) — MKUE p. 13, 6.c.
- **C10** — Déjà engagé par Léa et encore debout, le même ennemi ne compte plus dans la part de Sam : même estimation que sans lui
  (`engaged_enemy_does_not_count_twice`) — Compendium, *Cities* S12.
- **C11** — Assommé : contre un défenseur d'armure 3 et d'attaque 10 (5 Blessures), avec 2 Rages, dans une cité blanche ou bleue, l'issue est une victoire si la limite de main est de 6, une
  défaite si elle est de 5 (`knocked_out_hero_does_not_attack`) — MKUE p. 9, 5.c.

**Siège**

- **C12** — `note.defenders` vaut `goals.city_reward` dans les poids de siège (`defeated_defender_keeps_the_city_reward`). C6 de la spec #358 réécrit : la note gagne 30.
- **C13** — Le siège commence toujours trois manches avant la fin (couvert par `siege_weights_start_three_rounds_from_the_end`, spec #358, C3).

**Arène**

- **C14** — Le rapport de l'arène compte, pour chaque siège, ses combats de cité coopératifs, ceux où aucun défenseur n'est vaincu et les Blessures qu'il y prend ; la fusion des lots
  les ajoute au tableau (`city_fights_are_counted`). Sans ces chiffres, A1 et A2 ne se mesurent pas.

### Critères mesurés

Difficile à deux, graines jamais vues, comparées à `main` sur les mêmes parties (entrée `reference` du workflow *Mesures*, `docs/ci.md`).

- **A1** — Coopération éclair, 300 parties : au plus 30 % des combats de cité à deux finissent sans défenseur vaincu (13 sur 21 aujourd'hui).
- **A2** — Mêmes parties : au plus 2,5 Blessures par combat de cité à deux (3,6 aujourd'hui).
- **A3** — Coopération éclair (300 parties) et totale (200) : part des parties avec une cité prise et score au moins égaux à ceux de `main`, à l'erreur de la série près. Victoires :
  mesurées, sans seuil (issue #387).
- **A4** — Attente d'un tour de Difficile en Coopération éclair, 99e centile : pas plus de 20 % au-dessus de `main`.
- **A5** — Normal, Conquête en solitaire, 100 parties : score au moins égal à celui de `main`, à l'erreur près. Difficile contre Normal, Conquête éclair, 200 parties : mesuré, sans
  seuil.

### Résultats

Code final, graines jamais utilisées pour régler (30000 et suivantes), mêmes parties sur `main`, workflow *Mesures* ; A4 en local (graines 31000 et suivantes), les deux versions en même temps.

| Critère | Série | `main` | Avec la spec | Écart | Verdict |
|---|---|---|---|---|---|
| A1, combats à deux sans défenseur vaincu | Coopération éclair, 300 parties, 134 combats | non compté | 20 % | | tenu (30 % au plus) |
| A2, Blessures par combat à deux | mêmes parties | non compté | 2,7 | | **manqué de peu** (2,5 au plus) |
| A3, score | éclair, 300 parties | 35,5 | 44,8 | +9,4 ± 0,8 | tenu |
| A3, parties avec une cité prise | éclair, 300 parties | 14 % | 18 % | +5 ± 3 points | tenu |
| A3, score | totale, 200 parties | 48,0 | 61,5 | +13,5 ± 1,4 | tenu |
| A3, parties avec une cité prise | totale, 200 parties | 48 % | 66 % | +17 ± 4 points | tenu |
| A3, victoires | éclair et totale | 0 | 0 | | mesuré (issue #387) |
| A4, attente d'un tour, 99e centile de chaque siège | éclair, 16 parties | 7,0 et 8,9 s | 7,0 et 7,0 s | | tenu |
| A5, score de Normal | Conquête en solitaire, 100 parties | 61,7 | 61,5 | -0,3 ± 0,3 | tenu, à l'erreur près |
| A5, victoires de Difficile contre Normal | Conquête éclair, 200 parties | 62 % | 62 % | 0 ± 3 points | mesuré |

`main` ne compte pas les combats à deux : les 3,6 Blessures de A2 viennent de l'essai, sur 21 combats. Le compte prend toutes les Blessures du combat, y compris celles des unités
et celles qu'un Toxique met dans la défausse. En Coopération totale (172 combats) : 25 % sans défenseur vaincu et 3,0 Blessures par combat, sans critère.

### Tests existants modifiés

| Test (`crates/arcanum-players/tests/`) | Changement |
|---|---|
| `cooperative_assault_rules` (`heuristique.rs`, C25 et C74) | Accepter et renoncer ne dépendent plus du nombre de cartes : les mains deviennent celles de C4, C5 et C8 |
| `accepted_assault_is_carried_out` (`heuristique.rs`, C77) | **Sens inversé** : avec 5 Marches, Léa renonce (C6) ; C8 garde l'assaut mené |
| `defeated_defender_stays_in_the_note` (`campagne.rs`, C6 de la spec #358) | 10 devient 30 |
| `STAKES` et `limits_never_reject_a_feasible_plan` (`assault.rs`) | Le champ `knockout` s'ajoute, sans changer le sens |

Dans la spec #201, le fil d'implémentation corrige sur place les lignes « Répondre » et « Renoncer » du tableau des règles, C25, C74, C77, l'étape 6 du planificateur et la liste de
`rules`, avec un renvoi ici ; D14 et D15 y restent, avec un renvoi à D2.

Une suite de coups figée d'un ordinateur dans un assaut, ou après de lourdes Blessures, peut changer : le signaler dans la PR.

## Cas limites et refus

- **L1** — La main ne permet pas de payer l'entrée : il refuse, ou renonce (comme aujourd'hui sans carte à jouer ; L11 de la spec #197).
- **L2** — La main ne vainc que l'ennemi errant provoqué, pas son défenseur : la part peut rester estimée au-dessus de 0. Il y va, pour la Gloire. Accepté.
- **L3** — Un héros assommé peut encore attaquer avec ses unités et les points déjà joués ; l'estimation l'ignore, comme pour un Paralysant. Elle est donc prudente.
- **L4** — Une proposition refusée n'est pas refaite dans le tour (spec #201, C76), même avec un autre partage. Avec des refus plus fréquents, c'est ce qui empêche deux ordinateurs
  de se renvoyer la proposition sans fin.
- **L5** — Renoncer ne rend pas le tour (spec #197, D2) : l'ordinateur évite un combat perdu, pas la perte de son tour. C'est pourquoi il juge d'abord avant d'accepter.
- **L6** — Distorsion spatiale active (`PlayerView::move_rules`) : l'entrée ne provoque personne, aucun ennemi errant n'est ajouté à la part.

## Interactions avec l'existant

| Point | Question | Cas |
|---|---|---|
| Facile et Normal | Mêmes règles pour finir, répondre, renoncer et estimer ; les poids de siège ne les concernent pas | C1 à C11, A5 |
| Équipier humain | Un ordinateur refuse ou renonce plus souvent quand sa part est perdue. Le joueur voit déjà le refus et la renonciation (spec #197) | C4, C6 |
| Compétitif | L'assaut à plusieurs en option (spec #274) suit les mêmes règles | C4 à C8 |
| Répétition sans fin | Refus, puis nouvelle proposition | L4 |
| Site d'aventure | Finir un combat gagné y est aussi une frontière (dé de récompense), mais sa suite vaut 0 | C3 |
| Sauvegarde | Aucun champ ajouté ; les poids embarqués ne sont pas sauvegardés | — |
| Temps de calcul | L'estimation au moment de répondre et de renoncer s'ajoute, une fois par décision | A4 |

Non concernés : retour en arrière, tutoriel et explications.

## Information cachée

La vue ne gagne aucun champ. La part tirée se lit dans la vue du participant, qui la voit déjà (spec #197) ; avant le tirage, seule la moyenne des
parts possibles compte. Un ennemi errant est face visible.

## Hors périmètre

- Gagner ces scénarios : issue #387.
- Proposer un autre partage après un refus.
- Changer ce que vaut un défenseur vaincu hors du siège (seul, en duel, Facile et Normal).
- La pénalité `frontier.combat` (-4) d'un combat gagné sur un site d'aventure : comptée à tous les niveaux depuis la spec #201, sans rapport avec les cités.

## Questions ouvertes

Aucune.

## Décisions

- **D1** (Mathieu, 2026-12-27) — Le siège garde trois manches dans les deux scénarios (Q1). Deux manches en Coopération éclair donnent le même score, mais 11 % de parties avec une
  cité prise au lieu de 17 %. Cas : C13.
- **D2** (Mathieu, 2026-12-27) — Un ordinateur qui a accepté un assaut y renonce avant d'entrer si les défenseurs tirés sont trop forts pour lui, avec un équipier humain aussi (Q2). Cela
  remplace la règle « l'assaut accepté est mené » de la spec #201 (C77, D15). Cas : C6 à C8.
- **D3** (Mathieu, 2026-12-27) — A2 est accepté à 2,7 Blessures par combat, pour 2,5 au plus demandés (Résultats).
- **Spec validée** telle quelle par Mathieu le 2026-12-27.
