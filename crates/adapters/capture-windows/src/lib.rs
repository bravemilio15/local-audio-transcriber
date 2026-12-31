//! Qué aplicaciones suenan, qué micrófonos hay, y cómo escuchar solo uno de ellos.

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::WindowsCatalog;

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
    fn nombres_claros() {
        assert_eq!(display_name("msedge.exe"), "Microsoft Edge");
        assert_eq!(display_name("steam.exe"), "Steam");
    }
}
