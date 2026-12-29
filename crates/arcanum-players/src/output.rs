//! Les fichiers qu'écrivent les longs calculs (`tune`, `train`).

use std::path::Path;

/// Refuse un fichier impossible à écrire avant de commencer à jouer.
pub fn check_writable(out: &Path) -> Result<(), String> {
    let mut options = std::fs::OpenOptions::new();
    let opened = options.create(true).append(true).open(out);
    opened.map(|_| ()).map_err(|error| unwritable(out, error))
}

/// Écrit `text` d'un coup : un calcul interrompu garde la dernière écriture en entier.
pub fn save(out: &Path, text: &str) -> Result<(), String> {
    let partial = out.with_extension("partial");
    std::fs::write(&partial, text)
        .and_then(|()| std::fs::rename(&partial, out))
        .map_err(|error| unwritable(out, error))
}

fn unwritable(out: &Path, error: std::io::Error) -> String {
    format!("--out cannot be written: {} ({error})", out.display())
}
