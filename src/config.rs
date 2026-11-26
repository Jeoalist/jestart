//! Ayarlar: önce ~/.config/jestart/config.ini, sonra komut satırı (CLI dosyayı ezer).

use std::path::PathBuf;

pub struct Config {
    pub width: i32,
    pub lines: usize,
    pub margin_top: i32,
    pub icons: bool,
    pub icon_size: i32,
    pub show_desc: bool,
    pub background_opacity: f64,
    pub content_opacity: f64,
    pub radius: i32,
    pub font_size: Option<f64>,
    pub placeholder: String,
    pub terminal: Option<String>,
    pub query: String,
    pub folders: bool,
    pub folder_depth: usize,
    pub folder_roots: Vec<PathBuf>,
    pub folder_exclude: Vec<String>,
    pub folder_max: usize,
    pub file_manager: Option<String>,
    pub animation_duration: u32,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            width: 520,
            lines: 8,
            margin_top: 160,
            icons: true,
            icon_size: 30,
            show_desc: true,
            background_opacity: 1.0,
            content_opacity: 1.0,
            radius: 22,
            font_size: None,
            placeholder: "Search applications…".into(),
            terminal: std::env::var("TERMINAL").ok().filter(|t| !t.is_empty()),
            query: String::new(),
            folders: true,
            folder_depth: 4,
            folder_roots: vec![gtk::glib::home_dir()],
            folder_exclude: ["node_modules", "target", "__pycache__", "venv", "site-packages"]
                .map(String::from)
                .to_vec(),
            folder_max: 20000,
            file_manager: None,
            animation_duration: 180,
        }
    }
}

const HELP: &str = "\
jestart — GTK4 application launcher that follows your GTK theme

USAGE:
    jestart [OPTIONS]

Running it again while open closes the window (toggle).
Settings are read from ~/.config/jestart/config.ini (see README);
command line options override the file.

OPTIONS:
    -c, --config <FILE>       use this config file instead of the default
    -w, --width <PX>          window width in pixels (default: 520)
    -l, --lines <N>           max number of results (default: 8)
    -m, --margin-top <PX>     distance from the top of the screen (default: 160)
        --icons <yes|no>      show application icons (default: yes)
        --icon-size <PX>      application icon size (default: 30)
        --show-desc <yes|no>  show the description line (default: yes)
        --background-opacity <0..1>
                              background opacity (default: 1.0)
        --icon-text-opacity <0..1>
                              opacity of app icons and text (default: 1.0)
        --radius <PX>         corner radius (default: 22)
        --font-size <PT>      font size (default: from GTK theme)
        --animation-duration <MS>
                              animation length in ms, 0 = off (default: 180)
    -p, --placeholder <TEXT>  placeholder text in the search box
    -t, --terminal <CMD>      terminal for Terminal=true apps (default: $TERMINAL,
                              otherwise GIO picks one)
    -q, --query <TEXT>        start with this text in the search box
        --folders <yes|no>    also search folders (default: yes)
        --folder-depth <N>    how many levels deep to scan (default: 4)
        --folder-roots <DIRS> comma separated dirs to scan (default: ~)
        --folder-exclude <NAMES>
                              comma separated folder names to skip
        --folder-max <N>      stop after this many folders (default: 20000)
        --file-manager <CMD>  open folders with this (default: system default
                              for inode/directory)
    -h, --help                show this help
    -V, --version             show version

KEYS:
    Enter            launch selected app
    Up/Down, Tab     move selection (also Ctrl+J/K, Ctrl+N/P)
    Esc              close
";

fn die(msg: String) -> ! {
    eprintln!("jestart: {msg}");
    std::process::exit(2);
}

fn parse_bool(key: &str, v: &str) -> Result<bool, String> {
    match v.to_ascii_lowercase().as_str() {
        "yes" | "true" | "on" | "1" => Ok(true),
        "no" | "false" | "off" | "0" => Ok(false),
        _ => Err(format!("{key}: '{v}' is not yes/no")),
    }
}

fn parse_num<T: std::str::FromStr>(key: &str, v: &str) -> Result<T, String> {
    v.parse().map_err(|_| format!("{key}: '{v}' is not a number"))
}

fn unquote(v: &str) -> &str {
    let v = v.trim();
    if v.len() >= 2 && (v.starts_with('"') && v.ends_with('"') || v.starts_with('\'') && v.ends_with('\'')) {
        &v[1..v.len() - 1]
    } else {
        v
    }
}

fn split_list(v: &str) -> impl Iterator<Item = String> + '_ {
    v.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

fn expand_home(p: &str) -> PathBuf {
    let home = gtk::glib::home_dir();
    if p == "~" {
        home
    } else if let Some(rest) = p.strip_prefix("~/") {
        home.join(rest)
    } else {
        PathBuf::from(p)
    }
}

pub fn default_path() -> PathBuf {
    gtk::glib::user_config_dir().join("jestart/config.ini")
}

impl Config {
    /// Tek bir ayarı uygular. `key` tiresiz, uzun isimdir (ör. "icon-size").
    fn set(&mut self, key: &str, v: &str) -> Result<(), String> {
        match key {
            "width" => self.width = parse_num(key, v)?,
            "lines" => self.lines = parse_num::<usize>(key, v)?.max(1),
            "margin-top" => self.margin_top = parse_num(key, v)?,
            "icons" => self.icons = parse_bool(key, v)?,
            "icon-size" => self.icon_size = parse_num(key, v)?,
            "show-desc" => self.show_desc = parse_bool(key, v)?,
            // "opacity": ilk sürümle uyumluluk için eski isim
            "background-opacity" | "opacity" => {
                self.background_opacity = parse_num::<f64>(key, v)?.clamp(0.0, 1.0)
            }
            "icon-text-opacity" => self.content_opacity = parse_num::<f64>(key, v)?.clamp(0.0, 1.0),
            "radius" => self.radius = parse_num::<i32>(key, v)?.max(0),
            "font-size" => self.font_size = Some(parse_num(key, v)?),
            "placeholder" => self.placeholder = v.to_string(),
            "terminal" => self.terminal = Some(v.to_string()).filter(|t| !t.is_empty()),
            "query" => self.query = v.to_string(),
            "animation-duration" => self.animation_duration = parse_num(key, v)?,
            "folders" => self.folders = parse_bool(key, v)?,
            "folder-depth" => self.folder_depth = parse_num(key, v)?,
            "folder-roots" => self.folder_roots = split_list(v).map(|d| expand_home(&d)).collect(),
            "folder-exclude" => self.folder_exclude = split_list(v).collect(),
            "folder-max" => self.folder_max = parse_num(key, v)?,
            "file-manager" => self.file_manager = Some(v.to_string()).filter(|t| !t.is_empty()),
            _ => return Err(format!("unknown option '{key}'")),
        }
        Ok(())
    }

    fn load_file(&mut self, path: &PathBuf, required: bool) {
        let text = match std::fs::read_to_string(path) {
            Ok(t) => t,
            Err(e) if required => die(format!("{}: {e}", path.display())),
            Err(_) => return,
        };
        for (n, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') || line.starts_with(';') || line.starts_with('[') {
                continue;
            }
            let Some((k, v)) = line.split_once('=') else {
                eprintln!("jestart: {}:{}: expected key=value", path.display(), n + 1);
                continue;
            };
            // Satır sonu yorumu: "width = 520   # piksel"
            let v = match v.find(" #").or_else(|| v.find("\t#")) {
                Some(i) => &v[..i],
                None => v,
            };
            if let Err(e) = self.set(k.trim(), unquote(v)) {
                eprintln!("jestart: {}:{}: {e}", path.display(), n + 1);
            }
        }
    }

    pub fn load() -> Config {
        let args: Vec<String> = std::env::args().skip(1).collect();

        // --config önce bulunmalı ki dosya, diğer CLI seçeneklerinden önce okunsun
        let mut custom = None;
        for (i, a) in args.iter().enumerate() {
            if let Some(v) = a.strip_prefix("--config=") {
                custom = Some(PathBuf::from(v));
            } else if a == "-c" || a == "--config" {
                custom = Some(PathBuf::from(args.get(i + 1).unwrap_or_else(|| die(format!("{a} needs a value")))));
            }
        }

        let mut c = Config::default();
        match custom {
            Some(p) => c.load_file(&p, true),
            None => c.load_file(&default_path(), false),
        }

        let mut it = args.into_iter();
        while let Some(arg) = it.next() {
            let (flag, inline) = match arg.split_once('=') {
                Some((k, v)) if k.starts_with("--") => (k.to_string(), Some(v.to_string())),
                _ => (arg.clone(), None),
            };
            let key = match flag.as_str() {
                "-h" | "--help" => {
                    print!("{HELP}");
                    std::process::exit(0);
                }
                "-V" | "--version" => {
                    println!("jestart {}", env!("CARGO_PKG_VERSION"));
                    std::process::exit(0);
                }
                "-c" | "--config" => {
                    if inline.is_none() {
                        it.next();
                    }
                    continue;
                }
                "--no-desc" => {
                    c.show_desc = false;
                    continue;
                }
                "--no-folders" => {
                    c.folders = false;
                    continue;
                }
                "--no-icons" => {
                    c.icons = false;
                    continue;
                }
                "-w" => "width",
                "-l" => "lines",
                "-m" => "margin-top",
                "-p" => "placeholder",
                "-t" => "terminal",
                "-q" => "query",
                f if f.starts_with("--") => &f[2..],
                f => die(format!("unknown option '{f}' (see --help)")),
            }
            .to_string();
            let v = inline
                .or_else(|| it.next())
                .unwrap_or_else(|| die(format!("{flag} needs a value")));
            if let Err(e) = c.set(&key, &v) {
                die(format!("{e} (see --help)"));
            }
        }
        c
    }
}
