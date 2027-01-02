# Brouillard animé (spec #531)

Les pièces de `../figure/fog.svg`, le brouillard d'un ennemi face cachée : volute (`puff`), silhouette (`shape`) et ombre au sol (`shadow`).
En gris clairs, comme lui : le jeu les teinte à la couleur de la pile.

Écrites par le code : `node scripts/figurines/pieces.js`. Le `viewBox` d'une pièce est sa place dans le repère de sa scène ; il doit rester
celui du `Sprite` de même nom (`crates/arcanum-ui/src/board/fog.rs`), ce que vérifie un test de `cases_animees.rs`.
