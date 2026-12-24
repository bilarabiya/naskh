import re

from .lines import Line, arabic, latin, lines
from .reader import read
from .solve import CLOSE, LETTERS, compose, plain, solve, vocabulary


DOUBT = "[؟]"
ENOUGH = 12
RARE = 3.0
LONGEST = 13
LEAN = 5.0
FAR = 7.0
GLUED = re.compile("(\u0627\u064b|\u064b\u0627)[\u0621-\u064a]")


def order(line, readings, mark=False):
    if line.other:
        line = choose(line, readings)
    words = [repair(word, readings) for word in line.words]
    if line.left:
        return " ".join(settle_left(words))
    texts = [compose("".join(turn(parts))) for parts in words]
    foreign = {compose("".join(turn(parts))): "".join(parts[::-1]) for parts in words if not arabic("".join(parts))}
    joined = mend(line, texts)
    texts = [digits(text) + (DOUBT if mark and doubtful(text, glyphs, readings) else "") for text, glyphs in joined]
    result, run = [], []
    for text in texts:
        if text in foreign:
            run.append(text)
            continue
        result += settle(run, foreign)
        run = []
        result.append(text)
    return brackets(" ".join(result + settle(run, foreign)))


def choose(line, readings):
    known = vocabulary()
    result, spans = [], [[], []]
    ends = [set(), set()]
    for side, words in enumerate((line.words, line.other)):
        at = 0
        for word in words:
            at += len(word)
            ends[side].add(at)
    shared = ends[0] & ends[1]
    for side, words in enumerate((line.words, line.other)):
        at, run = 0, []
        for word in words:
            at += len(word)
            run.append(word)
            if at in shared:
                spans[side].append(run)
                run = []
    for first, second in zip(*spans):
        if len(first) == len(second):
            result += first
            continue
        rated = [sum(chance(repair(word, readings), known) for word in run) for run in (first, second)]
        lean = 0 if line.squeezed else LEAN
        result += first if rated[0] + lean >= rated[1] else second
    return Line(result, line.left)


def chance(parts, known):
    letters, text = letters_of(parts), "".join(parts)
    if not letters:
        return 0.0
    if letters in known:
        return known[letters]
    return -13.0 - 2.0 * len(letters) - 20.0 * joined(text)


def letters_of(parts):
    return "".join(c for c in plain(compose("".join(parts))) if c in LETTERS)


def repair(word, readings):
    parts, known = [readings[g.key].text for g in word], vocabulary()
    now = known.get(letters_of(parts), -99.0)
    found = []
    for at, glyph in enumerate(word):
        reading = readings[glyph.key]
        if not reading.second or reading.margin > CLOSE:
            continue
        other = parts[:at] + [reading.second] + parts[at + 1 :]
        letters = letters_of(other)
        if letters in known and (now == -99.0 and len(letters) > 2 or now > -99.0 and len(letters) > 1 and known[letters] > now + FAR):
            found.append((known[letters_of(other)], other))
    return max(found)[1] if found else parts


def settle_left(words):
    result, run = [], []
    for parts in words + [None]:
        if parts is not None and arabic("".join(parts)):
            run.append(compose("".join(turn(parts[::-1]))))
            continue
        result += run[::-1]
        run = []
        if parts is not None:
            result.append("".join(parts))
    return result


def settle(run, foreign):
    marked = [at for at, text in enumerate(run) if latin(text)]
    if not marked:
        return run
    first, last = marked[0], len(run)
    while first and any(c.isdigit() for c in run[first - 1]):
        first -= 1
    while last > marked[-1] + 1 and not any(c.isdigit() for c in run[last - 1]):
        last -= 1
    middle = " ".join(foreign[text] for text in run[first:last][::-1])
    bare = middle.lstrip(".,;:")
    return run[:first] + [bare + middle[: len(middle) - len(bare)]] + run[last:]


def mend(line, texts):
    known = vocabulary()
    result, edge = [], None
    for word, text in zip(line.words, texts):
        start, end = max(g.x + g.width for g in word), min(g.x for g in word)
        if result and edge - start < 0.2 * word[0].size:
            before, after = plain(result[-1][0]), plain(text)
            joined = before + after
            if joined.isalpha() and joined in known and known[joined] > known.get(before, -20) + known.get(after, -20):
                result[-1] = (result[-1][0] + text, result[-1][1] + word)
                edge = end
                continue
        result.append((text, word))
        edge = end
    return result


def joined(text):
    bare = "".join(c for c in plain(text) if arabic(c))
    return any(c in "ةى" for c in bare[:-1]) or bool(GLUED.search(text)) or text[:1].isdigit() and len(bare) > 1


def doubtful(text, glyphs, readings):
    if "\ufffd" in text or any("\ue000" <= c <= "\uf8ff" for c in text) and arabic(text):
        return True
    letters = "".join(c for c in plain(text) if c in LETTERS)
    found = [readings[g.key] for g in glyphs]
    if any(r.changed and r.text.isdecimal() for r in found):
        return True
    if not letters:
        return False
    if len(letters) == 1:
        return len(plain(text).strip(".,:؛،()")) == 1 and letters not in "وأ" and any(r.weak or r.margin < CLOSE for r in found)
    if any(r.weak for r in found):
        return True
    known = vocabulary()
    if letters not in known:
        return any(r.margin < CLOSE for r in found) or len(letters) > LONGEST or joined(text)
    for at, reading in enumerate(found):
        if reading.margin >= CLOSE:
            continue
        other = compose("".join(reading.second if i == at else r.text for i, r in enumerate(found)))
        if known.get("".join(c for c in plain(other) if c in LETTERS), -99) > known[letters] - RARE:
            return True
    return False


def digits(text):
    if any("\u0660" <= c <= "\u0669" for c in text):
        return text.translate({ord(str(n)): 0x660 + n for n in range(10)})
    return text


def brackets(text):
    letters, waiting = list(text), []
    for at, c in enumerate(letters):
        if c not in "()[]":
            continue
        pair = "()" if c in "()" else "[]"
        before = letters[at - 1] if at else " "
        after = letters[at + 1] if at + 1 < len(letters) else " "
        opens = pair not in waiting if before.isspace() == after.isspace() else before.isspace()
        if opens:
            waiting.append(pair)
        elif pair in waiting:
            waiting.remove(pair)
        letters[at] = pair[0] if opens else pair[1]
    return "".join(letters)


def turn(parts):
    result, run = [], []
    for at, part in enumerate(parts):
        after = parts[at + 1][:1] if at + 1 < len(parts) else ""
        if part and (part[0].isdigit() or latin(part) or run and part in "/.,:-_@%" and (after.isdigit() or latin(after))):
            run.append(part)
            continue
        result += run[::-1]
        run = []
        result.append(part)
    return result + run[::-1]


def convert(path, pages=None, mark=False, workers=1):
    wider = pages
    if pages and len(pages) < ENOUGH:
        wider = set(pages) | set(range(max(0, min(pages) - ENOUGH // 2), min(pages) + ENOUGH))
    document = read(path, wider, workers)
    laid = [lines(page, document.shapes) for page in document.pages]
    readings = solve([word for page in laid for line in page for word in line.words], document.shapes, document.names)
    if wider != pages:
        laid = [page for number, page in zip(sorted(wider), laid) if number in pages]
    return [[order(line, readings, mark) for line in page] for page in laid], readings
