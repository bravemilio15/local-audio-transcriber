//! Nombre y logo de cada programa, según los accesos que instala en el menú de apps.

use std::{
    env, fs,
    path::{Path, PathBuf},
};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Entry {
    id: String,
    pub name: String,
    pub icon: String,
    program: String,
    class: String,
}

/// Carpetas con lo instalado: del usuario, del sistema, de Flatpak y de Snap.
fn data_dirs() -> Vec<PathBuf> {
    let home = env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
    let own = env::var_os("XDG_DATA_HOME").map(PathBuf::from).unwrap_or_else(|| home.join(".local/share"));
    let system = env::var("XDG_DATA_DIRS").unwrap_or_default();
    let mut dirs = vec![own.clone(), own.join("flatpak/exports/share")];
    dirs.extend(system.split(':').filter(|d| !d.is_empty()).map(PathBuf::from));
    dirs.extend(["/var/lib/flatpak/exports/share", "/var/lib/snapd/desktop", "/usr/local/share", "/usr/share"].map(PathBuf::from));
    let mut seen = std::collections::HashSet::new();
    dirs.retain(|d| seen.insert(d.clone()));
    dirs
}

/// El programa que abre un acceso, sin rutas, variables ni opciones.
fn program_of(exec: &str) -> String {
    let words: Vec<&str> = exec.split_whitespace().map(|w| w.trim_matches('"')).collect();
    // Flatpak dice aparte qué programa ejecuta dentro.
    let inside = words.iter().find_map(|w| w.strip_prefix("--command="));
    let first = words.iter().find(|w| **w != "env" && !w.contains('='));
    let path = inside.or(first.copied()).unwrap_or_default();
    Path::new(path).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

fn parse(id: &str, text: &str, language: &str) -> Option<Entry> {
    let mut e = Entry {
        id: id.into(),
        ..Entry::default()
    };
    let mut local = None;
    let translated = format!("Name[{language}]");
    let main = text
        .lines()
        .skip_while(|l| l.trim() != "[Desktop Entry]")
        .skip(1)
        .take_while(|l| !l.starts_with('['));
    for (key, value) in main.filter_map(|l| l.split_once('=')).map(|(k, v)| (k.trim(), v.trim())) {
        match key {
            "Name" => e.name = value.into(),
            "Icon" => e.icon = value.into(),
            "Exec" => e.program = program_of(value),
            "StartupWMClass" => e.class = value.into(),
            "NoDisplay" | "Hidden" if value == "true" => return None,
            k if k == translated => local = Some(value.to_owned()),
            _ => {}
        }
    }
    if let Some(name) = local {
        e.name = name;
    }
    (!e.name.is_empty()).then_some(e)
}

pub fn entries() -> Vec<Entry> {
    let language = env::var("LC_ALL")
        .or_else(|_| env::var("LC_MESSAGES"))
        .or_else(|_| env::var("LANG"))
        .unwrap_or_default();
    let language = language.split(['_', '.']).next().unwrap_or_default().to_owned();
    let mut found: Vec<Entry> = vec![];
    for dir in data_dirs() {
        let folder = dir.join("applications");
        for file in fs::read_dir(folder).into_iter().flatten().flatten() {
            let name = file.file_name().to_string_lossy().into_owned();
            let Some(id) = name.strip_suffix(".desktop") else { continue };
            // El del usuario manda sobre el del sistema.
            if found.iter().any(|e| e.id == id) {
                continue;
            }
            if let Some(e) = fs::read_to_string(file.path()).ok().and_then(|t| parse(id, &t, &language)) {
                found.push(e);
            }
        }
    }
    found
}

/// Programas cuyo ejecutable no se llama como su acceso.
const ALIASES: [(&str, &str); 6] = [
    ("brave", "brave-browser"),
    ("chrome", "google-chrome"),
    ("msedge", "microsoft-edge"),
    ("vivaldi-bin", "vivaldi-stable"),
    ("firefox-bin", "firefox"),
    ("soffice.bin", "libreoffice-startcenter"),
];

/// El acceso de un programa. `app` es su identificador de Flatpak, si lo tiene.
pub fn find<'a>(all: &'a [Entry], process: &str, app: Option<&str>) -> Option<&'a Entry> {
    let same = |a: &str, b: &str| !b.is_empty() && a.eq_ignore_ascii_case(b);
    let alias = ALIASES.iter().find(|a| a.0 == process).map_or(process, |a| a.1);
    let last = |id: &str| id.rsplit('.').next().unwrap_or_default().to_owned();
    let tests: [&dyn Fn(&Entry) -> bool; 5] = [
        &|e| app.is_some_and(|a| same(&e.id, a)),
        &|e| same(&e.id, alias),
        &|e| same(&e.class, process) || same(&e.class, alias),
        &|e| same(&e.program, process) || same(&e.program, alias),
        &|e| same(&last(&e.id), process),
    ];
    tests.iter().find_map(|t| all.iter().find(|e| t(e)))
}

/// Archivo del logo. Prefiere uno mediano, que se ve bien a cualquier tamaño de la app.
fn icon_file(name: &str) -> Option<PathBuf> {
    if name.starts_with('/') {
        return Some(PathBuf::from(name)).filter(|p| p.is_file());
    }
    const SIZES: [&str; 9] = ["128x128", "256x256", "scalable", "96x96", "64x64", "512x512", "48x48", "1024x1024", "32x32"];
    let dirs = data_dirs();
    let named = |folder: PathBuf| ["png", "svg"].iter().map(|x| folder.join(format!("{name}.{x}"))).find(|p| p.is_file());
    let themed = SIZES
        .iter()
        .find_map(|s| dirs.iter().find_map(|d| named(d.join("icons/hicolor").join(s).join("apps"))));
    themed.or_else(|| dirs.iter().find_map(|d| named(d.join("pixmaps")).or_else(|| named(d.join("icons")))))
}

pub fn logo(entry: &Entry) -> Option<Vec<u8>> {
    let file = icon_file(&entry.icon)?;
    let image = gdk_pixbuf::Pixbuf::from_file_at_scale(file, 128, 128, true).ok()?;
    image.save_to_bufferv("png", &[]).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    const BRAVE: &str = "[Desktop Entry]\nName=Brave Web Browser\nName[es]=Navegador web Brave\nExec=/usr/bin/brave-browser-stable %U\nIcon=brave-browser\nStartupWMClass=brave-browser\n[Desktop Action x]\nName=Nueva ventana\n";

    #[test]
    fn encuentra_el_acceso_de_cada_programa() {
        let flatpak =
            "[Desktop Entry]\nName=Discord\nExec=/usr/bin/flatpak run --branch=stable --command=discord com.discordapp.Discord\nIcon=com.discordapp.Discord\n";
        let all = [
            parse("brave-browser", BRAVE, "es").unwrap(),
            parse("com.discordapp.Discord", flatpak, "es").unwrap(),
            parse(
                "vlc",
                "[Desktop Entry]\nName=VLC\nExec=env A=1 /usr/bin/vlc --started-from-file %U\nIcon=vlc",
                "es",
            )
            .unwrap(),
        ];
        assert_eq!(find(&all, "brave", None).unwrap().name, "Navegador web Brave");
        assert_eq!(find(&all, "Discord", None).unwrap().icon, "com.discordapp.Discord");
        assert_eq!(find(&all, "algo", Some("com.discordapp.Discord")).unwrap().name, "Discord");
        assert_eq!(all[2].program, "vlc");
        assert_eq!(find(&all, "juego", None), None);
    }

    #[test]
    fn no_muestra_los_ocultos() {
        assert_eq!(parse("x", "[Desktop Entry]\nName=X\nNoDisplay=true", "es"), None);
        assert_eq!(parse("brave", BRAVE, "fr").unwrap().name, "Brave Web Browser");
    }
}
