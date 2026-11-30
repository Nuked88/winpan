# WinPan — Gestione computer per Linux

[English](README.md) · **Italiano**

Chi arriva da Windows cerca subito **Gestione computer** (`compmgmt.msc`): dispositivi, servizi,
registro eventi, dischi, utenti. Su Linux le stesse informazioni ci sono tutte, ma sparse tra
`lspci`, `systemctl`, `journalctl`, `lsblk` e varie app diverse. WinPan le riunisce in **un'unica
finestra nativa con lo stesso layout di Windows**: albero della console a sinistra, dettagli al
centro, riquadro **Azioni** a destra.

| Tema chiaro | Tema scuro |
|---|---|
| ![Panoramica, tema chiaro](docs/screenshots/it/overview_light.png) | ![Panoramica, tema scuro](docs/screenshots/it/overview_dark.png) |

La pagina iniziale riassume lo stato del computer: dispositivi senza driver, servizi non riusciti,
errori nelle ultime 24 ore. Ogni riquadro porta dritto al punto giusto.

L'interfaccia è in **inglese e italiano**: segue la lingua del desktop e si può cambiare da
**Visualizza → Lingua** (la scelta viene ricordata). `WINPAN_LANG=it` la forza per un avvio.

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
| Utilità di pianificazione | Le attività che il sistema esegue da solo: **timer di systemd** (di sistema e tuoi) e **cron**, con *Attivazione* scritta a parole ("Ogni giorno alle 06:00"), prossima e ultima esecuzione, pannello dettagli, **Esegui ora / Abilita / Disabilita** e cronologia negli eventi | `systemctl show` sui timer, `/etc/crontab`, `/etc/cron.d`, `crontab -l` |
| Visualizzatore eventi | Registri *Sistema*, *Avvio corrente*, *Kernel*, *Applicazioni (utente)*; livelli **Critico / Errore / Avviso / Informazioni / Dettagli**, filtro per periodo, per servizio e per testo, riquadro di anteprima (disattivabile) e *Proprietà evento* con doppio clic | journald (`journalctl -o json`) |
| Cartelle condivise | Cartelle condivise in rete: nome, percorso, tipo (rete Windows/SMB, stampanti, NFS), accesso; *Apri cartella* e *Copia percorso di rete* (`\\pc\cartella`) | `smb.conf`, `net usershare`, `/etc/exports` |
| Utenti e gruppi locali | Utenti (nome completo, *Amministratore* / *Utente standard*, gruppi) e Gruppi con la spiegazione di cosa permettono (`sudo`, `docker`, `lpadmin`…). **Nuovo utente, Imposta password, Disattiva, Elimina, Amministratore sì/no, appartenenza ai gruppi, Nuovo gruppo / Elimina gruppo** (vedi sotto) | `/etc/passwd`, `/etc/group`; modifiche con `useradd`, `usermod`, `gpasswd`… tramite `pkexec` |
| Prestazioni | Grafici in tempo reale di **CPU, memoria, disco e rete** (ultimi 60 secondi), uso per core e processi che consumano di più. *Sospendi* con Spazio | `/proc` |
| Gestione dispositivi | Categorie come su Windows, **triangolo giallo** sui dispositivi senza driver, *Proprietà* (Generale / Driver / Dettagli), vista *per tipo* o *per connessione*. **Rileva da solo le modifiche hardware** (vedi sotto) | `sysfs` (gli stessi dati di udev), `pci.ids` / `usb.ids`, EDID dei monitor |
| Gestione disco | Tabella volumi (*Layout, Tipo, File system, Stato, Capacità, Disponibile, % libero*) e mappa grafica dei dischi con lo spazio **Non allocato**; *Apri nel file manager* | `lsblk --json` |
| Servizi | *Nome, Descrizione, Stato, Tipo di avvio*, vista "estesa", **Avvia / Arresta / Riavvia / Avvio automatico / Disabilita**, *Proprietà* con *Dipendenze*, ricerca e ordinamento | systemd via **D-Bus**; le modifiche passano da `systemctl` e **polkit** chiede la password quando serve |

**Gestione disco è in sola lettura.** WinPan non formatta, non partiziona e non monta niente:
nel codice semplicemente non esistono quelle funzioni.

Da *Servizi* e da *Utilità di pianificazione* si passa al *Visualizzatore eventi* già filtrato su
quel servizio, come quando su Windows si cerca perché qualcosa non parte.

### Utenti e gruppi

Come su Windows, con il clic destro su un utente (oppure dalla barra degli strumenti e dal
riquadro **Azioni**) si può *Impostare la password*, *Disattivare l'account* o *Eliminarlo*;
*Nuovo utente…* crea un account con la sua cartella home, anche come amministratore. Nelle
*Proprietà* di un utente si cambiano il nome completo, i diritti di amministratore, la
disattivazione e i gruppi di cui fa parte; nelle *Proprietà* di un gruppo si aggiungono e tolgono
membri.

Ogni modifica usa gli strumenti standard (`useradd`, `usermod`, `gpasswd`, `groupadd`, `chpasswd`)
eseguiti come amministratore tramite `pkexec`, quindi **il desktop chiede la password di
amministratore una volta per ogni modifica**. Le password passano dallo standard input, mai dalla
riga di comando. Per non chiudersi fuori, `root` e l'account che stai usando non si possono
eliminare, disattivare o togliere dagli amministratori, e gli account di sistema si vedono ma non
si modificano.

### Rilevamento delle modifiche hardware

Su Windows, in Gestione dispositivi, si preme "Rileva modifiche hardware" per vedere se una
chiavetta o un mouse appena collegato viene visto. WinPan lo fa da solo ogni 2 secondi mentre la
pagina è aperta: quando un dispositivo compare o sparisce **la vista scorre fino a lui e la riga
lampeggia due volte**. Un dispositivo nuovo tiene il segno *Nuovo* per 30 secondi; uno rimosso
resta **barrato con il conto alla rovescia** ("Rimosso · sparisce tra 25 s") e poi se ne va da
solo, oppure subito con clic destro → *Togli subito dall'elenco*. La barra di stato dice cosa è
cambiato. Si può spegnere sia dalla barra degli strumenti (✨ *Evidenzia le modifiche*,
⏱ *Rilevamento automatico*) sia dal riquadro **Azioni** o da **Visualizza**.

### Barra degli strumenti e menu per ogni pagina

Come nelle console di Windows, la barra degli strumenti e i menu **Azione** e **Visualizza**
cambiano con la pagina: in Servizi ci sono ▶ ⏹ 🔄, negli Eventi i filtri e il riquadro di
anteprima, in Gestione disco le viste elenco/mappa, in Utenti i comandi sugli account, e così via.

### Colonne a misura del contenuto

Le colonne si dimensionano su quello che contengono: il nome del servizio si vede per intero,
*Stato* e *Tipo di avvio* prendono solo lo spazio del loro valore più lungo, e la colonna meno
importante si allarga e si stringe con la finestra. Le colonne restano ridimensionabili a mano e
le liste non saltano né lampeggiano quando i dati si aggiornano.

| Gestione dispositivi | Servizi |
|---|---|
| ![Gestione dispositivi](docs/screenshots/it/devices_light.png) | ![Servizi](docs/screenshots/it/services_dark.png) |
| **Visualizzatore eventi** | **Gestione disco (sola lettura)** |
| ![Visualizzatore eventi](docs/screenshots/it/events_dark.png) | ![Gestione disco](docs/screenshots/it/disks_light.png) |
| **Utilità di pianificazione** | **Prestazioni** |
| ![Utilità di pianificazione](docs/screenshots/it/sched_light.png) | ![Prestazioni](docs/screenshots/it/perf_dark.png) |
| **Utenti** | **Cartelle condivise** |
| ![Utenti](docs/screenshots/it/users_dark.png) | ![Cartelle condivise](docs/screenshots/it/shares_light.png) |

> Gli screenshot sono in modalità dimostrativa, perché sono stati fatti in un container senza
> systemd. Gestione dispositivi e Prestazioni mostrano dati reali.

## Installazione

Nella pagina [Releases](https://github.com/Nuked88/winpan/releases) c'è `winpan-x86_64-linux`:
un solo file, senza dipendenze da installare. Funziona su **tutte le distribuzioni con glibc 2.28
o più recente** (più o meno dal 2018 in poi: Ubuntu 20.04+, Debian 10+, Mint 20+, Fedora 29+,
RHEL/Alma/Rocky 8+, openSUSE Leap 15.3+, Arch…).

```bash
chmod +x winpan-x86_64-linux
./winpan-x86_64-linux --install
```

`--install` copia WinPan in `~/.local/bin`, aggiunge **Gestione computer** al menu delle
applicazioni (con la sua icona) e, con Dash to Panel su GNOME, al menu del clic destro sul
pulsante delle applicazioni, accanto a *Registro degli eventi* e *Gestione disco* (come il menu
Win+X di Windows). Con `--system` lo installa per tutti gli utenti (chiede la password
di amministratore); `--uninstall` toglie tutto. Senza opzioni il programma si avvia e basta, e
*File → Aggiungi al menu delle applicazioni* fa la stessa cosa di `--install`.

Compilazione da sorgente, requisiti, barra del titolo, modalità dimostrativa e struttura del
codice sono descritti nel [README in inglese](README.md#installation).

## Tradurre WinPan

I testi sono scritti in inglese nel codice dentro `tr!("…")`; ogni lingua è un elenco di coppie
`(inglese, traduzione)` in `src/i18n/`. Per aggiungere una lingua basta copiare
`src/i18n/it.rs`, tradurre la seconda colonna e aggiungere la lingua a `Lang` in
`src/i18n/mod.rs`.
