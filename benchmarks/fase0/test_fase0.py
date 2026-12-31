"""Pruebas rápidas de fase0.py. No usan internet, GPU ni modelos."""

import hashlib
import http.server
import threading

import av
import numpy as np
import pytest

import fase0


@pytest.mark.parametrize(
    "ref, salida, esperado",
    [
        ("Hola, ¿cómo estás?", "hola cómo estás", (0, 3)),
        ("uno dos tres", "uno tres", (1, 3)),
        ("uno dos", "uno dos tres", (1, 2)),
        ("el año nuevo", "el ano nuevo", (1, 3)),
        ("", "texto inventado", (2, 0)),
    ],
)
def test_errores(ref, salida, esperado):
    assert fase0.errores(ref, salida) == esperado


def test_leer_audio_pasa_a_16k_mono(tmp_path):
    ruta = tmp_path / "tono.ogg"
    t = np.arange(48_000 * 2) / 48_000
    onda = (0.4 * np.sin(2 * np.pi * 440 * t)).astype(np.float32)
    with av.open(str(ruta), "w") as c:
        pista = c.add_stream("libopus", rate=48_000, layout="stereo")
        cuadro = av.AudioFrame.from_ndarray(np.stack([onda, onda]), format="fltp", layout="stereo")
        cuadro.sample_rate = 48_000
        for paquete in [*pista.encode(cuadro), *pista.encode(None)]:
            c.mux(paquete)
    pcm = fase0.leer_audio(ruta)
    assert pcm.dtype == np.float32 and pcm.ndim == 1
    assert abs(len(pcm) / fase0.HZ - 2) < 0.05
    frecuencia = np.argmax(np.abs(np.fft.rfft(pcm))) * fase0.HZ / len(pcm)
    assert abs(frecuencia - 440) < 2
    assert 0.35 < np.abs(pcm).max() < 0.45


@pytest.fixture
def servidor():
    datos = bytes(range(256)) * 9000

    class Manejador(http.server.BaseHTTPRequestHandler):
        def do_GET(self):
            desde = int((self.headers.get("Range") or "bytes=0-")[6:-1])
            if desde >= len(datos):
                self.send_response(416)
                self.end_headers()
                return
            self.send_response(206 if desde else 200)
            self.send_header("Content-Length", str(len(datos) - desde))
            self.end_headers()
            self.wfile.write(datos[desde:])

        def log_message(self, *_):
            pass

    s = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Manejador)
    threading.Thread(target=s.serve_forever, daemon=True).start()
    yield f"http://127.0.0.1:{s.server_port}/x", datos
    s.shutdown()


@pytest.mark.parametrize("ya_bajado", [0, 1000, None])
def test_bajar_reanuda_y_verifica(servidor, tmp_path, ya_bajado):
    url, datos = servidor
    destino = tmp_path / "x.bin"
    corte = len(datos) if ya_bajado is None else ya_bajado
    if corte:
        (tmp_path / "x.bin.part").write_bytes(datos[:corte])
    fase0.bajar(url, destino, hashlib.sha256(datos).hexdigest())
    assert destino.read_bytes() == datos


def test_bajar_descarta_archivo_alterado(servidor, tmp_path):
    with pytest.raises(RuntimeError, match="dañado"):
        fase0.bajar(servidor[0], tmp_path / "x.bin", "0" * 64)
    assert list(tmp_path.iterdir()) == []


def test_informe_con_fallos_no_se_cae():
    r = {"fecha": "hoy", "equipo": {"error": "x"}, "voz": {"cohere": {"error": "sin memoria"}},
         "personas": {"error": "y"}, "apps": {"error": "z"}}
    texto = fase0.informe(r)
    assert "sin memoria" in texto and "sin NVIDIA" in texto
