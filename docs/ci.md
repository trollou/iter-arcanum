# Intégration continue et dépôt

Détail de la CI et de l'automatisation du dépôt public `trollou/iter-arcanum`. Les règles que tout fil doit
connaître (branches, PR, fusion) restent dans `CLAUDE.md`, section « Git et intégration continue » ; cette page
sert aux fils qui touchent `.github/` ou qui s'étonnent d'un check.

## Ce que lance la CI

La CI (`.github/workflows/ci.yml`) lance `fmt`, `clippy` et `test` sous Linux, sous Windows à chaque fusion sur `main`, et une fois par semaine sous macOS (`macos-latest`, Apple Silicon ; spec #7 ; choix de l'image : « Machines macOS » plus bas). Sur un dépôt public,
les minutes GitHub Actions sont illimitées, Windows et macOS compris (spec 082, Q6) : plus de passage de nuit, qui
économisait le quota du dépôt privé (issues privées 48 et 305). Le filtre de chemins, retiré avec, est revenu pour la
doc seule (issue #72) : attendre la CI pour une ligne de README ne sert à rien.

- **Sur une pull request prête**, Linux seul, sauf si elle ne touche que de la doc. Le job Linux installe d'abord `libasound2-dev` et `pkg-config`, sans
  lesquels le son (cpal, ALSA) ne compile pas (spec 081) ; `scripts/verifier.sh` fait de même dans un fil.
- **Pas de Windows sur les PR** (Mathieu, 2026-12-31) : il prend 13 min contre 7 sous Linux, surtout pour assembler
  les quelque 200 exécutables de tests, et du 24 novembre au 31 décembre il n'a échoué seul que 5 fois sur environ 500, jamais pour
  un bug du jeu. Une erreur propre à Windows se voit un quart d'heure après la fusion : le fil qui a fusionné la corrige.
  Une PR qui touche du code propre à Windows se vérifie à la main avant la fusion, comme pour macOS ci-dessous.
- **Pas de macOS sur les PR ni à chaque fusion** (Mathieu, 2026-12-27) : GitHub manque de runners macOS, et un job resté 15 min sans runner est annulé, ce qui met
  l'exécution en échec et envoie un email sans que le code soit en cause. Une PR qui touche du code propre à macOS
  (`#[cfg(target_os = "macos")]`, dossiers, langue du système, touches) ou une dépendance de l'affichage ou du son se
  vérifie à la main avant la fusion : onglet Actions, « CI », « Run workflow », choisir la branche. Le job macOS
  n'installe rien (CoreAudio est fourni).
- **Une PR de doc seule ne lance rien** (filtre `paths` du déclencheur `pull_request`, issue #72) : le Markdown
  (`README.md`, `CLAUDE.md`, `docs/**.md`…), `.claude/`, `LICENSE` et `NOTICE`. Restent dans la CI les fichiers lus
  par un test : `docs/reference/bac-a-sable.md` (et son SVG), `docs/verification-manuelle.md`, tout `assets/`
  (`assets/sounds/LICENSES.md`), ainsi que les fichiers non Markdown de `docs/` (images des specs, PDF égaré) et
  `docs/regles/`, que le garde-fou `depot_public.rs` inspecte. **Un test qui se met à lire un autre fichier de doc :
  l'ajouter aux exceptions de `ci.yml`.** Aucun check n'est exigé par la protection de `main` (le jeu de règles ne
  fait qu'interdire suppression et push forcé) : une PR filtrée reste fusionnable. CodeQL a son propre filtre
  (voir plus bas). Avant le push, `scripts/verifier.sh` (hook) garde le
  garde-fou du dépôt public pour toute PR.
- **Un brouillon ne lance rien** : la CI part quand la PR passe « prête » (`ready_for_review`), puis à
  chaque push tant qu'elle reste prête (l'exécution précédente est annulée). Les fils ouvrent leur PR en
  brouillon et la passent prête à la toute fin, une fois le dernier fil de la spec fini.
- **Sur `main`, à chaque fusion**, Linux et Windows ; regarder que Windows est vert. C'est aussi ce passage qui enregistre leur cache.
- **Sur `main`, chaque lundi** (4 h 17 UTC), macOS seul. C'est là que se voit une erreur propre à macOS, au pire une
  semaine après la fusion : si ce job est rouge, regarder s'il a tourné (étape en échec, à corriger) ou s'il a été annulé
  faute de runner (« The job was not acquired by Runner » : rien à corriger, le relancer).
- **À la main** (onglet Actions) et **à la release** (`release.yml`), sur les trois OS, au complet.
- **Garde-fou du dépôt public** : `cargo test` comprend `crates/arcanum-core/tests/depot_public.rs`, qui
  double `.gitignore` (`docs/regles/`, `*.pdf`) et refuse tout matériel de tiers suivi par git (`docs/regles/`, PDF, images hors de `assets/`,
  `docs/specs/images/` et `site/images/`, fichier de plus de 5 Mo ; spec 082, C4 et C5 ; spec #112, C1).
- **Une PR qui ne touche que le site** (`site/**`) lance la CI : `crates/arcanum-core/tests/site.rs` lit
  ses fichiers (liens, billets listés, poids des images ; spec #112).

## CodeQL

`.github/workflows/codeql.yml` cherche des failles dans le code Rust et dans les workflows (alertes dans l'onglet
Security, qu'un fil cloud ne peut pas lire : API refusée). Il part sur une PR prête et à chaque fusion sur `main`,
seulement si elles touchent ce qu'il analyse : `**.rs`, les `Cargo.toml`, `Cargo.lock` ou `.github/`. Ni la doc, ni les
images des specs, ni le site, ni un brouillon ne le lancent, et un nouveau push sur une PR annule l'analyse en cours
(celle de Rust prend 6 à 9 minutes). Il tourne aussi chaque lundi (17 h 37 UTC) sur `main`, car ses règles évoluent, et
à la main (onglet Actions).

## Machines macOS

GitHub manque de machines macOS : un job resté 15 min sans machine est annulé (« The job was not acquired by Runner »),
sans que le code soit en cause. L'image a donc changé au gré des annulations mesurées sur nos jobs :

| Image | Période | Jobs annulés faute de machine |
|---|---|---|
| `macos-latest` (macOS 26) | 1er et 2 décembre 2026 | 8 sur 29 (28 %) |
| `macos-15` (issue #139) | 2 au 12 décembre 2026 | 17 sur 168 (10 %) |
| `macos-15` | 22 au 31 décembre 2026 | 47 sur 120 (39 %) |

Relevé du 2026-12-31 au matin : `macos-15`, 3 demandes annulées sur 7 ; `macos-latest`, 1 sur 10 ; Intel, 0 sur 13.
D'où le retour à `macos-latest` ce jour-là. Les machines Intel (`macos-26-intel`) répondent mieux, mais ne conviennent
pas : vérification en 29 min au lieu de 10, empaquetage en échec (`empaqueter.sh` lance un outil compilé pour Apple
Silicon) et GitHub ne garantit l'architecture Intel que jusqu'à l'automne 2027. Avant de changer encore, refaire ce compte : un job annulé faute de
machine a `runner_id` à 0 et a attendu 15 min. L'image se change dans `ci.yml`, `release.yml` et `capture-macos.yml`.

## Capture macOS

`.github/workflows/capture-macos.yml` ne tourne jamais tout seul : onglet Actions, « Capture macOS », « Run workflow »,
choisir la branche et la langue (`fr-FR` ou `en-US`). Il compile le jeu en release sur `macos-latest`, règle la langue
préférée du runner, lance le jeu comme un jeu déployé (sans `cargo`, sans `--lang` ni variable de dossier), prend une
capture d'écran au bout de 20 s et publie en artefact `capture-macos-<langue>` : `ecran.png`, les logs de
`~/Library/Logs/iter-arcanum/` (langue détectée, dossiers) et la liste de `~/Library/Application Support/iter-arcanum/`.
Si le runner refuse l'enregistrement de l'écran, la capture sort noire ; les logs restent probants (spec #7, Q3).

## Page web

`.github/workflows/pages.yml` publie le dossier `site/` tel quel sur GitHub Pages,
`https://trollou.github.io/iter-arcanum/` (spec #112) : sur push sur `main` qui touche `site/**` ou `pages.yml`, et à la
main (onglet Actions, « Pages »). Deux jobs, sans construction : `upload` (`actions/upload-pages-artifact`, dossier
`site/`) puis `deploy` (`actions/deploy-pages`, droits `pages: write` et `id-token: write`, environnement
`github-pages`). Actions épinglées par empreinte.

**Réglage à faire une fois par Mathieu** : *Settings > Pages > Build and deployment > Source* = « GitHub Actions ». Un
fil cloud ne peut pas le faire (API `pages` refusée par le proxy). Tant qu'il manque, `deploy` échoue.

## Release

`.github/workflows/release.yml` construit, empaquette et publie le jeu (spec #33 ; procédure complète :
`docs/release.md`). Déclencheurs :

- **tag `v*`** : release. Brouillon pour `vX.Y.Z`, pre-release pour `vX.Y.Z-rc.N` ;
- **à la main** (onglet Actions, depuis `main`) : essai à blanc, le job `publier` ne tourne pas ;
- **PR prête qui touche l'empaquetage** (`release.yml`, `scripts/empaqueter.sh`, `scripts/essai-lancement.sh`,
  `scripts/controler-version.sh`, `packaging/**`, `crates/arcanum-ui/build.rs`, `crates/arcanum-ui/build/**`) : essai à blanc (spec #33, D11), car
  GitHub refuse `workflow_dispatch` tant que le fichier n'est pas sur `main`. Une PR ordinaire ne le lance pas.

Jobs : `controles` (version du tag, `cargo deny check` complet, bloquant ; binaire officiel de cargo-deny téléchargé et
vérifié par son empreinte, sans Docker Hub depuis la v0.5.0 ; Dependabot ne le suit pas : changer `DENY_VERSION` et
`DENY_SHA256` à la main), `verifier` (`ci.yml` appelé par
`workflow_call` ; sauté sur une PR, où `ci.yml` tourne déjà), `construire` (matrice Windows, Ubuntu 22.04, macOS :
construction, empaquetage, `dumpbin` sous Windows, essai de lancement, archive en artefact `archive-<os>`), `publier`
(tag seulement, seul job en `contents: write`). Pas de cache enregistré. Les archives d'un essai à blanc se téléchargent
depuis la page de l'exécution (pas depuis un fil cloud : proxy 403).

Signature Windows (spec #70, détail dans `docs/release.md`) : dans `construire`, l'entrée Windows contrôle la ressource
de version de l'exe, puis l'envoie à SignPath par `signpath/github-action-submit-signing-request` (épinglée par
empreinte, v3.2) et vérifie la signature. Elle lit le secret **`SIGNPATH_API_TOKEN`** et la variable
**`SIGNPATH_ORGANIZATION_ID`** du dépôt ; sans le secret (ou sur une PR), elle n'envoie rien et avertit. Politique
`release-signing` sur un tag final, `test-signing` en essai à blanc, rien sur un tag `-rc.N`. `publier` lit aussi le
secret, pour la ligne de signature en tête des notes.

## Mesures de l'ordinateur

`.github/workflows/mesures.yml` (« Mesures », issue #371) joue des séries longues de l'arène sur huit machines
(`max-parallel: 8` et une seule exécution à la fois, pour laisser des places à la CI des PR ; GitHub ne garde qu'une
exécution en attente, un troisième lancement annule la deuxième), sans secret (`contents: read`). Il lit un fichier de
séries (`scripts/series/difficile-expert.txt` par défaut : les critères A1 à A4 de la spec #303), le découpe en huit
lots de durées voisines (`arena --series … --batch i/8`), puis réunit les lots (`arena --merge`). Résultats : le tableau
dans le résumé de l'exécution et dans le journal du job « Bilan » (un fil cloud le lit là : il ne télécharge pas les
artefacts), et les artefacts `bilan` (`bilan.md`, `resultats.jsonl`, une ligne par partie) et `lot-1` à `lot-8` (les
parties finies, même si un lot est interrompu).

**Comparer deux versions** (issue #398) : l'entrée facultative « reference » (branche, tag ou SHA complet ; vide, rien ne
change) fait jouer à chaque lot les mêmes parties (séries, graines, fichiers de paramètres de la branche mesurée) avec
la version de référence, puis avec la version mesurée. Le bilan ajoute un tableau, par série et joueur : avant, après et
l'écart calculé partie par partie avec son erreur, pour la Gloire, le score, les victoires et les cités prises
(`arena --merge … --before …`). Les lots gardent aussi `avant-i.jsonl` (réunis dans `avant.jsonl`). Le temps de calcul
double, dans la même limite de 330 minutes par lot : au besoin, raccourcir le fichier de séries. La référence doit savoir
lire le fichier de séries et les paramètres de la branche mesurée ; sinon chaque lot échoue avant de jouer, avec un
message. Elle doit être sur une branche ou une
étiquette du dépôt, et dater au moins de l'issue #371 (`--series`).

**Quand le lancer** (issue #409) : les séries longues d'une spec se lancent une fois les constats de la relecture
traités, sur le code final (un défaut trouvé à la relecture obligerait à les annuler et à les relancer). Avant la
relecture, seule une petite série d'essai, pour voir tôt un critère manqué.

**Garde-fou du lundi** (spec #304) : chaque lundi à 3 h UTC, il joue `scripts/series/garde-fou.txt` (score de chaque
niveau seul, victoires de chacun contre le niveau en dessous) avec `main` et avec la dernière version publiée. Le bilan
finit par « Check » (`arena --check`) : une baisse de plus de 2,5 erreurs, ou une anomalie que la référence n'avait pas,
fait échouer l'exécution, et GitHub prévient par courriel. Le job « Préparation » ne joue rien si arcanum-core et
arcanum-players n'ont pas changé de la semaine, ou si la version publiée est trop ancienne pour lire un fichier de
séries (jusqu'à la v0.7.0). Une baisse voulue alerte jusqu'à la version suivante. Le même contrôle se lance à la main
avant de fusionner une PR qui touche l'ordinateur : ce fichier de séries, et `main` en « reference ». GitHub suspend le
déclencheur après 60 jours sans activité dans le dépôt ; un clic dans l'onglet Actions le réactive.

**Régler les poids d'Expert** (spec #304) : l'entrée « tune » (`scripts/reglage/duel.ron`) remplace les séries par un
réglage de « tune_games » parties sur chacune des huit machines (3750 : environ 80 minutes), et le bilan écrit la moyenne
des poids, à coller dans `duel` de `crates/arcanum-players/content/ai/expert.ron`, avec l'accord des huit réglages. En
local : `cargo run --release -p arcanum-players --bin tune -- --help`. Les graines à partir d'un milliard sont réservées
au réglage : un fichier de séries n'a pas le droit d'y toucher. Avant de garder des poids, comparer le jeu avant et
après sur les mêmes graines, relire quelques parties tracées (un réglage peut exploiter un défaut du moteur), puis
mesurer sur des graines jamais vues.

**Entraîner le juge** (spec #426) : l'entrée « train » (`scripts/entrainement/solitaire.ron` ou `duel.ron`) remplace les
séries par des parties dont apprend un juge ; chaque machine joue celles du plan avec ses graines, et le bilan écrit le
juge, à copier dans `crates/arcanum-players/content/ai/juge-solitaire.ron` ou `juge-duel.ron`, avec la part des écarts de
score qu'il explique à chaque manche. En local : `cargo run --release -p arcanum-players --bin train -- --help`. La seconde
génération du plan joue avec un premier juge (`scripts/entrainement/solitaire-1.ron`, `duel-1.ron`), appris de la première
seule ; pour le refaire quand les grandeurs changent, entraîner sur une copie du plan sans cette seconde génération.
Les graines à partir de mille milliards sont réservées à l'entraînement. Un nouveau juge ne remplace l'ancien que
s'il marque mieux sur des graines neuves (`scripts/series/juge.txt`, `juge-duel.txt`).

**Classement des niveaux** (spec #304) : la série `scripts/series/classement.txt` ajoute au bilan les points Elo
(`arena --ranking`), à recopier dans `docs/reference/niveaux-ordinateur.md`.

En dehors du lundi, il ne part jamais tout seul :

- onglet Actions, « Mesures », « Run workflow » (choisir la branche et le fichier de séries), une fois le fichier sur
  `main` ;
- avant cela, pousser une branche `mesures/<sujet>`, qui lance la série par défaut ; la supprimer ensuite.

**Attente d'un tour** (issue #457) : le bilan donne, par série et par joueur, l'attente moyenne, le 99e centile et le
plus long tour avec sa graine et, à plusieurs,
l'ordre des sièges (les anomalies comprises) ; avec une référence, avant, après et l'écart en pourcentage, sur
les parties finies des deux côtés. Une référence d'avant l'issue #457 ne donne que le plus long tour. Ces secondes ne
valent pas un temps de jeu : plusieurs parties tournent à la fois sur chaque machine, et les machines de GitHub
diffèrent. Seul l'écart se lit, chaque lot jouant les mêmes graines avec les deux versions sur sa machine, l'une après
l'autre ; il reste un bruit fort sur une série courte : la même version jouée deux fois sur une machine à quatre cœurs
a donné +17 % de moyenne en Difficile (8 parties) et -27 % de 99e centile en Normal (16 parties). Pour un critère
d'attente serré, mesurer en local, avec `--threads 1 --search-threads 2` sur quatre cœurs (spec #303, A5).

## Contrôle qualité

Les outils de qualité (couverture `llvm-cov`, duplication `jscpd`, `cargo machete`, `cargo deny`) ne tournent pas
dans la CI ordinaire (`cargo deny check` tourne seulement dans `release.yml`, spec #33) : `scripts/qualite.sh` les lance en fin de spec, la couverture en fin de jalon
(`docs/qualite/README.md`). Décision de Mathieu, 2026-11-17 (issue privée 305), prise pour le quota du dépôt privé.

## Cache

Le cache `rust-cache` n'est enregistré que par `main` (fusion ou à la main) ; les PR le lisent sans
l'enregistrer, pour ne pas saturer le quota de 10 Go du dépôt.

Les symboles de débogage sont réduits aux numéros de ligne (`CARGO_PROFILE_DEV_DEBUG: line-tables-only`,
bloc `env:` du workflow) : `target/` et le cache sont bien plus petits, les éditions de liens plus rapides.
Sans ce réglage, le disque du runner Linux ne suffisait plus (PR privée 222, « No space left on device ») ;
perdu à la création du dépôt public, il a été remis par l'issue #57.

## Branches

GitHub supprime la branche à la fusion de la PR (« Automatically delete head branches »). Pour un plan à
plusieurs PR intermédiaires, restaurer la branche depuis la PR fusionnée ou la recréer depuis `main`.

## Dependabot

Dependabot (`.github/dependabot.yml`) ouvre chaque dimanche soir des PR groupées de mise à jour des
dépendances Cargo (compatibles, egui, majeures), et le 1er du mois une PR pour les actions GitHub. Elles
suivent les mêmes règles que les autres : CI verte, fusion par Mathieu.
