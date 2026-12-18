# Pistes écartées

Idées étudiées puis écartées par Mathieu, sans ADR. Ne pas les reproposer sans fait nouveau (celui qui la rouvrirait est
indiqué). Une piste retenue devient un ADR.

| Piste | Écartée le | Pourquoi | Fait nouveau qui la rouvrirait |
|---|---|---|---|
| Migrer l'UI d'egui vers iced | 2026-11-05 | La refonte de l'IHM est surtout du dessin libre ; panneaux egui adaptés ; ~2 100 lignes de `app/` à réécrire ; API iced mouvante | Écran très pénible en egui, lenteurs du plateau, iced 1.0. Prototyper alors le plateau dans les deux plutôt que débattre |
| graphify (graphe du code pour économiser des tokens), Repomix, Serena, carte ctags | 2026-10-28 | Dépôt petit, `docs/architecture.md` fait déjà la carte ; rapport bruité ; graphe à refaire par fil | Dépôt beaucoup plus gros |
| Plugin `rust-analyzer-lsp` | 2026-10-28 | L'outil LSP n'est pas exposé dans les sessions distantes (fils cloud) | Outil LSP disponible en fil cloud |
| FLUX (Black Forest Labs) à la place de Gemini pour les illustrations | 2026-11-18 | Style différent des images déjà faites ; économie modeste | Refaire toutes les illustrations. Pour réduire le coût, préférer le mode lots (Batch) de l'API Gemini, à moitié prix |
| Tests d'interaction egui (`egui_kittest`) et captures de référence | 2026-10-26 | Voir ADR 0006 | — |
