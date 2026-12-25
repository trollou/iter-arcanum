# #358 — Difficile et Expert : préparer la prise des cités

- Statut : brouillon (essai de faisabilité fait ; aucune méthode essayée n'approche l'objectif, voir Q1)
- Issue : #358 (Epic #301, milestone v0.7.0)
- Dépend de : spec #303 (recherche entre stratégies), #201 (note, buts, assaut estimé), #371 (outils de mesure)
- Livret : MKUE p. 8, 1 (défenseurs), p. 10 (*City Assaults*), p. 13 (*Cooperative City Assault*), p. 19 et 20 (scénarios)
- Crates touchées : arcanum-players
- Maquette : branche `maquette/358-prise-des-cites`, mode d'emploi dans `essais-358/LISEZMOI.md`

Les sections Modèle, Comportements attendus et suivantes seront écrites une fois Q1 tranchée.

## Objectif

Difficile et Expert gagnent les scénarios qui demandent de prendre toutes les cités : Conquête en solitaire et Coopération éclair à deux.
Objectif de Mathieu : 50 % de victoires pour Difficile, 75 % pour Expert.

## Essai de faisabilité

Conquête en solitaire sauf mention contraire, un fil de calcul par partie. Graines 9000 et suivantes pour essayer, 9500 et suivantes pour
confirmer. Sur 32 à 40 parties, un pourcentage proche de 5 % a une erreur de 3 à 4 points.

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
4. **La nuit, il ne sait pas estimer l'assaut.** Les défenseurs encore face cachée ne sont comptés que par la couleur de leur jeton
   (`frontier.enemies`), jamais par l'issue du combat.

### Ce qui a été essayé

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

Viser les cités affaiblit l'ordinateur en duel : ces buts sont à réserver au solitaire et à la coopération. **Cette spec ne creusera donc pas
l'écart entre Difficile et Normal** en duel, sauf si le héros progresse plus vite.

### Lecture

- L'objectif de 50 % n'est pas à portée d'un réglage ni d'un but de plus : il manque environ une manche d'avance au héros.
- Ce qui paraît le plus utile est de le faire progresser plus vite : suivre un but sur plusieurs tours (un combat, un recrutement, puis une cité) au lieu
  de le choisir de nouveau à chaque tour. Pas encore essayé. Un héros plus fort servirait aussi en duel.

## Questions ouvertes

- **Q1** — Quelle suite pour cette spec ? (a) Poursuivre les essais sur la progression du héros, puis écrire la spec avec des objectifs tirés
  des mesures (recommandé) ; (b) une spec réduite, qui garde l'estimation de l'assaut de nuit, sans promesse de victoire ;
  (c) reporter l'issue après la v0.7.0.
