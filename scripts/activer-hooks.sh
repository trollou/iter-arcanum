#!/usr/bin/env bash
# Active les hooks git du dépôt (.githooks/, issue #455), sans écraser un réglage déjà posé.
# Appelé par scripts/verifier.sh et, dans un fil cloud, par la première compilation
# (crates/arcanum-core/build.rs).
cd "$(dirname "$0")/.." || exit 1
git config --get core.hooksPath >/dev/null || git config core.hooksPath .githooks
