# WinPan — Computer Management for Linux

**English** · [Italiano](README.it.md)

[![ko-fi](https://ko-fi.com/img/githubbutton_sm.svg)](https://ko-fi.com/C0C0AJECJ)

People coming from Windows look for **Computer Management** (`compmgmt.msc`) first: devices,
services, event logs, disks, users. Linux has all of that information, but spread across `lspci`,
`systemctl`, `journalctl`, `lsblk` and several different apps. WinPan brings it together in **one
native window with the Windows layout**: console tree on the left, details in the middle, the
**Actions** pane on the right.

| Light theme | Dark theme |
|---|---|
| ![Overview, light theme](docs/screenshots/overview_light.png) | ![Overview, dark theme](docs/screenshots/overview_dark.png) |

The home page sums up the state of the computer: devices without a driver, failed services,
errors in the last 24 hours. Each card takes you straight to the right place.

## What's inside

The tree on the left has the same entries, in the same order, as Windows:

```
Computer Management (Local)
├─ System Tools
│  ├─ Task Scheduler
│  ├─ Event Viewer
│  ├─ Shared Folders
│  ├─ Local Users and Groups  (Users, Groups)
│  ├─ Performance
│  └─ Device Manager
├─ Storage
│  └─ Disk Management
└─ Services and Applications
   └─ Services
```

| Windows | WinPan | Where the data comes from |
|---|---|---|
| Task Scheduler | What the system runs on its own: **systemd timers** (system and yours) and **cron**, with the *Trigger* in plain words ("Every day at 06:00"), next and last run, details pane, **Run now / Enable / Disable** and history in the events | `systemctl show` on timers, `/etc/crontab`, `/etc/cron.d`, `crontab -l` |
| Event Viewer | *System*, *Current boot*, *Kernel*, *Applications (user)* logs; **Critical / Error / Warning / Information / Verbose** levels, filters by period, service and text, preview pane (can be hidden) and *Event Properties* on double-click | journald (`journalctl -o json`) |
| Shared Folders | Folders shared on the network: name, path, type (Windows network/SMB, printers, NFS), access; *Open folder* and *Copy network path* (`\\pc\folder`) | `smb.conf`, `net usershare`, `/etc/exports` |
| Local Users and Groups | Users (full name, *Administrator* / *Standard user*, groups) and Groups explaining what they allow (`sudo`, `docker`, `lpadmin`…). **New user, Set password, Disable, Delete, Administrator on/off, group membership, New group / Delete group** (see below) | `/etc/passwd`, `/etc/group`; changes with `useradd`, `usermod`, `gpasswd`, … through `pkexec` |
| Performance | Live **CPU, memory, disk and network** charts (last 60 seconds), per-core usage and the processes using the most. *Pause* with Space | `/proc` |
| Device Manager | Categories as on Windows, **yellow triangle** on devices without a driver, *Properties* (General / Driver / Details), view *by type* or *by connection*. **Detects hardware changes by itself** (see below) | `sysfs` (the same data udev uses), `pci.ids` / `usb.ids`, monitor EDID |
| Disk Management | Volume table (*Layout, Type, File System, Status, Capacity, Free Space, % Free*) and the graphical disk map with **Unallocated** space; *Open in file manager* | `lsblk --json` |
| Services | *Name, Description, Status, Startup Type*, "Extended" view, **Start / Stop / Restart / Automatic / Disable**, *Properties* with *Dependencies*, search and sorting | systemd over **D-Bus**; changes go through `systemctl` and **polkit** asks for the password when needed |

**Disk Management is read only.** WinPan does not format, partition or mount anything: those
functions simply do not exist in the code.

From *Services* and *Task Scheduler* you can jump to the *Event Viewer* already filtered on that
service, just like when you look for why something does not start on Windows.

### Users and groups

As in Windows, right-click a user (or use the toolbar and the **Actions** pane) to *Set password*,
*Disable account* or *Delete*; *New user…* creates an account with its home folder, optionally as
an administrator. A user's *Properties* change the full name, administrator rights, the disabled
state and the groups the user belongs to; a group's *Properties* add and remove members.

Every change is applied with the standard tools (`useradd`, `usermod`, `gpasswd`, `groupadd`,
`chpasswd`) run as administrator through `pkexec`, so **the desktop asks for the administrator
password once per change**. Passwords are passed on standard input, never on a command line.
To avoid locking yourself out, `root` and the account you are using cannot be deleted, disabled or
lose administrator rights, and system accounts are shown but not changed.

### Hardware change detection

On Windows, in Device Manager, you press "Scan for hardware changes" to check whether a USB stick
or a mouse you just plugged in is seen. WinPan does it by itself every 2 seconds while the page is
open: when a device appears or disappears **the view scrolls to it and the row flashes twice**.
A new device keeps the *New* mark for 30 seconds; a removed one stays **crossed out with a
countdown** ("Removed · disappears in 25 s") and then goes away by itself, or right away with
right-click → *Remove from list now*. The status bar says what changed. If a device changes while
you are on another page, the flash starts when you come back. Both features can be turned off from
the toolbar (✨ *Highlight changes*, ⏱ *Automatic detection*), the **Actions** pane or **View**.

### Toolbar and menus for each page

As in Windows consoles, the toolbar and the **Action** and **View** menus change with the page:
Services has ▶ ⏹ 🔄, Events has the filters and the preview pane, Disk Management the list/map
views, Users the account commands, and so on. The **Actions** pane on the right shows the same
entries, with those of the selected item in a section of their own.

### Columns sized to their content

Table columns are sized on what they contain: the service name is shown in full (up to a
reasonable limit), *Status* and *Startup Type* take only the space of their longest value, and the
least important column (*Description*, *Message*, volume *Status*, *Path*…) grows and shrinks with
the window. When the window is narrow, secondary columns give way first. Columns can still be
resized by dragging their border, and lists do not jump or flicker while their data refreshes.

| Device Manager | Services |
|---|---|
| ![Device Manager](docs/screenshots/devices_light.png) | ![Services](docs/screenshots/services_dark.png) |
| **Event Viewer** | **Disk Management (read only)** |
| ![Event Viewer](docs/screenshots/events_dark.png) | ![Disk Management](docs/screenshots/disks_light.png) |
| **Task Scheduler** | **Performance** |
| ![Task Scheduler](docs/screenshots/sched_light.png) | ![Performance](docs/screenshots/perf_dark.png) |
| **Users** | **Shared Folders** |
| ![Users](docs/screenshots/users_dark.png) | ![Shared Folders](docs/screenshots/shares_light.png) |

> The screenshots use demo mode (see below) because they were taken in a container without
> systemd. Device Manager and Performance show real data.

## Languages

WinPan is in **English** and **Italian**. It follows the desktop language (`LANG`, `LC_MESSAGES`,
`LANGUAGE`) and falls back to English; **View → Language** picks one by hand and is remembered.
`WINPAN_LANG=it` (or `en`) forces a language for one run.

Translations live in `src/i18n/`: every text is written in English in the code inside `tr!("…")`,
and each language is a list of `(English, translation)` pairs. To add a language, copy
`src/i18n/it.rs`, translate the second column and add the language to `Lang` in
`src/i18n/mod.rs`. A test checks that the Italian list covers every text in the code.

## Light and dark theme

WinPan follows the desktop theme (GNOME, KDE, Cinnamon and others, through the XDG portal or
`gsettings`) and switches by itself, without a restart, when you move between light and dark. You
can also force it from **View → Theme** or with the ☀/🌙 toolbar button: the choice is remembered.
Text uses the system font.

## Shortcuts

| Key | Action |
|---|---|
| F5 | Refresh |
| Alt+← / Alt+→ | Back / Forward |
| ↑ / ↓ | Move the selection in Services and Events |
| Enter | Open Properties |
| Double-click | Open Properties (services, devices, events, users, groups) |
| Space | Pause/resume the Performance charts |
| Ctrl + / Ctrl − / Ctrl 0 | Zoom in / out / normal size |
| Right-click | Context menu (Start, Stop, Properties, Set password…) |

## Installation

### Download

The [Releases](https://github.com/Nuked88/winpan/releases/latest) page has WinPan in several
formats, for 64-bit PCs (x86_64) and ARM (aarch64, e.g. Raspberry Pi 4/5). All of them run on
**every distribution with glibc 2.28 or newer**, that is roughly from 2018 on: Ubuntu 20.04+,
Debian 10+, Linux Mint 20+, Fedora 29+, RHEL/Alma/Rocky 8+, openSUSE Leap 15.3+, Arch and
derivatives, Pop!_OS, Zorin, elementary…

| You use | Download | How |
|---|---|---|
| Ubuntu, Debian, Mint, Pop!_OS, Zorin, elementary | `winpan_…_amd64.deb` | Double-click it: the software center installs it |
| Fedora, openSUSE, RHEL, Alma, Rocky | `winpan-….x86_64.rpm` | Double-click it: the software center installs it |
| Any distribution, nothing to install | `WinPan-…-x86_64.AppImage` | Allow executing it (right-click → Properties), then double-click |
| Any distribution, single file | `winpan-…-x86_64-linux` | `chmod +x` it, then run it with `--install` (see below) |

The first time it starts from an AppImage or a single file, WinPan offers to add itself to the
applications menu with one click, no terminal needed.

From a terminal, `--install` does the same:

```bash
chmod +x winpan-*-x86_64-linux
./winpan-*-x86_64-linux --install
```

`--install` copies WinPan to `~/.local/bin` and adds **Computer Management** to the applications
menu with its icon. Add `--system` to install it for every user (it asks for the administrator
password); `--uninstall` removes everything again. Without options the program simply starts,
and *File → Add to the applications menu* does the same as `--install`.

Graphics libraries (OpenGL, X11, Wayland) are loaded at startup from the ones already on the
system, so no extra package is needed.

### Right-click menu of the taskbar (Dash to Panel)

On Windows, right-clicking the Start button (Win+X) opens a menu with *Computer Management*,
*Event Viewer*, *Disk Management*… GNOME with the **Dash to Panel** extension has the same kind
of menu on its applications button. When WinPan is installed (with `--install`, the first-start
offer or the *File* menu) it adds **Computer Management** to that menu, right under
*Disk Management*. `--uninstall` takes it away again and leaves your other entries alone.

### Build from source

You need Rust (https://rustup.rs). Then:

```bash
git clone https://github.com/Nuked88/winpan
cd winpan
cargo build --release
./target/release/winpan
```

For an executable that also runs on older distributions, like the release one:

```bash
cargo install cargo-zigbuild   # also needs zig (pip install ziglang)
cargo zigbuild --release --target x86_64-unknown-linux-gnu.2.28
```

To have it in the applications menu as "Computer Management": `./target/release/winpan --install`.
To build every release package (`.deb`, `.rpm`, AppImage, tarball) see
`packaging/build-packages.sh` and `.github/workflows/release.yml`: pushing a `v*` tag that
matches the version in `Cargo.toml`, or *Actions → Release → Run workflow* with *publish*
ticked, builds them and publishes the release.

Runtime requirements: systemd, `journalctl`, `lsblk` (util-linux), a polkit agent (already part of
GNOME, KDE, Cinnamon, XFCE…) and `pkexec` for account changes. It works on both X11 and Wayland.
No GTK or Qt libraries are needed.

### Title bar

The title bar reads "WinPan - Computer Management" and supports **double-click to
maximize/restore**. On KDE, Cinnamon, XFCE, MATE and on X11 it is the desktop's own bar. On
GNOME (and Ubuntu, Pop!_OS, Zorin, elementary, Budgie), which does not draw title bars for
Wayland apps that do not use GTK, WinPan draws an Adwaita-style one. `WINPAN_X11=1 winpan` runs
it through XWayland to get GNOME's own bar instead, but with some graphics drivers (NVIDIA in
particular) XWayland windows flicker now and then, which is why it is not the default.

### Reading the system logs

To see system events (not just your own) the user must be in the `systemd-journal` group (on many
distributions `adm` or `wheel` work too). If not, the Event Viewer says so and offers a
**Let me see all events** button: it adds your account to the group (asking for the
administrator password once) and the full log shows up right away, without signing out.

### Administrator password

When starting or stopping a service needs a password, the desktop's authentication dialog
(polkit) appears. If no dialog answers, WinPan retries through `pkexec`. Errors from `systemctl`
and from the account tools are explained in plain words, with the technical details below.

### Demo mode

`winpan --demo` (or `WINPAN_DEMO=1`) shows sample services, events, disks and accounts and does
not run any action. Handy to try it out or to take screenshots on machines without systemd.
`WINPAN_START=devices|services|events|disks|sched|users|groups|shares|perf` opens a section
directly, `WINPAN_THEME=light|dark` forces the theme and `WINPAN_LANG=en|it` the language.

## Why egui

I considered GTK4/libadwaita (gtk-rs), iced, Slint and egui. The choice is **egui (eframe)**
because:

- **A Windows layout without fighting the toolkit.** libadwaita pushes towards GNOME design (no
  menu bar, no tree with side panes): getting the MMC look would mean going against its
  guidelines. Slint has a Windows 11-like "Fluent" style but no tree widget, which is the heart of
  this app. egui draws everything itself, so the tree, menu bar, Actions pane, resizable column
  tables and the disk map come out as on Windows.
- **One binary, no system dependencies** to build (no `libgtk-4-dev`): just `cargo build`, on
  any distribution, X11 or Wayland.
- **Pure Rust**, D-Bus included (`zbus`).

The trade-off is that the controls are not the desktop's GTK or Qt ones. That is why WinPan reads
the light or dark theme and the system font by itself, and uses a palette inspired by Windows 11.

## Layout of the code

```
src/
  main.rs         window startup (and X11/Wayland choice for the title bar)
  i18n/           translations: tr!() macro, language detection, Italian catalog
  ui/             user interface
    mod.rs        window: tree, menus, toolbar, Actions pane
    acts.rs       commands of each page (toolbar, menus and Actions use the same list)
    widgets.rs    shared widgets, column sizing, charts
    page_*.rs     one page per section
  devices.rs      Device Manager (sysfs)
  services.rs     Services (systemd over D-Bus, actions through systemctl + polkit)
  events.rs       Event Viewer (journald)
  disks.rs        Disk Management, read only (lsblk)
  sched.rs        Task Scheduler (systemd timers, cron)
  users.rs        Local Users and Groups (reads /etc/passwd, changes through pkexec)
  shares.rs       Shared Folders (Samba, NFS)
  perf.rs         Performance (/proc, sampled every second)
  overview.rs     data for the home page
  theme.rs        light/dark palette, system font, desktop theme, icon
  demo.rs         sample data for --demo
```

## Ideas for next versions

- Shared Folders: sessions and open files
- Live Event Viewer (`journalctl -f`) and export
- Disk Management: SMART and health status (still read only)
- More languages

## License and support

WinPan is free software under the [GNU GPL v3 or later](LICENSE): you can use, study, share and
change it, and versions you distribute must stay free under the same license, with credit to
the original author.

If WinPan is useful to you, you can support its development on
[Ko-fi](https://ko-fi.com/C0C0AJECJ) ♥
