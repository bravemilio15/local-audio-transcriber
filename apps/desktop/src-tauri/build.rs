fn main() {
    // Se llena al armar el instalador; para desarrollar basta con que exista.
    std::fs::create_dir_all("engine").expect("no se pudo crear la carpeta del motor");
    tauri_build::build()
}
