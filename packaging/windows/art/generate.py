#!/usr/bin/env python3
"""Regenerate the Windows installer's pictures from their SVG sources.

Needs resvg on PATH and `pip install 'pillow>=12'`. Runs on any OS.

    python3 packaging/windows/art/generate.py

Windows Installer shows 24-bit BMP files. The sizes are WiX's: 493 x 312 for the first page
(dialog) and the last (exit, which also carries the QRIS code for supporting Warkah), 493 x 58
for the strip on the progress page; side.bmp is the panel alone, at the same scale, for the two
pages warkah.wxs and install-policy.wxi add.
"""

import os
import subprocess
import tempfile

from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__))
PICTURES = {"dialog": (493, 312), "exit": (493, 312), "banner": (493, 58), "side": (160, 293)}


def main():
    for name, size in PICTURES.items():
        with tempfile.TemporaryDirectory() as tmp:
            png = os.path.join(tmp, name + ".png")
            subprocess.run(["resvg", "-w", str(size[0]), os.path.join(HERE, name + ".svg"), png], check=True)
            image = Image.open(png).convert("RGB")
            if image.size != size:
                raise SystemExit(f"{name}: {image.size}, expected {size}")
            image.save(os.path.join(HERE, name + ".bmp"), "BMP")


if __name__ == "__main__":
    main()
