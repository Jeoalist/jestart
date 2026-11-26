//! Klasör taraması. Arka plan iş parçacığında çalışır, bu yüzden sadece Send veri döner.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

pub struct FolderOptions {
    pub roots: Vec<PathBuf>,
    pub depth: usize,
    pub exclude: Vec<String>,
    pub max: usize,
}

pub struct Folder {
    pub path: PathBuf,
    /// Taranan köke göre derinlik (sıralamada sığ klasörler öne geçsin)
    pub depth: usize,
    /// XDG kullanıcı klasörü veya GTK yer imi: daha yüksek öncelik
    pub pinned: bool,
    /// Tema ikon adı (folder-download vb.)
    pub icon: &'static str,
}

/// XDG kullanıcı klasörleri ve GTK yer imleri
fn pinned_folders() -> Vec<(PathBuf, &'static str)> {
    use gtk::glib::UserDirectory as U;
    let mut out = Vec::new();
    for (dir, icon) in [
        (U::Desktop, "user-desktop"),
        (U::Documents, "folder-documents"),
        (U::Downloads, "folder-download"),
        (U::Music, "folder-music"),
        (U::Pictures, "folder-pictures"),
        (U::Videos, "folder-videos"),
        (U::Templates, "folder-templates"),
        (U::PublicShare, "folder-publicshare"),
    ] {
        if let Some(p) = gtk::glib::user_special_dir(dir) {
            out.push((p, icon));
        }
    }
    let bookmarks = gtk::glib::user_config_dir().join("gtk-3.0/bookmarks");
    for line in std::fs::read_to_string(bookmarks).unwrap_or_default().lines() {
        let uri = line.split_whitespace().next().unwrap_or("");
        if let Ok((p, _)) = gtk::glib::filename_from_uri(uri) {
            out.push((p, "folder"));
        }
    }
    out
}

pub fn scan(opts: FolderOptions) -> Vec<Folder> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    let home = gtk::glib::home_dir();

    for (path, icon) in pinned_folders() {
        if path != home && path.is_dir() && seen.insert(path.clone()) {
            out.push(Folder { path, depth: 0, pinned: true, icon });
        }
    }

    // Genişlik öncelikli tarama: limit dolarsa sığ klasörler kaybolmasın
    let mut queue: std::collections::VecDeque<(PathBuf, usize)> =
        opts.roots.iter().map(|r| (r.clone(), 0)).collect();
    while let Some((dir, depth)) = queue.pop_front() {
        if depth >= opts.depth || out.len() >= opts.max {
            continue;
        }
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        for entry in rd.flatten() {
            // file_type() sembolik bağı takip etmez: döngü riski yok
            if !entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                continue;
            }
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if name.starts_with('.') || opts.exclude.iter().any(|e| e == name.as_ref()) {
                continue;
            }
            let path = entry.path();
            if seen.insert(path.clone()) {
                out.push(Folder { path: path.clone(), depth: depth + 1, pinned: false, icon: "folder" });
                if out.len() >= opts.max {
                    break;
                }
            }
            queue.push_back((path, depth + 1));
        }
    }
    out
}

/// /home/kullanici/x → ~/x
pub fn display_path(p: &Path) -> String {
    let home = gtk::glib::home_dir();
    match p.strip_prefix(&home) {
        Ok(rest) if rest.as_os_str().is_empty() => "~".into(),
        Ok(rest) => format!("~/{}", rest.display()),
        Err(_) => p.display().to_string(),
    }
}
