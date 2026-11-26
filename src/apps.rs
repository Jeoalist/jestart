//! Uygulama listesi, bulanık arama (fuzzy) ve kullanım geçmişi.

use gio_unix::DesktopAppInfo;
use gtk::gio;
use gtk::gio::prelude::*;
use gtk::glib;
use std::collections::HashMap;
use std::path::PathBuf;

pub struct App {
    pub info: DesktopAppInfo,
    pub id: String,
    pub name: String,
    pub desc: String,
    name_lc: Vec<char>,
    extra_lc: String,
}

pub fn load_apps() -> Vec<App> {
    let mut seen = std::collections::HashSet::new();
    let mut apps: Vec<App> = gio::AppInfo::all()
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
            Some(App {
                name_lc: name.to_lowercase().chars().collect(),
                info,
                id,
                name,
                desc,
                extra_lc,
            })
        })
        .collect();
    apps.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    apps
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
    pub app: usize,
    pub idx: Vec<usize>,
}

pub fn search(apps: &[App], history: &History, query: &str, limit: usize) -> Vec<Hit> {
    let q: Vec<char> = query.trim().to_lowercase().chars().collect();
    if q.is_empty() {
        return Vec::new();
    }
    let qs: String = q.iter().collect();
    let mut hits: Vec<(i32, Hit)> = apps
        .iter()
        .enumerate()
        .filter_map(|(i, a)| {
            let (score, idx) = match match_name(&q, &a.name_lc) {
                Some(m) => m,
                None if a.extra_lc.contains(&qs) => (150, Vec::new()),
                None => return None,
            };
            let bonus = (history.count(&a.id) as i32 * 15).min(150);
            Some((score + bonus, Hit { app: i, idx }))
        })
        .collect();
    hits.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.app.cmp(&b.1.app)));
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
// Geçmiş: sık açılan uygulamalar üste çıksın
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

/// Terminal=true uygulamaları: terminal verildiyse `<terminal> -e sh -c <cmd>`,
/// verilmediyse GIO kendi terminal seçimini yapar.
pub fn launch(app: &App, ctx: &gio::AppLaunchContext, terminal: Option<&str>) {
    if let (true, Some(term)) = (app.info.boolean("Terminal"), terminal) {
        // Exec satırındaki %u %F gibi alan kodlarını temizle, terminalde aç
        let cmd = app
            .info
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
    if let Err(e) = app.info.launch(&[], Some(ctx)) {
        eprintln!("jestart: {} açılamadı: {e}", app.name);
    }
}
