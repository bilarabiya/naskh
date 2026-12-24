import math
import unicodedata
from collections import Counter, defaultdict
from dataclasses import dataclass
from functools import lru_cache
from pathlib import Path

import numpy as np

from .lines import arabic, is_mark
from .shapes import Digits, Library, floating, stretch

LETTERS = set("ءآأؤإئابةتثجحخدذرزسشصضطظعغفقكلمنهوىي")
WORDS = Path(__file__).with_name("words.tsv")
SHAPE = 60.0
RECORDED = 6.0
FAMILIAR = 0.8
COMMON = 0.25
TRUSTED = 0.8
FIRM = 40.0
CLOSE = 6.0
JOINED = 4.0
HONEST = 80.0
PLAIN = 6.0
ABOVE = set("أآؤئتثخذزشضظغفقنة")
BELOW = set("إبجي")
CHOICES = 14


@lru_cache(1)
def vocabulary():
    counts = {}
    with open(WORDS, encoding="utf-8") as source:
        for line in source:
            word, count = line.rstrip("\n").split("\t")
            counts[word] = int(count)
    total = math.log(sum(counts.values()))
    return {word: math.log(count) - total for word, count in counts.items()}


@dataclass
class Reading:
    text: str
    second: str
    margin: float
    changed: bool
    weak: bool = False


def plain(text):
    text = unicodedata.normalize("NFKC", text).replace("\u0640", "")
    return "".join(c for c in text if not unicodedata.combining(c))


def worth(word, known):
    bare = word.strip(POINTS)
    if len(bare) == 1 and bare in LETTERS and set(word) & set("()[]"):
        return -9.0
    word = bare
    if not word:
        return -14.0
    if any(c.isdigit() for c in word) and not any(c in LETTERS for c in word):
        return -9.0
    if word in known:
        return COMMON * max(known[word], -13.0) - 13 * (1 - COMMON) + 1.2 * min(len(word), 6)
    return -14.0 - 0.9 * len(word)


def solve(words, shapes, fonts):
    known, library = vocabulary(), Library.load()
    recorded, uses, inside, beside, amid, broad = {}, Counter(), Counter(), Counter(), Counter(), Counter()
    for word in words:
        for glyph in word:
            recorded.setdefault(glyph.key, glyph.text)
            uses[glyph.key] += 1
            broad[glyph.key] += glyph.width > 0.2 * glyph.size
        for glyph in word[1:-1]:
            inside[glyph.key] += 1
        for before, glyph, after in zip(word, word[1:], word[2:]):
            amid[glyph.key] += before.text.isdigit() and after.text.isdigit()
        for at, glyph in enumerate(word):
            beside[glyph.key] += any(arabic(near.text) for near in word[max(0, at - 1) : at] + word[at + 1 : at + 2])
    trust = {font: judge({font}, words, known) for font in fonts}
    for font in fonts:
        if trust[font] is None:
            trust[font] = judge({other for other in fonts if fonts[other] == fonts[font]}, words, known) or (0.7, None)
    tails = endings(words, recorded)
    following = Counter()
    for word in words:
        for before, glyph in zip(word, word[1:]):
            following[glyph.key] += before.text != "" and plain(before.text) in ("س", "ش", "ص", "ض")
    lonely = {key: True for key in recorded}
    for word in words:
        for glyph in word if len(word) > 1 else ():
            lonely[glyph.key] = False
    lengths = np.array([len(text) - 1 for text in library.texts])
    options, fixed, wide, drawn, twins = {}, {}, set(), {}, {}
    for key, text in recorded.items():
        shape, clean = shapes[key], plain(text)
        letters = bool(clean) and all(c in LETTERS for c in clean)
        if shape.named:
            fixed[key] = shape.named.replace("\u0640", "")
            if len(fixed[key]) == 2 and shape.form is not None:
                twins[key] = twin(library, shape, fixed[key])
            continue
        if text and not text.strip("\u0640") or shape.form is not None and stretch(shape.form) and not (text in DASHES and beside[key] <= 0.5 * uses[key]):
            fixed[key] = ""
            continue
        if key in tails:
            fixed[key] = ""
            continue
        misplaced = clean in STOPS and inside[key] - amid[key] > 0.5 * uses[key] or stray(text) and beside[key] > 0.5 * uses[key]
        if shape.form is None or not (letters or misplaced or not clean.strip() or "\ufffd" in clean):
            fixed[key] = clean if letters else text
            continue
        raised = letters and broad[key] > 0.5 * uses[key] and trust[key[0]][0] > TRUSTED
        if is_mark(text) or floating(shape.form) and not raised:
            fixed[key] = text if is_mark(text) else HAMZA.get(clean, "") if trust[key[0]][0] > TRUSTED else ""
            continue
        score = library.likeness(shape.form)
        drawn[key] = dict(zip(library.texts, score.tolist()))
        score = score * SHAPE
        order = np.argsort(score)[::-1][:CHOICES]
        if not letters and lonely[key] and library.texts[int(np.argmax(score))] not in POINTS:
            fixed[key] = "•"
            continue
        score = score - JOINED * lengths
        found = {library.texts[at]: float(score[at]) for at in order}
        if not letters and following[key] > 0.8 * uses[key]:
            found[""] = max(found.values())
        top = max(found.values())
        if top < FAMILIAR * SHAPE:
            wide.add(key)
            for at, form in enumerate(library.texts):
                found.setdefault(form, float(max(score[at], 0)))
            for form in PAIRS:
                found.setdefault(form, top - 12)
            for form in found:
                found[form] = 0.3 * found[form] - misfit(form, shape.form[1])
        held = set()
        if letters:
            for at, form in enumerate(library.texts):
                if len(form) > len(clean) and clean in form:
                    found.setdefault(form, max(float(score[at]), top - 20))
                    held.add(form)
            level, turned = trust[key[0]]
            honest = HONEST * min(1, max(0, 50 * (level - 0.9)))
            trusted = {clean, clean[::-1]} if turned is None else {clean[::-1] if turned else clean}
            for form in {clean, clean[::-1]}:
                bonus = (RECORDED * min(1, max(0, 4 * level - 2)) + 30 * max(0, level - 0.7) + honest) * (form in trusted)
                at = library.texts.index(form) if form in library.texts else None
                found[form] = max(float(score[at]) if at is not None else top - 8, top - 14) + bonus
            pair = max((float(score[library.texts.index(form)]) for form in held), default=-99.0)
            plainly = float(score[library.texts.index(clean)]) if clean in library.texts else pair
            if pair - plainly > PLAIN and pair > 0.75 * SHAPE - JOINED:
                found[clean] -= pair - plainly
            for form in held - {clean, clean[::-1]}:
                found[form] += 0.6 * (RECORDED * min(1, max(0, 4 * level - 2)) + 30 * max(0, level - 0.7)) + honest
        options[key] = found
    choice = {key: max(found, key=found.get) for key, found in options.items()}
    kinds = Counter()
    for word in words:
        keys = tuple(g.key for g in word if not is_mark(g.text))
        if any(key in options for key in keys):
            kinds[trim(keys, fixed)] += 1
    kinds.pop((), None)
    where = defaultdict(list)
    for kind in kinds:
        for key in set(kind):
            if key in options:
                where[key].append(kind)
    weight = {kind: 1 + math.log(count) for kind, count in kinds.items()}

    def read(kind):
        return compose("".join(choice[key] if key in choice else fixed[key] for key in kind))

    def rate(key, form, most=400):
        old = choice[key]
        choice[key] = form
        total = options[key][form] + sum(weight[kind] * worth(read(kind), known) for kind in where[key][:most])
        choice[key] = old
        return total

    margins = {}
    for _ in range(8):
        moved = False
        for key in sorted(options, key=lambda key: -uses[key]):
            if key in wide and len(options[key]) > 60:
                ranked = sorted(options[key], key=lambda form: -rate(key, form, 40))
                options[key] = {form: options[key][form] for form in ranked[:CHOICES]}
            rated = sorted(((rate(key, form), form) for form in options[key]), reverse=True)
            margins[key] = (rated[0][0] - rated[1][0], rated[1][1]) if len(rated) > 1 else (99.0, "")
            if rated[0][1] != choice[key]:
                choice[key], moved = rated[0][1], True
        if not moved:
            break
    numbers = numerals(shapes, recorded)
    result = {key: Reading(text, twins.get(key, ""), CLOSE if twins.get(key) else 99.0, text != plain(recorded[key])) for key, text in fixed.items()}
    for key, form in choice.items():
        changed = form != plain(recorded[key])
        shown = drawn[key].get(form, -9.0)
        level = trust[key[0]][0]
        weak = (changed or level < 0.9) and shown < max(max(drawn[key].values()) - 0.12, 0.7)
        result[key] = Reading(form, margins[key][1], margins[key][0], changed, weak and margins[key][0] < FIRM)
    result.update(numbers)
    return result


HAMZA = {"أ": "\u0654", "ؤ": "\u0654", "ئ": "\u0654", "إ": "\u0655", "آ": "\u0653"}


def numerals(shapes, recorded):
    library, scores = Digits.load(), defaultdict(dict)
    for key, text in recorded.items():
        if len(text) == 1 and text.isdecimal() and shapes[key].form is not None:
            scores[key[0]][key] = library.likeness(shapes[key].form)
    result = {}
    for found in scores.values():
        kind = int(np.argmax(sum(score.max(1) for score in found.values())))
        for key, score in found.items():
            old, new = unicodedata.decimal(recorded[key]), int(np.argmax(score[kind]))
            if new != old and score[kind][new] > 0.8 and score[kind][new] - score[:, old].max() > 0.1:
                first = ord(recorded[key]) - old
                result[key] = Reading(chr(first + new), recorded[key], 0.0, True, True)
    return result


def stray(text):
    return bool(text) and all(c in "—" or c.isascii() and c.isalpha() or "\u00a1" <= c <= "\u00ff" and c not in "«»°±·×÷" for c in text)


def twin(library, shape, text):
    score = library.likeness(shape.form)
    own = score[library.texts.index(text)] if text in library.texts else 1.0
    near = [(value, other) for value, other in zip(score.tolist(), library.texts) if len(other) == 2 and other != text and value > own - 0.06]
    return max(near)[1] if near else ""


def compose(text):
    return unicodedata.normalize("NFC", text) if any(c in text for c in HAMZA.values()) else text


def endings(words, recorded):
    after, all_uses = Counter(), Counter()
    for word in words:
        for at, glyph in enumerate(word):
            all_uses[glyph.key] += 1
            earlier = [g for g in word[:at] if g.width]
            after[glyph.key] += bool(earlier) and "\ufffd" in earlier[-1].text
    return {key for key, count in all_uses.items() if count > 2 and after[key] > 0.8 * count and set(plain(recorded[key])) <= set("سشصض") and plain(recorded[key])}


def judge(group, words, known):
    straight = turned = total = 0
    for word in words:
        if any(g.key[0] not in group or "\ufffd" in g.text for g in word):
            continue
        parts = [plain(g.text).replace("\ufffd", "") for g in word]
        first, second = ("".join(c for c in "".join(form) if c in LETTERS) for form in (parts, [p[::-1] for p in parts]))
        if len(first) > 1:
            total += 1
            straight += first in known
            turned += second in known
    if total < 10:
        return None
    return max(straight, turned) / total, None if turned == straight else turned > straight


DASHES = ("-", "–", "—")
STOPS = "،؛:.؟"
POINTS = STOPS + "()[]«»/"
PAIRS = [a + b for a in sorted(LETTERS - set("اأإآدذرزوؤةىء")) for b in sorted(LETTERS - {"ء"})]


def misfit(form, traits):
    above, below = traits[5] > 0.025, traits[6] > 0.025
    return 7.0 * (above != any(c in ABOVE for c in form)) + 7.0 * (below != any(c in BELOW for c in form))


def trim(keys, fixed):
    keys = list(keys)
    while keys and keys[0] in fixed and not arabic(fixed[keys[0]]):
        keys.pop(0)
    while keys and keys[-1] in fixed and not arabic(fixed[keys[-1]]):
        keys.pop()
    return tuple(keys)
