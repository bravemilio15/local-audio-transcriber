"""Escucha una sola aplicación durante unos segundos y muestra la transcripción.

El audio se queda en memoria y se descarta al terminar, salvo con --guardar.
El texto se guarda en resultados/, que no se sube al repositorio.
"""

from __future__ import annotations

import argparse
import datetime as dt
import sys
import time
import wave

import numpy as np

import fase0
from fase0 import HZ


def apps_que_suenan(segundos: float = 2.0) -> dict[str, dict[int, float]]:
    """Nivel máximo de cada proceso con audio, agrupado por aplicación."""
    from pycaw.pycaw import AudioUtilities, IAudioMeterInformation

    apps: dict[str, dict[int, float]] = {}
    fin = time.monotonic() + segundos
    while time.monotonic() < fin:
        for s in AudioUtilities.GetAllSessions():
            if s.Process:
                nivel = s._ctl.QueryInterface(IAudioMeterInformation).GetPeakValue()
                pids = apps.setdefault(s.Process.name(), {})
                pids[s.ProcessId] = max(pids.get(s.ProcessId, 0.0), nivel)
        time.sleep(0.1)
    return apps


def elegir(apps: dict[str, dict[int, float]], pedida: str | None) -> tuple[str, int]:
    """Aplicación y proceso que más suena dentro de ella."""
    suenan = {n: p for n, p in apps.items() if max(p.values()) > 0.001}
    if pedida:
        suenan = {n: p for n, p in suenan.items() if pedida.lower() in n.lower()}
        if not suenan:
            raise SystemExit(f"'{pedida}' no está sonando. Con audio abierto: {', '.join(apps) or 'ninguna'}")
    if not suenan:
        raise SystemExit("Ninguna aplicación está sonando.")
    if len(suenan) > 1:
        raise SystemExit("Suenan varias: " + ", ".join(suenan) + ". Elige una con --app NOMBRE")
    nombre, pids = next(iter(suenan.items()))
    return nombre, max(pids, key=pids.get)


def a_16k(pcm: np.ndarray, hz: int = 48_000) -> np.ndarray:
    """De estéreo intercalado float32 a mono de 16 kHz."""
    import av

    mono = pcm.reshape(-1, 2).mean(axis=1)  # promedio: sin saturar
    cuadro = av.AudioFrame.from_ndarray(mono.reshape(1, -1), format="flt", layout="mono")
    cuadro.sample_rate = hz
    conv = av.AudioResampler(format="flt", layout="mono", rate=HZ)
    partes = [x.to_ndarray().reshape(-1) for x in [*conv.resample(cuadro), *conv.resample(None)]]
    return np.concatenate(partes).astype(np.float32)


def capturar(pid: int, segundos: int) -> np.ndarray:
    from proctap import ProcessAudioCapture

    trozos: list[bytes] = []
    with ProcessAudioCapture(pid, on_data=lambda datos, _: trozos.append(datos)):
        ini = time.monotonic()
        while (va := time.monotonic() - ini) < segundos:
            print(f"\r  Escuchando: {va:3.0f} de {segundos} s ", end="", flush=True)
            time.sleep(0.5)
    print()
    if not trozos:
        raise SystemExit("No llegó audio de esa aplicación.")
    return a_16k(np.frombuffer(b"".join(trozos), np.float32).copy())


def guardar_wav(pcm: np.ndarray, ruta) -> None:
    ruta.parent.mkdir(parents=True, exist_ok=True)
    with wave.open(str(ruta), "wb") as w:
        w.setnchannels(1)
        w.setsampwidth(2)
        w.setframerate(HZ)
        w.writeframes((np.clip(pcm, -1, 1) * 32767).astype("<i2").tobytes())


def hora(ms: int) -> str:
    return f"{ms // 60000}:{ms // 1000 % 60:02d}"


def en_lineas(r) -> list[str]:
    """Una línea por frase, con su tiempo. Corta en la puntuación final o en pausas de un segundo."""
    if not r.words:
        return [r.text]
    lineas, frase = [], []
    for i, p in enumerate(r.words):
        frase.append(p)
        sigue = r.words[i + 1] if i + 1 < len(r.words) else None
        if sigue is None or p.text.rstrip().endswith((".", "?", "!", "\u2026")) or sigue.t0_ms - p.t1_ms > 1000:
            lineas.append(f"[{hora(frase[0].t0_ms)}] " + " ".join(x.text.strip() for x in frase))
            frase = []
    return lineas


def transcribir(clave: str, motor: str, pcm: np.ndarray) -> str:
    import transcribe_cpp as t

    ruta = fase0.modelo(*fase0.VOZ[clave])
    antes = fase0.vram()
    with fase0.Pico() as pico, t.Model(ruta, backend=motor) as m, m.session() as s:
        s.run(np.zeros(HZ, np.float32), language="es")
        ini = time.perf_counter()
        r = s.run(pcm, language="es")
        tarda = time.perf_counter() - ini
        equipo = m.device.description
    memoria = f", {pico.maximo - antes} MB de GPU" if antes is not None else ""
    dur = len(pcm) / HZ
    return "\n".join([f"## {clave}", "", f"{dur:.0f} s de audio en {tarda:.1f} s ({dur / tarda:.0f}x){memoria}. {equipo}", "",
                      *en_lineas(r), ""])


def main() -> int:
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--app", help="parte del nombre, por ejemplo msedge, chrome o discord")
    p.add_argument("--segundos", type=int, default=60)
    p.add_argument("--modelos", nargs="*", choices=list(fase0.VOZ), default=["nano"])
    p.add_argument("--motor", choices=["auto", "vulkan", "cuda", "cpu"], default="auto")
    p.add_argument("--guardar", action="store_true", help="guarda el audio en datos/ para repetir comparaciones")
    a = p.parse_args()

    for k in a.modelos:  # primero las descargas, para no perder el momento
        fase0.modelo(*fase0.VOZ[k])
    nombre, pid = elegir(apps_que_suenan(), a.app)
    print(f"Capturando solo {nombre}")
    pcm = capturar(pid, a.segundos)
    marca = dt.datetime.now().strftime("%Y%m%d-%H%M%S")
    if float(np.abs(pcm).max()) < 0.001:
        raise SystemExit("Se capturó silencio. Revisa que la aplicación siga sonando.")
    if a.guardar:
        guardar_wav(pcm, fase0.DATOS / f"vivo-{marca}.wav")

    texto = f"# En vivo: {nombre}\n\n"
    for k in a.modelos:
        print(f"Transcribiendo con {k}...")
        texto += transcribir(k, a.motor, pcm) + "\n"
    fase0.RESULTADOS.mkdir(exist_ok=True)
    salida = fase0.RESULTADOS / f"vivo-{marca}.md"
    salida.write_text(texto, encoding="utf-8")
    print("\n" + texto + f"Guardado en {salida}")
    return 0


if __name__ == "__main__":
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8")
    raise SystemExit(main())
