#!/usr/bin/env python3
"""Prueba la captura de una sola app con PipeWire, sin tarjeta de sonido.

Crea una salida y un micrófono virtuales y pone a sonar dos programas a la vez.

    sudo apt install pipewire pipewire-pulse wireplumber pulseaudio-utils ffmpeg
    dbus-run-session -- python3 tests/e2e/sound_linux.py
"""

import os
import shutil
import subprocess
import sys
import tempfile
import time
from contextlib import contextmanager
from pathlib import Path


@contextmanager
def sound(work):
    """Un servidor de sonido propio: nunca toca el de la persona que ejecuta la prueba.

    Entrega una función que pone a sonar algo desde un programa con el nombre que se pida.
    """
    folder = work / "sonido"
    folder.mkdir(mode=0o700)
    os.environ |= {"PIPEWIRE_RUNTIME_DIR": str(folder), "PULSE_RUNTIME_PATH": str(folder / "pulse"), "XDG_STATE_HOME": str(folder)}
    os.environ["PULSE_SERVER"] = f"unix:{folder}/pulse/native"
    # WirePlumber por partes: la de Bluetooth necesita una sesión de escritorio y sin ella se cierra.
    servers = (["pipewire"], ["wireplumber", "-c", "main.conf"], ["wireplumber", "-c", "policy.conf"], ["pipewire-pulse"])
    running = []

    def play(program, what, target="salida"):
        """`what`: un archivo WAV, o la frecuencia de un tono."""
        wav = what
        if isinstance(what, int):
            wav = folder / f"{what}.wav"
            subprocess.run(["ffmpeg", "-loglevel", "error", "-f", "lavfi", "-i", f"sine={what}:d=60,volume=2", "-ar", "48000", str(wav)], check=True)
        # Una copia con otro nombre es, para el sistema, otro programa.
        if not (folder / program).exists():
            shutil.copy(shutil.which("pacat"), folder / program)
        running.append(subprocess.Popen([folder / program, "--playback", "--file-format=wav", f"--device={target}", str(wav)]))

    try:
        for command in servers:
            running.append(subprocess.Popen(command, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL))
            time.sleep(0.5)
        for _ in range(50):
            if subprocess.run(["pactl", "info"], capture_output=True).returncode == 0:
                break
            time.sleep(0.2)
        for name in ("salida", "voz"):
            subprocess.run(["pactl", "load-module", "module-null-sink", f"sink_name={name}"], check=True, stdout=subprocess.DEVNULL)
        subprocess.run(["pactl", "load-module", "module-remap-source", "source_name=micro", "master=voz.monitor"], check=True, stdout=subprocess.DEVNULL)
        time.sleep(1)
        subprocess.run(["pactl", "set-default-source", "micro"], check=True)
        yield play
    finally:
        for p in reversed(running):
            p.kill()
            p.wait()


def main():
    command = ["cargo", "test", "--locked", "-p", "capture-linux"]
    subprocess.run([*command, "--no-run"], check=True)
    with tempfile.TemporaryDirectory() as folder, sound(Path(folder)) as play:
        play("microfono", 300, "voz")
        play("otra-app", 1000)
        play("una-app", 440)
        test = subprocess.Popen([*command, "--", "--ignored", "--nocapture"])
        # La misma app abre otra salida con la captura ya en marcha.
        time.sleep(4)
        play("una-app", 700)
        return test.wait()


if __name__ == "__main__":
    sys.exit(main())
