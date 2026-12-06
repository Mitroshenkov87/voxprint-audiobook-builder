#!/usr/bin/env python3
"""Phonetic and prosody coverage check for the reading scripts in docs/recording-scripts/.

    python tools/check_script_coverage.py docs/recording-scripts/Voxprint-RecordingScript-ru.txt
    python tools/check_script_coverage.py docs/recording-scripts/Voxprint-RecordingScript-en.txt

Counts only the text a speaker really reads (no [hints], no === headers, no speaker tags, no
voice-owner statement), in the main blocks without the tempo blocks.  Also checks the three tempo
blocks (same sentences, a time guide on every line) and that no line outside the optional swearing
block mentions human relationships, love or family (owner rule t80u).  RU: letters, hard/soft consonant pairs, vowels, shch/ts/ch/zh/sh.  EN: the 39
ARPAbet phonemes from CMUdict (pip install cmudict; the check is skipped without it).
Exit code 1 when something is below its threshold.
"""
import re
import sys
from collections import Counter
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "scripts"))
from split_recording import BLOCK_RE, block_kind, script_entries  # noqa: E402

# t80u (owner, 2026-12-06): the training text is neutral, nothing about human relationships, love or personal
# feelings. Set expressions in the optional swearing block are exempt (they are interjections, not about people).
RELATION_RE = re.compile(
    r"\b(любов\w*|любим\w*|влюб\w*|поцел\w*|свидани\w*|мам[аыеуо]\w*|папа|папы|папе|папу|папой|отец|отц\w*|сын|сына|сыну|сыном|сынок|дочь|дочер\w*|дочк\w*|жен[аыуе]\w*|"
    r"муж\b|мужа|мужу|бабушк\w*|дедушк\w*|брат\w*|сестр\w*|друг(?!\s+друг)|друз\w*|подруг\w*|близк\w*|"
    r"love|loved|lover\w*|loving|kiss\w*|darling|sweetheart|mother|father|mum|dad|son|daughter|wife|husband|grandm\w*|grandf\w*|"
    r"brother|sister|sibling\w*|friend\w*|boyfriend|girlfriend)\b",
    re.I,
)


def swearing_block(header):
    up = header.upper()
    return "МАТ" in up.split() or "SWEARING" in up


def read_entries(path):
    """Spoken lines with their block number, kind and tempo tag, plus the block headers."""
    headers = {}
    for raw in open(path, encoding="utf-8"):
        m = BLOCK_RE.match(raw.strip())
        if m:
            headers[int(m.group(1))] = raw.strip()
    return script_entries(path), headers


def spoken_lines(entries, with_optional):
    """Coverage text: the main blocks without the tempo blocks (they repeat one set of sentences)."""
    return [e["text"] for e in entries if not e["tempo"] and (with_optional or e["kind"] == "main")]


def tempo_report(entries):
    """The three tempo blocks: present, the same sentences in each, a time guide on every line, slow >= fast."""
    by_tag = {t: [e for e in entries if e["tempo"] == t] for t in ("slow", "normal", "fast")}
    problems = []
    for tag, items in by_tag.items():
        if not items:
            problems.append(f"no {tag} tempo block")
    texts = {t: [e["text"] for e in items] for t, items in by_tag.items()}
    if texts["slow"] != texts["normal"] or texts["normal"] != texts["fast"]:
        problems.append("the tempo blocks do not have the same sentences in the same order")
    for items in by_tag.values():
        problems += [f"block {e['block']} line {e['index']}: no time guide [≈ N s]" for e in items if e["target_s"] is None]
    if not problems:
        for s, n, f in zip(by_tag["slow"], by_tag["normal"], by_tag["fast"]):
            if not s["target_s"] >= n["target_s"] >= f["target_s"]:
                problems.append(f"line {s['index']}: time guides are not slow >= thoughtful >= brisk")
        print(f"tempo blocks: {len(texts['slow'])} sentences x 3 tempos, time guides "
              f"{sum(e['target_s'] for e in by_tag['slow']):.0f} / {sum(e['target_s'] for e in by_tag['normal']):.0f} / "
              f"{sum(e['target_s'] for e in by_tag['fast']):.0f} s")
    print("tempo problems:", ", ".join(problems) or "none")
    return problems


def neutrality_report(entries, headers):
    hits = [f"block {e['block']}: {m.group(0)!r} in {e['text'][:60]!r}"
            for e in entries if not swearing_block(headers.get(e["block"], ""))
            for m in [RELATION_RE.search(e["text"])] if m]
    print("relationship words (t80u):", "; ".join(hits) or "none")
    return [f"relationship word {h}" for h in hits]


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
    entries, headers = read_entries(path)
    bad = []
    for opt in (False, True):
        lines = spoken_lines(entries, opt)
        print(f"\n== {path}  ({'with' if opt else 'without'} optional blocks; tempo blocks counted separately) ==")
        prosody(lines)
        thr = 4 if lang == "ru" else EN_MIN
        r = ru_report(lines, thr) if lang == "ru" else en_report(lines, thr)
        if not opt:
            bad = r
    print()
    bad += tempo_report(entries)
    bad += neutrality_report(entries, headers)
    print("\nRESULT:", "OK" if not bad else "problems: " + ", ".join(bad))
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
