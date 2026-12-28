# #358 — Difficile et Expert : préparer la prise des cités

- Statut : validée (Mathieu, 2026-12-25), implémentée le 2026-12-26 ; A1 manqué, accepté (D4), les autres critères atteints
- Issue : #358 (Epic #301, milestone v0.7.0), avenant de l'issue #424 (assaut de nuit : C9, C10, C13, D5)
- Dépend de : spec #303 (recherche entre stratégies), #201 (note, buts, assaut estimé), #371 (outils de mesure)
- Livret : MKUE p. 10 (*City Assaults*), p. 13 (*Cooperative City Assault*), p. 19 et 20 (scénarios)
- Crates touchées : arcanum-players
- Maquette : branche `maquette/358-prise-des-cites`, mode d'emploi dans `essais-358/LISEZMOI.md`
- Sans objet : Actions et événements, Libellés, Interface, Raccourcis clavier

## Objectif

Dans les scénarios sans adversaire où il faut prendre des cités, le héros de Difficile et d'Expert progresse un peu plus vite. En coopération, ils
assaillent en plus les cités pour de bon dans les dernières manches, au lieu de ne presque jamais essayer (D4).

L'objectif de départ (50 % de victoires pour Difficile, 75 % pour Expert) **n'est pas atteint** : aucun essai n'a donné une seule victoire. La spec
vise un premier palier, des parties où une cité est prise (D2) ; les victoires sont portées par l'issue #387.

## Règles

- **Défenseurs d'une cité** : retournés dès qu'un héros est à côté, même la nuit (carte City, *even at Night* ; spec 062). Au pied d'une cité, l'ordinateur
  les voit donc toujours : un assaut de nuit s'estime comme de jour. Rien ne change : l'ordinateur joue avec les actions existantes.
- **Défenseurs d'une forteresse ou d'une tour de mage, la nuit** (MKUE p. 8, 1) : ils restent face cachée jusqu'à l'engagement. Quand l'ordinateur
  envisage d'engager ce combat, il le vaut par son **issue estimée** avec la main réelle, moyenne des tirages possibles de la couleur, ennemis
  errants provoqués compris, à la place du but de ce site et de la valeur de la couleur du jeton. Cette règle vaut pour **tous les niveaux qui
  planifient** (Facile compris, qui partage le planificateur) et tous les scénarios (D5).

## Modèle

- **Poids de campagne** : des écarts aux poids de Normal, dans un fichier embarqué `crates/arcanum-players/content/ai/campagne.ron`, en deux jeux :
  - **croissance**, dès la première manche ;
  - **siège**, **en équipe seulement** (D4), qui complète la croissance dans les **trois dernières manches** du scénario (à partir de la manche 2 en
    Coopération éclair, 4 en Coopération totale). En solitaire, la croissance dure toute la partie.
- **Quand** : Difficile ou Expert, scénario où des cités sont à prendre (`CityRule::Levels`) et sans adversaire (seul, ou en équipe).
- **Où** : ils remplacent les poids de Normal partout dans la recherche (Normal en tête, stratégies, joueurs simulés, juge). Une recherche garde
  les poids de la manche où elle commence.
- **Deux termes nouveaux de la note**, nuls hors siège : `defenders` par défenseur de cité vaincu, `tiles` en moins par tuile encore dans la pioche.
  Ils restent acquis d'un tour à l'autre.
- **`besieging`** : facteur du but d'exploration et de la valeur d'une tuile révélée tant qu'une cité connue reste à prendre.

Valeurs de départ, celles des mesures (les autres poids sont ceux de Normal) :

| Poids | Normal | Croissance | Siège |
|---|---|---|---|
| `note.level_progress` | 3 | 9,33 | 9,33 |
| `note.units` | 3 | 2,34 | 2,34 |
| `note.reputation` | 0,5 | 0,7 | 0,7 |
| `note.round_reserve` | 0,1 | 0,24 | 0,24 |
| `goals.combat` | 1 | 1,06 | 1,06 |
| `goals.runner_up` | 0,25 | 0,18 | 0,18 |
| `goals.reach` | 20 | 17,87 | 17,87 |
| `goals.urgency` | 1 | 0,51 | 0,51 |
| `goals.deck_share` (retiré par l'issue #435) | 0,5 | 0,49 | 0,49 |
| `goals.city_reward` | 10 | 15,4 | 30 |
| `goals.exploration` | 2,5 | 2,5 | 5 |
| `note.expected_wound` | -1,5 | -1,5 | -0,8 |
| `note.defenders` | 0 | 0 | 10 (30 depuis [#402](issue-402-assauts-perdus.md)) |
| `note.tiles` | 0 | 0 | 2 |
| `goals.besieging` | 1 | 1 | 0,3 |

La maquette apporte les deux termes de la note, `besieging` et les outils de mesure. **Ne pas reprendre** le but suivi d'un tour à
l'autre ni les cartes gardées en main, sans effet. L'assaut de nuit, écarté d'abord (D3), est rétabli (D5).

## Essai de faisabilité

Conquête en solitaire sauf mention contraire, un fil de calcul par partie. Sur 32 à 40 parties, un pourcentage proche de 5 % a une erreur de
3 à 4 points ; sur 60 parties, 12 % à ± 4 ; sur 32, 19 % à ± 7.

### Pourquoi l'ordinateur ne prend pas les cités

État moyen de Normal à la fin de chaque manche (60 parties) :

| Manche | Gloire | Niveau | Unités | Cités révélées |
|---|---|---|---|---|
| 2 | 8,1 | 2,6 | 1,2 | 0 |
| 3 | 13,9 | 3,3 | 1,9 | 0,1 |
| 4 | 20,9 | 4,1 | 2,1 | 0,4 |
| 5 | 29,8 | 5,0 | 2,5 | 0,7 |
| 6 | 39,0 | 5,8 | 2,8 | 1,1 |

1. **Il les découvre trop tard.** Une victoire en demande deux, et la seconde n'est le plus souvent jamais révélée. Difficile n'est pas plus
   rapide : 0,9 cité à la fin de la partie (24 parties).
2. **Il arrive devant trop faible.** Une cité posée à côté du héros au début de la manche 5, puis assaillie jusqu'à la fin de la partie avec des
   poids qui y poussent (37 parties) :

   | Niveau du héros | Parties | Cité de niveau 5 prise | Cité de niveau 8 prise |
   |---|---|---|---|
   | 1 à 3 | 4 | 0 % | 0 % |
   | 4 | 16 | 25 % | 0 % |
   | 5 | 16 | 56 % | 19 % |

   Assaillir la même cité plusieurs tours de suite marche donc : une prise demande environ six tours. Mais il faut un héros de niveau 5
   au moins, que Normal n'a qu'à la fin de la manche 5.
3. **Un tiers de ses tours ne rapporte rien** : ni Gloire, ni unité, ni carte, ni tuile (31 à 41 % selon la manche, 32 parties). C'est la réserve
   la plus visible pour progresser plus vite.
4. **La nuit, il ne sait pas estimer l'assaut d'une forteresse ou d'une tour de mage**, dont les défenseurs restent face cachée : ils ne sont comptés
   que par la couleur de leur jeton (`frontier.enemies`). Une cité n'est pas concernée (D3).

### Réglage retenu

Trouvé en essayant 27 réglages où une dizaine de poids changent ensemble, puis mesuré sur des graines jamais vues. À la fin de la manche 3, la
croissance gagne 1,4 à 1,9 de Gloire (164 parties) ; les autres réglages ne se distinguent pas de Normal.

| Scénario | Joueur | Graines | Gloire | Assauts par partie | Une cité prise | Victoires |
|---|---|---|---|---|---|---|
| Solitaire | Poids de Normal | 11000 (60) | 39,2 | 0,02 | 0 % | 0 |
| | Croissance seule | 11000 (60) | 42,3 | 0,05 | 0 % | 0 |
| | Croissance puis siège | 11000 (60) | 41,0 | 0,45 | 12 % | 0 |
| | Croissance puis siège | 12000 (60) | 40,6 | 0,70 | 12 % | 0 |
| | Poids de Normal puis siège | 12000 (60) | 36,9 | 0,80 | 7 % | 0 |
| | Difficile aujourd'hui | 11100 (32) | 46,1 | 0 | 0 % | 0 |
| | Difficile, croissance puis siège | 11100 (32) | 47,1 | 0,50 | 6 % | 0 |
| | Difficile, croissance puis siège | 13000 (60) | 48,3 | 0,45 | 12 % | 0 |
| Coopération éclair | Poids de Normal | 11300 (32) | 22,0 | 0,16 | 3 % | 0 |
| | Croissance puis siège | 11300 (32) | 22,2 | 1,03 | 12 % | 0 |
| | Difficile, croissance puis siège | 13100 (32) | 27,5 | 1,88 | 19 % | 0 |

En duel, la croissance seule donne à Difficile 62 % ± 8 de victoires contre Normal (40 parties), comme aujourd'hui (62 % ± 3) : elle ne creuse pas
l'écart entre les deux niveaux, et reste donc réservée aux scénarios sans adversaire.

### Essais sans effet

| Essai | Graines | Gloire | Parties avec une cité prise | Victoires |
|---|---|---|---|---|
| Difficile aujourd'hui | 9000 (24) | 45,6 | 0 % | 0 |
| | 9500 (32) | 44,8 | 3 % | 0 |
| Difficile, buts de siège dès la manche 3 | 9000 (24) | 44,7 | 12 % | 0 |
| | 9500 (32) | 42,0 | 3 % | 0 |
| Le même, et cartes gardées en main | 9500 (32) | 40,6 | 9 % | 0 |
| Normal aujourd'hui | 9500 (40) | 41,6 | 5 % | 0 |
| Normal, buts de siège dès la manche 3 | 9000 (24) | 37,3 | 17 % | 0 |
| | 9500 (40) | 34,6 | 2 % | 0 |
| Normal, cartes gardées en main | 9500 (40) | 42,8 | 2 % | 0 |

- **Buts de siège** : chaque défenseur vaincu et chaque tuile révélée restent acquis dans la note, la cité vaut plus, une Blessure coûte moins, et
  l'exploration compte moins une fois une cité connue. L'assaut de nuit y est estimé par l'issue moyenne des tirages. Le gain vu sur les
  premières graines **ne se confirme pas** sur les graines neuves.
- **Assaut de nuit** seul : aucun effet mesurable (5 % sans, 2 % avec, buts de siège, 40 parties).
- **Cartes gardées en main** : les combats à venir sont estimés avec elles, et non plus avec une main moyenne. Aucun effet mesurable.
- **Découvrir plus vite** (exploration plus forte dès le début) : la première cité vient une manche plus tôt, mais le héros perd un niveau.
- **But suivi d'un tour à l'autre** : le but choisi au début d'un tour est gardé, les autres valant 30 ou 60 % de leur valeur, sauf si l'un vaut nettement
  plus. Pas de gain à la fin de la manche 3 (13,8 à 14,3 de Gloire contre 15,6, 32 parties).
- **Autres poids** (niveau, Blessures, portée, combats, unités, deuxième but) et faisceau deux fois plus large : aucun ne fait progresser
  le héros nettement plus vite pendant les trois premières manches (32 parties chacun).
- **Coopération éclair** : avec les buts de siège dès la manche 2, Normal prend une cité dans 1 partie sur 12, contre 0 sur 24 aujourd'hui.

### En duel

Conquête éclair contre Normal, mêmes graines, places alternées :

| Joueur | Parties | Victoires |
|---|---|---|
| Difficile aujourd'hui | 40 | 64 % ± 8 |
| Difficile, buts de siège dès la manche 2 | 39 | 45 % ± 8 |
| Difficile, assaut de nuit seul | 40 | 66 % ± 8 |

Viser les cités affaiblit l'ordinateur en duel : ces buts sont réservés aux scénarios sans adversaire. **Cette spec ne creuse pas l'écart entre
Difficile et Normal** en duel.

### Lecture

Une victoire demande deux cités, la seconde de niveau 8 ; en moyenne une seule est découverte à la fin de la partie, et le héros n'a le niveau pour la
première qu'à la manche 5. Il manque plus d'une manche d'avance, qu'aucun réglage ni but de plus n'a donnée.

## Comportements attendus

- **C1** — `campagne.ron` se lit et passe la validation ; une valeur non finie, ou un poids inconnu, est refusé (`embedded_campaign_weights_are_valid`,
  `invalid_campaign_weights_are_refused`).
- **C2** — Conquête en solitaire : poids de croissance aux six manches, jamais de siège (`solo_conquest_never_sieges`).
- **C3** — Coopération éclair : croissance à la manche 1, croissance et siège aux manches 2 à 4 ; Coopération totale : croissance aux manches 1 à 3,
  croissance et siège aux manches 4 à 6 (`siege_weights_start_three_rounds_from_the_end`).
- **C4** — Conquête éclair et Conquête totale (adversaires), Première reconnaissance (aucune cité à prendre) : poids de Normal à toutes les manches
  (`campaign_weights_need_cities_and_no_opponent`).
- **C5** — Facile et Normal gardent leurs poids dans tous les scénarios : même suite de coups qu'avant la spec pour une graine donnée, hors assaut de nuit (C9)
  (`normal_ignores_campaign_weights`).
- **C6** — Défenseurs vaincus : avec les poids de siège, la note de deux états identiques sauf un défenseur de cité vaincu de plus diffère de `defenders`
  (`defeated_defender_stays_in_the_note`).
- **C7** — Tuiles : une tuile de moins dans la pioche ajoute `tiles` à la note ; rien sans cité à prendre (`revealed_tile_stays_in_the_note`).
- **C8** — Une cité connue reste à prendre : le but d'exploration et la valeur d'une tuile révélée sont multipliés par `besieging` ; toutes les cités
  connues prises, par 1 (`known_city_dampens_exploration`).
- **C9** — La nuit, Normal assaille une forteresse au défenseur caché que sa main vainc, pas avec une main qui n'en vainc aucun
  (`hero_assaults_a_hidden_keep_his_hand_wins`).
- **C10** — La valeur d'engager cet assaut ne dépend ni des poids `frontier.enemies` ni du poids du but de ce combat : l'issue estimée les remplace
  (`night_assault_replaces_the_color_and_the_goal`).
- **C13** — Un ennemi errant provoqué par l'assaut compte dans l'issue (`night_assault_counts_the_provoked_enemy`).
- **C11** — Dans l'arène, un siège Difficile ou Expert joue avec les poids de campagne, `--params` donné ou non (`arena_hard_seat_uses_campaign_weights`).
- **C12** — Difficile, budget minimal, finit une partie de Conquête en solitaire et une de Coopération éclair sans anomalie (couvert par
  `hard_plays_every_scenario`, spec #303, C9, avec les poids de campagne).

### Critères mesurés

Avec l'arène, sur des graines jamais vues (20000 et suivantes), Difficile sauf mention contraire. Pour Expert, seul A5 est exigé : ses
parties sont trop longues pour une grande série.

- **A1** — Conquête en solitaire, 100 parties : une cité prise dans au moins 8 % des parties (4 % aujourd'hui, spec #303, A2).
- **A2** — Coopération éclair à deux, 100 parties : une cité prise dans au moins 12 % des parties (2 % aujourd'hui).
- **A3** — Victoires des mêmes parties : mesurées, sans seuil.
- **A4** — Conquête en solitaire, Gloire moyenne au moins égale à celle de Difficile d'aujourd'hui moins l'erreur de la série (41,4 ± 1,2).
- **A5** — Attente d'un tour, 99e centile : pas plus de 20 % au-dessus d'aujourd'hui (spec #303, A5), Difficile et Expert.

- **A6** — Difficile contre Normal, Conquête éclair, 200 parties : remesuré sans seuil (demande de Mathieu, spec #303, D6). Cette spec ne le change pas (C4) ;
  l'écart attendu est celui d'aujourd'hui, aux corrections de la relecture de #303 près.

### Résultats

Mesures des 2026-12-25 et 26, Difficile, graines 20000 et suivantes (`scripts/series/prise-des-cites.txt` et `prise-des-cites-suite.txt`) ; ± :
erreur de la moyenne. Le réglage retenu (D4) : croissance seule en solitaire, croissance puis siège en coopération.

| Critère | Résultat | Cible | |
|---|---|---|---|
| A1, solitaire, une cité prise | 5 % (300 parties) | 8 % | manqué, accepté (D4) |
| A2, coopération, une cité prise | 11 % (100 parties), 16 % (200 de plus), soit 14 % ± 2 | 12 % | atteint sur 300, pas sur 100 |
| A3, victoires | 0 en 600 parties, aucune non plus dans les essais de D4 | sans seuil | #387 |
| A4, Gloire en solitaire | 47,0 ± 0,8 (300 parties) | au moins 40,2 | atteint |
| A5, Difficile, 99e centile, avant / après | solitaire 5,3 s / 5,7 s (12 parties), coopération 7,3 s / 8,6 s (7 parties) | au plus + 20 % | atteint |
| A5, Expert, 99e centile, avant / après | solitaire 10,2 s / 11,4 s (14 parties), coopération 15,0 s / 10,7 s (2 parties) | au plus + 20 % | atteint |
| A6, Difficile contre Normal | 62 % ± 3 (200 parties) | sans seuil | inchangé |

- Les 100 premières parties ne tranchaient pas à 3 points près : 200 parties neuves ont été ajoutées à A1 et à A2, et toutes comptent.
- **Avec ou sans siège** (D4), 300 parties par case, mêmes graines :

  | | Croissance seule | Croissance puis siège |
  |---|---|---|
  | Solitaire, une cité prise | 5 % | 7 % |
  | Solitaire, score | 77,8 | 68,2 |
  | Solitaire, Gloire | 47,0 | 44,8 |
  | Coopération, une cité prise | 3 % | 14 % |
  | Coopération, score | 48,8 | 36,2 |
  | Coopération, Gloire | 30,5 | 28,1 |

  Le siège accepte plus de Blessures et perd plus de combats. En solitaire, 5 % et 7 % ne se départagent pas.
- Difficile d'avant la spec, en solitaire, sur les 100 premières graines : une cité prise dans 1 % des parties, Gloire 44,4 ± 1,2, score 74,5 ± 1,8.
- D3 ne coûte rien : avec l'estimation de nuit de la maquette (forteresses et tours de mage) et le siège, en solitaire, sur ces 100 graines, une
  cité est prise dans 7 % des parties au lieu de 6 %.
- A5 : les deux versions côte à côte sur la même machine, deux fils de calcul chacune. Une première série de quatre parties d'Expert en solitaire
  donnait 7,5 s / 9,7 s (+ 29 %) ; les 14 suivantes, sur d'autres graines, + 12 %. Les attentes en solitaire
  ont été mesurées avec le siège, avant D4 ; elles n'ont pas été reprises sans lui.

### Tests existants modifiés

`hard_plays_every_scenario` (`crates/arcanum-players/tests/recherche.rs`) joue maintenant avec les poids de campagne, pour couvrir C12.

Aucun autre : les tests qui construisent `SearchPlayer::new` (`crates/arcanum-players/tests/recherche.rs`) jouent avec les poids qu'on
leur donne. Une suite de coups figée en Conquête en solitaire ou en coopération par Difficile changerait : le signaler dans la PR.

## Cas limites et refus

- **L1** — Une recherche en cours au changement de manche garde ses poids ; la suivante prend ceux de la nouvelle manche.
- **L2** — Partie chargée au milieu d'une manche : les poids se déduisent de la vue (scénario, manche), rien n'est sauvegardé.
- **L3** — Retiré (D4) : aucun scénario en équipe n'a trois manches ou moins.
- **L4** — Toutes les cités du plateau prises, d'autres encore cachées : l'exploration reprend tout son poids (C8).

## Interactions avec l'existant

| Point | Question | Cas |
|---|---|---|
| Nombre de joueurs | Solitaire : croissance seule ; équipe : croissance puis siège ; duels : rien | C2 à C4 |
| Assaut coopératif | Mêmes règles de proposition et d'acceptation (spec #201, C72 à C75), poids différents | C3, A2 |
| Sauvegarde | Aucun champ ajouté | L2 |
| Temps de calcul | Plus d'assauts, donc plus de combats longs | A5 |

Non concernés : retour en arrière, tutoriel et explications.

## Information cachée

La vue ne gagne aucun champ. Tuiles : seul leur nombre dans la pioche compte (C7).

## Hors périmètre

- Gagner ces scénarios (50 % et 75 % de victoires) : issue #387.
- Creuser l'écart entre Difficile et Normal en duel.
- Changer les poids de Facile et de Normal (l'assaut de nuit, C9, change en revanche leurs coups).

## Questions ouvertes

Aucune.

## Décisions

- **D1** (Mathieu, 2026-12-25) — Après un premier essai sans succès, continuer à chercher comment faire progresser le héros plus vite, puis écrire la spec avec
  des objectifs tirés des mesures.
- **D2** (Mathieu, 2026-12-25) — La spec est validée comme premier palier, sans victoire attendue ; l'objectif de 50 % et 75 % passe à l'issue #387.
- **D3** (Mathieu, 2026-12-25) — L'estimation d'un assaut de nuit contre des défenseurs face cachée (C9, C10) est retirée : ce cas n'arrive jamais
  devant une cité. Dans la maquette, elle ne servait qu'aux forteresses et aux tours de mage, sans effet mesurable. **Annulée par D5.**
- **D4** (Mathieu, 2026-12-26) — Le siège ne vaut qu'en coopération. En solitaire, il coûte environ 10 points de score sans gain net de cités ; en
  coopération, il fait passer les parties avec une cité prise de 3 % à 14 % (Résultats). La cible de A1 reste manquée, ce choix l'accepte. Cas
  modifiés : C2, C3, L3.
- **D5** (Mathieu, 2026-12-27, issue #424) — D3 est annulée : mesurée sur le score et sur plus de parties que devant les cités, l'estimation de
  l'assaut de nuit apporte un petit gain (Normal, Conquête en solitaire, 96 parties : + 2,6 ± 1,1 de score ; Difficile, 24 parties :
  + 1,5 ± 1,4, non concluant). C9 et C10 sont rétablis, C13 ajouté.

  Confirmé sur le code final, Conquête en solitaire, graines neuves, avant → après sur les mêmes parties (le 2026-12-28) :

  | Niveau | Graines | Gloire | Score |
  |---|---|---|---|
  | Normal | 40000 à 40399 | 41,8 → 42,7 (+ 0,9 ± 0,3) | 65,7 → 67,6 (+ 1,9 ± 0,4) |
  | Difficile | 41000 à 41149 | 47,0 → 48,0 (+ 1,0 ± 0,6) | 76,9 → 80,1 (+ 3,1 ± 0,9) |

  Parties avec une cité prise : Normal 1 % → 0 %, Difficile 2 % → 3 % (pas d'écart mesurable). Temps de calcul non mesuré à part.

  **Facile** garde la correction (défaut de calcul, pas un choix de niveau ; arbitrage du fil coordinateur, 2026-12-28). Même méthode, graines 40000
  à 40399 : Gloire 29,8 → 30,4 (+ 0,6 ± 0,2), score 47,8 → 49,0 (+ 1,2 ± 0,3). Normal contre Facile, Conquête éclair, 400 parties (graines 42000 à
  42199, places alternées) : Normal gagne 66 % avant comme après (écart 0 ± 1 point), dans la cible de 65 à 70 % (spec #201, A2).
