# Sites animés (spec #531)

Les sites du plateau quand ils bougent : un fond, l'image de `../site/` sans ses parties mobiles, et une image par pièce. Le jeu place,
tourne, déforme et efface les pièces selon l'heure.

Écrites par le code : `node scripts/figurines/pieces.js`. Le `viewBox` d'une pièce est sa place dans le repère de sa scène ; il doit rester
celui du `Sprite` de même nom (`crates/arcanum-ui/src/board/site_scenes.rs`, et `scene.rs` pour `common/`), ce que vérifie un test de `cases_animees.rs`.

| Dossier | Contenu |
|---|---|
| `<site>/fond.svg` | le site sans ce qui bouge ; aussi l'image de l'antre et du Sombre Terrier conquis, sans yeux |
| `<site>/devant.svg` | ce qui passe devant les pièces : pans de mur du monastère incendié, plantes de la clairière |
| `<site>/…` | les pièces du site : spirale, cloche, yeux, corbeau, flammes, gemme |
| `mine/glint.svg` | l'éclat des quatre mines, dont le fond est l'image entière |
| `flag/<couleur>.svg` | la toile des drapeaux de la forteresse, des cités et de la Mégapole, découpée en huit bandes par le jeu |
| `hero-flag/` | la hampe et la toile du drapeau de chaque héros (`../flag/`) |
| `common/` | formes blanches teintées par le jeu : disque, halo, anneau, lèvre de sable ou d'eau |

Un site dont les pièces manquent garde son image entière.
