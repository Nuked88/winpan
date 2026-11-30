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

L'albero a sinistra ha le stesse voci e lo stesso ordine di Windows:

```
Gestione computer (locale)
├─ Utilità di sistema
│  ├─ Utilità di pianificazione
│  ├─ Visualizzatore eventi
│  ├─ Cartelle condivise
│  ├─ Utenti e gruppi locali  (Utenti, Gruppi)
│  ├─ Prestazioni
│  └─ Gestione dispositivi
├─ Archiviazione
│  └─ Gestione disco
└─ Servizi e applicazioni
   └─ Servizi
```

| Windows | WinPan | Da dove arrivano i dati |
|---|---|---|
| Utilità di pianificazione | Le attività che il sistema esegue da solo: **timer di systemd** (di sistema e tuoi) e **cron**, con *Attivazione* scritta in italiano ("Ogni giorno alle 06:00"), prossima e ultima esecuzione, pannello dettagli, **Esegui ora / Abilita / Disabilita** e cronologia negli eventi | `systemctl show` sui timer, `/etc/crontab`, `/etc/cron.d`, `crontab -l` |
| Visualizzatore eventi | Registri *Sistema*, *Avvio corrente*, *Kernel*, *Applicazioni (utente)*; livelli **Critico / Errore / Avviso / Informazioni / Dettagli**, filtro per periodo, per servizio e per testo, riquadro di anteprima (disattivabile) e *Proprietà evento* con doppio clic | journald (`journalctl -o json`) |
| Cartelle condivise | Cartelle condivise in rete: nome, percorso, tipo (rete Windows/SMB, stampanti, NFS), accesso; *Apri cartella* e *Copia percorso di rete* (`\\pc\cartella`) | `smb.conf`, `net usershare`, `/etc/exports` |
| Utenti e gruppi locali | Utenti (nome completo, *Amministratore* / *Utente standard*, gruppi) e Gruppi con la spiegazione di cosa permettono (`sudo`, `docker`, `lpadmin`…). **Sola lettura**: le modifiche si fanno dalle impostazioni del desktop, che WinPan apre con un clic | `/etc/passwd`, `/etc/group` |
| Prestazioni | Grafici in tempo reale di **CPU, memoria, disco e rete** (ultimi 60 secondi), uso per core e processi che consumano di più. *Sospendi* con Spazio | `/proc` |
| Gestione dispositivi | Categorie come su Windows, **triangolo giallo** sui dispositivi senza driver, *Proprietà* (Generale / Driver / Dettagli), vista *per tipo* o *per connessione*. **Rileva da solo le modifiche hardware** (vedi sotto) | `sysfs` (gli stessi dati di udev), `pci.ids` / `usb.ids`, EDID dei monitor |
| Gestione disco | Tabella volumi (*Layout, Tipo, File system, Stato, Capacità, Disponibile, % libero*) e mappa grafica dei dischi con lo spazio **Non allocato**; *Apri nel file manager* | `lsblk --json` |
| Servizi | *Nome, Descrizione, Stato, Tipo di avvio*, vista "estesa", **Avvia / Arresta / Riavvia / Avvio automatico / Disabilita**, *Proprietà* con *Dipendenze*, ricerca e ordinamento | systemd via **D-Bus**; le modifiche passano da `systemctl` e **polkit** chiede la password quando serve |

**Gestione disco è in sola lettura.** WinPan non formatta, non partiziona e non monta niente:
nel codice semplicemente non esistono quelle funzioni. Lo stesso vale per utenti e gruppi.

Da *Servizi* e da *Utilità di pianificazione* si passa al *Visualizzatore eventi* già filtrato su
quel servizio, come quando su Windows si cerca perché qualcosa non parte.

### Rilevamento delle modifiche hardware

Su Windows, in Gestione dispositivi, si preme "Rileva modifiche hardware" per vedere se una
chiavetta o un mouse appena collegato viene visto. WinPan lo fa da solo ogni 2 secondi mentre la
pagina è aperta: quando un dispositivo compare o sparisce **la vista scorre fino a lui, la riga
lampeggia due volte** e resta il segno *Nuovo* (o la riga barrata *Rimosso*) per 30 secondi; la
barra di stato dice cosa è cambiato. Se un dispositivo cambia mentre sei su un'altra pagina, il
lampeggio parte quando torni. Si può spegnere sia dalla barra degli strumenti (✨ *Evidenzia le
modifiche*, ⏱ *Rilevamento automatico*) sia dal riquadro **Azioni** o da **Visualizza**.

### Barra degli strumenti e menu per ogni pagina

Come nelle console di Windows, la barra degli strumenti e i menu **Azione** e **Visualizza**
cambiano con la pagina: in Servizi ci sono ▶ ⏹ 🔄, negli Eventi i filtri e il riquadro di
anteprima, in Gestione disco le viste elenco/mappa, e così via. Il riquadro **Azioni** a destra
mostra le stesse voci, con quelle dell'elemento selezionato in una sezione a parte.

### Colonne a misura del contenuto

Le colonne delle tabelle si dimensionano su quello che contengono: il nome del servizio si vede
per intero (fino a un limite ragionevole), *Stato* e *Tipo di avvio* prendono solo lo spazio del
loro valore più lungo, e la colonna meno importante (*Descrizione*, *Messaggio*, *Stato* del
volume, *Percorso*…) si allarga e si stringe con la finestra. Se la finestra è stretta cedono
prima le colonne secondarie. Le colonne restano ridimensionabili a mano trascinando il bordo.

| Gestione dispositivi | Servizi |
|---|---|
| ![Gestione dispositivi](docs/screenshots/dispositivi_chiaro.png) | ![Servizi](docs/screenshots/servizi_scuro.png) |
| **Visualizzatore eventi** | **Gestione disco (sola lettura)** |
| ![Visualizzatore eventi](docs/screenshots/eventi_scuro.png) | ![Gestione disco](docs/screenshots/dischi_chiaro.png) |
| **Utilità di pianificazione** | **Prestazioni** |
| ![Utilità di pianificazione](docs/screenshots/pianificazione_chiaro.png) | ![Prestazioni](docs/screenshots/prestazioni_scuro.png) |
| **Utenti** | **Cartelle condivise** |
| ![Utenti](docs/screenshots/utenti_scuro.png) | ![Cartelle condivise](docs/screenshots/condivise_chiaro.png) |

> Gli screenshot sono in modalità dimostrativa (vedi sotto), perché sono stati fatti in un
> container senza systemd. Gestione dispositivi e Prestazioni mostrano dati reali.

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
| Doppio clic | Apre le Proprietà (servizi, dispositivi, eventi, utenti, gruppi) |
| Spazio | Sospende/riprende i grafici in Prestazioni |
| Ctrl + / Ctrl − / Ctrl 0 | Ingrandisci / riduci / dimensione normale |
| Clic destro | Menu contestuale (Avvia, Arresta, Proprietà…) |

## Installazione

### Eseguibile pronto

Nella pagina [Releases](https://github.com/Nuked88/winpan/releases) c'è `winpan-x86_64-linux`:
un solo file, senza dipendenze da installare. Funziona su **tutte le distribuzioni con glibc 2.28
o più recente**, cioè più o meno dal 2018 in poi: Ubuntu 20.04+, Debian 10+, Linux Mint 20+,
Fedora 29+, RHEL/Alma/Rocky 8+, openSUSE Leap 15.3+, Arch e derivate, Pop!_OS, Zorin, elementary…

```bash
chmod +x winpan-x86_64-linux
./winpan-x86_64-linux
```

Le librerie grafiche (OpenGL, X11, Wayland) vengono caricate all'avvio da quelle già presenti nel
sistema, quindi non serve nessun pacchetto in più.

### Compilare da sorgente

Serve Rust (https://rustup.rs). Poi:

```bash
git clone https://github.com/Nuked88/winpan
cd winpan
cargo build --release
./target/release/winpan
```

Per un eseguibile compatibile con le distro più vecchie come quello delle release:

```bash
cargo install cargo-zigbuild   # serve anche zig (pip install ziglang)
cargo zigbuild --release --target x86_64-unknown-linux-gnu.2.28
```

Per averla nel menu delle applicazioni come "Gestione computer":

```bash
install -Dm755 target/release/winpan ~/.local/bin/winpan
install -Dm644 assets/winpan.desktop ~/.local/share/applications/winpan.desktop
install -Dm644 assets/winpan.svg ~/.local/share/icons/hicolor/scalable/apps/winpan.svg
```

Requisiti a runtime: systemd, `journalctl`, `lsblk` (util-linux), un agente polkit (già presente
in GNOME, KDE, Cinnamon, XFCE…). Funziona sia su X11 sia su Wayland. Non servono librerie GTK o Qt.

### Barra del titolo

WinPan usa la barra del titolo del desktop, con i suoi pulsanti, il tema e il **doppio clic per
ingrandire/ripristinare**. Su GNOME (e Ubuntu, Pop!_OS, Zorin, elementary, Budgie) le app Wayland
che non usano GTK non ricevono la barra del tema, quindi lì WinPan si avvia tramite XWayland e
ottiene la barra vera di GNOME. Su KDE, Cinnamon, XFCE, MATE e su X11 la barra è sempre quella del
desktop. Per forzare Wayland nativo: `WINPAN_WAYLAND=1 winpan` (in quel caso, dove il compositor
non disegna la barra, WinPan ne usa una in stile Adwaita, anch'essa con il doppio clic).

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
`WINPAN_START=devices|services|events|disks|sched|users|groups|shares|perf` apre direttamente
una sezione,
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
  main.rs         avvio finestra (e scelta X11/Wayland per la barra del titolo)
  ui/             interfaccia
    mod.rs        finestra: albero, menu, barra strumenti, riquadro Azioni
    acts.rs       comandi di ogni pagina (barra strumenti, menu e Azioni usano la stessa lista)
    widgets.rs    componenti comuni, misura delle colonne, grafici
    page_*.rs     una pagina per sezione
  devices.rs      Gestione dispositivi (sysfs)
  services.rs     Servizi (systemd via D-Bus, azioni via systemctl + polkit)
  events.rs       Visualizzatore eventi (journald)
  disks.rs        Gestione disco, sola lettura (lsblk)
  sched.rs        Utilità di pianificazione (timer systemd, cron)
  users.rs        Utenti e gruppi locali, sola lettura
  shares.rs       Cartelle condivise (Samba, NFS)
  perf.rs         Prestazioni (/proc, campionato ogni secondo)
  overview.rs     dati della pagina iniziale
  theme.rs        palette chiara/scura, font di sistema, tema del desktop, icona
  demo.rs         dati di esempio per --demo
```

## Idee per le prossime versioni

- Cartelle condivise: sessioni e file aperti
- Visualizzatore eventi in tempo reale (`journalctl -f`) ed esportazione
- Gestione disco: SMART e stato di salute (sempre in lettura)
- Traduzione inglese
