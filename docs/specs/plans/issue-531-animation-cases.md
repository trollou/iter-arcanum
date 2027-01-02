# Plan de développement — spec #531 Cases animées et dessins refaits

- Statut : découpage de la spec validée (Mathieu, 2027-01-02).
- Spec : [`issue-531-animation-cases.md`](../issue-531-animation-cases.md). Branche : `feature/531-animation-cases`.
- Méthode : celle de `CLAUDE.md` (tests rouges, code minimal, refactor ; `scripts/verifier.sh` vert avant chaque push).

## Découpage en PR et en fils

Une seule PR (532), trois fils successifs sur la même branche, un par étape. La PR reste en brouillon jusqu'au dernier, suivi d'une
relecture par un fil neuf.

## Étapes

| # | Étape | Cas | Fichiers | État |
|---|---|---|---|---|
| 1 | Dessins refaits et générateurs | C5 (l'image), C17 (son compte) | `assets/images/`, `scripts/figurines/`, `board/images.rs`, `board/overlays.rs` | faite |
| 2 | Jonctions, rives, trait léger | C19 à C25, L7 à L9, A2 | `arcanum-ui`, `assets/images/shore/`, `scripts/figurines/` | à faire |
| 3 | Scènes, créatures, brouillard | C1 à C18, L1 à L6, A1 | `arcanum-ui`, `assets/images/site-anime/`, `critter/` | à faire |

## Notes de fils et mesures intermédiaires

### Fil 1 : dessins et générateurs (étape 1)

Fait : les dessins de la section « Dessins refaits » de la spec et `site/monastery_burned.svg`, affiché dès que le Bouclier est posé
(`MONASTERY_BURNED_IMAGE`). Les tracés sont ceux de la maquette, comparés par script, sauf :

- `hills_clear` garde exactement les buttes de `hills` qui restent ; dans la maquette, leur hauteur changeait d'une variante à l'autre ;
- la gemme du portail fermé (`portal_closed`, spec #439, absent de la maquette) est sertie comme celle du portail ouvert ;
- les images entières montrent les pièces au repos : cloche droite, yeux ouverts, corbeau perché, quelques bouffées de fumée, braises.

Générateurs : `sols.js` (sols et buttes des collines), `batiments.js` (village, monastères, Sombre Terrier, ruines), `sites.py` (les autres
sites, dont la tour de mage et le portail), `relief.py` (forêt et montagne).

**Ce que les fils 2 et 3 doivent savoir**

- La maquette est **déjà fusionnée** dans la branche, puis `build.js`, `page.html` et `jonctions.js` y ont été retirés : une nouvelle fusion
  ne les ramènerait pas. Les lire sur sa branche :
  `git show origin/maquette/531-animation-cases:scripts/figurines/maquette-cases/jonctions.js` (fil 2 : `fondu`, rives) et `…/page.html`
  (fil 3 : `site`, `bete`, `brume`). Pour l'ouvrir, un `git worktree` de cette branche : `build.js` lit les anciens SVG.
- Fil 2 : les sols ont encore le trait de 27 % et la tranche au bord de la mer interdite. Le bord de la mer des tuiles reste net, la mer
  interdite étant plus sombre.
- Fil 3 : dans `batiments.js`, chaque dessin est une fonction de ses pièces (`PIECES`). L'appeler avec des pièces vides (`{a: '', b: ''}`)
  donne le `fond.svg` ; les tracés de `PIECES` donnent les images des pièces. Les sites de `sites.py` ne sont pas découpés ainsi : `build.js`
  de la maquette dit quels éléments y retirer. Compléter `burned_monastery_lies_in_ruins` avec les braises.
- Compte de `every_board_image_exists` : 149 (147 au moment de la spec, plus le portail fermé et le monastère incendié).

Rouge vu : 2 failed (`burned_monastery_lies_in_ruins`, `every_board_image_exists`).
