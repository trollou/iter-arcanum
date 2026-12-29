//! Issue #455 : un fil cloud de projet ne lance aucun hook de `.claude/settings.json`, et un clone neuf n'a
//! pas de hook git actif. La première compilation d'un fil (`CLAUDE_CODE_REMOTE`) active donc `.githooks/`.
//! Ailleurs, rien : seul `scripts/verifier.sh` l'active.

use std::path::Path;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-env-changed=CLAUDE_CODE_REMOTE");
    if std::env::var("CLAUDE_CODE_REMOTE").as_deref() != Ok("true") {
        return;
    }
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/activer-hooks.sh");
    // Un échec ne doit pas empêcher de compiler.
    let _ = Command::new("bash").arg(script).output();
}
