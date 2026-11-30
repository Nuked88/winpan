## Which file do I need?

| You use | Download | How |
|---|---|---|
| **Ubuntu, Debian, Linux Mint, Pop!_OS, Zorin, elementary** | `winpan_{VERSION}-1_amd64.deb` | Double-click it: the software center installs it. |
| **Fedora, openSUSE, RHEL, Alma, Rocky** | `winpan-{VERSION}-1.x86_64.rpm` | Double-click it: the software center installs it. |
| **Any distribution, nothing to install** | `WinPan-{VERSION}-x86_64.AppImage` | Make it executable (right-click → Properties → *Allow executing*), then double-click. WinPan offers to add itself to the applications menu. |
| **Any distribution, single file** | `winpan-{VERSION}-x86_64-linux` | `chmod +x` it, then `./winpan-{VERSION}-x86_64-linux --install` |
| **ARM 64-bit** (Raspberry Pi 4/5, ARM laptops) | the same files with `arm64` / `aarch64` in the name | As above. |

Every file runs on distributions with **glibc 2.28 or newer** (about 2018 on), on X11 and Wayland.
With **Dash to Panel** on GNOME, WinPan also adds *Computer Management* to the right-click menu of
the applications button, like Win+X on Windows.

`SHA256SUMS.txt` lists the checksums of every file.

If WinPan is useful to you, you can [support it on Ko-fi](https://ko-fi.com/C0C0AJECJ) ♥
