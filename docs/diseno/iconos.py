#!/usr/bin/env python3
"""Dibuja los iconos de la app: la bolita con sus ondas. Requiere rsvg-convert y Pillow.

    python3 docs/diseno/iconos.py
"""

import io
import subprocess
from pathlib import Path

from PIL import Image

HERE = Path(__file__).parent
ICONS = HERE.parents[1] / "apps/desktop/src-tauri/icons"
# De lo profundo a la luz, como en la bolita.
COLORS = {
    "azul": ("#2F5F8A", "#6C9AC2", "#B9D2E6", "#F4F8FB"),
    "naranja": ("#A65312", "#DB7F28", "#F5B566", "#FFE6BF"),
    "gris": ("#5F5C55", "#8B877D", "#B4AFA3", "#D8D3C8"),
}


BARS = "M20 28.5v7M28 22v20M36 25.5v13M44 29v6"
# Más abiertas y gruesas, para que se distingan a 16 px.
BARS_SMALL = "M16 28v8M26.5 18v28M37 23.5v17M47.5 28.5v7"
PAUSE = "M25 21v22M39 21v22"


def svg(color="azul", small=False, bars=BARS, dot=False):
    deep, base, light, white = COLORS[color]
    # En tamaños chicos, menos detalle y más contraste.
    spots = [(18, 12, 24, light, 0.9), (48, 48, 34, deep, 1)] if small else [
        (20, 14, 24, light, 0.95), (44, 22, 16, white, 0.75), (48, 46, 24, deep, 0.9), (22, 50, 20, deep, 0.75), (33, 36, 14, light, 0.55)]
    ids = "".join(
        f'<radialGradient id="g{i}" gradientUnits="userSpaceOnUse" cx="{x}" cy="{y}" r="{r}"><stop offset="0" stop-color="{c}" stop-opacity="{a}"/>'
        f'<stop offset="1" stop-color="{c}" stop-opacity="0"/></radialGradient>' for i, (x, y, r, c, a) in enumerate(spots))
    ids += (f'<radialGradient id="b" gradientUnits="userSpaceOnUse" cx="24" cy="21" r="42"><stop offset=".45" stop-color="{deep}" stop-opacity="0"/>'
            f'<stop offset="1" stop-color="{deep}" stop-opacity=".6"/></radialGradient>')
    # El punto se recorta: alrededor se ve lo que hay detrás.
    ids += '<mask id="m"><rect width="64" height="64" fill="#fff"/><circle cx="48" cy="48" r="17" fill="#000"/></mask>' if dot else ""
    fills = [base, *(f"url(#g{i})" for i in range(len(spots))), "url(#b)"]
    body = "".join(f'<circle cx="32" cy="32" r="{31 if small else 30}" fill="{f}"/>' for f in fills)
    if bars:
        body += f'<path d="{bars}" fill="none" stroke="#fff" stroke-width="{6.4 if small else 4.6}" stroke-linecap="round"/>'
    body = f'<g mask="url(#m)">{body}</g><circle cx="48" cy="48" r="13" fill="#E0453B"/>' if dot else body
    return f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><defs>{ids}</defs>{body}</svg>\n'


def png(source, size):
    out = subprocess.run(["rsvg-convert", "-w", str(size), "-h", str(size)], input=source.encode(), capture_output=True, check=True).stdout
    return Image.open(io.BytesIO(out)).convert("RGBA")


def main():
    big, small = svg(), svg(small=True, bars=BARS_SMALL)
    (HERE / "icono.svg").write_text(big)
    (HERE / "icono-16.svg").write_text(small)
    for name, size in {"32x32": 32, "128x128": 128, "icon": 512}.items():
        png(big if size > 32 else small, size).save(ICONS / f"{name}.png", optimize=True)
    sizes = [16, 20, 24, 32, 40, 48, 64, 256]
    images = [png(big if s > 32 else small, s) for s in sizes]
    images[-1].save(ICONS / "icon.ico", sizes=[(s, s) for s in sizes], append_images=images[:-1])
    # Junto al reloj, el icono dice qué pasa.
    for name, source in {
        "grabando": svg(small=True, bars=BARS_SMALL, dot=True),
        "sin-sonido": svg("naranja", small=True, bars=None),
        "en-pausa": svg("gris", small=True, bars=PAUSE),
        "lista": small,
    }.items():
        png(source, 32).save(ICONS / f"bandeja-{name}.png", optimize=True)


if __name__ == "__main__":
    main()
