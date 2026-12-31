"""Make the embedded Geist-Regular.ttf and GeistMono-Regular.ttf from the upstream fonts.

Upstream's variable fonts (https://github.com/vercel/geist-font) carry no hinting. This fixes
each at its default weight, 400, and adds ttfautohint's instructions, which egui uses to put
the tops and bottoms of letters on whole pixels. ttfautohint cannot hint a variable font.

    pip install fonttools==4.69.1 ttfautohint-py==0.6.1
    python hint.py <folder holding Geist-VariableFont_wght.ttf and GeistMono-VariableFont_wght.ttf>
"""

import io
import sys
from pathlib import Path

from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import instantiateVariableFont
from ttfautohint import ttfautohint

for name in ("Geist", "GeistMono"):
    font = TTFont(Path(sys.argv[1]) / f"{name}-VariableFont_wght.ttf", recalcTimestamp=False)
    instantiateVariableFont(font, {"wght": 400}, inplace=True)
    fixed = io.BytesIO()
    font.save(fixed)
    # Upstream's own date, so the same input gives the same file (epochs differ: 1904, 1970).
    date = font["head"].modified - 2082844800
    hinted = ttfautohint(in_buffer=fixed.getvalue(), epoch=date)
    (Path(__file__).parent / f"{name}-Regular.ttf").write_bytes(hinted)
