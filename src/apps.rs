//! Uygulama listesi, bulanık arama (fuzzy) ve kullanım geçmişi.

use gio_unix::DesktopAppInfo;
use gtk::gio;
use gtk::gio::prelude::*;
use gtk::glib;
use std::collections::HashMap;
use std::path::PathBuf;

pub enum Kind {
    App(DesktopAppInfo),
    Folder { path: PathBuf, icon: &'static str },
}

/// Arama listesindeki bir öğe: uygulama veya klasör.
pub struct Item {
    pub kind: Kind,
    pub id: String,
    pub name: String,
    pub desc: String,
    name_lc: Vec<char>,
    extra_lc: String,
    /// Klasörlerde "~/a/b" (küçük harf); sorguda "/" varsa buna göre eşleşir
    path_lc: Option<Vec<char>>,
    /// Sıralamada düşülecek puan (klasörler uygulamaların gerisinde kalsın)
    penalty: i32,
}

pub fn load_apps() -> Vec<Item> {
    let mut seen = std::collections::HashSet::new();
    let mut apps: Vec<Item> = gio::AppInfo::all()
        .into_iter()
        .filter(|a| a.should_show())
        .filter_map(|a| a.downcast::<DesktopAppInfo>().ok())
        .filter_map(|info| {
            let id = info.id()?.to_string();
            if !seen.insert(id.clone()) {
                return None;
            }
            let name = info.display_name().to_string();
            let generic = info.generic_name().map(|s| s.to_string()).unwrap_or_default();
            let comment = info.description().map(|s| s.to_string()).unwrap_or_default();
            let desc = if !generic.is_empty() { generic.clone() } else { comment.clone() };
            let exe = info
                .executable()
                .and_then(|p| p.file_name().map(|s| s.to_string_lossy().to_string()))
                .unwrap_or_default();
            let keywords: Vec<String> = info.keywords().iter().map(|k| k.to_string()).collect();
            let extra_lc = format!("{} {} {} {} {}", generic, exe, keywords.join(" "), id, comment)
                .to_lowercase();
            Some(Item {
                name_lc: name.to_lowercase().chars().collect(),
                kind: Kind::App(info),
                id,
                name,
                desc,
                extra_lc,
                path_lc: None,
                penalty: 0,
            })
        })
        .collect();
    apps.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    apps
}

pub fn folder_items(folders: Vec<crate::folders::Folder>) -> Vec<Item> {
    folders
        .into_iter()
        .map(|f| {
            let name = f
                .path
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| f.path.display().to_string());
            let shown = crate::folders::display_path(&f.path);
            let penalty = if f.pinned { 60 } else { 120 + f.depth as i32 * 20 };
            Item {
                name_lc: name.to_lowercase().chars().collect(),
                path_lc: Some(shown.to_lowercase().chars().collect()),
                id: format!("folder:{}", f.path.display()),
                extra_lc: String::new(),
                desc: shown,
                name,
                kind: Kind::Folder { path: f.path, icon: f.icon },
                penalty,
            }
        })
        .collect()
}

/// Sorgu `q` (küçük harf) ile isim eşleşmesi: (skor, eşleşen karakter indeksleri).
fn match_name(q: &[char], name: &[char]) -> Option<(i32, Vec<usize>)> {
    if q.is_empty() || q.len() > name.len() {
        return None;
    }
    // Ardışık (substring) eşleşme
    if let Some(pos) = name.windows(q.len()).position(|w| w == q) {
        let idx: Vec<usize> = (pos..pos + q.len()).collect();
        let score = if pos == 0 {
            if q.len() == name.len() { 1000 } else { 800 }
        } else if !name[pos - 1].is_alphanumeric() {
            650
        } else {
            450
        };
        return Some((score - pos as i32, idx));
    }
    // Sıralı ama aralıklı (subsequence) eşleşme
    let mut idx = Vec::with_capacity(q.len());
    let mut qi = 0;
    for (i, c) in name.iter().enumerate() {
        if qi < q.len() && *c == q[qi] {
            idx.push(i);
            qi += 1;
        }
    }
    if qi < q.len() {
        return None;
    }
    let span = (idx[idx.len() - 1] - idx[0]) as i32;
    let word_starts = idx
        .iter()
        .filter(|&&i| i == 0 || !name[i - 1].is_alphanumeric())
        .count() as i32;
    Some((250 - span * 4 + word_starts * 25 - idx[0] as i32, idx))
}

pub struct Hit {
    pub item: usize,
    /// İsimde vurgulanacak harfler
    pub idx: Vec<usize>,
}

pub fn search(items: &[Item], history: &History, query: &str, limit: usize) -> Vec<Hit> {
    let q: Vec<char> = query.trim().to_lowercase().chars().collect();
    if q.is_empty() {
        return Vec::new();
    }
    let qs: String = q.iter().collect();
    let path_query = q.contains(&'/') || q.first() == Some(&'~');
    let mut hits: Vec<(i32, Hit)> = items
        .iter()
        .enumerate()
        .filter_map(|(i, a)| {
            let (score, idx) = match (&a.path_lc, path_query) {
                // "dev/jes" veya "~/Bel" gibi yol sorguları: tam yolda ara
                (Some(path), true) => (match_name(&q, path)?.0, Vec::new()),
                (None, true) => return None,
                _ => match match_name(&q, &a.name_lc) {
                    Some(m) => m,
                    None if a.extra_lc.contains(&qs) => (150, Vec::new()),
                    None => return None,
                },
            };
            let bonus = (history.count(&a.id) as i32 * 15).min(150);
            Some((score + bonus - a.penalty, Hit { item: i, idx }))
        })
        .collect();
    hits.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.item.cmp(&b.1.item)));
    hits.into_iter().take(limit).map(|(_, h)| h).collect()
}

/// Eşleşen harfleri temanın accent rengiyle (yoksa altı çizili) boyayan Pango markup.
pub fn highlight(name: &str, idx: &[usize], accent: Option<&str>) -> String {
    let open = match accent {
        Some(a) => format!("<span foreground=\"{a}\">"),
        None => "<span underline=\"single\">".to_string(),
    };
    let mut out = String::new();
    for (i, c) in name.chars().enumerate() {
        let esc = glib::markup_escape_text(&c.to_string());
        if idx.contains(&i) {
            out.push_str(&format!("{open}{esc}</span>"));
        } else {
            out.push_str(&esc);
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Geçmiş: sık açılan uygulama ve klasörler üste çıksın
// ---------------------------------------------------------------------------

pub struct History {
    counts: HashMap<String, u32>,
}

fn history_path() -> PathBuf {
    glib::user_cache_dir().join("jestart/history")
}

impl History {
    pub fn load() -> History {
        let counts = std::fs::read_to_string(history_path())
            .unwrap_or_default()
            .lines()
            .filter_map(|l| {
                let (id, n) = l.split_once('\t')?;
                Some((id.to_string(), n.parse().ok()?))
            })
            .collect();
        History { counts }
    }

    pub fn count(&self, id: &str) -> u32 {
        self.counts.get(id).copied().unwrap_or(0)
    }

    pub fn bump(&mut self, id: &str) {
        *self.counts.entry(id.to_string()).or_insert(0) += 1;
        let path = history_path();
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let body: String = self.counts.iter().map(|(k, v)| format!("{k}\t{v}\n")).collect();
        let _ = std::fs::write(path, body);
    }
}

// ---------------------------------------------------------------------------
// Başlatma
// ---------------------------------------------------------------------------

/// Öğeyi açar. Klasörler: `file_manager` verildiyse `<file_manager> <yol>`,
/// verilmediyse sistemin inode/directory varsayılanı (xdg-mime).
/// Uygulamalar: Terminal=true ise ve terminal verildiyse `<terminal> -e sh -c <cmd>`,
/// değilse GIO başlatır.
pub fn launch(item: &Item, ctx: &gio::AppLaunchContext, terminal: Option<&str>, file_manager: Option<&str>) {
    let info = match &item.kind {
        Kind::App(info) => info,
        Kind::Folder { path, .. } => {
            if let Some(fm) = file_manager {
                let mut parts = fm.split_whitespace();
                if let Some(bin) = parts.next() {
                    if let Err(e) = std::process::Command::new(bin).args(parts).arg(path).spawn() {
                        eprintln!("jestart: {fm}: {e}");
                    }
                }
            } else {
                let uri = gio::File::for_path(path).uri();
                if let Err(e) = gio::AppInfo::launch_default_for_uri(&uri, Some(ctx)) {
                    eprintln!("jestart: {} açılamadı: {e}", path.display());
                }
            }
            return;
        }
    };
    if let (true, Some(term)) = (info.boolean("Terminal"), terminal) {
        // Exec satırındaki %u %F gibi alan kodlarını temizle, terminalde aç
        let cmd = info
            .commandline()
            .map(|c| c.to_string_lossy().to_string())
            .unwrap_or_default();
        let cmd: String = cmd
            .split_whitespace()
            .filter(|t| !(t.len() == 2 && t.starts_with('%')))
            .collect::<Vec<_>>()
            .join(" ");
        let mut parts = term.split_whitespace();
        let Some(bin) = parts.next() else { return };
        let _ = std::process::Command::new(bin)
            .args(parts)
            .arg("-e")
            .arg("sh")
            .arg("-c")
            .arg(cmd)
            .spawn();
        return;
    }
    if let Err(e) = info.launch(&[], Some(ctx)) {
        eprintln!("jestart: {} açılamadı: {e}", item.name);
    }
}
