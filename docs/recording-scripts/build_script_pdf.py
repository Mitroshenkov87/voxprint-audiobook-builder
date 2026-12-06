#!/usr/bin/env python3
"""Build the reading-script PDFs (print = white, dark = screen) from the TXT files in this folder.

    pip install weasyprint            # BSD-3, needs Pango (apt install libpango-1.0-0 / the MSYS2 packages on Windows)
    python docs/recording-scripts/build_script_pdf.py [--out DIR] [--theme print|dark|both]

Output: Voxprint-RecordingScript-<lang>-<theme>.pdf (real text PDFs, no screenshots).  Block numbers, hints and
the block time table are generated from the TXT, so editing the TXT and rebuilding is all that is needed.
"""
import argparse
import html
import re
import sys
from pathlib import Path

from weasyprint import HTML

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[1] / "scripts"))
from split_recording import TARGET_RE, block_kind  # noqa: E402

WPM, PAUSE = 130, 1.0
BLOCK_RE = re.compile(r"^===\s*(?:БЛОК|BLOCK)\s+(\d+)\.\s*(.*?)\s*===\s*$", re.I)
HINT_RE = re.compile(r"^\[(.*)\]$")

L = {
    "ru": dict(
        title="Текст для записи голоса", sub="Русский", opt="необязательно", rec="рекомендуется", tempo="темп", guide="Памятка",
        tips_h="Перед записью", tips=[
            "Тихая комната без эха: шторы, мягкая мебель, закрытые окна. Выключите вентилятор, кондиционер и уведомления.",
            "Микрофон на расстоянии ладони от рта, чуть сбоку, чтобы не ловить дыхание. Расстояние держите одинаковым весь сеанс.",
            "Уровень: громкие места около −12 дБFS, пики не выше −3 дБFS. Не должно быть перегруза и срезанных пиков.",
            "Формат: WAV или FLAC без сжатия с потерями, моно, 24 кГц или выше (программа сама приводит запись к 24 кГц моно). Без шумоподавления, эквалайзера и эффектов.",
            "Читайте неспешно, около 130 слов в минуту. После каждой строки — вдох и секунда тишины, чтобы запись можно было нарезать по строкам.",
            "Блоки 16–18 — одни и те же фразы в трёх темпах: неспешно, вдумчиво и бодро. Время в скобках в конце строки — ориентир, вслух его не читайте. По этим блокам голос учится читать медленнее и быстрее; без них он будет читать в одном темпе.",
            "Один файл на диапазон блоков (например, 1–18), без ретейков внутри файла: запнулись — остановитесь, подождите две секунды и прочитайте строку заново, а неудачный дубль потом вырежьте в редакторе (или запишите блок заново).",
            "Для обучения нужно не меньше 20–25 минут чистой речи: блоки 1–18 дают около {main} минут, необязательные блоки 19–21 — ещё около {opt}.",
            "Заявление владельца голоса (блок 22) записывайте отдельным файлом: оно не входит в учебный текст.",
        ],
        split_h="Как подготовить записанный файл", split=[
            "Программа обучается на папке коротких клипов: у каждого клипа свой файл .txt с тем, что в нём сказано. Длинную запись она сама не режет.",
            "Нарезка: python scripts/split_recording.py --script Voxprint-RecordingScript-ru.txt --audio запись.wav --blocks 1-18 --out мой-голос",
            "Нарезка сама отметит клипы блоков темпа (файл tempo.csv), измерит темп каждого из трёх блоков и скажет, какой перечитать, если два блока прозвучали одинаково.",
            "Клипы короче 3 и длиннее 15 секунд хуже подходят для обучения; клипы длиннее 20 секунд программа пропускает.",
        ],
        rules_h="Правила чтения", cols=("№", "Блок", "≈ мин"), blocks_h="Блоки и примерное время", mins="мин",
        total="Основной текст с блоками темпа (1–18): около {main} мин. Необязательные (19–21): ещё около {opt} мин. Заявление: около 0,5 мин. С паузами и перерывами планируйте {plan} мин.",
        header="Запись голоса", foot="Личная памятка для записи",
    ),
    "en": dict(
        title="Voice Recording Script", sub="English", opt="optional", rec="recommended", tempo="tempo", guide="Guide",
        tips_h="Before you record", tips=[
            "A quiet, dead room: curtains, soft furniture, closed windows. Switch off fans, air conditioning and notifications.",
            "Microphone a hand's width from your mouth, slightly off to the side so it does not catch your breath. Keep the same distance for the whole session.",
            "Level: loud passages around −12 dBFS, peaks never above −3 dBFS. No clipping.",
            "Format: WAV or FLAC (no lossy compression), mono, 24 kHz or higher (the app converts to 24 kHz mono itself). No noise reduction, EQ or effects.",
            "Read unhurriedly, about 130 words per minute. After every line take a breath and leave a second of silence, so the recording can be cut line by line.",
            "Blocks 16–18 are the same sentences at three tempos: unhurried, thoughtful and brisk. The time in brackets at the end of a line is a guide; do not read it aloud. From these blocks the voice learns to read slower and faster; without them it reads at one tempo.",
            "One file per range of blocks (for example 1–18), no retakes inside the file: if you stumble, stop, wait two seconds and read the line again, then cut the failed take out in an editor (or record the block again).",
            "Training wants at least 20–25 minutes of clean speech: blocks 1–18 give about {main} minutes, the optional blocks 19–21 about {opt} more.",
            "Record the voice owner statement (block 22) as a separate file: it is not training text.",
        ],
        split_h="Preparing the recorded file", split=[
            "The app trains on a folder of short clips, each with a same-name .txt holding what is said. It does not cut a long recording itself.",
            "Cutting: python scripts/split_recording.py --script Voxprint-RecordingScript-en.txt --audio recording.wav --blocks 1-18 --out my-voice",
            "The splitter marks the clips of the tempo blocks (tempo.csv), measures the tempo of each of the three blocks and says which one to read again if two came out alike.",
            "Clips under 3 s or over 15 s suit training less well; clips over 20 s are skipped by the app.",
        ],
        rules_h="Reading rules", cols=("No.", "Block", "≈ min"), blocks_h="Blocks and approximate time", mins="min",
        total="Main text with the tempo blocks (1–18): about {main} min. Optional (19–21): about {opt} more min. Statement: about 0.5 min. With pauses and breaks plan for {plan} min.",
        header="Voice recording", foot="Personal recording aid",
    ),
}

THEMES = {
    "print": dict(bg="#ffffff", text="#16181d", muted="#5a6070", accent="#1f6f6b", panel="#eef3f3", border="#c9d3d3"),
    "dark": dict(bg="#14171c", text="#e8eaee", muted="#9aa3b2", accent="#4fc3b8", panel="#1d2229", border="#2f3742"),
}


def parse(path):
    title, rules, blocks, cur = None, [], [], None
    for raw in path.read_text(encoding="utf-8").splitlines():
        s = raw.strip()
        if not s:
            continue
        m = BLOCK_RE.match(s)
        if m:
            name = re.sub(r"^(?:НЕОБЯЗАТЕЛЬНО|OPTIONAL):\s*", "", m.group(2))
            name = re.sub(r"\s*\((?:РЕКОМЕНДУЕТСЯ ДЛЯ ОБУЧЕНИЯ|RECOMMENDED FOR TRAINING|РЕКОМЕНДУЕТСЯ|RECOMMENDED)\)", "", name)
            kind, tempo = block_kind(s)
            rec = bool(re.search(r"РЕКОМЕНДУЕТСЯ|RECOMMENDED", s, re.I))
            cur = dict(n=int(m.group(1)), name=name.capitalize(), kind=kind, tempo=tempo, rec=rec, hints=[], items=[])
            blocks.append(cur)
            continue
        if s.startswith("==="):
            title = s.strip("= ")
            continue
        h = HINT_RE.match(s)
        if cur is None:
            if h and re.match(r"^\d\.", h.group(1)):
                rules.append(h.group(1)[3:].strip())
            continue
        if h:
            cur["items"].append(("hint", h.group(1)))
        else:
            cur["items"].append(("line", s))
    return title, rules, blocks


def minutes(block):
    lines = [t for k, t in block["items"] if k == "line"]
    guides = [TARGET_RE.search(t) for t in lines]
    if lines and all(guides):  # tempo blocks: the time guide of every line
        return (sum(float(g.group(1).replace(",", ".")) for g in guides) + len(lines) * PAUSE) / 60
    words = sum(len(TARGET_RE.sub("", t).split()) for t in lines)
    return (words / WPM * 60 + len(lines) * PAUSE) / 60


def badge(t, b):
    if b["kind"] == "optional":
        return f"<span class='badge'>{t['opt']}</span>"
    if b["tempo"]:
        return f"<span class='badge'>{t['tempo']}</span>" + (f"<span class='badge'>{t['rec']}</span>" if b["rec"] else "")
    return f"<span class='badge'>{t['rec']}</span>" if b["rec"] else ""


def line_html(text):
    """A script line; the tempo time guide at its end in small muted type."""
    m = TARGET_RE.search(text)
    if not m:
        return html.escape(text)
    return html.escape(text[: m.start()].rstrip()) + f" <span class='tg'>{html.escape(m.group(0))}</span>"


def build(lang, theme, out):
    t = L[lang]
    c = THEMES[theme]
    title, rules, blocks = parse(HERE / f"Voxprint-RecordingScript-{lang}.txt")
    main = sum(minutes(b) for b in blocks if b["kind"] == "main")
    opt = sum(minutes(b) for b in blocks if b["kind"] == "optional")
    css = f"""
    @page {{ size: A4; margin: 20mm 17mm; background: {c['bg']};
      @top-left {{ content: "{html.escape(t['header'])}"; font: 9pt 'DejaVu Sans', sans-serif; color: {c['muted']}; }}
      @bottom-center {{ content: counter(page); font: 9.5pt 'DejaVu Sans', sans-serif; color: {c['muted']}; }} }}
    body {{ font-family: 'DejaVu Sans', 'Noto Sans', sans-serif; color: {c['text']}; font-size: 12pt; line-height: 1.5; }}
    h1 {{ font-size: 28pt; margin: 0 0 4pt 0; color: {c['accent']}; }}
    h2 {{ font-size: 17pt; margin: 22pt 0 8pt 0; padding-bottom: 3pt; border-bottom: 1.2pt solid {c['border']}; page-break-after: avoid; }}
    h2 .n {{ color: {c['accent']}; margin-right: 6pt; }}
    .sub {{ color: {c['muted']}; font-size: 13pt; margin-bottom: 14pt; }}
    .badge {{ font-size: 8.5pt; font-weight: bold; text-transform: uppercase; color: {c['muted']}; border: .6pt solid {c['border']};
      border-radius: 3pt; padding: 1pt 5pt; margin-left: 8pt; vertical-align: middle; }}
    ul {{ margin: 4pt 0 8pt 0; padding-left: 16pt; }} li {{ margin: 4pt 0; }}
    code {{ font-family: 'DejaVu Sans Mono', monospace; font-size: 9.5pt; background: {c['panel']}; padding: 1pt 3pt; word-break: break-all; }}
    table {{ border-collapse: collapse; width: 100%; font-size: 11pt; margin: 6pt 0; }}
    td, th {{ white-space: normal; border-bottom: .6pt solid {c['border']}; padding: 3pt 6pt; text-align: left; }} td.r, th.r {{ text-align: right; white-space: nowrap; width: 3.5em; }}
    p.hint {{ font-size: 11pt; color: {c['muted']}; border-left: 3pt solid {c['accent']}; background: {c['panel']};
      padding: 5pt 10pt; margin: 4pt 0 10pt 0; font-style: italic; page-break-inside: avoid; }}
    p.line {{ font-size: 16pt; line-height: 1.65; margin: 0 0 10pt 0; page-break-inside: avoid; orphans: 2; widows: 2; }}
    .tg {{ font-size: 10pt; color: {c['muted']}; white-space: nowrap; }}
    .note {{ background: {c['panel']}; padding: 6pt 10pt; border-radius: 3pt; margin: 8pt 0; }}
    .pb {{ page-break-before: always; }}
    """
    h = [f"<h1>{html.escape(t['title'])}</h1><div class='sub'>{html.escape(t['sub'])}</div>"]
    h.append(f"<h2>{html.escape(t['rules_h'])}</h2><ul>" + "".join(f"<li>{html.escape(r)}</li>" for r in rules) + "</ul>")
    h.append(f"<h2>{html.escape(t['tips_h'])}</h2><ul>" + "".join(f"<li>{html.escape(r.format(main=round(main), opt=round(opt)))}</li>" for r in t["tips"]) + "</ul>")
    def li(s):
        m = re.match(r"^(.*?:\s)(python scripts/\S+.*)$", s)
        return f"<li>{html.escape(m.group(1))}<code>{html.escape(m.group(2))}</code></li>" if m else f"<li>{html.escape(s)}</li>"

    h.append(f"<h2>{html.escape(t['split_h'])}</h2><ul>" + "".join(li(s) for s in t["split"]) + "</ul>")
    rows = ""
    for b in blocks:
        tag = badge(t, b)
        rows += f"<tr><td>{b['n']}</td><td>{html.escape(b['name'])}{tag}</td><td class='r'>{minutes(b):.1f}</td></tr>"
    h.append(f"<h2>{html.escape(t['blocks_h'])}</h2><table><tr><th>{t['cols'][0]}</th><th>{t['cols'][1]}</th><th class='r'>{t['cols'][2]}</th></tr>{rows}</table>")
    h.append("<div class='note'>" + html.escape(t["total"].format(main=round(main), opt=round(opt), plan=round(main * 1.5 + opt))) + "</div>")
    for b in blocks:
        tag = badge(t, b)
        h.append(f"<h2 class='{'pb' if b['n'] == 1 else ''}'><span class='n'>{b['n']}</span>{html.escape(b['name'])}{tag}</h2>")
        for kind, text in b["items"]:
            if kind == "hint":
                h.append(f"<p class='hint'>{html.escape(text)}</p>")
            else:
                h.append(f"<p class='line'>{line_html(text)}</p>")
    doc = f"<html><head><meta charset='utf-8'><title>{html.escape(t['title'])}</title><style>{css}</style></head><body>{''.join(h)}</body></html>"
    dest = out / f"Voxprint-RecordingScript-{lang}-{theme}.pdf"
    HTML(string=doc).write_pdf(str(dest))
    print(dest)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", default=str(HERE))
    ap.add_argument("--theme", default="both", choices=["print", "dark", "both"])
    a = ap.parse_args()
    out = Path(a.out)
    out.mkdir(parents=True, exist_ok=True)
    for lang in L:
        for theme in (["print", "dark"] if a.theme == "both" else [a.theme]):
            build(lang, theme, out)


if __name__ == "__main__":
    main()
