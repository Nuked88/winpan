//! "Servizi": systemd units, read over D-Bus.
//!
//! Changes (start/stop/enable/...) go through `systemctl`, which asks systemd over
//! D-Bus and lets polkit show the usual password dialog when needed.

use crate::util::run;
use std::collections::BTreeMap;
use zbus::{Connection, OwnedObjectPath};

#[derive(Clone, Debug, Default)]
pub struct Service {
    pub name: String,
    pub description: String,
    pub load_state: String,
    pub active_state: String,
    pub sub_state: String,
    /// enabled / disabled / static / masked / ... (from the unit file).
    pub file_state: String,
}

impl Service {
    /// Windows-style "Stato".
    pub fn status(&self) -> &'static str {
        match self.active_state.as_str() {
            "active" if self.sub_state == "exited" => "Completato",
            "active" => "In esecuzione",
            "activating" => "Avvio in corso",
            "deactivating" => "Arresto in corso",
            "reloading" => "Ricaricamento",
            "failed" => "Non riuscito",
            _ => "Arrestato",
        }
    }

    /// Windows-style "Tipo di avvio".
    pub fn startup(&self) -> &'static str {
        startup_label(&self.file_state)
    }

    pub fn display_name(&self) -> &str {
        if self.description.is_empty() {
            &self.name
        } else {
            &self.description
        }
    }

    pub fn is_running(&self) -> bool {
        matches!(
            self.active_state.as_str(),
            "active" | "activating" | "reloading"
        )
    }
}

pub fn startup_label(file_state: &str) -> &'static str {
    match file_state {
        "enabled" | "enabled-runtime" | "alias" => "Automatico",
        "disabled" => "Disabilitato",
        "static" => "Manuale (statico)",
        "indirect" => "Manuale (indiretto)",
        "masked" | "masked-runtime" => "Bloccato (mascherato)",
        "generated" | "transient" => "Generato dal sistema",
        "" => "—",
        _ => "Manuale",
    }
}

type UnitRow = (
    String,
    String,
    String,
    String,
    String,
    String,
    OwnedObjectPath,
    u32,
    String,
    OwnedObjectPath,
);

const DEST: &str = "org.freedesktop.systemd1";
const PATH: &str = "/org/freedesktop/systemd1";
const IFACE: &str = "org.freedesktop.systemd1.Manager";

pub fn list() -> Result<Vec<Service>, String> {
    if crate::demo::enabled() {
        return Ok(crate::demo::services());
    }
    zbus::block_on(list_async())
        .map_err(|e| format!("Impossibile contattare systemd sul bus di sistema (D-Bus): {e}"))
}

async fn list_async() -> zbus::Result<Vec<Service>> {
    let conn = Connection::system().await?;
    let patterns = vec!["*.service".to_string()];
    let states: Vec<String> = Vec::new();

    let reply = conn
        .call_method(
            Some(DEST),
            PATH,
            Some(IFACE),
            "ListUnitsByPatterns",
            &(&states, &patterns),
        )
        .await?;
    let units: Vec<UnitRow> = reply.body().deserialize()?;

    let reply = conn
        .call_method(
            Some(DEST),
            PATH,
            Some(IFACE),
            "ListUnitFilesByPatterns",
            &(&states, &patterns),
        )
        .await?;
    let files: Vec<(String, String)> = reply.body().deserialize()?;

    let mut map: BTreeMap<String, Service> = BTreeMap::new();
    for (path, state) in files {
        let name = path.rsplit('/').next().unwrap_or(&path).to_string();
        if name.ends_with("@.service") {
            continue; // templates are not real services
        }
        map.entry(name.clone())
            .or_insert_with(|| Service {
                name,
                load_state: "not-loaded".into(),
                active_state: "inactive".into(),
                sub_state: "dead".into(),
                ..Default::default()
            })
            .file_state = state;
    }
    for u in units {
        let e = map.entry(u.0.clone()).or_default();
        e.name = u.0;
        e.description = u.1;
        e.load_state = u.2;
        e.active_state = u.3;
        e.sub_state = u.4;
        if e.file_state.is_empty() && e.load_state == "not-found" {
            e.file_state = "not-found".into();
        }
    }
    Ok(map
        .into_values()
        .filter(|s| s.load_state != "not-found")
        .collect())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Start,
    Stop,
    Restart,
    Enable,
    Disable,
}

impl Action {
    pub fn label(self) -> &'static str {
        match self {
            Action::Start => "Avvia",
            Action::Stop => "Arresta",
            Action::Restart => "Riavvia",
            Action::Enable => "Imposta avvio automatico",
            Action::Disable => "Disabilita",
        }
    }

    fn verb(self) -> &'static str {
        match self {
            Action::Start => "start",
            Action::Stop => "stop",
            Action::Restart => "restart",
            Action::Enable => "enable",
            Action::Disable => "disable",
        }
    }

    pub fn done_msg(self) -> &'static str {
        match self {
            Action::Start => "avviato",
            Action::Stop => "arrestato",
            Action::Restart => "riavviato",
            Action::Enable => "impostato su avvio automatico",
            Action::Disable => "disabilitato",
        }
    }
}

pub fn perform(action: Action, unit: &str) -> Result<(), String> {
    perform_as(action, unit, false)
}

/// Like [`perform`]; `user` targets the user's own systemd instance (`systemctl --user`).
pub fn perform_as(action: Action, unit: &str, user: bool) -> Result<(), String> {
    if crate::demo::enabled() {
        return Err(format!(
            "Modalità dimostrativa: \"{} {unit}\" non è stato eseguito.",
            action.label()
        ));
    }
    if user {
        return run("systemctl", &["--user", action.verb(), "--", unit])
            .map(|_| ())
            .map_err(|e| friendly_error(&e));
    }
    match run("systemctl", &[action.verb(), "--", unit]) {
        Ok(_) => Ok(()),
        // No polkit agent answered (or it refused): ask through pkexec,
        // which shows the graphical password dialog of the desktop.
        Err(e) if needs_auth(&e) => run("pkexec", &["systemctl", action.verb(), "--", unit])
            .map(|_| ())
            .map_err(|e2| friendly_error(&e2)),
        Err(e) => Err(friendly_error(&e)),
    }
}

fn needs_auth(err: &str) -> bool {
    let e = err.to_lowercase();
    e.contains("interactive authentication required")
        || e.contains("access denied")
        || e.contains("authentication is required")
}

/// Turns systemctl/pkexec errors into something a Windows user understands.
fn friendly_error(err: &str) -> String {
    let e = err.to_lowercase();
    let hint = if e.contains("dismissed") || e.contains("not authorized") || needs_auth(err) {
        "Autorizzazione negata o annullata: serve la password di amministratore."
    } else if e.contains("masked") {
        "Il servizio è bloccato (mascherato) e non può essere avviato. Per sbloccarlo: sudo systemctl unmask <nome>."
    } else if e.contains("not found") || e.contains("not loaded") {
        "Il servizio non esiste più o non è installato."
    } else if e.contains("see \"systemctl status") || e.contains("control process exited") {
        "Il servizio non è riuscito ad avviarsi. Usa \"Visualizza eventi\" per vedere il motivo."
    } else {
        "Operazione non riuscita."
    };
    format!("{hint}\n\nDettagli tecnici: {}", err.trim())
}

/// Extra data for the "Proprietà" window.
#[derive(Clone, Debug, Default)]
pub struct Details {
    pub props: BTreeMap<String, String>,
}

impl Details {
    pub fn get(&self, k: &str) -> &str {
        self.props.get(k).map(String::as_str).unwrap_or("")
    }

    pub fn list(&self, k: &str) -> Vec<String> {
        self.get(k).split_whitespace().map(str::to_string).collect()
    }
}

pub fn details(unit: &str) -> Result<Details, String> {
    if crate::demo::enabled() {
        return Ok(crate::demo::details(unit));
    }
    let out = run(
        "systemctl",
        &[
            "show",
            "--no-pager",
            "-p",
            "Id,Description,FragmentPath,ExecMainPID,MainPID,ActiveEnterTimestamp,Requires,Wants,After,WantedBy,RequiredBy,UnitFileState,ActiveState,SubState,User,MemoryCurrent,ExecStart",
            "--",
            unit,
        ],
    )?;
    let mut props = BTreeMap::new();
    for line in out.lines() {
        if let Some((k, v)) = line.split_once('=') {
            props.insert(k.to_string(), v.to_string());
        }
    }
    Ok(Details { props })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auth_errors_become_plain_italian() {
        let e = "Failed to start foo.service: Interactive authentication required.";
        assert!(needs_auth(e));
        assert!(friendly_error(e).starts_with("Autorizzazione negata"));
        let e = "Failed to start foo.service: Unit foo.service is masked.";
        assert!(friendly_error(e).contains("mascherato"));
    }

    #[test]
    fn startup_labels_match_windows_terms() {
        assert_eq!(startup_label("enabled"), "Automatico");
        assert_eq!(startup_label("disabled"), "Disabilitato");
        assert_eq!(startup_label("masked"), "Bloccato (mascherato)");
    }
}
