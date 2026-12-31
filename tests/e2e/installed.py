#!/usr/bin/env python3
"""Usa la app instalada en Windows como una persona: lee la pantalla y pulsa botones.

Con el modelo ligero de verdad y sin GPU. Solo para un equipo de pruebas limpio.

    pip install pywinauto pillow
    python tests/e2e/installed.py CARPETA_DE_MODELOS audio.wav captura.png

La parte de la bolita necesita una tarjeta de sonido, real o virtual.
"""

import base64
import ctypes
import io
import os
import shutil
import subprocess
import sys
import time
from pathlib import Path

import comtypes
from PIL import ImageGrab
from pywinauto import Desktop, mouse
from pywinauto.keyboard import send_keys

LOCAL = Path(os.environ["LOCALAPPDATA"])
PROGRAM = LOCAL / "Transcriptor local/transcriptor-local.exe"
DATA = LOCAL / "io.github.bravemilio15.transcriptor-local"
TITLE = "Transcriptor local"
BALL = TITLE + ": bolita"
PANEL = TITLE + ": panel"


def processes():
    lines = subprocess.run(["tasklist", "/fo", "csv", "/nh"], capture_output=True, text=True, errors="replace").stdout.splitlines()
    return [x.split('","')[0].strip('"') + " " + x.split('","')[-1].strip('"') for x in lines if "transcri" in x.lower() or "webview2" in x.lower()]


def own_use():
    """Memoria propia, sin contar la compartida, y procesador durante 10 segundos."""
    script = """
    $names = 'transcriptor-local', 'msedgewebview2'
    $before = (Get-Process $names | Measure-Object CPU -Sum).Sum
    Start-Sleep 10
    $cpu = (Get-Process $names | Measure-Object CPU -Sum).Sum - $before
    $all = Get-CimInstance Win32_PerfRawData_PerfProc_Process | Where-Object { $_.Name -match '^(transcriptor-local|msedgewebview2)' }
    $all | ForEach-Object { '    {0}: {1:N1} MB' -f $_.Name, ($_.WorkingSetPrivate / 1MB) }
    '    total: {0:N1} MB, procesador: {1:N2} s de 10' -f (($all | Measure-Object WorkingSetPrivate -Sum).Sum / 1MB), $cpu
    """
    return subprocess.run(["powershell", "-NoProfile", "-Command", script], capture_output=True, text=True, errors="replace").stdout


def window(title=TITLE):
    return Desktop(backend="uia").window(title=title, control_type="Window", found_index=0)


def elements(title=TITLE):
    try:
        return window(title).descendants()
    except Exception:  # la ventana está cambiando: se vuelve a leer
        return []


def names(title=TITLE):
    out = []
    for e in elements(title):
        name = e.element_info.name
        if name and (not out or out[-1] != name):
            out.append(name)
    return out


def wait(text, seconds=60, title=TITLE):
    started = time.time()
    while time.time() - started < seconds:
        seen = names(title)
        if any(text in n for n in seen):
            print(f"  «{text}» a los {time.time() - started:.1f} s")
            return seen
        time.sleep(0.5)
    raise AssertionError(f"no apareció «{text}». En pantalla: {names(title)}. Procesos: {processes()}")


def click(text, kinds=("Button", "RadioButton"), title=TITLE):
    for _ in range(20):
        for e in elements(title):
            if e.element_info.control_type in kinds and text in (e.element_info.name or ""):
                try:
                    e.iface_scroll_item.ScrollIntoView()  # puede estar más abajo
                    time.sleep(0.3)
                except Exception:  # los botones de Windows no lo tienen
                    pass
                e.click_input()
                return
        time.sleep(0.5)
    raise AssertionError(f"no hay un botón «{text}». En pantalla: {names(title)}")


def ball():
    """Centro de la bolita, que en su ventana está en (82, 62)."""
    r = window(BALL).wait("exists", 20).rectangle()
    scale = (r.right - r.left) / 164
    return int(r.left + 82 * scale), int(r.top + 62 * scale)


def press_ball():
    mouse.move(ball())
    time.sleep(1)  # si estaba escondida, sale
    mouse.click(coords=ball())


def drag(start, end, steps=30, pause=0.01):
    mouse.press(coords=start)
    for i in range(1, steps + 1):
        # `mouse.move` espera en cada paso: así no se puede lanzar nada.
        ctypes.windll.user32.SetCursorPos(*(round(a + (b - a) * i / steps) for a, b in zip(start, end)))
        time.sleep(pause)


def exists(title):
    return Desktop(backend="uia").window(title=title).exists()


def wall(shots, log):
    """La pared: se pega al lanzarla, sale hacia el cursor, y un clic la despega."""
    print("La pared y el clic derecho")
    width = ctypes.windll.user32.GetSystemMetrics(0)
    apart = lambda: width - ball()[0]
    mouse.move(ball())
    time.sleep(1)
    start = ball()
    drag(start, (width - 60, start[1]), 14)
    mouse.release(coords=(width - 60, start[1]))
    mouse.move((width // 2, 200))
    time.sleep(2)
    stuck = apart()
    shot(shots, "pared")
    y = ball()[1]
    mouse.move((width - 62, y))
    time.sleep(1.2)
    near = apart()
    shot(shots, "pared-cerca")
    mouse.move((width // 2, 200))
    time.sleep(1.5)
    print(f"  pegada a {stuck}, con el cursor cerca a {near}, al irse a {apart()}")
    assert stuck < 20 < near + 1 and near > stuck + 3 and abs(apart() - stuck) < 3
    mouse.move((width - 8, y))
    time.sleep(0.4)
    mouse.click(coords=(width - 8, y))
    time.sleep(0.18)
    shot(shots, "despega")
    time.sleep(1.5)
    print("  tras el clic, a", apart())
    assert 55 < apart() < 75 and not exists(PANEL)

    mouse.move(ball())
    time.sleep(0.8)
    mouse.right_click(coords=ball())
    print(" ", wait("Apagar la bolita", 20, PANEL))
    time.sleep(0.5)
    shot(shots, "menu")
    click("Minimizar", title=PANEL)
    mouse.move((width // 2, 200))
    time.sleep(2)
    assert apart() < 20, "minimizada, queda en la pared"
    mouse.move((width - 8, ball()[1]))
    time.sleep(1)
    mouse.right_click(coords=(width - 10, ball()[1]))
    wait("Ocultar por ahora", 20, PANEL)
    time.sleep(0.5)
    click("Ocultar por ahora", title=PANEL)
    time.sleep(2)
    assert not exists(BALL), "se oculta"
    launch(log).wait(30)
    time.sleep(4)
    assert apart() < 20, "vuelve al abrir la app, donde estaba"
    window().close()


def clock():
    """Por dónde va el reproductor, en segundos."""
    for n in names():
        if " de 0:" in n:
            minutes, seconds = n.split(" de ")[0].split(":")
            return int(minutes) * 60 + int(seconds)
    raise AssertionError(f"no hay reproductor: {names()}")


def reader(shots, video):
    print("Leer y escuchar")
    click("Reproducir")
    time.sleep(3)
    print("  a los 3 s va por", clock())
    assert 2 <= clock() <= 5
    click("Pausar")
    word = next(e for e in elements() if "Pedro" in e.element_info.name)
    word.click_input()
    time.sleep(1)
    at = clock()
    shot(shots, "lector")
    print("  «Pedro» suena en", at)
    assert at > 3
    click("Velocidad")
    wait("Velocidad 1.5", 5)

    launch(subprocess.DEVNULL, video.resolve()).wait(30)
    wait("Guardado", 90)
    click("Leer la transcripción")
    wait("Ocultar video", 20)
    click("Reproducir")
    time.sleep(2)
    shot(shots, "video")
    assert clock() >= 1


def floating(shots, sound, log):
    print("Bolita")
    noise = subprocess.Popen(["powershell", "-NoProfile", "-Command", f"$p = New-Object Media.SoundPlayer '{sound.resolve()}'; $p.PlayLooping(); Start-Sleep 400"])
    try:
        click("Capturar")
        wait("Powershell", 20)
        time.sleep(2)
        click("Powershell")
        click("Empezar a transcribir")
        click("Entendido")  # el recordatorio, solo la primera vez
        wait("Escuchando Powershell", 20)
        wait("San Pedro", 60)
        click("Terminar")
        wait("Guardado", 90)
        window().close()
        time.sleep(14)  # deja de mostrar el resultado y vuelve a reposo

        before = ball()
        mouse.move(before)
        time.sleep(1)
        start = ball()
        mouse.move(start)
        time.sleep(0.5)  # como la mano: el clic llega cuando la bolita ya notó el cursor
        mouse.press(coords=start)
        for i in range(1, 31):
            mouse.move((start[0] - i * 12, start[1] - i * 6))
            time.sleep(0.01)
        shot(shots, "arrastrada")
        time.sleep(0.6)
        mouse.release(coords=(start[0] - 360, start[1] - 180))
        time.sleep(1)
        after = ball()
        print("  arrastrada de", start, "a", after)
        assert abs(after[0] - start[0] + 360) < 8 and abs(after[1] - start[1] + 180) < 8

        press_ball()
        wait("¿Qué escucho?", 20, PANEL)
        wait("Suena ahora", 20, PANEL)
        shot(shots, "panel")
        click("Grabar", title=PANEL)
        time.sleep(10)
        shot(shots, "grabando")
        assert not Desktop(backend="uia").window(title=PANEL).exists(), "el panel se cierra al grabar"
        press_ball()
        print(" ", wait("Escuchando Powershell", 20, PANEL))
        click("Pausar", title=PANEL)
        wait("En pausa", 10, PANEL)
        shot(shots, "pausa")
        click("Terminar", title=PANEL)
        for _ in range(60):
            time.sleep(1)
            press_ball()
            time.sleep(1)
            if any("Guardado" in n for n in names(PANEL)):
                break
        else:
            raise AssertionError(f"la bolita no llegó a guardar: {names(PANEL)}")
        shot(shots, "guardado")
        click("Leer", title=PANEL)
        wait("Pedro", 30)
        time.sleep(1)
        click("Historial")
        time.sleep(1.5)
        shot(shots, "historial")

        print("Solo la bolita, sin la ventana")
        window().close()
        time.sleep(75)
        print("  Procesos:", processes())
        print(own_use())
        shot(shots, "sola")
        wall(shots, log)
        time.sleep(75)
        print("Pegada a la pared")
        print(own_use())
    finally:
        noise.kill()


def shot(folder, name):
    image = ImageGrab.grab()
    image.save(folder / f"{name}.png")
    if os.environ.get("CAPTURAS_EN_REGISTRO"):  # para verlas sin descargar nada
        small = io.BytesIO()
        image.save(small, "WEBP", quality=70)
        print(f"CAPTURA {name} {base64.b64encode(small.getvalue()).decode()}")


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
        time.sleep(3)  # la lista termina de llegar y mueve los botones
        click("Un audio o video")
        click("Elegir un archivo")
        wait("Elegir audios o videos", 30)
        time.sleep(4)  # el cuadro de Windows tarda en aceptar texto
        send_keys(str(audio.resolve()), with_spaces=True)
        send_keys("{ENTER}")
        wait("Guardado", 120)
        assert not exists(BALL), "la bolita no aparece sin pedirla"
        wait("Graba sin abrir la ventana", 10)
        shot(picture.parent, "sugerencia")
        click("Probar la bolita")
        time.sleep(3)
        assert exists(BALL)
        click("Leer la transcripción")
        print(wait("San", 20))
        ImageGrab.grab().save(picture)
        reader(picture.parent, Path(__file__).parents[1] / "fixtures/public/video.mp4")

        click("Ajustes")
        wait("Código de recuperación")
        click("Licencias")
        wait("Nemotron 3 Diarization")
        shot(picture.parent, "licencias")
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

        floating(picture.parent, audio, log)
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
