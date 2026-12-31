#!/usr/bin/env python3
"""Usa la app instalada en Windows como una persona: lee la pantalla y pulsa botones.

Con el modelo ligero de verdad y sin GPU. Solo para un equipo de pruebas limpio.

    pip install pywinauto pillow
    python tests/e2e/installed.py CARPETA_DE_MODELOS audio.wav captura.png
"""

import os
import shutil
import subprocess
import sys
import time
from pathlib import Path

from PIL import ImageGrab
from pywinauto import Desktop
from pywinauto.keyboard import send_keys

LOCAL = Path(os.environ["LOCALAPPDATA"])
PROGRAM = LOCAL / "Transcriptor local/transcriptor-local.exe"
DATA = LOCAL / "io.github.bravemilio15.transcriptor-local"
TITLE = "Transcriptor local"


def processes():
    lines = subprocess.run(["tasklist", "/fo", "csv", "/nh"], capture_output=True, text=True, errors="replace").stdout.splitlines()
    return [x.split('","')[0].strip('"') + " " + x.split('","')[-1].strip('"') for x in lines if "transcri" in x.lower() or "webview2" in x.lower()]


def window():
    return Desktop(backend="uia").window(title=TITLE, control_type="Window", found_index=0)


def elements():
    try:
        return window().descendants()
    except Exception:  # la ventana está cambiando: se vuelve a leer
        return []


def names():
    out = []
    for e in elements():
        name = e.element_info.name
        if name and (not out or out[-1] != name):
            out.append(name)
    return out


def wait(text, seconds=60):
    started = time.time()
    while time.time() - started < seconds:
        seen = names()
        if any(text in n for n in seen):
            print(f"  «{text}» a los {time.time() - started:.1f} s")
            return seen
        time.sleep(0.5)
    raise AssertionError(f"no apareció «{text}». En pantalla: {names()}. Procesos: {processes()}")


def click(text, kinds=("Button", "RadioButton")):
    for _ in range(20):
        for e in elements():
            if e.element_info.control_type in kinds and text in (e.element_info.name or ""):
                e.click_input()
                return
        time.sleep(0.5)
    raise AssertionError(f"no hay un botón «{text}». En pantalla: {names()}")


def launch(log, *args):
    return subprocess.Popen([PROGRAM, *args], stdout=log, stderr=log)


def main():
    models, audio, picture = map(Path, sys.argv[1:])
    assert not DATA.exists(), "solo para un equipo de pruebas limpio"
    log = open("app.log", "w+", encoding="utf-8", errors="replace")
    app = launch(log)
    try:
        print("Primera vez")
        wait("Primero, el modelo", 90)
        wait("Sin tarjeta gráfica dedicada")
        app.kill()
        app.wait()

        print("Con los modelos")
        shutil.copytree(models, DATA / "models", dirs_exist_ok=True)
        app = launch(log)
        wait("¿Qué quieres transcribir?", 90)
        click("Un audio o video")
        click("Elegir un archivo")
        time.sleep(3)
        send_keys(str(audio.resolve()), with_spaces=True)
        send_keys("{ENTER}")
        wait("Guardado", 120)
        click("Leer la transcripción")
        print(wait("Plaza de San Pedro", 20))
        ImageGrab.grab().save(picture)

        click("Ajustes")
        wait("Código de recuperación")
        click("Historial")
        wait("Hoy, ")
        print("Procesos:", processes())

        print("Segundo plano")
        window().close()
        time.sleep(4)
        assert app.poll() is None, "la app sigue sin la ventana"
        print("Procesos:", processes())
        launch(log).wait(30)
        wait("¿Qué quieres transcribir?", 60)
        print("Todo bien")
    except BaseException:
        ImageGrab.grab().save(picture)
        raise
    finally:
        app.kill()
        log.seek(0)
        print("Registro de la app:", log.read())


if __name__ == "__main__":
    sys.exit(main())
