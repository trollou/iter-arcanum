# Parties de référence

Trois victoires en Conquête en solitaire, jouées par Claude en ligne de commande le 2026-12-27 (issue #387). Chacune prend les
deux cités, de niveaux 5 et 8. Elles servent de repère pour les ordinateurs : que feraient-ils à la même place ?

| Partie | Héros, graine | Score | Gloire | Blessures | Normal, même graine | Difficile, même graine |
|---|---|---|---|---|---|---|
| `tovak-95000.json` | Tovak, 95000 | 192 | 102 | 0 | 74 | 80 |
| `arythea-95001.json` | Arythea, 95001 | 164 | 87 | 0 | 91 | 80 |
| `goldyx-95002.json` | Goldyx, 95002 | 193 | 119 | 11 | 55 | 104 |

Les ordinateurs n'ont joué qu'une partie par graine, sans prendre de cité : ces scores situent l'écart, ils ne le mesurent pas.

- **Ouvrir une partie** : ce sont des sauvegardes ordinaires, que le jeu sait charger une fois copiées dans son dossier de
  sauvegardes. En ligne de commande : `docs/jouer-en-ligne-de-commande.md`. Travailler sur une copie, `play` réécrit son fichier.
- **Format** : écrit par la version 0.7.0-dev. Aucun test ne les relit. Si un changement de format les rend illisibles, elles se rouvrent
  avec le code du commit qui les a ajoutées.
- **Limite** : ces parties ne sont pas parfaites. Goldyx perd par exemple son dernier combat, contre deux Dragons supérieurs,
  pour 5 Blessures.
