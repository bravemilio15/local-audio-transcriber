#!/usr/bin/env python3
"""Usa la app instalada en Windows con el modelo ligero de verdad, sin GPU.

    python tests/e2e/installed.py CARPETA_DE_MODELOS audio.wav captura.png
"""

import base64
import os
import shutil
import subprocess
import sys
import time
from pathlib import Path

from run import App, request

LOCAL = Path(os.environ["LOCALAPPDATA"])


def processes():
    lines = subprocess.run(["tasklist", "/fo", "csv", "/nh"], capture_output=True, text=True, errors="replace").stdout.splitlines()
    return [x for x in lines if "transcri" in x.lower()]


def main():
    models, audio, picture = map(Path, sys.argv[1:])
    data = LOCAL / "io.github.bravemilio15.transcriptor-local"
    assert not data.exists(), "solo para un equipo de pruebas limpio"
    edge = next(Path(os.environ["EDGEWEBDRIVER"]).glob("msedgedriver.exe"))
    driver = subprocess.Popen([shutil.which("tauri-driver") or Path.home() / ".cargo/bin/tauri-driver.exe", "--native-driver", edge])
    time.sleep(3)
    try:
        app = App(LOCAL / "Transcriptor local/transcriptor-local.exe")
        app.wait("Primero, el modelo")
        time.sleep(4)
        print("Primera vez:", app.text().split("\n")[-8:], "\nEquipo:", app.call("device"), "\nProcesos:", processes())

        found = app.call("import_models", folder=str(models.resolve()))
        print("Modelos reconocidos:", found)
        app.js("location.reload()")
        app.wait("¿Qué quieres transcribir?")
        print("Fuentes:", app.call("sources"))

        settings = app.call("boot")["ok"]["settings"]
        assert app.call("save_settings", settings=settings | {"keepAudio": True}) == {"ok": None}
        assert app.call("start_file", path=str(audio.resolve())) == {"ok": None}
        app.wait("Cifrado en este equipo", 120)
        app.click("Leer la transcripción")
        text = app.wait("Copiar texto")[-1]
        print(text)
        assert "Plaza de San Pedro" in text
        picture.write_bytes(base64.b64decode(request("GET", app.path + "/screenshot")))

        app.click("Ajustes")
        app.wait("Código de recuperación")
        assert app.call("recovery_code")["ok"].count("-") == 13
        wav = app.js("return window.__TAURI_INTERNALS__.invoke('clip', { id: 1, fromMs: 0, lenMs: 3000 }).then((b) => b.byteLength)")
        assert wav == 44 + 3 * 32000, wav
        print("Procesos:", processes())
        request("DELETE", app.path)
    finally:
        driver.terminate()
    print("Todo bien")


if __name__ == "__main__":
    sys.exit(main())
