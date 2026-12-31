#!/usr/bin/env python3
"""Usa la app instalada desde el .deb, con el modelo ligero de verdad y sin GPU.

    python3 tests/e2e/installed_linux.py CARPETA_DE_MODELOS audio.wav captura.png

Requisitos en README.md. No toca los datos de la persona: usa una carpeta aparte.
"""

import os
import shutil
import subprocess
import sys
import tempfile
import time
from pathlib import Path

import run
from sound_linux import sound

PROGRAM = "/usr/bin/transcriptor-local"
DESKTOP = Path("/usr/share/applications/Transcriptor local.desktop")


def saved(app, title, seconds=120):
    for _ in range(seconds * 2):
        for s in app.call("list", search="")["ok"]:
            if s["title"] == title and s["state"] == "done":
                return s
        time.sleep(0.5)
    raise AssertionError(f"no se guardó «{title}»: {app.call('list', search='')}\n{app.text()}")


def said(app, word):
    found = app.call("list", search=word)["ok"]
    assert found, f"el texto no dice «{word}»"
    return [s["title"] for s in found]


def main():
    models, audio, picture = (Path(p).resolve() for p in sys.argv[1:])
    work = Path(tempfile.mkdtemp())
    os.environ["XDG_DATA_HOME"] = str(work / "data")
    # El escritorio busca la app en estas carpetas.
    os.environ.setdefault("XDG_DATA_DIRS", "/usr/local/share:/usr/share")
    try:
        with sound(work) as play, run.driver():
            app = run.App(PROGRAM)
            print("Primera vez")
            app.wait("Primero, el modelo")
            run.request("DELETE", app.path)
            subprocess.run(["pkill", "-x", "transcriptor-lo"], check=False)
            time.sleep(1)

            print("Con los modelos")
            data = work / "data/io.github.bravemilio15.transcriptor-local"
            shutil.copytree(models, data / "models", dirs_exist_ok=True)
            app = run.App(PROGRAM)
            app.wait("¿Qué quieres transcribir?")

            print("Abrir con, desde el escritorio")
            for kind in ("audio/ogg", "audio/mpeg", "video/mp4"):
                known = subprocess.run(["gio", "mime", kind], capture_output=True, text=True).stdout
                assert DESKTOP.name in known, f"no está en «Abrir con» para {kind}: {known}"
            note = work / "Nota ñ 1.wav"
            shutil.copy(audio, note)
            subprocess.run(["gio", "launch", str(DESKTOP), str(note)], check=True)
            saved(app, "Nota ñ 1")
            print("  dice Pedro:", said(app, "Pedro"))

            print("En vivo, desde otro programa")
            play("reproductor", audio)
            time.sleep(1)
            source = next(a for a in app.call("sources")["ok"]["apps"] if a["process"] == "reproductor")
            app.call("save_settings", settings=app.call("boot")["ok"]["settings"] | {"consent": True})
            app.call("start_app", source=source)
            time.sleep(14)
            app.call("control", action="stop")
            saved(app, source["name"])
            titles = said(app, "Pedro")
            print("  dice Pedro:", titles)
            assert source["name"] in titles
            subprocess.run(["import", "-window", "root", str(picture)], check=True)
        print("Todo bien")
    finally:
        subprocess.run(["pkill", "-x", "transcriptor-lo"], check=False)
        shutil.rmtree(work, ignore_errors=True)


if __name__ == "__main__":
    main()
