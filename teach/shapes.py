import subprocess
import sys
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

import freetype
import numpy as np
import uharfbuzz as hb

SIZE = 96
SIDE = 28
EDGE = 0.05
DATA = Path(__file__).with_name("shapes.npz")
BOTH = "بتثجحخسشصضطظعغفقكلمنهيئ"
RIGHT = "اأإآدذرزوؤةى"
STARTS = "بتثنيئ"
PAIRS = [a + b for a in STARTS for b in "رزنيىمجحخاأإآ"] + [a + b for a in "فقلسشصضكهمحجخعغط" for b in "يى"]
PAIRS += [a + b for a in "لكمهسفحع" for b in "مجحخ"] + ["لا", "لأ", "لإ", "لآ", "كا", "كل", "له", "به", "ته", "نه", "يه", "سر", "شر", "صر", "ضر", "ما", "لله", "لمج", "لمح", "لمخ", "لمم"]
ENDS = "رزنيىا"
SKIP = ("elham", "koodak", "Nastaliq", "Ruqaa", "Shado", "Japan", "Jet", "Graph", "Ostorah", "KacstArt", "Metal", "Electron", "Mono", "Homa", "Thin", "Titr", "Title")


def picture(ink, left, top, advance, size):
    rows, cols = np.nonzero(ink > 90)
    if not len(rows):
        return None
    first_row, last_row, first_col, last_col = rows.min(), rows.max() + 1, cols.min(), cols.max() + 1
    part = ink[first_row:last_row, first_col:last_col].astype(np.float32) / 255
    height, width = part.shape
    scale = (SIDE - 4) / max(height, width)
    tall, wide = max(1, round(height * scale)), max(1, round(width * scale))
    sheet = np.zeros((SIDE, SIDE), np.float32)
    sheet[(SIDE - tall) // 2 : (SIDE - tall) // 2 + tall, (SIDE - wide) // 2 : (SIDE - wide) // 2 + wide] = shrink(part, tall, wide)
    soft = np.pad(sheet, 1)
    soft = (soft[:-2] + 2 * soft[1:-1] + soft[2:]) / 4
    soft = (soft[:, :-2] + 2 * soft[:, 1:-1] + soft[:, 2:]) / 4
    above, below = top - first_row, last_row - top
    start, end = left + first_col, left + last_col
    traits = [
        np.log(width / height),
        below / height,
        height / size,
        float(start < EDGE * size * 0.6),
        float(advance - end < EDGE * size * 0.6),
        *dots(part > 0.4, above),
    ]
    return soft.ravel() / (np.linalg.norm(soft) + 1e-6), np.array(traits, np.float32), float((part > 0.4).mean())


def shrink(part, tall, wide):
    height, width = part.shape
    total = np.pad(part.cumsum(0).cumsum(1), ((1, 0), (1, 0)))
    y, x = np.linspace(0, height, tall + 1), np.linspace(0, width, wide + 1)

    def at(ys, xs):
        y0, x0 = np.minimum(ys.astype(int), height - 1), np.minimum(xs.astype(int), width - 1)
        fy, fx = (ys - y0)[:, None], (xs - x0)[None]
        return (total[np.ix_(y0, x0)] * (1 - fy) * (1 - fx) + total[np.ix_(y0 + 1, x0)] * fy * (1 - fx)
                + total[np.ix_(y0, x0 + 1)] * (1 - fy) * fx + total[np.ix_(y0 + 1, x0 + 1)] * fy * fx)

    sums = at(y, x)
    return np.diff(np.diff(sums, axis=0), axis=1) * (tall * wide) / (height * width)


def blobs(ink):
    height, width = ink.shape
    seen, found = np.zeros(ink.shape, bool), []
    for y, x in zip(*np.nonzero(ink)):
        if seen[y, x]:
            continue
        stack, place = [(y, x)], []
        seen[y, x] = True
        while stack:
            row, col = stack.pop()
            place.append((row, col))
            for r, c in ((row + 1, col), (row - 1, col), (row, col + 1), (row, col - 1)):
                if 0 <= r < height and 0 <= c < width and ink[r, c] and not seen[r, c]:
                    seen[r, c] = True
                    stack.append((r, c))
        found.append(place)
    return found


def dots(ink, line):
    pieces = [(len(place), sum(r for r, _ in place) / len(place)) for place in blobs(ink)]
    pieces.sort(reverse=True)
    if not pieces:
        return 0.0, 0.0
    body = pieces[0][1]
    small = [p for p in pieces[1:] if p[0] > 0.004 * ink.size]
    area = pieces[0][0]
    return sum(p[0] for p in small if p[1] < body) / area, sum(p[0] for p in small if p[1] >= body) / area


def forms():
    for alone in "ء،؛:.؟()[]«»/":
        yield alone, 0
    for letter in BOTH:
        yield from ((letter, form) for form in range(4))
    for letter in RIGHT:
        yield letter, 0
        yield letter, 3
    for pair in dict.fromkeys(PAIRS):
        ends = pair[-1] in ENDS or pair[-1] in "أإآ"
        for form in (0, 3) if ends else range(4):
            yield pair, form


def draw(font, face, text, form):
    buffer = hb.Buffer()
    buffer.add_str(("\u200d" if form in (2, 3) else "") + text + ("\u200d" if form in (1, 2) else ""))
    buffer.direction, buffer.script, buffer.language = "rtl", "Arab", "ar"
    hb.shape(font, buffer)
    sheet = np.zeros((SIZE * 4, SIZE * 8), np.uint16)
    base, x = SIZE * 2, 0
    for info, place in zip(buffer.glyph_infos, buffer.glyph_positions):
        if info.codepoint == 0:
            return None
        face.load_glyph(info.codepoint, freetype.FT_LOAD_RENDER | freetype.FT_LOAD_NO_HINTING)
        bitmap = face.glyph.bitmap
        if bitmap.width:
            ink = np.array(bitmap.buffer, np.uint8).reshape(bitmap.rows, bitmap.pitch)[:, : bitmap.width]
            top = base - face.glyph.bitmap_top - round(place.y_offset)
            left = SIZE * 2 + round(x + place.x_offset) + face.glyph.bitmap_left
            if top < 0 or left < 0 or top + ink.shape[0] > sheet.shape[0] or left + ink.shape[1] > sheet.shape[1]:
                return None
            sheet[top : top + ink.shape[0], left : left + ink.shape[1]] += ink
        x += place.x_advance
    return picture(np.minimum(sheet, 255).astype(np.uint8), -SIZE * 2, base, x, SIZE)


def learn(path):
    face = freetype.Face(path)
    face.set_pixel_sizes(0, SIZE)
    font = hb.Font(hb.Face(hb.Blob.from_file_path(path)))
    font.scale = (SIZE, SIZE)
    found = []
    for text, form in forms():
        shape = draw(font, face, text, form)
        if shape is not None:
            found.append((text, *shape[:2]))
    numbers = []
    for value in range(10):
        for kind, first in enumerate((0x30, 0x660)):
            shape = draw(font, face, chr(first + value), 0)
            if shape is not None:
                numbers.append((value, kind, *shape[:2]))
    return Path(path).stem, found, numbers


def digits(fonts):
    rows = [row for _, _, numbers in fonts for row in numbers]
    soft = np.array([row[2] for row in rows])
    return {
        "digit_pictures": np.round(soft / soft.max(1, keepdims=True) * 255).astype(np.uint8),
        "digit_traits": np.array([row[3] for row in rows], np.float32),
        "digit_values": np.array([row[0] for row in rows], np.int8),
        "digit_kinds": np.array([row[1] for row in rows], np.int8),
    }


def main():
    listed = subprocess.run(["fc-list", ":lang=ar", "file"], capture_output=True, text=True).stdout
    paths = sorted({line.split(":")[0].strip() for line in listed.split("\n") if line})
    paths = [p for p in paths if p.startswith("/usr/share/fonts") and not any(word in p for word in SKIP)]
    with ProcessPoolExecutor(8) as pool:
        fonts = list(pool.map(learn, paths))
    texts = list(dict.fromkeys(text for text, _ in forms()))
    number = {text: at for at, text in enumerate(texts)}
    rows = [(at, number[text], soft, traits) for at, (_, found, _) in enumerate(fonts) for text, soft, traits in found]
    soft = np.array([row[2] for row in rows])
    np.savez_compressed(DATA, pictures=np.round(soft / soft.max(1, keepdims=True) * 255).astype(np.uint8),
                        traits=np.array([row[3] for row in rows], np.float32), labels=np.array([row[1] for row in rows], np.int16),
                        texts=np.array(texts), fonts=np.array([row[0] for row in rows], np.int16), names=np.array([name for name, _, _ in fonts]), **digits(fonts))
    print(len(fonts), "fonts", len(rows), "shapes", len(texts), "texts", round(DATA.stat().st_size / 1e6, 1), "MB")


if __name__ == "__main__":
    main()
