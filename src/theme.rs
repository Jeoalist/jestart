//! Görünüm: renkleri, fontu ve ikonları o an aktif GTK teması belirler.
//! Burada sadece şekil (yuvarlak köşe, boşluk, gölge) tanımlanır; renk sabitlenmez.

use gtk::prelude::*;

use crate::config::Config;

const BASE_CSS: &str = r#"
window.jestart {
    background: none;
    background-color: transparent;
    box-shadow: none;
}

.launcher-wrap {
    margin: 24px;
}

/* Arka plan ayrı katman: .background sınıfı temanın pencere rengini verir,
   background-opacity bu katmana, icon-text-opacity içeriğe ayrı uygulanır. */
.launcher-bg {
    border: 1px solid alpha(currentColor, 0.12);
    box-shadow: 0 14px 32px rgba(0, 0, 0, 0.45);
}

.launcher {
    padding: 12px 16px;
}

.search-icon {
    opacity: 0.75;
    margin: 0 8px 0 4px;
}

entry.search,
entry.search:focus,
entry.search:focus-within {
    background: none;
    border: none;
    outline: none;
    box-shadow: none;
    min-height: 34px;
    padding: 0;
}

entry.search text {
    font-size: 1.15em;
    font-weight: 600;
}

.sep {
    min-height: 1px;
    background-color: alpha(currentColor, 0.1);
    margin: 10px 0 8px 0;
}

list.results,
list.results row {
    background: none;
}

list.results row {
    padding: 6px 10px;
    margin: 1px 0;
    outline: none;
}

list.results row:hover:not(:selected) {
    background-color: alpha(currentColor, 0.06);
}

/* Odak arama kutusunda kaldığı için bazı temalar seçili satırı boyamıyor */
list.results row:selected {
    background-color: alpha(currentColor, 0.12);
    color: inherit;
}

.app-name {
    font-weight: 700;
}

.app-desc {
    font-size: 0.85em;
}

.empty {
    padding: 6px 2px 2px 2px;
}
"#;

fn css(cfg: &Config) -> String {
    let mut css = BASE_CSS.to_string();
    css.push_str(&format!(".launcher-bg {{ border-radius: {}px; }}\n", cfg.radius));
    // Satır köşeleri dış köşeyle orantılı kalsın
    css.push_str(&format!(
        "list.results row {{ border-radius: {}px; }}\n",
        (cfg.radius as f64 * 0.55).round()
    ));
    css.push_str(&animation_css(cfg.animation_duration));
    if let Some(size) = cfg.font_size {
        css.push_str(&format!("window.jestart {{ font-size: {size}pt; }}\n"));
    }
    css
}

/// Açılış/kapanış ve satır geçişleri. 0 ms: temanın geçişleri de kapatılır.
fn animation_css(ms: u32) -> String {
    if ms == 0 {
        return "list.results row { transition: none; }\n".into();
    }
    let out = (ms as f64 * 0.7).round();
    let row = (ms as f64 * 0.6).round();
    format!(
        r#"
@keyframes jestart-in {{
    from {{ opacity: 0; transform: translateY(-12px) scale(0.97); }}
    to   {{ opacity: 1; transform: none; }}
}}
@keyframes jestart-out {{
    from {{ opacity: 1; transform: none; }}
    to   {{ opacity: 0; transform: translateY(-12px) scale(0.97); }}
}}
.launcher-wrap {{
    animation: jestart-in {ms}ms cubic-bezier(0.16, 1, 0.3, 1);
}}
.launcher-wrap.closing {{
    animation: jestart-out {out}ms cubic-bezier(0.7, 0, 0.84, 0) forwards;
}}
list.results row {{
    transition: background-color {row}ms ease-out;
}}
"#
    )
}

pub fn install(display: &gtk::gdk::Display, cfg: &Config) {
    let provider = gtk::CssProvider::new();
    provider.load_from_string(&css(cfg));
    // Birçok tema ~/.config/gtk-4.0/gtk.css'e (USER önceliği) kurulur; arama kutusunun
    // çerçevesini sıfırlayabilmek için onun bir tık üstünde olmalıyız. Burada renk
    // tanımlanmadığı için temanın renkleri yine geçerli kalır.
    gtk::style_context_add_provider_for_display(
        display,
        &provider,
        gtk::STYLE_PROVIDER_PRIORITY_USER + 1,
    );

    // Kullanıcı özelleştirmesi: ~/.config/jestart/style.css (en yüksek öncelik)
    let user_css = gtk::glib::user_config_dir().join("jestart/style.css");
    if user_css.is_file() {
        let user = gtk::CssProvider::new();
        user.load_from_path(&user_css);
        gtk::style_context_add_provider_for_display(
            display,
            &user,
            gtk::STYLE_PROVIDER_PRIORITY_USER + 2,
        );
    }
}

/// Temanın vurgu (accent) rengini `.accent` sınıflı bir etiketten okur.
/// Tema bu sınıfı tanımlamıyorsa None döner (eşleşmeler yalnızca kalın gösterilir).
pub fn accent_hex(parent: &impl IsA<gtk::Widget>) -> Option<String> {
    let normal = gtk::Label::new(None);
    let probe = gtk::Label::builder().css_classes(["accent"]).build();
    let holder = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    holder.append(&normal);
    holder.append(&probe);
    holder.set_parent(parent);
    let (a, n) = (probe.color(), normal.color());
    holder.unparent();
    if (a.red() - n.red()).abs() + (a.green() - n.green()).abs() + (a.blue() - n.blue()).abs() < 0.05 {
        return None;
    }
    let c = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    Some(format!("#{:02x}{:02x}{:02x}", c(a.red()), c(a.green()), c(a.blue())))
}
