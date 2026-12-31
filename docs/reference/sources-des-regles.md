# Sources des règles

Où trouver une règle, un texte de carte ou un terme, et dans quel ordre. À lire dès qu'un fil touche une règle du jeu. Pour
savoir quelles pages ouvrir sur une notion : [`index-par-notion.md`](index-par-notion.md).

Tout le matériel de tiers (livret, walkthrough, FAQ, compendium, cartes, scans) vit dans le dépôt privé `trollou/mage-knight`,
cloné à côté de celui-ci : `../mage-knight/`, même dossier parent (dans un fil cloud, `/home/user/iter-arcanum` et
`/home/user/mage-knight`). Un contributeur qui ne l'a pas lit les renvois `MKUE p. 7, 5.a` dans son propre livret : le jeu
compile et les tests passent sans lui.

## Ordre de consultation

1. **Livret MKUE et cartes.**
2. **FAQ officielle**, quand le livret ne tranche pas ou qu'une règle semble en contredire une autre (livret, carte, spec, code).
3. **Compendium**, si la FAQ ne répond pas.

Citer la page et le paragraphe plutôt que deviner. Une règle qui reste ambiguë est une question pour Mathieu ; une
contradiction entre la FAQ ou le compendium et le livret aussi (question ouverte).

## Où lire quoi

Chemins relatifs à `../mage-knight/docs/regles/`.

| Source | Où | Comment la lire | Citation |
|---|---|---|---|
| Livret (`mkue-rulebook.pdf`) | `livret/` (`p01.md` à `p24.md`) | **La transcription, pas le PDF** : partir de `livret/README.md` (sommaire), n'ouvrir que les pages utiles ; le PDF seulement pour une illustration | `MKUE p. 7, 5.a` |
| *Game Walkthrough* (première édition) | `walkthrough/` (`p01.md` à `p20.md`, sommaire `README.md`) | Les règles dans l'ordre où on les rencontre en jouant la Première reconnaissance ; sert au tutoriel guidé (Epic #97). Pour une règle, le livret fait foi | `Walkthrough p. 8, Rampaging Enemies` |
| FAQ officielle (v1.0, 2014, traduction française non officielle) | `faq/` (`p1.md` à `p3.md`) | | `FAQ p2, Cartes` |
| *Compendium of Q&A* de BGG (2026, non officiel, 173 pages) | `faq/compendium/` | **Par son index**, jamais en entier : tableau « Compendium » de `index-par-notion.md`, ou `faq/compendium/index.md` pour une carte | `Compendium, Combat S34` |
| Cartes, jetons, cartes de site | `cartes/` (sommaire `README.md`), un fichier par famille | **Au lieu d'ouvrir les scans** (`scans/`), réservés aux illustrations. Quand une carte a un errata *Lost Legion*, c'est cette version qui fait foi | nom de la carte |

**Doute sur le texte d'une carte**, après sa version *Lost Legion* : sa page du wiki
`https://unofficialmageknighttheboardgame.fandom.com/wiki/<Nom_de_la_carte>`, lue depuis un fil cloud par l'API
(`docs/pieges-techniques.md`), avant d'en faire une question.

## Vocabulaire

- `docs/glossaire.md` donne chaque terme (livret EN ↔ français ↔ code). Ne pas inventer de synonyme.
- Terme absent ou douteux : les termes de la FAQ française font foi (ex. Vif, Toxique, Paralysant). Signaler à Mathieu un
  écart entre glossaire et FAQ.
- Pour vérifier la traduction d'un terme de carte : photos de cartes françaises dans `scans/fr/` (mode d'emploi et limites
  dans `scans/README.md`).

## Écarts volontaires

[`variantes-maison.md`](variantes-maison.md) liste les écarts au livret décidés par Mathieu : à vérifier avant de
« corriger » un comportement contraire au livret.
