"""Fase 0: comprueba en esta PC los riesgos del proyecto antes de escribir la app.

Mide memoria de GPU, velocidad y errores de cada modelo, prueba la separación de
personas y muestra qué aplicaciones y micrófonos detecta Windows.
No graba nada y no envía nada: solo descarga modelos y audios de prueba.
"""

from __future__ import annotations

import argparse
import csv
import datetime as dt
import hashlib
import json
import platform
import re
import subprocess
import sys
import tarfile
import threading
import time
import unicodedata
import urllib.parse
import urllib.request
from pathlib import Path

import numpy as np

AQUI = Path(__file__).resolve().parent
RAIZ = AQUI.parents[1]
MODELOS = RAIZ / "models"
DATOS = AQUI / "datos"
RESULTADOS = AQUI / "resultados"
HZ = 16_000
AGENTE = "local-audio-transcriber/fase0 (https://github.com/bravemilio15/local-audio-transcriber)"

HF = "https://huggingface.co"
VOZ = {
    "cohere": ("handy-computer/cohere-transcribe-2.0-gguf", "cohere-transcribe-2.0-Q8_0.gguf"),
    "nano": ("handy-computer/cohere-transcribe-2.0-nano-gguf", "cohere-transcribe-2.0-nano-Q8_0.gguf"),
    "qwen": ("handy-computer/qwen3-asr-1.7b-gguf", "Qwen3-ASR-1.7B-Q8_0.gguf"),
}
PERSONAS = ("handy-computer/Nemotron-3-Diarization-gguf", "Nemotron-3-Diarization-Q8_0.gguf")

COMMONS = "https://commons.wikimedia.org/wiki/Special:FilePath/"
# nombre corto, archivo en Wikimedia Commons, autor, licencia
AUDIOS = [
    ("entrevista", "Marc Miquel y Francesc Fort hablan del plan estratégico Wikimedia 2030.webm",
     "Francesc Fort", "CC BY-SA 3.0"),
    ("charla-dos", "EsLibre2020 19S.P1.02 - Katia Leal Algara, Juan González Gómez - RISC-V en asignaturas de "
     "Arquitectura de Computadores.webm", "Congreso esLibre", "CC BY-SA 4.0"),
    ("charla-una", "EsLibre2020 19S.P1.08 - Jorge Aguilera - Doc-As-Code.webm", "Congreso esLibre", "CC BY-SA 4.0"),
]
MUESTRAS = "https://raw.githubusercontent.com/handy-computer/transcribe.cpp/fcdf11c/samples/"


# --- Descargas ---------------------------------------------------------------

def pedir(url: str, metodo: str = "GET", desde: int = 0):
    cabeceras = {"User-Agent": AGENTE}
    if desde:
        cabeceras["Range"] = f"bytes={desde}-"
    return urllib.request.urlopen(urllib.request.Request(url, headers=cabeceras, method=metodo), timeout=60)


class SinRedireccion(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, *_):
        return None


def huella_hf(url: str) -> str | None:
    """SHA-256 que publica Hugging Face para el archivo; llega en la primera respuesta, antes de redirigir."""
    abridor = urllib.request.build_opener(SinRedireccion)
    try:
        respuesta = abridor.open(urllib.request.Request(url, headers={"User-Agent": AGENTE}, method="HEAD"), timeout=60)
        cabeceras = respuesta.headers
    except urllib.error.HTTPError as e:
        if e.code not in (301, 302, 303, 307, 308):
            raise
        cabeceras = e.headers
    valor = (cabeceras.get("X-Linked-Etag") or "").strip('"')
    return valor if re.fullmatch(r"[0-9a-f]{64}", valor) else None


def sha256(ruta: Path) -> str:
    h = hashlib.sha256()
    with ruta.open("rb") as f:
        while trozo := f.read(1 << 20):
            h.update(trozo)
    return h.hexdigest()


def bajar(url: str, destino: Path, huella: str | None = None) -> Path:
    """Descarga con reanudación. Si se conoce la huella, un archivo que no coincide se descarta."""
    if destino.exists():
        return destino
    destino.parent.mkdir(parents=True, exist_ok=True)
    parcial = destino.with_name(destino.name + ".part")
    hecho = parcial.stat().st_size if parcial.exists() else 0
    try:
        r = pedir(url, desde=hecho)
    except urllib.error.HTTPError as e:
        if e.code != 416:  # 416: el archivo parcial ya estaba completo
            raise
        r = None
    if r is not None:
        with r:
            if hecho and r.status != 206:
                hecho = 0
            total = hecho + int(r.headers.get("Content-Length") or 0)
            with parcial.open("ab" if hecho else "wb") as f:
                aviso = 0.0
                while trozo := r.read(1 << 20):
                    f.write(trozo)
                    hecho += len(trozo)
                    if time.monotonic() - aviso > 0.5:
                        aviso = time.monotonic()
                        print(f"\r  {destino.name[:48]}: {hecho / 1e6:,.0f} de {total / 1e6:,.0f} MB   ", end="", flush=True)
            print()
            if total and hecho != total:
                raise RuntimeError(f"Descarga incompleta de {destino.name}. Vuelve a ejecutar para continuar.")
    if huella and sha256(parcial) != huella:
        parcial.unlink()
        raise RuntimeError(f"{destino.name} llegó dañado y se borró. Vuelve a ejecutar.")
    parcial.replace(destino)
    return destino


def modelo(repo: str, archivo: str) -> Path:
    destino = MODELOS / archivo
    if destino.exists():
        return destino
    url = f"{HF}/{repo}/resolve/main/{archivo}"
    return bajar(url, destino, huella_hf(url))


# --- Audio -------------------------------------------------------------------

def leer_audio(origen) -> np.ndarray:
    """Cualquier audio o video a 16 kHz, mono, float32."""
    import av

    trozos = []
    with av.open(origen if hasattr(origen, "read") else str(origen)) as c:
        conv = av.AudioResampler(format="fltp", rate=HZ)
        for cuadro in c.decode(audio=0):
            trozos += [x.to_ndarray().mean(axis=0) for x in conv.resample(cuadro)]  # promedio: sin saturar
        trozos += [x.to_ndarray().mean(axis=0) for x in conv.resample(None)]
    return np.concatenate(trozos).astype(np.float32) if trozos else np.zeros(0, np.float32)


def frases_fleurs(cuantas: int) -> list[tuple[np.ndarray, str]]:
    """Frases distintas de FLEURS en español (Google, CC BY 4.0), con su texto de referencia."""
    base = f"{HF}/datasets/google/fleurs/resolve/main/data/es_419/"
    tsv = bajar(base + "dev.tsv", DATOS / "fleurs-dev.tsv")
    tar = bajar(base + "audio/dev.tar.gz", DATOS / "fleurs-dev.tar.gz", huella_hf(base + "audio/dev.tar.gz"))
    unicas: dict[str, tuple[str, str]] = {}
    with tsv.open(encoding="utf-8", newline="") as f:
        for fila in csv.reader(f, delimiter="\t", quoting=csv.QUOTE_NONE):
            unicas.setdefault(fila[0], (fila[1], fila[2]))
    lista = list(unicas.values())
    elegidas = dict(lista[:: max(1, len(lista) // cuantas)][:cuantas])
    salida = []
    with tarfile.open(tar) as t:
        for m in t:
            nombre = Path(m.name).name
            if m.isfile() and nombre in elegidas:
                salida.append((leer_audio(t.extractfile(m)), elegidas[nombre]))
    return salida


# --- Medidas -----------------------------------------------------------------

def normalizar(texto: str) -> list[str]:
    """Minúsculas y sin puntuación. Conserva tildes y eñes: en español cambian la palabra."""
    texto = unicodedata.normalize("NFC", texto).lower()
    return re.sub(r"[^\w\s]|_", " ", texto).split()


def errores(referencia: str, salida: str) -> tuple[int, int]:
    """Palabras cambiadas, sobrantes o faltantes, y palabras de la referencia."""
    a, b = normalizar(referencia), normalizar(salida)
    fila = list(range(len(b) + 1))
    for i, x in enumerate(a, 1):
        antes, fila[0] = fila[0], i
        for j, y in enumerate(b, 1):
            antes, fila[j] = fila[j], min(fila[j] + 1, fila[j - 1] + 1, antes + (x != y))
    return fila[-1], len(a)


def nvidia(campos: str) -> list[str] | None:
    try:
        r = subprocess.run(["nvidia-smi", f"--query-gpu={campos}", "--format=csv,noheader,nounits"],
                           capture_output=True, text=True, timeout=15)
    except (OSError, subprocess.TimeoutExpired):
        return None
    return [x.strip() for x in r.stdout.splitlines()[0].split(",")] if r.returncode == 0 and r.stdout.strip() else None


def vram() -> int | None:
    v = nvidia("memory.used")
    return int(v[0]) if v and v[0].isdigit() else None


class Pico:
    """Guarda el máximo de memoria de GPU mientras dura el bloque."""

    def __enter__(self):
        self.maximo, self._fin = vram(), threading.Event()
        self._hilo = threading.Thread(target=self._mirar, daemon=True)
        if self.maximo is not None:
            self._hilo.start()
        return self

    def _mirar(self):
        while not self._fin.wait(0.4):
            self.maximo = max(self.maximo, vram() or 0)

    def __exit__(self, *_):
        self._fin.set()
        if self._hilo.is_alive():
            self._hilo.join()


# --- Pruebas -----------------------------------------------------------------

def probar_equipo() -> dict:
    import transcribe_cpp as t

    g = nvidia("name,memory.total,memory.used,driver_version")
    return {
        "sistema": platform.platform(),
        "gpu": dict(zip(("nombre", "vram_mb", "ocupada_mb", "controlador"), g)) if g else None,
        "motor": t.native_version(),
        "dispositivos": [f"{d.kind}: {d.description}" for d in t.backends()],
    }


def probar_apps() -> dict:
    """Qué aplicaciones tienen audio abierto y qué micrófonos hay. No captura sonido."""
    if platform.system() != "Windows":
        return {"nota": "Solo se prueba en Windows"}
    from pycaw.pycaw import AudioUtilities, IAudioMeterInformation
    import sounddevice as sd

    pico: dict[str, float] = {}
    for _ in range(20):  # dos segundos, para no perder pausas entre palabras
        for s in AudioUtilities.GetAllSessions():
            if s.Process:
                nivel = s._ctl.QueryInterface(IAudioMeterInformation).GetPeakValue()
                pico[s.Process.name()] = max(pico.get(s.Process.name(), 0.0), nivel)
        time.sleep(0.1)
    wasapi = next((i for i, h in enumerate(sd.query_hostapis()) if "WASAPI" in h["name"]), None)
    micros = [d["name"] for d in sd.query_devices() if d["max_input_channels"] and d["hostapi"] == wasapi]
    return {"aplicaciones": [{"nombre": n, "suena": p > 0.001} for n, p in sorted(pico.items())], "microfonos": micros}


def probar_voz(clave: str, motor: str, frases: list, largo: np.ndarray | None, ruido: np.ndarray | None) -> dict:
    import transcribe_cpp as t

    ruta = modelo(*VOZ[clave])
    antes, ini = vram(), time.perf_counter()
    with Pico() as pico, t.Model(ruta, backend=motor) as m:
        with m.session() as s:
            s.run(np.zeros(HZ, np.float32), language="es")  # la primera pasada prepara la GPU
            r = {"modelo": ruta.name, "dispositivo": str(m.device), "carga_s": round(time.perf_counter() - ini, 1)}
            fallos = palabras = 0
            dur = proc = 0.0
            ejemplos = []
            for pcm, ref in frases:
                ini = time.perf_counter()
                texto = s.run(pcm, language="es").text
                proc += time.perf_counter() - ini
                dur += len(pcm) / HZ
                e, n = errores(ref, texto)
                fallos, palabras = fallos + e, palabras + n
                if e and len(ejemplos) < 5:
                    ejemplos.append({"referencia": ref, "salida": texto})
            if palabras:
                r |= {"wer": round(100 * fallos / palabras, 2), "veces_tiempo_real": round(dur / proc, 1), "ejemplos": ejemplos}
            if largo is not None:
                ini = time.perf_counter()
                texto = s.run(largo, language="es").text
                r["largo"] = {"minutos": round(len(largo) / HZ / 60, 1), "proceso_s": round(time.perf_counter() - ini, 1),
                              "inicio": texto[:300]}
            if ruido is not None:
                r["texto_en_ruido"] = s.run(ruido, language="es").text
    if antes is not None:
        r["vram_mb"] = pico.maximo - antes
    return r


def probar_personas(motor: str, audios: dict[str, np.ndarray]) -> dict:
    import transcribe_cpp as t

    ruta, salida = modelo(*PERSONAS), {}
    antes = vram()
    with Pico() as pico, t.Model(ruta, backend=motor) as m, m.diarize_session() as d:
        for nombre, pcm in audios.items():
            ini, tiempo = time.perf_counter(), {}
            for x in d.run(pcm):
                tiempo[x.speaker_id] = tiempo.get(x.speaker_id, 0) + (x.t1_ms - x.t0_ms) / 1000
            salida[nombre] = {"personas": len(tiempo), "segundos_por_persona": {str(k): round(v) for k, v in sorted(tiempo.items())},
                              "proceso_s": round(time.perf_counter() - ini, 1)}
    if antes is not None:
        salida["vram_mb"] = pico.maximo - antes
    return salida


# --- Informe -----------------------------------------------------------------

def informe(r: dict) -> str:
    e = r.get("equipo", {})
    g = e.get("gpu") or {}
    out = ["# Resultados de la fase 0", "", f"Fecha: {r['fecha']}", "",
           f"- Sistema: {e.get('sistema', '-')}",
           f"- GPU: {g.get('nombre', 'sin NVIDIA')}, {g.get('ocupada_mb', '-')} de {g.get('vram_mb', '-')} MB ocupados al empezar",
           f"- Dispositivos del motor: {'; '.join(e.get('dispositivos', [])) or '-'}", ""]
    if voz := r.get("voz"):
        out += ["## Voz a texto", "", "| Modelo | Error (WER) | Velocidad | VRAM extra | Carga |", "|---|---|---|---|---|"]
        for k, v in voz.items():
            if "error" in v:
                out.append(f"| {k} | Falló: {v['error'][:120]} | | | |")
            else:
                out.append(f"| {k} | {v.get('wer', '-')} % | {v.get('veces_tiempo_real', '-')}x | {v.get('vram_mb', '-')} MB | {v['carga_s']} s |")
        out.append("")
    if p := r.get("personas"):
        out += ["## Personas", ""]
        out += [f"- {k}: {v['personas']} personas detectadas, {v['proceso_s']} s" for k, v in p.items() if isinstance(v, dict)]
        out += [f"- Falló: {p['error']}"] if "error" in p else []
        out.append("")
    a = r.get("apps", {})
    if "aplicaciones" in a:
        out += ["## Detección de audio", ""]
        out += [f"- {x['nombre']}: {'suena' if x['suena'] else 'en silencio'}" for x in a["aplicaciones"]] or ["- Ninguna app con audio"]
        out += ["", "Micrófonos: " + ("; ".join(a["microfonos"]) or "ninguno"), ""]
    elif a:
        out += ["## Detección de audio", "", f"- {a.get('error') or a.get('nota')}", ""]
    return "\n".join(out)


def intentar(f, *args) -> dict:
    """Un fallo en una prueba se anota y no detiene las demás."""
    try:
        return f(*args)
    except Exception as e:  # noqa: BLE001
        print(f"  Falló: {type(e).__name__}: {e}")
        return {"error": f"{type(e).__name__}: {e}"}


def main() -> int:
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--modelos", nargs="*", choices=list(VOZ), default=["cohere", "nano"])
    p.add_argument("--motor", choices=["auto", "vulkan", "cuda", "cpu"], default="auto")
    p.add_argument("--frases", type=int, default=60)
    p.add_argument("--solo-equipo", action="store_true", help="no descarga nada: solo GPU, apps y micrófonos")
    a = p.parse_args()

    r: dict = {"fecha": dt.datetime.now().isoformat(timespec="seconds"), "motor_pedido": a.motor}
    print("1. Equipo")
    r["equipo"] = intentar(probar_equipo)
    print("2. Aplicaciones con audio y micrófonos")
    r["apps"] = intentar(probar_apps)

    if not a.solo_equipo:
        print("3. Audios de prueba")
        audios: dict[str, np.ndarray] = {}
        for nombre, archivo, *_ in AUDIOS:
            def cargar(nombre=nombre, archivo=archivo):
                audios[nombre] = leer_audio(bajar(COMMONS + urllib.parse.quote(archivo), DATOS / f"{nombre}.webm"))
                return {}
            intentar(cargar)
        for nombre in ("noise", "nemotron3-diar-8spk-mix"):
            def cargar_muestra(nombre=nombre):
                audios[nombre] = leer_audio(bajar(f"{MUESTRAS}{nombre}.wav", DATOS / f"{nombre}.wav"))
                return {}
            intentar(cargar_muestra)
        frases = intentar(frases_fleurs, a.frases)
        frases = frases if isinstance(frases, list) else []

        print("4. Voz a texto")
        r["voz"] = {}
        for k in a.modelos:
            print(f"  {k}")
            r["voz"][k] = intentar(probar_voz, k, a.motor, frases, audios.get("charla-una"), audios.get("noise"))
        print("5. Personas")
        r["personas"] = intentar(probar_personas, a.motor,
                                 {k: v for k, v in audios.items() if k not in ("noise", "charla-una")})

    RESULTADOS.mkdir(exist_ok=True)
    base = RESULTADOS / ("fase0-" + dt.datetime.now().strftime("%Y%m%d-%H%M%S"))
    base.with_suffix(".json").write_text(json.dumps(r, ensure_ascii=False, indent=2), encoding="utf-8")
    texto = informe(r)
    base.with_suffix(".md").write_text(texto, encoding="utf-8")
    print("\n" + texto + f"\nGuardado en {base}.md")
    return 0


if __name__ == "__main__":
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8")
    raise SystemExit(main())
