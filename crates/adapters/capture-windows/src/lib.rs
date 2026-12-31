//! Qué aplicaciones suenan, qué micrófonos hay, y cómo escuchar solo uno de ellos.

#[cfg(any(windows, test))]
mod image;
#[cfg(windows)]
mod logo;
#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::WindowsCatalog;

/// Programas de llamadas y mensajes.
pub fn is_chat(process: &str) -> bool {
    let name = process.to_lowercase();
    ["whatsapp", "discord", "ms-teams", "teams", "zoom", "telegram", "signal", "slack", "skype"]
        .iter()
        .any(|chat| name.strip_prefix(chat).is_some_and(|rest| rest.starts_with('.')))
}

/// Nombre que la gente reconoce, a partir del ejecutable.
pub fn display_name(process: &str) -> String {
    let stem = process.strip_suffix(".exe").or_else(|| process.strip_suffix(".EXE")).unwrap_or(process);
    match stem.to_lowercase().as_str() {
        "msedge" => "Microsoft Edge".into(),
        "chrome" => "Google Chrome".into(),
        "brave" => "Brave".into(),
        "firefox" => "Firefox".into(),
        "opera" => "Opera".into(),
        "discord" => "Discord".into(),
        "ms-teams" | "teams" => "Microsoft Teams".into(),
        "whatsapp" | "whatsapp.root" => "WhatsApp".into(),
        "vlc" => "VLC".into(),
        "zoom" => "Zoom".into(),
        "telegram" => "Telegram".into(),
        "zenlesszonezero" => "Zenless Zone Zero".into(),
        "genshinimpact" => "Genshin Impact".into(),
        _ => {
            let mut c = stem.chars();
            c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reconoce_las_apps_de_llamadas() {
        for app in ["WhatsApp.Root.exe", "WhatsApp.exe", "Discord.exe", "ms-teams.exe", "Zoom.exe"] {
            assert!(is_chat(app), "{app}");
        }
        // "ZoomIt" es una lupa y "DiscordUpdate" no suena.
        assert!(!is_chat("ZoomIt.exe") && !is_chat("DiscordUpdate.exe"));
    }

    #[test]
    fn nombres_claros() {
        assert_eq!(display_name("msedge.exe"), "Microsoft Edge");
        assert_eq!(display_name("steam.exe"), "Steam");
        assert_eq!(display_name("WhatsApp.Root.exe"), "WhatsApp");
    }
}
