# Créatures des cases vides (spec #531)

Petites bêtes qui sortent par moments sur une case sans rien. Dessins originaux, au trait des figurines (`../figure/README.md`).

Écrites par le code : `node scripts/figurines/pieces.js`. Le `viewBox` d'une pièce est sa place dans le repère de sa scène ; il doit rester
celui du `Sprite` de même nom (`crates/arcanum-ui/src/board/critters.rs`), ce que vérifie un test de `cases_animees.rs`.

| Dossier | Terrain |
|---|---|
| `bird/` | forêt |
| `scorpion/` | désert |
| `swamp-eye/` | marais |
| `butterfly/` | plaine ; le blanc et le bleu sont teintés par le jeu |
| `rabbit/` | collines |
| `eagle/` | montagne |
| `fish/` | lac |
| `tumbleweed/` | terres désolées |

Sans ses pièces, une créature n'est pas dessinée.
