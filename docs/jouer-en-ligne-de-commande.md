# Jouer une partie en ligne de commande

`play` (crate `arcanum-cli`, issue #422) joue une partie sans écran, une commande à la fois. C'est un outil de développement,
en anglais, qui n'est pas livré avec le jeu. Il sert à jouer une situation, à produire une partie de référence ou à reproduire
un bug depuis une sauvegarde. Il s'adresse surtout à Claude, qui joue ainsi de vraies parties (#387).

Limites : un seul héros, tenu par un humain. Une partie neuve est une Conquête en solitaire ; une sauvegarde ou une partie
préparée (`scripts/parties/`, à copier d'abord) d'un autre scénario à un joueur se reprend aussi.

## Commencer, continuer

```
cargo build --release -p arcanum-cli
target/release/play partie.json new Tovak 95000            # Conquête en solitaire, graine 95000
target/release/play partie.json earlybird                  # une commande : la tactique
target/release/play partie.json "march basic" "move 1,0"   # plusieurs, dans l'ordre
```

Chaque appel relit le fichier, joue les commandes et le réécrit ; il ne le touche pas si rien n'a été joué. C'est une sauvegarde
ordinaire, que le jeu sait charger. Seule l'étape d'un tutoriel en cours est perdue.

| Commande (un argument chacune) | Effet |
|---|---|
| des mots | joue l'action dont le texte contient tous ces mots, majuscules ou non |
| `undo` | reprend la dernière décision, même jouée par un appel d'avant (règles du retour en arrière du jeu) |
| `?mots` | liste à cet instant les actions légales qui contiennent ces mots (`?` seul : toutes), au plus 60 par genre ; remplace la liste de la fin |
| `map` | ajoute les offres et la carte, comme au départ |
| `quiet` | n'affiche pas les actions à la fin |

`undo`, `map` et `quiet` s'écrivent en minuscules.

- **Commande ambiguë** : si les mots désignent plusieurs actions, ou aucune, rien n'est joué. `play` cite les possibilités et
  abandonne les commandes suivantes ; celles d'avant restent jouées. Le texte exact d'une action passe toujours avant les textes
  qui le contiennent, et les actions du genre
  nommé par le premier mot (le début du texte, jusqu'à une espace ou un crochet : `March`, `move`, `end`) passent avant les autres.
- **Relire la ligne `>`** : elle dit ce qui a été joué. Une action recopiée mais devenue illégale peut désigner une autre carte qui
  contient les mêmes mots (Effet maximum joué avec March, par exemple) ; `undo` la reprend.
- **Fin du tour** : elle ne se joue que si la commande commence par `end`. `end[]` sans défausse, `end[March,Rage]` avec (cartes par ordre alphabétique, sans espace). `end` seul ne
  suffit que s'il n'y a qu'une façon de finir.
- **Liste courte** : celle de la fin de l'affichage regroupe les actions comme pour les ordinateurs (spec #300). Elle omet les
  coups dominés et la plupart des défausses, qui restent jouables : `?mots` les montre ; avec trop de réponses, ajouter des mots.
- **Noms** : ceux du code (glossaire). `#2` est le numéro du jeton d'ennemi ou de l'unité, pour distinguer deux semblables.
- **Code de sortie** : 0 ; 1 si une commande est refusée ; 2 pour un argument ou un fichier invalide (le fichier reste intact).

Rien de caché n'est affiché : tout vient de `PlayerView` et de `PlayerEvent`. Le fichier, lui, contient tout le journal, ordre
des pioches compris : pour jouer honnêtement, ne pas l'ouvrir.
