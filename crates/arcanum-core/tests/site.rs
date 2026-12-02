//! Page web de présentation (spec #112) : le site `site/` n'a pas de code, ces tests vérifient ses fichiers
//! (liens, billets listés, poids des images, rien du dépôt privé). Le rendu se vérifie à l'œil (C8).

use std::path::{Path, PathBuf};

/// Plafond d'une capture du site (C2) : chaque remplacement reste dans l'historique public.
const MAX_CAPTURE_BYTES: u64 = 300 * 1024;
/// Plafond de l'illustration du bandeau (C2).
const MAX_BANNER_BYTES: u64 = 400 * 1024;
const BANNER: &str = "banner.jpg";
const LATEST_RELEASE: &str = "https://github.com/trollou/iter-arcanum/releases/latest";
const UNOFFICIAL: &str = "Unofficial, free and non-commercial fan project";

fn site_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../site")
}

/// Contenu d'un fichier du site ; un fichier absent fait échouer le test qui le lit.
fn read(relative: &str) -> String {
    let path = site_root().join(relative);
    assert!(path.is_file(), "site/{relative} manque");
    std::fs::read_to_string(&path).unwrap_or_default()
}

/// Fichiers du site, récursivement, en chemins relatifs à `site/` avec des `/`.
fn site_files() -> Vec<String> {
    fn walk(root: &Path, dir: &Path, out: &mut Vec<String>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(root, &path, out);
            } else if let Ok(relative) = path.strip_prefix(root) {
                let parts: Vec<String> = relative
                    .components()
                    .map(|c| c.as_os_str().to_string_lossy().into_owned())
                    .collect();
                out.push(parts.join("/"));
            }
        }
    }
    let root = site_root();
    let mut files = Vec::new();
    walk(&root, &root, &mut files);
    files.sort();
    files
}

fn is_text(file: &str) -> bool {
    [".html", ".css", ".xml", ".svg"]
        .iter()
        .any(|ext| file.ends_with(ext))
}

/// Valeurs des attributs `href` et `src` d'une page.
fn link_targets(page: &str) -> Vec<String> {
    let mut targets = Vec::new();
    for attribute in ["href=\"", "src=\""] {
        let mut rest = page;
        while let Some(start) = rest.find(attribute) {
            rest = &rest[start + attribute.len()..];
            let end = rest.find('"').unwrap_or(rest.len());
            targets.push(rest[..end].to_owned());
            rest = &rest[end..];
        }
    }
    targets
}

fn is_relative(target: &str) -> bool {
    !(target.is_empty()
        || target.starts_with('#')
        || target.contains("://")
        || target.starts_with("mailto:")
        || target.starts_with("//"))
}

/// Chemin d'une cible relative, depuis la page qui la cite, sans ancre ni requête ; `None` s'il sort du site.
fn resolve(page: &str, target: &str) -> Option<String> {
    let target = target.split(['#', '?']).next().unwrap_or_default();
    let mut parts: Vec<&str> = page.split('/').collect();
    parts.pop();
    for part in target.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            _ => parts.push(part),
        }
    }
    let mut path = parts.join("/");
    if target.ends_with('/') || path.is_empty() {
        path = if path.is_empty() {
            "index.html".to_owned()
        } else {
            format!("{path}/index.html")
        };
    }
    Some(path)
}

/// Billets du blog : `blog/<version>.html`, hors `blog/index.html`.
fn posts() -> Vec<String> {
    site_files()
        .into_iter()
        .filter(|f| f.starts_with("blog/") && f.ends_with(".html") && f != "blog/index.html")
        .collect()
}

// C2 — Spec #112 : chaque capture fait au plus 300 Ko, l'illustration du bandeau au plus 400 Ko.
#[test]
fn site_images_stay_small() {
    let images: Vec<String> = site_files()
        .into_iter()
        .filter(|f| f.starts_with("images/"))
        .collect();
    assert!(!images.is_empty(), "site/images/ est vide");
    for image in images {
        let size = std::fs::metadata(site_root().join(&image)).map_or(0, |m| m.len());
        let limit = if image.ends_with(BANNER) {
            MAX_BANNER_BYTES
        } else {
            MAX_CAPTURE_BYTES
        };
        assert!(
            size <= limit,
            "site/{image} fait {size} octets, plus que {limit}"
        );
    }
}

// C3 — Spec #112 : le téléchargement passe par la dernière release, jamais par une archive versionnée.
#[test]
fn download_points_to_latest_release() {
    let home = read("index.html");
    let targets = link_targets(&home);
    assert!(
        targets.iter().any(|t| t == LATEST_RELEASE),
        "pas de lien vers {LATEST_RELEASE}"
    );
    let archives: Vec<&String> = targets
        .iter()
        .filter(|t| t.contains("/releases/download/") || t.contains("iter-arcanum-"))
        .collect();
    assert!(archives.is_empty(), "liens vers une archive : {archives:?}");
}

// C4 — Spec #112 : l'accueil dit que le projet n'est pas officiel et renvoie à NOTICE.
#[test]
fn home_states_unofficial_status() {
    let home = read("index.html");
    assert!(home.contains(UNOFFICIAL), "phrase « {UNOFFICIAL} » absente");
    assert!(
        link_targets(&home)
            .iter()
            .any(|t| t.contains("://github.com/trollou/iter-arcanum/") && t.ends_with("/NOTICE")),
        "pas de lien vers NOTICE"
    );
}

// C5 — Spec #112 : tout lien relatif et toute image d'une page pointent vers un fichier du site.
#[test]
fn site_relative_links_resolve() {
    let files = site_files();
    let pages: Vec<&String> = files.iter().filter(|f| f.ends_with(".html")).collect();
    assert!(!pages.is_empty(), "site/ n'a aucune page");
    let mut broken = Vec::new();
    for page in pages {
        for target in link_targets(&read(page)) {
            if !is_relative(&target) {
                continue;
            }
            match resolve(page, &target) {
                Some(path) if files.contains(&path) => {}
                _ => broken.push(format!("{page} → {target}")),
            }
        }
    }
    assert!(broken.is_empty(), "liens cassés :\n{}", broken.join("\n"));
}

// C6 — Spec #112 : chaque billet est listé dans le blog et dans le flux Atom.
#[test]
fn every_post_is_listed() {
    let posts = posts();
    assert!(!posts.is_empty(), "le blog n'a aucun billet");
    let blog = link_targets(&read("blog/index.html"));
    let feed = read("feed.xml");
    for post in posts {
        let name = post.trim_start_matches("blog/");
        assert!(
            blog.iter().any(|t| t == name),
            "{post} absent de blog/index.html"
        );
        assert!(
            feed.contains(&format!("/{post}\"")),
            "{post} absent de feed.xml"
        );
    }
}

// C7 — Spec #112 : le site ne cite rien du dépôt privé.
#[test]
fn site_cites_no_private_material() {
    let files = site_files();
    assert!(!files.is_empty(), "site/ est vide");
    for file in files.iter().filter(|f| is_text(f)) {
        let text = read(file);
        for forbidden in ["docs/regles", "trollou/mage-knight"] {
            assert!(
                !text.contains(forbidden),
                "site/{file} cite « {forbidden} »"
            );
        }
    }
}

#[test]
fn relative_targets_resolve_from_the_page_folder() {
    assert_eq!(
        resolve("blog/v0.1.0.html", "../images/map.jpg").as_deref(),
        Some("images/map.jpg")
    );
    assert_eq!(
        resolve("index.html", "blog/").as_deref(),
        Some("blog/index.html")
    );
    assert_eq!(
        resolve("blog/index.html", "../").as_deref(),
        Some("index.html")
    );
    assert_eq!(resolve("index.html", "../secret.html"), None);
}
