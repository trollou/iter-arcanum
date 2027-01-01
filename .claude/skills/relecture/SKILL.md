---
name: relecture
description: Relire le code d'une PR d'Iter Arcanum avant sa fusion, en partant de la spec ou de l'issue. À utiliser quand une PR est prête (le fil de code la confie à un sous-agent, ou un fil neuf s'en charge), ou quand Mathieu demande une relecture (review) de code.
---

# Relecture d'une PR

But : dire si le code fait ce que la spec ou l'issue demande, puis s'il est juste et clair. Le relecteur n'a pas écrit le
code et ne connaît que la spec, l'issue et la PR.

**Le relecteur ne pousse rien.** Il vérifie, puis transmet ses constats au fil qui a écrit le code, qui les corrige sur sa
branche.

## Qui relit

- **Par défaut, un sous-agent** (outil Agent) lancé par le fil qui a écrit le code (Mathieu, 2026-12-26 : un second fil
  encombre l'affichage de l'application).
- **Grosse spec : un fil neuf**, indépendant, que Mathieu lit et à qui il peut répondre. Est grosse la spec codée en
  plusieurs fils (`docs/methode.md`, grosse spec : plan de plus de 8 étapes, ou moteur et écran à la fois). Le fil de code ne
  lance alors pas de sous-agent : il annonce la PR prête à relire.

### Lancer le sous-agent

Avant : tout est commité et poussé. Un sous-agent neuf (type `general-purpose`), **jamais un `fork`**, qui hériterait de
l'historique du codage. Il travaille dans la copie du fil, déjà compilée : le fil ne touche à aucun fichier pendant ce
temps, puis vérifie que `git status` est propre et que le commit courant n'a pas bougé.

**Consigne fixe**, recopiée telle quelle avec les seuls champs `<…>` remplis. Rien d'autre : ni explication du code, ni
résumé, ni point à regarder ou à ignorer.

```
Relis la PR #<n> de <dépôt> (branche <branche>, commit <sha>, base <base>).
Demande : <chemin de la spec, ou numéro de l'issue>.
Suis .claude/skills/relecture/SKILL.md, étapes 1 à 6 : tu es le relecteur, pas le fil de code.
Ne pousse rien, ne commite rien, ne modifie ni la PR ni l'issue ; remets chaque sabotage en place.
Ton message final est le rapport : le commit relu, ton avis (prête, ou à corriger), la liste numérotée des
constats (défauts, tests manquants, doc), puis ce qui n'a pas été vérifié.
```

## 1. Lire la demande avant le code

- Avec une spec : la lire en entier (comportements `C…`, cas limites `L…`, critères `A…`, décisions `D…`, hors périmètre),
  avec les pages du livret qu'elle cite si une règle est en jeu.
- Sans spec : l'issue et ses commentaires (constat, proposition, ce que Mathieu a tranché).
- Ensuite seulement, la description de la PR et le diff contre sa branche de base.

## 2. Vérifier la conformité

- Prendre **chaque comportement un par un** : où est le code qui le fait, quel test le vérifie.
- Chercher ce qui manque, ce qui diffère, et ce qui est en plus (rien qui ne soit pas dans la spec, `CLAUDE.md`).
- Vérifier que les décisions de Mathieu sont suivies à la lettre. Un écart déjà accepté et noté dans la spec n'est pas un
  constat.
- Vérifier que ce que la spec et la doc affirment est vrai dans le jeu, pas seulement dans le code (un bouton grisé rend
  une promesse fausse).

## 3. Éprouver les tests

Un test vert ne prouve rien s'il reste vert quand le code est faux. Pour chaque comportement important, **casser le code
exprès** en local (une ligne), lancer le test visé, vérifier qu'il échoue, puis remettre le code. Un sabotage que rien ne
voit est un constat : comportement mal testé.

Regarder aussi les tests existants que la PR modifie : le changement est-il voulu par la spec et signalé ?

## 4. Relecture générale

- Bugs : cas limites, plusieurs joueurs, joueur ordinateur, sauvegarde et chargement, retour en arrière, information cachée.
- Clarté : noms du glossaire, fonctions trop longues, code en double, commentaires qui disent le pourquoi.
- Règles du dépôt : `CLAUDE.md`, `.claude/rules/`, libellés dans `assets/i18n/`, portabilité, aucun matériel de tiers.
- Ergonomie, si un écran change : `docs/ergonomie.md`, « En relisant une PR » ; citer le code de la règle.
- Docs : `docs/architecture.md`, `docs/reference/index-par-notion.md`, `docs/glossaire.md` à jour et sans doublon.

`/code-review` peut compléter cette étape sur un gros diff ; il ne remplace pas les étapes 1 à 3.

## 5. Prouver chaque constat

Reproduire avant d'affirmer : un test, une partie, un sabotage. Dire ce qui n'a été que lu. Pas de remarque de goût.

## 6. Rendre compte

- **Au fil qui a écrit le code** : le commit relu, puis une liste numérotée. Pour chaque point : fichier et fonction, ce qui
  se passe, la règle ou le cas concerné (`C13`, `MKUE p. 6, 3`), la preuve, la correction proposée. Séparer ce qui est à
  corriger, les tests manquants, la doc.
- **À Mathieu** : un résumé en langage simple. D'abord l'avis (prête, ou à corriger avant la fusion), puis les défauts et leur
  effet dans le jeu, puis ce qui n'a pas été vérifié.
- Une correction qui change un choix de Mathieu ou une règle devient une question pour lui, pas un constat à corriger.

Le fil qui a écrit le code vérifie chaque constat, corrige les vrais (test rouge d'abord), puis ajoute à la description de la
PR une section `## Relecture` :

- la ligne `Relecture : <n> points, <n> corrigés (sous-agent | fil neuf)` ;
- le rapport du relecteur **copié tel quel**, sans le résumer ni le reformuler ;
- sous chaque constat, la suite donnée : commit de la correction, ou écarté et pourquoi.

Avec un sous-agent, seul le fil de code reçoit le rapport : c'est lui qui fait à Mathieu le résumé ci-dessus. Le dépôt est
public : le rapport renvoie au livret et au compendium sans les recopier.

## Proportion

- **Grosse PR** (spec) : toutes les étapes.
- **Petite issue** : toutes les étapes, en ne sabotant que le test de la correction.
- **Doc ou script seul** : pas de relecteur ; le fil relit lui-même son diff (exactitude, liens, commandes essayées).
