---
name: relecture
description: Relire le code d'une PR d'Iter Arcanum avant sa fusion, en partant de la spec ou de l'issue. À utiliser quand une PR est prête, quand un fil est chargé de la relecture d'une issue, ou quand Mathieu demande une relecture (review) de code.
---

# Relecture d'une PR

But : dire si le code fait ce que la spec ou l'issue demande, puis s'il est juste et clair. La relecture se fait dans un
**fil neuf**, qui n'a pas écrit le code et ne connaît que la spec, l'issue et la PR.

**Le relecteur ne pousse rien.** Il vérifie, puis transmet ses constats au fil qui a écrit le code, qui les corrige sur sa
branche.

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

Le fil qui a écrit le code vérifie chaque constat, corrige les vrais (test rouge d'abord), répond avec les commits et ajoute à
la PR une ligne `Relecture : <n> points, <n> corrigés` avec ce qui a été écarté et pourquoi.

## Proportion

- **Grosse PR** (spec) : toutes les étapes.
- **Petite issue** : toutes les étapes, en ne sabotant que le test de la correction.
- **Doc ou script seul** : pas de fil de relecture ; le fil relit lui-même son diff (exactitude, liens, commandes essayées).
