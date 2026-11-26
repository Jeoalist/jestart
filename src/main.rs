//! jestart: GTK temasına uyan, yazdıkça büyüyen uygulama başlatıcı.
//!
//! Açılışta sadece arama kutusu görünür; bir şey yazınca sonuçlar aşağı doğru açılır.
//! Açıkken tekrar çalıştırılırsa pencereyi kapatır (toggle).

mod apps;
mod config;
mod folders;
mod theme;

use apps::{Hit, History, Item, Kind};
use config::Config;
use gtk::prelude::*;
use gtk::{gdk, gio, glib};
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use std::cell::RefCell;
use std::rc::Rc;

const APP_ID: &str = "io.github.Jeoalist.jestart";
/// .launcher CSS margin'i (gölgenin çizilebilmesi için pencere içi boşluk)
const SHADOW_PAD: i32 = 24;

struct State {
    items: Vec<Item>,
    history: History,
    hits: Vec<Hit>,
    accent: Option<String>,
}

fn main() -> glib::ExitCode {
    let cfg = Rc::new(Config::load());
    let app = gtk::Application::builder().application_id(APP_ID).build();
    app.connect_activate(move |app| {
        // İkinci çağrı birincil örneği tetikler: pencere açıksa kapat
        if let Some(win) = app.active_window() {
            close_animated(&win, cfg.animation_duration);
            return;
        }
        build_ui(app, cfg.clone());
    });
    // Argümanları kendimiz işledik, GApplication'a verme
    app.run_with_args::<&str>(&[])
}

fn build_ui(app: &gtk::Application, cfg: Rc<Config>) {
    let display = gdk::Display::default().expect("no display");
    theme::install(&display, &cfg);

    let window = gtk::ApplicationWindow::builder()
        .application(app)
        .title("jestart")
        .decorated(false)
        .resizable(false)
        .css_classes(["jestart"])
        .build();

    if gtk4_layer_shell::is_supported() {
        window.init_layer_shell();
        window.set_namespace(Some("jestart"));
        window.set_layer(Layer::Overlay);
        window.set_keyboard_mode(KeyboardMode::Exclusive);
        window.set_anchor(Edge::Top, true);
        window.set_margin(Edge::Top, (cfg.margin_top - SHADOW_PAD).max(0));
        window.set_exclusive_zone(-1);
    } else {
        eprintln!("jestart: compositor does not support wlr-layer-shell, using a normal window");
    }

    // --- Arayüz -----------------------------------------------------------
    let root = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .width_request(cfg.width)
        .css_classes(["launcher"])
        .build();
    let bg = gtk::Box::builder().css_classes(["background", "launcher-bg"]).build();
    bg.set_opacity(cfg.background_opacity);
    root.set_opacity(cfg.content_opacity);
    let wrap = gtk::Overlay::builder().css_classes(["launcher-wrap"]).build();
    wrap.set_child(Some(&bg));
    wrap.add_overlay(&root);
    wrap.set_measure_overlay(&root, true);

    let search_row = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    let icon = gtk::Image::builder()
        .icon_name("system-search-symbolic")
        .pixel_size(18)
        .css_classes(["search-icon"])
        .build();
    let entry = gtk::Entry::builder()
        .placeholder_text(cfg.placeholder.as_str())
        .hexpand(true)
        .css_classes(["search"])
        .build();
    search_row.append(&icon);
    search_row.append(&entry);

    let sep = gtk::Box::builder().css_classes(["sep"]).build();
    let list = gtk::ListBox::builder()
        .selection_mode(gtk::SelectionMode::Browse)
        .css_classes(["results"])
        .visible(false)
        .build();
    let empty = gtk::Label::builder()
        .label("No results")
        .xalign(0.0)
        .css_classes(["empty", "dim-label"])
        .visible(false)
        .build();

    // Sonuç alanı aşağı doğru kayarak açılır/kapanır
    let results = gtk::Box::new(gtk::Orientation::Vertical, 0);
    results.append(&sep);
    results.append(&list);
    results.append(&empty);
    let revealer = gtk::Revealer::builder()
        .transition_type(gtk::RevealerTransitionType::SlideDown)
        .transition_duration(cfg.animation_duration)
        .child(&results)
        .build();
    {
        // Kapanma animasyonu bitince pencere de küçülsün
        let window = window.clone();
        revealer.connect_child_revealed_notify(move |_| window.set_default_size(-1, -1));
    }

    root.append(&search_row);
    root.append(&revealer);
    window.set_child(Some(&wrap));

    let state = Rc::new(RefCell::new(State {
        items: apps::load_apps(),
        history: History::load(),
        hits: Vec::new(),
        accent: theme::accent_hex(&root),
    }));

    // --- Arama ------------------------------------------------------------
    {
        let state = state.clone();
        let cfg = cfg.clone();
        let (list, empty, revealer, window) =
            (list.clone(), empty.clone(), revealer.clone(), window.clone());
        entry.connect_changed(move |e| {
            let query = e.text();
            let mut st = state.borrow_mut();
            st.hits = apps::search(&st.items, &st.history, &query, cfg.lines);

            if query.trim().is_empty() {
                // Satırları silme: kapanırken kaybolmasınlar, sadece kaysınlar
                revealer.set_reveal_child(false);
                return;
            }

            list.remove_all();
            for hit in &st.hits {
                list.append(&make_row(&st.items[hit.item], hit, st.accent.as_deref(), &cfg));
            }
            if let Some(first) = list.row_at_index(0) {
                list.select_row(Some(&first));
            }

            let has = !st.hits.is_empty();
            list.set_visible(has);
            empty.set_visible(!has);
            revealer.set_reveal_child(true);
            // İçerik küçülünce pencere de küçülsün
            window.set_default_size(-1, -1);
        });
    }

    // --- Başlatma ---------------------------------------------------------
    let launch_row = {
        let state = state.clone();
        let window = window.clone();
        let cfg = cfg.clone();
        Rc::new(move |row: Option<gtk::ListBoxRow>| {
            let Some(row) = row else { return };
            let Ok(idx) = usize::try_from(row.index()) else { return };
            let mut st = state.borrow_mut();
            let Some(item_idx) = st.hits.get(idx).map(|h| h.item) else { return };
            let ctx = WidgetExt::display(&window).app_launch_context();
            apps::launch(
                &st.items[item_idx],
                ctx.upcast_ref::<gio::AppLaunchContext>(),
                cfg.terminal.as_deref(),
                cfg.file_manager.as_deref(),
            );
            let id = st.items[item_idx].id.clone();
            st.history.bump(&id);
            drop(st);
            close_animated(&window, cfg.animation_duration);
        })
    };
    {
        let list = list.clone();
        let launch_row = launch_row.clone();
        entry.connect_activate(move |_| launch_row(list.selected_row()));
    }
    list.connect_row_activated(move |_, row| launch_row(Some(row.clone())));

    // --- Klavye -----------------------------------------------------------
    let keys = gtk::EventControllerKey::new();
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    {
        let (window, list, entry, cfg) = (window.clone(), list.clone(), entry.clone(), cfg.clone());
        keys.connect_key_pressed(move |_, key, _, mods| {
            let ctrl = mods.contains(gdk::ModifierType::CONTROL_MASK);
            let step = match key {
                gdk::Key::Escape => {
                    close_animated(&window, cfg.animation_duration);
                    return glib::Propagation::Stop;
                }
                gdk::Key::Down | gdk::Key::Tab => 1,
                gdk::Key::Up | gdk::Key::ISO_Left_Tab => -1,
                gdk::Key::j | gdk::Key::n if ctrl => 1,
                gdk::Key::k | gdk::Key::p if ctrl => -1,
                _ => return glib::Propagation::Proceed,
            };
            move_selection(&list, step);
            entry.grab_focus_without_selecting();
            glib::Propagation::Stop
        });
    }
    window.add_controller(keys);

    window.present();
    entry.grab_focus();
    if !cfg.query.is_empty() {
        entry.set_text(&cfg.query);
        entry.set_position(-1);
    }

    // --- Klasörler (arka planda taranır, pencere beklemez) ----------------
    if cfg.folders {
        let opts = folders::FolderOptions {
            roots: cfg.folder_roots.clone(),
            depth: cfg.folder_depth,
            exclude: cfg.folder_exclude.clone(),
            max: cfg.folder_max,
        };
        let (state, entry) = (state.clone(), entry.clone());
        glib::spawn_future_local(async move {
            let Ok(found) = gio::spawn_blocking(move || folders::scan(opts)).await else { return };
            state.borrow_mut().items.extend(apps::folder_items(found));
            // Tarama bitmeden yazılmışsa sonuçları yenile
            if !entry.text().is_empty() {
                entry.emit_by_name::<()>("changed", &[]);
            }
        });
    }
}

/// Kapanış animasyonunu oynatıp pencereyi kapatır (0 ms: hemen kapatır).
fn close_animated(win: &impl IsA<gtk::Window>, ms: u32) {
    let win = win.as_ref().clone();
    let Some(child) = win.child() else {
        win.close();
        return;
    };
    if child.has_css_class("closing") {
        return;
    }
    if ms == 0 {
        win.close();
        return;
    }
    child.add_css_class("closing");
    child.set_sensitive(false);
    glib::timeout_add_local_once(
        std::time::Duration::from_millis((ms as f64 * 0.7) as u64),
        move || win.close(),
    );
}

fn move_selection(list: &gtk::ListBox, step: i32) {
    let mut n = 0;
    while list.row_at_index(n).is_some() {
        n += 1;
    }
    if n == 0 {
        return;
    }
    let cur = list.selected_row().map(|r| r.index()).unwrap_or(0);
    if let Some(row) = list.row_at_index((cur + step).rem_euclid(n)) {
        list.select_row(Some(&row));
    }
}

fn make_row(app: &Item, hit: &Hit, accent: Option<&str>, cfg: &Config) -> gtk::ListBoxRow {
    let hbox = gtk::Box::new(gtk::Orientation::Horizontal, 12);

    if cfg.icons {
        let image = match &app.kind {
            Kind::App(info) => match info.icon() {
                Some(gicon) => gtk::Image::from_gicon(&gicon),
                None => gtk::Image::from_icon_name("application-x-executable"),
            },
            Kind::Folder { icon, .. } => {
                // Temada özel ikon (folder-download vb.) yoksa düz klasör ikonu
                let theme = gtk::IconTheme::for_display(&gdk::Display::default().unwrap());
                gtk::Image::from_icon_name(if theme.has_icon(icon) { icon } else { "folder" })
            }
        };
        image.set_pixel_size(cfg.icon_size);
        hbox.append(&image);
    }

    let texts = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .hexpand(true)
        .valign(gtk::Align::Center)
        .build();
    texts.append(
        &gtk::Label::builder()
            .use_markup(true)
            .label(apps::highlight(&app.name, &hit.idx, accent))
            .xalign(0.0)
            .ellipsize(gtk::pango::EllipsizeMode::End)
            // Doğal genişlik isteme: pencere `width`'te kalsın, sığmayan kısım "…" olsun
            .max_width_chars(1)
            .css_classes(["app-name"])
            .build(),
    );
    if cfg.show_desc && !app.desc.is_empty() {
        texts.append(
            &gtk::Label::builder()
                .label(app.desc.as_str())
                .xalign(0.0)
                // Klasör yolları ortadan kısalsın: ~/Ders…/SPSS örnekleri
                .ellipsize(match app.kind {
                    Kind::Folder { .. } => gtk::pango::EllipsizeMode::Middle,
                    Kind::App(_) => gtk::pango::EllipsizeMode::End,
                })
                .max_width_chars(1)
                .css_classes(["app-desc", "dim-label"])
                .build(),
        );
    }

    hbox.append(&texts);
    gtk::ListBoxRow::builder().child(&hbox).build()
}
