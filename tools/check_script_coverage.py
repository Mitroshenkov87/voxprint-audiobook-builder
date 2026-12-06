#!/usr/bin/env python3
"""Phonetic and prosody coverage check for the reading scripts in docs/recording-scripts/.

    python tools/check_script_coverage.py docs/recording-scripts/Voxprint-RecordingScript-ru.txt
    python tools/check_script_coverage.py docs/recording-scripts/Voxprint-RecordingScript-en.txt

Counts only the text a speaker really reads (no [hints], no === headers, no speaker tags, no
consent block).  RU: letters, hard/soft consonant pairs, vowels, shch/ts/ch/zh/sh.  EN: the 39
ARPAbet phonemes from CMUdict (pip install cmudict; the check is skipped without it).
Exit code 1 when something is below its threshold.
"""
import re
import sys
from collections import Counter

BLOCK_RE = re.compile(r"^===\s*(?:БЛОК|BLOCK)\s+(\d+)", re.I)
HINT_RE = re.compile(r"^\s*\[.*\]\s*$")
SPEAKER_RE = re.compile(r"^\[[^\]]*\]$")
STRESS = "\u0301"


def read_blocks(path):
    """-> {block_number: [spoken lines]} ; lines are the text without [bracket hints]."""
    blocks, cur = {}, 0
    for raw in open(path, encoding="utf-8"):
        line = raw.strip()
        m = BLOCK_RE.match(line)
        if m:
            cur = int(m.group(1))
            blocks[cur] = []
            continue
        if not line or line.startswith("===") or HINT_RE.match(line) or cur == 0:
            continue
        line = re.sub(r"\s*\[[^\]]*\]", "", line).replace(STRESS, "")
        blocks[cur].append(line)
    return blocks


def spoken_lines(blocks, with_optional):
    out = []
    for n, lines in sorted(blocks.items()):
        if n in (16, 17) and not with_optional:
            continue
        if n >= 18:  # voice-owner statement: not training text
            continue
        out.extend(lines)
    return out


RU_CONS = "бвгдзклмнпрстфх"
RU_HARD_V, RU_SOFT_V = "аоуыэ", "яёюиеь"


def ru_report(lines, threshold):
    text = " ".join(lines).lower()
    words = re.findall(r"[а-яё]+", text)
    letters = Counter(c for c in text if "а" <= c <= "я" or c == "ё")
    pairs = Counter()
    for w in words:
        for a, b in zip(w, w[1:]):
            if a in RU_CONS:
                if b in RU_HARD_V:
                    pairs[(a, "hard")] += 1
                elif b in RU_SOFT_V:
                    pairs[(a, "soft")] += 1
                elif b in RU_CONS or b in "йжшцчщ":
                    pairs[(a, "hard")] += 0  # clusters: not counted
    problems = []
    print(f"words: {len(words)}  unique: {len(set(words))}")
    print("letters below %d: %s" % (threshold, ", ".join(c for c in "абвгдежзийклмнопрстуфхцчшщыэюяё" if letters[c] < threshold) or "none"))
    for c in "абвгдежзийклмнопрстуфхцчшщыьэюяё":
        if letters[c] < threshold:
            problems.append(f"letter {c}: {letters[c]}")
    low = []
    for c in RU_CONS:
        for kind in ("hard", "soft"):
            if c in "г" and kind == "soft":
                pass
            n = pairs[(c, kind)]
            if n < threshold:
                low.append(f"{c}-{kind}={n}")
    print("hard/soft pairs below %d: %s" % (threshold, ", ".join(low) or "none"))
    problems += low
    print("key sounds:", " ".join(f"{c}={letters[c]}" for c in "ыщцёжчшюяэй"))
    syl = Counter(min(sum(ch in "аеёиоуыэюя" for ch in w), 7) for w in words)
    print("word length in syllables:", dict(sorted(syl.items())))
    return problems


EN_MIN = 8


def en_report(lines, threshold):
    try:
        import cmudict
    except ImportError:
        print("cmudict not installed: pip install cmudict (EN phoneme check skipped)")
        return []
    d = cmudict.dict()
    words = re.findall(r"[a-z']+", " ".join(lines).lower())
    ph, missing = Counter(), Counter()
    for w in words:
        pr = d.get(w) or d.get(w.strip("'"))
        if not pr:
            missing[w] += 1
            continue
        for p in pr[0]:
            ph[re.sub(r"\d", "", p)] += 1
    ALL = "AA AE AH AO AW AY B CH D DH EH ER EY F G HH IH IY JH K L M N NG OW OY P R S SH T TH UH UW V W Y Z ZH".split()
    print(f"words: {len(words)}  unique: {len(set(words))}  not in CMUdict: {sum(missing.values())} {list(missing)[:12]}")
    low = [f"{p}={ph[p]}" for p in ALL if ph[p] < threshold]
    print("phonemes below %d: %s" % (threshold, ", ".join(low) or "none"))
    print("rare:", " ".join(f"{p}={ph[p]}" for p in ("ZH", "OY", "UH", "TH", "DH", "NG", "JH", "CH", "AW")))
    return low


def prosody(lines):
    n = len(lines)
    q = sum(l.rstrip("»\"”) ").endswith("?") for l in lines)
    e = sum(l.rstrip("»\"”) ").endswith("!") for l in lines)
    quotes = sum(("«" in l or "\u201c" in l or '"' in l) for l in lines)
    longest = max((len(l.split()) for l in lines), default=0)
    short = sum(len(l.split()) <= 6 for l in lines)
    print(f"lines: {n}  questions: {q}  exclamations: {e}  with quoted speech: {quotes}  <=6 words: {short}  longest: {longest} words")


def main():
    if len(sys.argv) < 2:
        print(__doc__)
        return 2
    path = sys.argv[1]
    lang = "ru" if re.search(r"[а-яё]", open(path, encoding="utf-8").read(2000), re.I) else "en"
    blocks = read_blocks(path)
    bad = []
    for opt in (False, True):
        lines = spoken_lines(blocks, opt)
        print(f"\n== {path}  ({'with' if opt else 'without'} optional blocks 16-17) ==")
        prosody(lines)
        thr = 4 if lang == "ru" else EN_MIN
        r = ru_report(lines, thr) if lang == "ru" else en_report(lines, thr)
        if not opt:
            bad = r
    print("\nRESULT:", "OK" if not bad else "gaps in main blocks 1-15: " + ", ".join(bad))
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
