# Force des niveaux de l'ordinateur

Classement des cinq niveaux entre eux (spec [#304](../specs/issue-304-reglage-par-auto-jeu.md)), refait à chaque version `X.Y.0` qui
change l'ordinateur (`docs/release.md`).

- **Version** : v0.7.0 (commit efabb21, dont le juge de duel d'Expert, spec [#426](../specs/issue-426-juge-entraine.md)), 2026-12-30.
- **Parties** : Conquête éclair à deux, 100 par paire de niveaux, places alternées, graines 81000 à 81049.

| Niveau | Elo | Écart avec le niveau en dessous |
|---|---|---|
| Expert | 1333 ± 34 | 208 |
| Difficile | 1125 ± 28 | 125 |
| Normal | 1000 | 133 |
| Facile | 867 ± 29 | 778 |
| Hasard | 89 ± 125 | |

Normal est placé à 1000 ; 100 points d'écart valent 64 % de victoires. Les points sont ceux qui expliquent le mieux toutes les parties
ensemble. Hasard n'a gagné aucune partie : ses points ne disent que « bien en dessous ».

Classement précédent (spec #304, 2026-12-28) : Expert 1230 ± 29, Difficile 1085 ± 26, Facile 898 ± 27. Tout l'écart ne vient pas du
juge : l'assaut de nuit (#424) et le repos (#435) ont aussi changé les ordinateurs entre les deux.

Victoires de la ligne contre la colonne, une victoire partagée comptant pour moitié :

| | Expert | Difficile | Normal | Facile | Hasard |
|---|---|---|---|---|---|
| **Expert** | | 76 % ± 4 | 88 % ± 3 | 96 % ± 2 | 100 % |
| **Difficile** | 24 % ± 4 | | 68 % ± 5 | 80 % ± 4 | 100 % |
| **Normal** | 12 % ± 3 | 31 % ± 5 | | 70 % ± 5 | 100 % |
| **Facile** | 4 % ± 2 | 20 % ± 4 | 30 % ± 5 | | 100 % |
| **Hasard** | 0 % | 0 % | 0 % | 0 % | |

## Le refaire

Lancer « Mesures » (`docs/ci.md`) avec le fichier de séries `scripts/series/classement.txt` : 1 000 parties, une à deux heures
sur huit machines. Le bilan finit par ces deux tableaux ; les recopier ici avec la date et la version. En local, sur les résultats de
`arena --results` : `cargo run --release -p arcanum-players --bin arena -- --merge resultats.jsonl --ranking`.
