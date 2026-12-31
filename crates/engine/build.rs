//! Reúne en una carpeta las librerías que el instalador debe llevar junto al motor.

use std::{env, fs, path::Path};

fn main() {
    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("linux") {
        println!("cargo:rustc-link-arg-bins=-Wl,-rpath,$ORIGIN");
    }
    println!("cargo:rerun-if-env-changed=ENGINE_LIBS_DIR");
    let Some(dest) = env::var_os("ENGINE_LIBS_DIR") else {
        return;
    };
    fs::create_dir_all(&dest).unwrap();
    for key in ["DEP_TRANSCRIBE_CPP_RUNTIME_DIR", "DEP_TRANSCRIBE_CPP_MODULE_DIR"] {
        println!("cargo:rerun-if-env-changed={key}");
        let Some(dir) = env::var_os(key) else {
            continue;
        };
        for file in fs::read_dir(dir).unwrap().flatten() {
            let name = file.file_name();
            let text = name.to_string_lossy();
            if text.ends_with(".dll") || text.contains(".so") {
                fs::copy(file.path(), Path::new(&dest).join(&name)).unwrap();
            }
        }
    }
}
