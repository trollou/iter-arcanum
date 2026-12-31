# Méthode de travail

Détail de la méthode résumée dans `CLAUDE.md` : ce que chaque étape demande, et qui la fait. À lire avant de rédiger ou
d'implémenter une spec, et à la première issue de code d'un fil. Pour planifier, classer et fermer une issue :
[`issues.md`](issues.md).

## Cycle d'une spec

1. **Spec.** Nommée d'après son issue `Feature` (`docs/specs/issue-<N>-<sujet>.md`, « spec #N »), elle décrit le
   comportement attendu : règles concernées, cas nominaux, cas limites, hors périmètre. Les règles renvoient au livret
   (`MKUE p. 7, 5.b`) au lieu de le recopier : la spec ne dit que ce qu'elle en fait (`docs/specs/_gabarit.md`). Mathieu la
   valide avant toute suite.
2. **Tests rouges.** Écrire les tests qui traduisent la spec, les lancer et vérifier qu'ils échouent pour la bonne raison :
   sur une assertion, pas à la compilation (types nouveaux : signatures seules, `todo!()`, d'abord). Commit local
   `Tests rouges : …`, avec les tests en échec nommés et comptés par `scripts/verifier.sh --rouge`, avant le code.
3. **Code minimal** pour les faire passer.
4. **Refactor** avec les tests au vert.
5. **Vérifier** : `scripts/verifier.sh` vert ([détail](#vérifier-avec-scriptsverifiersh)). Puis, avant la relecture,
   **éprouver les conditions nouvelles** : retirer une à une chaque condition ajoutée par le code (garde, `if`, filtre, terme
   d'un `&&`), lancer les tests concernés, puis la remettre. Si aucun test n'échoue, ajouter le test (la spec ou l'issue
   demande ce comportement) ou enlever la condition. La relecture garde son propre contrôle.
6. **Relecture**, avant la fusion de toute PR de spec ou d'issue qui change du code, par un relecteur qui ne l'a pas écrit :
   un sous-agent du fil de code, ou un fil neuf pour une grosse spec. Il suit le skill `relecture`
   (`.claude/skills/relecture/SKILL.md`) : partir de la spec, vérifier que le code y est conforme, éprouver les tests. Il ne
   pousse rien ; le fil qui a écrit le code corrige. Les longues séries de mesures (workflow *Mesures* ou arène en local) se
   lancent une fois ses constats traités, sur le code final ; avant, seule une petite série d'essai, pour voir tôt un critère
   manqué.
7. **Bilan** (rétrospective), avant de clore le fil d'implémentation : points à améliorer (méthode, optimisation du code et
   de ses tests, contexte et tokens…), en s'appuyant sur `scripts/qualite.sh` (taille, complexité, duplication comparées à la
   référence, puis `--enregistrer` ; `--couverture` en fin de milestone : `docs/qualite/README.md`). Une issue GitHub par
   point réel, confirmé avec Mathieu, avec le label `bilan` ; s'il n'y a rien, le dire explicitement dans le compte rendu.

Une tâche de plus de quelques fichiers commence par un plan proposé à Mathieu (gabarit `docs/specs/plans/_gabarit.md`, qui dit
aussi quelles étapes confier à un modèle moins cher).

## Découpage en fils

- **Rédaction et implémentation dans deux fils.** Le fil de rédaction s'arrête quand Mathieu valide la spec (poussée, marquée
  validée, décisions consignées dans la spec). Un fil neuf l'implémente sur la même branche, à partir de la spec et de son
  issue seulement.
- **Grosse spec** (plan de plus de 8 étapes, ou moteur et écran à la fois) : deux fils d'implémentation successifs sur la même
  branche. Le premier fait le moteur, le contenu et la persistance ; le second les libellés, l'écran, la partie préparée, la
  vérification à l'œil et les docs (issue privée 118, découpage dans le plan).

## Maquette réutilisée

- Un fil de rédaction qui modifie le code pour une maquette, ou qui écrit du code pour mesurer ou essayer (essai de
  faisabilité, mesure de coût), pousse ce code sur une branche à part `maquette/<n° issue>-<sujet>`, jamais fusionnée dans
  `main`. Il la cite dans la spec, en disant ce qu'elle apporte au code (`docs/specs/_gabarit.md`).
- Le fil d'implémentation écrit d'abord ses tests rouges (TDD inchangé), puis reprend de la maquette ce qui sert au lieu de
  repartir de zéro. Il la reprend par une fusion, jamais en copiant ses fichiers (`docs/pieges-techniques.md`, Git).
- Le dernier fil d'implémentation supprime la branche de maquette après la fusion de la PR de la spec
  (`docs/issues.md`, Branches après la fusion).

## Débogage délégué

Un fil qui doit tâtonner (build ou test rouge inexpliqué, recherche de cause, essais successifs) confie l'enquête à un
sous-agent (outil Agent), qui ne renvoie qu'une synthèse : cause, correctif, preuves (commande et sortie utiles). Le contexte
du fil reste petit, faute de compactage manuel dans les fils.

Chaque PR le note en une ligne, pour que Mathieu en suive l'efficacité : `Sous-agent de débogage : non` ou
`oui (n fois) : <sujet>, <utile / inutile>`.

## Vérifier avec `scripts/verifier.sh`

Il lance `fmt`, `clippy` et `test`, et n'affiche qu'une ligne par étape verte, sinon seulement les erreurs (842 lignes de
`cargo test` deviennent 3). Il demande bash, donc Git Bash sous Windows, où il saute les tests : l'antivirus bloque leurs
exécutables. Sous Linux, il installe `libasound2-dev` et `pkg-config`, nécessaires au son, s'ils manquent ; sous macOS, rien
à installer.

- **Tests rouges** : `--rouge` liste et compte les tests en échec de tous les fichiers de test (`--no-fail-fast` :
  `cargo test --workspace` seul s'arrête au premier fichier rouge et fausse le compte), et signale un échec de compilation,
  qui n'est pas un rouge.
- **Pendant une étape**, le limiter à la crate ou au fichier de test touché :
  `scripts/verifier.sh --rouge -p arcanum-ui --test preferences`. Seuls cette crate et ce fichier sont compilés et lancés, au
  lieu des quatre minutes du passage complet (issue privée 359), que le push refait.
- **Sans bash** (PowerShell), les trois commandes une à une : `cargo fmt --all --check`,
  `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`.
- **Un test précis** : `cargo test -q -p <crate> <nom>`.
- **Avant `git push`**, le lancer soi-même, avec un délai de 10 minutes : lancé par le push, il dépasserait le délai par défaut
  d'une commande. Une vérification verte n'est pas refaite au push tant qu'aucun fichier n'a changé.

## Hooks

Deux mécanismes lancent `scripts/verifier.sh` (garde-fou du dépôt public compris) et bloquent le push s'il échoue.

- **Hook git `pre-push`** (`.githooks/pre-push`, issue #455), quel que soit l'outil qui pousse. Il est activé
  (`core.hooksPath`) par `scripts/verifier.sh` et, dans un fil cloud, par la première compilation
  (`crates/arcanum-core/build.rs`). Un clone où rien n'a été compilé ni vérifié n'est pas protégé : lancer
  `scripts/verifier.sh` avant le premier push, même pour de la doc. Une suppression de branche ou un push de tag n'est pas
  vérifié. Un `core.hooksPath` déjà posé (même en global) est conservé, et le hook du dépôt reste alors inactif ; une fois
  activé, il remplace les hooks personnels de `.git/hooks/`.
- **Hooks de Claude Code** (`.claude/settings.json`, exécutés par bash, donc Git Bash sous Windows) : `cargo fmt --all` après
  chaque modification d'un fichier `.rs`, et `scripts/verifier.sh` avant chaque `git push`. **Aucun ne tourne dans un fil
  cloud d'un projet claude.ai** : y lancer `cargo fmt --all` avant un commit.
