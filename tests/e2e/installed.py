#!/usr/bin/env python3
"""Usa la app instalada en Windows como una persona: lee la pantalla y pulsa botones.

Con el modelo ligero de verdad y sin GPU. Solo para un equipo de pruebas limpio.

    pip install pywinauto pillow
    python tests/e2e/installed.py CARPETA_DE_MODELOS audio.wav captura.png
"""

import ctypes
import os
import shutil
import subprocess
import sys
import time
from pathlib import Path

import comtypes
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


class Handler(comtypes.IUnknown):
    _iid_ = comtypes.GUID("{F04061AC-1659-4A3F-A954-775AA57FC083}")
    _methods_ = [
        comtypes.STDMETHOD(ctypes.HRESULT, "GetName", [ctypes.POINTER(ctypes.c_wchar_p)]),
        comtypes.STDMETHOD(ctypes.HRESULT, "GetUIName", [ctypes.POINTER(ctypes.c_wchar_p)]),
    ]


class Handlers(comtypes.IUnknown):
    _iid_ = comtypes.GUID("{973810AE-9599-4B88-9E4D-6EE98C9552DA}")
    _methods_ = [comtypes.STDMETHOD(ctypes.HRESULT, "Next", [ctypes.c_ulong, ctypes.POINTER(ctypes.POINTER(Handler)), ctypes.POINTER(ctypes.c_ulong)])]


def open_with(extension):
    """Los programas que Windows ofrece en "Abrir con", preguntados a Windows."""
    found, out = ctypes.POINTER(Handlers)(), []
    ctypes.oledll.shell32.SHAssocEnumHandlers(ctypes.c_wchar_p(extension), 0, ctypes.byref(found))
    while True:
        one, count, name = ctypes.POINTER(Handler)(), ctypes.c_ulong(), ctypes.c_wchar_p()
        found.Next(1, ctypes.byref(one), ctypes.byref(count))
        if not count.value:
            return out
        one.GetUIName(ctypes.byref(name))
        out.append(name.value)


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

        print("Enviar audios desde Windows")
        for extension in (".ogg", ".opus", ".mp3", ".mp4"):
            programs = open_with(extension)
            print(f"  Abrir con, {extension}: {programs}")
            assert TITLE in programs, f"no está en «Abrir con» para {extension}"
        first, second = (audio.with_name(n).resolve() for n in ("Nota ñ 1.wav", "Nota 2.wav"))
        for copy in (first, second):
            shutil.copy(audio, copy)
        os.startfile(first, "TranscriptorLocal")  # clic derecho, Transcribir
        wait("Nota ñ 1", 30)
        launch(log, second).wait(30)
        wait("2 audios guardados", 180)

        print("Pegar un archivo copiado")
        subprocess.run(["powershell", "-NoProfile", "-Command", f"Set-Clipboard -LiteralPath '{second}'"], check=True)
        window().set_focus()
        send_keys("^v")
        wait("Transcribiendo Nota 2", 30)
        wait("Guardado", 120)
        ImageGrab.grab().save(picture)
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
