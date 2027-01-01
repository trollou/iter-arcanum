# CLAUDE.md

Jeu PC **Iter Arcanum**, inspiré du jeu de plateau **Mage Knight** (édition Ultimate, MKUE), en client lourd : **Rust**
(édition 2024, stable), UI **egui** via **eframe**. **Windows, Linux et macOS à égalité** : le jeu compile, passe les tests et
tourne sur les trois.

Ce fichier ne donne que les grandes directives. Le détail est dans les documents cités : lire celui de la tâche avant de
commencer. Une consigne nouvelle va dans le document de son sujet ; ici, au plus une phrase et un renvoi.

## Où lire quoi

| Pour | Lire |
|---|---|
| Rédiger ou implémenter une spec, vérifier, déboguer | `docs/methode.md` |
| Planifier, ouvrir, classer, traiter ou fermer une issue | `docs/issues.md`, au début d'un fil d'issue ou de spec |
| Trouver une règle, un texte de carte, un terme | `docs/reference/sources-des-regles.md`, puis `docs/reference/index-par-notion.md` |
| Nommer un terme du jeu | `docs/glossaire.md` |
| Concevoir, vérifier ou relire un écran | `docs/ergonomie.md` |
| S'orienter dans le code, ajouter une action, un événement ou un élément d'écran | `docs/architecture.md` |
| Comprendre un choix d'architecture | `docs/decisions/` (ADR) |
| Proposer une nouvelle idée technique | `docs/decisions/pistes-ecartees.md` d'abord |
| Trouver une case du bac à sable (coordonnées, terrain, site) | `docs/reference/bac-a-sable.md`, au lieu de recalculer depuis `tiles.ron` |
| Vérifier l'UI à l'œil sans écran | `docs/verification-manuelle.md` |
| Jouer ou reprendre une partie sans écran | `docs/jouer-en-ligne-de-commande.md` ; parties gagnées à comparer aux ordinateurs : `docs/reference/parties/` |
| Comprendre un outil qui se comporte bizarrement | `docs/pieges-techniques.md` |
| Toucher à la CI, publier une version | `docs/ci.md`, `docs/release.md` |
| Mesurer la qualité du code | `docs/qualite/README.md` |

Les règles propres à chaque crate (`.claude/rules/`) se chargent seules.

**Tenir à jour**, dans la même PR : `docs/architecture.md` quand le code qu'elle décrit change, la colonne Spec
d'`index-par-notion.md` quand une spec est rédigée ou implémentée, `docs/ci.md` quand `.github/` change.

## Règles du jeu

- Matériel de référence dans le dépôt privé voisin, `../mage-knight/docs/regles/`. Lire les transcriptions, pas les PDF ni les
  scans.
- Ordre : livret MKUE et cartes (version *Lost Legion* s'il y a un errata), puis FAQ officielle, puis compendium par son index.
- **Citer la page et le paragraphe** (`MKUE p. 7, 5.a`) plutôt que deviner. Si la règle reste ambiguë, demander à Mathieu.
- Termes du glossaire, sans synonyme inventé. Écarts volontaires au livret : `docs/reference/variantes-maison.md`, à vérifier
  avant de « corriger » un comportement.

## Méthode de travail

Itérative, spec d'abord, TDD (détail : `docs/methode.md`) :

1. **Spec** dans `docs/specs/`, **validée par Mathieu** avant toute suite.
2. **Tests rouges**, qui échouent sur une assertion, commités avant le code.
3. **Code minimal**, puis 4. **refactor** au vert.
5. **Vérifier** avec `scripts/verifier.sh`, puis éprouver chaque condition nouvelle en la retirant.
6. **Relecture** par un relecteur qui n'a pas écrit le code (skill `relecture`), avant la fusion de toute PR qui change du code.
7. **Bilan** de fin de spec ; une issue par point réel, confirmé avec Mathieu.

- Jamais de code de production sans test qui l'exige. Jamais modifier un test pour le faire passer sans le signaler et le
  justifier.
- Rien qui ne soit pas dans la spec : un besoin nouveau se signale, et la spec est mise à jour d'abord.
- Petites étapes, une spec à la fois. Proposer un plan avant une tâche de plus de quelques fichiers.
- Rédaction et implémentation d'une spec dans deux fils distincts ; une grosse spec s'implémente en deux fils successifs.
- Le code écrit pendant la rédaction (maquette, essai, mesure) va sur une branche `maquette/…`, reprise ensuite par une fusion,
  jamais en copiant ses fichiers.
- Un débogage qui tâtonne se confie à un sous-agent ; chaque PR porte la ligne `Sous-agent de débogage : …`.
- Toute nouvelle dépendance externe est proposée et justifiée avant d'être ajoutée ; sa licence passe
  `cargo deny check licenses`.
- Issues dans l'ordre du milestone en cours (Rank), celles d'un bilan d'abord ; une par fil. Une issue `réservé` n'est pas
  traitée par Claude.
- Un point qui reste ouvert au-delà du fil devient une issue, pas une note dans le Markdown.

## Architecture

Workspace Cargo qui sépare strictement règles et affichage. Crates : `docs/architecture.md`.

- `arcanum-ui` → `arcanum-persistance`, `arcanum-i18n`, `arcanum-audio`, `arcanum-players` → `arcanum-core`, jamais l'inverse.
  `arcanum-core` est pur (ni UI, ni I/O) et ne dépend de rien du projet ; rien ne dépend de l'outil `arcanum-cli`.
- **Event sourcing léger** : l'état ne change que par des événements historisés, produits à partir d'actions validées (ADR 0001).
- **Joueurs enfichables** : humain ou automatique, tous passent par le trait `Player` (vue filtrée + actions légales → choix ;
  ADR 0002).
- **i18n** : aucun texte affiché hors de `assets/i18n/*.json` (ADR 0003).
- **Portabilité** : `PathBuf` partout, pas de séparateur en dur, code propre à un OS derrière `#[cfg]` (ADR 0004).
- **Contenu du jeu** dans les fichiers RON de `crates/arcanum-core/content/` ; identifiants, mécaniques et scénarios en Rust
  (ADR 0005).
- **Son** : `arcanum-audio` écoute la partie et ne la change jamais (ADR 0010).
- Erreurs typées (`thiserror` dans les bibliothèques). Pas de `unwrap()`/`expect()` hors tests, sauf invariant justifié en
  commentaire.
- Toute nouvelle décision d'architecture fait l'objet d'un ADR, validé par Mathieu.

## Tests

- Tests unitaires à côté du code, scénarios de règles et parcours (`parcours_*.rs`) dans `crates/arcanum-core/tests/`. Pas de
  tests d'interaction egui ni de captures de référence (ADR 0006).
- Un test = un comportement de la spec, nommé pour le décrire (`move_into_forest_costs_three_points_by_day`), pas une mise en
  page.
- Chaque règle implémentée a au moins un test qui cite la page du livret en commentaire (`// MKUE p. 12`).
- Le hasard passe par un générateur à graine injectable : les tests sont déterministes.

## Conventions

- Identifiants du code en **anglais** ; specs, docs, commentaires, commits et échanges en **français**. Commentaires courts, sur
  le *pourquoi*.
- `rustfmt` par défaut ; aucun warning `clippy` toléré.
- Fins de ligne en LF. `target/` n'est jamais versionné.

## Commandes

```
cargo run -p arcanum-ui                   # lancer le jeu
cargo test -q -p <crate> <nom>            # un test précis
scripts/verifier.sh                       # fmt, clippy et test, sortie courte
scripts/verifier.sh --rouge -p <crate>    # lister et compter les tests rouges
```

## Git et intégration continue

- Dépôt **public** : **jamais de matériel de tiers ici** (page du livret, scan, long extrait de la FAQ ou du compendium), on y
  renvoie. Une fuite poussée resterait dans l'historique.
- Un renvoi « issue privée N » ou « PR privée N » désigne l'ancien dépôt `trollou/mage-knight` (titres :
  `docs/issues-privees.md`).
- Jamais de commit direct sur `main`, ni de `push --force` ou de réécriture de son historique. Une branche par spec ou par
  tâche, puis une PR.
- Branche nommée avant le premier commit, jamais le nom automatique `claude/…` : `feature/<n° issue>-<sujet>` (spec),
  `fix/<n° issue>-<sujet>` (issue), `docs/<sujet>` ou `chore/<sujet>`, en minuscules sans accents.
- PR ouverte **en brouillon** une fois `scripts/verifier.sh` vert, passée « prête » à la toute fin : un brouillon ne lance pas
  la CI. Dès sa création : titre **en anglais** tourné pour le joueur, `Closes #N` pour chaque issue réglée, un label
  `changement`, `correction` ou `outillage`.
- **Seul Mathieu fusionne**, CI verte, sauf la PR d'une issue sans question ouverte, que le fil fusionne lui-même
  (`docs/issues.md`). Après la fusion, vérifier que l'issue est fermée et supprimer les branches inutiles.
- Commits en français, à l'impératif, première ligne courte qui cite la spec ou l'issue. Un commit = une étape cohérente d'une
  seule spec. Les commits locaux peuvent être rouges ; on ne pousse que du vert.

## Hooks

Un hook git lance `scripts/verifier.sh` avant chaque push : corriger, ne pas contourner (pas de `--no-verify`). Dans un clone
neuf ou un fil cloud, lancer soi-même `cargo fmt --all` avant un commit et `scripts/verifier.sh` (délai de 10 minutes) avant
`git push` (`docs/methode.md`, Hooks).

## Assets et droits

- Aucun visuel ni texte officiel de Mage Knight dans le jeu. Les visuels sont créés par nous (SVG, illustrations générées :
  ADR 0009) : ils peuvent évoquer l'ambiance et les couleurs du jeu de base, mais rien n'est décalqué ni repris des scans ou du
  livret, qui ne servent que de référence de règles.
- Code sous GPL-3.0-or-later, visuels et libellés d'`assets/` sous CC BY-SA 4.0 ; ce qui vient du jeu d'origine n'est couvert
  par aucune licence du projet (`NOTICE`).
- Chaque son garde la licence de son auteur (CC0, CC BY, CC BY-SA ; jamais NC), avec sa ligne dans
  `assets/sounds/LICENSES.md`.

## Périmètre

Le **jeu de base** de Mage Knight, sans les extensions : ses héros, cartes, tuiles, ennemis, scénarios et variantes. De 1 à
4 joueurs, humains ou ordinateurs, sur un même écran ; pas de jeu en réseau. Le livret MKUE et les cartes couvrent aussi les
extensions : ce qui vient d'elles est hors périmètre.
