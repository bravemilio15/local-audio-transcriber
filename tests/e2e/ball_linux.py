#!/usr/bin/env python3
"""Usa la bolita en Linux como una persona: la arrastra, la lanza, abre su panel y graba.

Corre en Sway sin pantalla, con dos monitores de distinta escala. Requisitos en README.md.
Con `--x11` prueba el camino de los escritorios sin capas, en uno X11 con una sola pantalla.
"""

import json
import os
import subprocess
import sys
import time
from pathlib import Path

import run
from mouse import Mouse
from sound_linux import sound

X11 = "--x11" in sys.argv
SHOTS = Path(os.environ.get("CAPTURAS", "/tmp/capturas-bolita"))


def sway(*command):
    return subprocess.run(["swaymsg", *command], check=True, capture_output=True, text=True).stdout


LEFT, RIGHT = 0x110, 0x111


class Xdotool:
    """Lo mismo que `Mouse`, en X11."""

    def move(self, x, y):
        subprocess.run(["xdotool", "mousemove", str(round(x)), str(round(y))], check=True)

    def press(self, down, button=LEFT):
        subprocess.run(["xdotool", "mousedown" if down else "mouseup", "1" if button == LEFT else "3"], check=True)


def click(x, y, button=LEFT):
    mouse.move(x, y)
    time.sleep(0.15)
    mouse.press(True, button)
    time.sleep(0.05)
    mouse.press(False, button)


def drag(start, end, seconds, pause=0.3, check=None):
    mouse.move(*start)
    time.sleep(0.2)
    mouse.press(True)
    steps = max(4, round(seconds * 90))
    for i in range(1, steps + 1):
        mouse.move(*(a + (b - a) * i / steps for a, b in zip(start, end)))
        time.sleep(seconds / steps)
    time.sleep(pause)
    if check:
        check()
    mouse.press(False)


def shot(name):
    SHOTS.mkdir(parents=True, exist_ok=True)
    subprocess.run([*(["import", "-window", "root"] if X11 else ["grim"]), str(SHOTS / f"{name}.png")], check=True)


def picture():
    """Colores de todo el escritorio, un punto por unidad lógica."""
    raw = subprocess.run(["grim", "-s", "1", "-t", "ppm", "-"], check=True, capture_output=True).stdout
    _, size, _, pixels = raw.split(b"\n", 3)
    w, h = map(int, size.split())
    return w, h, pixels


def ball():
    """Centro de lo que cambió frente al escritorio vacío."""
    if X11:  # sin transparencia no se puede medir el dibujo: se pregunta por la ventana
        found = subprocess.run(["xdotool", "search", "--onlyvisible", "--name", "bolita$", "getwindowgeometry", "--shell"], capture_output=True, text=True).stdout
        at = dict(line.split("=") for line in found.split())
        return (int(at["X"]) + 82, int(at["Y"]) + 62) if at else None
    w, _, now = picture()
    spots = [(i // 3 % w, i // 3 // w) for i in range(0, len(now), 3) if abs(now[i] - EMPTY[i]) + abs(now[i + 2] - EMPTY[i + 2]) > 60]
    if not spots:
        return None
    xs, ys = sorted(s[0] for s in spots), sorted(s[1] for s in spots)
    return (xs[0] + xs[-1]) / 2, (ys[0] + ys[-1]) / 2


def panel():
    if X11:
        return bool(subprocess.run(["xdotool", "search", "--onlyvisible", "--name", "panel$"], capture_output=True, text=True).stdout)
    return abs(ball()[0] - 900) > 50  # lo que se ve ya no es solo la bolita


def near(a, b, gap=14):
    assert a and abs(a[0] - b[0]) < gap and abs(a[1] - b[1]) < gap, f"está en {a} y no en {b}"


def main():
    global EMPTY, mouse
    time.sleep(1)
    if X11:
        mouse = Xdotool()
    else:
        EMPTY = picture()[2]
        sway("seat - cursor set 0 0")
        mouse = Mouse()
    with run.workspace() as work, sound(work) as play, run.driver():
        app = run.App(work / "transcriptor-local")
        app.wait("¿Qué quieres transcribir?")
        settings = app.call("boot")["ok"]["settings"] | {"ball": "always", "ballOffered": True, "consent": True}
        app.call("save_settings", settings=settings)
        time.sleep(4)
        if X11:
            subprocess.run(["xdotool", "search", "--name", "^Transcriptor local$", "windowminimize"], check=True)
        else:
            sway("[title=^Transcriptor.local$] move scratchpad")
        time.sleep(1)
        shot("1-reposo")
        start = ball()
        print("aparece en", start)

        # En un borde se esconde a medias, y sale cuando el cursor la toca.
        mouse.move(start[0] - 6, start[1])
        time.sleep(0.8)
        drag(ball(), (600, 400), 0.8)
        time.sleep(0.8)
        near(ball(), (600, 400))
        shot("2-arrastrada")

        drag(ball(), (85, 420), 1.2)
        time.sleep(1.2)
        shot("3-al-lado")
        near(ball(), (40, 420), 20)

        # Quieta en un lado se esconde a medias, y sale cuando el cursor la toca.
        time.sleep(3)
        mouse.move(10, 420)
        time.sleep(0.6)
        drag((40, 420), (700, 500), 0.5)
        time.sleep(0.8)
        near(ball(), (700, 500))

        drag(ball(), (60, 520), 0.25, pause=0)
        mouse.move(500, 100)
        time.sleep(1.5)
        shot("4-pegada")
        stuck = ball()
        assert stuck[0] < 30, f"no se pegó: {stuck}"
        mouse.move(20, 520)
        time.sleep(1)
        shot("5-asomada")
        assert ball()[0] > stuck[0] + 1.5, "no sale al acercar el cursor"
        click(20, 520)
        time.sleep(1.2)
        shot("6-despegada")
        free = ball()
        assert free[0] > 45, f"no se despegó: {free}"

        if not X11:
            # Hacia la otra pantalla, que tiene otra escala.
            def edge():
                shot("7-cruzando")
                near(ball(), (1707, 560), 40)

            def across():
                shot("7-en-la-mano")
                near(ball(), (2300, 600), 30)

            # En la mano no se pierde de vista: ni a medio cruzar ni del otro lado.
            drag(free, (1000, 540), 0.5)
            time.sleep(1)
            drag(ball(), (1707, 560), 0.8, pause=0.8, check=edge)
            time.sleep(1)
            drag(ball(), (1000, 540), 0.8)
            time.sleep(1.2)
            drag(ball(), (2300, 600), 1, check=across)
            time.sleep(1.2)
            shot("7-otra-pantalla")
            near(ball(), (2300, 600), 30)
        drag(ball(), (900, 480), 1)
        time.sleep(1.2)
        near(ball(), (900, 480))

        play("una-app", 440)
        time.sleep(1)
        click(900, 480)
        time.sleep(2.5)
        shot("8-panel")
        assert panel(), "no se abrió el panel"
        # Un clic en cualquier otro lugar lo cierra.
        if X11:  # ahí cuenta pasar a otra ventana
            subprocess.run(["xdotool", "search", "--name", "^Transcriptor local$", "windowactivate"], check=True)
        else:
            click(300, 800)
        time.sleep(1)
        assert not panel(), "no se cerró el panel"
        near(ball(), (900, 480))
        shot("9-cerrado")

        apps = app.call("sources")["ok"]["apps"]
        source = next(a for a in apps if a["process"] == "una-app")
        assert source["playing"], apps
        app.call("start_app", source=source)
        time.sleep(5)
        shot("10-grabando")
        app.call("control", action="stop")
        for _ in range(40):
            found = app.call("list", search="")["ok"]
            if found and found[0]["state"] == "done":
                break
            time.sleep(0.5)
        print(json.dumps(found, ensure_ascii=False))
        assert found[0]["duration_ms"] > 3500 and found[0]["state"] == "done"
        time.sleep(1)
        shot("11-guardado")
    print("Todo bien")


if __name__ == "__main__":
    main()
