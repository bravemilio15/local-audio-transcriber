#!/usr/bin/env python3
"""Prueba la captura de una sola app con sonido de verdad, en Windows.

Abre una ventana que suena desde un trozo de Edge (WebView2), igual que WhatsApp, y otro
programa que suena a la vez. Necesita una tarjeta de sonido, real o virtual.

    pip install pywebview pywinauto
    python tests/e2e/sound.py
"""

import os
import subprocess
import sys
import tempfile
import time
import wave
from array import array
from math import pi, sin
from pathlib import Path

PAGE = """<button onclick="
  const c = new AudioContext(), o = c.createOscillator(), g = c.createGain();
  o.frequency.value = 440; g.gain.value = 0; o.connect(g).connect(c.destination); o.start();
  let on = false; const turn = () => { on = !on; g.gain.value = on ? 0.3 : 0; }; turn(); setInterval(turn, 4000);
  this.textContent = 'Sonando';">Sonar</button>"""


def window():
    import webview

    webview.create_window("Prueba de sonido", html=PAGE)
    webview.start(gui="edgechromium")


def click():
    from pywinauto import Desktop

    for _ in range(60):
        try:
            Desktop(backend="uia").window(title="Prueba de sonido").child_window(title="Sonar", control_type="Button").click_input()
            return
        except Exception:
            time.sleep(1)
    raise SystemExit("la ventana de prueba no abrió")


def main():
    tone = Path(tempfile.gettempdir()) / "1000hz.wav"
    with wave.open(str(tone), "wb") as w:
        w.setnchannels(1)
        w.setsampwidth(2)
        w.setframerate(48000)
        w.writeframes(array("h", (int(9000 * sin(2 * pi * 1000 * i / 48000)) for i in range(48000))).tobytes())
    other = subprocess.Popen(["powershell", "-NoProfile", "-Command", f"$p = New-Object Media.SoundPlayer '{tone}'; $p.PlayLooping(); Start-Sleep 300"])
    # Con pythonw, para que Windows la vea como un programa distinto de esta prueba.
    program = Path(sys.executable).with_name("pythonw.exe")
    chat = subprocess.Popen([program, __file__, "ventana"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    try:
        click()
        env = os.environ | {"SOUND_APP": program.name}
        command = ["cargo", "test", "--locked", "-p", "capture-windows", "--", "--ignored", "--nocapture"]
        return subprocess.run(command, env=env).returncode
    finally:
        chat.kill()
        other.kill()


if __name__ == "__main__":
    sys.exit(window() if "ventana" in sys.argv else main())
