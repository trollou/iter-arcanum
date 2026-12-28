# Force des niveaux de l'ordinateur

Classement des cinq niveaux entre eux (spec [#304](../specs/issue-304-reglage-par-auto-jeu.md)), refait à chaque version `X.Y.0` qui
change l'ordinateur (`docs/release.md`).

- **Version** : v0.7.0-dev, spec #304 (Expert a ses poids de duel), 2026-12-28.
- **Parties** : Conquête éclair à deux, 100 par paire de niveaux, places alternées, graines 81000 à 81049.

| Niveau | Elo | Écart avec le niveau en dessous |
|---|---|---|
| Expert | 1230 ± 29 | 145 |
| Difficile | 1085 ± 26 | 85 |
| Normal | 1000 | 102 |
| Facile | 898 ± 27 | 805 |
| Hasard | 94 ± 124 | |

Normal est placé à 1000 ; 100 points d'écart valent 64 % de victoires. Les points sont ceux qui expliquent le mieux toutes les parties
ensemble. Hasard n'a gagné aucune partie : ses points ne disent que « bien en dessous ».

Victoires de la ligne contre la colonne, une victoire partagée comptant pour moitié :

| | Expert | Difficile | Normal | Facile | Hasard |
|---|---|---|---|---|---|
| **Expert** | | 70 % ± 5 | 78 % ± 4 | 89 % ± 3 | 100 % |
| **Difficile** | 31 % ± 5 | | 64 % ± 5 | 73 % ± 4 | 100 % |
| **Normal** | 21 % ± 4 | 36 % ± 5 | | 65 % ± 5 | 100 % |
| **Facile** | 11 % ± 3 | 27 % ± 4 | 35 % ± 5 | | 100 % |
| **Hasard** | 0 % | 0 % | 0 % | 0 % | |

## Le refaire

Lancer « Mesures » (`docs/ci.md`) avec le fichier de séries `scripts/series/classement.txt` : 1 000 parties, une à deux heures
sur huit machines. Le bilan finit par ces deux tableaux ; les recopier ici avec la date et la version. En local, sur les résultats de
`arena --results` : `cargo run --release -p arcanum-players --bin arena -- --merge resultats.jsonl --ranking`.
