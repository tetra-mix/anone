"""Pictures in the middle of a painting app and of a video, for trying out whether it is told what they show.

    python3 motifs.py PICTURES.parquet SCREENS OUT

PICTURES is the one file of https://huggingface.co/datasets/flwrlabs/pacs (drawings, cartoons, paintings and photos of seven things, whose
terms nobody has written down, so it is only used here and does not come along). SCREENS is what `screens.py` has made. Makes
OUT/{tune,holdout}/THING-KIND-SCREEN-N.png. It needs `pandas`, `pyarrow` and `pillow`.
"""

import io
import random
import sys
from pathlib import Path

import pandas
from PIL import Image

THINGS = ["dog", "elephant", "giraffe", "guitar", "horse", "house", "person"]
KINDS = ["art_painting", "cartoon", "photo", "sketch"]
# Where the picture goes.
PLACES = {"draws-layers": (62, 50, 1038, 788), "watches-page": (12, 12, 888, 688), "watches-full": (0, 0, 1280, 740)}

file, screens, out = map(Path, sys.argv[1:])
pictures = pandas.read_parquet(file)
backs = {name: Image.open(screens / "tune" / f"{name}.png").convert("RGB") for name in PLACES}


def put(picture, name):
    left, top, right, bottom = PLACES[name]
    width, height = right - left, bottom - top
    paints = name.startswith("draws")
    side = int(height * 0.85) if paints else height
    canvas = Image.new("RGB", (width, height), "white" if paints else "black")
    canvas.paste(picture.resize((side, side), Image.BICUBIC), ((width - side) // 2, (height - side) // 2))
    screen = backs[name].copy()
    screen.paste(canvas, (left, top))
    return screen


for split, part in (("tune", slice(3)), ("holdout", slice(3, 9))):
    (out / split).mkdir(parents=True, exist_ok=True)
    chance, number = random.Random(11), 0
    for label, thing in enumerate(THINGS):
        for kind in KINDS:
            rows = list(pictures.index[(pictures.label == label) & (pictures.domain == kind)])
            chance.shuffle(rows)
            for row in rows[part]:
                name = list(PLACES)[number % 3]
                picture = Image.open(io.BytesIO(pictures.image[row]["bytes"])).convert("RGB")
                put(picture, name).save(out / split / f"{thing}-{kind}-{name}-{number}.png")
                number += 1
