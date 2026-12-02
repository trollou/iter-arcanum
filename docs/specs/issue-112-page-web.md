# #112 — Page web de présentation du jeu

- Statut : validée (Mathieu, 2026-12-02 : Q1, Q2, Q3, Q5, Q6 comme proposé ; Q4 deux captures ; Q7 un dragon, un mage, cité blanche)
- Issue : #112 (milestone v0.2.0)
- Dépend de : spec #33 (release : archives, notes, `docs/release.md`), spec 082 (dépôt public, garde-fou `depot_public.rs`),
  issue #81 (notes de version en anglais)
- Livret : aucun (spec technique, hors du jeu)
- Crates touchées : aucune pour le jeu ; un test dans `crates/arcanum-core/tests/` (garde-fou et page) ; `site/`, `.github/`,
  `README.md`, `docs/`

## Objectif

Une page web publique en anglais, `https://trollou.github.io/iter-arcanum/`, présente le jeu à qui ne le connaît pas :
ce qu'il est, à quoi il ressemble, comment le télécharger, et ce qu'il n'est pas (un jeu officiel). Une section blog
reçoit un billet par release, proposé par Claude et validé par Mathieu. Tout est publié par GitHub Pages depuis ce dépôt,
sans serveur ni service payant.

## Règles

Aucune règle du jeu. Contraintes reprises de l'issue #112 et de `CLAUDE.md` (Assets et droits) :

- **Nos images seulement** : captures du jeu, illustrations générées (`assets/images/hero-art/`, `card-art/`…), icônes SVG
  de `assets/images/`. Aucun logo, illustration ni texte officiel de Mage Knight ; le nom n'apparaît que dans « inspired by »,
  comme dans le README.
- **Rien de `../mage-knight/docs/regles/`** : la page ne cite ni ne résume le livret.
- **Anglais d'abord** (langue par défaut du projet, Mathieu, 2026-11-26).
- **Licences** : la page reprend la ligne « License » du README (code GPL v3, images et textes CC BY-SA 4.0) et renvoie à
  `NOTICE`. Les textes et images de `site/` sont sous CC BY-SA 4.0 comme `assets/` (à écrire dans `assets/LICENSE`, ou un
  `site/LICENSE` qui le dit ; voir Q6).

## Modèle

Vocabulaire de la spec (hors glossaire, qui ne porte que les termes du jeu) :

- **site** : le dossier `site/` du dépôt, publié tel quel ;
- **page d'accueil** : `site/index.html` ;
- **billet** : une page du blog, `site/blog/<version>.html` (ex. `site/blog/v0.2.0.html`), un par release ;
- **déploiement** : le workflow `.github/workflows/pages.yml` qui publie `site/` sur GitHub Pages.

### Vue d'ensemble

```
site/                         publié tel quel (pas de génération)
├── index.html                accueil : accroche, captures, téléchargement, avertissement, derniers billets
├── style.css                 une feuille, sans framework
├── blog/
│   ├── index.html            liste des billets, du plus récent au plus ancien
│   └── v0.2.0.html           un billet par release
├── feed.xml                  flux Atom du blog (Q3)
├── images/                   captures du jeu (JPEG ou WebP, ≤ 300 Ko chacune) et image de partage
└── favicon.svg               reprise de l'icône du jeu

PR fusionnée sur main qui touche site/ ──► pages.yml ──► https://trollou.github.io/iter-arcanum/
```

- **Emplacement : `site/` à la racine, déployé par un workflow Actions** (Q1). Pas `docs/` : GitHub Pages publierait
  alors nos documents internes en français (specs, ADR) avec la page. Pas de branche `gh-pages` : la page et le code
  vivraient dans deux historiques, et une PR ne montrerait pas les deux.
- **HTML et CSS écrits à la main, sans générateur ni JavaScript** (Q2) : aucune dépendance, la page s'ouvre telle quelle
  dans un navigateur pour la relire, et le workflow ne fait que la copier. Le prix : la liste des billets (accueil, blog,
  flux) est tenue à la main, trois lignes par release, et un test vérifie qu'elle est complète (C6).
- **Liens relatifs partout** (`images/…`, `blog/v0.2.0.html`) : la page marche à `trollou.github.io/iter-arcanum/`
  comme plus tard à la racine d'un domaine personnalisé, sans refonte (hors périmètre de l'issue). Seuls les liens
  vers GitHub (dépôt, releases) sont absolus.

## Contenu

### Page d'accueil

Dans l'ordre :

1. **Bandeau** : nom du jeu, accroche d'une ligne, sur une illustration générée pour le site (voir « Illustration du
   bandeau »).
   Accroche proposée : « A solo deck-building adventure on a hex map, for Windows, Linux and macOS. »
2. **Bouton de téléchargement** vers `https://github.com/trollou/iter-arcanum/releases/latest` (lien stable : GitHub
   redirige vers la dernière release, la page ne porte aucun numéro de version). Sous le bouton, une ligne : quelle archive
   prendre selon le système, comme le tableau « Download » du README. Pas de lien direct vers chaque archive : leurs noms
   portent la version (`iter-arcanum-X.Y.Z-windows-x86_64.zip`), le lien changerait à chaque release.
3. **Avertissement** « Early version: rules knowledge required », repris du README.
4. **Ce qu'on fait dans le jeu** : 4 à 6 puces tirées de « What you can do today » du README.
5. **Captures** : deux captures en anglais, le plateau et un combat (Q4), chacune avec une légende d'une ligne.
6. **Derniers billets** : les trois plus récents (titre, date, une phrase), et un lien vers le blog.
7. **Pied de page** : avertissement de non-affiliation repris du README (« Unofficial, free and non-commercial fan
   project… inspired by the Mage Knight board game… »), lien vers `NOTICE`, licences, liens vers le dépôt, les releases
   (notes de version) et les issues.

Référencement : `<title>`, `<meta name="description">`, balises Open Graph (`og:title`, `og:description`, `og:image` =
une capture) pour un aperçu propre quand le lien est partagé, `lang="en"`. Lisible sur téléphone (une colonne sous
700 px de large), thème sombre proche du jeu.

### Blog

- **Un billet par release** finale (`vX.Y.Z`, pas les `-rc.N`), publié **après** la release, dans une PR à part : titre
  « Iter Arcanum X.Y.Z », date, trois à six nouveautés importantes pour le joueur (pas la liste des PR), une capture si la
  version change ce qu'on voit, et un lien vers la release (`releases/tag/vX.Y.Z`).
- **Rédaction** : le fil de livraison de la version (issue « Livrer la vX.Y.Z », ex. #73) propose le billet à partir des
  notes de version et des specs fusionnées ; Mathieu le relit dans la PR, qui ne se fusionne qu'avec son accord. Étape
  ajoutée à `docs/release.md`.
- **Premier billet** : celui de la v0.2.0, écrit par #73. Le site ouvre avec un billet « v0.1.0 », rédigé par le fil
  d'implémentation, pour que la section ne soit pas vide (Q5).
- **Flux Atom** `feed.xml`, une entrée par billet, pour qui veut suivre les versions (Q3).

## Déploiement

- **`.github/workflows/pages.yml`** : sur push sur `main` qui touche `site/**` ou `pages.yml`, et à la main
  (`workflow_dispatch`). Deux jobs, selon le modèle de GitHub : `actions/upload-pages-artifact` (dossier `site/`), puis
  `actions/deploy-pages` (droits `pages: write` et `id-token: write`, environnement `github-pages`). Actions épinglées par
  empreinte, comme `release.yml`. Aucune étape de construction.
- **Réglage à faire une fois par Mathieu** : *Settings > Pages > Build and deployment > Source* = « GitHub Actions ».
  Un fil cloud ne peut pas le faire (API `pages` refusée par le proxy, vu le 2026-12-02). Écrit dans `docs/ci.md`.
- **CI** : `site/**` n'est pas du Markdown, donc une PR qui ne touche que le site lance la CI des trois OS, ce qui est voulu
  puisque deux tests lisent le site (C1, C5 à C7). `docs/ci.md` le dit, avec le nouveau workflow.
- **README** : un lien vers la page en tête (« Website: … »).

## Comportements attendus

Le site n'a pas de code : les tests vérifient ses fichiers (dans `crates/arcanum-core/tests/`, à côté de `depot_public.rs`,
sans dépendance nouvelle : lecture de texte et recherche de motifs). Le rendu se vérifie à l'œil.

- **C1** — Garde-fou : les images de `site/images/` sont acceptées, au même titre que `assets/` et `docs/specs/images/`
  (`site_images_are_allowed`). Le reste de `depot_public.rs` s'applique au site (aucun PDF, rien de plus de 5 Mo).
- **C2** — Chaque capture de `site/images/` fait au plus 300 Ko (400 Ko pour l'illustration du bandeau) (`site_images_stay_small`) : chaque remplacement reste
  dans l'historique public pour toujours.
- **C3** — La page d'accueil a un lien vers `https://github.com/trollou/iter-arcanum/releases/latest` et aucun lien
  vers une archive versionnée (`download_points_to_latest_release`).
- **C4** — La page d'accueil porte la phrase de non-affiliation et un lien vers `NOTICE` (`home_states_unofficial_status`).
- **C5** — Tout lien relatif et toute image d'une page de `site/` pointent vers un fichier existant de `site/`
  (`site_relative_links_resolve`).
- **C6** — Chaque billet de `site/blog/` (hors `index.html`) est listé dans `blog/index.html` et dans `feed.xml`
  (`every_post_is_listed`).
- **C7** — Aucun fichier de `site/` ne mentionne `docs/regles` ni ne pointe vers `trollou/mage-knight`
  (`site_cites_no_private_material`).
- **C8** — Vérification à l'œil : page d'accueil et un billet ouverts dans Chromium (Playwright, déjà dans le conteneur),
  à 1280 px et à 390 px de large ; captures jointes à la PR. Après fusion et réglage de Mathieu, la page en ligne répond.

## Cas limites et refus

- **L1** — Pas encore de release finale depuis le site : le bouton marche quand même (v0.1.0 existe déjà).
- **L2** — Release corrective `X.Y.Z+1` : pas de billet obligatoire ; le fil de livraison en propose un court seulement
  si le correctif change ce que voit le joueur.
- **L3** — Captures périmées : on ne les refait pas à chaque release, seulement quand l'aspect du jeu change nettement
  (ex. refonte du plateau, ADR 0009) ; le fil de livraison le signale à Mathieu.

## Captures

Prises par le fil d'implémentation avec `scripts/verif-manuelle.sh` en anglais (`ARCANUM_VERIF_LANGUE=en`), 1280 × 800,
recadrées et converties en JPEG ou WebP sous 300 Ko (C2). Deux captures seulement (Mathieu, 2026-12-02, Q4) :

| Capture | Ce qu'elle montre | Départ |
|---|---|---|
| `map.jpg` | le plateau en cours de partie : un héros de niveau élevé, avec des unités, proche d'une cité | nouvelle partie préparée `vitrine-plateau` |
| `combat.jpg` | l'écran de combat contre deux monstres, icônes de capacités | partie préparée `combat-deux-ennemis`, les deux défiés, phase de parade (plus parlante que la phase à distance, vide) |

`vitrine-plateau` est ajoutée par le fil d'implémentation (`crates/arcanum-persistance/tests/parties_preparees.rs` et
`docs/verification-manuelle.md`), en état posé : plusieurs tuiles révélées, héros de niveau 7 ou plus (compétences
acquises, cristaux), trois unités recrutées, figurine voisine d'une cité encore à conquérir. Niveau, unités et cité
exacts choisis au codage, d'après le contenu (`content/*.ron`) : seul le rendu compte.

## Illustration du bandeau

Idée de Mathieu (2026-12-02) : **les quatre héros face à une armée de quelques monstres épiques, une cité en arrière-plan.**

- **Générée avec Gemini** selon l'ADR 0009 (aucun nom du jeu dans le prompt, rien de repris d'une image officielle, clé
  `GEMINI_API_KEY` avec parcimonie) par `scripts/illustrations.py`, avec un modèle de bonne qualité :
  **`gemini-3-pro-image`** (≈ 0,13 $ l'image), au lieu de `gemini-3.1-flash-lite-image` des cartes.
- **Héros reconnaissables** : les quatre portraits `assets/images/hero-art/*.png` passés en images de référence, comme pour
  les cartes de héros (spec #9).
- **Monstres décrits en mots génériques**, d'après nos ennemis (`enemies.ron`) : un seul dragon, de feu (`FireDragon`),
  un mage de feu (`FireMages`), un minotaure (`Minotaur`), une gorgone (`Medusa`) et des golems (`Golems`) ; jamais par le
  nom ni l'apparence d'une figurine ou d'une carte officielle (Q7).
- **Format** : paysage large (16:9 ou 21:9), en 2K, réduit pour le site à 1920 px de large et ≤ 400 Ko en JPEG ou WebP
  (`site/images/banner.jpg`, C2 avec cette limite). Elle sert aussi d'image de partage (`og:image`).
- **Choix** : trois candidats par essai, deux essais au plus (≈ 0,80 $) ; planche montrée à Mathieu, qui choisit. Prompt et
  réglages gardés dans `scripts/illustrations/` comme pour les autres illustrations ; le PNG d'origine est versionné dans
  `assets/images/website/` (licence CC BY-SA comme `assets/`), la version réduite dans `site/images/`.
- **Écarts du codage** (signalés dans la PR) : `assets/images/site/` porte déjà les sites du plateau (spec 075), d'où
  `assets/images/website/` ; le rendu 2K (3168 px, 5,9 Mo) dépasse les 5 Mo du garde-fou, d'où un original ramené à
  2560 px (4 Mo). Candidat 2 retenu par Mathieu (2026-12-02), sur trois d'un seul essai.

## Libellés (i18n)

Aucun : le site n'est pas le jeu, ses textes sont dans ses pages HTML, en anglais.

## Interface

Aucune dans le jeu. La page est décrite dans « Contenu », vérifiée à l'œil (C8).

### Raccourcis clavier

Aucun.

## Hors périmètre

- itch.io (Mathieu, 2026-11-27 : quand le jeu sera plus mûr).
- Domaine personnalisé : un second temps ; les liens relatifs le permettent sans refonte.
- Traduction française du site.
- GIF ou vidéo de partie (poids, et pas d'outil de capture vidéo sous Xvfb aujourd'hui) : des captures fixes suffisent.
- Mesure d'audience, commentaires, formulaire : rien qui collecte une donnée ou appelle un service tiers.
- Pages au-delà de l'accueil et du blog.

## Décisions (Mathieu, 2026-12-02)

Toutes tranchées ; les propositions ci-dessous sont retenues sauf mention contraire.

- **Q1 — Emplacement et publication.** Proposé : `site/` à la racine, publié par un workflow Actions (`pages.yml`).
  Autres options : `docs/` publié par GitHub (publierait nos documents internes), ou une branche `gh-pages` (historique à
  part, PR moins lisibles).
- **Q2 — HTML à la main ou générateur.** Proposé : HTML et CSS à la main, sans JavaScript, la liste des billets tenue à
  la main et vérifiée par C6. Autre option : **Jekyll** via `actions/jekyll-build-pages` (outil de GitHub, aucune
  dépendance Cargo) : billets en Markdown, liste et flux générés, mais un rendu qu'on ne voit qu'après construction et un
  langage de gabarits de plus. Avec un billet par version, la main suffit ; Jekyll se reprendra si le blog grossit.
- **Q3 — Flux Atom.** Proposé : oui, `feed.xml` écrit à la main (une entrée par billet, vérifiée par C6). Sinon, pas de
  flux : on suit les versions par les releases GitHub (« Watch > Releases »).
- **Q4 — Captures.** Tranché (Mathieu, 2026-12-02) : le plateau (héros de niveau élevé, unités, cité proche) et un combat à deux monstres.
- **Q5 — Premier billet.** L'issue place le blog dans « Contenu attendu » mais aussi dans « Hors périmètre » (« Site
  multipage, blog ») : je lis le second comme antérieur à l'ajout de la section blog, donc le blog est dans le périmètre.
  Proposé : le site ouvre avec un billet « v0.1.0 » (première version publique), puis #73 écrit celui de la v0.2.0.
  Autre option : pas de billet avant la v0.2.0, la section blog dit « First post with version 0.2.0 ».
- **Q6 — Licence des textes du site.** Proposé : CC BY-SA 4.0 comme `assets/`, dit dans le pied de page et dans `NOTICE`
  (une ligne « `site/` : same licence as `assets/` »), sans nouveau fichier de licence.
- **Q7 — Monstres de l'illustration.** Mathieu (2026-12-02) : un seul dragon, et un des mages du jeu. Proposé : dragon
  de feu, mage de feu, minotaure, gorgone et golems, décrits en mots génériques. Cité blanche (Mathieu, 2026-12-02) : une cité aux murs blancs, décrite en mots génériques.
