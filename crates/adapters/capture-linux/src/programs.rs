//! A qué programa pertenece un proceso, según `/proc`.

use std::{fs, path::Path};

/// Trozo de navegador con el que otras apps muestran su interfaz: el dueño es su proceso padre.
const WEBVIEW: &str = "WebKitWebProcess";

/// Nombre del ejecutable. Dentro de Flatpak `exe` no siempre se puede leer; la orden, sí.
pub fn name_of(pid: u32) -> Option<String> {
    let command = fs::read(format!("/proc/{pid}/cmdline")).ok()?;
    let first = String::from_utf8_lossy(command.split(|b| *b == 0).next()?).into_owned();
    let base = |p: &str| Path::new(p).file_name().map(|n| n.to_string_lossy().trim_end_matches(" (deleted)").to_owned());
    // Chromium reescribe su orden: queda "programa --type=...".
    let exe = fs::read_link(format!("/proc/{pid}/exe")).ok().and_then(|p| base(&p.to_string_lossy()));
    exe.or_else(|| base(first.split(" --").next()?)).filter(|n| !n.is_empty())
}

pub fn parent_of(pid: u32) -> Option<u32> {
    let stat = fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    // El nombre va entre paréntesis y puede tener espacios.
    stat.rsplit_once(')')?.1.split_whitespace().nth(1)?.parse().ok().filter(|p| *p > 1)
}

pub fn descends(mut pid: u32, root: u32) -> bool {
    for _ in 0..32 {
        if pid == root {
            return true;
        }
        match parent_of(pid) {
            Some(p) => pid = p,
            None => break,
        }
    }
    false
}

/// El programa que la persona reconoce, si `binary` solo es una pieza suya.
pub fn owner(pid: u32, binary: &str) -> Option<(u32, String)> {
    if binary != WEBVIEW {
        return None;
    }
    let parent = parent_of(pid)?;
    Some((parent, name_of(parent)?))
}

pub fn all() -> impl Iterator<Item = u32> {
    fs::read_dir("/proc")
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| e.file_name().to_str()?.parse().ok())
}

pub fn running(name: &str) -> bool {
    all().any(|pid| name_of(pid).is_some_and(|n| n == name))
}

/// Programas de llamadas y mensajes.
pub fn is_chat(process: &str) -> bool {
    let name = process.to_lowercase();
    let known = [
        "discord",
        "discordcanary",
        "vesktop",
        "zoom",
        "zapzap",
        "whatsapp-for-linux",
        "whatsie",
        "slack",
        "skypeforlinux",
    ];
    known.contains(&name.as_str()) || ["telegram", "teams-for-linux", "signal-desktop"].iter().any(|c| name.starts_with(c))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn se_reconoce_a_si_mismo() {
        let me = std::process::id();
        let name = name_of(me).unwrap();
        assert!(name.starts_with("capture_linux"), "{name}");
        assert!(running(&name) && descends(me, parent_of(me).unwrap()) && !descends(parent_of(me).unwrap(), me));
        assert!(!running("un-programa-que-no-existe"));
    }

    #[test]
    fn reconoce_las_apps_de_llamadas() {
        assert!(is_chat("Discord") && is_chat("telegram-desktop") && is_chat("Telegram"));
        assert!(!is_chat("brave") && !is_chat("discord-updater"));
    }
}
