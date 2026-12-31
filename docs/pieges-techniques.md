# Pièges techniques

Pièges rencontrés pendant les specs et absents du reste de la doc. À lire quand un outil se comporte bizarrement, avant
de chercher la cause. Une ligne par piège ; ajouter le sien dans la PR qui le découvre.

## Fil cloud (conteneur Linux sans écran)

- **Hooks de `.claude/settings.json`** : un fil cloud d'un projet claude.ai n'en lance aucun, même avec un seul dépôt
  (doc Claude Code, « What threads pick up from your repositories »). La vérification avant push passe donc par le hook
  git `.githooks/pre-push` (`docs/methode.md`, Hooks).
- **Branches et tags** : le proxy git n'autorise que la branche du fil. `git push origin --delete <branche>` et le push
  d'un tag sont refusés (HTTP 403) : Mathieu pose les tags (`docs/release.md`) ; GitHub supprime les branches à la
  fusion (`docs/ci.md`). Le push forcé est refusé lui aussi : pour remettre une branche à jour, fusionner `main` plutôt
  que rebaser. Une branche supprimée à la fusion se repousse sans `--force-with-lease`.
- **apt** : `http://archive.ubuntu.com` est refusé ; passer les sources en https
  (`sed -i 's#http://#https://#' /etc/apt/sources.list.d/*.sources`), puis `apt-get update`.
- **Disque** : `target/` peut dépasser 60 Go (49 Go sans rien de spécial, plus avec la couverture et la vérification à
  l'œil) et remplir le disque : la compilation ou l'édition de liens échoue alors sans raison claire. Dans un fil cloud,
  `scripts/verifier.sh` compile sans informations de débogage ni incrémental (issue #359), et après un échec il signale un
  disque presque plein (moins de 2 Go libres). Remède : `cargo clean`. Pour un `cargo` lancé à la main dans un fil,
  poser les mêmes `CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0` : avec d'autres réglages, tout est recompilé en double.
  La couverture se lance avec `CARGO_PROFILE_DEV_DEBUG=0` (`scripts/qualite.sh` le fait).
- **Mesure de temps** (critère A6 de la spec #201, temps de réflexion d'un joueur) : les machines des fils n'ont pas la
  même vitesse (p99 de 255 ms ou de 340 ms pour le même code). Ne comparer que l'avant et l'après mesurés sur la même
  machine, l'un après l'autre, sans compilation ni autre série en parallèle.
- **Trouver une lenteur** : `perf` est absent des fils, `gdb` y est. Quelques piles prises pendant une décision lente (partie
  rejouée par sa graine, lue dans les traces de l'arène, `thinking_us`) donnent la cause en minutes (spec #201). Profiler
  avant d'écrire une cause dans une spec. Pour une optimisation, rejouer les mêmes graines et comparer coups, Gloire et score.
- **Outils de qualité** : `npm i -g jscpd` ; `cargo install --locked cargo-machete --version '~0.9'` (la 0.10 ne compile
  pas avec notre rustc ; sans machete, `qualite.sh --enregistrer` retire `dependances_inutilisees` de la référence) ;
  `cargo install --locked cargo-deny` (~5 min) ; `cargo-llvm-cov` avec le composant `llvm-tools-preview`.
- **Compilation Windows depuis le cloud** : `apt install mingw-w64`, cible `x86_64-pc-windows-gnu`.
- **OCR d'un PDF image** : `apt-get install tesseract-ocr`, pages à 300 dpi (`pdftoppm -r 300`), tesseract **une page à
  la fois avec `OMP_THREAD_LIMIT=1`** (~5 s par page) : vingt instances en parallèle se bloquent.
- **Wiki fandom** (texte d'une carte, `docs/reference/sources-des-regles.md`) : les pages HTML de
  `unofficialmageknighttheboardgame.fandom.com` renvoient 403 (défi Cloudflare) et l'outil de lecture web échoue. Passer
  par l'API MediaWiki avec curl :
  - chercher le titre : `api.php?action=query&list=search&srsearch=Time%20Bending&format=json` (un sort a pour titre ses
    deux moitiés, « Space Bending / Time Bending ») ;
  - lire la page : `curl -G .../api.php --data-urlencode "page=<titre>" -d action=parse -d prop=wikitext -d format=json`.
- **Capture macOS** : `capture-macos.yml` ne se lance que depuis `main`, et son artefact ne se télécharge pas depuis un
  fil cloud : Mathieu le télécharge.

## Vérification à l'œil (Xvfb)

- `scripts/verif-manuelle.sh demarrer | tail` bloque (le jeu garde le tube) : lancer sans tube.
- Barre des tâches Linux pour une capture : Xvfb + openbox + tint2.
- Une session `from_save` ou « Charger… » n'a sa décision en attente (actions légales) qu'après un `run_frame` : un
  test qui lit l'écran après chargement appelle `run_frame()` d'abord.
- **Fenêtre sous Windows, depuis un fil cloud** (issue #489) : Wine sous Xvfb reproduit la taille et le plein écran.
  `apt-get install wine64 mingw-w64`, `rustup target add x86_64-pc-windows-gnu`, compiler pour cette cible avec
  `CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc`, puis `/usr/lib/wine/wine64 iter-arcanum.exe` sous
  `env -i` (HOME, PATH, DISPLAY, WINEPREFIX) : avec l'environnement du fil, Wine s'arrête sur `free(): invalid pointer`.

## Git

- **Reprendre une maquette** : copier ses fichiers (`git checkout <maquette> -- <chemins>`) remet leur ancienne version et
  efface en silence ce que `main` y a changé depuis (spec #472, issue #486). La fusionner sans commiter, après le commit des
  tests rouges, puis retirer ce qui ne sert pas. Contrôler ensuite, par rapport à `main`, que seuls les fichiers attendus
  changent, et relire leurs lignes supprimées.

## Rust et dépendances

- **Hook `cargo fmt`** : il ne part qu'après Edit ou Write (un `.rs` écrit par heredoc n'est pas formaté), et jamais
  dans un fil cloud de projet. Lancer `cargo fmt --all` avant un commit, même « Tests rouges ».
- **egui** : `ui.set_min_height(h)` réserve `h` **depuis le curseur** (sous le contenu déjà posé), pas depuis le haut du
  `Ui`. Pour allonger un cadre jusqu'à une hauteur : `ui.expand_to_include_y(ui.min_rect().top() + h)`
  (`window_cards.rs`).
- **egui** : l'infobulle d'un widget **grisé** (`on_disabled_hover_text`) s'ouvre d'après son seul rectangle, même s'il est
  couvert par un autre widget de la même couche. Dans une carte posée en rangée, passer par `disabled_tooltip`
  (`widgets.rs`, issue #494).
- **jiff 1.0** : la doc en ligne parle souvent de 0.2. En 1.0, `Zoned` devient `ZonedDateTime` et
  `civil::DateTime::to_zoned` devient `to_zoned_datetime`. Formats : `%Y-%m-%dT%H:%M:%S%:z` (sauvegardes), `%.3f` pour les
  millisecondes (logs).
- **serde-reflection** (`tests/format.rs`) : chaque enum imbriquée doit être nommée dans `trace_enums!`, et l'ordre change
  ce qui est découvert ; le message d'échec liste les manquantes.
- **JSON de la vue** : une `BTreeMap<Hex, …>` s'écrit en liste de paires (clé non textuelle).
- **Logs sous Windows** : ne pas écrire un chemin en Debug (`{:?}`), les antislashs sont doublés.

## Moteur

- **Combat sans unité** : le moteur saute la phase d'assignation des dégâts (ils vont au héros) ; il n'y a donc pas
  d'état « phase des dégâts » à observer dans un test.
- **Ordre du tour en coopération** : dans les parties préparées à quatre, le propriétaire d'une compétence joue avant
  l'allié (Léa, Max, fantôme, Sam) ; placer la compétence à son tour.
