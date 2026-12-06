#!/usr/bin/env python3
"""Write NOTICE and THIRD_PARTY_NOTICES.md from credits.json.

Also expects licenses/rust-crates.md (from `cargo about generate --workspace about-crates.hbs`).
Edit credits.json, then run this script from the repository root.
"""
from __future__ import annotations

import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
GROUPS = [
    ("ui", "User interface"),
    ("models", "Models (downloaded through MDL; not in the installer)"),
    ("voices", "Voices (CC0-1.0, from voxprint-voices-ru and voxprint-voices-en)"),
    ("runtimes", "Runtimes (downloaded through MDL)"),
    ("python", "Python worker"),
    ("installer", "Windows installer"),
    ("rust", "Rust crates called out separately"),
]
USED = {
    "bundled": "bundled",
    "bundled-with-worker": "bundled with the worker",
    "downloaded": "downloaded on first use",
    "downloaded-on-demand": "downloaded on request",
    "catalog": "in the voice catalog",
    "declared-not-imported": "declared, not imported by this app",
}


def load() -> dict:
    return json.loads((ROOT / "credits.json").read_text(encoding="utf-8"))


def write_notice(data: dict) -> None:
    p = data["program"]
    lines = [
        f"{p['name']}",
        f"{p['copyright']}",
        "",
        "The source code of this program is licensed under the Apache License, Version 2.0 (see LICENSE).",
        "",
        "Not covered by that licence (each has its own terms):",
        "  * Third-party software, models and voices that this program uses or downloads.",
        "    See THIRD_PARTY_NOTICES.md and the licenses/ folder. In the app: Help > About, then Licences,",
        "    or Help > Licences.",
        "  * Voice packages (trained LoRA adapters with their reference sample). Every voice carries its",
        "    own licence in its voice.json. The 12 ready voices published with the project (6 Russian,",
        "    6 English, trained on public-domain LibriVox readings) are CC0-1.0, from",
        "    https://huggingface.co/Mitroshenkov87/voxprint-voices-ru and .../voxprint-voices-en,",
        "    with reader credits in THIRD_PARTY_NOTICES.md.",
        "  * Models downloaded at run time through VOXPrint MDL, including Qwen3-TTS-12Hz-1.7B-Base",
        "    (Apache-2.0, Alibaba Cloud / Qwen team) and, on request, Huihui Gemma 4 12B abliterated",
        "    Q4_K_M (Apache-2.0; base Gemma 4 by Google DeepMind, abliteration by huihui-ai, GGUF by",
        "    mradermacher) run by llama.cpp (MIT), and the optional Russian narration model shib79/qwen3-tts-12hz-1.7b-ru-stress-cf",
        "    (Apache-2.0, a fine-tune of the Qwen3 base) with the RUAccent stress data (MIT).",
        "  * Weak-copyleft libraries shipped with the Python worker: libsndfile (LGPL-2.1, in the",
        "    soundfile wheel) and libsoxr (LGPL-2.1-or-later, in the python-soxr wheel used by librosa).",
        "    The Rust crate option-ext is MPL-2.0.",
        "",
        data["disclaimer"],
        "",
    ]
    (ROOT / "NOTICE").write_text("\n".join(lines), encoding="utf-8")


def component_block(c: dict) -> str:
    used = USED.get(c.get("used", ""), c.get("used", ""))
    lines = [
        f"### {c['name']}",
        "",
        f"* Purpose: {c['purpose']}",
        f"* Licence: {c['license']}",
        f"* Project: <{c['url']}>",
        f"* Status: {used}",
    ]
    if c.get("note"):
        lines.append(f"* Note: {c['note']}")
    if c.get("flag") == "copyleft":
        lines.append("* Flag: weak copyleft — shipped and disclosed; see the compliance notes below.")
    lines.append("")
    return "\n".join(lines)


def write_third_party(data: dict) -> None:
    p = data["program"]
    out: list[str] = [
        "# Third-party notices",
        "",
        f"{p['name']}. {p['copyright']}. The program itself is Apache-2.0; see LICENSE and NOTICE.",
        "",
        data["disclaimer"],
        "",
        "This file is generated from `credits.json` by `tools/gen_notices.py`. Edit `credits.json`, then",
        "regenerate. The Rust crate appendix is generated with `cargo about generate --workspace about-crates.hbs`",
        "into `licenses/rust-crates.md`.",
        "",
        "## This program",
        "",
        f"* {p['name']}: {p['license']} — <{p['source']}>",
        f"* Licence text: [`LICENSE`](LICENSE), [`licenses/Apache-2.0.txt`](licenses/Apache-2.0.txt)",
        "",
    ]
    by: dict[str, list[dict]] = {}
    for c in data["components"]:
        by.setdefault(c["group"], []).append(c)
    for key, title in GROUPS:
        if key not in by:
            continue
        out.append(f"## {title}")
        out.append("")
        for c in by[key]:
            out.append(component_block(c))
    flags = [c for c in data["components"] if c.get("flag") == "copyleft"]
    out.extend(
        [
            "## Important compliance notes",
            "",
            "The program's own code stays Apache-2.0. Permissive third-party licences (MIT, BSD, ISC,",
            "CC0, Apache-2.0 and close equivalents) are used as their terms allow, with credit here.",
            "",
            "Weak-copyleft items that are actually shipped or linked are listed above and flagged:",
            "",
        ]
    )
    for c in flags:
        out.append(f"- **{c['name']}** — {c['license']}. {c.get('note') or c['purpose']}")
        out.append("")
    out.extend(
        [
            "No non-commercial (CC-BY-NC or similar) component is used by this Rust app. Earlier notices",
            "for the retired Python app listed MMS-300M (CC-BY-NC-4.0), Qt/PySide6 (LGPL), OpenVoice,",
            "Opus-MT, DNSMOS, DeepFilterNet, Qwen3-ASR, Qwen3-ForcedAligner, SAGE FRED-T5, PyInstaller",
            "and Inno Setup; those are no longer used and their licence texts have been dropped.",
            "",
            "The SoX C program is GPL. It is not shipped. The optional `sox` (pysox) Python wrapper is",
            "BSD-3-Clause and is declared in the worker extra, but this app does not import it.",
            "",
            "Full licence texts for the licences in use are in the `licenses/` folder. The complete Rust",
            "crate inventory (direct and transitive, excluding this project's own crates and dev-only",
            "dependencies) follows.",
            "",
            "## Rust crates (generated)",
            "",
        ]
    )
    appendix = (ROOT / "licenses" / "rust-crates.md").read_text(encoding="utf-8")
    # The appendix already starts with an HTML comment and ### Overview.
    out.append(appendix)
    if not appendix.endswith("\n"):
        out.append("")
    (ROOT / "THIRD_PARTY_NOTICES.md").write_text("\n".join(out), encoding="utf-8")


def main() -> None:
    data = load()
    write_notice(data)
    write_third_party(data)
    print("wrote NOTICE and THIRD_PARTY_NOTICES.md")


if __name__ == "__main__":
    main()
