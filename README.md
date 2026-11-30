# WinPan — Gestione computer per Linux

Chi arriva da Windows cerca subito **Gestione computer** (`compmgmt.msc`): dispositivi, servizi,
registro eventi, dischi. Su Linux le stesse informazioni ci sono tutte, ma sparse tra `lspci`,
`systemctl`, `journalctl`, `lsblk` e varie app diverse. WinPan le riunisce in **un'unica finestra
nativa con lo stesso layout di Windows**: albero della console a sinistra, dettagli al centro,
riquadro **Azioni** a destra.

| Tema chiaro | Tema scuro |
|---|---|
| ![Panoramica, tema chiaro](docs/screenshots/panoramica_chiaro.png) | ![Panoramica, tema scuro](docs/screenshots/panoramica_scuro.png) |

La pagina iniziale riassume lo stato del computer: dispositivi senza driver, servizi non riusciti,
errori nelle ultime 24 ore. Ogni riquadro porta dritto al punto giusto.

## Cosa c'è

| Windows | WinPan | Da dove arrivano i dati |
|---|---|---|
| Gestione dispositivi | Categorie come su Windows (Schede video, Schede di rete, Controller USB, Processori, Unità disco, Monitor, Batterie, …), con il **triangolo giallo** sui dispositivi senza driver e la finestra *Proprietà* (Generale / Driver / Dettagli) | `sysfs` (gli stessi dati di udev), `pci.ids` / `usb.ids`, EDID dei monitor |
| Servizi | Elenco con *Nome, Descrizione, Stato, Tipo di avvio*, vista "estesa" con la descrizione a sinistra, **Avvia / Arresta / Riavvia / Avvio automatico / Disabilita**, *Proprietà* con la scheda *Dipendenze*, menu contestuale, ricerca e ordinamento per colonna | systemd via **D-Bus**; le modifiche passano da `systemctl` e **polkit** chiede la password quando serve |
| Visualizzatore eventi | Registri *Sistema*, *Avvio corrente*, *Kernel*, *Applicazioni (utente)*; livelli **Critico / Errore / Avviso / Informazioni / Dettagli**, filtro per periodo, per servizio e per testo, pannello dettagli in basso | journald (`journalctl -o json`) |
| Gestione disco | Tabella volumi (*Layout, Tipo, File system, Stato, Capacità, Spazio disponibile, % libero*) e mappa grafica dei dischi con lo spazio **Non allocato** | `lsblk --json` |

**Gestione disco è in sola lettura.** WinPan non formatta, non partiziona e non monta niente:
nel codice semplicemente non esistono quelle funzioni.

Da *Servizi* si passa al *Visualizzatore eventi* già filtrato su quel servizio (azione
*Visualizza eventi*), come quando su Windows si cerca perché un servizio non parte.

| Dispositivi | Servizi |
|---|---|
| ![Gestione dispositivi](docs/screenshots/dispositivi_chiaro.png) | ![Servizi](docs/screenshots/servizi_scuro.png) |
| **Visualizzatore eventi** | **Gestione disco (sola lettura)** |
| ![Visualizzatore eventi](docs/screenshots/eventi_scuro.png) | ![Gestione disco](docs/screenshots/dischi_chiaro.png) |

> Gli screenshot di Servizi, Eventi e Dischi sono in modalità dimostrativa (vedi sotto), perché
> sono stati fatti in un container senza systemd. Gestione dispositivi mostra hardware reale.

## Tema chiaro e scuro

WinPan segue il tema del desktop (GNOME, KDE, Cinnamon e altri, tramite il portale XDG o
`gsettings`) e cambia da solo, senza riavviare, se passi da chiaro a scuro. Puoi anche forzarlo da
**Visualizza → Tema** o con il pulsante ☀/🌙 nella barra degli strumenti: la scelta viene
ricordata. Il testo usa il font di sistema.

## Scorciatoie

| Tasto | Azione |
|---|---|
| F5 | Aggiorna |
| Alt+← / Alt+→ | Indietro / Avanti |
| ↑ / ↓ | Sposta la selezione in Servizi ed Eventi |
| Invio | Apre le Proprietà |
| Ctrl + / Ctrl − / Ctrl 0 | Ingrandisci / riduci / dimensione normale |
| Clic destro | Menu contestuale (Avvia, Arresta, Proprietà…) |

## Installazione

Serve Rust (https://rustup.rs). Poi:

```bash
git clone https://github.com/Nuked88/winpan
cd winpan
cargo build --release
./target/release/winpan
```

Per averla nel menu delle applicazioni come "Gestione computer":

```bash
install -Dm755 target/release/winpan ~/.local/bin/winpan
install -Dm644 assets/winpan.desktop ~/.local/share/applications/winpan.desktop
install -Dm644 assets/winpan.svg ~/.local/share/icons/hicolor/scalable/apps/winpan.svg
```

Requisiti a runtime: systemd, `journalctl`, `lsblk` (util-linux), un agente polkit (già presente
in GNOME, KDE, Cinnamon, XFCE…). Funziona sia su X11 sia su Wayland. Non servono librerie GTK o Qt.

### Leggere i registri di sistema

Per vedere gli eventi di sistema (non solo i propri) l'utente deve essere nel gruppo
`systemd-journal` (su molte distro anche `adm` o `wheel` vanno bene). Se non lo è, WinPan lo
segnala nel Visualizzatore eventi e offre il comando da copiare:

```bash
sudo usermod -aG systemd-journal $USER   # poi esci e rientra
```

### Modalità dimostrativa

Se avviare o arrestare un servizio richiede la password, compare la finestra di autenticazione del
desktop (polkit). Se nessuna finestra risponde, WinPan riprova con `pkexec`. Gli errori di
`systemctl` vengono spiegati in italiano, con i dettagli tecnici sotto.

`winpan --demo` (o `WINPAN_DEMO=1`) mostra servizi, eventi e dischi di esempio e non esegue
nessuna azione. Utile per provarla o per fare screenshot su macchine senza systemd.
`WINPAN_START=devices|services|events|disks` apre direttamente una sezione,
`WINPAN_THEME=light|dark` forza il tema.

## Perché egui

Ho valutato GTK4/libadwaita (gtk-rs), iced, Slint ed egui. La scelta è **egui (eframe)** perché:

- **Layout alla Windows senza combattere il toolkit.** libadwaita spinge verso il design GNOME
  (niente barra dei menu, niente albero con pannelli laterali): ottenere l'aspetto MMC
  significherebbe andare contro le sue linee guida. Slint ha uno stile "Fluent" simile a Windows 11
  ma non ha un widget ad albero, che qui è il centro di tutto. egui disegna tutto da sé, quindi
  albero, barra dei menu, riquadro Azioni, tabelle a colonne ridimensionabili e mappa dei dischi
  vengono come su Windows.
- **Un solo binario, nessuna dipendenza di sistema** per compilare (niente `libgtk-4-dev`):
  `cargo build` e basta, su qualsiasi distro, X11 o Wayland.
- **Rust puro**, anche per D-Bus (`zbus`).

Il compromesso è che i controlli non sono quelli GTK o Qt del desktop. Per questo WinPan legge
da sé il tema chiaro o scuro e il font di sistema, e usa una palette ispirata a Windows 11.

## Struttura

```
src/
  main.rs       avvio finestra
  app.rs        interfaccia: albero, pagine, riquadro Azioni, finestre Proprietà
  devices.rs    Gestione dispositivi (sysfs)
  services.rs   Servizi (systemd via D-Bus, azioni via systemctl + polkit)
  events.rs     Visualizzatore eventi (journald)
  disks.rs      Gestione disco, sola lettura (lsblk)
  overview.rs   dati della pagina iniziale
  theme.rs      palette chiara/scura, font di sistema, rilevamento del tema del desktop, icona
  demo.rs       dati di esempio per --demo
```

## Idee per le prossime versioni

- Utilità di pianificazione (timer systemd e cron), come *Utilità di pianificazione* di Windows
- Cartelle condivise (Samba) e Utenti e gruppi locali
- Visualizzatore eventi in tempo reale (`journalctl -f`) ed esportazione
- Gestione disco: SMART e stato di salute (sempre in lettura)
- Traduzione inglese
