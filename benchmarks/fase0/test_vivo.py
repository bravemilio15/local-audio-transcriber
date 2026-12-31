"""Pruebas rápidas de vivo.py. No capturan sonido ni usan modelos."""

import wave
from types import SimpleNamespace as N

import numpy as np
import pytest

import vivo

APPS = {"GenshinImpact.exe": {10: 0.4}, "msedge.exe": {20: 0.0, 21: 0.3}, "steam.exe": {30: 0.0}}


def test_elige_el_proceso_que_suena():
    assert vivo.elegir(APPS, "msedge") == ("msedge.exe", 21)


@pytest.mark.parametrize("pedida, mensaje", [("steam", "no está sonando"), (None, "Suenan varias")])
def test_explica_por_que_no_puede_elegir(pedida, mensaje):
    with pytest.raises(SystemExit, match=mensaje):
        vivo.elegir(APPS, pedida)


def test_sin_sonido():
    with pytest.raises(SystemExit, match="Ninguna"):
        vivo.elegir({}, None)


def test_a_16k_conserva_duracion_y_tono():
    t = np.arange(48_000 * 3) / 48_000
    onda = 0.5 * np.sin(2 * np.pi * 440 * t)
    pcm = vivo.a_16k(np.repeat(onda, 2).astype(np.float32))
    assert abs(len(pcm) / vivo.HZ - 3) < 0.02
    assert abs(np.argmax(np.abs(np.fft.rfft(pcm))) * vivo.HZ / len(pcm) - 440) < 2
    assert 0.45 < np.abs(pcm).max() < 0.55


def test_guardar_wav(tmp_path):
    ruta = tmp_path / "a" / "x.wav"
    vivo.guardar_wav(np.array([0.0, 2.0, -2.0], np.float32), ruta)
    with wave.open(str(ruta)) as w:
        assert (w.getframerate(), w.getnchannels(), w.getnframes()) == (16_000, 1, 3)


def test_hora():
    assert vivo.hora(83_400) == "1:23"


def test_en_lineas_corta_por_frase_y_por_pausa():
    palabras = [("Hola", 0, 300), ("a", 320, 400), ("todos.", 410, 900), ("Vamos", 1000, 1300), ("ya", 65_000, 65_200)]
    r = N(text="", words=tuple(N(text=t, t0_ms=a, t1_ms=b) for t, a, b in palabras))
    assert vivo.en_lineas(r) == ["[0:00] Hola a todos.", "[0:01] Vamos", "[1:05] ya"]


def test_en_lineas_sin_tiempos():
    assert vivo.en_lineas(N(text="todo junto", words=())) == ["todo junto"]
