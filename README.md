<picture align="right">
  <source media="(prefers-color-scheme: dark)" srcset="assets/AI-X-dark.svg">
  <img align="right" src="assets/AI-X-light.svg" alt="AI:X — AI made" height="48">
</picture>

# jestart

A small application launcher for Wayland, written in Rust with GTK4 and
[gtk4-layer-shell](https://github.com/wmww/gtk4-layer-shell).

- **Starts as just a search box.** No list is shown until you type, and the
  window grows downward with the results and shrinks back when they go away.
- **Follows your GTK theme.** Colors, fonts and icons come from whatever GTK4
  theme is active (including themes installed to `~/.config/gtk-4.0/gtk.css`).
  The launcher itself only defines shape: rounded corners, spacing and a shadow.
- **Fuzzy search** over names, generic names, keywords and executables, with
  matched letters highlighted in the theme's accent color.
- **Finds folders too.** Folders in your home directory show up next to apps
  and open in your file manager. Type a path like `dev/proj` or `~/Doc` to
  search full paths. Scanning runs in the background each time the launcher
  opens (a few milliseconds for a typical home), nothing stays running.
- **Learns what you use:** frequently opened apps and folders rank higher.
- **Toggle:** running it again while it is open closes it, so one keybinding
  opens and closes it.

## Requirements

- A Wayland compositor with `wlr-layer-shell` (Hyprland, Sway, niri, river,
  Wayfire, KDE Plasma, …). Without it, a normal window is used.
- GTK ≥ 4.12 and gtk4-layer-shell ≥ 1.0
- To build from source: their development files and Rust (stable)

Development packages (only needed to build from source):

| Distro        | Packages                                  |
|---------------|-------------------------------------------|
| Arch          | `gtk4 gtk4-layer-shell`                   |
| Fedora        | `gtk4-devel gtk4-layer-shell-devel`       |
| Debian/Ubuntu | `libgtk-4-dev libgtk4-layer-shell-dev`    |

## Install

### Prebuilt binary (x86_64)

Download the latest `jestart-*-x86_64-linux.tar.gz` from
[Releases](https://github.com/Jeoalist/jestart/releases/latest). It needs
**glibc ≥ 2.39** (Arch, Fedora 40+, Ubuntu 24.04+, Debian 13+) and the GTK
runtime libraries:

| Distro        | Runtime packages                          |
|---------------|-------------------------------------------|
| Arch          | `gtk4 gtk4-layer-shell`                   |
| Fedora        | `gtk4 gtk4-layer-shell`                   |
| Debian/Ubuntu | `libgtk-4-1 libgtk4-layer-shell0`         |

```sh
VERSION=v0.1.0
curl -LO https://github.com/Jeoalist/jestart/releases/download/$VERSION/jestart-$VERSION-x86_64-linux.tar.gz
tar xzf jestart-$VERSION-x86_64-linux.tar.gz
install -Dm755 jestart-$VERSION-x86_64-linux/jestart ~/.local/bin/jestart

# optional: start from the example config
mkdir -p ~/.config/jestart
cp jestart-$VERSION-x86_64-linux/config.example.ini ~/.config/jestart/config.ini
```

Make sure `~/.local/bin` is in your `PATH` (or use the full path in your
keybinding).

### From source

Needs the development packages from [Requirements](#requirements) and Rust:

```sh
git clone https://github.com/Jeoalist/jestart
cd jestart
cargo install --path .
```

This puts `jestart` in `~/.cargo/bin`. Use this on systems with an older glibc.

## Usage

Bind it to a key in your compositor:

```ini
# Hyprland (hyprland.conf)
bind = SUPER, R, exec, jestart

# Sway (config)
bindsym $mod+r exec jestart
```

| Key                              | Action               |
|----------------------------------|----------------------|
| `Enter`                          | launch selected app  |
| `↑` `↓`, `Tab`, `Ctrl+J/K/N/P`   | move selection       |
| `Esc`                            | close                |

### Configuration

Settings live in `~/.config/jestart/config.ini`. Every key is optional; see
[`config.example.ini`](config.example.ini) for all of them:

```ini
width = 520            # pixels
margin-top = 160       # distance from the top of the screen
lines = 8              # max number of results
radius = 22            # corner radius in pixels
background-opacity = 0.85  # background, 0.0 (clear) .. 1.0 (solid)
icon-text-opacity = 1.0    # app icons and text, 0.0 .. 1.0
animation-duration = 180  # ms; smaller = faster, 0 = off
icons = yes            # show application icons
icon-size = 30
show-desc = yes        # description line under the app name
font-size = 11         # points; default comes from your GTK theme
placeholder = Search applications…
terminal = foot        # for Terminal=true apps

folders = yes          # also search folders
folder-depth = 4       # how many levels deep to scan
folder-roots = ~       # comma separated dirs to scan
folder-exclude = node_modules, target, __pycache__, venv, site-packages
folder-max = 20000     # stop scanning after this many folders
file-manager = nemo    # default: system default for inode/directory
```

`animation-duration` controls the open/close animation, the results sliding
down and the row highlight. If your compositor also animates layer surfaces,
you may want to turn that off for jestart (Hyprland:
`layerrule = noanim, jestart`).

Hidden folders (starting with `.`) and symlinks are never scanned. Folders
open with the system default for `inode/directory`
(`xdg-mime query default inode/directory`) unless `file-manager` is set.

Every key also works as a command line option (`--background-opacity 0.8`,
`--icons no`, …), which overrides the file. Other options:

```
-c, --config <FILE>   use another config file
-q, --query <TEXT>    start with this text in the search box
    --no-icons        same as --icons no
    --no-desc         same as --show-desc no
    --no-folders      same as --folders no
```

Apps marked `Terminal=true` are started as `<terminal> -e sh -c <command>`.
Launch history is stored in `~/.cache/jestart/history`.

### Styling

Colors, fonts and icons come from your GTK theme. For anything the config file
does not cover, create `~/.config/jestart/style.css`:

```css
.launcher-bg { border: 2px solid @accent_bg_color; }
list.results row:selected { background-color: @accent_bg_color; }
```

CSS classes: `window.jestart`, `.launcher-bg` (background layer), `.launcher`
(content), `entry.search`, `.search-icon`, `.sep`, `list.results`,
`.app-name`, `.app-desc`, `.empty`.

## License

[MIT](LICENSE)
