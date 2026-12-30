"""Superpone dos capturas: rojo = solo en la original, cian = solo en la nuestra, gris = coinciden.

    python herramientas/superponer.py original.png nuestra.png salida.png x y ancho alto escala
"""
import sys

from PIL import Image

a = Image.open(sys.argv[1]).convert("L")
b = Image.open(sys.argv[2]).convert("L")
x, y, an, al, k = map(int, sys.argv[4:9])
ra, rb = a.crop((x, y, x + an, y + al)), b.crop((x, y, x + an, y + al))
Image.merge("RGB", (rb, ra, ra)).resize((an * k, al * k), Image.NEAREST).save(sys.argv[3])
