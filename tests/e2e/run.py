#!/usr/bin/env python3
"""Recorre la app real con un motor de mentira. Uso y requisitos en README.md."""

import json
import os
import shutil
import subprocess
import sys
import tempfile
import time
import urllib.error
import urllib.request
from contextlib import contextmanager
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
URL = "http://127.0.0.1:4444"
MODELS = {
    "cohere-transcribe-2.0-Q8_0.gguf": 2352361856,
    "cohere-transcribe-2.0-nano-Q8_0.gguf": 527797280,
    "Nemotron-3-Diarization-Q8_0.gguf": 108664384,
    "zipformer-small-audio-tagging.int8.onnx": 27038066,
    "audioset-labels.csv": 14675,
}


def request(method, path, body=None):
    data = None if body is None else json.dumps(body).encode()
    r = urllib.request.Request(URL + path, method=method, data=data, headers={"Content-Type": "application/json"})
    try:
        return json.loads(urllib.request.urlopen(r, timeout=60).read())["value"]
    except urllib.error.HTTPError as e:
        raise SystemExit(e.read().decode()) from e


class App:
    def __init__(self, program):
        options = {"tauri:options": {"application": str(program)}}
        self.path = "/session/" + request("POST", "/session", {"capabilities": {"alwaysMatch": options}})["sessionId"]

    def js(self, code):
        return request("POST", self.path + "/execute/sync", {"script": code, "args": []})

    def call(self, command, **args):
        code = """const done = arguments[arguments.length - 1];
        window.__TAURI_INTERNALS__.invoke(arguments[0], arguments[1]).then((v) => done({ ok: v ?? null }), (e) => done({ error: e }))"""
        return request("POST", self.path + "/execute/async", {"script": code, "args": [command, args]})

    def text(self):
        return self.js("return document.body.innerText")

    def click(self, name):
        found = self.js(f"const b = [...document.querySelectorAll('button')].find((b) => b.innerText.trim() === {json.dumps(name)}); b?.click(); return !!b")
        assert found, f"no hay un botón «{name}»"

    def wait(self, text, seconds=60):
        seen = []
        for _ in range(seconds * 4):
            seen.append(self.text())
            if text in seen[-1]:
                return seen
            time.sleep(0.25)
        raise AssertionError(f"no apareció «{text}»:\n{seen[-1]}")


@contextmanager
def workspace():
    """La app con el motor de mentira y datos propios: nunca toca los de la persona."""
    work = Path(tempfile.mkdtemp())
    try:
        for name, source in {"transcriptor-local": ROOT / "target/debug/transcriptor-local", "transcriber-engine": Path(__file__).with_name("fake_engine.py")}.items():
            shutil.copy(source, work / name)
            (work / name).chmod(0o755)
        os.environ |= {"XDG_DATA_HOME": str(work / "data"), "E2E_CRASHED": str(work / "crashed")}
        data = work / "data/io.github.bravemilio15.transcriptor-local"
        (data / "models").mkdir(parents=True)
        for name, size in MODELS.items():
            with open(data / "models" / name, "w") as f:
                f.truncate(size)  # vacíos: solo cuenta el tamaño
        yield work
    finally:
        shutil.rmtree(work, ignore_errors=True)


@contextmanager
def driver():
    process = subprocess.Popen(["tauri-driver"])
    time.sleep(2)
    try:
        yield
    finally:
        process.terminate()


def main():
    with workspace() as work, driver():
        check(work)
    print("Todo bien")


def check(work):
    data = work / "data/io.github.bravemilio15.transcriptor-local"
    note = work / "Nota de voz.ogg"
    tone = "aevalsrc=0.4*sin(300*2*PI*t)*(0.6+0.4*sin(9*t)):d=65:s=48000"
    subprocess.run(["ffmpeg", "-y", "-loglevel", "error", "-f", "lavfi", "-i", tone, "-c:a", "libopus", str(note)], check=True)

    short = work / "corto.ogg"
    subprocess.run(["ffmpeg", "-y", "-loglevel", "error", "-i", str(note), "-t", "5", str(short)], check=True)

    app = App(work / "transcriptor-local")
    app.wait("¿Qué quieres transcribir?")
    settings = app.call("boot")["ok"]["settings"]
    assert settings["keepAudio"] and settings["audioDays"] == 30 and settings["ball"] == "off", "así viene de fábrica"

    assert app.call("add_files", paths=[str(note)]) == {"ok": None}
    seen = app.wait("Cifrado en este equipo")
    assert any("El motor se cerró" in t for t in seen), "avisa cuando el motor se cae, y se recupera"

    app.click("Leer la transcripción")
    detail = app.wait("Persona 2")[-1]
    assert "Música" in detail and "Persona 1" in detail and "de 1:0" in detail

    found = app.call("list", search="segunda pers")["ok"]
    assert [s["title"] for s in found] == ["Nota de voz"] and found[0]["people"] == 2
    session = found[0]["id"]
    opened = app.call("open", id=session)["ok"]
    assert opened["original"] == {"name": "Nota de voz.ogg", "video": False}
    assert all(len(t) == len(x["text"].split()) for t, x in zip(opened["starts"], opened["segments"])), "cada palabra tiene su momento"
    assert "dura" in app.call("link", id=session, path=str(short))["error"]["message"], "no acepta otro audio"
    assert app.call("link", id=session, path=str(note)) == {"ok": None}
    app.call("name_speaker", id=session, speaker=1, name="Ana")
    assert app.call("export", id=session, path=str(work / "salida.srt")) == {"ok": ""}
    assert "Ana: Hola" in (work / "salida.srt").read_text(encoding="utf-8")

    about = app.call("about", id=session)["ok"]
    assert about == {"title": "Nota de voz", "audio": True, "original": {"extension": "ogg", "video": False}}
    assert app.call("save_audio", id=session, path=str(work / "bajado.ogg")) == {"ok": None}
    probe = ["ffprobe", "-v", "error", "-show_entries", "stream=codec_name:format=duration", "-of", "csv=p=0", str(work / "bajado.ogg")]
    kind, seconds = subprocess.run(probe, capture_output=True, text=True, check=True).stdout.split()
    assert kind == "opus" and abs(float(seconds) - 65) < 0.1, "el audio descargado dura lo mismo"
    assert app.call("save_original", id=session, path=str(work / "copia.ogg")) == {"ok": None}
    assert (work / "copia.ogg").read_bytes() == note.read_bytes()
    size = note.stat().st_size
    assert "error" in app.call("save_audio", id=session, path=str(note)) and note.stat().st_size == size, "no pisa el original"

    app.click("Historial")
    app.wait("Nota de voz", 10)
    app.js("""document.querySelector('[title="Cambiar el nombre"]').click()""")
    time.sleep(0.3)
    app.js("""const i = document.querySelector('input.name'); i.value = 'Entrevista'; i.blur()""")
    time.sleep(0.5)
    assert [s["title"] for s in app.call("list", search="")["ok"]] == ["Entrevista"], "cambia el nombre desde el historial"
    app.call("rename", id=session, title="Nota de voz")

    app.call("trash", id=session)
    assert app.call("list", search="")["ok"] == []
    app.call("restore", id=session)
    assert len(app.call("list", search="")["ok"]) == 1

    # Como hace Windows con "Abrir con": otra ejecución que entrega sus archivos a la primera.
    (work / "roto.ogg").write_text("esto no es un audio")
    for name in ("Uno.ogg", "Dos.ogg"):
        shutil.copy(note, work / name)
    subprocess.run([work / "transcriptor-local", "Uno.ogg", "roto.ogg", "Dos.ogg"], cwd=work, timeout=30, check=True)
    seen = app.wait("2 audios guardados", 90)
    assert any("Sigue otro audio" in t and "Dos" in t for t in seen), "muestra lo que espera"
    assert "roto.ogg" in seen[-1], "explica cuál no pudo leer, sin detener a los demás"
    assert {s["title"] for s in app.call("list", search="")["ok"]} == {"Nota de voz", "Uno", "Dos"}
    app.click("Ver en el historial")

    app.js("""const d = new DataTransfer(); d.items.add(new File([new Uint8Array([1, 2, 3])], 'Pegado ñ.ogg'));
    document.body.dispatchEvent(new ClipboardEvent('paste', { clipboardData: d, bubbles: true, cancelable: true }))""")
    app.wait("Pegado ñ.ogg", 10)
    assert "error" in app.call("unlock", code="equivocado")
    saved = b"".join(p.read_bytes() for p in data.rglob("*") if p.is_file() and "models" not in p.parts and p.suffix in (".db", ".db-wal", ".audio"))
    assert saved and b"segunda persona" not in saved, "lo guardado no se puede leer"
    request("DELETE", app.path)


if __name__ == "__main__":
    sys.exit(main())
