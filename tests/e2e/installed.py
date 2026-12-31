#!/usr/bin/env python3
"""Usa la app instalada en Windows con el modelo ligero de verdad, sin GPU.

    pip install playwright
    python tests/e2e/installed.py CARPETA_DE_MODELOS audio.wav captura.png
"""

import json
import os
import subprocess
import sys
import time
import urllib.request
from pathlib import Path

from playwright.sync_api import sync_playwright

LOCAL = Path(os.environ["LOCALAPPDATA"])
PROGRAM = LOCAL / "Transcriptor local/transcriptor-local.exe"
PORT = 9333


def processes():
    lines = subprocess.run(["tasklist", "/fo", "csv", "/nh"], capture_output=True, text=True, errors="replace").stdout.splitlines()
    return [" ".join(x.replace('"', "").split(",")[i] for i in (0, 4)) for x in lines if "transcri" in x.lower() or "webview2" in x.lower()]


def connect(playwright):
    started = time.time()
    while time.time() - started < 90:
        try:
            pages = json.loads(urllib.request.urlopen(f"http://127.0.0.1:{PORT}/json", timeout=3).read())
            if any(p["type"] == "page" for p in pages):
                print(f"Ventana lista en {time.time() - started:.1f} s")
                page = playwright.chromium.connect_over_cdp(f"http://127.0.0.1:{PORT}").contexts[0].pages[0]
                page.on("console", lambda m: print("consola:", m.type, m.text))
                page.on("pageerror", lambda e: print("error de la página:", e))
                return page
        except OSError:
            time.sleep(0.5)
    raise SystemExit(f"la ventana no respondió. Procesos: {processes()}")


def main():
    models, audio, picture = map(Path, sys.argv[1:])
    data = LOCAL / "io.github.bravemilio15.transcriptor-local"
    assert not data.exists(), "solo para un equipo de pruebas limpio"
    env = os.environ | {"WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS": f"--remote-debugging-port={PORT}"}
    log = open("app.log", "w+", encoding="utf-8", errors="replace")
    app = subprocess.Popen([PROGRAM], env=env, stdout=log, stderr=log)
    try:
        with sync_playwright() as playwright:
            page = connect(playwright)

            def call(command, **args):
                code = "([c, a]) => window.__TAURI_INTERNALS__.invoke(c, a).then((v) => ({ ok: v ?? null }), (e) => ({ error: e }))"
                return page.evaluate(code, [command, args])

            page.get_by_text("Primero, el modelo").wait_for(timeout=60_000)
            page.get_by_role("button", name="Descargar").wait_for()
            print("Equipo:", call("device"))

            print("Modelos reconocidos:", call("import_models", folder=str(models.resolve())))
            page.reload()
            page.get_by_text("¿Qué quieres transcribir?").wait_for(timeout=60_000)
            print("Fuentes:", call("sources"))
            page.screenshot(path=picture)

            settings = call("boot")["ok"]["settings"]
            assert call("save_settings", settings=settings | {"keepAudio": True}) == {"ok": None}
            assert call("start_file", path=str(audio.resolve())) == {"ok": None}
            page.get_by_text("Cifrado en este equipo").wait_for(timeout=120_000)
            page.get_by_role("button", name="Leer la transcripción").click()
            page.get_by_text("Plaza de San Pedro").wait_for(timeout=10_000)
            print(page.locator("main").inner_text())

            # Reproduce de verdad: la posición avanza.
            page.get_by_role("button", name="Reproducir").click()
            page.wait_for_timeout(2500)
            print("Reproducción:", page.locator(".player span").inner_text())

            code = call("recovery_code")["ok"]
            assert code.count("-") == 13
            assert "error" in call("unlock", code="equivocado")
            print("Extensión:", call("install_extension"))
            host = data / "extension-host.json"
            assert Path(json.loads(host.read_text(encoding="utf-8"))["path"]).exists(), "el puente está donde dice"

            print("Procesos:", processes())

            # Cerrar la ventana la destruye y la app sigue; abrirla otra vez la trae de vuelta.
            subprocess.run(["powershell", "-NoProfile", "-Command", f"(Get-Process -Id {app.pid}).CloseMainWindow()"], check=True)
            time.sleep(4)
            assert app.poll() is None, "la app sigue en segundo plano"
            print("En segundo plano:", processes())
            subprocess.run([PROGRAM], env=env, timeout=30)
            page = connect(playwright)
            page.get_by_text("¿Qué quieres transcribir?").wait_for(timeout=30_000)
        print("Todo bien")
    finally:
        app.kill()
        log.seek(0)
        print("Registro de la app:", log.read())


if __name__ == "__main__":
    sys.exit(main())
