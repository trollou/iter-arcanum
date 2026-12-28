# Essai du juge entraîné (spec #426) — maquette, jamais fusionnée

Base : `feature/304-reglage-par-auto-jeu` et `main` du 2026-12-28, plus la correction d'essai des assauts de nuit (#424, `hidden_assault_gain`).

- Code : `crates/arcanum-players/src/heuristic/judge.rs` (grandeurs, modèle, enregistrement), branché dans `search/rollout.rs` ;
  `SearchParams::judge` donne le fichier du modèle.
- Jouer avec un juge : `arena --scenario solo-conquest --seats hard --params 1=<recherche.ron avec judge: Some("…/s2f.json")>`.
- Enregistrer des positions : `JUDGE_FEATURES=<dossier> arena … --results res/<nom>.jsonl` (un fichier par siège, nommé `10 × graine + place`).
- Entraîner : `fit.py` (numpy ; chemins `/tmp/j/{feat,res}/<nom>`). `DROP=36,…,42` retire les grandeurs calculées par l'ordinateur.
- Modèles : `s2f` (solitaire, faits seulement, **retenu**), `s2` (solitaire, tout), `c2f` (coopération), `d2f` (duel, écart de score), `m2` (essai de #387).
- `work.sh`, `add.sh`, `next.sh` : file d'attente des parties. `cmp.py` : écarts par graine. `suite.rs` (arcanum-persistance, exemple) :
  finir une partie de référence depuis un tour.
- `resultats/` : une ligne par partie. S0/U0 sans juge, T2f/U2f avec s2f, T2 avec s2, S2 avec m2, C0/C2 coopération, Da/Db duel, E0/E2 Expert.
- Expert en coopération et en duel : `expert.txt` (graines 99100, juges `c2f` et `d2f`, résultat dans `resultats/expert-99100.txt`), puis `expert2.txt`
  (graines 99250, `c3f` : appris avec `CITE=30`, soit 30 points par cité prise par l'équipe). Workflow « Mesures » sur cette branche ; `expert.py` donne les écarts.
