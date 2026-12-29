//! Issue #455 : un hook git `pre-push` (`.githooks/pre-push`) lance `scripts/verifier.sh` avant chaque push,
//! parce qu'un fil cloud de projet ne lance aucun hook de `.claude/settings.json`.
//!
//! Chaque test monte un dépôt jetable avec les vrais scripts et un faux `cargo`, qui note ses appels et
//! échoue sur demande. L'échec vient de `clippy` : sous Windows, `verifier.sh` saute les tests.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const SCRIPTS: [&str; 3] = [
    ".githooks/pre-push",
    "scripts/verifier.sh",
    "scripts/activer-hooks.sh",
];

struct Depot {
    racine: PathBuf,
    travail: PathBuf,
}

impl Depot {
    fn new(nom: &str) -> Self {
        let racine =
            std::env::temp_dir().join(format!("arcanum-push-{nom}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&racine);
        let depot = Self {
            travail: racine.join("travail"),
            racine,
        };
        let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        for dossier in ["travail/.githooks", "travail/scripts", "bin"] {
            fs::create_dir_all(depot.racine.join(dossier)).unwrap();
        }
        for script in SCRIPTS {
            fs::copy(source.join(script), depot.travail.join(script)).unwrap();
            rendre_executable(&depot.travail.join(script));
        }
        let cargo = depot.racine.join("bin/cargo");
        fs::write(
            &cargo,
            "#!/bin/sh\necho \"$1 ${GIT_DIR:-}\" >>\"$FAUX_CARGO/appels\"\n[ ! -e \"$FAUX_CARGO/casse\" ]\n",
        )
        .unwrap();
        rendre_executable(&cargo);
        fs::write(depot.racine.join("gitconfig"), "").unwrap();
        depot.git(&["init", "-q", "--bare", "../distant"]);
        depot.git(&["init", "-q"]);
        depot.git(&["remote", "add", "origin", "../distant"]);
        depot.commit("source.rs", "un");
        depot
    }

    fn commande(&self, programme: &str) -> Command {
        let mut chemins = vec![self.racine.join("bin")];
        chemins.extend(std::env::split_paths(&std::env::var_os("PATH").unwrap()));
        let mut commande = Command::new(programme);
        commande
            .current_dir(&self.travail)
            .env("PATH", std::env::join_paths(chemins).unwrap())
            .env("FAUX_CARGO", &self.racine)
            .env("GIT_CONFIG_GLOBAL", self.racine.join("gitconfig"))
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env_remove("GIT_DIR")
            .env_remove("GIT_WORK_TREE")
            .env_remove("GIT_INDEX_FILE");
        commande
    }

    fn lancer(&self, programme: &str, arguments: &[&str]) -> Output {
        // `git init --bare ../distant` se lance avant que `travail` soit un dépôt.
        self.commande(programme).args(arguments).output().unwrap()
    }

    fn git(&self, arguments: &[&str]) -> String {
        let sortie = self.lancer("git", arguments);
        assert!(sortie.status.success(), "git {arguments:?} : {sortie:?}");
        String::from_utf8(sortie.stdout).unwrap().trim().to_owned()
    }

    fn commit(&self, fichier: &str, contenu: &str) {
        fs::write(self.travail.join(fichier), contenu).unwrap();
        self.git(&["add", "-A"]);
        self.git(&[
            "-c",
            "user.name=test",
            "-c",
            "user.email=test@example.invalid",
            "commit",
            "-qm",
            contenu,
        ]);
    }

    fn activer(&self) {
        assert!(
            self.lancer("bash", &["scripts/activer-hooks.sh"])
                .status
                .success()
        );
    }

    fn pousser(&self) -> bool {
        self.lancer("git", &["push", "-q", "origin", "HEAD"])
            .status
            .success()
    }

    fn verifier(&self) -> bool {
        self.lancer("bash", &["scripts/verifier.sh"])
            .status
            .success()
    }

    fn casser(&self, casse: bool) {
        let marque = self.racine.join("casse");
        if casse {
            fs::write(marque, "").unwrap();
        } else {
            fs::remove_file(marque).unwrap();
        }
    }

    /// Nombre de vérifications complètes, comptées par leurs passages de clippy.
    fn verifications(&self) -> usize {
        fs::read_to_string(self.racine.join("appels"))
            .unwrap_or_default()
            .lines()
            .filter(|l| l.starts_with("clippy"))
            .count()
    }
}

impl Drop for Depot {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.racine);
    }
}

fn rendre_executable(fichier: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(fichier, fs::Permissions::from_mode(0o755)).unwrap();
    }
    #[cfg(not(unix))]
    let _ = fichier;
}

#[test]
fn push_runs_the_verification() {
    let depot = Depot::new("lance");
    depot.activer();
    assert!(depot.pousser());
    assert_eq!(depot.verifications(), 1);
}

#[test]
fn push_is_refused_while_the_verification_fails() {
    let depot = Depot::new("refuse");
    depot.activer();
    depot.casser(true);
    assert!(!depot.pousser());
    assert!(!depot.pousser(), "un échec ne vaut pas vérification");
    depot.casser(false);
    assert!(depot.pousser());
}

#[test]
fn push_does_not_repeat_a_green_verification_of_the_same_files() {
    let depot = Depot::new("deja");
    depot.activer();
    assert!(depot.verifier());
    assert!(depot.pousser());
    assert_eq!(depot.verifications(), 1);
}

#[test]
fn push_verifies_again_after_a_file_changes() {
    let depot = Depot::new("change");
    depot.activer();
    assert!(depot.verifier());
    fs::write(depot.travail.join("nouveau.rs"), "non suivi").unwrap();
    assert!(depot.pousser());
    assert_eq!(depot.verifications(), 2);
}

#[test]
fn verification_activates_the_hook_in_a_fresh_clone() {
    let depot = Depot::new("active");
    assert!(depot.verifier());
    assert_eq!(depot.git(&["config", "core.hooksPath"]), ".githooks");
}

#[test]
fn activation_keeps_an_existing_hooks_path() {
    let depot = Depot::new("garde");
    depot.git(&["config", "core.hooksPath", "ailleurs"]);
    depot.activer();
    assert_eq!(depot.git(&["config", "core.hooksPath"]), "ailleurs");
}

#[test]
fn verification_runs_outside_a_git_repository() {
    let depot = Depot::new("sansgit");
    fs::remove_dir_all(depot.travail.join(".git")).unwrap();
    let sortie = depot.lancer("bash", &["scripts/verifier.sh", "--si-besoin"]);
    assert!(sortie.status.success(), "{sortie:?}");
    assert!(sortie.stderr.is_empty(), "{sortie:?}");
    assert_eq!(depot.verifications(), 1);
}

/// Dans un arbre de travail lié, git donne `GIT_DIR` au hook : les tests qui lancent git n'en héritent pas.
#[test]
fn push_from_a_linked_worktree_does_not_leak_git_variables() {
    let depot = Depot::new("lie");
    depot.activer();
    depot.git(&["worktree", "add", "-q", "../lie", "-b", "lie"]);
    let sortie = depot
        .commande("git")
        .current_dir(depot.racine.join("lie"))
        .args(["push", "-q", "origin", "HEAD"])
        .output()
        .unwrap();
    assert!(sortie.status.success(), "{sortie:?}");
    let appels = fs::read_to_string(depot.racine.join("appels")).unwrap();
    assert!(appels.lines().all(|l| l.ends_with(' ')), "{appels}");
}

#[test]
fn push_is_refused_when_the_last_verification_of_these_files_failed() {
    let depot = Depot::new("rouge");
    depot.activer();
    assert!(depot.verifier());
    depot.casser(true);
    assert!(!depot.verifier());
    assert!(!depot.pousser());
}

#[test]
fn verifier_run_by_hand_always_runs() {
    let depot = Depot::new("main");
    assert!(depot.verifier());
    assert!(depot.verifier());
    assert_eq!(depot.verifications(), 2);
}

#[test]
fn verification_leaves_the_index_alone() {
    let depot = Depot::new("index");
    fs::write(depot.travail.join("nouveau.rs"), "non suivi").unwrap();
    assert!(depot.verifier());
    assert_eq!(
        depot.git(&["status", "--porcelain", "nouveau.rs"]),
        "?? nouveau.rs"
    );
}

/// Une suppression de branche ou un tag n'envoie pas les fichiers en cours.
#[test]
fn deleting_a_branch_or_pushing_a_tag_runs_no_verification() {
    let depot = Depot::new("refs");
    depot.git(&["push", "-q", "origin", "HEAD:refs/heads/vieille"]);
    depot.activer();
    depot.casser(true);
    depot.git(&["tag", "v1"]);
    depot.git(&["push", "-q", "origin", "v1"]);
    depot.git(&["push", "-q", "origin", "--delete", "vieille"]);
    assert_eq!(depot.verifications(), 0);
}
